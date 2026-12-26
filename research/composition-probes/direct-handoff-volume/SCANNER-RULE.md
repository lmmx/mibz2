# Can releasing one wave strand an earlier worker?

26 December, after the [18 injected exits](T-CHECKS.md) and
[twelve direct lifetime traces](RETIRE.md). T saves nine launches.
It replaces them with two one-way communications per retained worker.
What completion dependencies does that add to the caller's critical
path at the branch to decoding? In particular, a short window or a
partial failure cannot require an unassigned worker to make progress.

Search through `a60552acc` included `worker protocol`,
`bounded channel`, `channel disconnect`, `spawn refusal`, `report
sender`, `handshake`, `wait graph`, `parker` and `thread::scope`.
The [earlier service exercise](../../../docs/journal/2026-11-09-service-guarded-scope.md)
explicitly made all the other workers wait. Here consider every
point in the protocol where this could happen. Check only the
[existing T](team/team.rs) design. No new decoder or measurement
of worker speed.

## Before model execution

Use the real report bound W−1, individual job capacities one,
single caller, one report at most per scanner and original widths
1 through 10. Assume forward progress for a runnable thread and the
standard channel semantics including buffered messages after closure.
Assume no process abort. Distinguish the caller leaving, a missing
report, a published refusal, a sent report whose assignment receiver
is missing, and a normal scan. The middle two use different paths in
the real code. Include partial launches, failed setup before work,
all reduced widths and failure of any issued job. The comparison
concerns first-epoch protocol waits. It assumes finite block work
and relies separately on the pool progress proof. It does not model
arbitrary panic inside a standard library primitive.

1. Explain the blocking edges and what changes on failure. Check
   every subset of children between report publication and receive.
   Include publication by the last sender while other senders have
   already closed. No report send should ever need the caller to
   consume first. No assignment send should ever need a receiving
   worker to run first. No assignment can be issued before all good
   reports. There is no required acknowledgment until scope exit.
2. For N=W−1 and each active child count K=0…N, enumerate every
   ordered vector of four scanner outcomes. On a normal caller path,
   expect exactly `2^(N−K)` accepting vectors. Missing receivers are
   harmless only in the surplus tail. A failed send at index i should
   cancel after i prior sends, without a need for i or any higher
   index to service the pool. Include closure before the client
   begins its receive. Require no stalled terminal apart from the
   negative controls.
3. In the **model only**, predict a stall with one missing report
   at W=2 if the caller retains its report sender while collecting.
   Predict W=3 as the smallest stall if a reporting child instead
   keeps its sender during its job receive. Show the waiting edges.
   Verify that a transmitted refusal in place of the missing report
   breaks each example. A positive case with a stall, an incorrect
   accepted vector or a negative control that cannot stall blocks T
   pending diagnosis. Keep the original timing forecast independent.
