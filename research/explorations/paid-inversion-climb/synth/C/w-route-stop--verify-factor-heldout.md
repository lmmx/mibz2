# Verify: route STOP W1 (w-feed-w-composition), lens COMPOSITION FACTOR AND HELD-OUT

**Status: COMPLETE. Verdict: STANDS.** No recorded composition factor reaches 10 GB/s at realistic prices, on
Wikidata x4 or on held-out blocks. The supporting numbers need five corrections, though. One of W1's three c values
is mis-derived and another is a single-build reading. W1's held-out call is underpriced by 37-52 ms of wall. The
#3940 "realisation" that W1 and the calibration both use misreads a whole-process ratio as the call. The corrections
shrink the margin at realistic prices from c >= 3.16-3.38 to c >= 2.55-2.89 for the whole stack. They widen it on
held-out blocks. The ceiling case stays the closest gap: every family at its floor-priced ceiling, with no visit
body, needs c >= 1.05-1.15.

This is an independent adversarial check by an internal worker of `explore--paid-inversion-climb`. It is build-free:
Python 3 and numpy on recorded evidence only. Nothing was compiled, no corpus was rebuilt and nothing was timed.

## 1. Claim under test

W1 is synth/C/w-feed-w-composition.md, with its witness synth/C/scripts/w_composition.py and the outputs
out/w_composition.txt and .json, all unmodified since commit 85ae978129. It claims that 10 GB/s (83.88 ms for fresh
`decode_parallel` on Wikidata x4 at ten workers, i9, `10t_direct`, now 135.9 ms) is not reachable at realistic
prices. The parts this lens tests are:

- The requirement is 126.1-135.0 ms x1 of priced savings, divided by a composition factor c. The three c values are
  1.051 (the 0.5.35 stack against its registration), 0.836 (planner alpha) and 0.669 (#3940's direct realisation
  0.80 x alpha).
- The best exact stack is 39.9 model ms x1 at realistic prices and 121.7 at the ceilings without a visit body, 176.0
  with the visit oracle. Those need c 3.16-3.38, 1.04-1.11 and 0.72-0.77.
- Held-out blocks do 1.31-1.38x the work a byte (177.7-187.4 ms per 838.8 MB, needing 243.4-268.7 model ms x1), so
  10 GB/s is unreachable there at c <= 0.836.
- The route reopens only via (a) a visit body of at least 80 ms x1, (b) a measured stack c of at least 1.04 at every
  family ceiling, or (c) reuse of output memory.

