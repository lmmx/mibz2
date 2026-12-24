# R3 forward-band-sim: P8 formalised, and a forward interval tower

Status: FINAL (2026-12-24). Owner: R3 inventor "forward-band-sim". Build-free: Python and numpy on captures, plus
core Lean. Raw outputs and scripts are in `rounds/R3/forward-band-sim/`.

**One-line result.**
- P8's serial band-start simulation is exact. It reproduces Open's sealed band list on 40/40 blocks and on 6,000
  synthetic columns.
- Rigid-chain precomposition cuts its dependent events from 11.24M to 5.06M x1. It still fails at a realistic event
  price (Tier B 56.0 ms; break-even 3.68 ns per event).
- The forward interval tower (FT) is a new variant: depth-first splitting of whole domain gaps at F-piece ends,
  with rigid chains precomposed. It is exact on 40/40 blocks and on 9,000 synthetic columns, 5,530 of which have
  R-free cycles.
- FT needs 2.55M events x1 below its roots, 0.95x Open's elimination steps. With root events (0.52M) and split
  remainders re-looked-up (0.30M), its kernel runs 3.37M events. That is 1.26x Open's steps and 0.56x R2's
  backward-tower events (6.04M, roots included).
- FT has no arena, no Rauzy elimination, no word puts and no seal.
- At the conditional event price A-ev (one Open elimination step excluding put, 6.19 ns), Tier B is 37.64 ms
  against the 39.79 budget. The margin is 2.15 ms (0.27 bar) and the saving against Open is 10.20 ms.
- The break-even event price is 6.80 ns. Verdict: **CONDITIONAL**, with a thin margin.

## Question

P8 (principal/notes.md) builds Open's bands without the arena, Rauzy elimination or seal. It walks R in row order
and simulates each band start's forward path through thick rows on an F-piece table. P9 later measured the native
P8 body as VM-rejected. P9's scope is scalar per-word-byte kernels at 12.07M dependent lookups.

This round answers five questions:

1. What is the exact algorithm, including layout, step kernel, margin rule, I-rank, primary row, wrap-around and
   lanes?
2. Is it exact, and why did P8's screen count 1307 bands on block 47 against Open's 1314?
3. What are the independent recounts on fit and held-out blocks?
4. Which variants cut events or per-event cost?
5. What is the charged price against Strips->Bands 39.79 ms pf, and what per-event price breaks even?

## Mechanism (exact)

### Common objects (input: runs + p, through Pass 1's strip list; nothing else)

- **Strips and fragments.** These are thick L-runs (width > 16). A thick run containing p is split into
  [s,p), {p} and [p+1,s+w). The fragments are never reclassified by their shortened width. Pass 1 supplies
  (pos, byte c, w, tb), where tb is the number of R rows of byte c before pos (open-structure 1.3).
  - The F-start is fimg = C[c] + tb + (thick rows of byte c before pos). The last term is a running per-byte
    counter over strips in row order.
- **F-piece table.** This is a partition of the row axis, read as F-rows, in F order:
  - *Strip pieces* are the images LF(f), one per fragment. On a strip piece P, psi is a translation:
    psi(y) = y + delta(P), with delta = pos - fimg.
  - *R-blocks* are maximal blocks of LF(R) inside one F-bucket, that is, the image gaps cut at buckets. On an
    R-block, I-rank(y) = y + (pI - pstart), where pI = base_c + (R rows of byte c before the block).
  - Size x1: 1,299,633 pieces, made of 755,021 strip pieces and 544,612 R-blocks. Blocks have at most 9,162
    pieces, so u16 ids suffice. Above 65,535 pieces the code falls back to u32.
- **Domain gaps (roots).** These are maximal runs of R rows between consecutive strips in row order. They are read
  directly from the strip list. About 517K are nonempty x1: 503,341 derived as init_nodes - strips - R-blocks,
  times the 1.0267 measured on 40 blocks (94,464 / 92,010; `domain_gaps40.txt`), because R-blocks include bucket
  cuts.
