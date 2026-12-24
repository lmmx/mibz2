# R1 / cut-orbit-copy-lengths: copy lengths from backward orbits of cut points

Status: **COMPLETE** (checkpoint 4, 2026-12-24; self-checked). Build-free. Verdict: **STOP** (scoped below).
Scripts, raw outputs and the Lean file: `rounds/R1/cut-orbit-copy-lengths/` (this file's directory).
Sample "S23" = 23 distinct blocks = census-tour S12 (fit 47,120,194,85,5,41; held-out 359,367,305,321,399,387)
plus open-structure's 12 (fit 1,34,69,110,148,184; held-out 218,255,291,332,369; 399 is shared):
m = 2,545,233, n = 20,699,742. Pins: master 9792490c captures/loader as in BRIEF; prices as in map/prices.md.
sa, lcp, T were used only to MEASURE (twin tests, word equality); the priced mechanism uses wired links only.

## Question

In an interval exchange two points share a k-step itinerary unless a discontinuity of the k-th iterate
separates them, and those discontinuities are backward orbits of the original cut points. Can the co-travel
(copy) length of every retained row with its R-neighbour be derived from the backward orbits of the ~#bands cut
points of pi_R, in band space, cheaply enough to feed a copy consumer that keeps the tour state by translation,
within the Links -> Output budget (90.61 ms pf, i.e. net saving >= the 8.05 ms bar)? How does it compare with
twin copies (#283), whose per-visit probing failed?

## Mechanism (exact)

Notation (map/census-tour s1, forward return word): R = Open's retained rows, R-order ranks a in [0,m),
pi_R = forward first return as an R-rank self-map, W(a) its return word. Pair (a, a+1) is a **twin** iff
W(a) = W(a+1) and pi_R(a+1) = pi_R(a) + 1. **Cut set** B = {a : not twin(a)} U {m-1}; |B| = P_1.
**Co-travel length** lam(a) = min{k >= 0 : pi_R^k(a) in B} (TwinChain.lean: `twin_chain`, `cotravel_stops`).
A **strand** is a maximal chain of twin pairs (a_0,a_0+1) -> ... -> (a_lam, a_lam+1) (a_lam in B); its lower
orbit a_0..a_lam and upper orbit (+1 translate) are both contiguous stretches of the tour; a_0 is a **start**
(twin, and no twin pair maps onto it).

**The task's form (backward orbits to depth D).** From each cut b, walk preimage pairs (pi_R^-1 b, pi_R^-1 b + 1)
while they are twin pairs mapping onto the current pair, to depth D. Work W(D) = sum_b min(D, s_b + 1) pair-steps
(s_b = strand length ending at b); it resolves exactly the pairs with lam <= D.

**Strongest member (what is priced).** Constructor in band space, then a strand-start copy consumer:
- C1 twin bits, fused into wiring: inside a band the code is shared and pi_R-adjacency is "consecutive queue
  entries" (Q_c[k+i+1] = Q_c[k+i] + 1); at band boundaries only literal codes compare (other codes are treated as
  non-twin: <= 15,604 pairs on x1, census-tour s2.3, conservative and exact).
- C2 start detection, fused into wiring: reached[Q_c[j]] for slot pairs (j, j+1) in one band with consecutive
  queue entries; start = twin and not reached (bitmaps, m bits).
- C3 interval walk: groups = maximal runs of consecutive start pairs; one hop maps a group [u, u+k] to
  [pi_R(u), pi_R(u)+k] (one link load) and splits it at breaks (bit scan); each strand that ends writes
  (lam_s, bytes_s = sum of its word lengths, end row a_lam). Exact hop count 0.282 m; no grouping can go below the
  number of non-trivial pieces of pi_R, 0.135 m.
- Consumer: Open's chase from p. At a chased visit y that is a strand-orbit start (y = a_0, lower, or y = a_0+1,
  upper) whose partner orbit was entered earlier by a chased visit (record = output offset of that entry) and with
  lam_s >= Lmin: emit a copy of bytes_s bytes from the record (forward, overlap-safe), skip lam_s visits, resume at
  a_lam (lower) or a_lam + 1 (upper). Otherwise set the record if unset and spell normally. Settle (RLE1 + CRC) runs
  unchanged over the assembled text.
