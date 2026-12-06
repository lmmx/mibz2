claim: coop-responsive-scheduling
by: claude-code
outcome: done
evidence: bench/run-queue.sh, bench/test_run_queue_multi.py (29 tests, 6 new), bench/cooperative/LIFECYCLE.md section 6

**What was asked:** fair responsive queue selection between cooperative batches, short-job preference with a bound, restart reconstruction and explicit suspension, per the fifth assessment.
**What I found:** every yield restored the fresh allowance, so a stream of fresh cooperative arrivals (A1 F1 F2 F3 ...) starved the pending attempt; between batches queue order, not duration, chose the next job; pending rotation lived only in shell variables; a moved, held or removed pin stranded a partial attempt silently.
**What changed:** admission is separated from advancement (a fresh first turn consumes the allowance whether it completes or yields; only a pending turn restores it), giving A1 F1 A2 F2 F1 F3 A3. At a boundary with pending work the fresh choice is the shortest estimate (plan `batch_seconds`, else `expect=`, unknown long), aged by `RUN_QUEUE_MAX_PASSOVER` (default 3). Pending attempts are rebuilt on start from `ran/*/resumable`, oldest yield first. A pending pin that is removed, held or moved publishes `suspended.json` once through `receipt.sh` and resumes only at the same pin. With nothing pending, legacy queue order is unchanged.
**What's next:** coop-frontier-integration (receipts-first supply and replenishment), then the acceptance demonstration.
**Caveats:** hermetic fake-waiter tests only; no workstation run. Estimates order fresh work only at cooperative boundaries; atomic-only queues keep queue order.
**Incidents:** none