- **Piece index idx6.** idx6[b] is the piece that contains row 64b, giving n/64 u16 entries (at most 28 KiB per
  block).
  - lookup(z): q0 = idx6[z>>6], then one 8-wide compare of pend[q0..q0+8) against z, then q = q0 + popcount.
  - The window always sufficed. On 6 blocks and 66,285 FT lookups the maximum scan was 6, with 69.3% at 0. On 40
    blocks, none of 858,054 serial branching lookups needed 8 or more. A rare fallback loop keeps correctness in
    the theoretical worst case of many tiny byte buckets inside 64 rows.
- **Rigid pieces.** A strip piece P is rigid iff its fragment lies inside one F-piece. The test is
  pend[lookup(pos)] >= pos + w. 76.6% of fragments are rigid; 55.85% of serial steps and 56.3% natively (P9) pass
  through them. Two laws hold, checked in `RigidMargin.lean`:
  - A rigid step never binds the margin: the margin after the step is at least the margin before it.
  - A rigid step never splits an interval.
- **Precomposed record per piece Q** (8 B): `zadd: i32`, then `meta: u32` = choff:24 | len:7 | leaf:1. The
  record is built by memoised recursion over the rigid forest:
  - R-block: zadd = pI - pstart, leaf = 1, bytes = [byte(Q)].
  - Non-rigid strip: zadd = delta(Q), leaf = 0, bytes = [byte(Q)].
  - Rigid strip with target T = lookup(pos): zadd = delta(Q) + zadd(T), leaf = leaf(T), bytes = [byte(Q)] ++ bytes(T).
  - The chain store holds the bytes. A chain string is at most 43 B (chain length at most 42), and 99.94% of events
    copy at most 16 B. The store is about 1.3 B per piece beyond the piece's own byte.
  - Rigid cycles are possible only on R-free cycles, which are unreachable from R. A visit mark stops the
    recursion there.

### V0: P8 formalised (serial band starts, `fsim.simulate`)

This variant walks each R-component [c0,c1) in row order. For a band start x:

- P = piece(x), y = x.
- **j = 0:** dr = min(c1 - x - 1, pend[P] - x - 1). The first term is the component end and the second is the
  start piece's end. The word starts with byte(P).
- **Middle steps, while P is a strip:** z = y + delta(P), and Q = lookup(z). Then dr = min(dr, pend[Q] - z - 1).
  Append byte(Q) and set y = z, P = Q.
- **Last step:** when P is an R-block, the same min applies with pend of that block. R-blocks lie inside one
  F-bucket, so this term is the F-bucket cut. P8's screen omitted it; see Exactness.
- **Emit** (D(x), dr + 1, I = pI[P] + y - pstart[P], word). The next band starts at x + dr + 1.

Rows x + k with k >= 0 stay on x's itinerary iff y_j + k < pend_j for all j, which gives the min rule (Lean
`margin_step`). The excursion returns to R because psi is a permutation. Each thick row on an R-cycle is crossed
by exactly one excursion step, so the total number of steps is at most n - m.

### V1: V0 with rigid-chain super-steps

After lookup(z) = Q, the record rec[Q] already gives the chain end's zadd, leaf flag and bytes. A rigid run
therefore costs nothing beyond the branching lookup that landed in it. The margin needs no update along the run
(the non-binding law). There is one dependent event per branching step, plus one per path that ends through a
rigid chain into R (counted conservatively).

This yields 5.055M super-steps x1, 0.4495 of steps. That refutes R2's claim that "forward steps (P8) must look up
their F-piece at every step". It also improves on P9's run-compression count of 7.83M, because here the chain is
fused into the landing record.

### FT: forward interval tower (`ftower.tower`), the survivor

FT processes whole intervals instead of band starts. Node = (z, h, D, d): the rows [z, z+h) are to be looked up as
F-rows, D is the D-rank of the first row, and d is the word length so far on the lane's word stack. The roots are
the domain gaps (a, b-a, D(a), 0). Per event:

