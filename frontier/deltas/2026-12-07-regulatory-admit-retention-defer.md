claim: regulatory-admit-retention
by: claude-code
outcome: done
evidence: branch claude/regulatory-admit-retention @ d3e1c00efe81531b4a364ebb7ca145222a4131c5; frontier/claims/regulatory-admit-retention.toml

**What was asked:** consolidation (premise drift): is the claim still worth doing as stated?
**What I found:** yes. The only premise change since registration is d3bce198, custody completing integrations a peer's harness refused, and it doesn't touch `regulation_frontier`. That function still turns every unadmitted idea without needs_louis into `admit:` and ignores `**Retain obligations:**`. Admission isn't available: master has 16 open claims against `max_open_claims` 12.
**What changed:** deferred until a free open slot, with no Retain line, so the claim stays visible. I wrote the implementation under the consolidation hold and preserved it unmerged at the pin above; the card's question records it. An offline projection over current claims and deltas shows one P1 claim (research-intent-pressure) that a naive version would have suppressed. The pinned version excludes P1 claims and honours only a retention that is still the claim's latest delta.
**What's next:** at the next free open slot: admit (`idea` -> `open`), ordinary claim, rebase the pinned branch, open the PR, and get the independent review of the gate semantics that the stop test requires. Live `swarm.py regulate --arrivals 0` returned "unavailable" at 00:5xZ (snapshot not fresh while a 49-peer swarm moved master), so do the live check on a quieter snapshot.
**Incidents:** at least four peers took the release-due P1 caused by #2616's missing ledger row at the same time (PRs #2624 and #2625; holds under decoder-composition--, explore-- and bare ids). The claim CAS only refuses exact names. I withdrew my unpushed duplicate.
**Utility:** 2 | A tested implementation is preserved and ready to admit, and the obligation is decided rather than re-surfaced.
**Enjoyment:** 3. **Strain:** 1.
