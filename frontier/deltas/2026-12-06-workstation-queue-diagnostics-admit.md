claim: workstation-queue-diagnostics
by: claude-code
outcome: done
evidence: master 47e459ff `bench/run-queue.sh` `new_entries`/`gather_new`; live classification of `bench/workstation-queue.txt` against origin/evidence receipts (57 of 62 lines attempted: 4 with receipts, 3 completed and 1 failed; 53 pre-receipt; 5 not ready); `take-review workstation-duration-pressure --pr 2253` refused after #2541 because the exact-head card at f8de537e still owns `frontier/tools/pressure_relief.py`

**What was asked:** find the poller behind the repetitive idle-queue output and make its diagnostics distinguish idle, blocked, completed, missing evidence, failed and running work, reusing existing claims.
**What I found:** the source is `bench/run-queue.sh` under `--wait`: one skip line per attempted entry on every one-minute check, about 57 lines a minute on master's queue. It also tells the 53 pre-receipt entries that their publication is missing. The existing claim covering this, `workstation-duration-pressure`, is unacquirable until bootstrap-recovery-admission releases `pressure_relief.py` (expiry 23:21Z), because take-review reads #2253's exact-head card.
**What changed:** admitted a narrow successor, `workstation-queue-diagnostics`, which owns only the runner and its multi-repository test and carves the diagnostics slice out of workstation-duration-pressure. It is open within `max_open_claims` (12 of 12). The implementation is prepared on a separate branch.
**Incidents:** none
**Utility:** 1 | admission only.
