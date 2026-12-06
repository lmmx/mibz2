claim: workstation-rd-cadence
by: codex
outcome: partial
evidence: #2464 at 816ba210f3e0f4fb29edf545938961c99ec5a710; bench/test_run_queue_multi.py; bench/test_workstation_queue.py

Integrated admission #2464 as 7f6e53fc, with successful before/after exact-head checks.
Acquired ordinary ownership; neither #2253 nor #2291 is a wholesale prerequisite.
Reused #2253's bulk tag selection approach and exact attempted-pin suppression,
without its issue-channel watcher, bootstrap recovery or queue retirement changes.
The runner now refreshes after each attempt, selects fairly across repositories,
and defaults to 60-second idle polls. The waiter fails closed on moved pins,
unknown final tag state and removed/changed queue rows. Local attempted pins
remain explicit publication-recovery observations, never retry permission.

Frozen removal-during-execution fixture failed on the old code and passes now.
Twelve multi-repository and eight queue tests pass with local file remotes,
fake submitters and fake time; no physical measurement or workstation deployment.
The machine lock and release qualification are unchanged. Cooperative batches
remain the next increment; this dispatch improvement is independently useful.
