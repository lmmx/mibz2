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
