# Notifications at the ordered prefix

26 December, a **secondary** reading of the [same OS traces](RETIRE.md).
The earlier reader used the launch and mapping records. A trace preview
showed ordinary wakes and wakes with `2147483647` as the limit. We
have yet to group them, count them or check their return values. Do
not repeat execution. Do not use syscall durations, wait fractions or
the VM schedule for an i9 forecast.

Searches through `a60552acc` include `notify_all`, `notify_one`,
`moved.notify`, `wake storm`, `hot mutex`, `empty wake`, `no waiters`
and `condvar`. The [November result](../../../docs/journal/2026-11-05-split-condvars.md)
declined split condition variables in a different reader. Respect
that decision. Here ask how much dispatch is mandatory in one
successful direct epoch. No split, change to the queue, new decoder
arm or change to any previous decision.

## Testable identities

For N candidates, D workers and window 4D, the source takes exactly
2N work items and D terminal returns. There are 2N+D calls to `take`
and 2N publication or return locks. This omits reacquisition on
condition waits, scanner operations and the handoff. Count **source**
mutex entries separately from calls that enter the kernel.

* There is one `notify_all` on every finish assignment and another
  whenever a completed plan is at the current front on publication.
  At least `ceil(N / (4D))` distinct front indices must receive such
  a publication. Charge each plan assignment to the front at that
  moment. Its pending entry is missing, and the issued index is in
  the 4D-wide window rooted there. That front must later publish
  before it can advance. No one front covers more than 4D distinct
  assignments. At most N such publications are possible.
* For direct ×4 (D=10), predict **1,768–3,448** broadcasts. On
  held-256, **263–512**. The pinned Rust Linux implementation adds
  one to the counter and calls `FUTEX_WAKE_PRIVATE` with `i32::MAX`.
  Locate exactly one address with that many broadcasts between the
  destination mapping and shrink, with no competing operations on it
  beyond the matching waits. Validate counter values against possible
  notification sequence numbers and check returns against total
  successful waits. Require the original event hashes and check
  traces as before. A failed identification leaves the split unknown.
  Do not hunt for another address or subset of traces.
* Expect at least 90% of broadcasts to return zero in each direct
  sample. Count the returns, `EAGAIN` and successful waits separately.
  **No claim that a zero was safe to delete.** A waiter can already
  have read the generation and dropped the mutex, yet remain in user
  space at notification. A new generation protects that race.
* Replay the [dispatch calculation](DISPATCH.md) at its frozen
  service prices with simultaneous completions before assignments.
  Count the occasions when a plan completes at the front, and check
  the bounds on every replay. Test small systems by enumerating
  successful dispatch and completion orders, including stalls,
  independent of any Linux schedule. Predict between 5% and 70% of
  plans publish at the front on ×4 at ten places in the priced
  replay, 100% at one. Keep differences from traces descriptive.

## Interpretation

For scale, report the cost per broadcast that would account for
0.30 ms and the full target gap on ×4 under two extreme allocations,
fully serial and evenly shared over ten places. Report the most
generous case using every legal broadcast, without deductions.
Counted complete locks, notifications, simulated idleness and CPU
residuals overlap. There is no physical trace matching these costs
and no right to sum them. A close count or an apparent empty wake
will not automatically promote a fourth experiment.
