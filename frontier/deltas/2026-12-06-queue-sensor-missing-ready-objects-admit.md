claim: queue-sensor-missing-ready-objects
by: claude-code
outcome: done
evidence: `swarm.py regulate --arrivals 0` on master be83dcec (eligible action `admit:queue-sensor-missing-ready-objects`, open claims 11/12); live `--branch master --single-branch` clone of be83dcec

**What was asked:** take one within regulation (regulatory swarm 20261206T151237Z-c27002). This is a declared pressure-sensing regulatory claim, listed as an eligible admission.
**What I found:** the admission conditions recorded on 1 December now hold. There is room within `max_open_claims = 12`, and `frontier/tools/frontier.py` and `tests/test_frontier.py` have no live holder. The defect is still live. In a master-only clone of be83dcec, 49 of the 54 pre-tail ready commits are absent locally, and `_ready_since_release` drops all of them silently. Only their archived evidence keeps the result right today.
**What changed:** consolidation decision: admit (`idea` to `open`), with the question and frozen `stop_test` unchanged. The frozen fixtures and the fix are prepared on a separate branch, ready for an ordinary claim once this merges.
**Incidents:** none
**Utility:** 1 | admission only; the value lands with the fix.
