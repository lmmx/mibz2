claim: sensed-integration-head-card
by: claude
outcome: done
evidence: master 001a7aaa (admission #1728); tests/test_pressure_relief.py 35 passed (27 unchanged + 8 new), tests/test_frontier.py passed; live `pressure_relief.py` on master at 06:2xZ

**What was asked:** the narrowed scope admitted in #1728: the sensed recovery projection judges a PR's exact-head card as take-review does, and a conflicted claim is not projected as eligible.
**What changed:** `observe` records the linked claim's card at each scanned PR's exact head (`head_card`, claims then blog, by id; {} when absent or unparseable). `integration_action(card=...)` applies take-review's own head-card predicate (`head_declares`: open/review with pr = N, or done/dropped with pr 0, absent or N): an admitted claim's undeclared head is `blocked` with the head's status and pr; a live phase-less producer lease is judged by the head card's status; an admission PR whose head carries no card is blocked. `claim_action(conflicts=frontier.conflicts)` reports overlap with another live hold as held; `brief_lines` passes it. Unobserved (None) keeps today's projection exactly.
**Stop test:** (1)/(2) as narrowed: a closing head card stays take-review, and the hermetic differential test shows take-review acquires it; an undeclared head is blocked and take-review refuses it (same test, same bare remote). (3) declared review head: identical action to today. (4) conflicted claim held. (5) all 27 prior tests unchanged; `frontier.py check` 0 errors.
**Sensed:** first live run moved #1725 (multistream-head-split) and #1731 (explore) from false eligible take-review to blocked: both producers released their holds with head cards still `open`, no `pr`, so take-review would have refused every taker.
**What's next:** `swarm.py`'s admission adapter calls `sensed_frontier` without `conflicts` (not this claim's path), so its recovery supply can still count a conflicted claim; pass `conflicts=f.conflicts` there. The general eligibility split (one predicate in frontier.py) remains preferable once frontier.py is free.
**Caveats:** a producer that releases its hold before merging its own smooth-zone PR now shows as a blocked obstruction rather than a false remedy; it still alarms until it merges.
**Incidents:** none (the integration footer re-append on `gh api` PATCH is the known one; the MCP update strips it)
**Utility:** 2 | removes a class of false CODE RED remedies that drew every fresh sibling
