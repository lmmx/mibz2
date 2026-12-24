# R3 check: forward-band-sim (adversarial, independent)

Status: FINAL (2026-12-24). Build-free. Checker's scripts and raw outputs: `rounds/R3/checks/forward-band-sim/`.

**Verdict: CONDITIONAL is upheld, but the margin is close to zero and the condition is close to the allowance itself.**

- **Exactness holds.** I wrote my own implementation of FT's specified record kernel from runs + p and found no
  counterexample. It was exact on all 233 Open blocks end to end (tour + RLE1 + CRC), on 699 alternative primaries,
  and on 834,133 exhaustive and adversarial (L, p, LIMIT) cases. The candidate itself had tested only the
  piece-by-piece tower, never the record kernel.
- **The counts are confirmed, and the exact counts are lower than projected.** FT runs 3,204,281 kernel events
  x1, against 3.372M claimed. That is 1.20x Open's elimination steps, not 1.26x.
- **Charging is incomplete.** FT emits bands in D order, but the shipped wiring needs seal order: 1.66 ms. The root
  list adds 0.39 ms, the idx6 fill loops 0.51 ms, the memo control flow a net 0.10 ms, and LONG bands at Open's
  measured increment 0.10 ms. These are partly offset by the exact counts (-1.05 ms).
- **Corrected FT Tier B is 39.34 ms x1 pf, against the 39.79 Strips->Bands budget.** The margin is +0.45 ms
  (0.06 bar), or 38.23 ms and +1.56 ms (0.19 bar) if the monotone rigid test is priced sequentially. The break-even
  event price is 6.32-6.66 ns, against A-ev's 6.19 ns; the candidate claimed 6.80.
- **The measured relatives (P9 floor2, P10 prb) put a scalar realisation at or above the VM paired-ratio
  threshold.** The live condition is therefore a SIMD or branch-free event kernel, which has not been measured.
  The expected value is at most about 0.2 bar.

## Question

R3 forward-band-sim claims:
- P8's serial simulation (V0) is exact;
- V1 (rigid super-steps) is STOP;
- the forward interval tower (FT) is exact and CONDITIONAL, with Tier B 37.64 ms against Strips->Bands pf 39.79.
  The margin is 2.15 ms, the break-even 6.80 ns/event, and the allowance A-ev is 6.19 ns (elim_step_l2_prod,
  i9p:5012).

The checker tried to refute three things:
1. exactness;
2. the decisive counts, on blocks the candidate did not use;
3. the charging, from runs + primary only, priced with cited rows against the right hole.

## 1. Exactness: CONFIRMED (no counterexample)

### Implementation

The candidate's scripts never ran the mechanism as specified. `ftower.tower` steps piece by piece, and `fsim`
counts events. What exists only as specification is:
- the precomposed records (zadd, leaf, chain bytes);
- the idx6 window used at root and remainder lookups;
- the re-looked-up remainders (z+t, h-t, D+t, d);
- leaf emission at I = z2.

`ftk.py` is the checker's own implementation, in pure Python over runs. It never uses LF, psi, sa or T inside the
mechanism. It builds:
- the split pieces;
- the strip list (pos, c, w, tb) with a per-byte running counter, and fimg = C[c] + tb + thb;
- R-blocks per bucket, with pI running;
- idx6[b] (the piece holding row 64b) and the 8-wide pend window, with a fallback;
- the rigid test, and memoised records with an in-progress mark;
- domain-gap roots with D-ranks;
- the kernel, line for line as in the candidate's pseudo-code.

The reference is an Open replay mirrored from `map/open-structure/verify.py`. It was validated here against
`block-costs.tsv` on 10 columns (steps, puts, put_bytes, bands, short, long, init/final nodes, strips, m) on all
233 blocks.

### Results

