# A slower writer on average accounts for the paced premium

The [memory control](../../../docs/journal/2026-12-23-contended-first-touch.md)
on the i9 took **12.59 ms** longer on fresh pages at ten, shared
allocation and simulated work at 4,500 ns/page. Average elapsed time
through the end of writing, excluding measured spin, rose **13.00 ms**.
The skew of the last finish and the remaining joins together
**fell by 0.41 ms**. Perfectly synchronizing finishes would leave
the penalty. This is a property of a copy workload. There is no
corresponding time split for the release decoder in this archive.

[Rule](PACED-RULE.md) at `84f0b8d73` · [Reader](paced.py) ·
[All 48 conditions and 40 contrasts](paced.txt). Run
`python3 -B "$P/paced.py" "$S"` with the original
[block certificates](S-HARNESS.md) in scratch. The reader rechecks
the 836 records at the [bandwidth study's pin](DRAM.md) and reproduces
the published score. Only the 336 micro time rows enter this table.

## A common start clock

Arithmetic means of all seven calls per cell in ms. A worker has
finished timing when its last segment has been written. Its end time
includes release skew, an initial usage query, pacing and any
interruptions. The controller starts after the threads and source
buffers are ready, and stops after their explicit joins. The first
four columns after T sum to T within rounding. “Before” is mean worker
end time less mean measured pacing time. “Skew” is last end minus
mean end. “After” is time from last end to the controller's stop.
Setting up page mappings, prepopulating and freeing them all lie
outside this clock.

| Ten workers | T | Spin | Before | Skew | After |
|---|---:|---:|---:|---:|---:|
| Shared paced fresh | 115.334 | 92.263 | 22.065 | 0.952 | 0.053 |
| Shared paced populated | 102.747 | 92.264 | 9.063 | 1.376 | 0.044 |
| Separate paced fresh | 114.617 | 92.263 | 20.832 | 1.024 | 0.497 |
| Separate paced populated | 102.432 | 92.264 | 8.731 | 1.362 | 0.076 |
| Shared unpaced fresh | 33.293 | 0 | 32.536 | 0.702 | 0.055 |
| Shared unpaced populated | 52.441 | 0 | 49.942 | 2.462 | 0.037 |
| Separate unpaced fresh | 36.233 | 0 | 32.707 | 3.482 | 0.044 |
| Separate unpaced populated | 52.179 | 0 | 50.105 | 2.051 | 0.024 |

The shared paced premium was 11.783–12.968 ms across the seven
matched differences. Mean before accounts for 103.3% including the
offset from the smaller tail. Measured spin changed by −0.001 ms.
With separate maps the premium was 12.184 ms, 99.3% before.
Without pacing the direction reverses, −19.149 and −15.946 ms,
90.9% and 109.1% before. These meet the predictions. “Populated”
hides the cost of the preceding stores and changes physical traffic.
No saving for an application follows from this contrast.

**Miss.** The mean after the last end exceeded 0.25 ms in one of
48 conditions. Repetition 3 of separate paced fresh at ten spent
3.188 ms there. The other six were each ≤0.070 ms. In the unpaced
version repetition 0 had **21.159 ms** of end skew and was the one
reversal of the fresh advantage on that arm. Both stay in the table.
The paced mean skew forecasts held on both mappings.

## Scaling at a fixed page state

Wall excess at ten over W/10 times the time at W. The last three
columns split the 8→10 discrepancy. “Close” combines skew and after.

| Shared | 1→10 | 8→10 | Δ spin | Δ before | Δ close |
|---|---:|---:|---:|---:|---:|
| Paced fresh | 4.927 | 0.605 | +0.0004 | 0.987 | −0.382 |
| Paced populated | 4.961 | 1.308 | +0.0008 | 1.474 | −0.166 |
| Unpaced fresh | 15.549 | 5.920 | 0 | 5.671 | 0.249 |
| Unpaced populated | 46.966 | 11.026 | 0 | 9.687 | 1.340 |

Both unpaced controls missed ideal 8→10 scaling on every pair.
Mean before accounted for 95.8% and 87.9% respectively. At the
paced rate both mean shortfalls stayed under 5 ms. One paced
fresh pair beat ideal scaling by 0.081 ms. No clipping. These
averages meet the predictions. The [older direct decoder width
comparison](WIDTH.md) has different work, placement and clocks.

## What spin alone can explain

The 233 captured lengths repeat four times. Independent block
logs and the stage file agree on the 233 long plans and every
length, from 898,817 through 900,000. Their 932 segments sum to
838,765,216 bytes. Aggregate page counts pass in all arms. This
supports the original capture model without proving the missing
dump was ordered identically. In fact **every length rounds to
220 pages**. Conditional on this multiset, capture order cannot
alter the requested pacing of any worker.

For each worker the reader first sums the deterministic jitter
weights for each list position across its four occurrences and
checks the rearrangement bounds. For equal page counts it evaluates
the integer nanosecond thresholds directly. At ten, 922.553901 ms
are requested in total, at most 93.167217 ms on a single writer,
or 0.911827 ms over the mean. If total timed spin is S, the largest
excess that pacing could explain is at most

    highest request − total request + (1 − 1/W) × upper(S)

This assigns **all** excess over threshold to one worker. It includes
the timer wrapper, loop overshoot and preemption while spinning.
The reader allows 0.500001 µs on either side of printed readings,
including an allowance for floating point addition, and subtracts
the corresponding end skew uncertainty from the lower bound.
360 small assignments and 98,280 delay cases pass.

The four ten-worker mean ceilings were 0.979–0.988 ms, below the
2 ms prior. Shared populated forces a mean contribution of at
least **0.388 ms** beyond spin on the final writer, positive
in every row. Shared fresh gives a signed mean lower bound of
−0.027 ms, positive on four of seven. On separate maps the same
limits are +0.376 and +0.044 ms. The last worker by elapsed time
need not have the largest time outside spin.

## Signed clock checks

On 7/336 trials, summed worker CPU exceeded the sum of their end
times. End sum less worker CPU ranged from −2.067 to +5.893 worker-ms.
Separately, W times the wall less process CPU was negative in 5/336,
range −0.038 to +217.109 worker-ms. The process interval extends
around the controller clock and counts the controller too. Worker
usage starts after release and is read again after the end stamp.
The discrepancies do not measure sleep, and neither CPU sum is used
to infer the finish spread. No earlier placement stop is reopened.
