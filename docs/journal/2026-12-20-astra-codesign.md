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

## C. Which producer facts should cross a stage boundary?

The next screen covers 24 pairings. The [frozen protocol](../../research/composition-probes/carried-facts/README.md)
uses Rust 1.99.1 and #3780 as the common source control. Keep the 101.13 ms
physical #3772 result distinct from the 95.79 ms conditional combined control.
No gain from A1 is banked. Census the complete Open population, reserve the
last 116 blocks for timing, then take at most two mechanisms from the frozen
ranking into implementation. A zero-cost ceiling and a paid forecast answer
different questions. Both include all unaffected full-decode work.

### C.1. Exclusion pass

[Grouped review](../../research/composition-probes/carried-facts/sources/stops.tsv)
covers 228/228 data lines, including all 176 plain STOPs. A new price alone
does not put a mechanism on the new list. Require at least fifteen designs
where a search for the operation and its alternatives found no equivalent
pairing. For example, the old compressed queue changed the drain into a
decoder (line 32). Any alternative run encoding has to pay to recover the
forward vector stream. Recycled output already removes the second clear
(line 56). Keep that saving at zero. The earlier all-pairs MTF table
(line 175) suffered a 31.7 KiB footprint. A bounded tag can pay only on
the subset that its producer can actually certify.

### C.2. Proposed handoffs before counting

[Twenty-four mechanisms](../../research/composition-probes/carried-facts/designs.md)
span root-table construction, selector transitions, register shuffles,
thin queues, live interval exchange, destination placement, visiting order,
spelling and CRC. No contender has been built. Each entry specifies a
concrete intermediate, its consumer and an expense that can rule it out.

One change to the pricing premise matters. On the split source,
`src/open.rs` selects `flatq::wire_fwd_flatq_u16_avx2` rather than the
ordinary queue's `wire_fwd_edges`. Its `fill_fwd_u16_avx2` still
dispatches 1–3, 4–7 and ≥8, after testing the epoch. W1 moves these
choices into seal tickets and pays for that classification. W2 instead
pays for delivery in increasing destination order with guarded tail
stores. Neither may inherit the old 42% BadSpec share without checking
the actual stream. Keep the conservative wiring assumption in B as
the original prediction and revisit its sensitivity separately.

Sources checked include the 24 prompts under the eight stage pages,
the 228 exclusions above, the November and December journals, the
atlas receipts and 76 operation-name searches through `frontier.py evidence`.
An absence in a search is not proof of priority. Use an explicit comparison
with the nearest mechanism for each entry.

### C.3. Event counts

The [Lean definitions](../../research/lean-bwt/LeanBwt/CarriedFacts.lean)
and [independent Rust counters](../../research/composition-probes/carried-facts/count.rs)
agree on **25,628 fields in 3,444 synthetic traces**. These exercise the
actual 65,536-row cut, complete and partial colour epochs, the 8,191-byte
long-length escape, four RUNA digits versus a thick run, a pair truncated
at a selector boundary and a quartet at the carry seam. The full Lean
build passes with 1,859 jobs and no dependency on `sorryAx` among 1,246
project declarations. This checks eligibility arithmetic. It does not
validate a decoder or license an unchecked read. The next gate is to
check the event extraction on small compressed blocks, then reconcile
the same observers with the cost map.

### C.4. Full census before prices

