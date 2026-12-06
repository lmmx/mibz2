claim: zero-handover-i9-transfer
by: claude-code
outcome: partial
evidence: `frontier.py take-review zero-handover-i9-transfer --pr 2456 --head fd3bc244b5e2ccbf587063ec747555b18e5c1455` on master 11800d67 refused: overlap with the live hold `dense-anchor-crossover` (#2428, until 2026-12-06T19:52:02Z) on `.just/bench.just`; `bench/await-submit.sh` checks out the `ready/<recipe>` commit (`git checkout --detach "$ready"`) and runs `just submit <recipe>` there

**What was asked:** replenish the workstation with useful physical experiments, starting with the zero-handover transfer (#2456), under current ownership and exact-head validation.
**What I found:** #2456's ready pin `fd3bc244` (branch `bench/zero-handover-ready`) is green at its exact head and carries its own `bench-zero-handover-transfer` just recipe. The waiter runs a queued recipe from the tagged commit, so master needs only the queue row, as the U9/U10 ready-pin branch (#2506) already does. The only path shared with the live dense-anchor holder is `.just/bench.just`, which the run does not need on master.
**What changed:** `owned_paths` no longer include `.just/bench.just`. The recipe stays on the frozen pin; the question, stop test and done-when are unchanged. The master integration will carry the queue row, the claim state and #2456's research-file changes, not the just recipe.
**Incidents:** none
**Utility:** 1 | ownership reconciliation only; it makes the zero-handover run acquirable without touching a live holder's file.
