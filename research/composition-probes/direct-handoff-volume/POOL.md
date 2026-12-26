# More occupied time on an older block pool

[Rule](POOL-RULE.md) at `8544f39ed` · [Source and arithmetic](pool_width.py)
· [All observations](pool-width.txt) · [Earlier sweep](../../../frontier/deltas/2026-12-19-par-fused-breadth-promote.md)

**Four to ten on ×4 adds 9.57–10.60 ms over ideal scaling.**
Even the coarse clocks force an increase in CPU spent on the call
under the stated assumptions. **Eight to ten adds 4.32–5.66 ms**,
but the CPU and unused-capacity split then admits either sign.
[Separating the fields](TICKS.md) still detects a user-mode
increase on the full means. These are archived i9 controls on
a different implementation.
They cannot fill a missing measurement in [the direct comparison](WIDTH.md).

## Which work stayed the same?

Two layouts, one binary per layout at
`6b975d1ccc49abb382249aa347adf0c67a687008`. No new decoding here.
[The driver](https://github.com/lmmx/mibz2/blob/6b975d1ccc49abb382249aa347adf0c67a687008/research/composition-probes/par-fused-breadth/harness/par_fused_breadth_bench.rs#L438-L469)
reads and copies input before starting. `par_fused_into` hands each
block to a callback and borrows the file. `par_fused_inmem` moves
the file into a lending reader, so the last input reference can
drop inside the measurement. Neither timed arm assembles the full
answer. The driver checks the length and consumes endpoint bytes.
The recipe separately compares decoded hashes on all cells. All
576 malformed comparisons passed on each layout.

On the intended paths [both entries](https://github.com/lmmx/mibz2/blob/6b975d1ccc49abb382249aa347adf0c67a687008/src/pooled/par_fused.rs)
scan for candidates using the requested width, then use a
cooperative decoder with the caller and n−1 background threads.
Workers recover output in reusable block buffers. Window and
working set can vary with n. The measurement lacks an explicit
no-fallback marker and a count of live threads. The width analysis
is conditional. A capacity conflict would invalidate that reading
under those allowances. There were none at the specified errors.

## Means over twelve measured calls, ms

The earlier study interleaved arms **within** each placement.
Here each mean uses every measured row without pairing different
placements. ×4 unpinned. The CPU column is summed worker-ms.
H/10 is the unused-time proxy at ten. Positive CPU means a task
was running, including stalls and any kernel work.

| Layout | Delivery | T4 | T8 | T10 | CPU4 | CPU8 | CPU10 | H/10 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Default | callback | 250.33 | 130.68 | 110.20 | 993.33 | 1026.67 | 1062.50 | 3.95 |
| Default | reader | 252.12 | 133.17 | 111.45 | 993.33 | 1027.50 | 1057.50 | 5.70 |
| JCC32 | callback | 251.26 | 131.70 | 110.07 | 995.00 | 1035.83 | 1066.67 | 3.41 |
| JCC32 | reader | 254.90 | 134.72 | 112.10 | 1008.33 | 1038.33 | 1068.33 | 5.27 |

For any a to b, call the elapsed excess T_b − aT_a/b. Split
it into the increase in CPU divided by b and the increase in
unused capacity divided by b. Keep the sign. The last column
shows the **range for the CPU part** after enforcing capacity.
All columns are in wall-ms equivalents at ten.

| Layout | Delivery | Width | Excess | CPU part | Unused part | CPU range |
|---|---|---:|---:|---:|---:|---:|
| Default | callback | 4→10 | 10.07 | 6.92 | 3.15 | 4.02 to 11.12 |
| Default | reader | 4→10 | 10.60 | 6.42 | 4.18 | 2.87 to 10.62 |
| JCC32 | callback | 4→10 | 9.57 | 7.17 | 2.40 | 4.07 to 11.37 |
| JCC32 | reader | 4→10 | 10.14 | 6.00 | 4.14 | 2.79 to 10.20 |
| Default | callback | 8→10 | 5.66 | 3.58 | 2.07 | −.35 to 7.78 |
| Default | reader | 8→10 | 4.91 | 3.00 | 1.91 | −1.20 to 7.20 |
| JCC32 | callback | 8→10 | 4.71 | 3.08 | 1.63 | −.71 to 7.28 |
| JCC32 | reader | 8→10 | 4.32 | 3.00 | 1.32 | −1.20 to 7.20 |

The separate ×1 one-worker cells are pinned to one CPU. The same
excess from one to ten is 5.81–7.02 ms
on ×1. Which part exceeds half is unresolved. From four to ten
it is 3.61–4.14 ms. This archive lacks ×4 at one worker and
request 20 anywhere. No extrapolated cells.

## How strong is the split?

Each process reads user and system ticks in `/proc/self/stat`
before and after its timer, assuming 100 ticks/s. Give each
difference up to one tick, 20 ms total, plus one worker-ms for
additional clock-window error. No averaging away these allowances.
For each row set X = nT and allow T to vary by half a microsecond.
Intersect the (X, CPU) rectangle with 0 ≤ CPU ≤ X in the conditional
case. For the majority comparison the objective per row is
2 CPU − X. Check both segment endpoints, including a bend where
the CPU maximum meets X. All 7,480 small enumeration checks matched.
Differences use opposite extremes from each width. These are
sensitivity intervals on these observations, without a sampling
model or protection against an unrecorded path change.

Of 36 forecasts, 29 held. **All four majority predictions at
4→10 missed.** With the looser five-ms allowance the capacity
case still forces 2.37–3.66 ms of extra occupied time. Without
enforcing capacity the original one-ms case yields 1.80–2.97 ms
as minima, missing the two-ms forecast for the JCC32 reader.
At 4→8 both readers missed the positive-minimum forecast.
Both callbacks met it. All four 8→10 intervals allow zero.

More scheduled time can mean more actual work, lower frequency,
stalling on shared resources, or a mixture. Minor faults rose by
5,753–5,846 per call from four to ten. They are already paid for
in the task readings. These data do not measure the saving from
eliminating a page fault, a handoff or a worker start.

[Two additional i9 runs](SPARE.md) compare a single additional
worker within the same rounds at fixed affinity. They show a
positive cost per place and a less stable fault slope on ×1.

    python3 -B "$P/pool_width.py" | diff -u "$P/pool-width.txt" -
