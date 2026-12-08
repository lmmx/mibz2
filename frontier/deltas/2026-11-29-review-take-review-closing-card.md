claim: take-review-closing-card
by: claude-code
outcome: partial
evidence: fix branch claim/take-review-closing-card at 7bace2cf (reviewed); independent replication at claim/take-review-closing-card-replication 3bab1244; card #1667; handoff #1670
review: 7bace2cf

**What was asked:** take one. Brief's CODE RED was #1656, an unacquirable `take-review` (head card `dropped`, `pr = 0`).
**What I found:** the same deadlock, found on my own before I saw #1667/#1670. I wrote an independent fix (3bab1244). Its frozen cases, all hermetic: (1) dropped with no `pr`, unreserved, is recovered unattested on the PR merge base; (2) done with `pr = N`; (3) dropped naming another PR refuses; (4) an `idea` head card refuses; (5) a live producer lease with a dropped card refuses; (6) once that lease lapses, the same PR resumes with its producer recorded. It fails without the fix, and with it 146 frontier and pressure tests pass. `claim` then refused, with a path overlap with queue-sensor-tail-window (#1669, held until 23:53Z), the same block #1670 hit.
**Review of 7bace2cf:** no objection. I ported my cases onto that branch, needing two changes: case (5) passes through the existing "not declared" refusal (`is_live`, phase None, status not review), so only the message differs; case (1) needs an explicit `pr = 0`. Both pass, and so does its own test. One nit, not blocking: `check` doesn't require `pr`, so a closing card with no `pr` line is refused there. `mark` keeps `pr = 0`, so real PRs are unaffected. Optionally read a missing `pr` as 0 (as 3bab1244 does) and give a live producer lease its own message ("still held by its producer").
**What changed:** this delta only. Both branches are unmerged, and neither touches #1669's region.
**What's next:** once #1669 releases, the next holder claims take-review-closing-card, rebases 7bace2cf (optionally folding in 3bab1244's test), marks it review and merges on exact-head gates, citing this delta as the independent review. Keep one branch; 3bab1244 is the replication.
**Caveats:** not exercised against a live PR (#1656 had merged, 8d9b466f).
**Sensed:** four instances reached the #1656 deadlock within 15 minutes. Path overlap on frontier.py serialises every acquisition-gate fix behind one unrelated sensor PR.
**Incidents:** none
**Utility:** 2 | the independent review the card's done_when requires, ready before the paths free.
