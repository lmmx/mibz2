# Fewer copied codes, almost the same decode work

**31 December 2026 · ordinary parallel Read · stop at the independent screen**

On the published [0.5.42](https://github.com/lmmx/mibz2/tree/139e39d32f452fc86df4fcc0b93f2b9b2301da32)
reader we could eliminate almost the entire late copy of the tour's
codes. Keeping the permutation in the future destination also cut VM
peak RSS by **4.5% / 4.3%** (default / branch-aligned). In the paid rank
stage this removed only **0.073% / 0.223%** of simulated instructions.
T10 ordinary Read used 5.3% more CPU in the default build and 6.8% less
in the aligned build. Neither schedule earned a physical comparison.
The 8.00 GB/s target remains open. All implementation changes live in
this research directory and apply only to disposable release exports.

- [Frozen scope](REGISTER.md), [Q forecast](Q-PLAN.md) and
  [Overlay forecast](OVERLAY-PLAN.md)
- [Paired results and decision](TRIALS.md), [safety and recovery](CONTRACT.md)
  and [replication](REPRODUCE.md)
- [StreamPool interface and qualification review](QUALIFICATION.md)
  and [findings shared on #4199](https://github.com/lmmx/mibz2/pull/4199#issuecomment-8261005727)
- [Offline audit](audit.py) of the checked-in [evidence](results/)

## How much useful work has to go?

The physical objective is 209,700,196 decoded bytes in 26.2125245 ms.
Use unrestricted T10 on the i9-10900K, `BzReader::parallel` drained by
`std::io::Read`. The primary clock includes the caller and reader drop.
The first StreamPool attempt is a frozen **LOSS**, including pattern
+8.7% and text EOF +1.51 ms. It is useful for pricing the shortfall.
It supplies no result for the revised pool.

| Physical T10, default, all 20 CPUs allowed | Wall ms | EOF ms | CPU ms | CPU/wall¹ | Peak RSS MiB |
|---|---:|---:|---:|---:|---:|
| Wikidata ×1 stock | 39.20 | 38.196 | 237.05 | 6.06 | 35.78 |
| Wikidata ×1 first pool | 35.35 | 35.093 | 258.70 | 7.38 | 43.44 |
| text stock | 16.00 | 13.078 | 56.35 | 3.54 | 56.62 |
| text first pool | 15.00 | 14.589 | 74.70 | 4.98 | 60.25 |

¹ Medians of 128 individual samples per cell, including the median of
the individual CPU/wall ratios. [All arm summaries](results/physical.tsv).
[Receipt extraction](receipts.py) checks four archive digests and
every batch digest in the final #4199 archive on
[evidence at cb773e762](https://github.com/lmmx/mibz2/tree/cb773e76297ebe296165fe60d101d5a516e84433).
All 4,608 samples are accounted for. The original control at 15d3d5821
has identical library and `ab` source to the tag, with version fields
still reading 0.5.41. The independent builds here use the tag itself.

At 258.70 CPU ms, the target needs 9.87 busy CPU equivalents on average,
including startup and drain. With effective parallelism 9.0, the work
budget is 235.9 CPU ms, a 22.8 ms cut. At 8.5 it needs a 35.9 ms cut.
At 7.32 (the ratio of the two medians) it needs about 67 ms. These
are scenarios, not forecasts of the repair. On the separate CPUs 0–9
release scaling receipt, subtracting file read **within each row**
gives 34.075 ms to EOF for in-memory Read and 29.786 ms for lent output.
Even that latter observation is 3.57 ms over target before drop. A
different source, affinity and reader make this a diagnostic only.

## Where T10 spends CPU

The [0.5.42 recalibration plan](../../cost-map/recalibration/plan.json)
uses **lent** delivery for both profiles below. These are physical ×4
samples. Divide CPU service by four to price the work of one copy.
Do not quarter wall latency or ascribe a stage split to the pool.
[Full breakdown](results/stages.tsv) includes sampled intervals, kernel
service, IPC and speculation counters.

| Stage | Stream CPU ms/×1 | In-memory CPU ms/×1 | Stream signature |
|---|---:|---:|---|
| Huffman / scan | 33.26 | 35.05 | 2.02 IPC, serial scanner on stream |
| Rank front | 43.40 | 42.94 | 2.93 IPC, 1.44 M branch misses |
| Induction | 31.08 | 32.98 | 32.9% bad speculation |
| Wire | 15.66 | 21.54 | 29.5% bad speculation |
| Link chase / walk | 34.15 | 35.88 | 57.6% backend bound, 1.50 IPC |
| Spell | 33.40 | 41.71 | 32.2% bad speculation, 2.37 M branch misses |
| CRC | 11.61 | 11.88 | 2.84 IPC |
| All, including residual work | 214.07 | 246.53 | Different orchestration and clocks |

At 4.90 GHz the stream ×4 profile took 137.89 ms. One scanner was
busy for 135.56 ms, seven workers for 101.97 ms each and the consumer
for 16.65 ms. At 5.18 GHz the memory profile took 104.15 ms with nine
workers at 98.94 ms each and a sampled consumer near full occupancy.
These role estimates come from separate sampling. Cutting a worker
stage can disappear under the scanner. Conversely, adding workers can
raise per-block wire and spell service. The ~15 ms combined increase
on those two stages is a sensitivity to the whole regime. It cannot be
assigned to capacity alone.

Use the [corrected cost map](../../cost-map/plan.py) by grouping deltas
at top-level stages first. Its 0.8359 factor is for positive wall savings
on qualifying multi-stage changes in its two calibrated parallel modes,
including cross-stage trades. The plans show it only as a sensitivity.
There is no fitted price for the pending pool. Leave individual losses
and one-stage effects alone. Do not convert store widths directly to
memory time or sum mutually overlapping optimistic savings.

## What is still being materialised?

The [release census](results/blocks.tsv) covers every public-reader
block. Wikidata has 232 successful rank blocks, one other Open block,
150 small run blocks and 48 columns. The rank route yields 208,791,323
of 209,700,196 bytes. Let `n` be the raw length before RLE1 and `m`
the retained row count. Quantities below are for the 232 unless noted.

| Object or operation | Charge over ×1 | Consequence |
|---|---:|---|
| Compact symbols and two bitmaps | 24,771,322 + 6,202,176 B | The queue front already bypasses ordinary run records. |
| Thin runs | 14,207,190, of which 10,686,656 singletons | 8,962 extra vector stores across chunk boundaries |
| Low ranks | 52,736,784 B live, 454,916,864 B of vector stores | 54,489,472 B line union at aligned bases in 82,036,736 B occupied chunks |
| Thick strips | 754,453 × 12 B | 9,053,436 B copied into the arena, retained for retry |
| Bands | 826,786, including 240,685 of length ≤4 | Induction chooses destinations after the rank front. |
| Wired links | 26,368,392 × 4 B | One destination rank and one dictionary label per retained row |
| Page tape | 114,547 × 512 B, 52,736,784 B live | 8,047,264 late codes moved once more on stock |
| Short spelling | 394,707,360 B issued for 39,035,523 B raw | A 16-byte store envelope must remain writable. |
| LONG spelling | 1,699,182 visits, 169,762,139 B raw | Most output bytes still have to be copied from the dictionary. |

The queue stores low 16 bits in byte order with **285** changes of
high-rank epoch across blocks. The wire consumes the ordered queues
and scatters full links to band destinations. Replaying this equation
checks every reconstructed link in the selected blocks. Writing each
final link at the front would need a destination the front does not
yet know. Recreating ranks at wire time instead needs a second ordered
enumeration or an index with its own work and footprint. A second
rank front at 43.4 core-ms would cost more than the entire wire at
15.7. Even deleting all strip copies at a 32 B/cycle local copy rate
prices just 0.058 core-ms of payload at 4.90 GHz, before considering
where retry gets its inputs.

A one-rank store special case would add 14.21 M decisions to save
little distinct line space. In the best case even one full issue slot
saved on every singleton gives 2.18 core-ms, with 3.52 M minority
outcomes for a constant prediction. Narrowing a store can save zero
issue slots. Similarly, shrinking short overstores does not remove
the dependence on the code or advance the next destination. These
were rejected on paper.

For all **233** Open blocks, [the width ledger](results/widths.tsv)
counts **1,708,133** LONG visits, including the 341 missed by the
[historical counter](../../../docs/journal/2026-12-29-count-calibration/README.md).
The release **settled** policy evacuates **8,143,013** codes including
95,749 on the non-rank block. The plain policy gives 8,143,545.
Every page and settled count joins to the [prior ledger](../../../docs/journal/2026-12-29-evacuation-census/blocks.tsv).
The [switch contract](../../../docs/journal/2026-12-29-evacuation-contract/README.md)
requires both the decision point and the post-settlement cursor. A
page-only estimate or a raw cursor changes the answer.

## What competes for cache?

The [earlier fresh-output projection](../../v0541-10gbs/FORECASTS.md)
identified a 2,221.8 KiB footprint against a nominal 2 MiB per-core share.
Its output ownership and first touches differ here. Keep C4 untouched.
For streaming, use a per-block inventory of compact symbols, bitmaps,
strips, touched queue lines, transient tape, the larger of active arena
and wired table, bands, dictionary and guarded output. The original
pages are already in output. [Object counts](results/objects.tsv) give
1,922,247 B at the median. **41 of 232** exceed 2 MiB. Ten times the
mean is **18.98 MiB**, the ten largest sum to **25.41 MiB**. Links alone
average 444 KiB per worker, larger than the i9's 256 KiB private L2.
The shared LLC is 20 MiB. This inventory spans phases and omits queue
backlog, stacks, code, scanner and caller. It measures neither simultaneous
live bytes nor process RSS.

Using the [CFAR-style projectors](../../projectors/README.md) on a
[partial replay](replay.rs), choose the midpoint of each decile by `m`.
Ten actual blocks total 18.92 MiB by that inventory. For each use real
queue writes, strips, band and link values, 96 anchors, lane order,
page fragments and the measured settled switch ordinal. Reuse private
addresses on pass two. The traces model logical spans for construction,
LONG copies and CRC, with aligned regions, a raw spelling cursor and
no settlement shifts. They omit consumers, prefetch in the default
case, stack traffic, instruction fetch and real buffer rotation. This
is a capacity and traffic test. It cannot reproduce hardware latency.

| Projected lines per group | Stock | Q | Overlay |
|---|---:|---:|---:|
| Shared warm fills | 102,334 | 127,814 | 62,174 |
| Shared warm dirty evictions | 102,265 | 127,756 | 62,062 |
| Of fills, demand loads missing L3 | 748 | 866 | 337 |
| Spell fills | 46,869 | 71,160 | 21,393 |
| Chase demand loads missing L2 | 417,189 | 415,326 | 409,813 |
| Equal-share warm fills + writebacks | 213,412 | 266,531 | 140,682 |
| Cold fills + writebacks | 335,633 | 351,854 | 295,308 |

[Stock and Q](results/cache.tsv) and [Overlay](results/overlay-cache.tsv)
stage rows include cold, shared, partition, stagger and prefetch cases.
Q fills gaps in a sparse queue and leaves the output tail cold. Overlay
saves 80,363 warm transfers, but of 40,160 fewer fills only **411**
are demand loads. Even the main chase still has 409,813 L2 load misses.
The [i9 curve](../../distillate/results/i9-l3-curve.tsv) prices a busy
ten-core LLC hit at 29.55 ns and a memory load at 89.27 ns. Charging
all 7,376 avoided chase L2 misses as fully exposed L3 hits plus 45
avoided L3 misses at the incremental cost gives ~0.221 core-ms per
group, ~0.51 ms for 23 groups at ideal ten-way service. This deliberately
generous sensitivity ignores hits replacing misses and parallel loads.
It overlaps the transfer estimate in the forecast.

## Dependency span and the breadth guard

[Anchor-to-anchor reconstruction](span.rs) verified complete coverage,
including page counts. Of 33,652,608 rank chase lane steps issued,
26,368,392 carry a code. Rounding the last quantum of each path costs
347,416. The other **6,936,800** are idle lanes while the last paths
drain. After a sentinel these can repeatedly hit the same line. A
proportional 21.65% cut of 34.15 core-ms is only 7.39 core-ms, even
before allowing for those cheap loads. Repacking alone cannot remove
the long dependent paths. Both paid changes retain every such path.
[Span rows](results/span.tsv) give the longest and the load balance
floor `max(longest, ceil(m/lanes))` per block.

**Text** takes a different route on all eight blocks. Its 2,632,079
symbols produce 1,475,719 run records then a 6,635,267-entry LF table
(25.31 MiB in aggregate) before RLE1 yields 7,937,675 bytes. Even
eight tables exceed the entire LLC. The release D simulated entries
cost 33.19 M instructions for fill, 70.53 M for the segmented walk and
41.83 M for RLE1. The [separate T2 elapsed diagnostics](results/diagnostics.tsv)
give 9.86 ms for records, 13.77 for fill, 43.91 for segments and 15.12
for RLE1. These are medians of summed worker intervals in an instrumented
VM build. The 60.95 ms inverse timer contains fill and segments.

The 32-lane text walk has 512 starts per observed block, a longest
path of 12,997 and a summed service floor of 207,357 steps. Replaying
the actual LF links gives 5,545,966 L2 and 1,172,675 L3 demand misses
over 6,635,267 loads. Repeating the first two tables in private spaces
to stress ten contenders raises L3 misses to 2,493,778 of 8,435,233.
Only the eight-block case represents the real input. The replay models
raw assembly without RLE expansion and uses no rank tour. A rank-only
gain cannot buy back text stalls.

## Where the apparent saving went

The [two continuations](CONTRACT.md) removed precisely the forecast
8,047,264 and 7,788,330 suffix relocations. On the latter, nominal arena
extent fell by 38,979,108 B across the call. This sum does not describe
resident memory. [Callgrind](results/callgrind.tsv) separates the 232
inclusive `run_ranks` calls from `front` and from exclusive function
groups. The changes below are relative to the matching release build.

| Rank consumer | Instructions | Data reads | Data writes | Simulated last-level data misses |
|---|---:|---:|---:|---:|
| Q D | +0.324% | +0.408% | +0.099% | +3.62% |
| Q J | +0.423% | +0.781% | +0.701% | +0.55% |
| Overlay D | −0.073% | −0.605% | −2.755% | −8.06% |
| Overlay J | −0.223% | −0.465% | −3.904% | −12.03% |

In D the hot spelling entry runs 111,598 → 114,895 / 114,834 times.
Exclusive evacuation work falls from 1.019 M to 0.011 / 0.040 M
instructions, but the other Open code including page control rises
from 30.89 M to 40.06 / 39.98 M. The evacuation symbol alone omits
callee copy work. The inclusive comparison counts the trade. Induction
stays at 401.9 M and the separate front near 590.4 M. Branch padding
changes the layout, yet neither build removes a useful link traversal.
The simulator serializes VM threads through one 32 KiB D1 and a flat
2 MiB LL. These runs describe executed work, independently of the
ten-private-cache projection. Simulated misses are not i9 counters.

If a future investigation reopens this boundary, require a priced way
to avoid an actual ordered enumeration or a dependent visit while still
supplying the band destination, high-rank epoch and fallback. No further
page placement or store-width trial follows from this evidence.
