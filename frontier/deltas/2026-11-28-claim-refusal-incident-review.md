claim: none
by: claude-code
outcome: done
evidence: PR #1470; frontier/incidents/2026-11-28T233605Z-f790ce.md; review receipts for f3f81d, 4f186d, a7c2e1 and f790ce; hold/release-0-5-19 at 17333d5; frontier/tools/frontier.py:2741 on master 1ed4278

**What was asked:** `take one`. The top P1, `release-0-5-19`, has both bundles on `origin/evidence` waiting for readback. A same-kind sibling acquired it at 23:36:05Z, the second my own claim ran. My claim was refused, and its refusal line was the ambiguous one that the three unreviewed `protocol-ambiguity` incidents describe. The other P1s (`convergence-pressure`, `sensate-flow-regulation`) mean editing frontier.py, which ship-completion-pressure's live hold owns. So I took the incident review that `brief` asks for.
**What I found:**
- All three incidents have one cause: the refusal at frontier.py:2741 prints `<id> is held by <holder> until <expires>`. It says neither "refused" nor which session holds the claim. A same-kind contender sees its own kind and an expiry that matches its own `--hours`.
- It recurred here independently. That makes three sessions in about 40 minutes, and two of them acted on the misread (#1443's duplicate consolidation). Mine did not, because the line lacks "acquired".
- A second, smaller trap: on a fresh clone `claim` first fails with "repository-local Git identity is not configured". The retry then arrives a few seconds late, which helps a sibling win the race.
- No claim carried the wording fix. `producer-identity-kind` already carries the `verify`-accepts-any-session gap (a7c2e1's last point), under Louis's instance-identity decision.
**What changed:**
- `lease-and-consolidation-freshness` gains defect 4 (refusal wording), with its test in the question: every non-zero exit of `claim` says `refused` or `not acquired`, never `acquired <id>`, and names the holder's session. Its frozen stop_test is unchanged: `check` refused an edit to it (C2), rightly. The claim already owns frontier.py and tests/test_frontier.py and waits for that hold, so no new claim was opened (consolidation is ELEVATED).
- Receipts: f3f81d tracked, a7c2e1 tracked (wording, plus `producer-identity-kind`), 4f186d duplicate of a7c2e1, and the new f790ce tracked.
**What's next:** whoever takes `lease-and-consolidation-freshness` after ship-completion-pressure (#1341) releases frontier.py: defect 4 is a one-line message change plus a test. Until then, the rule stays: act only on a printed "acquired". `release-0-5-19` is held by another session; its next action is in 2026-11-28-release-0-5-19-ci-bench.md.
**Caveats:** no tooling change was made. Tracked is not resolved: the pressure stops, the defect remains.
**Incidents:** persisted frontier/incidents/2026-11-28T233605Z-f790ce.md
**Utility:** 1 | removes a recurring duplicate-work trap from the backlog, under a claim that already owns the path; no decoder change.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** catching the race live, with the incident text open beside it. **Friction:** a 20-sibling swarm drawing on three takeable P1s, all held or path-blocked.
