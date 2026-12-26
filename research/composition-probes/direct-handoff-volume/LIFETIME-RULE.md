# What leaves the first call with the scratch?

26 December, before the factorial decomposition. Reread the
[registered study](../../whole-output-provisioning/r3/README.md),
[probe](../../whole-output-provisioning/r3/probe.rs),
[drop path](../../whole-output-provisioning/r3/kept.rs),
[verdict](../../whole-output-provisioning/r3/results/i9/verdict.txt)
and [output memory account](../../../docs/journal/2026-12-22-output-memory-is-the-lever.md).
Searches through `a60552acc7de` included `whole-output-provisioning`,
`reuse r3`, `scratch retention`, `first-touch row`, `persistent scratch`,
`warm destination`, `page price`, `second lap`, `unmap cost`, and
`retained scratch`. No plan to reopen #3899, keep a pool between
API calls or change any page strategy.

## Known at registration

On ×4 the historical 0.5.35 default verdict shows repeat median
reductions of 14.5, 6.1 and 0.4 ms for its arms B, S and W.
For the distinct 1,200-block input the amounts are 17.5, 7.6 and
2.6 ms. Cold default ratios for S are 0.981 and 0.972. For W they
are 1.012 and 1.000. Those ratios, the published table and the
[original ledger](LEDGER.md) first-call means for 0, api and S are
prior information. Here B means a kept destination, S kept worker
scratch and a retained list of free block buffers, W kept threads.
**The old S is unrelated to sparse wiring.**

On the first call S starts with empty scratch, just as the matched
0 does. In 0 the caller drops local scratch and the free list on
return from `attempt_room` after the epoch has joined. S puts the
same kinds of objects into the outer structure. In each case
`fresh` still trims the destination. A difference here can precede
any warm scratch. A serial caller action lasting d contributes
roughly d/10 of CPU and 9d/10 of uncovered capacity, in an otherwise
quiet ten-place call. The allocator, queues and worker cleanup can
also differ. Neither the time of drop alone nor its exact page count
is recorded.

W creates nine new threads inside the first timer, offers each two
jobs through channels, and retains them through all six calls, with
joins after the sequence. It uses a different epoch wrapper and a
per-decoder mutex. T also starts nine on ×4 but passes an assignment
once and waits for the work in the same call, with no persistence
or mutex per decoder. W can inform a prior on T. Its result cannot
measure T's latency.

## Analysis and forecasts

Verify the original receipt and full archived verdict against the
pinned score, input hashes, role counters, exact checksums, forced
status, workers, lap count and ordering. Require the full 7 arms
× 6 calls × (12 default + 8 JCC32 rounds) × 2 inputs = 1,680 calls
from 280 child processes, including all 40 public controls. Each
round compares the same lap in each arm. Retain every pair.
Rejection or missing evidence leaves that comparison unpriced.

Compute base minus kept, in ms per place. C = (U + K)/10 for user
and system CPU, H = T − C, from the historical in-call usage reads.
Allow the clock edges to include some work outside the timer. There
is no ancestry between the old processes and the current workers.
Separate the first call and the arithmetic mean of calls 2–6 per
process. Give means and 95% paired t intervals on differences across
**rounds**, including H and C. Neither a lap nor an arm is a new
independent round. Include system CPU and minor fault changes.
Also report per-process wall and the six-call average of call,
immediate free and final free, including the status read in the
recorded last free. Use paired arithmetic identities. The metrics
in the old scoring script keep their original geometric definition.

1. On 0 vs S expect at least 1.5 ms of lower mean H in every first
   cell, more than half the elapsed change and under 2,000 fewer or
   extra minor faults. Require positive lower H endpoints in all four
   and the same sign of mean H on W vs SW before calling a cold
   teardown effect consistent across these controls. Expect the late
   free in S to cost more than 0 by at least 1 ms. A later free has
   six calls' history. Do not subtract it as a direct timer for the
   first call's drop.
2. On repeats expect lower total wall and at least 5,000 fewer faults
   in S than 0 in every cell. On B vs 0 and BSW vs SW expect at least
   180,000 fewer faults and 12 ms lower K/10. Show how much reappears
   as higher user CPU or in H. Keep any negative changes. The retained
   destination is unavailable to a fresh-vector caller.
3. Measure W effects at fixed scratch policy both cold and repeated.
   Compute the interaction (S − SW) − (0 − W) in those same periods.
   Expect the incremental W saving to fall when scratch is retained
   on ×4 repeats. Predict no positive lower endpoint over 0.30 ms
   for the cold 0 − W saving on ×4 in either build. If that prediction
   holds, do not elevate T's provisional 0.46 ms to an evidence-backed
   benefit. If both cold upper endpoints are below 0.30 ms, downgrade
   the new proposal's priority pending matched worker diagnostics.
   The [T local decision](T-RULE.md) remains separate.
4. Report 0 vs api in its own direction (public less staged) without
   identifying it with the price of machine discovery. All adverse
   signs, misses and interactions remain visible. No multiple-test
   win criterion, workstation retry or new timing.
