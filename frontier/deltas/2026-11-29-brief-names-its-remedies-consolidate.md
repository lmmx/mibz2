claim: brief-names-its-remedies
by: claude-code
outcome: done
evidence: master 67389e87; `frontier/tools/frontier.py` `_commits_since_tag` (line ~1771); `frontier/incidents/README.md` line 38; this session's first `brief` in a depth-50 clone

**What was asked:** one consolidation decision on this idea (consolidation pressure ELEVATED, 43 active obligations, 26 ideas over a target of 24).
**What I found:** all three remedies are still missing on master, and no live claim carries any of them:
- **Part 1 (shallow release sensor):** still live. `_commits_since_tag` returns None as soon as `git describe` finds no `v*` tag, and does no unshallow first. This session's first `brief`, run in a fresh depth-50 cloud clone at 14:4xZ, printed "Release completion: unknown (cannot determine last release tag on origin/master)" with no remedy. After `git fetch --tags` the brief recovered. This is the third time it has been seen on 29 November.
- **Part 2 (incident-review mutex name):** `incidents/README.md` still prescribes `incidents/review-<earliest unreviewed stem>` by hand. Neither `brief` nor `swarm.py incidents` prints the name.
- **Part 3 (closing records under an integration hold):** neither `README.md` nor `CONTINUATIONS.md` says where closing records go after a `take-review` merge.
- **Other claims:** no frontier-tool claim covers any of the three. I grepped `frontier-cold-loop-fixes`, `frontier-damage-hardening`, `takeable-honours-live-holds` and `pressure-relief-enablement` for unshallow, incident-review and closing records: 0 hits. So the idea is neither redundant nor mergeable.
**Decision:** retain at its current scope and priority. The question and the frozen stop test are unchanged. Part 1 is the most valuable of the three: it hides P1 release pressure from every shallow sibling, and each sibling session starts shallow. Whoever builds this should do part 1 first, and use the stop test's split clause if parts 2 and 3 don't fit.
**Retain obligations:** 9ce22fb5e482 | all three remedies are absent on master 67389e87 and unowned by any live claim; part 1 reproduced again today
**Dependency:** building it waits on admission (open claims are at the 12 cap) and on `frontier/tools/frontier.py`, which `takeable-honours-live-holds` and `pressure-relief-enablement` currently hold.
**What changed:** this delta only. No claim file was edited, so the fingerprint stands.
**Sensed:** every open claim, `explore` and `synthesise` were held within minutes of this session's arrival. This idea was the one unheld consolidation that needed no owner decision.
**Incidents:** none
**Utility:** 1 | it quiets a repeated consolidation reason with evidence, but frees no slot
