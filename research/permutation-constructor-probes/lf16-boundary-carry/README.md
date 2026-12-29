# The price of whole records in a 16-bit LF table

**STOP on both constructors.** Encoding whole run records reduced active link storage by 37% on text. Even after eliminating a per-record directory calculation in both passes, the new table took 1.060 times the earlier 16-bit constructor and consumer together on text and 1.025 times on English Wikipedia. These are noisy measurements. Neither passed the predeclared screen for a streaming trial. No production, scanner, scheduling or workstation change follows.

[Registration](REGISTER.md) · [measurement contract](BEFORE.md) · [price before construction](PRICE.md) · [second and final design](CUTS.md) · [proof and memory accounting](EXACT.md) · [replay](REPLAY.md)

## What the smaller table buys

The first #3923 i9 file-pool measurement used 300 ms CPU on text with six pinned workers and 660 with ten unrestricted. It changed placement too. The 360 ms gap motivates the experiment. It cannot isolate the cost of the table. The [prior experiment](https://github.com/lmmx/mibz2/blob/dfc94dbf99bd9d6e934581fbe691a8509b0b6546/research/composition-probes/fallback-page-links/README.md) records that archive and tests packing pairs. Here the comparison is between two online **builders** of the existing [#3513 product](../../composition-probes/tiled-lf16/README.md) and its fast dynamic builder. All three use the same bounded anchor walk. Stock uses the release's ordinary four-byte links. No number of workers is selected by the intervention.

Giving a record to the tile where it starts guarantees at most 510 pages of 128 destinations, even if that record overshoots a boundary. Use one spare page for the overhang and one for the existing stop codes. The first constructor counts all tiles, expands whole records and then repairs seams. The second works on successive slices of whole records, finishing each tile before counting the next. Each reconstructs the same full permutation, including off-orbit rows. Neither skips a single visit on the selected orbit.

The 2,162,688-byte persistent arrays plus a conservative 32 KiB scratch charge and retained ordinary table cut the active link allowance by 37.2% on text and 38.6% on Wikipedia. For scale, a 900,000-row table of four-byte links needs 3,600,000 bytes. This accounting keeps capacity separate from active length. In the second panel median peak RSS fell from 80,336 to 76,552 KiB on text and from 141,280 to 134,036 KiB on Wikipedia. These are **whole serial processes**, including output. See the [per-block capacities](results/cuts-blocks.tsv).

Even a lower bound on the reduction in bytes written by the overlapping word expansion is sizeable, [6.577 per decoded byte](results/stores.txt) on text. That narrowly defined count excludes the extra read of 40,302,288 record bytes, histogram updates, cursors and directory. The consumer also needs a second dependent load. There are no cache-counter or DRAM results here.

## Charged comparison

Five fresh paired rounds at each decision, locked default release, rustc 1.99.1, CPU 0 on the Xeon Platinum 8573C VM. The [first budget](PRICE.md) used real consumer time. It allowed 97.71 ms for break-even construction on text or 72.71 ms for 5% off the serial call. The proposed 84.81 ms only cleared the pressure sensitivity. We allowed a hypothetical quarter of the i9 gap and required at least 33 ms remaining after excess work. This is an explicit screening assumption across different machines, never an estimate of speedup.

C includes eligibility, scratch, selection, validation, all passes and construction. E includes the bounded walk and output assembly. Each pair below gives C and E medians in **ms of thread CPU**. Each ratio uses within-round sums, then a geometric mean and two-sided log-t 95% interval. The [first](results/carry.txt) and [last](results/cuts.txt) panels have separate matched controls. Differences between their absolute levels are large. Do not pool the panels or infer a causal comparison between them.

| Builder and input | Stock C / E | Dynamic C / E | New C / E | New joint / stock | New joint / dynamic |
|---|---:|---:|---:|---:|---:|
| Global, text | 71.93 / 178.08 | 105.87 / 137.21 | 120.87 / 152.07 | 1.085 [0.661, 1.784] | 1.239 [0.920, 1.669] |
| Global, Wikipedia e | 111.08 / 402.42 | 193.68 / 343.07 | 208.59 / 323.27 | 0.956 [0.787, 1.160] | 0.939 [0.830, 1.062] |
| Global, pattern | 34.22 / 296.53 | 28.00 / 262.17 | 41.00 / 282.68 | 0.962 [0.797, 1.162] | 1.070 [0.915, 1.251] |
| Tile-local, text | 89.82 / 224.82 | 147.72 / 204.82 | 165.32 / 237.56 | 1.121 [0.853, 1.474] | 1.060 [0.793, 1.416] |
| Tile-local, Wikipedia e | 133.78 / 407.72 | 214.14 / 324.00 | 217.27 / 364.89 | 1.005 [0.824, 1.227] | 1.025 [0.744, 1.411] |
| Tile-local, pattern | 57.11 / 473.61 | 44.42 / 361.43 | 66.13 / 409.00 | 0.870 [0.586, 1.292] | 1.171 [1.035, 1.326] |

Each dense input had to beat or tie dynamic jointly and stay within 15% of stock. Global failed on text. Tile-local failed on both dynamic comparisons, and only 1.76 ms of its hypothetical 90 ms remained. The separate builder-record test required C ratio ≤0.90 with upper bound below one on both dense inputs. On text and e respectively, global gave 1.179 and 0.974 and tile-local gave 1.046 and 1.013. Neither establishes a record. Pattern alone could not qualify. The instrumented whole-reader rows include logging and should not be used for a deployment estimate. No uninstrumented timing, model change, hardware request or acceptance claim for either builder.

## Exactness and held controls

* The [dynamic](results/old-checks.txt), [global](results/carry-checks.txt) and [tile-local](results/cuts-checks.txt) builds checked every eligible word before and after inversion against the stock fill, plus a direct primary walk, full delivered bytes and independent lbzip2 output. Each training pass covered 56 text, 107 e and 112 pattern blocks. The synthetic suite covers 159 columns, 30,460,724 rows, 318 walks, all overhangs through 126, multiple cycles and invalid records. Both new builders also checked 9,840 ternary columns under two record partitions.
* After stopping, [42 held calls](results/held-checks.txt) ran once in serial and with ten explicit workers for each of three implementations. In each placement per arm, 415 eligible blocks with 339,531,079 rows and 618,149,887 delivered bytes matched. The two fresh inputs were 344 non-journal Markdown documents repeated as streams and 110 complete blocks from 12 new Wikipedia ranges. Source, the h ranges and a shifted level-6 pattern also exercised the route. Random and Wikidata had zero eligible calls. They only check unchanged paths. No held performance judgments.
* All 150 compressed control and damage cases, serial and parallel, gave the same 195,127,494-byte transcript as stock, including the committed prefix, CRC failures, EOF and retries. In the global check we saw 189 internal completions versus 190 in the others. Work after cancellation may vary. An [untimed attribution check](results/unjoined.txt) also caught a late log line crossing a file boundary. Explicitly joining after the last observed result gave [five identical runs](results/joined.txt), each 89 serial and 101 parallel completions. This resolves file attribution in that diagnostic. It does not establish the cause of the original one-call difference. No timed reader acquired a join or a new error path.

The useful obstruction is the paid cost of assigning local ranks from whole records, even after concentrating one tile's alphabet in 512 bytes. A smaller expansion store count alone cannot justify this walk. The high-concurrency text cost remains open.
