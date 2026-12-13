# Why the process clock overran four CPUs

Frozen before any run of `stale.cpp`. Lab-only explanation of the [line-rendezvous clock control](../line-rendezvous/README.md#clock-limitation-and-checks) (#3151). There, `CLOCK_PROCESS_CPUTIME_ID` exceeded four times wall in all 48 four-thread windows, while summed thread clocks never exceeded their spans.

## Hypothesis

When Linux reads a thread group's CPU clock, it updates only the calling thread's runtime. For every other thread it uses `sum_exec_runtime` as last accounted, at a tick or a scheduling event. A thread that is spinning on another CPU can therefore lag by up to one tick. A thread updates its own runtime when it reads its own thread CPU clock. In `clocks.cpp` each worker reads its thread clock just before the closing barrier, but the opening process sample is taken while the other three spin. The opening sample is stale and the closing one fresh. The process difference then absorbs up to three ticks of runtime from *before* the window, so it is biased upwards, never downwards.

## Arms

Same four-thread team and singleton masks as `clocks.cpp`. Spin on `CLOCK_MONOTONIC_RAW`. Use the same varying unmeasured lead, (r mod 7) · 0.543211 ms plus 1 ms, and the same 19 ms window. 48 windows per arm, interleaved A B C in each round.

- **A, replication.** Opening process sample while the others spin. Each worker reads its own thread clock before the closing barrier, as in `clocks.cpp`.
- **B, both fresh.** Every worker reads its own thread clock, then a barrier, then the opening process sample. The closing boundary is as in A.
- **C, both stale.** No thread clock reads near either boundary. Opening as in A. At the close, worker zero samples the process clock immediately after the closing barrier, with no preceding thread-clock reads.

Excess = process difference − 4 × wall difference, where wall runs from the opening process sample to the closing one. Record the kernel's CONFIG_HZ and tick = 1000/HZ ms.

## Decision rule

SUPPORTED only if all three hold:

1. In A every excess lies in [−0.5 ms, 3·tick + 0.5 ms] and the median exceeds 0.5 ms.
2. In B every |excess| ≤ 0.5 ms.
3. In C every |excess| ≤ 3·tick + 0.5 ms, the median |excess| exceeds 0.5 ms, and at least 5 windows fall on each side of zero.

Otherwise NOT SUPPORTED, and the cause of the #3151 overrun remains unexplained. One run, no exclusions, no reruns. The local VM can be throttled, and that risk is accepted in advance.

## What a pass would mean

The overrun would be a boundary artefact of the process clock and would say nothing about decoder service. The bias depends on which threads are running at each boundary, so a process-clock difference is trustworthy only when every thread is blocked, exited or has just refreshed itself at both ends. It would not rescue the #3151 process-CPU samples: their boundaries were not recorded with that information.

## First run and frozen rescue

The [first run](first/outcome.txt) on 13 December was **NOT SUPPORTED** under the rule above. Every arm violated an every-window bound: A had six negative windows down to −2.409 ms, B one at −3.974 ms, C one at −12.801 ms. The bound was written against 4 × wall. Descriptively, 15 of the 16 A/B violations coincide with summed thread time below 99.2% of the summed spans. Inside those windows a thread did not run (the VM quota and steal risk accepted above). That verdict stands.

**Rescue, frozen before its run.** This uses a statistic that the loss of CPU cannot move, not the same rule again. For arms A and B only, residual = process difference − sum of the four thread-clock differences. Each worker's thread clock is read just after the opening barrier and just before the closing one, so both terms omit any CPU time a thread did not receive. The same `stale.cpp` and `run.sh` run once more into a new directory. C has no thread clocks and is not scored.

SUPPORTED only if both hold:

1. In A every residual lies in [−0.5 ms, 3·tick + 0.5 ms] and the median exceeds 0.5 ms.
2. In B every |residual| ≤ 0.5 ms.

Otherwise NOT SUPPORTED. One run, no exclusions or further rescues.

Disclosure: after writing this rescue rule, and before committing it, `score2.py` was also run on the first run's data. There A passed (residual 0.325 to 11.812 ms, median 6.286). B failed criterion 2 on one window (max 0.972 ms, median 0.014). The rule was not changed after that view. Only the fresh run decides the rescue.