## 2. Witness

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_factor-heldout_c.py
```

The script reads each bundle with `git show origin/evidence:...` (here `cf8b22e259`) in memory. It checks each bundle
against its `.sha256` receipt and against the digest pinned in the script, and it writes nothing. It imports W1's own
witness module, so it uses the same bodies, family values, anchors and held-out factors. Its full output is in the
appendix.

| bundle | sha256 (prefix) | used for |
|---|---|---|
| `worker-kernel-stack-i9/run-20261219T230725Z` | `ad3175cab36d` | 0.5.35 stack, its four arms, the V6b+P6 pair, frozen planner prediction (7d1b5da3) |
| `atlas-stack-i9/run-20261221T021321Z` | `42257b855b9f` | atlas stack on two parents; same-round worker stack; nine-body stack |
| `front-ranks/run-20261223T233056Z` | `b9f4af4601ea` | #3940 on the direct route: whole-process `wall`, the call `api_s`, process CPU |
| `output-reuse/run-20261222T210833Z` | `4cc6dcbb60a7` | fresh first call at v0.5.35 (pin 67c0573e) on Wikidata x4 and wikidata-distinct-1200 |

The factorial points come from research/composition-probes/factorial-stack-composition/v5/prediction.json,
frontier/deltas/2026-12-21-factorial-v5-readback.md:14-18 and research/cost-map/calibration-record-2026-12-20.tsv.
The alpha calibration comes from research/cost-map/plan.py:42-55.

**Units and classes.** c is a ratio of the same quantity, measured over priced: a saving fraction of the call's (or
cell's) wall. It never mixes charged CPU with wall. Bundle ratios are MEASURED. Planner and screen values are PRICED.
"Model ms x1" means charged decoder CPU in the 352.677 stage model. "Real ms x1" means measured CPU, 329.38 for the
call. "ms wall" means the measured call. The anchor is 0.38534 ms wall per model ms x1. The real conversion is
0.4126 ms wall per real ms x1.

## 3. Every recorded multi-body stack: c three ways

The definition matches W1's 1.051: c = (1 - measured ratio) / (1 - planner naive ratio). All cells are ten workers,
Wikidata x4, `par_fused`. No multi-body stack has ever been measured on `10t_direct`; that is UNKNOWN. The 95% CIs
come from paired rounds (t, 11 df) and are mapped through c.

| stack (bodies) | reading | default: measured vs naive -> c [CI] | jcc32: measured vs naive -> c [CI] | 2-build min / mean |
|---|---|---|---|---|
| worker stack V6b+P6+r7a+r7b (4) | wks run, paired | 0.9135 vs 0.9177 -> **1.051** [0.65, 1.43] | 0.9369 vs 0.9240 -> **0.830** [0.41, 1.24] | 0.830 / 0.941 |
| same (4) | atlas run, paired (replication) | 0.9140 -> 1.044 [0.64, 1.44] | 0.9348 -> 0.858 [0.48, 1.23] | 0.858 / 0.951 |
| same, in-memory input (4) | atlas run, paired | 0.9502 -> 0.605 [0.20, 1.00] | 0.9407 -> 0.781 [0.69, 0.87] | 0.605 / 0.693 |
| same (4) | cross-run, plan.py alpha fit | 0.885 | 0.881 | 0.881 / 0.883 |
| + split-flatq (5) / + retained-rank (6) | cross-run, plan.py | 0.788 / 0.866 | none | none |
| atlas I1b+D1+D9+D5+H2 on the worker stack (5) | atlas run, paired | 0.9755 vs 0.9579 -> 0.581 [0.22, 0.93] | 0.9998 vs 0.9594 -> 0.006 [-0.92, 0.90] | 0.006 / 0.293 |
| atlas on plain par_fused (5) | atlas run, paired | 0.9563 vs 0.9609 -> 1.118 [-0.25, 2.42] | 0.9780 vs 0.9623 -> 0.583 [-0.33, 1.46] | 0.583 / 0.851 |
| worker stack + atlas (9, largest on record) | atlas run, paired | 0.8917 vs 0.8791 -> 0.895 [0.54, 1.23] | 0.9346 vs 0.8864 -> 0.576 [0.21, 0.93] | 0.576 / 0.736 |
| same, in-memory input (9) | atlas run, paired | 0.9264 -> 0.609 [0.36, 0.85] | 0.9325 -> 0.595 [0.55, 0.64] | 0.595 / 0.602 |
| factorial S* = R+B+S+M on the worker stack (4) | factorial v5 | 0.9592 vs 0.9289 -> 0.574 [0.33, 0.81] | 0.9542 vs 0.9279 -> 0.635 [0.25, 1.01] | 0.574 / 0.605 |
| same, frozen confirmation (4) | paired confirm | 0.9542 -> 0.644 [0.18, 1.09] | 0.9627 -> 0.518 [0.25, 0.78] | 0.518 / 0.581 |
| V6b+P6 pair (2) | wks run, paired | 0.9529 vs 0.9615 -> 1.223 [-0.11, 2.48] | 0.9532 vs 0.9676 -> 1.444 [0.85, 2.03] | 1.223 / 1.334 |

Notes:

- **Summary over 4-9 bodies.** There are 22 cells. Their median c is 0.712, with quartiles 0.586-0.877 and a range of
  0.006-1.118. The 18 paired cells alone have a median of 0.622, with quartiles 0.581-0.851. c >= 1.04 occurs in
  three cells, all in the default build: 1.051, its replication 1.044, and 1.118. Across stacks, the best two-build
  minimum is 0.858 and the best two-build mean is 0.951.
- **The only two-build c >= 1.04 is the two-body V6b+P6 pair.** Its default CI includes values below zero.
- **Cross-run cells are unreliable.** Plain par_fused drifts from 107.5 to 112.3 ms between sessions. With #3801's
  base (111.36 D / 112.27 J) instead of 109.08 / 109.46, the same worker stack would read 1.116 D / 1.188 J instead of
  0.885 / 0.881. Planner alpha 0.1641 is fitted on such cross-run points. The two paired readings of the worker
  stack (1.044-1.051 D, 0.830-0.858 J) are the trustworthy ones.
- **Composition against the same run's measured arms (k).** The worker stack gives 0.623 D / 1.016 J; in CPU it
  gives 1.072 in both builds, quantised at 0.01 s. Atlas on the worker stack gives 1.068 D / 0.010 J. The factorial
  combination against its own measured mains gives 0.962 D / 1.179 J. The V6b+P6 pair against its arms gives 0.648 D
  / 1.197 J. In default, the worker stack's arms realised 1.69x their registration one at a time (13.89% against
  8.23%) but composed at 0.62. In jcc32 they realised 0.82 and composed additively. So the default build's 1.05
  comes from per-arm wins that do not add.
- **CPU readings of the worker stack against its registration** (the planner's CPU and wall ratios are equal, 0.9177
  / 0.9240) are 0.868 D / 0.936 J in the wks run and 0.939 / 0.795 in the atlas run.
- **The one-thread cells** (1t_fused -0.06 / 0.05; 1t_oneshot 1.10 / 1.03) are not ten-worker evidence and are not
  used.

## 4. #3940 on the direct route: the 0.960 is the whole process, not the call

The front-ranks verdict.json ratio is reproduced exactly as the geometric mean of the paired whole-process `wall`
ratios. Its base is 256.6 ms, which includes the file read, the verify pass and teardown. The bundle also records
the call itself (`api_s`, base 137.7 ms) and process CPU.

| corpus, build | verdict (whole-process wall) | the call (`api_s`) | process CPU |
|---|---|---|---|
| Wikidata x4, default | 0.9597 [0.9521, 0.9673] on 256.55 ms | **0.9307 [0.9178, 0.9438]** on 137.7 ms | 0.9345 [0.9236, 0.9455] |
| Wikidata x4, jcc32 | 0.9673 [0.9514, 0.9834] on 257.75 ms | **0.9232 [0.9065, 0.9402]** on 138.9 ms | 0.9294 [0.9129, 0.9462] |
| wikidata-distinct (2.67 GB), default | 0.9870 [0.9792, 0.9948] | 0.9873 [0.9793, 0.9952] | 0.9807 |
| wikidata-distinct (2.67 GB), jcc32 | 0.9879 [0.9835, 0.9923] | 0.9864 [0.9813, 0.9915] | 0.9794 |

- On the 135.9 ms in-situ call, #3940 saves **9.42 ms wall D [7.64, 11.17] and 10.44 ms J [8.13, 12.71]**. That is
  24.4 / 27.1 model ms x1 at the anchor, or 22.8 / 25.3 real ms x1. The CPU saving converted at 0.4126 gives the
  same wall (INV1/front-joint.md's 23.8 ms x1 x 0.4126 = 9.8 ms), so the direct route shows no wall super-additivity
  here. The gain over the price is a price error, not composition.
- The planner's direct-route price (map/prices.md:387, run K) is 0.9500 with its own +1.44 overlap, or 0.9402 naive.
  **The call's realisation is 1.16 [0.94, 1.37] D and 1.28 [1.00, 1.56] J against the naive price**, and 1.39 / 1.54
  against the overlap-inclusive price.
- W1's "direct" c = 0.80 x 0.836 = 0.669 takes the 0.80 from the whole-process ratio, (1 - 0.960) / (1 - 0.950). It
  then applies alpha a second time to a prediction that already carries the overlap. 0.80 x 0.836 equals, to three
  digits, the realisation against the naive price, computed from the wrong ratio.
- W2 carries #3940 at a realistic 17.63 model ms (the planner price) and a ceiling of 25.48. The measured call saving
  is 24.4-27.1, so the realistic term is 7-9.5 model ms low and the ceiling is about right.
- The climb screen's checked estimate for #3940 was 21.0 ms x1. The call realised 24.4-27.1, that is **1.16-1.29x**.
  CAL/VERDICT.md:21-23 and vocab/prices.md:160-161 record 14.1 (0.67x) from the whole-process ratio, and
  map/prices.md:441 says "about 1.25x overstated on x4" from the same reading.

## 5. W1's three c values, checked

| W1 value | derivation | finding |
|---|---|---|
| 1.051 "optimistic" | worker stack, default build, against its registration | Reproduced, and replicated at 1.044 in the atlas run. Default build only: jcc32 gives 0.830 and 0.858, and CPU readings give 0.80-0.94. Two-build mean 0.94-0.95. Never 1.04 in jcc32. |
| 0.836 "planner" | 1 - alpha, alpha fitted on three cross-run points | A fair central value; it lies at the upper quartile of the 4-9-body record (median 0.71, paired median 0.62). The fit's points are base-sensitive by about 0.25 (section 3). |
| 0.669 "direct" | 0.80 x 0.836 from #3940 | **Mis-derived** (section 4). The direct-route datum is 1.16-1.28 against the naive price. The number 0.669 itself still lies inside the par_fused record's interquartile range, but not for the reason W1 gives. |

## 6. Requirement on Wikidata x4, corrected

The need is unchanged: 135.0 model ms x1 at the anchor, or 126.1 real ms x1. Holding #3940 at its measured call
saving and applying c to W2's other 13 rows:

| case | W1 published | with #3940 measured: rest of the stack | c needed on the rest | c on the whole stack |
|---|---|---|---|---|
| realistic | 39.9 -> c >= 3.16-3.38 | 22.3 (whole stack 46.7-49.4) | >= 4.52-4.95 | >= 2.55-2.89 |
| every ceiling, no visit body | 121.7 -> 1.04-1.11 | 96.2 | **>= 1.05-1.15** | >= 1.02-1.12 |
| every ceiling + visit oracle | 176.0 -> 0.72-0.77 | 150.5 | >= 0.67-0.73 | >= 0.71-0.77 |

The wall at each c uses the default #3940 measurement. Each cell gives the anchor / real conversion, then GB/s.

| c | realistic | every ceiling, no visit body | + visit oracle |
|---|---|---|---|
| 0.622 paired 4-9-body median | 121.1/120.8 ms, 6.92/6.95 | 103.4/101.8, 8.11/8.24 | 90.4/87.9, 9.28/9.55 |
| 0.836 planner | 119.3/118.8, 7.03/7.06 | 95.5/93.3, 8.78/8.99 | 78.0/74.6, 10.75/11.25 |
| 0.951 best paired two-build mean | 118.3/117.7, 7.09/7.12 | 91.2/88.7, 9.20/9.45 | 71.3/67.4, 11.76/12.44 |
| 1.051 W1 optimistic (default only) | 117.4/116.8, 7.14/7.18 | 87.5/84.8, 9.58/9.90 | 65.5/61.2, 12.80/13.70 |
| 1.118 4-9-body maximum (one build) | 116.9/116.2, 7.18/7.22 | 85.0/82.1, 9.86/**10.22** | 61.7/57.1, 13.60/14.70 |
| 1.222 #3940 direct realisation, two-build mean | 116.0/115.2, 7.23/7.28 | 81.2/78.0, **10.33/10.76** | 55.6/50.6, 15.07/16.57 |
| 1.334 V6b+P6 pair, two-build mean | 115.0/114.2, 7.29/7.34 | 77.0/73.5, 10.89/11.41 | 49.1/43.7, 17.07/19.21 |

At realistic prices, no recorded c gets past 7.34 GB/s. With every ceiling and no visit body, 10 GB/s needs
c >= 1.05-1.15. The record reaches that only in one default-build cell (1.118, with a CI from -0.25 to 2.42), in the
two-body pair, and as #3940's single-body price realisation on direct. No stack of four or more bodies reaches it in
both builds.

## 7. Held-out, measured rather than projected

The output-reuse bundle measures the fresh first call (lap 0, output not reused) at v0.5.35 on the i9 with ten
workers. It covers Wikidata x4 and wikidata-distinct-1200, which is 853,199,974 B, under the 1 GiB cap.

| build, arm | x4 call | distinct-1200 call | per 838.8 MB | GB/s | per byte against x4: wall / CPU / user / sys |
|---|---|---|---|---|---|
| default, 0 (n 12) | 136.5 ms | 232.2 ms | 228.2 ms | 3.68 | x1.672 / 1.685 / 1.808 / 1.163 |
| default, api (n 12) | 137.8 | 233.0 | 229.1 | 3.66 | x1.663 / 1.676 / 1.815 / 1.107 |
| jcc32, 0 (n 8) | 137.4 | 233.2 | 229.3 | 3.66 | x1.669 / 1.648 / 1.775 / 1.127 |
| jcc32, api (n 8) | 139.1 | 233.8 | 229.8 | 3.65 | x1.652 / 1.655 / 1.783 / 1.138 |

- **Held-out does x1.65-1.67 the wall a byte, not x1.31-1.38.** On the in-situ 135.9 ms that is 224.5-227.2 ms
  (absolute 228.2-229.8), against W1's 177.7-187.4. So 10 GB/s on held-out needs **365.0-378.8 model ms x1**, not
  243.4-268.7.
- If the fresh-output path stays at x1.0, as W1 assumes, held-out inversion work is 416.7-429.4 model ms per 838.8
  MB. That is x1.27-1.41 W1's projection.
- W2's held-out stack is 50.4 realistic, 153.2 at every ceiling with no visit body and 249.4 with the visit oracle.
  Required c is below. "Scaled" means every held-out body value grows with the extra work, x1.27-1.41 (UNKNOWN).

| case | unscaled | scaled |
|---|---|---|
| realistic | c >= 7.24-7.51 | 5.14-5.91 |
| every ceiling, no visit body | c >= 2.38-2.47 | 1.69-1.95 |
| every ceiling + visit oracle | c >= 1.46-1.52 | 1.04-1.19 |

- **The STOP holds on held-out blocks at every recorded c (0.006-1.444) without a visit body,** even fully scaled.
  With the visit oracle it holds at every c up to the best two-build mean of 0.951. It becomes reachable only at
  c >= 1.04-1.19 with every ceiling, the oracle and the full scaling together. W1's "at c = 1.051 only with every
  ceiling" (every ceiling plus the full visit oracle, section F and line 213) needs x1.39 scaling as well once the
  measured call is used.
- **Caveats.**
  - map/harness.md excludes distinct-1200 as a held-out validation set because it overlaps the searched blocks. It
    is used here only as the regime measure of distinct blocks.
  - pic-distinct-heldout has more program blocks (90% against 77%), so it is if anything costlier a byte.
  - W2's held-out #3940 term (25.1 realistic / 36.3 ceiling) is unmeasured on distinct-1200. Front-ranks'
    wikidata-distinct (2.67 GB, above 1 GiB, 366.5 ms per 838.8 MB, another regime) measured only 12.1 model ms per
    838.8 MB. Using that would make held-out worse.

## 8. The c the evidence supports

- **Large planner-priced stacks at ten workers** (par_fused, 4-9 bodies, the only stacks on record): central 0.6-0.8
  (paired median 0.62, all-cell median 0.71), interquartile 0.58-0.88, single-cell range 0.006-1.118. Per stack, the
  two-build mean is 0.29-0.95 and the two-build minimum at most 0.86. For the climb's stack, 10+ bodies across six
  families, the evidence supports **c ~ 0.7-0.8 central, range 0.29-0.95** (per-stack two-build means). Planner alpha's 0.836 is a fair central value.
  1.05 is the default-build reading of one four-body stack.
- **c >= 1.04 on record.** It appears in:
  - three default-build cells of 4-5-body stacks;
  - the two-body V6b+P6 pair in both builds (1.22 / 1.44, wide CIs);
  - #3940 on direct as a single two-stage body's price realisation (1.16 / 1.28 against the naive price).

  It is not plausible for a 10+ body stack in both builds on this record. It is not excluded on `10t_direct`, where
  no stack has been measured; W1 itself lists c on a direct stack as UNKNOWN.
- **Climb bodies are new operations priced by the climb's screen.** No climb body has been measured. The calibration
  record shows new-operation forecasts 30-150%+ optimistic: split-flatq realised 0.17-0.35, and D5 flipped sign. The
  copy/skip bookkeeping calibration sits at 0.73-0.78. The only true positive (#3940) realised 1.16-1.29 of its
  checked estimate on the call. Per-body realisation is therefore about 0.2-1.3, so a composed c above 1 for the
  climb's stack would need both optimistic realisation and additive composition.

## 9. Verdict and what would break it

**STANDS.**

- At realistic prices 10 GB/s needs c >= 2.55-2.89 on the whole Wikidata x4 stack, or c >= 4.5-5.0 on the bodies
  other than #3940. On held-out it needs c >= 5.1-7.5. The highest c recorded anywhere is 1.444, on a two-body pair
  in one build. The UNKNOWN terms in this lens are c for a multi-body stack on `10t_direct`, held-out body scaling and
  climb-body realisation. Within their recorded ranges, none can move the realistic-price conclusion.
- **Closest gap.** On Wikidata x4, every family at its floor-priced ceiling with no visit body needs c >= 1.05-1.15.
  This is W1's reopen condition (b), with the threshold corrected from 1.04. The record touches it only in
  single-build or two-part cells.
- **What would break it.** A stack of 10+ bodies measured on `10t_direct` in both builds at c >= 1.05-1.15, with
  every family at its ceiling. On held-out, c >= 1.04-1.19 together with a visit body at its oracle and full scaling.
  A realistic-price break would need a whole-stack c of about 2.6, which nothing recorded approaches.
- **Corrected requirement.**
  - x4: 126.1-135.0 ms x1 at c = 1. With #3940 at its measured 24.4-27.1 model ms, the other rows must supply
    100.8-110.6 ms x1 divided by c.
  - Held-out: 365.0-378.8 model ms x1 per 838.8 MB.

## 10. Errors found

1. **The 0.669 "direct realisation" scenario is mis-derived.** It uses the whole-process wall ratio (0.960, base
   256.6 ms) in place of the call (0.9307 D / 0.9232 J), then applies alpha twice. Corrected: 1.16-1.28 against the
   naive price.
2. **The same misread sits in three other records.** map/prices.md:441 says "about 1.25x overstated".
   CAL/VERDICT.md:21-23 and vocab/prices.md:160-161 give 14.1 ms x1, 0.67x, and 4.6 on held-out. The checked
   screen's #3940 estimate in fact realised 1.16-1.29x on the call. This is a calibration input, so the "realisation
   factor" guidance needs its sign turned.
3. **1.051 is the default build only.** The jcc32 build gives 0.830 for the same stack, and replication gives 1.044 /
   0.858. Under the campaign's two-build rule it is at best about 0.86 (minimum) or 0.95 (mean).
4. **W2's realistic #3940 term (17.63) is below its measured call saving (24.4-27.1).** The realistic stack becomes
   46.7-49.4 and the needed whole-stack c becomes 2.55-2.89, against W1's 3.16-3.38. The STOP still holds.
5. **W1's held-out call projection (177.7-187.4 ms, x1.31-1.38) is 37-52 ms below the measured fresh call**
   (224.5-229.8 ms per 838.8 MB, x1.65-1.67, i9, v0.5.35). The held-out requirement becomes 365.0-378.8, not
   243.4-268.7. The correction strengthens the held-out STOP.

A sibling verifier's script (verify_accounting_route_stop.py) also reads `api_s` for #3940. It was not consulted for
any number here.

## Appendix: witness output

```
$ python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_factor-heldout_c.py
== 1. Recorded multi-body stacks at ten workers on Wikidata x4: c = measured saving / planner naive saving
  1a worker-kernel-stack (V6b+P6+r7a+r7b), bundle ad3175cab36d (planner 7d1b5da3, frozen, naive sum)
    default 10t_par_fused stack 0.9135 [0.8819, 0.9463] pred 0.9177 (arms' preds sum 8.23%) -> c 1.051 [0.65, 1.43]; CPU c 0.868; vs measured arms 0.623 (CPU 1.072) | pair v6b+p6 0.9529 pred 0.9615 -> c 1.223 [-0.11, 2.48], vs its arms 0.648
    default 1t_fused      stack 1.0050 [0.9697, 1.0416] pred 0.9178 (arms' preds sum 8.22%) -> c -0.061 [-0.51, 0.37]; CPU c -0.176; vs measured arms -0.075 (CPU -0.333) | pair v6b+p6 0.9826 pred 0.9610 -> c 0.446 [-0.46, 1.32], vs its arms 0.443
    default 1t_oneshot    stack 0.9248 [0.9140, 0.9356] pred 0.9315 (arms' preds sum 6.86%) -> c 1.098 [0.94, 1.26]; CPU c 1.042; vs measured arms 0.861 (CPU 1.000) | pair v6b+p6 0.9564 pred 0.9683 -> c 1.375 [1.07, 1.68], vs its arms 0.944
    jcc32   10t_par_fused stack 0.9369 [0.9059, 0.9688] pred 0.9240 (arms' preds sum 7.61%) -> c 0.830 [0.41, 1.24]; CPU c 0.936; vs measured arms 1.016 (CPU 1.072) | pair v6b+p6 0.9532 pred 0.9676 -> c 1.444 [0.85, 2.03], vs its arms 1.197
    jcc32   1t_fused      stack 0.9960 [0.9563, 1.0373] pred 0.9237 (arms' preds sum 7.64%) -> c 0.052 [-0.49, 0.57]; CPU c 0.190; vs measured arms 5.000 (CPU nan) | pair v6b+p6 0.9865 pred 0.9671 -> c 0.410 [-0.69, 1.47], vs its arms 15.000
    jcc32   1t_oneshot    stack 0.9343 [0.9298, 0.9388] pred 0.9361 (arms' preds sum 6.38%) -> c 1.028 [0.96, 1.10]; CPU c 1.117; vs measured arms 0.989 (CPU 1.332) | pair v6b+p6 0.9616 pred 0.9731 -> c 1.428 [1.27, 1.59], vs its arms 1.043
  1b plan.py:42-55 COMPOSITION_OVERLAP_CALIBRATION (cross-run, anchored to par_fused 109.08 ms; default only)
    #3772 worker-kernel-stack                  naive saving 8.98 ms, measured 7.95 ms -> c 0.885
    #3780 stack + split-flatq                  naive saving 13.29 ms, measured 10.47 ms -> c 0.788
    #3786 stack + split-flatq + retained-rank  naive saving 16.84 ms, measured 14.59 ms -> c 0.866
    #3772 worker-kernel-stack                  naive saving 8.32 ms, measured 7.33 ms -> c 0.881 (jcc32)
    cross-run c moves with the base: the atlas run's frozen parents carry plain par_fused at 111.36 D / 112.27 J (#3801), which would give c 1.116 D / 1.188 J for the same stack
  1c atlas stack (I1b+D1+D9+D5+H2), bundle 42257b855b9f; planner prediction with alpha 0.1641, naive = alpha removed
    default on pf_wk   stack 0.9755 [0.9608, 0.9905] pred 0.9648 (naive 0.9579) -> c 0.581 [0.22, 0.93], vs alpha-pred 0.695; CPU c 0.586; vs measured arms 1.068
    jcc32   on pf_wk   stack 0.9998 [0.9635, 1.0374] pred 0.9660 (naive 0.9594) -> c 0.006 [-0.92, 0.90], vs alpha-pred 0.007; CPU c 0.233; vs measured arms 0.010
    default on pf_base stack 0.9563 [0.9055, 1.0099] pred 0.9673 (naive 0.9609) -> c 1.118 [-0.25, 2.42], vs alpha-pred 1.337; CPU c 0.851
    jcc32   on pf_base stack 0.9780 [0.9448, 1.0123] pred 0.9685 (naive 0.9623) -> c 0.583 [-0.33, 1.46], vs alpha-pred 0.698; CPU c 0.450
  1c' same rounds of the atlas run (estimator = summary.json's paired geometric mean, checked)
    default 10t_par_fused       worker-kernel-stack, paired (atlas run)  0.9140 [0.8817, 0.9475] vs naive 0.9177 -> c 1.044 [0.64, 1.44]; CPU ratio 0.9227
    default 10t_par_fused       worker stack + atlas, nine bodies        0.8917 [0.8511, 0.9342] vs naive 0.8791 -> c 0.895 [0.54, 1.23]; CPU ratio 0.9001
    default 10t_par_fused_inmem worker-kernel-stack, paired (atlas run)  0.9502 [0.9179, 0.9836] vs naive 0.9177 -> c 0.605 [0.20, 1.00]; CPU ratio 0.9477
    default 10t_par_fused_inmem worker stack + atlas, nine bodies        0.9264 [0.8972, 0.9566] vs naive 0.8791 -> c 0.609 [0.36, 0.85]; CPU ratio 0.9271
    jcc32   10t_par_fused       worker-kernel-stack, paired (atlas run)  0.9348 [0.9069, 0.9636] vs naive 0.9240 -> c 0.858 [0.48, 1.23]; CPU ratio 0.9396
    jcc32   10t_par_fused       worker stack + atlas, nine bodies        0.9346 [0.8947, 0.9763] vs naive 0.8864 -> c 0.576 [0.21, 0.93]; CPU ratio 0.9306
    jcc32   10t_par_fused_inmem worker-kernel-stack, paired (atlas run)  0.9407 [0.9336, 0.9478] vs naive 0.9240 -> c 0.781 [0.69, 0.87]; CPU ratio 0.9367
    jcc32   10t_par_fused_inmem worker stack + atlas, nine bodies        0.9325 [0.9270, 0.9379] vs naive 0.8864 -> c 0.595 [0.55, 0.64]; CPU ratio 0.9256
  1d factorial S* (R+B+S+M) on worker-kernel-stack (planner naive and alpha from v5/prediction.json)
    default factorial run  0.9592 [0.9421, 0.9766] planner naive 0.9289 -> c 0.574 [0.33, 0.81]; vs alpha-pred 0.686; vs earlier-measured arms with alpha 0.742
    default frozen confirm 0.9542 [0.9225, 0.9870] planner naive 0.9289 -> c 0.644 [0.18, 1.09]; vs alpha-pred 0.770; vs earlier-measured arms with alpha 0.833
    default same-run main effects sum 0.04333 log, combination 0.04168 -> c vs its own measured mains 0.962
    jcc32   factorial run  0.9542 [0.9270, 0.9822] planner naive 0.9279 -> c 0.635 [0.25, 1.01]; vs alpha-pred 0.760; vs earlier-measured arms with alpha 0.674
    jcc32   frozen confirm 0.9627 [0.9434, 0.9823] planner naive 0.9279 -> c 0.518 [0.25, 0.78]; vs alpha-pred 0.619; vs earlier-measured arms with alpha 0.549
    jcc32   same-run main effects sum 0.03973 log, combination 0.04684 -> c vs its own measured mains 1.179
  ---- 22 ten-worker cells of stacks with 4-9 bodies, c vs planner naive: median 0.712, quartiles 0.586 .. 0.877, range 0.006 .. 1.118; c >= 1.04 in 3, all default build (worker-kernel-stack, paired (wks run) default 1.051, atlas stack on pf_base default 1.118, worker-kernel-stack, paired (atlas run) default 1.044)
  ---- per stack, both builds (rule 5): min / mean of (default, jcc32):
         worker-kernel-stack, paired (wks run)                0.830 / 0.941
         V6b+P6 pair, paired (wks run)                        1.223 / 1.334
         #3772 worker-kernel-stack, cross-run                 0.881 / 0.883
         atlas stack on pf_wk                                 0.006 / 0.293
         atlas stack on pf_base                               0.583 / 0.851
         worker-kernel-stack, paired (atlas run)              0.858 / 0.951
         worker stack + atlas, nine bodies                    0.576 / 0.736
         worker-kernel-stack, paired (atlas run), in-memory input 0.605 / 0.693
         worker stack + atlas, nine bodies, in-memory input   0.595 / 0.602
         factorial S* (factorial run)                         0.574 / 0.605
         factorial S* (frozen confirm)                        0.518 / 0.581
  ---- paired (same-round) cells only, 18: median 0.622, quartiles 0.581 .. 0.851; cross-run cells move about +-0.25 with the base session (1b), so they are listed but kept out of the bounds below
  ---- 4-9 body stacks, paired: best two-build minimum 0.858, best two-build mean 0.951; the two-body V6b+P6 pair 1.223 / 1.334 (the only stack >= 1.04 in both builds; CIs in 1a)

== 2. #3940 front-ranks on the direct route (bundle b9f4af4601ea): whole-process wall against the call itself
  default wikidata-x4       verdict 0.9597 [0.9521, 0.9673] on base 256.55 ms = whole-process wall (recomputed 0.9597 [0.9521, 0.9673]); the call (api_s, base 137.7 ms) 0.9307 [0.9178, 0.9438]; process CPU 0.9345 [0.9236, 0.9455]
  default wikidata-distinct verdict 0.9870 [0.9792, 0.9948] on base 1530.90 ms = whole-process wall (recomputed 0.9870 [0.9792, 0.9948]); the call (api_s, base 1167.0 ms) 0.9873 [0.9793, 0.9952]; process CPU 0.9807 [0.9738, 0.9875]
  jcc32   wikidata-x4       verdict 0.9673 [0.9514, 0.9834] on base 257.75 ms = whole-process wall (recomputed 0.9673 [0.9514, 0.9834]); the call (api_s, base 138.9 ms) 0.9232 [0.9065, 0.9402]; process CPU 0.9294 [0.9129, 0.9462]
  jcc32   wikidata-distinct verdict 0.9879 [0.9835, 0.9923] on base 1544.85 ms = whole-process wall (recomputed 0.9879 [0.9835, 0.9923]); the call (api_s, base 1174.0 ms) 0.9864 [0.9813, 0.9915]; process CPU 0.9794 [0.9725, 0.9863]
  planner on direct: 0.9500 with overlap, 0.9402 naive (map/prices.md:387); W1 used 0.960 x 135.9 ms -> 5.44 ms
  default call saving 9.42 ms of 135.9 [7.64, 11.17] = 24.4 model ms x1 at the anchor (22.8 real ms x1); realisation vs planner naive 1.16 [0.94, 1.37], vs planner with overlap 1.39 [1.12, 1.64] (W1: 0.80)
  jcc32   call saving 10.44 ms of 135.9 [8.13, 12.71] = 27.1 model ms x1 at the anchor (25.3 real ms x1); realisation vs planner naive 1.28 [1.00, 1.56], vs planner with overlap 1.54 [1.20, 1.87] (W1: 0.80)
  W2 carries #3940 at realistic 17.63 / ceiling 25.48 model ms; its measured call saving is 24.4-27.1
  climb screen: checked est 21.0 ms x1 against the call's 24.4-27.1 model ms x1 -> realisation 1.16-1.29 (CAL/VERDICT.md:21-22 and vocab/prices.md:160 read 14.1, 0.67x, from the whole-process ratio)

== 3. W1's requirement (135.0 model ms x1 at the anchor; 126.1 real ms x1) with #3940 at its measured call saving and c on W2's other 13 rows
  W1 as published: realistic 39.9, ceilings 121.7 (no visits), 176.0 (visit oracle); c needed 3.16-3.38 / 1.04-1.11 / 0.72-0.77
  default #3940 measured 24.4 model (22.8 real); whole realistic stack 46.7 model ms: realistic rest 22.3 -> c >= 4.63 (real) / 4.95 (anchor); ceilings, no visit body rest 96.2 -> c >= 1.07 (real) / 1.15 (anchor); ceilings + visit oracle rest 150.5 -> c >= 0.69 (real) / 0.73 (anchor)
  jcc32   #3940 measured 27.1 model (25.3 real); whole realistic stack 49.4 model ms: realistic rest 22.3 -> c >= 4.52 (real) / 4.84 (anchor); ceilings, no visit body rest 96.2 -> c >= 1.05 (real) / 1.12 (anchor); ceilings + visit oracle rest 150.5 -> c >= 0.67 (real) / 0.72 (anchor)
  wall at each c (default #3940 measured; anchor / real conversion), GB/s on Wikidata x4:
    W1 direct 0.669                                realistic 120.7/120.3 ms 6.95/6.97 | every ceiling, no visit body 101.7/99.9 ms 8.25/8.39 | + visit oracle 87.7/84.9 ms 9.57/9.87
    paired 4-9 body median 0.622                   realistic 121.1/120.8 ms 6.92/6.95 | every ceiling, no visit body 103.4/101.8 ms 8.11/8.24 | + visit oracle 90.4/87.9 ms 9.28/9.55
    W1 planner 0.836                               realistic 119.3/118.8 ms 7.03/7.06 | every ceiling, no visit body 95.5/93.3 ms 8.78/8.99 | + visit oracle 78.0/74.6 ms 10.75/11.25
    best paired two-build min 0.858                realistic 119.1/118.6 ms 7.04/7.07 | every ceiling, no visit body 94.7/92.4 ms 8.86/9.08 | + visit oracle 76.7/73.2 ms 10.93/11.46
    best paired two-build mean 0.951               realistic 118.3/117.7 ms 7.09/7.12 | every ceiling, no visit body 91.2/88.7 ms 9.20/9.45 | + visit oracle 71.3/67.4 ms 11.76/12.44
    W1 optimistic 1.051 (default only)             realistic 117.4/116.8 ms 7.14/7.18 | every ceiling, no visit body 87.5/84.8 ms 9.58/9.90 | + visit oracle 65.5/61.2 ms 12.80/13.70
    4-9 body maximum 1.118 (one build)             realistic 116.9/116.2 ms 7.18/7.22 | every ceiling, no visit body 85.0/82.1 ms 9.86/10.22 | + visit oracle 61.7/57.1 ms 13.60/14.70
    #3940 direct realisation, two-build mean 1.222 realistic 116.0/115.2 ms 7.23/7.28 | every ceiling, no visit body 81.2/78.0 ms 10.33/10.76 | + visit oracle 55.6/50.6 ms 15.07/16.57
    V6b+P6 pair two-build mean 1.334               realistic 115.0/114.2 ms 7.29/7.34 | every ceiling, no visit body 77.0/73.5 ms 10.89/11.41 | + visit oracle 49.1/43.7 ms 17.07/19.21

== 4. Held-out regime measured (output-reuse bundle 4cc6dcbb60a7, v0.5.35 pin 67c0573e, i9, ten workers, fresh output)
  default arm 0   first call: x4 136.5 ms (n 12); distinct-1200 232.2 ms for 853199974 B (n 12) = 228.2 ms per 838.8 MB, 3.68 GB/s; per byte wall x1.672, CPU x1.685 (user x1.808, sys x1.163)
  default arm api first call: x4 137.8 ms (n 12); distinct-1200 233.0 ms for 853199974 B (n 12) = 229.1 ms per 838.8 MB, 3.66 GB/s; per byte wall x1.663, CPU x1.676 (user x1.815, sys x1.107)
  jcc32   arm 0   first call: x4 137.4 ms (n 8); distinct-1200 233.2 ms for 853199974 B (n 8) = 229.3 ms per 838.8 MB, 3.66 GB/s; per byte wall x1.669, CPU x1.648 (user x1.775, sys x1.127)
  jcc32   arm api first call: x4 139.1 ms (n 8); distinct-1200 233.8 ms for 853199974 B (n 8) = 229.8 ms per 838.8 MB, 3.65 GB/s; per byte wall x1.652, CPU x1.655 (user x1.783, sys x1.138)
  W1 section F projects 177.7-187.4 ms per 838.8 MB (x1.31-1.38, 4.48-4.72 GB/s)
  held-out call per 838.8 MB: x1.652-1.672 the same session's x4 call = 224.5-227.2 ms on the in-situ 135.9 (absolute 228.2-229.8) -> 10 GB/s needs 365.0-378.8 model ms x1 before composition (W1: 243.4-268.7)
  implied held-out inversion work 416.7-429.4 model ms per 838.8 MB (fresh-output 120.2 held x1.0, as W1) = x1.27-1.41 W1's projected 304.7-327.9
  W2 held-out stack: realistic 50.4, ceilings 153.2 (no visits), 249.4 (visit oracle); its #3940 term 25.1 realistic / 36.3 ceiling against a measured 12.1 per 838.8 MB on the front-ranks wikidata-distinct (2.67 GB, 366.5 ms a 838.8 MB there: another regime, caveat only)
    realistic                  50.4 -> c >= 7.24-7.51 unscaled; 5.14-5.91 if every held-out value scales x1.27-1.41
    ceilings, no visit body   153.2 -> c >= 2.38-2.47 unscaled; 1.69-1.95 if every held-out value scales x1.27-1.41
    ceilings + visit oracle   249.4 -> c >= 1.46-1.52 unscaled; 1.04-1.19 if every held-out value scales x1.27-1.41
    W1 direct 0.669                                every ceiling x c: 102.5 (no visits) / 166.9 (visit oracle), scaled up to 144.4 / 235.2 -> no visit body UNREACHABLE; visit oracle UNREACHABLE
    paired 4-9 body median 0.622                   every ceiling x c: 95.3 (no visits) / 155.1 (visit oracle), scaled up to 134.3 / 218.7 -> no visit body UNREACHABLE; visit oracle UNREACHABLE
    W1 planner 0.836                               every ceiling x c: 128.1 (no visits) / 208.5 (visit oracle), scaled up to 180.5 / 293.9 -> no visit body UNREACHABLE; visit oracle UNREACHABLE
    best paired two-build min 0.858                every ceiling x c: 131.4 (no visits) / 214.0 (visit oracle), scaled up to 185.2 / 301.6 -> no visit body UNREACHABLE; visit oracle UNREACHABLE
    best paired two-build mean 0.951               every ceiling x c: 145.7 (no visits) / 237.3 (visit oracle), scaled up to 205.3 / 334.4 -> no visit body UNREACHABLE; visit oracle UNREACHABLE
    W1 optimistic 1.051 (default only)             every ceiling x c: 161.0 (no visits) / 262.2 (visit oracle), scaled up to 226.9 / 369.5 -> no visit body UNREACHABLE; visit oracle reachable only if every value scales x1.39
    4-9 body maximum 1.118 (one build)             every ceiling x c: 171.2 (no visits) / 278.8 (visit oracle), scaled up to 241.3 / 393.0 -> no visit body UNREACHABLE; visit oracle reachable only if every value scales x1.31
    #3940 direct realisation, two-build mean 1.222 every ceiling x c: 187.1 (no visits) / 304.7 (visit oracle), scaled up to 263.7 / 429.4 -> no visit body UNREACHABLE; visit oracle reachable only if every value scales x1.20
    V6b+P6 pair two-build mean 1.334               every ceiling x c: 204.3 (no visits) / 332.7 (visit oracle), scaled up to 288.0 / 468.9 -> no visit body UNREACHABLE; visit oracle reachable only if every value scales x1.10
```
