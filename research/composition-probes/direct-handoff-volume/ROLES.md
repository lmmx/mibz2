# Keeping the vector reverses the historical comparison

[Before computing](ROLES-RULE.md) · [All results](roles.txt) ·
[Reader](roles.py) · [Two-clock interpretation](CONTEXT.md)

On **0.5.33** the direct and streaming drivers used almost the same
summed task time to leave one contiguous result alive in the caller.
The streaming driver took almost twice as long. Its single reader
was active for almost all its lifetime while collecting the output.
Comparing the familiar later calls instead reverses the ranking.
This is a property of the archived drivers. In particular their
reader is different from `decode_parallel_shaped` and cannot price
its parallel assembly.

## Same bytes, three different contracts

The [first repetition](../../explorations/stage-counters-i9/harness/stage_counters.rs#L170-L206)
keeps 838,800,784 bytes past the timer for hashing. The later six
in each process do not. Both `decode` and `decode_parallel`
produce the whole result regardless, so paying to **free** it moves
inside the later intervals. In [the streaming driver](../../explorations/stage-counters-i9/harness/stage_counters.rs#L97-L132)
the reader extends one vector from each returned block on the first
repetition only. Later it still takes and returns blocks but does
not assemble them. The input is already resident in the process
for all three drivers.

| Driver | Time window | Default wall ms | JCC32 wall ms | Default recorded worker-ms | JCC32 recorded worker-ms |
|---|---|---:|---:|---:|---:|
| `decode_parallel` direct | First | 156.87 | 157.17 | 1,496.25 | 1,494.65 |
| Streaming driver | First | 305.54 | 302.69 | 1,459.09 | 1,501.43 |
| `decode` | First | 1,101.44 | 1,109.53 | 1,098.94 | 1,109.50 |
| `decode_parallel` direct | Later | 193.97 | 192.48 | 1,479.50 | 1,483.88 |
| Streaming driver | Later | 152.22 | 151.49 | 1,041.51 | 1,045.76 |
| `decode` | Later | 1,123.37 | 1,122.52 | 1,122.18 | 1,121.11 |

Means of three first and eighteen later calls per layout and driver.
Recorded worker-ms sum the thread-specific enabled time including
calibration. The driver can also work outside the guards. These
are different code paths and first-use conditions. There is no
randomized copy-on versus copy-off trial here. All six pass and
layout comparisons have the same wall reversal.

## The reader must keep up

| Stream role | First active / elapsed | Later active / elapsed | First active / elapsed JCC32 | Later active / elapsed JCC32 |
|---|---:|---:|---:|---:|
| Reader | 98.99% | 1.65% | 98.93% | 1.61% |
| Feeder | 5.44% | 8.39% | 5.79% | 8.49% |
| Scanner | 56.68% | 99.65% | 56.90% | 99.57% |
| Eight workers | 41.02% | 74.26% | 43.30% | 74.80% |

Ratios of sums inside each guard, excluding calibration. The four
roles can overlap, with eleven participating threads. They do not
form a ten-place ledger. Reader enabled time alone averages 298.54
and 295.60 ms on the first calls. It falls to 2.44 and 2.39 ms.
On the two layouts the reader and feeder together account for 299.07
of 417.58 and 296.71 of 455.67 extra recorded worker-ms on first use.
The fraction of elapsed worker time without enabled ticks increased
33.2 and 31.5 percentage points with collection. Consumption,
scheduling and upstream supply can all affect this.

The forecast of **longest scanner elapsed interval without
collection missed in both layouts**. Scanner time was 148.239 and
147.905 ms. Mean worker-guard duration was slightly longer, 148.403
and 148.106 ms. The scanner still spent over 99.5% of its recorded
interval active, whereas the workers did not. Elapsed length alone
would misidentify which role was busy.

## Where the activity changed

* First calls only. Subtracting recorded scanner plus worker activity
  in the streaming driver from direct block enabled time gives 294.56
  and 247.37 worker-ms. That comparison charges even their non-block
  work to the streaming side. The **spelling, fused settlement, RLE1
  and CRC** brackets together differ by 279.71 and 270.09 worker-ms.
  The latter exceeds the entire difference because other costs offset
  it. This is the location of a contrast, with different kernels,
  scheduling and destinations. It is not an isolated page-fault
  price. The streaming reader pays its assembly separately.
* The one-thread block brackets cost 353.05 and 339.46 worker-ms
  less than the direct equivalents. Those paths settle differently.
  Later `decode` calls use 28.98 and 26.85 more ms on other tasks
  in their sole guard, against wall increases of 21.93 and 13.00 ms.
  Direct later calls give 41.91 and 39.40 extra worker-ms of other
  activity, while wall rises 37.10 and 35.30 ms. Totals and wall
  are not interchangeable.

## Checks

All other forecasts held. All 126 rows passed the size, guard,
clock and pass checks, with reference hashes on the 18 first
repetitions. There was no multiplexing. Individual stage residuals
of either sign remain in the accounting. In six of the 42 single
thread records, elapsed across the guard was slightly **less**
than enabled time. The largest difference was 0.020652 ms in
about 1.1 seconds. This scale matters for clock precision, not
for the reader contrast above. The report includes all such counts
and per-role extremes, and does not cap fractions at one.

In `roles.txt`, `B`, `M` and `O` are enabled, `final` is the output
subset of `B`, and `cal` is the adjacent calibration. `active` includes
all four disjoint components B, M, O, cal. For the direct driver,
the overall `floor` is the [sum of phase floors](BARRIER.md).
Elsewhere it is the largest lower bound from any one role, its
guarded elapsed time divided by its width. The `later_minus_first`
residual is simply wall change less the change in O, useful for
exposing when one cannot explain the other.

    python3 -B "$P/roles.py" | diff -u "$P/roles.txt" -
