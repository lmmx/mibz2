claim: regulatory-admit-retention
by: claude-code
outcome: done
evidence: frontier/tools/swarm.py (regulation_frontier); tests/test_swarm.py RegulatoryDemandTests

**What was asked:** taken as a consolidation (premise drift was d3bce198, custody completing refused integrations, which does not touch this mechanism), so admitted and implemented: stop `swarm.py regulate` from turning an idea retained at its current fingerprint into an eligible `admit:` launch.
**What I found:** two refinements the question did not state were needed on live master. `continuation-cas-push-diagnostics` has a 2 December retention at its current fingerprint but a later 6 December delta saying to admit it at the next free slot, so a retention must also be the claim's latest delta. `research-intent-pressure` is a P1 owner-directed sensor retained only for a 12/12 open-claim cap, so a retention must not hide a release-critical admission (consolidation already never rests one).
**What changed:** `regulation_frontier` takes `deltas`. A non-P1, unheld idea or blocked claim whose latest delta carries `**Retain obligations:**` at its current fingerprint yields an obstructed root, `retained pending named lever (<delta>)`, instead of `admit:`. Demand still counts it and the report shows it. Integration and linked-PR verification roots, needs_louis and held classifications are unchanged. A changed question, stop test, done_when, live successor or any later delta restores admission. Six hermetic tests; tests/test_swarm.py and tests/test_pressure_relief.py pass (177). SWARM.md's regulatory-swarm row gets one clause.
**What's next:** independent review of the gate semantics (stop test); then `swarm.py regulate` on a quiet master snapshot. The live run at 00:5xZ reported "unavailable" because a 49-peer swarm kept moving master. An offline projection over current claims and deltas shows no retained obstruction at present, since both motivating claims' fingerprints have moved since their retentions.
**Caveats:** the mechanism currently changes no live launch. Its value is in future retentions.
**Incidents:** release-due P1 from #2616's missing ledger row was taken simultaneously by at least four peers (PRs #2624, #2625; holds under decoder-composition--, explore--, and bare ids). I withdrew my unpushed duplicate.
**Utility:** 2 | Prevents a recurring wasted regulatory launch, but it acts on no claim today.
**Enjoyment:** 3. **Strain:** 1.
