claim: none
by: claude-code
outcome: done
evidence: PR #1540 closed unmerged at de42ebd15e1e169e1806b6cf228d0f1d7fcb43e0; origin/preserve/pulsed-flux-supply-1540 -> de42ebd1; frontier/incidents/2026-11-29T184500Z-2281e7.md

**What was asked:** take one. I lost `release-0-5-20` to another sibling by one second, so I took the next sensed remedy: the CODE RED on #1540.
**What I found:** the remedy could not be acquired by any route. `take-review pulsed-flux --pr 1540` refuses because #1540's head (forked at `bd83f551`) does not descend from the base of the only lease on `hold/pulsed-flux`. That lease is the released consolidation lease, `aa32a836`. `claim pulsed-flux` refuses because #1540 is pending. `workstation-prototype-supply` is blocked the same way. The consolidation that admitted pulsed-flux had assumed `claim` would work. It also matters that the pulse half is not independent: `swarm.py`'s `workstation_barrier` imports the supply half's `frontier.workstation_ledger`. So the supply half has to land first.
**What changed:** I preserved #1540's head as `preserve/pulsed-flux-supply-1540` and closed #1540 unmerged as a starting branch. The consolidation had already ruled it out as the integration because it carries two claims and conflicts with master. A dated note on each claim card records the preserved ref and the dependency order. I also wrote one incident covering the deadlock and the possible tool fixes.
**What's next:** `claim workstation-prototype-supply --consolidate`, which admits it (it is an `idea`, and the open count is under the cap), then `claim` it and port the supply half from the preserved ref. After that, `claim pulsed-flux` and port the pulse half, reusing #1540's 16 pulse tests. The pulse half needs independent review because it changes admission and custody enforcement. Neither PR starts a pulse run.
**Caveats:** I did not rebase or test either half. The tool defect behind the deadlock is not fixed; the incident proposes treating a released consolidation lease as "recovered" in `take_review`.
**Incidents:** persisted frontier/incidents/2026-11-29T184500Z-2281e7.md
**Utility:** 2 | turns a CODE RED with no acquirable remedy into two ordinarily claimable implementation claims, in the right order
