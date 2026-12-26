# Which activity changes when the result has to survive?

26 December, after recovering the [task-context clock](CONTEXT.md)
for `10t_direct` at 0.5.33. Prior evidence searches through
`a60552acc` included `keep_bytes`, `copy to reader`, `paired lifetime`,
`10t_stream`, `stream first call`, `stage_counters.rs`, `output
collection`, `task context`, `context time` and `feeder work`.
This is a reanalysis of the historical reference only. No experiments
on the live stream investigations.

The [cost-map correction](../../../docs/journal/2026-12-23-cost-map-reconciliation.md)
identifies the output destructor in the later direct and 1t
repetitions. The old [PMU report](../../explorations/stage-counters-i9/README.md)
compares seven-repetition medians with 10t_stream. That driver
collects blocks to one vector **only on the first call**, using
`Vec::extend_from_slice` in the reader. Later it takes blocks and
returns them without that assembly. The driver has one scanner,
eight workers, a feeder and the caller reading. These are eleven
roles that can overlap. The one-thread driver uses `decode`. This
is neither the public streaming wrapper nor a direct scaling curve.

## Test and predictions

Use the same verified receipt and all 126 rows of the three drivers,
retaining the split between the three initial and eighteen later
records per layout and driver. Match on layout, PMU pass and
repetition type only. No such match constitutes randomized pairing.
Use means of like observations. Require the exact guards in each
driver, group and clock counts, exclusive windows, hashes and sizes.
Fail evidence on any missing role or interval, and keep multiplexing,
negative deltas and anomalous ratios visible. Count the calibration
once. Verify the role-specific hook order in the pinned source.

Report wall, total recorded task activity, work and other time by
role and the largest single-role elapsed interval. For a role with
p threads use its sum divided by p only as a lower bound on that
phase length. For direct, use the prior disjoint barrier calculation.
No assumption that the feeder overlaps the whole call. A reader
guard includes taking blocks and waiting. Use the task clock to
distinguish a busy interval from a long elapsed interval.

On each layout mean predict

1. Collecting the full output makes the initial stream driver
   slower than the initial direct call by at least 20 ms. The
   later stream mean should be below its direct counterpart by
   at least 20 ms. A reversal would preclude a routing inference
   from the familiar medians.
2. The extra reader enabled time on collection exceeds 80 worker-ms.
   The reader should use over half of its guarded elapsed time in
   the collecting case and less than a tenth without collection.
   The feed and reader account together for over half of the
   extra **total** recorded stream activity, with positive total
   excess. No claim that either whole contrast measures a copy.
3. Without collection the scanner has the largest single-role lower
   bound among scanner, feeder and average worker. Expect it to be
   active over 80% of its guard. With collection the average
   worker's inactive fraction should rise by at least ten percentage
   points from this control, whether through starvation, downstream
   pressure or waiting for other workers.
4. On the kept outputs, the stream workers and scanner together
   should use less time on the task clock than direct block
   brackets, by over 150 worker-ms. The fused output stages should
   account for over half of the difference, grouped before
   subtraction. Expect the 1t block sum below the direct block
   sum too. Use the historical stage names only. Do not impute
   contention or the price of a fresh page from changed kernels.
5. As a control on call order expect more enabled `other` in the
   later 1t calls than the kept output, over 15 ms of extra time
   on the caller. Direct already showed higher later `other`.
   Keep any difference between that activity and the wall change
   as a separate term.

These are timeline and composition tests for interpreting past i9
reports. No new timing, work registration or change to S, T or D.