- Bound variant "ideal": copy at ANY chased visit from either R-neighbour visited earlier (needs per-row lam/end
  rows and the output offset of every emitted row: cascade and mid-strand records), used only as a ceiling.

## Exactness

- **Law** (`TwinChain.lean`, core Lean 4.37.1, no Mathlib, no sorry, `lean-check.txt`): `twin_chain`: k twin
  steps imply f^k(a+1) = f^k(a) + 1 and equal words at every step (exact copy; resume by translation);
  `twin_chain_lower` (copy from the strand below); `cotravel_stops` (a cut ends the translation: co-travel length =
  hitting time of B); `break_comp` (composition law behind the covering bound below). Stated for an arbitrary map
  f and labelling w, so it also holds for any link structure a malformed stream produces.
- **Byte-exact replay** (`check.py`, blocks 47, 5, 1, 387, Lmin 1, plus Lmin 4 on 47): strand lengths, bytes and
  end rows come from a walk on pi_R alone (no tour); the consumer asserts that the constructor's resume row is
  the tour's next row, and the output equals T on every block (`check.txt`: ALL EXACT; copy counts equal
  `cutorbit3.py`'s).
- Copy direction: sources are orbits entered earlier, so a copy never reads unwritten bytes; self-overlap is a
  forward byte copy.
- Primary row: the tour starts at p (offset 0); pairs through p are ordinary R-pairs and the twin bit is a fact
  about pi_R, so the thick-run split at p needs no case.
- RLE1: copies are of pre-RLE1 T. On Track P (32 KiB settle tiles) a source may sit in an already settled tile:
  read it through the post-RLE1 output with a frame-delta map (12,026 frames on x1); a source range that crosses a
  frame is un-expanded (deterministic). Charged per copy (NOMINAL 0.60 ns). Seams across copies, words, pages and
  tiles are handled because settle sees the assembled text in order.
- CRC and malformed input: CRC over all post-RLE1 bytes as today (no CRC shortcut). The constructor only adds
  metadata derived from the wired links; BadOrigPtr, RunUnfinished and BlockCrc arise in the same stages.
- Periodic blocks (T = u^k): pi_R has k cycles; Open's trace_cycle rejects and the generic walk runs; the
  consumer rides on Open's chase and inherits that fallback (charged as Open's). No captured block is periodic.
- Lanes: Open's 12 lanes take 96 segments out of text order, so a record may be later in TEXT than the copy;
  such copies must re-spell the source's codes at spelling time (they save the chase only). Modelled by #283's
  measured factor 0.833 = (1 - 0.760)/(1 - 0.712) (`results/links-twin-copies.txt`, holes branch), labelled.
