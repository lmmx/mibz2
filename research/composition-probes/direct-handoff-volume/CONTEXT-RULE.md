# Recovering a second clock from the old stage experiment

26 December. Follow-up to the [ledger](LEDGER.md) and
[barrier bounds](BARRIER.md). Those calculations used the elapsed
field `ns`. The raw group also returns `en` (enabled time) and `rn`
(running time). Check whether measured operations between blocks
were largely scheduled work. Keep 0.5.33 first calls separate from
later calls and from 0.5.38. The original elapsed results and PMU
report are known. No enabled-time calculation yet.

Evidence searches through `a60552acc` included `time_enabled`,
`time_running`, `thread-time`, `perf clock`, `task clock`, `counter
time` and `scheduled time`. The [telemetry note](../../../docs/journal/2026-11-09-telemetry-check-registration.md)
tests another type of clock. The
[earlier analysis](../../explorations/stage-counters-i9/README.md)
uses enabled and running time for counter validity. It also explains
why an SMT event did not yield usable slot fractions directly.
No slot fraction or model-dependent clock conversion is needed here.

## What the kernel means by enabled

At `3c8918fa` the [reader](../../explorations/stage-counters-i9/harness/stage_perf.rs)
selects thread-local non-inherited groups with `pid=0, cpu=-1`.
A group leader starts disabled. The group is enabled before the
first reads, and disabled only after the final stage reading. It
returns enabled and running time in ns before the event values.
For upstream [Linux v6.8](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c)
(blob `f0f0f71213a1d387753a3d37a79ed7bddd44cc43`) the enabled clock
uses task context time here. It does not advance through a task's
absence. Running requires an active counter as well. `en − rn`
therefore does **not** measure a worker wait. The code check and
clock assumptions must accompany the results. The stage archive
reports perf 6.8.12. The [nearby workstation run](../../../docs/journal/2026-12-23-contended-first-touch.md)
reports kernel 6.8.0-57. The exact running kernel of the stage row
has no independent pin here. Keep the interpretation conditional.

## Predictions and rule

Recheck the original receipt, decoder, corpus, output, roles and
passes. Use the whole 2-layout × 3-pass × 7-repetition direct grid.
No merging across repetitions in different lifetimes. Verify the
one CPU PMU, the lagged stack and group reads in the actual source,
empty reads, window counts and no perf errors. Report enabled,
running, any multiplexing and signed elapsed minus enabled. No
clipping. Reconstruct the other-overhead, scan and unbracketed
elapsed totals of [the first calls](barrier.txt) exactly. Require a
common accounting identity for every row.

For the three first calls per layout, predict on layout means

1. At least 95% of the elapsed scan and 70% of other overhead appear
   in the corresponding enabled times. Block stages at least 97%.
2. The other-overhead residual on the background workers exceeds the
   caller's corresponding residual in total. Do not claim the whole
   residual as sleep. Predict under 1.0 ms per place for the combined
   elapsed minus enabled in scan and other overhead.
3. The group is effectively never multiplexed. Require at least
   99.9% `rn/en` in each first call for a counter-rate check. In
   each core pass, expect total cycles over elapsed enabled ns in
   4.4–5.2. Assess each first-call group, and separately all 36 later
   calls with the output drop. A low ratio or unexpected sign merits
   inspection. Report the actual result either way.

An enabled reading precedes its elapsed mark. Summing over all
stages telescopes the offsets within each guard, even though the
bracket assignment need not be exact. Show the aggregate residual,
the assumption needed for each component's sign, and sensitivity
to 100 ns and 1 µs of variation between boundary offsets. Include a
100 ppm sensitivity to the elapsed/context clock comparison. Use the
number of recorded windows as an upper bound on separately shifted
segments and the number of thread guards for the sum. A preemption
during a read can exceed either allowance. No hard claim about the
price of sleep, wakeup, wall savings or uninstrumented code.