| family | cases | mismatches | notes |
|---|---:|---:|---|
| captured blocks, all 233 Open blocks (8 per run) | 233 | 0 | Bands equal the replay, and the replay equals block-costs. The runs-only table equals LF. The tour from D(p) through FT's bands equals T. RLE1 + CRC-32 equals the stored CRC. |
| fresh blocks (fit 3, 61, 136, 186; held-out 233, 280, 332, 395) | 8 | 0 | `fresh_a.jsonl` |
| alternative primaries (first / middle / last row of each block's widest thick run) | 699 | 0 | exercises the p-split; only 7 blocks have p inside a thick run, and the candidate used all of them |
| every string over 2 letters to n=13 and 3 letters to n=8, every p, LIMIT 1-3 | 811,266 | 0 | compared with Open's replay AND a brute-force psi first-return oracle (word and I-rank of every row) |
| random columns n<=400, alphabet 1-6, LIMIT 1-16 | 8,000 | 0 | 1,763 cases use the window fallback |
| periodic T = u^k (k 2..40), every row of origPtr's tie group, LIMIT 16 and 3 | 14,826 | 0 | R-free cycles |
| malformed: a^17 b (p=17) and a^40 (all p) | 41 | 0 | the R2-check hang case |

Across the exhaustive and adversarial set:
- 199,190 cases contain rigid cycles. With the candidate's specified visit mark the memo terminates on all of them;
  a plain `while not done` memo, like `fsim.variants`, would hang.
- 243,303 cases contain R-free cycles, all handled as Open's selfClose handles them.

### Proof review

The interval law holds: each cylinder of the itinerary inside a root is an interval, and y_j is a translation on it.
"Open's bands = full-itinerary classes" remains checked rather than proved, now on 834K more cases.

### Spec defects (none affects the bands)

1. **The "free self-check" misfires on every valid block.** The claim is that the sum of t over parts landing in
   strip pieces equals n - m. Under the record kernel this fails: on block 3 the sum is 360,652 against
   n - m = 787,930, and on block 233 it is 356,788 against 815,211 (`selfcheck.py`). It holds only when each t is
   weighted by the number of strip pieces in the record's chain. Implemented as written, it would send every block
   to the fallback. It is not needed for exactness and should be dropped or weighted.
2. **"The idx6 window always sufficed" is false at x1.** There are 10 overflows on blocks 159, 165, 239, 277, 278
   and 376, all in the rigid test and root-remainder lookups, which the candidate did not measure. The specified
   fallback loop is required, and its cost is negligible.
3. **The pieces and R-blocks figures are mislabelled.** The candidate gives 1,299,633 pieces, 544,612 R-blocks and
   516,780 roots, labelling the 544,612 "(exact)" (its line 206). The exact figures are:
   - pieces: 1,272,957 (equal to P9.3's native count);
   - R-blocks: 517,936;
   - domain gaps (roots): 544,612.

   The candidate's 544,612 is the domain-gap count, and its derived 503,341 is the unbucketed image-gap count.
   `gaps_check.py 3 233 395` shows init_nodes = strips + domain gaps + unbucketed image gaps exactly on each block,
   and x1 1,802,974 = 755,021 + 544,612 + 503,341. So the candidate's root estimate (503,341 x 1.0267) is an
   artefact of the swap, and the true root count is 5.4% higher.

## 2. Counts: exact x1 over all 233 Open blocks (`agg_all233.txt`)

| quantity | candidate (40-block projection) | exact x1 |
|---|---:|---:|
| bands / literal / short / long | 827,858 / 458,991 / 262,001 / 106,866 | same |
| P8 (V0) steps | 11,244,755 | 11,244,755 |
| root events (domain gaps) | 516,780 | **544,612** |
| root-level remainders | 128,220 | **108,050** |
| below-root continuation lookups | (2.553M incl. chain-into-R) | **2,376,423** (+90,955 chain-into-R leaves need no lookup) |
| below-root remainders | 174,000 | **175,196** |
| **all kernel events** | 3,372,000 (1.26x Open steps) | **3,204,281 (1.2006x Open's 2,668,970)** |
| split outcomes (pushes; one mispredict each in A4') | 246,220 | **283,246** |
| strips / pieces / rigid | 755,021 / 1,299,633 / 578,346 | 755,021 / **1,272,957** / 579,899 (76.8%) |
| memo walks (F order), length >= 2, already-resolved skips | - | 393,781, 84,218, 186,118 |
| idx6: pieces with > 4 entries / entries beyond 4 | - | 119,899 (9.4%) / 1,956,665 |
| bands emitted out of seal order (adjacent I-descents) | not reported | **191,523 of 827,625 pairs (23.1%)** |
| window scan at continuations: 0 / <=2 / >=8 | 78.4% / - / 0 | 72.2% / 97.1% / 0 |
| max stack / max word depth / chain max / chain copies > 16 B | 26 / 8,692 / 43 / 0.06% | 11 / 8,693 / 45 / 2,014 (0.063%) |
| max pieces per block | 9,162 | 8,802 (u16 ids hold) |

## 3. Charging

### 3.1 What the candidate did not charge

1. **Seal-order interface: +1.66 ms.** Strips->Bands with wiring unchanged needs bands in seal order.
   - The shipped wiring (`src/open.rs:1858-1932`, `wire_fwd_edges`) walks `bands[cursors[a]..cursors[a+1]]` per
     byte.
   - `Band(u64)` packs (end:20, dst:20, code:24) with no start (`src/open.rs:80-101`); a band's span is
     end - previous end.
   - Each byte's thin queue is a chunk list (CHUNK = 1008, linked by `Spill::next`) read strictly in order by
     `ReaderOf::wire`, with epochs from `Spill::cuts` (`src/open/outq.rs:1-20, 1085-1135`).
   - FT emits bands in D order, interleaved across lanes, and 23.1% of adjacent pairs descend in I.
   - The cheapest reorder found is a branch-free bitmap rank-scatter:
     - a bit-set per band: 0.67 ns (i9p:4954);
     - an m/64-word prefix popcount: 0.296 ns/word (psum_avx2, s5 1T);
     - a rank read plus scatter of the 8-B record: 0.67 + 0.52 ns (i9p:4954, i9p:4975).
   - A radix sort would cost 6.79 ms (2 passes x 4.1 ns, i9p:5111-5118).
   - The alternative is fused wiring: a chunk-directory seek per band, 2 x 0.67 ns = 1.11 ms. It moves the body
     into ThinQ+Strips->Links (pf 48.78, holes-output.txt:190), where the margin is +1.00 ms (price_check C).
2. **Root list: +0.39 ms.** Domain gaps (a, h, D) were built by Open's arena, which FT replaces. 28% of strip
   boundaries have an empty gap, so branchy skipping would cost more than the 0.39 ms of branch-free compaction
   (755,021 x 0.52, i9p:4975).
3. **idx6 fill loops: +0.51 ms.** 119,899 pieces need more than 4 entries. That is one mispredict each
   (3.65, i9p:5146) plus 1.96M extra entries at 0.017 ns/B (i9p:4989). The candidate charged one 0.52-ns store per
   piece.
4. **Memo control flow: net +0.10 ms.**
   - The specified memoised walk has a walk-or-skip test, whose minority outcome (the 186,118 skips) mispredicts,
     and an exit mispredict on each of the 84,218 walks of length >= 2. That adds 0.99 ms.
   - This is offset by pricing the first hop of each walk as an MLP L2 hop (1.33, i9p:4961). Only 186,118 hops are
     dependent at 3.91 (i9p:4912); the candidate priced all 579,899 hops at 3.91.
5. **LONG bands at Open's measured seal increment: +0.10 ms.** The increment is 18.5 - 9.3 = 9.2 ns per long band
   (i9p:5061-5068), against the candidate's itemised 8.28 ns, which has no entry, dedup or loop-exit mispredicts.
6. **In the candidate's favour: -1.05 ms.** The exact kernel event count removes the double-counted chain-into-R
   leaves, at A-ev with drain. The exact pushes add +0.14 ms of split mispredicts.

The rest was checked and found charged or negligible:
- lane edges: roots and stolen subtrees are disjoint, so there are 0 extra bands; drain is charged at +3.8%;
- the window fallback;
- chain copies over 16 B;
- primary row and periodic blocks: no extra work;
- RLE1/CRC: downstream and unchanged, confirmed by the CRC on 233/233.

### 3.2 Corrected Tier B (`price_check.py` -> `price_check.txt`; prices.md s4, 10T)

| tier | x1 ms pf | vs Strips->Bands 39.79 | break-even event price |
|---|---:|---:|---:|
| candidate | 37.64 | +2.15 | 6.80 ns |
| A: candidate structure, exact counts only | 36.59 | +3.20 | - |
| **B: exact counts + missing charges, rigid test at the candidate's MLP price** | **39.34** | **+0.45 (0.06 bar)** | **6.32 ns** |
| B-seq: as B, with the monotone rigid test at 0.52 (i9p:4975) | 38.23 | +1.56 (0.19 bar) | 6.66 ns |
| C: fused wiring, ThinQ+Strips->Links 48.78 (Open wiring 8.99 + seek 1.11) | 47.78 | +1.00 vs 48.78 | - |

Open parity is at 8.74 ns/event. On direct (42.67), scaling A-ev by Open's own direct/pf step ratio (12.24/11.00)
leaves about +1.0 ms. R2 cut-orbit-bands' checked Tier B is a central 38.6 ms, so FT does not dominate it once both
are corrected.

## 4. Realisation evidence and the native-lane rule

**The decision rule in the candidate's file is wrong.** It reads "B under Open's share of 205-300 us/blk; event
10-17 ns". That is parity, not the bar. The paired-ratio rule (prices.md s6) rejects unless
B_FT(all-in, including setup, roots and reorder) <= 39.79/47.84 = **0.832 x Open's replaced share in the same
interleaved rounds**. That is 196 us/blk at P10's 236, and 171-250 across P9's range.

**A scalar realisation is very likely VM-rejected.** A lower bound from measured relatives:
- 13,752 events/blk x 7.9 ns (P9 floor2: a bookkeeping-free dependent step with a branchless window, best lane
  count; every FT event contains at least such a lookup);
- plus 3,553 bands/blk x one mispredict, about 8.5 ns on the VM (17.8 cycles from prices.md's branch_miss row,
  i9p:5146, at the VM's 2.1 GHz from P9; a derived figure, not a measurement);
- plus 39 us/blk for the pieces table (9 ms x1, measured in P9.3);
- total **178 us/blk**.

That is before idx6, the rigid test, records, split pushes, chain copies, band records, LONG and the reorder, so
only 18 us/blk would remain for all of them. P10's prb, a scalar band-for-band kernel with a branchless window,
measured B 256-258 us/blk. All-in that is 311-331 us/blk, or 1.32-1.40x Open's replaced stages, at about
25-40 ns of handling per band.

The live condition is therefore a SIMD or branch-free FT kernel, the escape P10 names ("batch band records
branch-free"). P10's SIMD estimate for its analogue was break-even.

## Verdict

**CONDITIONAL** (corrected and narrowed), with this scope:
- Strips->Bands at LIMIT 16;
- Open-identical bands, delivered in seal order (or fused wiring in ThinQ+Strips->Links);
- an FT kernel event at <= 6.32-6.66 ns all-in on i9 at 10T. That is 2-8% above A-ev, not 10% headroom.

V0 is exact and STOP (P9). V1 is STOP, dominated by FT.

FT is the same family as P9.3 and P10: a band-for-band construction at 1.20x Open's step count, saving only by
per-event price. Its corrected ceiling is at most about 0.2 bar. Park it with those CONDITIONALs behind structural
leads.

**Strongest objection.** The whole saving rests on A-ev, the price of an event in a kernel that has never been
built. Every measured relative lands near Open's replaced stages, not 17% under them. With exact counts and the
omitted seal-order interface, root list and idx6 loops, the margin at A-ev is only 0.45-1.56 ms.

If the native lane measures FT, it must:
- include the reorder (or the fused seek);
- use the 0.832 x Open threshold;
- reuse `ftk.py` as the exactness reference for the record kernel.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim
python3 run_blocks.py 3 61 136 186 233 280 332 395 > fresh_a.jsonl; python3 agg.py fresh_a.jsonl
while read ids; do python3 run_blocks.py $ids; done < all233/batches.txt > all233.jsonl  # 30 runs of <= 8 ids, ~0.5 s/block
python3 agg.py all233.jsonl > agg_all233.txt
python3 exhaust.py 11 7 4000 23 > exhaust_11_7.txt; python3 exhaust.py 13 8 8000 29 > exhaust_13_8.txt
python3 selfcheck.py 3 233; python3 gaps_check.py 3 233 395; python3 price_check.py > price_check.txt
```
