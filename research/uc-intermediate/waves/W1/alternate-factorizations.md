# W1 inventor: alternate factorizations of Open's inversion

State: FINAL (inventor), 2026-12-26. Build-free: Python 3 + numpy on the TRAIN captures (x1 ord < 117) and the
distinct DEV captures (ord % 50 == 0). No HELD block was read. Scripts and raw outputs are in
`waves/W1/alternate-factorizations/`. Prices are those of the frozen `model/MODEL.md`; every unit price used is
named in `alternate-factorizations/price.py`.

**Verdict: STOP for the angle in its examined scope.** Two bodies were invented, priced constructor first and killed
by their own numbers: B1, a phase-partitioned chase (central -35.0 / -17.1 ms x1), and B2, a band splice that
contracts exact band-to-band edges before wiring (central -6.1 ms x1 at its best cap, optimistic -0.2). Three of
the free ceilings exceed the bar (B1 at L1 slices 11.4; B2 at 64 B and 256 B caps 10.7 and 19.7), and in each the
binding cost is the constructor the census forces: parks on 80% of hops for B1, and for B2 one new affine piece of
the link map per chain step (up to 4.1x Open's band count), which alone caps B2 at 3.6-7.7 ms x1 with everything
else free. Five new invariants come out of the censuses (s2). The most
consequential is **N4, the regime inversion**: both factorization levers get weaker exactly on the blocks with many
short repeated contexts, where the campaign wants its gain.

## 0. Result in brief

| item | value (TRAIN unless marked) | consequence |
|---|---|---|
| N1 phase-crossing floor | any partition of the links table into contiguous slices of at most 32 KiB crosses slices on **>= 0.80** of chase hops (DP optimum on a 64-rank grid 0.8231, grid-corrected >= 0.801; min block 0.727); at 256 KiB slices 0.3446 | a chase made cache-resident by slicing pays a park on most hops: B1 STOP |
| N2 hop distance | P(\|rank(x) - rank(psi_R x)\| <= 4,096) = 0.150, <= 32,768 = 0.625 (uniform baseline about 0.07 / 0.50) | hops are only mildly local; no slice captures them |
| N3 band edges are run edges | 35.5% of maximal bands have consecutive-rank targets; single-level contraction removes 3.23% of m at 4.36 rows an event, and **83.0%** of those rows are whole-thin-run targets (the prior run-level exact towers). Chains: 8.34% of m at 3.37 rows an event (16 B cap), 16.9% at 2.91 (64 B), 26.7% at 2.04 (256 B); **0.98 band splits an event**, i.e. 0.78 / 1.81 / 4.14 new link-map pieces per Open band | band granularity does not escape the per-level currency, and splicing multiplies wiring pieces; B2 STOP |
| N4 regime inversion | top-quartile-m TRAIN blocks: crossing floor 0.865 (32 KiB), contraction 5.87% of m at 3.07 rows an event; distinct DEV: 0.892 and 5.15% at 2.29 | both levers weaken where short repeated contexts dominate |
| N5 direction switches | literal/word class changes along the tour: 0.180 m (2,344,643 on TRAIN) | a per-region psi/LF mix pays a segment boundary on 18% of visits |

## 1. Inputs read, closure rows touched and their exact assumptions

Read: campaign `README.md` (rules 1-9), `model/MODEL.md` (frozen; s0-s7 and the correction), `map/open-route.md`
(in full), `census/base.py`, `census/bands.py`, `census/out/base-x1-all.tsv`, `model/inputs/pic-DECISION.md`, the
inversion-discovery `MANIFEST.md`, and from that campaign R1 lyndon-cycle-splitting, R1 visit-lower-bound, R2
streaming-induction, R4 construction-lower-bound, R5 two-coordinate-induction, R6 hybrid-regions (+ check), R7
pair-quotient-induction, R7 segment-stitch-delivery and R9 gap-tag-free-composition (heads and verdicts). From the
paid inversion climb: `map/theory-structure.md` s2.4-s4 (exact thin towers C1/C2, band-level tours C8, psi/LF C10,
in-block segments C15, fused chase at known offsets C16), and `synth/C/scripts/premise_tower_locality.py`.
From `frontier/dead-ends.tsv`: rows 160 (frontier-synchronous collective walk), 241 (destination-first run-space
tour; the 0.67 ns 8-lane L1-hit hop), 242 (anchor-first lanes), 284 (twin copies), 288 (sibling spans).

Rows of the closure atlas (MODEL s6) this angle touches, with the assumptions they rest on:

| row | binding cost and its exact assumption | how this file treats it |
|---|---|---|
| per-byte traversal | n hops at >= 1.3 ns; assumes every row (not just retained rows) is a hop | not reopened: both bodies keep Open's retained set |
| right-end elimination order | >= d_2 = 1,831,217 compositions in model M (interval compositions producing Open's sealed bands, any order, free factors) | B2 does not touch elimination; it composes *after* the seal, on the band list, so it is outside M only in the sense that it changes the retained set; its cost is the per-level currency, not d_2 |
| wiring variants | Links = Q o D^-1 is random on one side; Q has about one affine piece per thin run (0.546 m pieces, R5 two-coordinate B1) | N3 shows the same granularity bounds band-to-band edges |
| link entropy / residency, link decoders | m probes x cheapest 10T probe 17.80 ms x1 (0.67 ns a probe) with zero misses | B1's free ceiling is exactly this gap: 29.2 - 17.8 = 11.4 ms |
| lyndon-cycle-splitting | T4: a split with prescribed (duplicated) content needs phrase-end rank pairs (psi^l(y), y); T5: excision by co-travel is Rauzy induction; C-thin conditional needs a run-only predictor | not reopened; "two half-size problems" with disjoint link tables reduce to B1 at k = 2 (s5) |
| theory-structure C1/C2 (exact thin towers) | contracting a tower level costs one dependent access + a band per segment + a detection test; 1.42 rows a level (all widths), 4.96 (w >= 2); C1 optimistic 8.48, realistic -4.2 | B2 is the band-granular escape attempt; N3 shows it lands on the same rows at the same yield |
| C8 band-level tours, C15 in-block segments, C16 fused chase at known offsets | strand output offsets are prefix sums along the tour; segments exist for MLP only | B1 keeps segments and changes only which slice of links is hot |
| backward LF wire + reverse chase (moonshot 5) | whole route 1.048x control on Wikidata; 782,155 band crossings (5.44% of thin runs); chase_pages_rev alone 0.918x the chase | s5: a per-region mix keeps every queue push and pays N5 switches |
| hybrid-regions (R6) | class boundaries fall inside 41.5% of bands; tour seams 18.0% of visits | N5 reproduces the seam rate with a direction class |

## 2. New invariants (E0)

All counts are exact on the captures. T and sa are used only as the analysis oracle for the tour order and for word
equality; neither is charged to a decoder because no body consumes them (B2 uses only band records, queue entries and
word lengths, all of which Open's seal and front already hold).

### N1 phase-crossing floor (`phase_cross.py`)

For Open's retained-rank space [0, m), take the tour edges x -> psi_R(x) (m edges, cyclic). For a partition of [0, m)
into contiguous slices, a crossing is an edge whose endpoints lie in different slices. `min_cross_dp` computes the
exact minimum crossing count over all partitions whose cuts lie on multiples of G = 64 ranks and whose slices hold at
most `cap` links (dynamic programme over cells; checked against brute force on 200 random instances, 0 mismatches).
Moving a cut inside its 64-rank cell changes at most 128 edges, so the true optimum is at most 0.022 below the grid
value at 32 KiB slices (18.8 cuts a block) and negligibly below it at 256 KiB.

| slice cap (links, 4 B each) | DP floor, TRAIN | cuts at F-bucket bounds | mean slices | top-quartile m | distinct DEV |
|---|---:|---:|---:|---:|---:|
| 4,096 (16 KiB) | 0.8937 | 0.9240 | 39.4 | | 0.9314 |
| 8,192 (32 KiB, L1d) | **0.8231** (min block 0.7270) | 0.8768 | 19.8 | 0.8653 | 0.8922 |
| 32,768 (128 KiB) | 0.5721 | 0.6288 | 4.1 | | 0.7068 |
| 65,536 (256 KiB, L2) | **0.3446** | 0.4067 | 2.2 | 0.4730 | 0.5474 |

Reading: consecutive text bytes land in unrelated F-buckets far more often than not, and even the best contiguous
slicing (which can follow bucket structure, e.g. a digit range) keeps the endpoints of fewer than one hop in five
inside a 32 KiB slice.

### N2 hop rank-distance profile

P(|Δrank| <= 4,096) = 0.1495 and P(|Δrank| <= 32,768) = 0.6253 on TRAIN (0.0862 and 0.4304 on distinct DEV),
against about 0.07 and 0.50 for uniform endpoints at the mean m 111,471 (2k/m - (k/m)^2). Hops are about twice as local as random at
16 KiB and barely more local at 128 KiB.

### N3 band-level exact edges are the run-level exact towers (`band_edges.py`)

Maximal bands as in `census/bands.py` (consecutive retained ranks, one return word, consecutive queue ranks of one
byte): 283,568 on TRAIN (2,423.7 a block; equal to base.py `bands_max`). A band B = [d, d+s) is *contractible* when
its targets are s consecutive retained ranks [y, y+s) inside one maximal band and not containing the primary row's
rank. Then every x in B can take psi_R(y) as its target and w(B) ++ w(B') as its word; rows [y, y+s) are never visited.

| quantity | TRAIN | distinct DEV |
|---|---:|---:|
| bands with consecutive-rank targets | 100,761 (0.3553 of bands) | |
| single level: contractible bands / rows removed / rows an event | 96,538 / 421,033 (0.0323 of m) / 4.361 | 0.0244 of m / 3.585 |
| single level: rows by span s = 1 / 2-7 / 8-15 / >= 16 (share of m) | 0.0031 / 0.0094 / 0.0167 / 0.0031 (20.7 events of s >= 16 a block) | |
| single level: target range is one whole thin run (run-level exact tower) | **0.8297** of removed rows | 0.7319 |
| chain fixpoint, word cap 16 B: removed / rows an event / steps a contracted band | 0.0834 of m / 3.366 / 4.70 | 0.0515 / 2.293 |
| chain fixpoint, cap 64 B | 0.1690 / 2.912 / 8.79 (+67,767 LONG visits) | 0.1119 / 1.821 |
| chain fixpoint, cap 256 B | 0.2674 / 2.038 / 18.21 (-44,319 LONG visits) | 0.2414 / 1.379 |
| band splits an event (target is a strict sub-range of a band) | 0.978 / 0.974 / 0.983 | 0.989 / 0.990 / 0.994 |

The fixpoint is a greedy, race-free simulation (a band contracts as a whole, only into a live sub-range of one band,
never into a band that contracts in the same round). Its exactness is asserted on every block and cap: every live
source's composite word ends exactly where its new target's word starts, the composite words sum to n, the primary
row stays live, and every live target is live. Uncapped, the fixpoint collapses the block into one word through p
(1,951 rounds on block 0), which is why the caps are the meaningful variants.

**Why the band granularity does not help.** A contractible target range must be consecutive in retained-rank space,
and inside one byte's queue that means inside one Q-piece. Q-pieces are about one per thin run (0.546 m, R5
two-coordinate B1), so the rows a band can hand over in one step are a thin run's worth: 2-4 rows. The 83% overlap
with whole-thin-run targets measures this directly. Bands that chain are narrow (steps of 3.37 rows), and almost
every step lands strictly inside a wider band, splitting it.

### N4 regime inversion

On the top quartile of TRAIN blocks by m (30 blocks, mean m 160,188), the 32 KiB crossing floor rises from 0.823 to
0.865 and the 256 KiB floor from 0.345 to 0.473. The 16 B contraction falls from 8.34% to 5.87% of m and from 3.37 to
3.07 rows an event. Distinct DEV (mean m 202,475, the short-context regime) is worse again: 0.892 / 0.547 and 5.15%
at 2.29. The bottom quartile (mean m 85,731) is the most favourable (0.786; 8.09% at 3.05). Short repeated contexts
make the tour less local and the towers narrower, so factorization levers shrink in the regime where Open spends most
per byte.

### N5 direction switches

Literal visits are 0.8199 of TRAIN visits and form about 1,172,322 maximal streaks (`base-x1-all.tsv`:
lit_visits / lit_streak_mean), so the class "literal visit" changes 2,344,643 times along the tour, 0.180 m. This
is the seam rate a per-region psi/LF mix keyed on literal-ness must pay (s5).

## 3. Body B1: phase-partitioned chase (PPC)

1. **Signature.** Open's links `edges[0..m)` and anchors (unchanged) -> chase scheduled in phases, one contiguous
   slice of the links table at a time, with lane parking at slice crossings -> the same page tape and segments. New
   types: a slice directory (k bounds) and one park slot per segment per slice. Replaces: the chase (`chase_pages`
   / `run_out_u16_const_bits`), 29.2 ms x1.
2. **Constructor price.** Slice bounds from m and the cap: O(k). Park records: a segment waits in exactly one
   slice's list at a time, so K x 8 B in all (K segments; about 1,000 are needed to keep 12 lanes fed when only the
   segments parked in the current slice are runnable), preallocated per worker. No allocation or zero fill per
   crossing. **Charged 0.05 ms x1.**
3. **Consumer price.** In-slice hop at the measured 8-lane L1-hit price 0.67 ns (dead-ends row 241; hi 0.40 ns, the
   instruction-bound floor of the 5-instruction hop with 1.32 turns a hop); a per-hop bound compare, because the
   shipped inner loop has no data-dependent branch (0.10 ns; 0.05-0.20); a park per crossing: lane exit, state write
   and read, per-hop page-tape stores instead of the 64 B quantum copy (2.0 ns; 1.0-5.7, the high end adding a
   3.65 ns mispredict). With N1's floor c:
   new chase = m x (hop + cmp + c x park) = 26.57 M x (0.67 + 0.10 + 0.8231 x 2.0) = **64.2 ms x1** (32 KiB slices);
   with 256 KiB slices and an unmeasured slice-resident hop of 0.95 ns (0.67-1.10): 46.2 ms x1.
4. **Removed and net.** Removed: the chase, 29.2 ms x1. Net = 29.2 - 0.05 - 64.2 = **-35.0** [-118.6, -4.1] (32 KiB
   slices; the optimistic end uses the grid-corrected floor 0.801); **-17.1** [-57.6, +0.9] (256 KiB slices). Free
   ceiling with no crossings: 11.4 ms (18.6 at the 0.40 ns floor) for L1 slices; 4.0 ms (11.4 only if a 256 KiB
   slice hopped at the L1 price) for L2 slices. Break-even at the optimistic 1.0 ns park and 0.05 ns compare needs
   c <= (11.4 - 1.3) / 26.57 = 0.38 for L1 slices; the floor is 0.80 or more.
5. **Traffic.** No structure removed; working set +~8 KiB of park slots a worker; no cliff credit; B/B delta 0.
6. **Exactness and malformed input.** Each segment is owned by one lane or one park slot at a time and its codes go
   to its own pages in hop order, so every segment's code sequence equals the shipped chase's; follower, `taken == m`
   and `trace_cycle` are unchanged. The slice of a target is computed from the target itself, which is `< m` by the
   wiring invariant (the shipped SAFETY argument), so the slice index is in bounds. Every refusal (stop code not on an
   anchor, `taken != m`, page exhaustion, non-single cycle) is the shipped one and falls back to the records route as
   today. No new refusal.
7. **Closure rows.** Link residency / link decoders (17.80 ms floor of m probes) and anchor-first lanes (row 242:
   "456 KB of links that cannot be L1-resident"). B1 is a genuinely different operation, scheduling rather than
   shrinking or re-encoding links, and it does not escape: N1 is its binding cost.
8. **Witness.** `cd waves/W1/alternate-factorizations && python3 phase_cross.py $(seq 0 116) > out/phase_cross_train.tsv && python3 price.py`
   (2.3 minutes on one core).

**Kill.** STOP. Parking replaces a 1.10 ns MLP-bound hop by a cheaper hop plus a park on 80% (L1) or 34% (L2) of
hops; at every price on record the parks cost more than the residency saves.

## 4. Body B2: band splice (exact band-to-band contraction before wiring)

1. **Signature.** Open's sealed bands `(end_k, dst, code)` per byte, the OutQ16 queues and the dictionary -> a
   spliced band list in which a band whose targets are consecutive retained ranks inside one band B' takes B''s
   targets for that sub-range and the composite word -> wiring writes links only for live rows -> chase and spell
   visit fewer rows. New types: a source-start bitmap over [0, m) with a rank directory, a source-order index of
   bands, a live bitmap, composite dictionary words. Replaces: per removed row, its chase hop and spell code (MODEL
   s2 removed visit, 2.17 ns realistic, 2.6 optimistic, 1.71 = chase 1.10 + spell 0.61 pessimistic) and its wiring
   store (0.49 ns: wiring 20.42 ms x1 less 827,858 bands x 8.65-9.22 ns, spread over 26.57 M rows; 0 pessimistic).
   Central value of a removed row 2.66 ns [1.71, 3.09].
2. **Constructor price (x1, central [optimistic, pessimistic], counts scaled from TRAIN by 26,567,581 / 13,042,101).**
   - Per shipped band (827,858): two queue endpoint reads in seal order 1.0 ns [0.5, 2.0]; source directory: bitmap
     set, rank directory, index scatter 3.0 [1.5, 5.0]; per-byte band list rebuild after surgery 2.0 [1.0, 4.0].
     **4.97 ms.**
   - Per chain step (cap 16 B: 0.658 M): two L1 rank lookups, target band record, two random queue reads at the
     target sub-range (L2/L3, 1.33-4.45 each with some MLP), consecutiveness and same-band tests, and a 3+3-byte
     RLE1 junction test 6.0 ns [3.0, 12.0]. **3.95 ms.**
   - Per contracted band (140 K) a new dictionary word 4.0 ns [2.0, 8.0] plus 0.10 ns a byte (1.46 M bytes).
     **0.71 ms.**
   - Total constructor **9.62 ms x1** (cap 16); 15.48 (cap 64); 28.70 (cap 256).
3. **Consumer price.** Wiring gains one band per split (0.978 splits a step: B, B' become B'_pre, B, B'_post), at the
   MODEL s2 marginal 3.75 ns [3.5, 4.0]: 2.41 ms (cap 16); new LONG visits at 9.6 - 0.61 ns: 0 (cap 16), +1.24 ms
   (cap 64), -0.81 (cap 256). `edited_length` runs on the spliced dictionary (see 6). Chase and spell change only by
   the removed rows (credited in 4).
4. **Removed and net.** Removed rows 2.215 M (cap 16) x 2.66 = 5.89 ms. Net = 5.89 - 9.62 - 2.41 = **-6.1**
   [-17.2, -0.2]. Cap 64: 11.94 - 15.48 - 6.87 = -10.4 [-29.7, -0.4]; cap 256: 18.90 - 28.70 - 12.03 = -21.8
   [-57.3, -3.6]. Free-constructor ceilings 5.9 (6.8 optimistic), 10.7 (12.6) and 19.7 (22.8): the last two clear
   the bar, so the constructor is what kills them. Two floors make that exact:
   - **Split-piece floor.** Every chain step that lands strictly inside a band adds one affine piece to the link
     map, and the wiring pays per piece (3.5 ns at the cheapest MODEL marginal). With the directory, chain steps and
     words free, B2 is capped at **3.6 / 5.4 / 7.7 ms x1** (caps 16 / 64 / 256; 4.6 / 7.4 / 10.8 at the optimistic
     row value). The cap-256 splice creates 3.43 M new pieces, 4.14x Open's bands.
   - **Zero-step ceiling.** At every optimistic price and with the 3.49 M chain steps free, cap 256 nets 6.9 ms,
     cap 64 4.3 and cap 16 1.8: below the bar.
   Break-even per removed row at cap 16 is (step + split) / rows an event = (6.0 + 0.978 x 3.75) / 3.37 = 2.87 ns
   against 2.66, before the per-band constant (4.97 ms, close to the whole cap-16 free ceiling).
5. **Traffic.** Links keep m entries (dead rows stay as unvisited slots); page tape -2 B a removed visit (-4.4 MB
   x1). New scratch about 50 KiB a block (bitmap m/8, index, rank directory, a 28 KB band copy for rollback), beyond
   the 2 MiB share, so it is refetched each block. B/B delta about +0.03 (worse); no cliff credit.
6. **Exactness and malformed input.** Exact by the tower law of first returns: for x in B with psi_R(x) = y in a
   live sub-range of B', the first return of psi to R \ [y, y+s) is psi_R(y) and the word is w(x) ++ w(y)
   (`firstReturn_subset_two`, prior FirstReturn.lean; asserted by the census on every block and cap). The primary
   row's rank is never removed; anchors are taken among live ranks; the chase checks `taken == m - removed`. RLE1:
   contraction is refused for a band whose word or target word carries a SuffixBand/InteriorBand flag, or whose
   junction creates an RLE1 quartet (SWAR test on the last 3 and first 3 bytes); `edited_length`'s binary searches
   skip dead rows through the live bitmap. Code cap: contracted bands add about 600 codes a block against
   `stop` 16,383 (bits 18); over the cap, or on any refusal, the block uses the saved band copy and Open's path.
   Every decision reads only Open's own validated bands, queues and words, after Open's own refusals; indices are
   ranks < m and band ids < B by construction; asserts are caught as today. Fallback cost on refusal: the band copy
   restore, charged in the per-band constant.
7. **Closure rows.** Theory-structure C1/C2 (exact thin towers, per-level currency) and R5 two-coordinate (Q-pieces).
   The escape attempted: detect and contract at band granularity (3,553 tests a block, not 61.7 K thin runs; whole
   strand bundles per step). N3 shows it does not escape: 83% of the rows are the same run-level towers, at 2-4 rows
   a step, and 98% of steps split a band.
8. **Witness.** `cd waves/W1/alternate-factorizations && python3 band_edges.py $(seq 0 116) > out/band_edges_train.tsv && python3 price.py`
   (about 1 minute on one core; asserts exactness on every block).

**Kill.** STOP. Every cap is negative at central and at optimistic prices. The caps whose free ceiling clears the bar
(64 B, 256 B) are held under it by the split-piece floor alone: deeper chains remove more rows but split a band at
almost every step.

## 5. Closures without a priced body

- **Mixed psi/LF directions per region.** A backward region must start its chase at its last row and a forward
  region at its first. Both are roots of the mixed link graph, so every class change along the tour is a segment
  boundary: a lane restart plus a follower stitch, 5-15 ns. For the natural class (literal visits backward,
  queue-free LF wiring) that is N5's 0.180 m switches, 4.78 M x1, **24-72 ms x1**. Against it, the front cannot skip
  the queue push for a row whose predecessor is backward-class, because the predecessor is unknown at push time, so
  the queue cost (8-12 ms) stays. The only measured per-hop gain is chase_pages_rev's 8% (at most 2.4 ms). STOP.
- **Two half-size problems.** With disjoint contiguous link tables this is B1 at k = 2: 0.345 of hops cross at
  256 KiB slices. With a cycle split by a row swap (Lyndon T1/T2) the halves are interleaved in row space and need
  phrase-end ranks to be chosen (Lyndon T4). Neither has a positive ceiling.
- **Psi as per-byte stable merges.** Psi restricted to an F-bucket is monotone (256 pieces in row coordinates), and
  Open's band fill already is the per-byte merge: bands are the maximal translation pieces of Q o G. The prior
  factorization bound (R5 B2: pieces(g o f) <= pieces(f) + pieces(g) - 1) means no intermediate ordered space has
  fewer pieces than the bands of the composite, and N1 and N3 show the two natural intermediate spaces (row slices,
  band-to-band) give no locality or contraction to sell.
- **Lyndon / cycle splitting.** Not reopened (no new evidence on the C-thin predictor).

## 6. Forecast (FROZEN 2026-12-26, before any HELD read)

Frozen contract: x1 ms at MODEL.md prices, counts from TRAIN scaled by m (x 2.0371), all 233 x1 blocks Open, no
measured comparison planned. Decision rule: a body is checked only if its inventor central is >= 9.80; nothing here
qualifies. Budget used: about 5 CPU minutes of census, no builds.

| body | removed | constructor | consumer delta | net central | [lo, hi] | free ceiling | traffic | verdict |
|---|---:|---:|---:|---:|---:|---:|---|---|
| B1-L1 phase chase, 32 KiB slices | 29.2 | 0.05 | 64.2 (the new chase) | **-35.0** | [-118.6, -4.1] | 11.4 (18.6) | 0 B/B | stop |
| B1-L2 phase chase, 256 KiB slices | 29.2 | 0.05 | 46.2 | **-17.1** | [-57.6, +0.9] | 4.0 (11.4) | 0 B/B | stop |
| B2 band splice, 16 B cap | 5.89 | 9.62 | 2.41 | **-6.1** | [-17.2, -0.2] | 5.9 (6.8) | about +0.03 B/B | stop |
| B2 band splice, 64 B cap | 11.94 | 15.48 | 6.87 | -10.4 | [-29.7, -0.4] | 10.7 (12.6) | about +0.03 B/B | stop |
| B2 band splice, 256 B cap | 18.90 | 28.70 | 12.03 | -21.8 | [-57.3, -3.6] | 19.7 (22.8) | about +0.03 B/B | stop |

Destination share: none. The largest free ceilings in this file, 18.6 ms (B1-L1 at the floor hop price, no
crossings) and 22.8 ms (B2 cap 256, optimistic, free constructor), are 14-21% of the 108.8-130.1 ms x1 gap, so no
body in this angle is a destination body even if free (MODEL s0: >= 25% of the gap at the free ceiling).

**Held-out prediction (frozen):** a checker reproducing N1 and N3 on x1 HELD (ord >= 117) should find the 32 KiB
crossing floor in [0.78, 0.86] and the 16 B-cap contraction in [0.06, 0.10] of m at 3.0-3.7 rows an event; on
distinct HELD the floor in [0.86, 0.92] and the contraction in [0.04, 0.07] of m. Outside these ranges the STOPs are
still decided by the free ceilings, which are below the bar at central prices.

## 7. Counterevidence and what would reopen

- **B1** reopens only if a slice-resident hop plus a park costs less than 0.43 ns an average hop at 32 KiB slices,
  or if a row-local partition (not contiguous ranks) can be made cache-resident without renumbering. Renumbering
  costs a gather of m links (35-118 ms x1). N1 is computed with cuts free to follow any structure, so a cleverer
  contiguous slicing cannot help by more than the 0.022 grid term.
- **B2** reopens only with a source of consecutive-rank target ranges longer than a thin run, i.e. a Q-piece
  structure finer than Open's queue (for example queues kept in a coordinate where several thin runs are adjacent).
  That is a front-side change outside this angle. No price change inside the angle reaches the bar: cap 16's free
  ceiling is 5.9 (6.8 optimistic); caps 64 and 256 need the wiring to absorb a new affine piece for under about
  0.3 ns (against 3.5-4.0 measured marginal) before any constructor is charged.
- **Upside not counted.** B2 lowers LONG visits at cap 256 (-90 K x1) and shrinks the page tape slightly; neither
  changes the sign.
- **Census limits.** Maximal bands are coarser than Open's shipped bands (2,424 against 3,553 a block). A
  contraction needs its target range inside one shipped band, so the census yields are upper bounds for the shipped
  band list. The fixpoint is greedy and need not be the maximum contraction, but the caps bound word growth and the
  per-step yield is the binding quantity.

## 8. Next questions

1. Is there an ordering of retained rows that the *front* can assign for free (MTF-time or queue-time ranks instead
   of row ranks) under which tour hops are local? N1 bounds row-rank slicing only; a front-assigned coordinate would
   need its own census of hop distance.
2. N4 says factorization levers shrink on high-m blocks. Do the per-visit primitives (queue push, wiring store,
   chase hop, short-code spell) dominate there enough that a per-visit body for literal visits outranks every
   structural body on the short-context regime? This is a question for the literal-regime and short-context angles.
3. Can a queue layout with longer Q-pieces exist? B2's yield is capped by consecutive ranks within one byte's queue;
   a layout where adjacent thin runs of one byte are adjacent ranks would change N3.

## 9. Files and replay

All under `waves/W1/alternate-factorizations/`:

| file | what |
|---|---|
| `phase_cross.py` | N1/N2 census: exact grid DP of the minimum crossing partition, bucket-cut partitions, hop distances (`SSET=distinct` for DEV) |
| `band_edges.py` | N3 census: maximal bands, single-level contractible edges, greedy chain fixpoint at caps 16/64/256 with exactness asserts |
| `price.py` | B1 and B2 pricing with named unit prices |
| `out/phase_cross_train.tsv`, `out/phase_cross_dev.tsv` | per-block N1/N2 rows |
| `out/band_edges_train.tsv`, `out/band_edges_dev.tsv` | per-block N3 rows |
| `out/band_edges_train_summary.txt`, `out/highm_train_summary.txt`, `out/dev_summary.txt`, `out/base_train_summary.txt`, `out/price.txt` | summaries quoted above |
| `out/distinct_dev.ids` | the 60 distinct DEV ids used |

Replay (captures as in the campaign README; UC_DATA as in `tools/blocks.py`):

```sh
cd research/uc-intermediate/waves/W1/alternate-factorizations
python3 phase_cross.py $(seq 0 116) > out/phase_cross_train.tsv        # ~2.3 min
python3 band_edges.py  $(seq 0 116) > out/band_edges_train.tsv         # ~1 min, asserts exactness
SSET=distinct python3 phase_cross.py $(cat out/distinct_dev.ids) > out/phase_cross_dev.tsv
SSET=distinct python3 band_edges.py  $(cat out/distinct_dev.ids) > out/band_edges_dev.tsv
python3 price.py
```
