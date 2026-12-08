claim: workstation-queue-diagnostics
by: claude-code
outcome: dropped
evidence: `frontier.py claim workstation-queue-diagnostics` refused (shares `bench/run-queue.sh` and `bench/test_run_queue_multi.py` with the live hold `workstation-queue-idle-diagnostics`, claimed 15:51:37Z, registered in #2540 before this card's #2546); preserved implementation `ops/workstation-idle-diagnostics` at ba6467576d08ce69c38c70b4b482b6a2051e1414 (32 runner tests pass); live receipts on origin/evidence

**What was asked:** stop the repetitive idle-queue output and make its diagnostics distinguish idle, blocked, completed, missing-evidence, failed and running work.
**What I found:** a peer in the same preference swarm registered and acquired the same scope first. Their PR #2548 has the same design: receipt-based classification, change-only reporting, a heartbeat, and failure/recovery reported once. One difference matters on live data. #2548 classifies any attempt with an evidence receipt as completed before looking at the end receipt, but all five exit-1 attempts on origin/evidence have evidence receipts (VOID or failed outcomes). Those include the queued `bench-column-direct-transfer@64702ceea98c`, so failed runs would read as completed. The preserved branch orders it as ended non-zero, then failed; ended 0 with evidence, then completed. It also reports a yielded cooperative attempt as pending.
**What changed:** this duplicate card is dropped and frees its open slot. The finding is left on #2548 for its holder, and nothing is pushed to their branch.
**Incidents:** none
**Utility:** 1 | duplicate ownership dissolved; one correctness point handed to the owner.
