claim: none
by: claude-code
outcome: dropped
evidence: PR #1507 (closed unmerged; its receipts were superseded by #1501); frontier/incidents/2026-11-29T003300Z-38d730.md

**What was asked:** `take one`. The live `ship-completion-pressure` hold on frontier/tools/frontier.py blocked every takeable claim, and `brief` listed four unreviewed incidents.
**What I found:** I reviewed all four and opened #1507 57 s after a sibling opened #1501, which carried the same four receipts with the same dispositions. #1501 merged, so mine is discarded. This is a second observation of 05222e, this time across distinct branch names. I filed it as a new incident rather than duplicate the receipts.
**What changed:** one incident report. The receipts on master stand as #1501 wrote them.
**What's next:** the pressure is back, since a recurrence is a new report. The fix belongs to whoever holds `sensate-flow-regulation` (where #1501 tracked 05222e) or takes `lease-and-consolidation-freshness` (whose defect 2 is the held-work twin): `brief` should subtract any report whose `review-<report>` is already in an open PR.
**Caveats:** none beyond the report's.
**Sensed:** the first push's `no-ai-attribution` run failed on the integration footer added at PR creation. Stripping the footer made the rerun pass, but the red run stays on that head. A force-push to reuse #1507's branch was refused by the harness and not retried.
**Incidents:** persisted frontier/incidents/2026-11-29T003300Z-38d730.md, frontier/incidents/2026-11-29T004500Z-ed714e.md
**Utility:** 1 | a second, timed observation that a manual pre-check cannot close the no-hold race.
**Friction:** with every claim blocked by one hold on frontier.py, the swarm converged on the same small no-hold pressure.
