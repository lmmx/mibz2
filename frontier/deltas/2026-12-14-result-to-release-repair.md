claim: result-to-release
by: claude-code
outcome: done
evidence: frontier/tools/frontier.py (`_claim_recipe`, `_investigation_recipes`, `_declared_successors`, `result_to_release` sections 1b/3b, `_delta_disposes_bundle`, `cited_runs`, `_evidence_commits`); tests/test_frontier.py r2r-11, r2r-12, test_readback_may_cite_the_runs_exact_evidence_commit; frontier/deltas/2026-12-14-stranded-production-audit.md (#3301)

**What was asked:** repair the existing result-to-release mechanism so that credible results reach production (owner direction #3288), covering ambiguous recipe joins and terminal research claims with production work outstanding. Scope from the reopen in #3299.
**What changed:**
- *Programmes.* A programme never joins recipes by name and never takes the ordinary-CI route. Each queued recipe joins the investigation named in its frozen `bench/cooperative/<recipe>.json` registration. Ordinary ids use the hyphen-aware `_names_token`.
- *Investigation readbacks.* Any delta that cites a cooperative attempt or exact bundle disposes that investigation's bundles, because readbacks are often recorded under another claim. Investigation lines never derive P1.
- *Terminal claims.* A `done` card that declares `successor` (the field `_claim_successors` already reads) keeps one advisory `production` line until that claim or investigation is done or dropped or has a dead-ends verdict. `decode-parallel-prefault-output` declares `decoder-composition--whole-output-first-touch-production`.
- *Settled evidence.* `cited_runs` also accepts a run's exact origin/evidence commit (8 or more hex digits, unique `evidence: <run>` subject) in a completed or verdict-bearing delta. A separate index delta restates the OSF ADOPT in the structured vocabulary.
**Live effect at master afa503ec+:** the brief's result-to-release section loses its two false `unknown: ambiguous recipe join` rows and gains `decode-parallel-prefault-output [production]: route … in progress [held]`. `frontier.py workstation` loses 15 false readback demands, among them a6a-v2-adopt, whole-output-prefault-r1 and pool-thread-counters (4 more once the OSF index is on master), and gains none. That was checked by diffing against master over the same queue state.
**Caveats:** the `successor` declaration is the only structured carrier. A done card without one stays silent, and the stranded-results audit found none needing one today. The production line is advisory: it neither admits nor dispatches anything.
**Incidents:** none
**Utility:** 3 | Makes the owner-named stranded result visible through the existing projection, and removes false unknowns and false readback demand that crowded out real work.