[Reproduction](../../research/composition-probes/carried-facts/README.md#reproduce-the-census)
and [431 rows](../../research/composition-probes/carried-facts/results/counts.tsv).
After adding actual copy guards and the old counter audit, Lean and Rust
agree on **55,819 integer fields in 6,377 traces**, including 11 compressed
members, nine admitted. Lean builds with 1,249 project declarations and
zero dependencies on `sorryAx`. Rust 1.99.1, locked release, split stack.
For Wikidata all 209,700,196 bytes match libbz2 and all worker CRCs pass.
On all 233 Open blocks the packed edges, primary orbit, codes in anchored
pages, raw lengths, terminal nodes, step counts, puts and band counts
reconcile. Both terminal tags meet on 816,102 contacts covering 26,567,581
rows, including seven primary insertions.

A reproducible census discrepancy affects the denominator. The historical
unfused evacuation counter missed the inner checked tail after the first
LONG that broke the space bound. Replaying those tails accounts exactly
for the 341 missing calls in 30 blocks. Use **1,708,133** actual long
visits, verified independently by band multiplicity and the original
16/16 parameter sweep. Of those, 1,702,172 use PB6. Their original
9,035,204 load/store pairs could become 6,047,237 pairs with 23,618,416
extra padding bytes relative to exact length and no output-limit conflict.
This does not price the source guard or copy loop yet.

Other counts already distinguish superficially similar ideas. There are
1,710,112 eligible near pairs in complete Huffman entries and 8,223,784
moves in certified thin interiors. By contrast, the in-band forward
translation has just **three** non-overlapping pairs before anchor
exclusions. A one-way mailbox would serve 5,664,501 crossings. The
specific xor mapping increases canonical-order L2 model misses by 6,148.
Do not extrapolate that simulation to all relabellings or to a real cache.

### C.5. First novelty audit

**Superseded on novelty by C.13.** Preserve this record as the
pre-ranking assessment.

[Per-design comparisons and all 24 stage prompts](../../research/composition-probes/carried-facts/sources/precedents.md)
include the floor assumptions, inversions, residuals and conditions on
the Lean results. The history search examined 20,325 versions of source,
research, notes and tables reachable at the two pins. After comparison
with the journals, atlas and frontier exclusions, I found no match for
**17** of the joint operations. Six are related, which I exclude from
that count. I1 is a repeat. In particular, the old [a6 study](https://github.com/lmmx/mibz2/blob/32e013d9412914ed08934c1080d363468c0415e3/research/composition-probes/terminal-pop/README.md)
already uses the exact destination tag and residual formula. Its local
reduction improvement failed to transfer to the reader. Retain the
price as a check on I3's incremental two-sided handoff.

### C.6. Price protocol

[Calibration plan](../../research/composition-probes/carried-facts/prices.md),
before timing. Fit missing local units on the first 117 Open blocks
only. Normalise by dependent loads against the i9 prices and use
matched differences for capture, address formation, word type dispatch
and vector copying. The remaining 116 blocks contribute opportunity
counts but no microkernel times. The registration of A1 has a green
recipe validator and an independent FIT TO RUN review. Its Rust job
hit the intermittent Guard allocation assertion and is being retried
on the unchanged head. No queue request yet.

### C.7. Training prices and current wire decomposition

[Primitive times](../../research/composition-probes/carried-facts/results/units.json)
come from 11 rotated single-CPU rounds per build, rustc 1.99.1.
At the L1-dependency exchange rate the wider record alone cost
+0.120/+0.167 ns per record and its consumer address calculation
+0.179/+0.162. The sign holds across both alignments. Testing a word
type bit without the copy was mixed, +0.119/−0.041 ns per code.
Forward rounded copies saved 0.127/0.365 ns per call before the
required guard. Both won just six of eleven rounds. The first copy
fixture had an 8,192-byte maximum and stopped on an 8,693-byte word.
I raised its bound to the original flat tape size and repeated both
full builds before using any measurement.

The pinned flat wire has no fitted i9 row/band split. On 117 training
blocks its actual unchanged control took 0.205 ns per row plus 14.01 ns
per clipped interval in the default build, 0.203 + 13.97 aligned. The
through-origin fits have centred R² 0.929 and 0.913. Use the **shares**
(68.47%/68.59% per-interval work) inside the existing #3772 budget.
Measure the cost of remaining variable-length exits on their own before
pricing W1/W2. Keep a sensitivity at the old atlas row price.

### C.8. Frozen ranking before building either challenger

Rust 1.99.1. Anchor at #3772's **101.13 ms**, then apply the conditional
−5.34 ms for the split worker. Control **95.79 / 96.79 ms**. Conversion
uses [plan.py](../../research/cost-map/plan.py) in `10t_par_fused`,
0.416 ms wall per single-copy core-ms. [Reproducible pricing](../../research/composition-probes/carried-facts/price.py)
and the [operation ledger](../../research/composition-probes/carried-facts/results/priced.json)
separate every credited and charged cost. Counts cover the full 233.
Times are conditional forecasts, excluding any A1 benefit.

Free Δ is an optimistic **model ceiling on wall saving** if the
opportunity were perfectly exploited and the replacement free. The
two price columns inside the slash are the smaller paid-case removal
where applicable and the new expense, in core-ms on one copy. Rank
uses the unrounded paid default wall. Full x4 wall forecasts include
the other routes, the producer and all remaining work. Precision here
is for reproduction. No sub-millisecond confidence interval is implied.


| Rank | Design | Events, x1 | Free Δ ms | Removed / added, x1 core-ms | Default ms | jcc32 ms | Screen and binding cost |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | **W1** Width queues | 842,369 slices | 2.226 | 5.350 / 3.497 | 95.019 | 96.173 | STOP · 0.805% paid. The variable exits alone cost 2.07 core-ms. First diagnostic. |
| 2 | **R1** Clean interiors | 1,658,882 groups | 4.196 | 3.631 / 1.956 | 95.093 | 96.075 | STOP · 0.727% paid even with ideal alignment. Tickets and seams consume the rest. Second diagnostic. |
| 3 | **I1** Tagged bottom | 271,490 splits | 1.180 | 1.782 / 0.312 | 95.178 | 96.221 | STOP · #3472 already did this. The two-ended walk costs only 1.98 ns per node. |
| 4 | **R2** CRC prefix | 11,825,152 bytes | 0.467 | 1.123 / 0.019 | 95.330 | 96.330 | STOP · The 11.83 MB of reusable prefix is worth under 0.47 ms even free. |
| 5 | **W2** Bottom-ordered stores | 842,369 slices | 2.226 | 5.350 / 4.365 | 95.380 | 96.543 | STOP · 3,478,547 padded rows, ordinal stores and reordering leave 0.43%. |
| 6 | **S2** Guarded rounding | 2,987,967 moves saved | 2.047 | 4.922 / 4.879 | 95.772 | 96.604 | STOP · The matched 0.127 ns gain per PB6 call barely covers the guard. |
| 7 | **R3** Deferred reduction | 16,760 seams | 0.027 | 0.065 / 0.050 | 95.784 | 96.784 | STOP · 16,760 adjacent clean calls have little reduction work to share. |
| 8 | **H4** Last root reuse | 0 matches | 0.000 | 0.000 / 0.000 | 95.790 | 96.790 | STOP · Zero full signatures match at either stride. |
| 9 | **V3** Unit translation | 3 pairs | <0.001 | 0.000 / 0.085 | 95.825 | 96.825 | STOP · Only three pairs before anchors. The exact ceiling is 0.000002 ms. |
| 10 | **I2** Shared left extent | 21,092 joins | 0.121 | 0.015 / 0.253 | 95.889 | 96.889 | STOP · Only 2,331 tape tails, plus 18,761 adjacencies even counting all of both. |
| 11 | **M2** Four swaps | 36,819 packets | 0.143 | 0.311 / 0.817 | 96.000 | 97.006 | STOP · Even deleting four whole moves per packet buys only 0.14 ms. |
| 12 | **H3** Signed literals | 390,056 words | 0.133 | 0.080 / 0.774 | 96.079 | 97.079 | STOP · The four removed logical operations per word cannot fund per-literal rebasing. |
| 13 | **M1** Thin bitmap interior | 8,223,784 moves | 0.700 | 0.420 / 1.269 | 96.143 | 97.148 | STOP · The saved branch is usually predictable. The mask costs 1.75 ns per tested word. |
| 14 | **V4** ASCII pairs | 9,602,844 pairs | 4.155 | 9.987 / 11.254 | 96.317 | 96.955 | STOP · 0.632 ns per pair attempted plus stores and tag tests exceeds saved short copies. |
| 15 | **V2** Epoch colouring | -6,148 misses saved | 0.000 | 0.000 / 2.398 | 96.787 | 97.787 | STOP · 6,148 additional model misses before reindexing and 6,167 cuts. |
| 16 | **S1** LONG bit | 1,708,133 LONGs | 0.728 | 0.000 / 3.213 | 97.127 | 96.356 | STOP · Default dispatch slowed. Aligned improves but cannot remove the short width loads. |
| 17 | **H2** Certified near pair | 1,710,112 pairs | 3.328 | 4.000 / 7.280 | 97.155 | 98.158 | STOP · One lost prediction per tag costs 3.65 ns against one avoided 2.34 ns move. |
| 18 | **I3** Double contact | 816,102 contacts | 3.830 | 4.807 / 8.108 | 97.163 | 98.205 | STOP · Ordinal recovery and byte search cost more than two saved terminal walks. |
| 19 | **P2** Singleton tape | 10,851,747 units | 3.923 | 9.430 / 12.925 | 97.244 | 98.665 | STOP · 0.444 ns of exception processing per thin record consumes the scalar-store saving. |
| 20 | **H1** Crossover roots | 188,665 seams | 0.336 | 0.538 / 4.783 | 97.556 | 99.059 | STOP · 6,688 new roots cost more than the last three symbols at every boundary. |
| 21 | **P1** Producer rank | 13,975,125 records | 2.051 | 4.931 / 9.898 | 97.856 | 99.039 | STOP · Both the extra write and base-plus-offset calculation lost in both builds. |
| 22 | **S3** Page output bound | 115,382 pages | 0.290 | 0.696 / 6.680 | 98.279 | 100.255 | STOP · 26.57M shadow lookups to replace checks at 1.70M PB6 calls. |
| 23 | **V1** Successor mailbox | 5,664,501 crossings | 8.907 | 2.505 / 11.881 | 99.691 | 101.438 | STOP · The cold-to-L1 ceiling collapses at the actual mean hop price. Every high row probes. |
| 24 | **P3** Bucket carries | 2,147,965 carries | 4.226 | 0.319 / 14.289 | 101.602 | 102.589 | STOP · 2,688,990 wire slices replace 842,369. The additional cuts dominate. |

The [audited novelty classifications](../../research/composition-probes/carried-facts/sources/precedents.md)
are independent of these ranks. No entry clears all three paper
thresholds. W1 projects 8.83 GB/s and R1 8.82 GB/s. The fastest
projection still needs 11.14 ms to reach 83.88 ms. Do not add their
savings. Price caveats are material.

* W1 uses 6.352 ns per clip and 0.0927 ns per row. With 0.214 ns
  per row taken out of the same 0.65× wiring allowance first, the
  forecast changes from −0.771 to **+0.569 ms**. With the full prior
  OutQ allowance and the fitted shares it is −1.969 ms. The width
  queue thus tests the attribution as well as the mechanism.
* R1 has a deliberately loose free ceiling at 0.095 ns/B. Holding
  the CRC at 0.0608 ns/B limits even ideal aligned comparison removal
  to 1.510 ms before producer and seam work. Test alignment, control
  and dirty-tile cost in the kernel.
* On B's earlier padded scatter the matching change to the wire
  **price and scatter exchange rate together** (0.65× to 1×) gives
  0.760/0.749 ms for whole runs and 0.716/0.757 for pieces. Holding
  the scatter exchange rate fixed instead gives 1.001/0.991 and
  1.005/1.029. Even the latter leaves at most 0.029 ms for selection,
  compacting successor ranks and repairing the holes. The corrected
  W3 measurement remains 1.94 ns per eliminated row, 2.22 streaming.
  B's STOP stands.

#### Two diagnostics and a protocol clarification

The original protocol imposed a 1% paid forecast for advancement.
That is a research screen I chose. The owner explicitly asked for
kernel and held-out tests of the top one or two after ranking. Treat
these as a **separate falsification test**, beyond the original
eligibility rule, with no retroactive KEEP. Freeze W1 and R1 now and
test no others. For an exact cost-map comparison time the same scope
in both arms. W1 pays assignment, sealing, ticket production and
wiring. Predicted ratios are **0.89331 / 0.91509** on that scope.
R1 pays assignment, sealing, spelling and settlement, including every
certificate and guard. Predicted ratios **0.97272 / 0.97268**. Require
233/233 exactness and the matched 431-worker panel including refusals
before drawing a transfer conclusion. A correctness failure stops
that build. No promotion from a kernel alone. A new physical request
would need a fresh proposal, reproducible held-out gains, independent
safety review and approved exact pins.

### C.9 — W1, resolve width and epoch at seal

Frozen [ranking and predictions](https://github.com/lmmx/mibz2/commit/4e26cfdd05689be9906d0f6d294d4fdda47e9702)
precede both trials. On #3780's split worker, traverse the existing
epoch fences as the producer seals each byte. Replace each band by
one or more 16-byte records carrying slot, destination, packed prefix
and width. There are separate bounded fills for 1–3, 4–7 and 8+
rows. Slices are checked. Both builds generated four- and eight-lane
`vpmovzxwd`, OR and stores in the new loops inside the existing
AVX2 gate. Ineligible layouts keep the original path. A late width
refusal returns to materialisation before using any packed code.

The first untimed check stopped on block 47 because a provisional
65,536-row gate needlessly excluded its 65,112 rows. One epoch needs
no crossing. Removed the gate, retained the existing lane check and
restarted both builds. No timed samples on the rejected version.
[TicketWire](../../research/lean-bwt/LeanBwt/TicketWire.lean) proves
that a fence split preserves both coordinates, the overlapping fills
cover exactly each nonempty clip, and issuing the three classes gives
the original labelled edge relation under the per-epoch invariant.
All 1,297 declarations checked without `sorryAx`.

Both final kernel builds verified all 233 structures against the
control, including mark, packing width, full edges and all dictionary
data. Both arms matched Python bz2 on 209,700,196 bytes and the worker
verified all 431 block CRCs, with 233 fused finishes and no retries.
Exactly **206,749 / 113,219 / 522,401** tickets as forecast, peak
recycled ticket capacity 192 KiB per worker before credit for retired
bands. This is a local CPU measurement. Each number below is a paired
median over 15 alternating-order rounds. The whole-kernel column adds
the two clocks *within* each arm before taking ratios.

| Build | Assign + seal | Wire | Whole kernel | Predicted | Difference, points | Wins | Held 116 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Default | 1.16960 | 0.63090 | 0.89407 | 0.89331 | +0.08 | 13 | 0.87275 |
| JCC32 | 1.19800 | 0.50931 | 0.81926 | 0.91509 | −9.58 | 15 | 0.77621 |

The aligned miss is mostly the control's composition. Charge epoch
and issue to the producer, ticket reads, guard, short duplicates and
loop exits to the consumer. For each measured pair replace, in order,
the forecast producer share, producer ratio and consumer ratio. At
the actual median pair (round 8, zero-based), the producer share was
38.98% against 55.24% forecast. Substitution contributes **−8.37 points**,
then +0.96 for more expensive issue and −2.18 for cheaper wiring.
The default median (round 12) has cancellation, −4.01, +1.77 and
+2.31 points. The 0.65× OutQ allowance understates this machine's
FlatQ share. The breakdown explains the arithmetic without isolating
a hardware cause. Local speed and clock noise do not recalibrate the
i9 forecast.

#### Held-out worker

In a second binary with the inner timers removed, measure
`decode_owned` from compact symbols to checked bytes, including all
guards, scratch reuse, wiring, chase, spelling and settlement. The
parallel scanner and end-to-end scheduling are outside these clocks.
All 431 outputs and 233 structures passed again on both layouts.

| Build | Train | Held | Held wins | Held AB / BA | Held sum | All | All wins | All sum |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Default | 0.96351 | 0.96773 | 11/15 | 0.97850 / 0.94928 | 0.97159 | 0.95429 | 11/15 | 0.97498 |
| JCC32 | 0.97703 | 0.99444 | 8/15 | 0.99575 / 0.99444 | 0.98429 | 0.98186 | 10/15 | 0.97741 |

**Advance W1 for an independent transfer test.** The original
0.805% wall forecast still misses the paper cutoff. The diagnostic
passes every worker direction check, including both orders on the
held-out set. The aligned effect is fragile. Only 8 of 15 pairs won.
The inactive blocks total about a millisecond, so their noisy
ratios remain in the measured totals. No direct projection of a
4.57% local worker saving onto the i9 wall. A real source port,
safety checks, physical registration and review are still required.

### C.10 — R1, settle clean word interiors

At seal, test each LONG band for four equal bytes. At each LONG visit
map the clean interior to complete groups relative to the unsettled
prefix. Emit the grant directly into a recycled byte mask, keeping
both three-byte seams. In the existing AVX2 filter, a granted group
contributes no equality bits, including the two carried bits. Fold
*every* CRC vector. Do not discard certificates on deferral. Discard
them at commitment, including after rewriting an expanding run.
The scratch is thread-local for this single-worker probe.
[CertifiedInterior](../../research/lean-bwt/LeanBwt/CertifiedInterior.lean)
bounds aligned opportunities by the paper count and proves the
quartet test pointwise, across both vector boundaries. The full
Lean build and the dependency check passed on 1,316 declarations.

Both builds verified 233 structures, 431 byte ranges and all CRCs.
The guards checked each word's certificate against ordinary overlapping
four-byte windows, and verified the bytes around each actual skip.
106,866 LONG bands, 10,244,526 dictionary bytes, 1,708,133 visits,
4,704 bytes peak marker plus dictionary capacity. Of 1,658,882 ideal
groups, 1,334,246 were aligned and 1,222,365 reached the comparison
loop before a break. That leaves 78,231,360 eligible bytes. The
0.0342 ns/B differential buys at most 2.676 core-ms at the original
prices, before scanning the dictionary and issuing any grants.

| Build | Seal ratio | Spell and settle ratio | Combined | Predicted | Difference, points | Wins |
|---|---:|---:|---:|---:|---:|---:|
| Default | 1.25843 | 1.24843 | 1.25839 | 0.97272 | +28.57 | 2/15 |
| JCC32 | 1.15832 | 1.23728 | 1.21471 | 0.97268 | +24.20 | 0/15 |

The lost coverage explains less than two points of this miss.
**Do not promote this kernel.** Complete the already specified
held-out worker check. For attribution only, freeze a training-only
ablation now. Compare control, seal alone, seal plus visit marks and
the full filter on the first 117 Open blocks in both layouts. Use two
balanced, reversed four-way rotations (eight rounds), same exactness
and scope as the kernel. The forecast assumed a bulk scan, a cheap
store and an almost free decision per vector. Test where this breaks.
No new design or further selection on the held-out data.

#### R1 worker and training breakdown

Both full-worker builds passed all exactness checks again.

| Build | Held worker | Held wins | Held AB / BA | All workers | All wins | All sum |
|---|---:|---:|---:|---:|---:|---:|
| Default | 1.05126 | 3/15 | 1.05207 / 1.04108 | 1.05654 | 2/15 | 1.04700 |
| JCC32 | 1.06388 | 3/15 | 1.06931 / 1.06311 | 1.06294 | 3/15 | 1.05354 |

**STOP R1.** The [training attribution](../../research/composition-probes/carried-facts/results/R1-ablate.tsv)
was fixed at `2b8ded33`. Incremental paired medians in ms on the first
117 blocks, measuring the producer for the first row and the consumer
for the other two. Each comparison changes one operation in the same
four-arm binary.

| Operation added | Units | Default | JCC32 | Losses in 8 rounds |
|---|---:|---:|---:|---:|
| Dictionary scan | 4,932,671 B | +1.681 | +0.957 | 5 / 6 |
| Visit and mark | 835,689 visits | +13.738 | +7.049 | 8 / 8 |
| Consult marks and skip interior comparisons | 105,298,785 commit bytes | +4.577 | +3.563 | 5 / 5 |

The isolated dense-store price poorly models constructing sparse
markers at real LONG exits. This implementation touches thread-local
state, tests length, reads the word flag, computes two rounded offsets
and extends and fills a byte mask. Those operations together cost
16.44 / 8.43 local ns per visit against the budget of about **1.36**
i9 ns per visit after the paper dictionary charge, even allowing the
consumer to select between loops for free. These machines differ.
The same-host ablation identifies the marker cost in both builds.
The branch inside the CRC loop itself saved no median time even with
the grants already paid for. A more careful treatment of alignment
would not have saved this design. Do not charge the medians of three
noisy differences as though they were an additive estimate.

Independent safety review also found a scope problem outside these
zero-retry measurements. A fallback to ordinary flat induction could
activate the marker state without entering the split-only guard. That
could leave active marks for a later decode. Keep the original data
and the STOP. Isolate and check the refusal path before archiving.

#### Independent review and refusal check

Independent reviewer instance `aafb9137bbfc1372` reconstructed the
four kernel and worker trees at `2b8ded33`. With Rust 1.99.1 and
overflow checks, 18,784,090 synthetic labels agreed across 160 W1
cases with repeated and empty epochs. R1 agreed on 618,500 filter and
CRC checks. Four targeted mutations failed. Independent compilation
of all three Lean modules found only standard axioms in the key proofs.
These are checks of the diagnostic builds. The reviewer identified
the need to separate W1 feature gates for an isolated port, and the R1
scope leak described above. In particular R1 control still pays the
shared dispatch and the LONG lookup. Its ratio cannot be applied
directly to an unmodified control.

The revised R1 probe requires an active split scope to begin
certification. It clears the scope before the old CAP=127 builder
can run. The new untimed check forced a refusal *after* successful
settlement on every admitted block, then decoded it again without
refusal on the same worker. **233 forced retries, 233 normal finishes,
all 431 outputs and CRCs exact in both layouts**, with no active
marker state after each call. No retiming or reversal of the STOP.
The [timed version](https://github.com/lmmx/mibz2/tree/724592ea3b0d970e4ebe6922ca9eb3ed7e350693/research/composition-probes/carried-facts)
is preserved unchanged.

### C.11 — Freeze W1 transfer before the isolated port

The A1 readback measures the missing #3780 control. [Translate all 24](../../research/composition-probes/carried-facts/results/anchored.tsv)
with [the same planner](../../research/composition-probes/carried-facts/anchor.py)
using 98.6140915 ms default and 99.2949435 ms aligned. This changes no
rank, event count, debit, credit or original decision. No gain from
the A1 treatment is included.

For the physical comparison replace just the combined seal and wire
scope, 17.3692 / 17.4614 core-ms on one copy, at the matched Rust
1.99.1 local kernel ratios. Keep the 0.416 conversion from the planner.
The worker timings determine whether to run, without repricing the
rest of the decoder. [Frozen figures](../../research/composition-probes/carried-facts/results/W1-forecast.json).

| Build | Paper, original | Paper, new control | Kernel transfer ms | Ratio | GB/s |
|---|---:|---:|---:|---:|---:|
| Default | 95.019 | 97.843 | **97.849** | 0.992238 | 8.572 |
| JCC32 | 96.173 | 98.678 | **97.982** | 0.986778 | 8.561 |

The default presumption still misses the 1% gate by 0.224 points.
Hold the bar. W1 concerns a separate handoff from A1. A comparison
on its own is needed to establish whether the narrow gains survive
shared-cache pressure. Run only the reviewed feature, on the exact
split worker, with a 1,200-second budget for this investigation.
Require verified grid, bytes and malformed behaviour. KEEP only
for a paired ratio ≤0.99 default and <1 aligned. Report CPU and peak
memory, including any ticket storage. No adoption from this gate.

### C.12 — Bound the real width queues and exercise recovery

[Opt-in source](https://github.com/lmmx/mibz2/compare/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de...31914c851b187893b5a5c183fd20013fd87c66d1)
on the exact split worker. Keep three reusable vectors of 16-byte
tickets. The largest observed class has 4,157 tickets in one block.
Set a cap of 8,192 per class, or 384 KiB of logical payload per worker
before credit for retired bands. The cap is a new guard on the port.
Default features stay unchanged. A failed flat tape cancels the
ticket mode. An overfull class or late code-width refusal discards
the whole attempt before the chase and retries from SplitRuns.

The new module forbids unsafe code. Test source and destination guards,
repeated fences, 1–257 and 65,537 row widths, all three capacity
limits, every 8–20 bit packing frontier and reuse. Each of four
mutations failed its targeted assertion before the altered result
could reach a walk. The composite Rust 1.99.1 suite passed **323**
with eight ignored. The two separately enabled Wikidata tests
confirmed 932 accepted programs and direct agreement with libbz2
over all 838,800,784 bytes. Every eligible block also passed a forced
capacity refusal and a normal reuse with the same scratch.
All 24 whole-file comparisons, 324 damaged streams including the
11,605,780 bytes delivered before error, and 1,165 targeted damaged
Open members matched the control. No Miri claim on stable 1.99.1.

The scope of the independent review includes the unchanged unsafe
consumer and the exact four-arm grid. Keep the experimental feature
off the production branch. No physical result at this checkpoint.

#### Derive the two conditions on the ticket writer

Strengthen [TicketWire](../../research/lean-bwt/LeanBwt/TicketWire.lean)
after the port. `lt_fence_iff` starts with an ordinary rank count
and the nondecreasing order of one byte's queue. It proves that
membership in a prefix of global ranks is equivalent to a slot
preceding the corresponding saved cursor. `wire_of_counters` now
derives the epoch invariant for every nonempty clip lying between
successive counters. Equal adjacent counters need no special
nonempty-epoch hypothesis. `packed_fields` models both bitwise ORs
in the actual writer. The lane check implies the word stays below
bit 31 and unpacking gives exactly the original code and rank.
The partition and correspondence with the producer's real cursor
snapshots remain the implementation obligations. Build passed
1,863 jobs. All 1,357 LeanBwt declarations checked without `sorryAx`.

### C.13 — Recheck the original shortlist against preserved branches

I overstated the number of new mechanisms in C.5. I found four more
precedents after checking branches and archived overlays, searching
for the underlying facts and reviewing the matching experiments.
The [expanded audit](../../research/composition-probes/carried-facts/sources/precedents.md)
now covers 41,182 distinct text versions. The original list has **13**
with no match found, eight related and three repeats.

| ID | What was already known | What changes this time |
|---|---|---|
| P1 | [#3493](https://github.com/lmmx/mibz2/pull/3493) carried the per-run ordinal. | Different snapshot handling. The proposed saving and the price of generating the ordinal were already measured together. |
| I2 | [Reclaiming flat tape](https://github.com/lmmx/mibz2/blob/cef2f3b053c327bb9092c659e0542940ac9cb4b7/research/composition-probes/swct-reclaim-flat/PROTOCOL.md) extended the left tail in place. | A live alias can retain the old immutable prefix. |
| I3 | [#3495](https://github.com/lmmx/mibz2/pull/3495) issued solved spans from terminal contacts. | Change the order and price the final byte-cut search. |
| R2 | [V4/V6](2026-12-19-hot-loop-chain-settle-crc.md) already reused a CRC prefix at the first hit. | Restart one vector earlier for the seam. |

None changes the top two. The first W1 and R1 diagnostics, their
predictions and the full frozen ranking in C.8 stand as recorded.
The [W1 registration](https://github.com/lmmx/mibz2/pull/3791) at
`34437afd29b4fe785e1f1d16e3c95a9b0098ddad` passed compiled local
validation for both global round ranges. All four child builds returned
the reference identity on 838,800,784 bytes. [Independent review](https://github.com/lmmx/mibz2/pull/3791#pullrequestreview-6428034072)
checked 15,310,797 ranks in the standalone test and 6,215,736 labelled
edges in integration, exercised capacity, packing and tape refusal,
and rejected 30 invalid readbacks. FIT TO RUN for comparative
development only. CI still pending. No workstation charge yet.

### C.14 — Replace five previously explored operations on paper

[Pre-count specification](../../research/composition-probes/carried-facts/extension/README.md).
P4 captures sparse safe bounds on thick runs. I4 changes the tape
encoding to test two lengths with one bound. W4 certifies an entire
bucket from its endpoints and count. V5 seeds the first singleton in
each anchor window during wiring. R4 leaves a short, already committed
CRC suffix in output until the following call. These cover the
five predecessors identified in C.5 and C.13. Keep the original
ranking and rank all 29. No change to the two-trial limit.

### C.15 — Check the five additional counts

[Historical audit](../../research/composition-probes/carried-facts/sources/precedents.md#replacements-after-searching-the-preserved-branches)
on the same 41,182 versions. I found no earlier joint operation for
P4, I4, W4 or R4. V5 overlaps #1057 enough to exclude it. The
focused 24 have **17 without a match** and seven related. Across all
29 there are also two more related and three repeats. A search cannot
exclude a different vocabulary, deleted branch or undocumented trial.

Rust 1.99.1 and [Lean](../../research/lean-bwt/LeanBwt/AdditionalFacts.lean)
agreed on 5,965 traces including 489 from small members, **567,382**
integer fields. Lean built all 1,865 jobs. No dependency on sorryAx
in 1,388 project declarations. The six-event input digest was
`f78cf657365e02b4762526177478cc01c5aa22d67c929c0c35e10e6cdba57c1f`.
A reused column name conflated I2 tape bytes and R4 remainder bytes.
After splitting the names and adding a uniqueness check, a fresh run
matched all previous fields on all 431 blocks. All CRCs passed, all
209,700,196 bytes agreed with Python bz2 and 233 used Open.

| ID | Count on one file | What that permits before charging the producer |
|---|---|---|
| P4 | 755,015 thick captures, 729,395 usable, 506 jumps | Dispatches drop from 62,521 to 31,659, slow records from 46,056 to 29,178. Seven inserted primaries retain the original loop. |
| I4 | 1,647,746 first and 1,419,036 second length tests | One combined condition accepts 1,361,125 pairs. The 286,621 other pairs still need the general path. |
| W4 | 606 ramps in 20,024 queues | 609 of 14,386,594 records, 2,235 of 26,567,581 rows. |
| V5 | 107,501 singleton writes, 17,561 anchors claimed | 4,574 non-primary windows still need old seeds. No block filled all 95. |
| R4 | 11,147 pairs, 9,494 first tails, 8,404 eligible pairs | 4,223 extra complete vectors. Price every remaining table length, including exact multiples of 64. |

[Reproduction and block ledger](../../research/composition-probes/carried-facts/extension/README.md).
The only new timing fixture uses synthetic bytes for the existing portable table routine.

### C.16 — Rank the full set and the 24 less explored designs

I kept the first 24 prices frozen and re-ran the planner on all 29
with a matched control. The measured worker stack alone was **101.13
ms**. With split-flatq the actual #3780 arm took **98.6141 / 99.2949
ms**. This replaces the conditional baseline in C.8 without using any
experimental gain. The [script](../../research/composition-probes/carried-facts/extension/ledger.py)
verifies all earlier operation terms, wall deltas and translated
predictions. The revised ranking still picks W1 and R1. The five
additions are paper tests, counted after those two trials. No further
decoder was built.

For R4 I measured the original sliced update for every length 1–64 on
CPU 2, using synthetic bytes and Rust 1.99.1. The median price for
seven bytes was 27.14 ns locally versus 5.55 ns for eight, where the
table path changes. Both eleven-round builds agreed on all 64 digests.
Use the same L1 exchange rate as C.7. The 16,808 old updates cost
0.158 core-ms. Keeping one new tail per successful pair, the extra
vectors and decisions leaves 0.017 ms wall to win. Even eliminating
all affected work would buy only 0.066 ms.

The first position is rank among all 29. The second is rank within
the focused 24. A dash retains a historical control for comparison.
“New” means no matching producer and consumer found in the audited
material. Free Δ is the modeled wall saving with a free replacement.
The next column prices work actually removed and added in single-file
core-ms. Both predicted walls use **10t_par_fused**, Wikidata ×4 in
ms. Each STOP is the paper gate from C.8. The diagnostic decisions
are recorded separately. See the [named charges and credits](../../research/composition-probes/carried-facts/extension/results/ledger.json).

![Default wall savings for 29 designs. The 0.771 ms gain for W1 and 0.697 ms for R1 are the largest paid estimates. Both fall short of 0.986 ms.](../../research/composition-probes/carried-facts/extension/results/savings.svg)

The open circle is the free ceiling. The solid dot includes producer,
consumer and guard costs, with the paid eligibility assumptions.
A line crossing zero means the proposed replacement costs more than
the work it displaces. For example V1 moves from 8.907 ms of possible
saving to a 3.901 ms loss.

| All / 24 | Design | History | Count ×1 | Free Δ ms | Removed / added core-ms | Default ms | JCC32 ms | Paper decision and reason |
|---:|---|---|---:|---:|---:|---:|---:|---|
| 1 / 1 | **W1** Width queues | New | 842,369 slices | 2.2258 | 5.3504 / 3.4972 | 97.8432 | 98.6782 | STOP · Variable exits still cost 2.07 core-ms. First diagnostic. |
| 2 / 2 | **R1** Clean interiors | Related | 1,658,882 groups | 4.1958 | 3.6310 / 1.9560 | 97.9173 | 98.5804 | STOP · Tickets and seams consume the saving. Second diagnostic. |
| 3 / — | **I1** Tagged bottom | Repeat | 271,490 splits | 1.1804 | 1.7824 / 0.3121 | 98.0024 | 98.7256 | STOP · #3472 already did this. The two-ended walk costs only 1.98 ns per node. |
| 4 / — | **R2** CRC prefix | Repeat | 11,825,152 bytes | 0.4673 | 1.1234 / 0.0187 | 98.1545 | 98.8354 | STOP · The 11.83 MB of reusable prefix is worth under 0.47 ms even free. |
| 5 / 3 | **W2** Bottom-ordered stores | Related | 842,369 slices | 2.2258 | 5.3504 / 4.3647 | 98.2040 | 99.0478 | STOP · 3,478,547 padded rows, ordinal stores and reordering leave 0.42%. |
| 6 / 4 | **S2** Guarded rounding | New | 2,987,967 moves saved | 2.0475 | 4.9218 / 4.8794 | 98.5965 | 99.1094 | STOP · The matched 0.127 ns gain per PB6 call barely covers the guard. |
| 7 / 5 | **R4** Table tail carry | New | 8,404 pairs | 0.0657 | 0.1579 / 0.1171 | 98.5971 | 99.2744 | STOP · 4,223 extra vectors and 8,404 table updates remain after combining clean tails. |
| 8 / 6 | **R3** Deferred reduction | New | 16,760 seams | 0.0271 | 0.0652 / 0.0503 | 98.6079 | 99.2887 | STOP · 16,760 adjacent clean calls have little reduction work to share. |
| 9 / 7 | **H4** Last root reuse | New | 0 matches | 0.0000 | 0.0000 / 0.0003 | 98.6142 | 99.2951 | STOP · Zero full signatures match at either stride. |
| 10 / 8 | **V5** Singleton windows | Related | 17,561 seeds | 0.0340 | 0.0231 / 0.0931 | 98.6432 | 99.3241 | STOP · 107,501 probes plus recovery. Overwriting every saved anchor from L3 would cost under 0.04 ms. |
| 11 / 9 | **V3** Unit translation | Related | 3 pairs | <0.0001 | 0.0000 / 0.0847 | 98.6493 | 99.3302 | STOP · Only three pairs before anchors. The exact ceiling is 0.000002 ms. |
| 12 / 10 | **I4** Biased splice tape | New | 3,066,782 tests | 0.2609 | 0.6272 / 0.7187 | 98.6522 | 99.3330 | STOP · One OR replaces the first comparison. New length arithmetic and seal decoding eat the second. |
| 13 / — | **I2** Shared left extent | Related | 21,092 joins | 0.1211 | 0.0145 / 0.2527 | 98.7132 | 99.3940 | STOP · Only 2,331 tape tails, plus 18,761 adjacencies even counting all of both. |
| 14 / 11 | **M2** Four swaps | New | 36,819 packets | 0.1433 | 0.3113 / 0.8168 | 98.8244 | 99.5106 | STOP · Even deleting four whole moves per packet buys only 0.14 ms. |
| 15 / 12 | **P4** Thick checkpoints | New | 47,740 tests saved | 0.0725 | 0.0098 / 0.6070 | 98.8625 | 99.5434 | STOP · 755,015 captures buy 506 jumps. Even a miss per avoided test buys under 0.08 ms. |
| 16 / 13 | **H3** Signed literals | New | 390,056 words | 0.1327 | 0.0798 / 0.7742 | 98.9030 | 99.5838 | STOP · The four removed logical operations per word cannot fund per-literal rebasing. |
| 17 / 14 | **M1** Thin bitmap interior | New | 8,223,784 moves | 0.6996 | 0.4204 / 1.2691 | 98.9671 | 99.6531 | STOP · The saved branch is usually predictable. The mask costs 1.75 ns per tested word. |
| 18 / 15 | **V4** ASCII pairs | Related | 9,602,844 pairs | 4.1546 | 9.9870 / 11.2542 | 99.1413 | 99.4602 | STOP · 0.632 ns per pair attempted plus stores and tag tests exceeds saved short copies. |
| 19 / 16 | **V2** Epoch colouring | New | -6,148 misses saved | 0.0000 | 0.0000 / 2.3975 | 99.6115 | 100.2923 | STOP · 6,148 additional model misses before reindexing and 6,167 cuts. |
| 20 / 17 | **S1** LONG bit | Related | 1,708,133 LONGs | 0.7276 | 0.0000 / 3.2132 | 99.9508 | 98.8605 | STOP · Default dispatch slowed. Aligned improves but cannot remove the short width loads. |
| 21 / 18 | **H2** Certified near pair | Related | 1,710,112 pairs | 3.3277 | 3.9996 / 7.2798 | 99.9786 | 100.6630 | STOP · One lost prediction per tag costs 3.65 ns against one avoided 2.34 ns move. |
| 22 / — | **I3** Double contact | Related | 816,102 contacts | 3.8295 | 4.8068 / 8.1076 | 99.9872 | 100.7103 | STOP · Ordinal recovery and byte search cost more than two saved terminal walks. |
| 23 / 19 | **P2** Singleton tape | New | 10,851,747 units | 3.9230 | 9.4302 / 12.9255 | 100.0681 | 101.1697 | STOP · 0.444 ns of exception processing per thin record consumes the scalar-store saving. |
| 24 / 20 | **H1** Crossover roots | New | 188,665 seams | 0.3356 | 0.5378 / 4.7835 | 100.3803 | 101.5642 | STOP · 6,688 new roots cost more than the last three symbols at every boundary. |
| 25 / 21 | **W4** Implicit byte ramps | New | 2,235 rows | 0.0003 | 0.0007 / 4.4618 | 100.4699 | 101.1507 | STOP · 609 records qualify. Endpoint tracking still touches all 14.39M records. |
| 26 / — | **P1** Producer rank | Repeat | 13,975,125 records | 2.0512 | 4.9307 / 9.8981 | 100.6805 | 101.5442 | STOP · Both the extra write and base-plus-offset calculation lost in both builds. |
| 27 / 22 | **S3** Page output bound | New | 115,382 pages | 0.2896 | 0.6962 / 6.6798 | 101.1033 | 102.7604 | STOP · 26.57M shadow lookups to replace checks at 1.70M PB6 calls. |
| 28 / 23 | **V1** Successor mailbox | New | 5,664,501 crossings | 8.9073 | 2.5049 / 11.8812 | 102.5146 | 103.9425 | STOP · The cold-to-L1 ceiling collapses at the actual mean hop price. Every high row probes. |
| 29 / 24 | **P3** Bucket carries | New | 2,147,965 carries | 4.2258 | 0.3188 / 14.2890 | 104.4257 | 105.0935 | STOP · 2,688,990 wire slices replace 842,369. The additional cuts dominate. |

Among the five additions, I4 has the highest ceiling but the extra
address and length adjustments alone erase the saving. The exact
ramp certificate W4 touches 23,623 thin records per eligible record.
V5 still has to recover anchor IDs and pay for every probe. P4's upper
bound grants a misprediction on every eliminated test. Even at that
price the capture budget is only 0.231 ns per thick strip before
unpacking. None of these can clear 1% under the stated assumptions.

[Width-queue registration](https://github.com/lmmx/mibz2/pull/3791)
passed recipe validation at the reviewed head. Merged as
`4e1e2ec49645f03caed2fa40fa0208022902183a`. No prior queue
row, activation tag or receipt for this recipe in the admission check.

### C.17 — Activate the exact width-queue comparison

The B5 and readback review [6428034072](https://github.com/lmmx/mibz2/pull/3791#pullrequestreview-6428034072)
and [recipe check](https://github.com/lmmx/mibz2/actions/runs/50575264331/job/156056111524)
cover the same registration. No earlier signal, receipt or queue
entry for this recipe. [Queue #3792](https://github.com/lmmx/mibz2/pull/3792)
appended just the one 20-minute row after the existing entries.
[Run signal](https://github.com/lmmx/mibz2/actions/runs/50578255538)
set `ready/bench-width-queue-i9` at
`34437afd29b4fe785e1f1d16e3c95a9b0098ddad`. Receipt tag object
`180b4473530df9052524c8206ab4cb2d46d3a34e` peeled to the same
commit. Confirmed again on master `cfc6a8af1` and released queue
ownership. Only the complete preregistered result can answer W1.

Recorded the [W1 handoff](../../frontier/atlas/products/2026-12-20-carried-facts.md#w1-width-queues)
and [R1 annotation](../../frontier/atlas/products/2026-12-20-carried-facts.md#r1-interior-certificates)
with separate online constructor and consumer clocks. Neither gives a
price for a different, prebuilt product. The scripts keep all arm
medians, paired medians, totals and order splits.

### C.18 — Width queues on the i9

**STOP W1.** [Registration #3791](https://github.com/lmmx/mibz2/pull/3791)
compares the full decoder at ten threads on the i9-10900K, Wikidata
×4 and Rust 1.99.1. It required a default median paired wall ratio
≤0.99 and an aligned ratio <1. Neither passed. The aligned trial has
a slightly lower standalone median. Its paired median is just above
one. No attempt to distinguish such a small difference from noise.

| Layout | Control → W1 ms | Control → W1 GB/s | Median ratio | Wins | Sum ratio | CPU ms | CPU ratio | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Default | 98.310 → 98.539 | 8.532 → 8.512 | 1.002927 | 6/16 | 1.023344 | 960 → 960 | 1.005208 | 120,560 → 124,096 |
| JCC32 | 98.900 → 98.804 | 8.481 → 8.490 | 1.000015 | 8/16 | 0.999072 | 970 → 960 | 0.994845 | 120,736 → 121,376 |

Default missed 0.992238 by **+1.069 points**, JCC32 missed 0.986778
by **+1.324**. On default the difference from the 97.849 ms absolute
forecast is −0.302 ms from the changed control, +1.051 from the
paired miss and −0.059 from switching back to an arm median.
The corresponding changes from 97.982 ms aligned are −0.390, +1.309
and −0.098. The [time decomposition](../../research/composition-probes/carried-facts/results/W1-splits.json)
checks the identity on unrounded values. This run measured no stage
counters. It cannot show whether issue, later locality or another
effect offset the diagnostic gain.

| Layout | Batches 1 / 2 | W1 first / control first | Range of medians omitting one round at a time |
|---|---:|---:|---:|
| Default | 1.00753 / 1.00117 | 1.00293 / 1.00384 | 1.00269–1.00316 |
| JCC32 | 0.99749 / 1.00148 | 1.00387 / 0.99786 | 0.99915–1.00088 |

The default sum is particularly sensitive to rounds 5 and 10,
numbered from zero. They account for 32.943 ms of the 37.172 ms
extra time. Each put the trial fourth. Every arm ran fourth four
times. The actual decision retains every round. Both orders and
both batches missed in the default build. Even after omitting any
one pair for sensitivity the default still loses. See the
[32 paired observations](../../research/composition-probes/carried-facts/results/W1-pairs.tsv)
and [unmodified registered score](../../research/composition-probes/carried-facts/results/W1-i9.json).

Receipt `bench-width-queue-i9/20261220T040318Z-34437afd29b4`,
[ended successfully](https://github.com/lmmx/mibz2/blob/277359cff2431a98992a9eff121b3756eeee315e/receipts/bench-width-queue-i9/20261220T040318Z-34437afd29b4/ended.json).
Both SHA-256 checks passed. The verifier accepted the two-batch grid
and all 64 identities on 838,800,784 output bytes. Charged 184.700
and 100.898 seconds, **285.599 of 1,200 seconds** in total. The
[final bundle](https://github.com/lmmx/mibz2/blob/a23046813fb8c4c80cf264d724e32cf6c2794c02/bench-width-queue-i9/20261220T040318Z-34437afd29b4-batch-0001.tar.gz)
digest is `5e0945e536383f5fc0c634dcb4e33358668561d91e8eb97cc800b8c9c9f2a9f0`.
[Scoped decision](https://github.com/lmmx/mibz2/pull/3793).
The faster A1 result, 94.494 ms at 8.877 GB/s, remains a separate
experimental arm. No evidence here for adding W1 to it.

### C.19 — How much could cheaper producers recover?

Freeze a [sensitivity check](../../research/composition-probes/carried-facts/margins/README.md)
of W1 and R1. Keep both decisions fixed. Give W1 free ticket issue
and separately free loop exits. Show how much of its observed
transfer residual would have to move. For R1 independently check
the useful vector count against Lean and the actual mask lookups
before pricing free markers with and without the dictionary scan.
No new decoder or physical run. These are post-measurement bounds,
not a second round of selection on the held-out blocks.

#### W1 needs a gain beyond ticket issue

Apply the registered paired default ratio to the control median.
This gives 98.598 ms and a target of 97.327 ms. To recover 1.271 ms
wall takes 3.055 core-ms per file, or **3.63 ns per clipped interval**.
The complete estimated charge for producing and reading the tickets is
only 1.60 ns each. The [sensitivity calculation](../../research/composition-probes/carried-facts/margins/residuals.json)
uses the same 842,369 intervals and planner. For each deletion hold
the rest of the measured change fixed. These are conditional ratios.

| Terms made free | Default | JCC32 |
|---|---:|---:|
| Only the three-way issue | 0.99867 | 0.99520 |
| Issue, epoch, packing and reload | 0.99723 | 0.99377 |
| Only the large width loop exits | 0.99418 | 0.99030 |
| Both complete deletions | 0.98849 | 0.98406 |
| Both, then pay one sequential store per interval | 0.99021 | 0.98568 |
| Both, then pay one sequential store per rounded group | 0.99616 | 0.99129 |

Free production and reads leave 0.711 ms to recover on default.
That is 67.2% of the unexplained 1.059 ms between the actual paired
change and the C.16 **paper** estimate. C.18 used a different forecast
for transfer. Deleting both terms together leaves only **0.425 ns per
interval** for their replacement. The ordinary 16-byte sequential
issue unit costs 0.483 ns. A store for each of the 3,755,766 rounded
groups costs even more. The 0.020 ms shortfall in the penultimate
row is small relative to model error. The strong assumption in that
row is deleting all variable exits, all reads and all packing together.
A smaller ticket alone has no demonstrated path through the default
gate. This does not identify the source of the i9 loss.

#### R1 needs a cheaper signal than a visit marker

The new [Lean check](../../research/lean-bwt/LeanBwt/CertifiedInterior.lean)
uses the first unmasked four-byte run to decide which filter groups
are reached. The scalar reference enumerates both seams and checks
each window independently. Rust 1.99.1 and Lean agreed on all 22,976
fields in 21,298 events. On 17 small members the real loop issued
3,535 grants and used 2,275 in each build. The [untimed census](../../research/composition-probes/carried-facts/margins/coverage.tsv)
reproduces the original totals with the scope fix, the same graphs,
all 209,700,196 bytes and every block CRC. No refit.

| Panel | LONG visits | Ideal groups | Aligned grants | Used by filter | Used / ideal |
|---|---:|---:|---:|---:|---:|
| First 117 | 835,689 | 857,054 | 697,515 | 635,357 | 74.13% |
| Last 116 | 872,444 | 801,828 | 636,731 | 587,008 | 73.21% |
| All 233 | 1,708,133 | 1,658,882 | 1,334,246 | 1,222,365 | 73.69% |

Both layouts agreed on every grant and the reached body count of
each of 22,355 vector calls. The loop reached 2,932,834 body groups.
All Open blocks used at least one grant and lost at least one.
Skipping the comparisons on 78,231,360 bytes, with CRC still owed,
buys 2.676 core-ms at the modeled 0.0342 ns per byte. The dictionary
scan costs 0.350 core-ms. Even free marker creation and lookup then
forecast 97.647 ms on default, just outside 97.628 ms. Deleting
the scan too leaves **0.179 ns per visit** to clear 1%. Compare
with 0.483 ns for even the sequential ticket and the measured 16.44
local ns for marker production. The close paper difference alone
would be weak evidence. The held-out losses in C.10 settle this
implementation. There was no R1 i9 treatment.

A further small-input stress test exposed a limitation of the
*observer*. It expects every split graph to reach the direct pages.
A valid 82,573-byte member with 17,718 retained rows needed 85,504
bytes for the pages. The worker correctly took its fallback and
verified the CRC. The observer refused that trace. A [separate
capacity check](../../research/composition-probes/carried-facts/margins/refusal.rs)
alternated six short members and six successful tours, reusing each
arm's storage. Both layouts agreed on the graph, bytes and CRC in
every case. There was no marker activity on a refused tour. This
is separate from the 233 forced late retries in C.10.

#### What the ranking leaves open

The 10 GB/s target for 838,800,784 bytes is **83.8800784 ms**.
The remaining default-build gaps are 17.250 ms on #3772, 14.734
ms on the measured split control in #3786 and **10.614 ms on A1**.
At the current planner conversion the last figure corresponds to
25.514 core-ms per file. Spread over 26,567,581 retained rows that
is 0.960 ns per row. This is a unit conversion, with no assumption
about which stage should save the time.

For scale, the eight positive paid forecasts among all 29 add up to
2.990 ms on the split worker. The focused 24 account for 1.919 ms.
The four positive ones among the 17 with no match found account for
0.812 ms. These sums double count work, notably W1 and W2. No gain
is transferred to A1. Even the largest individual free ceiling, V1
at 8.907 ms, required cold crossings to turn into L1 hits. Charging
the probes and using the mean hop price reversed the sign. A larger
gain needs to change several costs together. A promising search
criterion is to eliminate a whole stream from an existing traversal
while preserving the consumer's exact order. The successful retained
ranks did that for position reconstruction. Adding an object on each
visit or clip left too little room in these trials.

The [source index](../../research/composition-probes/carried-facts/sources/precedents.md#from-each-obstruction-to-a-new-pairing)
ties each of the 25 groups of earlier limits to a pairing with no
matching precedent found. Its check covers every historical register
line once and every one of the 17 operations at least once. This is
a map of prompts and tests. A search can miss a precedent.

### C.20 — Reproduction from a fresh checkout

At `7f8e9f97fee22da19f19c46494af6ce005bbcb27` a clean checkout rebuilt
the Lean library and regenerated the three count tables without a byte
changing. Rust 1.99.1 and the Lean functions agreed on 646,177 integer
fields across 33,640 events in the three small checks. The full build
covered 1,395 project declarations without a dependency on `sorryAx`.
The original training inputs reproduced the unit prices, both sets of
forecasts, the extra wiring scenarios, both local scores and the final
coverage calculations. No clock was sampled again for a decision.

The [replay command](../../research/composition-probes/carried-facts/README.md#replay-from-the-saved-counts-and-timing-samples)
also checks both archive digests per experiment, agreement of the
first batch with its copy in the final archive and the exact registered
scorers. Across 128 physical observations the within-build medians
reproduced the two original decisions. Omitting one default pair at
a time for sensitivity gives 0.962870–0.962888 for A1 and
1.002692–1.003161 for W1. All observations remain in each decision.
No production or release setting changed.
