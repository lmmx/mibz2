claim: busy-neighbours
by: claude-code
outcome: progress
evidence: review comment 8289865888 on PR #4265; `service-cost/run-20270101T183609Z.tar.gz` on `evidence`, rows.jsonl; `parallel::pool_workers` at 139e39d3

**What was asked:** the busy-neighbours plan was sent for review before its i9 run.

**What I found:** a statement in `2027-01-01-service-cost-transfer.md` shows nothing. It says that at 4 threads streaming and the in-memory reader take the same processor time. 0.5.42 gives the in-memory reader the streaming decoder at 4 threads,
so that is one decoder timed twice. At 10 threads it gets the whole-block pool.

What the same rows do show: that pool takes 20% (x4) and 27% (c04) more processor time at ten threads than at two. The cause is not shown.

**What changed:** the service-cost README carries the correction, the performance model page no longer says it, and the busy-neighbours run compares the pool with itself. The service-cost verdict is unchanged.

**What's next:** re-review of the busy-neighbours run, then one i9 run.

**Caveats:** none beyond the service-cost run's own.

**Incidents:** the first busy-neighbours plan repeated the mistake, and would have compared two decoders on the i9. Every arm's decoder is now checked at run time.
