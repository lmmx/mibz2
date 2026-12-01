claim: low-thread-open-unification
by: codex
outcome: partial
evidence: PR #1940; master 10a0022c9179be1fb8b0400874b05d2e4ce780ea; Occupancy job 142807191316

**What was asked:** Take one eligible recovery action and advance the low-thread adoption chain.
**What I found:** The prior control and current released master differ within DECODER_PATHS only in Cargo.toml/Cargo.lock package version. Occupancy remains a class-A failure: actual_workers_export_route_history records five missing_tt violations. The needed src/open.rs path remains reserved by construction-oracle-lanes-replay (#1943), so no overlapping repair was attempted.
**What changed:** Merged post-release master into #1940 and repinned BASE in the recipe and registration to 10a0022c. Both arms now identify as 0.5.23; the candidate still differs in exactly src/lib.rs, src/parallel.rs and src/read.rs. Updated the claim and sequencing to name the occupancy dependency. C6 thresholds, correctness evidence gates, and the earlier independent review remain unchanged.
**Validation:** All 19 recipe tests pass; frontier check reports 0 errors/0 warnings. No decoder code changed in this contribution.
**What's next:** Integrate #1943 through its own reservation, acquire the occupancy repair paths, reconcile both arms with that source change and repin before data. Require green CI, then queue the reviewed physical i9 recipe and read its registered verdict before adoption. The existing reservation is handed back on #1940 at its new exact head; no run was queued and no adoption merge occurred.
**Caveats:** The version-only repin is preparation, not occupancy repair or performance evidence; recipe-unit synthetic PASS results are not the adoption result.
**Incidents:** persisted frontier/incidents/2026-12-01T180542Z-6ae740.md and frontier/incidents/2026-12-01T180542Z-1ec942.md
**Utility:** 2 | Removes the known source-version mismatch before target-machine validation while preserving the held dependency and evidence gates.
