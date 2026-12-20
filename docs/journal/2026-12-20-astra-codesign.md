# Retained ranks across the decoder

20 December 2026 · [probe, rules and raw results](../../research/composition-probes/rank-gap-streams/README.md)

## Starting point

The i9-10900K completed Wikidata ×4 (838,800,784 bytes) in **101.13 ms**
with the worker kernels and parallel fused route (#3772, 8.29 GB/s).
Reaching 10 GB/s requires 83.88 ms. For the first comparison I use the
exact source of #3780, which adds #3778's split MTF and flat queues.
Its 95.79 ms default estimate is conditional. I charge each change against
that combination and keep the measured stack anchor separate.

The corrected W3 scatter cost (#3768) is **1.94 ns per eliminated row**
(2.22 streaming) for a budget of 1.12–1.68. The 1.6–1.8 row mean span
makes a producer of longer independent spans worth examining.
Two-step oracle selection has a non-local obstruction. No local predicate
will be credited with the oracle count.

The pinned Lean 4.37.1 cache and build succeeded. An axiom audit found no
dependency on `sorryAx` in the 1,023 declarations of the starting library.
The local corpus reconstructed from the pinned windows matches the
cost-map SHA-256. All local elapsed times below are screening data.

## 1. Split MTF → retained gaps → induction

In the split decoder the MTF loop already knows each thick strip's start
and how many thin rows of its byte came before it. Finalisation adds back
the thick prefix of that byte. Pass 1 adds the full byte base and builds
an index permutation. Induction gathers the absolute endpoints and
subtracts them again.

Instead keep the thin rank. In stable byte order, a strip at retained
rank `t` starts at full coordinate `t + h`, where `h` is the width of
all previous strips. Its preceding strip ended at `prev + h`. Their
gap has width `t - prev`. A scatter of (rank, node) pairs during
domain construction therefore suffices for a sequential image pass.
The same proof covers the last gap. The primary row has to become a
singleton *before* taking these ranks.

Closest control is the ordered narrow builder (#3501), which still pays
for absolute positions and the image permutation. Here the raw split
producer supplies the image prefix. This changes neither which rows
survive nor which words travel the tour. The comparison charges everything
from the end of the MTF loop through downstream consumption, including
layout effects on elimination.

### Room before implementing the new builder

In the [planner calculation](../../research/composition-probes/rank-gap-streams/results/oracle.json),
setting just the V6b construction price to zero saves 43.91 core-ms or
4.57 ms wall (default). This deliberately leaves MTF finalisation and
the image index charged. Even with that idealisation, the conditional
95.79 ms would become 91.22 ms. To save 1 ms the new builder needs
21.9% of that construction budget, or help from the passes it removes.
The oracle earns a kernel. There is no claim of a new i9 measurement.

### Count checkpoint

[RankGaps.lean](../../research/lean-bwt/LeanBwt/RankGaps.lean) proves
`order_eq` by cancelling the shared thick prefix and `arena_eq` for
both labelled lists. The library built and the transitive audit now
covers 1,165 declarations. [Rust](../../research/composition-probes/rank-gap-streams/census.rs)
independently counts gaps by sorting **full** starts. All twelve fields
matched on 13,017 small columns, including periodic columns, byte 255,
both primary boundaries and the 127-byte record limit.

The first comparison with the published table caught a units mistake in
my assertion. `mtf_runs` there is `runs.records().len()` (16,320,934
capped records), while the split front sees 15,141,602 maximal runs.
After comparing the corresponding counts, every block agrees on n,
records, retained rows, strips and nodes. No price uses the mismatched
field.

| Per copy, 233 blocks | Count |
|---|---:|
| Pre-split thick runs | 755,015 |
| Primaries in thick runs | 7 |
| Strips after splitting | 755,021 |
| Domain gaps | 544,612 |
| Image gaps | 503,341 |
| Nodes excluding sentinels | 1,802,974 |
| Thin records | 14,386,594 |
| Retained rows | 26,567,581 |
| Wide blocks or spirals | 0 |

The proposed sort scatters 1,510,042 words into dead edge storage and
reads them sequentially. That replaces writing a three-word final strip
and then staging four more words, including a gather index. The list
builder can write both bottom neighbours of a node when its successor
arrives. The top list is two consecutive ranges linked at their ends.

### A1 prediction before combined execution

The [paired training microbench](../../research/composition-probes/rank-gap-streams/results/micro-default.tsv)
uses the first 117 blocks (375,526 strips). In ns per strip, summing
component medians, the pinned control spends 4.27 finishing, 2.70 indexing
and 29.00 in scratch setup and node construction. The rank arm spends
1.72, 0.01 and 16.36. The aligned build gives 41.09 → 20.09 total.
Both include the cost of handling a primary if it lies in a strip.

[Prediction](../../research/composition-probes/rank-gap-streams/results/prediction.json)
before timing the combined worker, with V6b as the cross-machine
calibration point and no downstream credit or penalty:

| Build | Local worker ratio expected | i9 ×4 estimated saving | Conditional ms | Conditional GB/s |
|---|---:|---:|---:|---:|
| default | 0.9641 | 2.815 | 92.98 | 9.02 |
| jcc32 | 0.9632 | 2.918 | 93.87 | 8.94 |

These estimates depend on the split-stack forecast. Changed node locality
during elimination could return part of this saving.

### A1 combined worker, frozen gate passed

The [joint worker](../../research/composition-probes/rank-gap-streams/worker.rs)
selects between constructors in one binary, sharing the downstream code.
Both builds matched [both orders](../../research/composition-probes/rank-gap-streams/results/arena-default.txt)
on all 233 selected blocks, after renaming by top position. The worker then
returned the same 209,700,196 bytes as the reference on 431 blocks with
233 actual uses and no retry. CRC is checked inside `decode_owned`.

| 15 alternating pairs per build | Training | Held-out | All Open | All workers | All wins |
|---|---:|---:|---:|---:|---:|
| default | 0.9642 | 0.9500 | 0.9290 | 0.9293 | 11/15 |
| jcc32 | 0.9306 | 0.9519 | 0.9387 | 0.9405 | 11/15 |

[Raw timings and scores](../../research/composition-probes/rank-gap-streams/results/worker.json)
are at one pinned CPU here. Both held-out ratios are within 1.42 points
of the forecast. The all-worker paired medians beat it by 3.49 and 2.27
points. This gap depends on the estimator. Default pairs range from
0.855 to 1.230, aligned pairs from 0.772 to 1.292. In particular the
large losses at 374 → 460 ms and 382 → 493 ms count once in ordering
the ratios, irrespective of their size. Dividing total elapsed times
instead gives 0.9684 and 0.9664, within 0.43 points of the prediction.
The ratio of the separate medians is 0.9515 and 0.9509. This accounts
for the excess without assigning an unmeasured gain to elimination.
Keep the pre-measurement prediction and the registered paired-median
verdict. Only the target machine can establish a wall saving.

A1 earns an off-default source prototype. No second A variant was tuned
on this evidence.

### Stable scatter and space

`RankGaps.scatter_rank` proves the producer side too. For every split
piece, the retained width to its left in the stable image is the
lower-byte prefix over the whole input plus the same-byte thin width in
the domain prefix. Stability follows from preserving the same-byte
sublist under merge sort. Repeated bytes and equal lengths are allowed.
The expanded Lean audit covers 1,178 declarations without `sorryAx`.

For the varying strip, header and live node arrays, peak live payload
falls from 407,256 to 306,316 bytes (block 268). The largest eliminated
final strip array contains 63,168 live bytes. The arena still reserves
the original capacity for elimination and the long-word table. Live
payload is distinct from allocator capacity and process peak RSS.

### A1 release build and corruption screen

The prospective source change has its own scope in [#3784](https://github.com/lmmx/mibz2/pull/3784).
In a disposable export of the composed worker I enabled the new path
with `retained-ranks`. The default is unchanged. A wide arena, an
incompatible metadata request or a short tape refuses this construction.
Recombining the two rank streams then restores the exact CAP=127
records and full byte counts for retry.

* Rust 1.99.1 release builds of both arms each matched libbz2 on eight
  inputs at 1, 4 and 10 threads. Wikidata ×4 delivered 1,724 blocks,
  838,800,784 bytes and no pool fallback in each of the six runs.
* Of 324 deterministic truncations, flips and seeded mutations on the
  mixed input, all returned identical errors and locations. Direct
  comparison covered 11,605,780 delivered prefix bytes.
* `bzip2recover` gave 431 standalone members, of which both arms admitted
  the same 233 to the split front. Altering the stored CRC or moving the
  primary to n, the first, middle or last row gave identical errors on
  all 1,165 cases (233 bad primary, 699 block CRC, 233 unfinished run).
  No rejected member delivered bytes.
* Four separate mutations were caught before elimination. They omitted
  the primary count, inverted the later same-byte correction, changed
  the top link crossing the two ranges, or lost the byte prefix in the
  image coordinate. Two targeted Miri tests passed. SIMD input and the
  full parallel pool remain outside those Miri tests.

The first differential after elimination compared dead arena slots.
Popped nodes may retain different links in the general and V6b loops.
The corrected comparison checks the safety invariant for **every** node
and compares the live lists, sentinel, lengths and used tape. Rust
1.99.1 library tests passed 324 with 7 ignored, restricted to four CPUs
to match this host's quota. An earlier five-CPU run on Rust 1.90.0
failed the existing CPU-count assertion. Nothing about CPU selection
changed. Independent safety review and measured i9 transfer remain open.

### A1 replication protocol

The owner requires Rust 1.99.1 for all further work. Repeat the exact
A1 screen on that compiler before registration. Keep Rust 1.90.0 only
as a labelled historical series. The 1.99.1 calibration will drive the
i9 estimate, even if the earlier result was stronger. Keep every
pair, include the full constructor, preserve the original 117/116 split
and record differences exceeding two percentage points. The kernel code
in both new exports is byte-identical to the first screen.

### Rust 1.99.1 training price, frozen before worker timing

[New prices and counts](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/prediction.json)
use compiler `58cf8f9c3` and LLVM 23.1.1. All 13,017 Lean/Rust
comparisons passed again. The 233-block census and oracle are unchanged
byte for byte. CPU 2, first 117 blocks, 11 pairs per build as before.

| Rust | Build | Constructor ns/strip, control → rank | Ratio | Predicted worker | ×4 wall saved | Conditional ×4 |
|---|---|---:|---:|---:|---:|---:|
| 1.90.0 | default | 35.97 → 18.09 | 0.5030 | 0.9641 | 2.815 ms | 92.98 ms |
| **1.99.1** | default | 38.72 → 15.93 | **0.4114** | **0.9548** | **3.551 ms** | **92.24 ms** |
| 1.90.0 | jcc32 | 41.09 → 20.09 | 0.4889 | 0.9632 | 2.918 ms | 93.87 ms |
| **1.99.1** | jcc32 | 37.91 → 18.84 | **0.4969** | **0.9619** | **3.026 ms** | **93.76 ms** |

The default constructor ratio moved **−9.15 percentage points**. Control
finishing rose 4.27 → 7.06 ns per strip while building the new arena
fell 16.36 → 14.39. The aligned change was +0.80 points. These are two
separate runs. Machine noise, code generation and placement are all
possible contributors. In particular the 1.99.1 default control's
finishing times range from 1.61 to 7.13 ms across the same 117 blocks.
No adjustment for the apparent cause enters the rule.

Only **1.99.1** drives the i9 prediction. Against the conditional split
baseline its default wall ratio is 0.96293 (9.094 GB/s), aligned
0.96874 (8.946 GB/s). The historical default estimate moved by −0.77
wall points after charging the rest of the decoder. The control's
actual i9 time will be measured in the same pairs.

### Rust 1.99.1 worker replication

Both builds matched both initial orders on all 233 blocks, then all
209,700,196 output bytes and CRCs on 431 blocks. Each selected all 233
and retried none. The [paired worker screen](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/worker.json)
passed its frozen rule. Each entry below is a median of 15 paired
rank/control time ratios. Lower is faster.

| Build | Blocks | 1.90.0 | 1.99.1 | Change (points) | 1.99.1 vs price (points) | Wins |
|---|---|---:|---:|---:|---:|---:|
| default | 117 training | 0.9642 | 0.9923 | +2.81 | +3.76 | 8 |
| default | 116 held out | 0.9500 | 0.9498 | −0.01 | −0.49 | 11 |
| default | all 233 Open | 0.9290 | 0.9814 | +5.24 | +2.67 | 9 |
| default | all workers | 0.9293 | 0.9818 | +5.25 | +2.70 | 9 |
| jcc32 | 117 training | 0.9306 | 0.9595 | +2.88 | −0.24 | 10 |
| jcc32 | 116 held out | 0.9519 | 0.9220 | −2.99 | −3.99 | 15 |
| jcc32 | all 233 Open | 0.9387 | 0.9387 | +0.00 | −2.31 | 14 |
| jcc32 | all workers | 0.9405 | 0.9382 | −0.23 | −2.37 | 14 |

[Decompose the actual median pairs](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/residuals.json).
In the default all-worker median (round 6), training **cost** 2.77 ms,
held-out saved 9.85 and other blocks cost 0.12. The net 6.96 ms saving
misses the predicted 17.25. Training itself saved just 1.40 ms in its
own median pair against 8.25 expected. A clear order effect appears in
training (1.0485 control-first vs 0.9774 rank-first). Even the overall
sign changes with the estimator. Total elapsed time gives 1.0249,
dominated by the 410 → 749 ms loss in round 8. The paired result retains
that round with its original weight.

Aligned round 13 instead saved 11.67 ms on training and 13.14 on
held-out, giving 25.08 including other blocks, against 15.48 expected.
In the aligned held-out median pair the saving was 15.39 ms, over twice
the estimated 7.52 ms. Both orders agree (0.9251 and 0.9173), and every
held-out pair won. Isolated construction prices cannot distinguish
later locality effects from worker scheduling or code layout. There
are no measured downstream prices here to justify taking that extra
credit. These splits locate the forecast misses without assuming they
transfer to the workstation. Keep the 1.99.1 pre-worker prediction at
`55b48ede5fa32f5be0ef3c8730ac4007559ab5cb` unchanged.

## 2. Whole literal intervals from three gap masks

[Protocol B](../../research/composition-probes/rank-gap-streams/intervals/README.md)
asks if the split producer can send longer two-byte groups directly
to the wiring loop. Intersect retained gaps for the current row, its
predecessor and its successor. Cut where either byte changes. Require
a minimum width even after conflicts with other intervals. A single
cursor pair then serves the entire group. No oracle bits enter the
producer. The first test is how much mass survives those cuts.

### B eligibility, count audit and maximum saving

[Lean](../../research/lean-bwt/LeanBwt/RankGapIntervals.lean) proves
that any subset of eligible H with predecessors outside H is a valid
two-step elimination. Neither cut changes the mark. Rust matched the
stable-sort specification on 13,257 columns, seven thresholds and 13
fields each. The completed library audit found 1,217 declarations and
no `sorryAx`. The 233-block [census](../../research/composition-probes/rank-gap-streams/intervals/results/counts.tsv)
finds 19,213,501 eligible vertices in 11,695,036 groups. Eligibility by
itself buys only 1.64 rows per group. The next cut is decisive.

| Minimum width | H rows | B1 whole rows | B2 after splitting | B2 mean | B2 free ×4 ms saved |
|---:|---:|---:|---:|---:|---:|
| 2 | 9,984,301 | 2,429,608 | 2,586,996 | 3.14 | 1.480 |
| 3 | 7,509,369 | 1,624,219 | 1,708,007 | 5.36 | 0.980 |
| 4 | 6,501,717 | 1,389,771 | 1,446,608 | 6.86 | 0.830 |
| 6 | 4,909,478 | 1,168,074 | 1,187,939 | 9.20 | 0.679 |
| 8 | 3,942,501 | 969,888 | 975,302 | 10.78 | 0.558 |
| 12 | 1,619,675 | 549,862 | 550,212 | 13.59 | 0.316 |
| 16 | 252,864 | 115,504 | 115,504 | 16.00 | 0.066 |

[Whole-span price](../../research/composition-probes/rank-gap-streams/intervals/results/ceiling.json)
uses the original #3772 wiring and chase factors. Leave spelling and
all earlier stages unchanged. With no new costs, B1 and B2 have
1.391 and 1.480 ms available at width two. They remove 9.15% and 9.74%
of retained rows. At larger minimum widths stop on insufficient mass.
The historical W3 budget also shrinks to about **0.688 ns per removed
row** at half the projected CPU benefit on this faster stack. Keeping
at least 1 ms of the benefit is tighter still.

### B training prices, frozen before the full kernel

Assume an eight-byte ticket per accepted group plus packed successor
ranks already in source order. The lower-cost writer uses a 16-word
store even for groups as short as two. Increasing LF destinations within
a byte repair prior overstores at live positions. Each byte has a 16-word
guard. Other positions would need a separate fill. Credit the tickets,
source compaction, rank changes, guards and repair for free to test
whether the write itself fits.

[Training price](../../research/composition-probes/rank-gap-streams/intervals/results/training.json)
from the first 117 blocks, 11 pairs per cut. Ratios to the actual
split worker's wire times scale local ns by 0.3250 default and 0.2926
aligned. Each cell is estimated i9 ns per eliminated row, then projected
whole-decoder wall ms saved at ×4 with every other extra cost set to zero.

| Form | Exact default | Padded default | Exact jcc32 | Padded jcc32 |
|---|---:|---:|---:|---:|
| B1 whole | 1.156 / 0.223 | 0.498 / 0.887 | 0.901 / 0.474 | 0.371 / 1.009 |
| B2 split | 1.314 / 0.066 | 0.658 / 0.772 | 0.893 / 0.513 | 0.763 / 0.652 |

The width-16 store is a promising primitive for a different producer.
Only one arm clears 1 ms in training, and by 0.009 ms. Keep the
whole-span rule unchanged. The next check recomputes all selected
edges in predecessor order independently of the tickets.

### B readback, stop these cuts

On all 233 blocks, scanning from u and taking two original FL steps
independently reproduced every selected destination and two-byte tag.
The writer passed both the exact-width and padded tests, including
the seven split primaries. This kernel only checks the live selected
links. The rest of the work is deliberately free in the bound.

| Cut and layout | Exact local ns/group | Padded local ns/group | Padded estimated i9 ns/row | Projected ×4 saved |
|---|---:|---:|---:|---:|
| B1 default | 12.11 | 4.28 | 0.443 | 0.943 ms |
| B2 default | 12.16 | 4.82 | 0.498 | 0.944 ms |
| B1 jcc32 | 11.55 | 4.78 | 0.446 | 0.934 ms |
| B2 jcc32 | 11.74 | 5.04 | 0.469 | 0.968 ms |

[All-block estimate](../../research/composition-probes/rank-gap-streams/intervals/results/all.json)
and [held-out estimate](../../research/composition-probes/rank-gap-streams/intervals/results/held.json).
Measured CPU shares of the available saving moved from training by
+7.15/−4.05, −4.16/−11.62, +12.86/+5.47 and +14.60/−21.47 points
(exact/padded, in table order). These are extrapolations of a small
isolated cost, with the same scale and group counts. The only varying
price is time per group. The largest miss, aligned B2 padded, is 8.20 →
5.04 local ns/group. The 11 training observations span 3.36–16.63,
including a cluster of four below 4 ns and four above 9 ns. All eight
full medians and every held-out median fall within their respective
training ranges. Variation between repeated passes on identical tickets
is large enough to explain the quoted misses. The samples cannot
distinguish CPU scheduling from locality effects. No trimming or
post-hoc recalibration. Held-out padded savings range 0.813–0.961 ms.

**STOP B1 and B2.** The 1 ms floor fails on every full and held-out
cell, even before charging either producer. The new scatter itself
clears half the available CPU budget. Its useful conditions are
preassigned destinations, dense consecutive input and no need to
preserve other output slots during the write. The limiting count is
how few groups survive predecessor conflicts. This result leaves
producers with more coverage open.

### A1. Physical readback, 20 December 02:52 UTC

**KEEP for integration study.** On the i9-10900K the default split
worker measured **98.614 → 94.494 ms**, or **8.506 → 8.877 GB/s**.
Full decode of 838,800,784 bytes at 10 threads, including both CRCs.
The saved time is 4.120 ms by the two arm medians. The decision
statistic is a median *within* pairs. The two estimates need not
coincide. The gain leaves **10.61 ms** to 83.88 ms. Against #3772's
101.13 ms, the combined #3780 and A1 arm is 6.64 ms quicker across
separate runs. Attribute only the matched comparison to A1.

| Build | Wall ms, base → A1 | GB/s, base → A1 | Paired wall | Wins | Wall sum ratio | CPU ms, base → A1 | Paired CPU | Peak KiB, base → A1 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Default | 98.614 → 94.494 | 8.506 → 8.877 | 0.962879 | 14/16 | 0.972159 | 960 → 925 | 0.963592 | 120,584 → 121,224 |
| JCC32 | 99.295 → 94.980 | 8.448 → 8.831 | 0.955623 | 15/16 | 0.944046 | 970 → 930 | 0.963756 | 120,420 → 117,224 |

Both eight-pair batches agree in direction. Default ratios by batch
were 0.9518 and 0.9676, aligned 0.9551 and 0.9576. The default arm
added 640 KiB at peak while its median RSS fell 1,508 KiB. Run to run
RSS varies. See all [individual ratios and memory readings](../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/i9.json).

The frozen **Rust 1.99.1** prediction gave 0.962933 and 0.968740,
missing by **−0.0054** and **−1.3118** percentage points. The earlier
1.90.0 screen has no weight here. Absolute default time was 2.255 ms
above 92.239 ms predicted (+2.44%). First replace the assumed control
of 95.79 with 98.614 at the forecast multiplier (+2.719 ms). Then
replace that multiplier with the paired result (−0.005 ms), and
finally change from a paired ratio times the control median to the
actual candidate median (−0.459 ms). The same terms for aligned are
+2.427, −1.303 and +0.092 ms against 93.764. These are corrections
to an anchor and an estimator. This run contains no stage counters
that can identify a particular slowdown of #3780.

[Registration #3786](https://github.com/lmmx/mibz2/pull/3786)
at `2f939084a13dd0a2a54f767e7465065bff2cfdbf` included the
[review](https://github.com/lmmx/mibz2/pull/3786#pullrequestreview-6427645150)
of both [source pins](https://github.com/lmmx/mibz2/compare/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de...b607368cb83d9449b9428da01ed86b6e6b2c4481).
The ready tag and its receipt both resolved to that SHA after
[queue #3787](https://github.com/lmmx/mibz2/pull/3787). Attempt
`bench-retained-rank-i9/20261220T024603Z-2f939084a13d` spent
287.437 of 1,200 seconds. Both archive digests verified. The
[final bundle](https://github.com/lmmx/mibz2/blob/ae848ebc9b5a973536ec3a6bed29b25c0df615a2/bench-retained-rank-i9/20261220T024603Z-2f939084a13d-batch-0001.tar.gz)
has SHA-256 `b96652b40291c688a56ccb4740d5f84c23775487fe99e980133d4c12403dabec`.
`bench/cooperative.py --verify-bundle` accepted the exact two-batch
registration. The pinned scorer verified the complete grid, 64
measured samples and the common reference digest. No adoption or
general-corpus claim follows from this comparative-development gate.
