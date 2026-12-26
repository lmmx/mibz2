# Can the main thread prove that some places were empty?

26 December 2026, before extracting the release's individual CPU tick
values or applying this comparison. This is an additional analysis of
the same archived 0.5.38 runs, with their API, elapsed, CPU, proxy and
[upper limits](OCCUPANCY.md) already known. It is deliberately conditional
on the kernel's CPU accounting. No new run and no price change.

## Prediction and decision

The child sampler distinguishes the calling thread by ID. At the end
of a successful public call, reading and verification both belong to it.
Subtract its **process-lifetime** minimum from total process CPU, not
just the CPU it spent inside the API. That bounds the work attributable
to all other workers even if they are wholly missed by sampling.

`frontier.py evidence` searches through `a60552acc7de` included
`thread_cpu`, `USER_HZ`, `main ticks`, `per-thread CPU`, `per_thread`,
`runq_s`, `clock ticks`, `packing limit` and `work inflation`. Recheck
the exact harness in source, the field contract, and archive identities.
Use all twelve rounds per cell. Treat a missing or ambiguous caller,
missing ticks, changed sampling semantics, overspend, or contradictory
bounds as failure for the affected cell. No selecting the best samples.
Cross-check with integer units.

* Predict a unique caller on all 48 current rows and medians in
  40–90 ms (×1) and 190–250 ms (×4). Only main contributes under its
  explicit label. The joined worker count is not recoverable accurately
  from the remaining labels.
* In ms, use T, W, E and Q with their prior meanings and allowances.
  For M, take the floor at each of the two process-stat tick fields on
  Linux x86-64, 100 USER_HZ, use the printed sum. A stale caller value is
  still a lower limit. Q includes caller, background and any sampler
  residue. The two self and thread rusage readings and output rounding
  retain the earlier 0.054 ms allowance. Use
  `L = max(0, 9 × (T − 0.0005) − (Q + 0.054) + M)` in worker-ms.
  This bounds **only capacity uncovered by background CPU** from below.
  It also bounds the whole uncovered capacity from below because the
  caller can occupy at most one place. Do not add these limits.
* Expect the median L/10 on both ×4 requests to lie from 2.5 to 5.5 ms,
  on ×1 from 2 to 5 ms. Expect every ×4 value to be positive. Widen
  by allowing a **full extra tick in each stat field** and another
  1 ms of process CPU overstatement of the lower limit. Use the prior
  conservative upper allowance of 5 ms on E and 1 ms on Q. Expect
  both stressed ×4 medians above 1 ms. If they hold, report a
  conditional positive interval for actual missing capacity. If either
  misses, classify the claim as sensitive or unresolved. Always show
  nominal, stress, means and per-call results. Bounds describe these
  calls only and cannot guarantee savings in a future schedule.

An alternative source of idle time is that a worker sleeps in a decode
bracket or loses the CPU while the clock runs. Neither these bounds nor
run-queue samples tell whether such gaps are removable. The cost of
work currently being executed remains a different quantity.