```
q   = lookup(z)                      # idx6 + one 8-wide pend compare (window always sufficed)
pe  = pend[q];  r = rec[q]
copy16(word + d, chain + r.choff)    # blind 16-B copy; len > 16 is a rare loop
t   = min(h, pe - z)                 # the part inside q: exact split, no margin bookkeeping
if t < h: push (z + t, h - t, D + t, d)        # remainder at the same depth (split; re-looked-up = a full event)
d2  = d + r.len;  z2 = z + r.zadd
if r.leaf: emit band (D, t, I = z2, word[0:d2]); pop next node or take the next root
else:      continue with (z2, t, D, d2)
```

- **Splits** are exact at F-piece ends. A rigid part moves through its whole chain in one record.
- **Root-level splits** are the segments (component ∩ F-piece). A literal segment is a leaf at depth 1, so the
  segment walk and literal bands are part of the same kernel.
- **Order.** DFS is LIFO with the lower part continued first, so leaves come out in D order. word[0:d] is never
  overwritten below depth d while its subtree is pending.
- **Word.** The band word is the stack prefix, written once per band. There is no intermediate word
  concatenation, unlike Open's puts (32.9M put bytes x1).
- **I-rank of the successor.** I = z2 = (row in the R-block) + pI - pstart. This is the I-rank of LF(x') for the
  next R row x'; the band maps [D, D+t) onto [I, I+t).
- **Lanes.** K = 8 to 16 independent lanes run in one thread. Each lane holds (cur, a pending stack of at most 26
  nodes as observed, a word stack). An idle lane takes the next root in row order and, once the roots run out,
  steals the bottom of the deepest stack.
  - Chunking is never needed. Roots and stolen subtrees are disjoint itinerary sets, so **0 extra bands**.
- **Fused wiring (variant).** Open's wiring is links[dst+i] = code<<bits | Q_a[next] (open-structure 1.6). It is
  a function of (D, t, I, code). A leaf can write it in place as links[D+i] from Q[I+i]: D-ordered, sequential
  writes and one jump per band into Q. This removes the band-list round trip.

## Exactness

- **Law.**
  - For every itinerary prefix pi = (domain gap, P_0, ..., P_j), the set C(pi) of R rows following it is an
    interval. On C(pi), y_j is a translation. Proof by induction: the intersection of two intervals, then the
    preimage of an interval under a translation restricted to an interval.
  - Open's bands are exactly the full-itinerary classes, with the F-bucket cut supplied by R-blocks. This is the
    order-invariance law that R2 streaming-induction also uses. It is verified here by exhaustive equality, not
    proved for Open's elimination.
  - V0 enumerates each class from its first row by the min-margin rule. FT's nodes are the cylinders restricted to
    a root, and its leaves are the classes.
  - Both terminate: internal FT nodes below the roots are disjoint sets of thick rows, so there are at most n - m
    of them.
- **Checks.** Each check is an equality of the full band list (D-start, width, I-start, word including the bucket
  byte) against `verify.py`'s Open replay.
  - V0 and FT are equal on **40/40 blocks**:
    - P8's blocks 47, 120, 194, 305, 359, 367;
    - fit blocks 7, 11, 29, 40, 75, 108, 126, 139, 145, 160, 166, 176, 200, 214;
    - held-out blocks 221, 254, 263, 268, 274, 289, 303, 309, 339, 365, 375, 379, 407, 421;
    - blocks with p inside a thick run: 54, 63, 101, 216, 231, 303, 415.
  - Band counts equal `block-costs.tsv` on every block. P9 independently reports native V0 exact on 233/233.
  - Synthetic columns (n <= 160, alphabet 1 to 4, LIMIT 1 to 16, random p; brute force from psi):
    - V0: 6,000 columns, 0 mismatches against Open and the explicit itinerary (`synth.txt`).
    - FT: 9,000 columns, 0 mismatches (`synth_ft.txt`), including 8,274 multi-cycle columns and 5,530 columns with
      R-free cycles (261,249 cycles).
- **Counterexample (why the rule is the itinerary, not the word).** Merging on equal word and consecutive I-start
  ((W,G)-maximal pieces) is coarser than Open's bands in 4 of the 6,000 synthetic columns, by one band each, all of
  them multi-cycle. Open keeps the itinerary classes.
- **P8's per-block differences** (`p8diff.jsonl`): 1307 against 1314 on block 47, 3229 against 3230 on 194 and
  3503 against 3504 on 305; 0 on 120, 359 and 367.
  - Every one is a w = 2 band whose last F-rows straddle adjacent F-buckets (byte pairs such as [74,75]).
  - band_sim.py's merge test checks parallel paths and bytes up to j = w-2 but not the bucket at the last step.
    That check is the R-block end term above.
  - No case occurs where the exact rule merges and the screen breaks.
- **Primary row.** p is in R. The fragments around p stay thick, and LF(p) becomes a width-1 R-block between their
  images. This was exact on all 7 blocks with p inside a thick run.
- **Wrap-around.** psi acts on rows, so there is no text-index wrap. The tour from the mark is downstream and
  unchanged.
- **Periodic and multi-cycle blocks.** R-free cycles are never entered, just as Open's selfClose pops them, and the
  bands stay identical (5,530 synthetic columns).
  - A free self-check: the sum of t over parts landing in strip pieces equals n - m iff no R-free cycle exists.
    Otherwise route as today under the R1 contract: one period plus copies, through the existing fallback.
- **RLE1, CRC, malformed input.**
  - The bands are identical, so links, tour and output are identical, and RLE1 seams and CRC are checked as today.
  - FT reads only runs and p through Pass 1, and a bad origPtr is rejected there as today.
  - Any L gives a permutation, so every loop is bounded by n - m. Stack and word buffers grow with bounds checks.

## Counts

Commands are listed under Replay. All ratios are pooled over 40 blocks. x1 values are ratio projections unless
marked exact.

| quantity | 40 blocks | x1 |
|---|---:|---:|
| n / m / bands | 35,999,613 / 4,429,149 / 142,867 | 209,697,662 / 26,567,581 / 827,858 (exact) |
| P8 steps sum(w_B - 1) | 1,943,404 (0.439 m; per block 0.165-0.713) | **11,244,755 = 0.423 m (exact, R2/P9)** |
| rigid steps | 1,085,350 (55.85%) | 56.3% (P9 native) |
| V1 super-steps | 873,601 (0.4495 of steps; per block 0.387-0.517) | 5.055M |
| FT internal nodes (interval steps) | 961,947 (0.495 of steps) | 5.566M |
| **FT events below the roots** | **441,230 = 0.227 of steps = 0.505 of V1 = 0.950 of Open's 464,670 elimination steps** (per block 0.75-1.31) | **2.553M** (2.534M by Open steps, 2.647M by m) |
| FT root events (domain gaps) | 94,464 = 1.0267 x derived | 516,780 |
| FT kernel events, all (below roots + remainders + roots + root remainders) | | **3.372M = 1.26x Open's 2,668,970 steps** |
| FT lookups / chain-into-R events | 97.3% / 2.7% (6 blocks) | |
| splits / extra children | 20,471 / 30,025 | 0.118M / 0.174M |
| segments / literal (= literal bands) | 112,842 / 79,070 | 0.645M / 458,991 (exact) |
| FT leaves = non-literal bands | 63,797 | 368,867 (262,001 short + 106,866 long; exact) |
| F-pieces / R-blocks / rigid fragments | 221,720 / 89,650 / 101,150 of 132,070 (76.6%) | 1,299,633 / 544,612 (exact) / 0.578M |
| max pending stack / max depth / longest root | 26 nodes / 8,692 B / 4,833 events | |
| lookup window (V0 branching lookups, 40 blocks) | idx6 (n/64): scan 0 78.4%, >= 8 0.000%; idx7: >= 8 0.029%; idx8: >= 8 1.46%; move-structure scan from first[f]: >= 9 on 19.75% | idx6 needs no balancing |
| suffix memo (V0) | perfect memo saves 18.4% of steps, single-slot 8.2% | rejected: a memo write per step |
| distinct long words / long bands | 0.611 | dedup is a memory saving only |

**Sharing.** FT shares 50.5% of the per-band spelling steps: 5.57M internal nodes against 11.24M steps. R2's
backward tower shares 17.7% (9.25M floors), and its compressed events (roots included) number 6.04M against FT's
3.37M kernel events (2.55M below the roots).
Prefix sharing from the domain side is about 3x suffix sharing from the image side (`prefix8.jsonl`: -48%
against V1 on 16 blocks).

**Lanes** (round model: cost per round = max(latency, busy lanes x c)).
- FT, K = 8 (16 blocks, 165,268 events; `agg_ftl16.txt`):
  - roots in row order: +3.8% to +9.5%;
  - longest-work-first (an oracle order, `seg_tall`): +2.1% to +4.5%;
  - ideal stealing: +0%;
  - worst block without stealing: 1.6x (block 47, where one root has 1,157 of 3,610 events).
  - The critical path is at most 1,092 events.
- V0 and V1 (8 to 24 blocks; `lanes2_24.jsonl`, `lanes2_cmodel.txt`, `lanes3.jsonl`):
  - Row-order segment tasks: drain penalty +6.5% to +65% (c = 3.19 down to 1.5 ns, latency 6 to 9 ns).
    Tallest-first: +4.4% to +34.6%.
  - Chunking every H rows (H = 64, 32, 16, 8, 4) creates extra bands at the edges: +8.6%, 22%, 58%, 130% and 277%
    of non-literal bands, and +16%, 37%, 85%, 178% and 367% super-steps.

## Charged budget (x1 pf, 10T, map/prices.md s4; `price.py` -> `price.txt`)

**FT Tier B.** Every line is charged, and the event is priced by the conditional allowance A-ev.

| op | count | ns | ms | price row |
|---|---:|---:|---:|---|
| strips bucketed by byte (F order) | 755,021 | 4.1 | 3.10 | radix_pass_8b i9p:5111-5118 |
| F-piece records [A5] / idx6 fill loop [A5] | 1,299,633 / 1,299,633 | 0.52 / 0.52 | 0.68 / 0.68 | word_copy_le16 i9p:4975 |
| idx6 entries (n/64 x 2 B) | 6.55M B | 0.006 | 0.04 | seq_read_l1l2_byte i9p:4874 |
| rigid test (idx entry + pend window) | 755,021 | 0.67 + 1.33 | 1.51 | rand_hop_mlp_open_l1 i9p:4954 + rand_hop_mlp_open_l2 i9p:4961 |
| rigid-chain precomposition (memo hop + string) | 578,346 | 3.91 + 1.02 | 2.85 | rand_hop_l2_128k i9p:4912; word_copy_le64_avx2 i9p:4996-5004 |
| **setup** | | | **8.85** | |
| events below the roots (lookups + chain-into-R) [A-ev] | 2,553,000 | 6.19 | 15.80 | elim_step_l2_prod i9p:5012 |
| split remainders below the roots, as full events [A-ev] | 174,000 | 6.19 | 1.08 | elim_step_l2_prod i9p:5012 |
| root events (domain gaps, same kernel) [A-ev] | 516,780 | 6.19 | 3.20 | elim_step_l2_prod i9p:5012 |
| root-level remainders (segments - domain gaps), as full events [A-ev] | 128,220 | 6.19 | 0.79 | elim_step_l2_prod i9p:5012 |
| chain-string pushes (one 16-B copy per event) | 3,372,000 | 0.52 | 1.75 | word_copy_le16 i9p:4975 |
| mispredicts: every band end + every split [A4'] | 1,074,078 | 3.65 | 3.92 | branch_miss i9p:5146 |
| lane drain +3.8% (K = 8, roots in row order) | 128,136 | 6.19 | 0.79 | ftlanes model |
| **walk** | | | **27.34** | |
| band records (D order) + inline16 words [A5] | 1,089,859 | 0.52 | 0.57 | word_copy_le16 i9p:4975 |
| LONG: hash / probe / compare+copy | 10.24M B / 106,866 / 10.24M B | 0.0624 / 0.67 / 0.017 | 0.88 | crc_pclmul s5 1T [A6]; i9p:4954; i9p:4989 |
| **bands** | | | **1.45** | |
| **FT Tier B total** | | | **37.64** | vs 39.79 pf: **margin 2.15 (0.27 bar)**; vs Open 47.84: **saving 10.20** |

**Conditional allowances** (labelled):
- **A-ev:** one FT event, all-in on i9 at 10T, costs at most one production Open elimination step excluding put
  (6.19 ns).
  - The event kernel has about 20 to 30 instructions, three dependent loads (idx6 in L1, the pend window in L1/L2,
    the record in L2), a branchless min, and no 3-way width compare.
  - P9 measured its relative, the scalar P8 step, at about 17 cycles on the VM (7.1-7.9 ns all-in with 8 lanes).
- **A5:** a record store of 16 B or less is priced as word_copy_le16 (R2 convention).
- **A6:** LONG hashing uses the crc_pclmul 1T price, as in R2.
- **A4':** mispredicts are charged for every band end and every split, on top of A-ev.
- **Drain:** the lane-drain model (+3.8%, roots in row order; stealing would remove it).

**Break-even.**
- Holding every other line fixed (15.97 ms over 3.372M events), FT meets the budget at an event price of
  **6.80 ns** (1.10 x elim_step_l2_prod). It reaches parity with Open at **9.10 ns**.
- Events below the roots projected at 2.534M to 2.647M give Tier B of 37.52 to 38.24 ms.
- Unpriced refinements, worth up to about 1.8 ms:
  - chain-into-R events are free with precomposed records (-0.43);
  - remainders carry their known next piece q+1 and skip the lookup (about -0.6);
  - stealing at drain (-0.79).

**Other tiers** (`price.txt`):

| tier | event priced at | FT total (ms) | vs Open 47.84 |
|---|---|---:|---:|
| B' | elim_step_l2_v6, 4.5 ns (i9p:5019) | 31.72 | saving 16.12 |
| C | Open's full elimination step incl. puts, pf 11.00 (i9f:162), with bands at Open's seal prices (9.3 / 18.5, i9p:5061-5068) | 61.71 | fails |
| A (P8/R2 convention: one MLP hop per event, table at the strip floor, finish at the seal floor) | 1.33 ns | 15.27 | ranking only |
| at Open's floors | elimination floor 5.33 per event | 35.59 | worse: Open's floors total 25.01 |

- Tier A compares with R2's tower at 23.77, P8 exact at 25.74 and V1 at 17.51. It is for ranking only, because
  P9's addendum found one-hop allowances realised at 10 to 16x in scalar code.
- At floors, FT does not beat Open. Its gain is structural only against Open's measured put and seal work: about
  12.8 ms of puts inside elimination's 29.35, plus the 9.67 seal. FT replaces those with 1.75 ms of pushes and
  1.45 ms of band writes. Its kernel event count is 1.26x Open's steps.

**V1 Tier B** at the same allowance: 56.01 ms. The break-even is 3.68 ns per dependent event, against P9's measured
scalar step of 8 ns or more on the VM. V1 is dominated by FT and stays inside P9's STOP.

**Fused wiring** (ThinQ+Strips->Links 48.78 pf). Pricing FT's leaf-time links at Open's wiring (8.99) leaves the
margin at 2.15. The band-list round trip it removes (about 0.4 to 0.9 ms) is unpriced.

## Verdict

**CONDITIONAL** (FT). The scope:
- Strips->Bands at LIMIT 16, with bands byte-identical to Open's and wiring unchanged or fused at leaf time.
- The condition is A-ev: an FT kernel event of 6.80 ns or less all-in on i9 at 10T. Tier B assumes 6.19 ns, which
  leaves 10% headroom.

V0 is exact but not survivable at its price. V1 is STOP: dominated by FT, with a 3.68 ns break-even that P9's
measured scalar step already exceeds. The P8 screen discrepancies are explained: bucket straddles at the last step.

**Changed premise against P9's STOP.** P9 stopped per-band-start simulation, which does one dependent lookup per
word byte (12.07M). It equated sharing with "interval processing, i.e. elimination itself". FT is interval
processing in the forward direction with:
- 3.37M kernel events, 3.6x fewer than word bytes;
- no word algebra, because words are DFS stack prefixes written once;
- no arena top/bot pairing and no seal;
- no balanced move structure, because the idx6 window always sufficed.

Below the roots its event count matches Open's elimination steps (0.95x); with roots and remainders it is 1.26x.
So it is a construction representation change whose saving rests on a per-event price (no puts, no seal), not on
fewer events.

**Single most informative next step.** Add a Cand `ftower` to the principal's native lane (`harness/src/bin/lane.rs`):
- reuse fsim's piece index and exact checker;
- build idx6 and 8-wide pend windows, 8-B precomposed records and per-lane DFS stacks;
- run 8 lanes with roots in row order and steal-at-drain.

Run `lane check` for 233/233 equality, then the paired `stage` timer. The decisive number is B us/block against
Open's replaced share of 205-300 us/block on the VM, a reject-only test. There are about 14.5K kernel events per
block. Assuming setup of 60 us/block or less on the VM, B stays under Open's share while an event costs 10-17 ns
or less. The i9 break-even is 6.80 ns per event.

## Native-lane specification (for that measurement)

- Per block: `pend: Vec<u32>` (P + 8 entries, the last 8 being u32::MAX), `rec: Vec<u64>` (zadd: i32 |
  choff:24 | len:7 | leaf:1), `chain: Vec<u8>` (+16 pad), `idx6: Vec<u16>` (ceil(n/64) entries), and the
  domain-gap list from Pass 1's strips.
- Build:
  1. Radix-bucket strips by byte.
  2. Emit pieces per bucket: an R-block before, between and after the strip images when nonempty, pI running.
  3. Fill idx6.
  4. Rigid test per strip.
  5. Memoised record resolution with a visit mark.
- Lane state (16-B node): `{z: u32, h: u32, D: u32, d: u32}` (D = D-rank of the first row, d = word depth) +
  pending `[Node; 64]` (spill to Vec) + a word buffer (grown to max depth + 16).
- Kernel: the pseudo-code above, interleaved over K lanes in one thread with branchless min and select.
  - `lookup`: `_mm256_cmpgt_epi32` on bias-flipped u32, then `movemask`, then `popcnt`.
  - Leaf: emit (D, t, I, code) and, optionally, the fused links.
- Checks: debug-assert that the sum of t over strip parts equals n - m on blocks without R-free cycles, and
  compare against Open's `invert_runs` in `lane check`.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim
python3 fsim.py 47 120 194 305 359 367 > p8blocks.jsonl          # V0 vs Open replay + tsv
python3 fsim.py full 47 120 194 305 359 367 > full_p8.jsonl       # likewise full_fit6/held6/fitR8/heldR8/pthick6 (ids above)
python3 agg.py full_p8.jsonl full_fit6.jsonl full_held6.jsonl full_fitR8.jsonl full_heldR8.jsonl full_pthick6.jsonl > agg40.txt
python3 fsim.py kern <40 ids, <= 8 per call> > kern40.jsonl; python3 agg_kern.py kern40.jsonl > agg_kern40.txt
python3 p8diff.py 47 120 194 305 359 367 > p8diff.jsonl
python3 synth.py 3000 7; python3 synth.py 3000 11                  # -> synth.txt
python3 ftower.py <8 ids> (x5) > ft_[a-e].jsonl; cat ft_[a-e].jsonl > ft40.jsonl; python3 agg_ft.py ft40.jsonl kern40.jsonl > agg_ft40.txt
python3 synth_ft.py 3000 7; python3 synth_ft.py 3000 11; python3 synth_ft.py 3000 23   # -> synth_ft.txt
python3 ftlanes.py 47 120 194 305 359 367 200 176 > ftl_a.jsonl; python3 ftlanes.py 7 126 160 40 339 254 289 309 > ftl_b.jsonl
cat ftl_a.jsonl ftl_b.jsonl > ftl16.jsonl; python3 agg_ftl.py ftl16.jsonl > agg_ftl16.txt
python3 lanes2.py <ids> > lanes2_24.jsonl; python3 lanes3.py 3.19 7.3 <ids>; python3 prefix.py <ids> > prefix8.jsonl
python3 price.py > price.txt
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 RigidMargin.lean
```