- **Counterexamples to the premise.** (1) "~#bands cut points": the cut set of pi_R as a self-map is
  1,356,806 = 0.533 m = **16.6x sealed bands** (81,730) = 0.998x thin runs on S23. The covering bound
  P_1 >= runs(L_R) - pieces(tau) - 255 (pi_R = Q o tau, Q = Psi_{L_R} breaks at every run of the retained
  subcolumn; `break_comp`) holds on all 23 blocks: runs(L_R) 0.531 m, maximal bands 0.023 m (`bound_check.txt`).
  It covers every R-order or I-order cut-orbit / co-travel construction. (2) "band space without visiting every
  row": W(1) = 0.533 m pair tests already (one per cut), which resolve only the last pair of each strand and buy
  one-visit copies (0.074 m saved visits); full coverage W = m (the backward segments partition the cycle).
  (3) Twin pairs are 99.99% row-adjacent (same thin run): R-level strands are, up to coincidences, the
  full-level Phi phrases (offset-1 co-travel under psi) restricted to R, whose acquisition needs SA samples (#119).

## Counts

Commands in Replay; raw JSONL in this directory. All on S23 unless marked.

| quantity (S23) | value | per m | source |
|---|---:|---:|---|
| cut points P_1 of pi_R (R-order) | 1,356,806 | 0.5331 | `agg_s23.txt` |
| sealed bands / maximal bands | 81,730 / 58,933 | 0.0321 / 0.0232 | block-costs.tsv / `cutorbit.py` |
| thin runs / runs of L_R | 1,360,063 / 1,350,866 | 0.534 / 0.531 | `agg_s23.txt`, `bound_check.txt` |
| twin pairs (row-adjacent share) | 1,188,427 (0.9999) | 0.4669 | `agg_s23.txt` |
| strands, mean length | 203,021, 5.85 visits / 61 B | 0.0798 | `agg_s23.txt` |
| pair-walk steps sum(lam_s + 1) | 1,391,448 | 0.5467 | `agg_s23.txt` |
| exact interval-walk hops | 718,026 (1.655 pairs/hop) | 0.2821 | `out3_s23.jsonl` |
| non-trivial pieces (grouping lower bound) | 344,428 (3.45 pairs/piece) | 0.1353 | `out2_s23.jsonl` |

Strand lengths (log2 bins [1],[2-3],[4-7],...): 116,605 / 40,982 / 25,251 / 6,493 / 2,943 / **8,627 [32-63]** /
1,696 / 249 / 80 / 67 / 18 / 8 / 2. The [32-63] bump is the repeated identifier strands (map/census-tour s2.2).

Backward-orbit work vs depth and what it buys (ideal consumer restricted to resolved pairs, lam <= D):

| D | W(D)/m | resolved twins | saved visits / m | bytes / n | copies / m |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.533 | 0.171 | 0.074 | 0.147 | 0.074 |
| 2 | 0.613 | 0.244 | 0.103 | 0.224 | 0.073 |
| 4 | 0.670 | 0.331 | 0.136 | 0.298 | 0.071 |
| 8 | 0.721 | 0.420 | 0.169 | 0.367 | 0.069 |
| 16 | 0.773 | 0.526 | 0.209 | 0.406 | 0.068 |
| 64 | 0.930 | 0.851 | 0.331 | 0.460 | 0.065 |
| inf | 1.000 | 1.000 | 0.383 | 0.485 | 0.063 |

Strand-start consumer (`out3_s23.jsonl`) and the ideal bound (`out4_ideal_s23.jsonl`), by minimum copy length:

| Lmin | starts: saved/m | copies/m | bytes/n | visits/copy | ideal: saved/m | copies/m | bytes/n |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.306 | 0.0556 | 0.385 | 5.50 | 0.383 | 0.0628 | 0.485 |
| 2 | 0.277 | 0.0232 | 0.324 | 11.94 | 0.346 | 0.0265 | 0.402 |
| 3 | 0.264 | 0.0158 | 0.271 | 16.72 | 0.330 | 0.0181 | 0.336 |
| 4 | 0.255 | 0.0123 | 0.234 | 20.68 | 0.318 | 0.0142 | 0.293 |
| 8 | 0.222 | 0.0052 | 0.179 | 42.43 | 0.280 | 0.0064 | 0.228 |
| 16 | 0.206 | 0.0035 | 0.157 | 58.23 | 0.258 | 0.0044 | 0.199 |

Start events 0.145-0.152 m; record writes 0.076-0.079 m. Copy sources: 36% within 32 KiB, 69% within 256 KiB
(i9 L2), all within the block. Multi-offset (d <= 2/3/4, `out2_s23.jsonl`): ideal saved 0.431/0.448/0.456 m for
pair-walk cost 0.936/1.243/1.487 m, so offsets beyond 1 are not worth walking.

Comparison with #283 (one-byte-shifted word, 233 blocks): link reads left 0.712 (text order) / 0.760 (12 lanes),
0.50 M copies, 25.5% of bytes; bookkeeping screen 3.213x the plain chase (+71.7 ms projected). Here (forward
word): starts-only leaves 0.694, ideal 0.617 of link reads; offline discovery cuts per-visit work to one start-bit
test (0.1-0.4 ns) but adds the constructor (6.9 ms floor, 25-41 ms nominal).

## Charged budget

`price.py` -> `price.txt`. Counts scaled from S23 ratios to x1 (m 26,567,581; n 209,697,662; long spells
1,707,792: twin pairs 12.41 M, strands 2.12 M, exact hops 7.49 M, pieces 3.60 M). Hole Links -> Output, par_fused
(fusing C1/C2 into wiring makes it ThinQ+Bands -> Output with the same 8.05 ms bar); pass iff net >= 8.05 ms.
Saved work at Open's own pf prices (map/prices.md s3, plan.py 0.5.35 weights): chase 1.433 ns per visit, spelling
1.1225 ns per visit (0.4935 x 60.43 ms / m), long spell 9.43 ns (release-prices.json:43, #3877). Settle is not
saved. New work (cited unless marked ESTIMATE):

| item | FLOOR | NOMINAL | source |
|---|---|---|---|
| copy execution | 9.43 ns/copy + 0.017 ns/B beyond 100 B | same | long visit, release-prices:43; word_copy_chunk32_byte i9p:4989 |
| copy decision | 0 (branchless, labelled) | 3.65 ns | branch_miss i9p:5146 |
| resume hop + RLE1 delta | 0.512 + 0 | 1.433 + 0.60 | chase floor i9f; chase pf; mlp_open_l1 i9p:4954 |
| start-bit test / chased visit | 0.10 | 0.40 | ESTIMATE (0.5 / 2 cycles on the 2.71 cyc/row chase floor) |
| start-event lookup, record write | 0.60 | 1.33 | rand_hop_mlp_open_l1 / _l2 10T i9p:4954/4961 |
| C1 twin bits per row | 0.02 (fused read) | 0.282 (0.10 fused) | seq_read_l1l2_byte i9p:4874; cmp32_avx2 catalogue |
| C2 detection per twin pair | 0.252 | 1.33 (0.40 fused) | pbig_sse2 catalogue; mlp_open_l2 |
| C3 walk per hop | 0.512 x pieces (lower bound) | (1.433 + 0.443) x exact hops | chase floor; chase pf + pext_bmi2 catalogue |
| C4 strand record | 0.60 | 1.33 | as above |
| 12-lane factor on the saving | 1.0 (single lane, labelled) | 0.833 | #283 results/links-twin-copies.txt |

Best net per price set (ms x1, pf; full grid in `price.txt`):

| price set | strand-start design (best Lmin) | ideal-coverage bound (cascade + per-row records FREE) |
|---|---:|---:|
| FLOOR (every new op at its floor, no lane loss) | +6.12 (Lmin 3) | +11.32 (Lmin 2) |
| FLOOR + LANES | +2.29 (Lmin 3) | +6.40 (Lmin 3) |
| 2 x FLOOR + LANES (Open's kernels run 1.7-2.8x their floors) | -10.32 (Lmin 3) | -6.06 (Lmin 3) |
| NOMINAL, C1/C2 fused into wiring | -27.76 (Lmin 4) | -23.50 (Lmin 4) |
| NOMINAL | **-44.13** (Lmin 4) | -39.88 (Lmin 4) |

Worked line, design at Lmin 4 NOMINAL: gross 21.72 x 0.833 = 18.10 ms; new work 62.22 ms = copies 3.36 + decision
1.20 + resume 0.67 + start bits 7.92 + events 5.20 + record writes 2.75 + C1 7.49 + C2 16.50 + C3 14.06 + C4 3.08.
Body = 98.66 - (-44.13) = 142.8 ms against the 90.61 ms budget. At FLOOR the body is 92.5 ms, still over.
Conditional allowances (labelled): branchless copy decision; fused C1/C2; single-lane text order; walk hops at the
piece bound; the ideal column assumes cascade and per-row offset records cost nothing. Not even charged: copy
commands in the code pages and the segment-offset resolution at spelling time.

## Verdict

**STOP** at the cost-bound stage, no build. Scope: offset-d (d <= 4) translation copies between R-neighbours of
Open's retained set (LIMIT 16), whose lengths and end rows come from cut orbits (backward, any depth) or strand
walks (pair or interval groups), with strand-start or ideal entry rules, priced against Links -> Output (pf).
1. The premise is false. pi_R has about runs(L_R) cut points, not about #bands: 0.533 m = 16.6x bands,
   bounded below by runs(L_R) - bands - 255, because the queue reorder Q breaks every thin-run boundary. Backward orbits cost
   0.533 m tests at depth 1, which buy only one-visit copies (0.074 m), and m at full coverage.
2. Band-space grouping is real but small. The exact interval walk takes 1.66 pairs per hop, and no grouping does
   better than 3.45. The walk then needs about as many hops as the visits it saves (0.28 m hops against 0.26-0.31 m
   saved visits), and the copies stay short: 5.5 visits per copy at Lmin 1, 16.7 at Lmin 3. The fixed costs
   dominate: copy execution at the measured long-visit price, the start events and the constructor.
3. Ceiling. The measured exact design reaches at most +6.1 ms, with every new operation at its floor and no lane
   loss, against the 8.05 ms bar; at cited nominal prices it is -44 ms. Only one cell clears the bar: the
   ideal-coverage bound at pure floors with no lane loss (+11.3 ms). That cell assumes away per-row and cascade
   bookkeeping, which is exactly what #283 measured at 3.2x the chase. Any realistic kernel factor or the measured
   lane loss puts it below the bar.
4. Against #283: moving strand discovery offline removes the per-visit probes, but the constructor, start-bit
   tests and start events cost 41-57 ms nominal (fused or not), the same order as #283's projected +71.7 ms
   bookkeeping, and the copies are the same short BWT-induced (Phi-type) copies. This does not address the
   central phrase-end obstruction: its copies are rank-distance-1 strands, which end at thin-run boundaries and
   not at LZ77 phrase ends.

Single most informative next step: record the covering bound P_1 >= runs(L_R) - pieces(tau) - 255 (R-level twins
= Phi phrases restricted to R) in the stops ledger, so that R-order and I-order cut-orbit, cylinder and co-travel
families are pre-empted. A revival needs a changed premise: a representation in which strand starts, lengths and
partner offsets arrive with the run records, i.e. Phi-phrase metadata at a new acquisition price (#119 premise).

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/cut-orbit-copy-lengths
python3 cutorbit.py 47 120 194 85 5 41 359 367 305 321 399 387 > out_s12.jsonl     # ~11 s
python3 cutorbit.py 1 34 69 110 148 184 218 255 291 332 369 399 > out_os12.jsonl   # ~13 s
python3 -c "import json;s=set();o=open('out_s23.jsonl','w');[o.write(l) for f in ('out_s12.jsonl','out_os12.jsonl') for l in open(f) if not (json.loads(l)['id'] in s or s.add(json.loads(l)['id']))]"
python3 agg.py out_s23.jsonl > agg_s23.txt            # cut set, W(D), ideal(D), starts consumer
python3 cutorbit2.py > out2_s23.jsonl                  # pieces, grouped units, offsets d<=4 (~10 s)
python3 cutorbit3.py > out3_s23.jsonl                  # starts consumer by Lmin, exact interval walk (~8 s)
python3 ideal_lmin.py > out4_ideal_s23.jsonl           # ideal bound by Lmin (~4 s)
python3 check.py 47 5 1 387 > check.txt                # byte-exact reconstruction
python3 bound_check.py > bound_check.txt               # P_1 >= runs(L_R) - bands on 23 blocks
python3 price.py > price.txt                           # charged budget grid
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 TwinChain.lean   # exit 0, no output
```
