# Overnight decoder results and handoff

20 December 2026 · i9-10900K · Wikidata ×4 · 10 threads · full decode

**Retained ranks took 94.494 ms, or 8.877 GB/s.** The paired comparison
supports keeping the constructor for a breadth study. The three width
queues missed both gates. Neither change is enabled in production.
The target of 10 GB/s on 838,800,784 bytes is 83.8800784 ms. That leaves
**10.614 ms** to find on the best experimental arm.

The [working journal](2026-12-20-astra-codesign.md) preserves the order
of the freezes, corrections, trials and readbacks. This handoff reconciles
the forecasts, including the ones that used a projected control.
Full decode includes the other routes, output and CRCs. All rates here
use decimal GB. D means the default build layout and J means JCC32,
with branches placed within 32-byte boundaries. Both use the stated
experimental features. A default layout does not imply a release binary.

[Forecasts](#1-forecasts-and-physical-results) ·
[All 29 prices](#2-the-29-proposals-in-price-order) ·
[Method](#3-method-and-corrections) ·
[Reusable parts](#4-what-can-be-reused) ·
[Priorities](#5-next-work-in-priority-order) ·
[Handoff](#6-handoff)

## 1. Forecasts and physical results

### The chain of absolute times

All entries are milliseconds. Error is measured minus forecast. Read
each D and J pair left to right. The two samples of the split worker
come from different registrations. A1 and W1 both start from that
worker. W1 has no retained-rank code.

| Decoder and evidence | D forecast → i9 | D error | J forecast → i9 | J error |
|---|---:|---:|---:|---:|
| Parallel fused route, #3762 | 110.04 → 109.08 | −0.96 | 110.30 → 109.46 | −0.84 |
| Worker stack, #3772, raw planner | 100.98 → 101.13 | +0.15 | 101.91 → 102.13 | +0.22 |
| Same stack scaled to #3762 | 100.10 → 101.13 | +1.03 | 101.14 → 102.13 | +0.99 |
| Stack plus split-flatq, #3780 as the A1 control | **95.790 → 98.614** | **+2.824** | 96.790 → 99.295 | +2.505 |
| Same #3780 source as the W1 control | 95.790 → 98.310 | +2.520 | 96.790 → 98.900 | +2.110 |
| A1 retained ranks, #3786 | **92.239 → 94.494** | **+2.255** | 93.764 → 94.980 | +1.216 |
| W1 width queues, #3791, frozen kernel transfer | **97.849 → 98.539** | **+0.690** | 97.982 → 98.804 | +0.822 |

The original [split prediction](https://github.com/lmmx/mibz2/blob/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de/research/composition-probes/worker-stack-split-flatq/prediction.json)
also gave a possible L2 bonus range of 93.5–95.5 D and 94.5–96.5 J.
Both observed controls exceed even the slower ends. The stack took
101.13 ms, 8.29 GB/s. The first split control took 98.614 ms,
8.506 GB/s. Those samples came from separate runs. There is no matched
stack versus split comparison in these two experiments. The controls
do not resolve #3780's interval, cache-counter, in-memory, breadth or
memory gates. The release reference of 5.77 GB/s is historical.

W1 had three distinct estimates. The first charged the proposed events
on the projected parent, **95.019 / 96.173**. Substituting the first
measured parent gave **97.843 / 98.678**, preserving all prices. The
[registered transfer](../../research/composition-probes/carried-facts/results/W1-forecast.json)
instead multiplied only the 17.3692 / 17.4614 single-file core-ms for
assignment, sealing and wiring by the measured local kernel ratios
0.894068 / 0.819262. That gave **97.849 / 97.982**. Relative to the original paper prices the W1
measurements ran +3.520 / +2.631 ms slower. Relative to the translated
prices they ran +0.696 / +0.126 ms slower. The last line in the table
uses the frozen kernel transfer. Keeping all three
prevents a change of baseline from masquerading as an improved kernel.

### What was measured together

The gate used the median of the sixteen within-pair wall ratios per
build. Divide the separate arm medians only to describe the two arms.
Each experiment comprised two eight-round batches and four arms.
Both registrations required a ratio at most 0.99 D and below 1 J.
The A1 verdict covers this development comparison only.

| Trial | Wall D or J in ms | GB/s | Forecast ratio → paired i9 | Error in points | Wins | Paired CPU | Peak KiB control → trial |
|---|---:|---:|---:|---:|---:|---:|---:|
| A1 D | 98.614 → 94.494 | 8.506 → 8.877 | 0.962933 → 0.962879 | −0.0054 | 14/16 | 0.963592 | 120,584 → 121,224 |
| A1 J | 99.295 → 94.980 | 8.448 → 8.831 | 0.968740 → 0.955623 | −1.3118 | 15/16 | 0.963756 | 120,420 → 117,224 |
| W1 D | 98.310 → 98.539 | 8.532 → 8.512 | 0.992238 → 1.002927 | +1.0689 | 6/16 | 1.005208 | 120,560 → 124,096 |
| W1 J | 98.900 → 98.804 | 8.481 → 8.490 | 0.986778 → 1.000015 | +1.3237 | 8/16 | 0.994845 | 120,736 → 121,376 |

* **A1 KEEP.** The median times differ by 4.120 ms D. Paired savings
  were 3.712% D and 4.438% J. Both batches won in both builds.
  Aggregate time ratios were 0.972159 / 0.944046 and process CPU medians
  were 960 → 925 / 970 → 930 ms. The 6.64 ms difference from #3772
  includes both the change of parent and a change of run.
* **W1 STOP.** The aligned arm median looks slightly better, but the
  registered paired statistic missed. CPU medians were 960 → 960 /
  970 → 960 ms. Aggregate ratios were 1.023344 / 0.999072. Rounds
  5 and 10 contributed 32.943 of the 37.172 ms extra D time. Both
  orders and both batches still lost on D. Omitting any one pair for
  sensitivity gives 1.002692–1.003161 D against 0.962870–0.962888 for
  A1. Every observation remains in the decisions.

The [A1 readback](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/i9.json)
and [W1 readback](../../research/composition-probes/carried-facts/results/W1-i9.json)
contain all ratios. The two attempts used 287.437 and 285.599 seconds
of their separate 1,200-second budgets. Verification covered both
archive hashes per experiment, the repeated first batch in the final
bundle, the exact grid, scorer and output identity on all 128 samples.
There were no physical treatments for B1, B2, R1 or the other 27
sweep entries. Their projected milliseconds below are paper or local
results.

### Why the forecasts were optimistic

The split projection charged **+18.88 CPU-ms** for MTF and credited
**−72.28 CPU-ms** for pass 1 on four copies. It assumed all **53.40**
net CPU-ms would transfer to a ten-core reduction of **5.34 ms**. It
gave wiring zero further credit. Across runs D realised 2.516 ms in
the first control and 2.820 ms in the second, roughly 47% and 53% of
that saving. J realised 2.835 and 3.230 ms. The first control exceeded
the forecast by **2.95% D and 2.59% J**. A1 inherited that optimistic
parent, putting D **2.44%** above the forecast even though the marginal
ratio was almost exact.

The missing quantity is the **change in the cost of the surrounding
pipeline when the stages are composed**. In
[`plan.py`](../../research/cost-map/plan.py), `_combine_wall` adds
stage CPU times and extra work, then applies a fixed 1.04 tail and
synchronisation factor over ten cores in `10t_par_fused`. For a change
priced on one file this is 0.416 wall-ms per core-ms. The older split
estimate used 0.100 per four-copy CPU-ms. Switching that to 0.104 would
predict another 0.214 ms of saving, moving the wrong way.

A useful accounting identity for the next forecast is

    measured wall = measured parent + κ × isolated CPU change
                  + interaction on the chosen parent + run shift

The interaction includes changes in the price of shared work, including
which stores disappear, which branches remain and what the next stage
finds resident. The split forecast put 185 of 233 queues within 256 KiB.
The [active-byte census](https://github.com/lmmx/mibz2/blob/8476ee54584735087af05e429db149cbb1a3db57/frontier/deltas/2026-12-19-v6b-and-split-flatq-stack-coordination.md)
counted **186 of 233**, averaging 225.42 KiB, against one for the old
queue. That is a capacity test. It cannot establish that the queue
stays hot beside the arena, tape and output.
A change in the tail of the block schedule can also change effective κ.
The controls reveal a residual of about 2–3 ms. No stage counters or
paired #3772 arm in these runs identify how much came from cache,
branch behaviour, layout, clock, scheduling or a different original
price. Treat the residual as conditional on this parent. Applying a
universal 3% surcharge would spoil the good A1 incremental estimate.

We can separate the known terms exactly. Let `P` be the assumed parent,
`C` the observed control median, `p` the predicted multiplier, `r` the
measured paired multiplier and `A` the candidate median. Then
`A − Pp = (C − P)p + C(r − p) + (A − Cr)`. The final term arises
because taking a median and multiplying do not generally commute.

| Trial | Parent shift, ms | Paired miss, ms | Estimator, ms | Total error, ms |
|---|---:|---:|---:|---:|
| A1 D | +2.719 | −0.005 | −0.459 | +2.255 |
| A1 J | +2.427 | −1.303 | +0.092 | +1.216 |
| W1 D | −0.302 | +1.051 | −0.059 | +0.690 |
| W1 J | −0.390 | +1.309 | −0.098 | +0.822 |

Figures are rounded independently. A1 mainly missed on the parent.
W1 already used a measured parent. The gain seen in its isolated scope
failed to transfer. The [W1 accounting](../../research/composition-probes/carried-facts/results/W1-splits.json)
retains the unrounded terms. Future forecasts should name the parent
pin, report a conditional change separately from absolute time, and
bound the interaction with a matched whole-worker comparison on that
parent before stacking any second change.

### Earlier i9 comparisons used to choose the parent

For completeness these are the measured arms from the
[#3772 archive](https://github.com/lmmx/mibz2/blob/05a14bed0747f99e2df081ec563a7417646b6642/worker-kernel-stack-i9/run-20261219T230725Z.tar.gz),
SHA-256 `ad3175cab36d9871edaff31cc8f60699010bb28887d5a28c702a1916dbc4df09`.
Each row uses the frozen `prediction.json` and the reported ratios in
`report.md`, 12 rounds per cell. The first columns give raw planner,
scaled planner and observed wall in ms. The scaling uses the earlier
[parallel fused forecast](https://github.com/lmmx/mibz2/blob/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de/research/composition-probes/par-fused-10t/prediction.json)
and its observed baseline. The within-run ratio is the archive's own
statistic.

| Arm | D plan / scaled / i9 | J plan / scaled / i9 | D predicted → observed ratio | J predicted → observed ratio | Original decision |
|---|---:|---:|---:|---:|---|
| pf_base | 110.04 / 109.08 / 108.95 | 110.30 / 109.46 / 109.41 | 1.0000 → 1.0000 | 1.0000 → 1.0000 | Control |
| pf_v6b | 108.33 / 107.38 / 107.40 | 108.57 / 107.74 / 108.94 | 0.9844 → 0.9783 | 0.9843 → 0.9905 | HOLD |
| pf_p6 | 107.52 / 106.58 / 105.57 | 108.45 / 107.62 / 106.05 | 0.9771 → 0.9490 | 0.9832 → 0.9704 | KEEP |
| pf_v6b_p6 | 105.80 / 104.88 / 104.42 | 106.72 / 105.91 / 105.17 | 0.9615 → 0.9529 | 0.9676 → 0.9532 | HOLD |
| pf_r7a | 108.29 / 107.35 / 108.04 | 108.55 / 107.72 / 108.66 | 0.9841 → 0.9779 | 0.9841 → 0.9939 | HOLD |
| pf_r7b | 106.97 / 106.04 / 106.39 | 107.24 / 106.43 / 107.66 | 0.9721 → 0.9559 | 0.9723 → 0.9831 | HOLD |
| pf_stack | 100.98 / 100.10 / 101.13 | 101.91 / 101.14 / 102.13 | 0.9177 → 0.9135 | 0.9240 → 0.9369 | KEEP |

The one-thread trials used one copy. Comparing ratios avoids comparing
an absolute four-copy planner time to a one-copy observation.

| Arm | Fused D | Fused J | One-shot D | One-shot J |
|---|---:|---:|---:|---:|
| pf_base | 1.0000 → 1.0000 | 1.0000 → 1.0000 | 1.0000 → 1.0000 | 1.0000 → 1.0000 |
| pf_v6b | 0.9845 → 0.9884 | 0.9843 → 0.9963 | 0.9868 → 0.9910 | 0.9867 → 0.9915 |
| pf_p6 | 0.9765 → 0.9723 | 0.9828 → 1.0028 | 0.9814 → 0.9628 | 0.9865 → 0.9717 |
| pf_v6b_p6 | 0.9610 → 0.9826 | 0.9671 → 0.9865 | 0.9683 → 0.9564 | 0.9731 → 0.9616 |
| pf_r7a | 0.9848 → 0.9767 | 0.9847 → 1.0170 | 0.9870 → 0.9886 | 0.9870 → 0.9872 |
| pf_r7b | 0.9720 → 0.9955 | 0.9718 → 0.9831 | 0.9762 → 0.9703 | 0.9760 → 0.9832 |
| pf_stack | 0.9178 → 1.0050 | 0.9237 → 0.9960 | 0.9315 → 0.9248 | 0.9361 → 0.9343 |

The stack's D 10-thread error was −0.42 points, while the one-thread
fused errors were +8.72 and +7.23. The one-shot trials tracked the
forecasts much more closely. There was no numeric prediction for the
archive's 10-thread in-memory or one-thread text cells. The measured
stack ratios there were 0.9287 / 0.9221 and 1.0059 / 1.0007.
The pass-1 zero-fill hypothesis and T5 were dropped before this grid.
The frozen stack figures supersede the earlier illustrative projections.

The [#3762 archive](https://github.com/lmmx/mibz2/blob/fb1a3524d573d11164a16eabcf87e7c077841068/par-fused-i9/run-20261219T211146Z.tar.gz)
also priced the stream control at 149.07 → 150.13 D and 149.38 → 150.83 J,
and the direct route at 193.56 → 182.53 D and 191.35 → 181.80 J.
It shows why a good aggregate fit can be fragile. On D the four-copy
CPU residuals were +11.34 ms for pass 1, +6.31 MTF, +7.23 wiring,
+10.05 spell/settle and −15.81 other overhead. Its effective factor
was 1.0088 D and 1.0134 J. Cancellation on that route cannot price
the same stages after a different handoff.

## 2. The 29 proposals in price order

The [first 24 designs](../../research/composition-probes/carried-facts/designs.md)
were [frozen](https://github.com/lmmx/mibz2/commit/4e26cfdd05689be9906d0f6d294d4fdda47e9702)
before W1 and R1. The [five additions](../../research/composition-probes/carried-facts/extension/README.md)
followed the branch audit. Those five are paper tests. I retained all
five older comparisons they displaced in the focused set. No trial
was removed or reranked using physical outcomes.

The [precedent index](../../research/composition-probes/carried-facts/sources/precedents.md)
covers the 24 stage questions, 68 product receipts, 27 constructor
receipts, 1,414 journal files, the 228 register entries (176 marked STOP) grouped by
25 earlier obstructions and a wider search of 41,182 text versions.
That wider search reduced the original count of unmatched operations
to 13. P4, I4, W4 and R4 added four. **17 of the focused 24** have
no matching joint operation in the search. The other seven are related.
Across all 29 there are nine related and three repeats. A match can
hide behind different terminology or in an unavailable branch.

### Reading the prices

* The count covers one file, including all 233 Open blocks. The other
  198 blocks retain their cost. A negative count means more misses.
  The free bound is an optimistic model ceiling on **wall-ms saved**
  at ×4 in the default layout. It grants every qualifying event and
  free replacement work. It is specific to the opportunity and price
  assumptions in the ledger.
* The price gives **CPU-ms removed / added on one copy**, including the
  producer. The practical removal can be smaller than the free bound.
  The D and J columns are **full ×4 wall-ms** at ten threads, rounded
  after ranking. D is `98.6140915 + 0.416 × (added − removed)`. J uses
  its own rates and a 99.2949435 ms control. Neither credits A1.
* The paper gate required 1 ms free room, at least 1% paid D gain
  (0.98614 ms), a faster J and a credible exact implementation.
  **All 29 stopped on paper.** The owner requested tests of the first
  one or two. W1 and R1 were explicit diagnostics beyond that gate.
  The last column names the limiting observation. A cut percentage
  gives the minimum proportional reduction of all added costs needed
  to meet both paid tests with counts and credits held fixed.
* H denotes Huffman, M move-to-front, P pass 1, I induction, W wiring,
  V the tour, S spelling and R settlement. The
  [ranked table](../../research/composition-probes/carried-facts/extension/results/ranking.tsv),
  [named costs](../../research/composition-probes/carried-facts/extension/results/ledger.json)
  and [planner interface](../../research/composition-probes/carried-facts/extension/ledger.py)
  retain more precision and the separate price for each operation.

| Rank | Producer → consumer | Count | Free bound | Removed / added | D | J | Verdict and decisive count or price |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | W1 Seal widths → three fill queues | 842,369 slices | 2.2258 | 5.3504 / 3.4972 | 97.8432 | 98.6782 | STOP · Variable exits still cost 2.067 core-ms. The independent i9 test also stopped. Needs a 14.8% cut. |
| 2 | R1 Clean words → skip interior tests | 1,658,882 groups | 4.1958 | 3.6310 / 1.9560 | 97.9173 | 98.5804 | STOP · Visits and seam controls cost 1.606 core-ms. Only 1,222,365 groups reached the real filter. Held-out workers lost. Needs a 35.6% cut. |
| 3 | I1 Bottom tags → omit final walk | 271,490 splits | 1.1804 | 1.7824 / 0.3121 | 98.0024 | 98.7256 | STOP · At 1.98 ns/node the real walk buys 0.741 wall-ms even with free tags. Already in #3472. |
| 4 | R2 Clean CRC prefix → restart at seam | 11,825,152 bytes | 0.4673 | 1.1234 / 0.0187 | 98.1545 | 98.8354 | STOP · Only 11.83 MB survives the restart. Even perfect reuse saves under 0.47 ms. |
| 5 | W2 Bottom ordinal → ordered stores | 842,369 slices | 2.2258 | 5.3504 / 4.3647 | 98.2040 | 99.0478 | STOP · 3,478,547 padded rows, ticket scatter and 2.796 core-ms of exits eat the gain. Needs a 31.7% cut. |
| 6 | S2 Guard both tails → rounded copy | 2,987,967 moves saved | 2.0475 | 4.9218 / 4.8794 | 98.5965 | 99.1094 | STOP · 0.127 ns saved per PB6 call barely covers 0.174 core-ms of guards. Needs a 47.7% cut. |
| 7 | R4 Committed tail → next CRC update | 8,404 pairs | 0.0657 | 0.1579 / 0.1171 | 98.5971 | 99.2744 | STOP · 4,223 extra vectors and 8,404 residual table updates consume most of a small tail. |
| 8 | R3 Unreduced lanes → next clean tile | 16,760 seams | 0.0271 | 0.0652 / 0.0503 | 98.6079 | 99.2887 | STOP · Only 16,760 seams. Saving 0.065 core-ms costs 0.046 just in state traffic. |
| 9 | H4 Last root → next block | 0 matches | 0.0000 | 0.0000 / 0.000308 | 98.6142 | 99.2951 | STOP · Zero complete table signatures match at stride 1 or 10. |
| 10 | V5 Singleton writes → anchor windows | 17,561 seeds | 0.0340 | 0.0231 / 0.0931 | 98.6432 | 99.3241 | STOP · 107,501 probes leave 4,574 windows to seed. No block fills all 95. |
| 11 | V3 Unit ramp → paired hops | 3 pairs | 0.000002 | 0.000005 / 0.0847 | 98.6493 | 99.3302 | STOP · Only three disjoint pairs even before anchor exclusions. |
| 12 | I4 Biased lengths → one splice test | 3,066,782 tests | 0.2609 | 0.6272 / 0.7187 | 98.6522 | 99.3330 | STOP · The combined test costs 0.421 core-ms. Address, length and seal decoding erase the rest. |
| 13 | I2 Preserve left extent → append right | 21,092 joins | 0.1211 | 0.0145 / 0.2527 | 98.7132 | 99.3940 | STOP · 2,331 tape tails and 18,761 adjacent joins even before stricter exclusions. |
| 14 | M2 Four swaps → identity packet | 36,819 packets | 0.1433 | 0.3113 / 0.8168 | 98.8244 | 99.5106 | STOP · Even removing four entire moves per packet saves only 0.143 ms. Detection costs 0.682 core-ms. |
| 15 | P4 Thick checkpoints → skip burst checks | 47,740 tests saved | 0.0725 | 0.0098 / 0.6070 | 98.8625 | 99.5434 | STOP · 755,015 captures buy 506 jumps. Even charging a miss per saved test leaves less than 0.073 ms. |
| 16 | H3 Sign-coded literals → direct mask | 390,056 words | 0.1327 | 0.0798 / 0.7742 | 98.9030 | 99.5838 | STOP · Four logic operations saved per word cannot fund 0.774 core-ms of literal rebasing. |
| 17 | M1 Thin bitmap → direct emits | 8,223,784 moves | 0.6996 | 0.4204 / 1.2691 | 98.9671 | 99.6531 | STOP · The 1.75 ns mask on each tested word costs more than a predictable width branch. |
| 18 | V4 ASCII pairs → two-byte spell | 9,602,844 pairs | 4.1546 | 9.9870 / 11.2542 | 99.1413 | 99.4602 | STOP · 0.632 ns per attempted pair, plus stores and tag tests. The issue premium alone costs 8.400 core-ms. Needs a 32.3% cut. |
| 19 | V2 Epoch xor → coloured landings | -6,148 misses saved | 0.0000 | 0.0000 / 2.3975 | 99.6115 | 100.2923 | STOP · The model adds 6,148 misses and 6,167 cuts before paying for the new ramp. |
| 20 | S1 LONG bit → early dispatch | 1,708,133 LONGs | 0.7276 | 0.0000 / 3.2132 | 99.9508 | 98.8605 | STOP · D type dispatch costs 3.171 extra core-ms. Short width loads remain even in J. |
| 21 | H2 Tagged Huffman pair → one MTF shuffle | 1,710,112 pairs | 3.3277 | 3.9996 / 7.2798 | 99.9786 | 100.6630 | STOP · One lost prediction per tag at 3.65 ns exceeds the avoided 2.34 ns move. Needs a 77.6% cut. |
| 22 | I3 Double contact → sealed intersection | 816,102 contacts | 3.8295 | 4.8068 / 8.1076 | 99.9872 | 100.7103 | STOP · 4.244 core-ms of byte search plus 3.394 to recover order already exceed both walks. Needs a 70.0% cut. |
| 23 | P2 Singleton tape → exception drain | 10,851,747 units | 3.9230 | 9.4302 / 12.9255 | 100.0681 | 101.1697 | STOP · Exception compaction at 0.444 ns per thin record costs 6.384 core-ms on top of scalar stores. Needs a 45.4% cut. |
| 24 | H1 Selector transition → crossover root | 188,665 seams | 0.3356 | 0.5378 / 4.7835 | 100.3803 | 101.5642 | STOP · 6,688 new roots cost 4.745 core-ms to build. The final symbols at the boundaries buy 0.538. |
| 25 | W4 Bucket endpoints → implicit ramps | 2,235 rows | 0.000306 | 0.000737 / 4.4618 | 100.4699 | 101.1507 | STOP · Only 609 of 14,386,594 records qualify. Every record pays the endpoint update. |
| 26 | P1 Producer rank → indexed stores | 13,975,125 records | 2.0512 | 4.9307 / 9.8981 | 100.6805 | 101.5442 | STOP · Indexed addresses alone cost 7.433 core-ms. Capture and snapshot checks increase the loss. Needs a 74.1% cut. |
| 27 | S3 Page length → one output check | 115,382 pages | 0.2896 | 0.6962 / 6.6798 | 101.1033 | 102.7604 | STOP · 26.57M shadow lookups replace checks at only 1.70M PB6 calls. Reduction costs 6.487 core-ms. |
| 28 | V1 Successor mailbox → local next hop | 5,664,501 crossings | 8.9073 | 2.5049 / 11.8812 | 102.5146 | 103.9425 | STOP · Mean hop credit falls to 2.505 core-ms. High probes alone cost 3.244 before mail stores. Needs a 98.9% cut. |
| 29 | P3 Bucket carries → low-byte drain | 2,147,965 carries | 4.2258 | 0.3188 / 14.2890 | 104.4257 | 105.0935 | STOP · The realistic credit is only 0.133 wall-ms. Slices rise from 842,369 to 2,688,990 and extra clips cost 11.729 core-ms. |

### What remains after paying for the producer

Seventeen bounds fall below 1 ms. For I1 and P3 the more realistic
credit alone misses 1% even with free delivery. The other ten fail on
price. For these, the allowed added CPU-ms on one file are the removal
credit less `0.01 × 98.6140915 / 0.416`, or about **2.371 core-ms**
below the credit. J must still improve. The table uses the tighter
of the two limits. These sensitivities describe the paper model.
They cannot rescue a failed physical comparison.

Only eight default estimates are positive. Even adding them gives
**2.990 ms**, with overlapping claims on the same work, especially
W1 and W2. The focused 24 contribute 1.919 ms. Four of the 17
unmatched ideas contribute 0.812 ms in total. None can simply be
added to A1. Even V1's very generous cold-to-L1 bound of 8.907 ms
is below A1's remaining gap, and the priced version **adds 3.901 ms**.
The gap corresponds to 25.514 core-ms per file at the present conversion,
or 0.960 ns per retained row over 26,567,581 rows. That conversion sets
the scale. It does not assign the saving to any one stage.

The count failures cluster at rare boundaries. Huffman roots seldom
repeat, eligible terminal translations barely exist and there are few
clean CRC seams. The price failures occur on much larger populations.
Writing a rank, testing an exception or reading a mailbox at every
visit can easily cost the full saving. In the earlier A1 win, the
producer already knew the rank and the new representation deleted both
the construction of an order and its later reconstruction. That is the
scale of duplication worth looking for elsewhere.

The [whole-span study](https://github.com/lmmx/mibz2/pull/3778)
gives useful context. Its F3 model keeps 26.57M rows and the current
algorithm at throughput-floor prices, giving 77.3 ms. F2b keeps 23.20M
at 32 ns per strip with a realistic cache curve, giving 77.9 ms. F2a
assumes 15 ns and L1 hops at 22.38M rows, giving 65.1 ms. F1 assumes
13 cycles per strip, no separate wiring, L1 hops and 14.06M rows,
giving 51.4 ms. Those estimates share the older study's surrounding
costs. F2b being slightly slower than F3 illustrates that the floors
make different assumptions. About 14.06M rows already come from runs
of length one or two. An earlier cutoff alone would create millions
of expensive strips. The practical targets remain a cheaper construction
on the current row set and fewer full traversals or per-visit decisions
in the consumer.

### How the two diagnostics resolved

The local timings were paired within a binary on one fixed CPU. The
kernel clocks include producer and consumer. The worker clocks start
with compact symbols and end with checked bytes, with the internal
timers removed. Each result below is a median across 15 alternating
pairs. Both layouts reproduced 233/233 structures and all 431 outputs.

| Arm | Paid scope forecast → kernel | Miss, points | Held 116 worker | Held wins | All 431 worker | Physical outcome |
|---|---:|---:|---:|---:|---:|---|
| W1 D | 0.89331 → 0.89407 | +0.08 | 0.96773 | 11 | 0.95429 | STOP |
| W1 J | 0.91509 → 0.81926 | −9.58 | 0.99444 | 8 | 0.98186 | STOP |
| R1 D | 0.97272 → 1.25839 | +28.57 | 1.05126 | 3 | 1.05654 | Stopped locally |
| R1 J | 0.97268 → 1.21471 | +24.20 | 1.06388 | 3 | 1.06294 | Stopped locally |

**W1.** At seal, the byte queue's saved cursors split the bands by
epoch. The 1–3, 4–7 and 8+ classes received exactly 206,749, 113,219
and 522,401 tickets. The producer cost rose to 1.16960 / 1.19800, the
wire cost fell to 0.63090 / 0.50931. The J miss splits into −8.37
points from control mix, +0.96 for delivery and −2.18 for wiring.
The model put 55.24% of the scope in the producer against 38.98%
in the measured median pair. On D the corresponding terms mostly
cancelled. The first untimed version excluded a valid 65,112-row
single epoch on block 47. Removing that unnecessary check preserved
the lane guard. No sample from that version entered the series.

Held-out W1 ratios were below one in both orders, though J only won
8/15. A real port and an independent physical comparison were warranted.
After the i9 STOP the [fixed-residual calculation](../../research/composition-probes/carried-facts/margins/residuals.json)
puts the D shortfall at 1.271 wall-ms or 3.63 ns per clip. Removing all
ticket issue and reads offers only 1.60 ns per clip and a ratio of
0.99723. Removing exits alone gives 0.99418. Removing both gives
0.98849 with just **0.425 ns per interval** for replacement work.
Even a single 16-byte sequential store costs 0.483 ns, taking the ratio
to 0.99021. The small numerical margin is uncertain. The need to
remove both jobs at once is the useful constraint.

**R1.** Seal checked 106,866 LONG bands containing 10,244,526 bytes.
A visit marked complete, clean 64-byte interiors. Settlement could
skip quartet tests while still folding all CRC vectors. Reaching
only 73.69% of the nominal groups explains less than two points of
the kernel miss. In the [training-only ablation](../../research/composition-probes/carried-facts/results/R1-ablate.tsv),
dictionary checks cost +1.681 / +0.957 ms, marking 835,689 visits
cost +13.738 / +7.049 ms and consulting marks in the filter cost
+4.577 / +3.563 ms. Those paired medians describe separate comparisons.
The dominant charge was a sparse visit path at **16.44 / 8.43 local
ns per visit** with state lookup, flag test, offset rounding, extension
and fill. A dense store price omitted most of that work. The filter
itself also lost with the grants already paid for. Both held-out
orders regressed in both builds. No prototype or physical request.

## 3. Method and corrections

### The pinned compiler changed the measured margin

The initial screen used Rust 1.90.0. The repository pins **1.99.1**
(`58cf8f9c3`). I repeated the A1 constructor and held-out worker
comparisons before registration. Only [the pinned series](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/prediction.json)
drove the i9 forecast. The [first series](../../research/composition-probes/rank-gap-streams/results/prediction.json) remains labelled for audit.
Here lower ratios are better. Points are computed before rounding.

| Comparison | D 1.90 → 1.99.1 | D change, points | J 1.90 → 1.99.1 | J change, points |
|---|---:|---:|---:|---:|
| Constructor | 0.5030 → 0.4114 | −9.15 | 0.4889 → 0.4969 | +0.80 |
| Forecast worker | 0.9641 → 0.9548 | −0.93 | 0.9632 → 0.9619 | −0.13 |
| Training worker | 0.9642 → 0.9923 | +2.81 | 0.9306 → 0.9595 | +2.88 |
| Held-out worker | 0.9500 → 0.9498 | −0.01 | 0.9519 → 0.9220 | −2.99 |
| All Open | 0.9290 → 0.9814 | +5.24 | 0.9387 → 0.9387 | +0.00 |
| All workers | 0.9293 → 0.9818 | +5.25 | 0.9405 → 0.9382 | −0.23 |
| Absolute i9 forecast in ms | 92.98 → 92.24 | — | 93.87 → 93.76 | — |

For scale only, the historical conditional forecast of 92.975 / 93.872
would have missed the two i9 medians by +1.519 / +1.109 ms. Its ratios
of 0.970613 / 0.969850 would have missed by −0.773 / −1.423 points.
The pinned forecast was frozen at
[`55b48ede5`](https://github.com/lmmx/mibz2/commit/55b48ede5fa32f5be0ef3c8730ac4007559ab5cb)
before the worker replication.

The D price moved from 35.97 → 18.09 ns per strip on 1.90 to
38.72 → 15.93 on 1.99.1. Control finishing rose 4.27 → 7.06 and
the new arena fell 16.36 → 14.39. J went from 41.09 → 20.09 to
37.91 → 18.84. Different code generation and placement are plausible.
These were separate sessions with variable timings. They cannot
isolate a compiler effect. The 9.15-point constructor swing moved
the whole-wall forecast by just 0.77 D points. I would pin and record
the compiler, flags, CPU quota and source tree before any first price.
The earlier five-CPU topology assertion on the four-core quota was
resolved by exposing CPUs 0–3 consistently. No decoder selection rule
changed.

### Hold out time, keep counts visible

All 233 Open blocks determined eligibility. The first 117 in file
order supplied new prices and the last 116 supplied an untouched
timing check. A1's 375,526 training and 379,495 held-out corrected
strips are close in count. They produced very different worker times.
The other 198 blocks remained in the end-to-end totals. The split
is a within-file check, so it says little about other corpora.

A1's D all-worker median pair had 2.77 ms of loss on training,
9.85 ms of saving on held-out and 0.12 ms of loss elsewhere. Its
6.96 ms saving fell short of 17.25 projected. Training ratios were
1.0485 control-first and 0.9774 trial-first. One 410 → 749 ms round
helped push the ratio of totals to 1.0249 while the paired median
remained 0.9818. On J all 15 held-out pairs won and the all-worker
median pair saved 25.08 against 15.48 expected. Keep order, sums and
medians together, preserve outliers and use the frozen statistic.
A blocked, balanced order and a second independent corpus would
provide better estimates of transfer. I would also search preserved
branches before freezing the first novelty count.

### Counters must distinguish attempted work from accepted work

* The [A1 worker](../../research/composition-probes/rank-gap-streams/worker.rs)
  counted real constructions and counted retries at materialisation to
  CAP=127. A successful byte comparison alone could have hidden a
  complete fallback. Each timed pass asserted 233 constructions and
  zero retries. The [diagnostic panel](../../research/composition-probes/carried-facts/trials/panel.rs)
  also checked entry and successful fused finish against each block's
  eligibility on the correctness pass. All 431 returned exact bytes
  with CRCs. The four-copy release test admitted 932 of 1,724 blocks.
* The original evacuation counter stopped following the checked inner
  tail after the first LONG broke the space bound. Replaying it restored
  **341 missing calls on 30 blocks**. Band multiplicity and the old 16/16
  sweep agreed on **1,708,133** actual LONG visits, including 1,702,172
  PB6 calls. A count of attempted copies, committed advances or dictionary
  entries would answer different questions. The same discipline caught
  a duplicate column name for I2 and R4. Renaming the fields and requiring
  unique headers preserved the old 431 rows.
* Independent review found R1 could leave a marker active if the legacy
  builder ran outside the split-only guard. The [timed tree](https://github.com/lmmx/mibz2/tree/724592ea3b0d970e4ebe6922ca9eb3ed7e350693/research/composition-probes/carried-facts)
  had no refusals on this panel. The corrected probe now opens a
  certificate only inside the active split scope and clears it before
  legacy induction. The [late-refusal check](../../research/composition-probes/carried-facts/trials/retry.py)
  forced a refusal after settlement, then reused that worker normally.
  Both layouts passed 233 forced retries and 233 normal finishes with
  clean state after each call. I kept the original timings and STOP.
* A separate valid 82,573-byte member had 17,718 retained rows but
  needed 167 × 512 = 85,504 bytes for pages. The decoder fell back
  correctly. The direct-tour observer refused the trace. The
  [capacity check](../../research/composition-probes/carried-facts/margins/refusal.rs)
  alternated six refused tours with six ordinary tours. Both layouts
  verified the graph, output, CRC and absence of marker activity on
  the refused path. A completed graph is insufficient evidence for a
  completed tour.
* W1's four-copy test counted 3,369,476 tickets on the normal first
  pass. For each eligible block it then forced capacity to zero, checked
  the recovered bytes and ran normally again on that scratch. All
  **932 forced refusals and 1,864 ordinary passes** agreed. A rejected
  attempt contributes its guard and recovery costs whenever it occurs.
  Diagnostic retries do not increase the number of timed observations.

### What the intermittent test established

The Rust job sometimes failed
`parallel::plateau_tests::lent_blocks_recycle_within_the_window`
after byte comparison. One worker, two slots, Guards and five buffers
against a limit of four appeared on the A1 registration and two
subsequent research changes. The control and retained-rank source pins
both passed the isolated test. Later failures on changes that left
the decoder untouched made a control check essential. The last
failure also appeared with lazy construction. The relevant
[return path](https://github.com/lmmx/mibz2/blob/bc8b89795ba6da8dc98973daa2496af75572fcdb/src/parallel.rs#L444-L452)
drops a returned buffer if the pool is already full. The test compares
a cumulative count of fresh allocations to an occupancy bound.

A separate scheduling check on the unchanged Rust 1.99.1 decoder with
`forward-anchor-lanes` used the same 24 compressed members with complete
copies appended for scanner lookahead. Feed through every second
member plus 2 MiB. Take six blocks in pairs. For the first two pairs
let two more become ready before releasing the guards. Release the
last pair before the next write. After each return the pool held two.
Over twelve cycles fresh allocations rose **3 → 14** in both eager and
lazy modes, with **19,200,000 correct bytes each**. This reproduces a
permitted schedule. The CI trace cannot tell which interleaving it saw.

| Unchanged PR head | Failed job | Single job rerun |
|---|---|---|
| #3786 | [156028389071](https://github.com/lmmx/mibz2/actions/runs/50566423923/job/156028389071) | [156033745864 passed](https://github.com/lmmx/mibz2/actions/runs/50566423923/job/156033745864) |
| #3790 | [156049278075](https://github.com/lmmx/mibz2/actions/runs/50573061467/job/156049278075) | [156055826557 passed](https://github.com/lmmx/mibz2/actions/runs/50573061467/job/156055826557) |
| #3794 | [156078911738](https://github.com/lmmx/mibz2/actions/runs/50582594251/job/156078911738) | [156085120556 passed](https://github.com/lmmx/mibz2/actions/runs/50582594251/job/156085120556) |

No test condition changed. No physical sample was retried. For a
future test of this property I would count live buffers, missed takes
and discarded returns separately and preserve the scheduling trace
on failure. The evidence for this interpretation is independent of
the speed measurements.

## 4. What can be reused

### The direct constructor

The split MTF producer already knows how many retained rows of the
same byte precede a thick strip. First split out the primary as a
singleton when needed. In stable byte order let `t` denote the retained
rank including lower bytes and `h` the preceding thick width. The full
start is `t + h` and the previous end is `previous_t + h`. Subtraction
cancels `h`. Scatter a retained rank and a node id while building
the domain, then stream those pairs in image order. This removes the
absolute image-coordinate reconstruction, index permutation and
gather. It preserves both labelled orders and the last gap.

The [constructor safety record](../../research/retained-rank-transfer/checks/README.md)
covers the narrow bound `3s + 3 ≤ 65,536` for `s` corrected strips,
the header, sentinel, positive gaps, tape space and links in both
directions. Wide arenas, unsuitable metadata or insufficient space
can use the exact reconstruction. Merge thin and thick fragments in
order, coalesce equal neighbours before capping at 127 and restore
the full counts. Compare live lists, tape, marks and labels under
node renaming. Check the invariant on every slot. A dead node can
retain different link bits after a pop.

### The padded writer and its coverage limit

The earlier interval probes B1 and B2 are separate from the 29-row
sweep. Intersect retained gaps for a row, predecessor and successor,
then cut at a change of either byte. B1 keeps a whole qualifying group.
B2 splits around predecessor conflicts and checks minimum width again.
Of 19,213,501 eligible vertices in 11,695,036 groups, the average was
only 1.64 rows. The candidate set at minimum width two had 9,984,301
rows before conflicts. Coverage after conflicts was the binding cost.

| Minimum width | B1 rows | B2 rows | B2 mean width | B2 free saving, ms |
|---:|---:|---:|---:|---:|
| 2 | 2,429,608 | 2,586,996 | 3.14 | 1.480 |
| 3 | 1,624,219 | 1,708,007 | 5.36 | 0.980 |
| 4 | 1,389,771 | 1,446,608 | 6.86 | 0.830 |
| 6 | 1,168,074 | 1,187,939 | 9.20 | 0.679 |
| 8 | 969,888 | 975,302 | 10.78 | 0.558 |
| 12 | 549,862 | 550,212 | 13.59 | 0.316 |
| 16 | 115,504 | 115,504 | 16.00 | 0.066 |

An eight-byte group ticket directs a full 16-word store, including
on groups of two. The [writer](../../research/composition-probes/rank-gap-streams/intervals/scatter.rs)
requires dense, readable input, a 16-word guard per byte, and increasing
destinations within that byte. A later live start repairs overstore.
Other slots must still be dead or repaired separately. The probe
verified only live selected links, independently taking two original FL
steps from the predecessor, including seven split primaries. It gives
a future producer a fast writer if it can supply consecutive input and
ordered destinations and pay for every remaining fill.

| Layout | Exact → padded local ns/group | Estimated padded i9 ns/removed row | Training → all-block projected saving, ms |
|---|---:|---:|---:|
| B1 D | 12.11 → 4.28 | 0.443 | 0.887 → 0.943 |
| B1 J | 11.55 → 4.78 | 0.446 | 1.009 → 0.934 |
| B2 D | 12.16 → 4.82 | 0.498 | 0.772 → 0.944 |
| B2 J | 11.74 → 5.04 | 0.469 | 0.652 → 0.968 |

These are [scaled local costs](../../research/composition-probes/rank-gap-streams/intervals/results/all.json).
The large B2 J price movement, 8.20 → 5.04 local ns/group, was inside
the 3.36–16.63 training range. All 233 blocks and both writers were
exact on the selected links. The free B1 and B2 bounds at width two
were 1.391 / 1.480 ms. Coverage was 9.15% / 9.74% of retained rows.
Even with free selection, rank adjustment, compaction, guards and
repair, all held-out padded savings fell between 0.813 and 0.961 ms.
**STOP both cuts.** The corrected W3 reference is 1.94 ns per
eliminated row, 2.22 streaming, against 1.12–1.68 ns on its original
baseline. On this faster stack retaining half the benefit permits
about 0.688 ns/row. The new writer meets that narrower unit price
under its assumptions. The surviving rows still buy too little time.

### Certificates and queues

* [Width tickets](../../research/width-queue-transfer/checks/README.md)
  carry source slot, destination, packed prefix and width in 16 bytes.
  The largest observed class held 4,157 entries. Three capped vectors
  of 8,192 tickets impose a 384 KiB logical limit per worker. Overflow
  or late width refusal discards the whole attempt before chase. Reuse
  the safe clipping and packing checks if an earlier pass can absorb
  the variable exits. A smaller ticket by itself has too little room.
* [Clean-interior coverage](../../research/composition-probes/carried-facts/margins/coverage.tsv)
  separates 1,658,882 ideal groups, 1,334,246 aligned grants and
  1,222,365 actual skips across 22,355 vector calls. Training used
  635,357 of 857,054, held-out 587,008 of 801,828. Both seams require
  three bytes. A preceding hit can stop the filter before a grant.
  Every CRC fold remains due. The useful 78,231,360 bytes at 0.0342
  ns/B buy only 2.676 core-ms. After a 0.350 core-ms dictionary scan,
  free markers still give 97.647 ms against a 97.628 ms gate. Even
  deleting the scan leaves **0.179 ns per visit**. A future producer
  would have to supply the fact in a word or page already being read.

### Proofs, counters and replay

The pinned Lean 4.37.1 build passed, with 1,865 jobs and **zero
dependencies on `sorryAx` in 1,395 project declarations** in the
final audit. The clean replay agreed on 646,177 integer fields in
33,640 events in the three sweep checks. It regenerated all three
count tables unchanged and checked the 209,700,196 reference bytes,
block CRCs and 233 selected structures. These proofs discharge
specific mathematical obligations. Matching the model to the actual
producer, memory bounds and fallback still requires implementation
checks.

| Artifact | What a successor can use |
|---|---|
| [RankGaps](../../research/lean-bwt/LeanBwt/RankGaps.lean) | `order_eq` and `arena_eq` identify the labelled lists. `image_rank` and `scatter_rank` justify the retained prefix and stable scatter. |
| [RankGapIntervals](../../research/lean-bwt/LeanBwt/RankGapIntervals.lean) | `intervalCut_valid` proves two-step validity for the eligible subset with predecessors outside it. The executable counts matched 13,257 small columns over seven thresholds and 13 fields. This gives no local oracle for the best subset. |
| [CarriedFacts](../../research/lean-bwt/LeanBwt/CarriedFacts.lean) and [AdditionalFacts](../../research/lean-bwt/LeanBwt/AdditionalFacts.lean) | Event counts for the first 24 and the five additions. The corresponding independent checks cover 55,819 and 567,382 fields. |
| [TicketWire](../../research/lean-bwt/LeanBwt/TicketWire.lean) | `split`, `filled_iff` and `wire_iff` justify clipping, overlapping fills and class order. `lt_fence_iff` and `wire_of_counters` derive epochs from monotone queues even with empty epochs. `packed_fields` checks the bit-31 bound and both fields. The implementation must supply the partition and cursor snapshots. |
| [CertifiedInterior](../../research/lean-bwt/LeanBwt/CertifiedInterior.lean) | `count_le_ideal`, `margins`, `triple_iff` and `clean_iff` bound the usable interior and preserve the quartet test across seams. `hit_before_iff` and `reached` account for early breaks. 22,976 checked fields in 21,298 events. |

The [constructor harness](../../research/composition-probes/rank-gap-streams/README.md)
has the independent arena models, per-strip prices and worker checks.
The [interval harness](../../research/composition-probes/rank-gap-streams/intervals/README.md)
has the eligibility census, scalar two-step oracle, guarded writer
and held-out prices. The [sweep harness](../../research/composition-probes/carried-facts/README.md)
includes the event stream, small-block checks, unit prices, ledgers,
paired diagnostics, training ablation and physical replay. The
[rank product](../../frontier/atlas/products/2026-12-20-rank-gap-streams.md)
and [constructor](../../frontier/atlas/constructors/2026-12-20-rank-gap-streams.md),
and the [sweep product](../../frontier/atlas/products/2026-12-20-carried-facts.md)
and [constructor](../../frontier/atlas/constructors/2026-12-20-carried-facts.md)
link these outcomes from the atlas.

With the evidence and registration history available, the following
commands replay existing data. They collect no additional timings.

```sh
python3 -B research/composition-probes/carried-facts/extension/ledger.py --check
python3 -B research/composition-probes/carried-facts/replay.py --evidence
python3 docs/scripts/render_stages.py --check
```

The [A1 checks](../../research/retained-rank-transfer/checks/README.md)
and [W1 checks](../../research/width-queue-transfer/checks/README.md)
cover eight whole inputs at 1, 4 and 10 threads, 324 damaged streams
with 11,605,780 bytes of delivered prefixes, and 1,165 damaged Open
members. All compared bytes, errors and locations agreed. Each arm
rejected its four targeted mutations before the altered state could
reach a walk. The A1 and W1 source suites passed 324 and 323 tests
with 7 and 8 ignored respectively. Two early A1 Miri tests covered a
narrower scope before the toolchain correction. No stable 1.99.1 Miri
or full SIMD Miri coverage is claimed. The independent reviews cover
the original source pins and the inputs to existing unsafe consumers.
Any change to that boundary needs a review at the actual new pin.

## 5. Next work in priority order

These are recommendations for the next owner. No new implementation
or workstation request accompanies them.

1. **Resolve the selected split worker, then test A1 breadth.** This
   is the only measured win here. Hold the chosen worker fixed and
   change just the constructor. Track the two build layouts, thread
   counts, other routes, peak memory and input validity. Where matched
   data exist, reconcile MTF plus pass 1 together with the following
   induction and wiring before predicting another composition. The
   common parent caused more forecast error than the A1 change.
2. **Remove a whole order reconstruction at the induction boundary.**
   Look first for positions already implicit in stable strip order
   that both elimination and the final band walk can consume directly.
   A viable proposal must remove a traversal and its temporary stream
   together. I1 caps the benefit of a terminal walk alone at 0.741 ms
   with practical credits. P1 and P3 show how rapidly per-record
   side work and extra clips overwhelm it. This targets F3's existing
   row set and F2b's lower strip cost without assuming L1 hops.
3. **Carry a word-level settlement property in data already consumed.**
   The best opportunity would remove both a decision in spelling and
   redundant scanning in settlement while leaving seams, CRC and
   deferral exact. Require the count of actually reached vectors.
   A marker per LONG has only 0.179 ns to spend even with a free
   dictionary. Another stand-alone marker or CRC tail pass starts
   below that bar.
4. **Revisit two-step runs only with a producer that preserves more
   independent rows.** The padded writer makes the per-row price
   plausible. The useful new evidence would be substantially more
   post-conflict mass at consecutive destinations, after primary and
   anchor exclusions. A higher minimum width on the same masks
   already falls below 1 ms for every tested width from three upwards.
5. **Pursue visiting order only when it comes with construction.**
   A consumer can exploit a producer that supplies nearby successors
   without a second row-wise probe or a relabelling pass. This is the
   route toward F2a or F1. V1 needs almost all of its added work
   removed and V2 increased model misses. Require a measured change
   in actual dependent-hop cost before assigning any cold-to-L1 credit.

## 6. Handoff

### What is on master and what remains experimental

At the start of this handoff master was `ae26fbe405be93c0083bcae7f861e6ff98e392da`.
All contributions from #3784 through #3796 had merged. The decoder
features remain on their source branches. Neither the queue entries
nor the research merges turn them on. There is no release change.

| Scope | Record and disposition |
|---|---|
| Retained ranks | #3784 scope, #3785 validation, [#3786 review](https://github.com/lmmx/mibz2/pull/3786#pullrequestreview-6427645150), #3787 queue, [#3789 KEEP](https://github.com/lmmx/mibz2/pull/3789), [#3790 journal and interval tests](https://github.com/lmmx/mibz2/pull/3790). |
| Width queues | #3788 scope, [#3791 review](https://github.com/lmmx/mibz2/pull/3791#pullrequestreview-6428034072), #3792 queue, [#3793 STOP](https://github.com/lmmx/mibz2/pull/3793). |
| Survey and proofs | [#3794](https://github.com/lmmx/mibz2/pull/3794) at `be05fad1a`. The 29 prices, two diagnostics, stage data and replay are integrated. |
| Breadth | [#3795](https://github.com/lmmx/mibz2/pull/3795) at `1b25a46b7`. The follow-up claim is blocked on the selected split worker. |
| Stage publication | [#3796](https://github.com/lmmx/mibz2/pull/3796) at `ae26fbe40` restores the generated bibliography to a separate deployment checkout before its link check. |

Both experiments used the #3780 split control
`6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`.

| Arm | Feature source | Registered head and verified ready tag | Final evidence |
|---|---|---|---|
| A1 | [`b607368cb`](https://github.com/lmmx/mibz2/commit/b607368cb83d9449b9428da01ed86b6e6b2c4481) | [`2f939084a`](https://github.com/lmmx/mibz2/commit/2f939084a13dd0a2a54f767e7465065bff2cfdbf) | [`20261220T024603Z-2f939084a`](https://github.com/lmmx/mibz2/blob/ae848ebc9b5a973536ec3a6bed29b25c0df615a2/bench-retained-rank-i9/20261220T024603Z-2f939084a13d-batch-0001.tar.gz) |
| W1 | [`31914c851`](https://github.com/lmmx/mibz2/commit/31914c851b187893b5a5c183fd20013fd87c66d1) | [`34437afd2`](https://github.com/lmmx/mibz2/commit/34437afd29b4fe785e1f1d16e3c95a9b0098ddad) | [`20261220T040318Z-34437afd2`](https://github.com/lmmx/mibz2/blob/a23046813fb8c4c80cf264d724e32cf6c2794c02/bench-width-queue-i9/20261220T040318Z-34437afd29b4-batch-0001.tar.gz) |

### Who reads the next result

**There is no retained-rank breadth result waiting for readback.**
The [claim](../../frontier/claims/retained-rank-breadth.toml) and
[dependency record](../../frontier/deltas/2026-12-20-retained-rank-breadth.md)
are the entire #3795 handoff. No breadth recipe, workstation queue
row, ready tag, running attempt or evidence bundle was present at
closeout. The ready tags for the two completed transfers point to
their registered heads. They do not cover breadth.

The holder of **`retained-rank-breadth`** after the dependency clears
owns registration, readback and the scoped decision. The upstream
#3780 holders own the comparison that selects the worker. They vary
split-flatq itself. The follow-up instead holds that choice fixed.
First check for equivalent evidence. If the route is dropped, close
the dependency with that evidence. Otherwise reconcile the source
pins, require exactness, fallback and malformed parity, independent
B5 coverage, and a reviewed C6 breadth rule under the
[performance policy](../team/PERFORMANCE-POLICY.md). A future reader
should verify the exact pin, final receipt, every batch and comparison
cell before recording the decision. The earlier promotion note in
`retained-rank-transfer.needs_louis` is a recommendation on a closed
claim. The successor has no pending owner exception.

### Open dependencies and holds

At the closing snapshot on `8476ee545` the open upstream PRs included
[#3769](https://github.com/lmmx/mibz2/pull/3769) for parallel fused
breadth, [#3772](https://github.com/lmmx/mibz2/pull/3772) for the stack,
[#3778](https://github.com/lmmx/mibz2/pull/3778) for the representation
study and [#3780](https://github.com/lmmx/mibz2/pull/3780) for composition.
[#3781](https://github.com/lmmx/mibz2/pull/3781) covers V6b production.
Nearby open work includes [#3774](https://github.com/lmmx/mibz2/pull/3774)
for signal review and [#3783](https://github.com/lmmx/mibz2/pull/3783)
for History. These remain with their original holders. During closeout
[#3779](https://github.com/lmmx/mibz2/pull/3779) merged the Rust link
resolver and [#3782](https://github.com/lmmx/mibz2/pull/3782) merged
the V6b landing order and queue census. Neither selected the breadth
worker. [#3797](https://github.com/lmmx/mibz2/pull/3797) carries this
handoff alone.

The holds for `decoder-composition--rank-gap-streams`,
`decoder-composition--carried-facts`, `retained-rank-transfer` and
`width-queue-transfer` were released after integration. I did not
take the breadth claim or any of the upstream integrations. The
`stage-deploy-bibliography` hold was released after the live check.
The sole remaining writing hold, `retained-rank-overnight`, ends
with integration of this journal. No lease or workstation duty passes
to the next reader. The authoritative state is the latest `lease.toml` on
each `hold/` branch. A released branch persists with `released = true`.

The [publication repair](../../frontier/deltas/2026-12-20-stage-deploy-bibliography.md)
restores the missing input without relaxing the checks. Replay of the
#3794 artifacts reproduced the missing bibliography and then passed
24,610 internal links after generation. Removing a Lean anchor or
the whole target page failed the check as expected. Restoring the
page passed again. [Master publication](https://github.com/lmmx/mibz2/actions/runs/50591120382)
passed, including the previously failing verification step.
[Pages deployment](https://github.com/lmmx/mibz2/actions/runs/50592887630)
published `b533ac3f2` from `ae26fbe40`. I verified the 22 new
references from all eight stage pages to the 22 distinct anchors in
six Lean modules in the published tree and again on the live site.
