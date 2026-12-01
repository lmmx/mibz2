claim: low-thread-open-unification
by: codex
outcome: partial
evidence: PR #1940 at e84d9525ee1a44ccdfff40642a3a4a4d7a972a87; Actions occupancy job 142252422423; frontier/flags/2026-11-30-low-thread-open-i9-evidence.md

**What was asked:** Take one; independently review the shortest takeable workstation-supply dependency.
**What I found:** The repaired recipe meets the scoped C6 objection: all 19 tests pass, including incomplete/missing parity archives, missing timed/reference hashes and external binaries. Five independent mutations of the 42-row parity fixture (duplicate, unexpected thread, boolean thread, decoder error, wrong hash) all raise `InvalidRun`. The five frozen performance criteria match the scorer; no hardware result was observed.
**Review decision:** Resolve the evidence flag, naming the flagged producer separately from the independent reviewer. The reviewed benchmark and registration bytes are unchanged by this receipt. This is evidence-gate approval, not permission to queue or merge a red candidate.
**Remaining CI:** The exact head has green Rust, Miri, fuzz-smoke and pre-commit status. Occupancy job `142252422423` is class A: `actual_workers_export_route_history` fails at `examples/occupancy.rs:2524` with five `missing_tt` records. `OpenCellsOf` still inherits the empty `InverseBwt::buffers`; the fallback allocations must be reported, with route/slack semantics retained. The known failure was not rerun unchanged.
**Dependency:** Fresh `origin/hold/construction-oracle-lanes-replay` remains parked for PR #1943 at `860844053657d2dd8d2f91803e76a060f41d067a`, reserving `src/open.rs`. Its nominal expiry does not release a parked integration. No overlapping edit or forced release was made.
**Release check:** `v0.5.23` is published (`b9f76918d22ec74b860c948434a8ab2aec152718`). At master `58a83dd6`, the recipe's `BASE` differs in `DECODER_PATHS` only by the package version in `Cargo.toml` and `Cargo.lock`; the old release-publication wait is discharged. Its literal pre-run provenance condition still calls for a post-release base pin before queueing.
**What's next:** Integrate/disposition #1943 through its own reservation, then acquire the occupancy repair's paths; expose fallback buffers without weakening the ledger, update `CANDIDATE_FILES` if necessary, reconcile and re-pin both source arms on post-release master before data, and obtain green exact-head CI. Queue the frozen reviewed recipe under standing authority only then; read its bundle and merge only on its registered PASS. #1940 stays at `status = "review"`, with its reservation parked for this continuation.
**Caveats:** No adoption, throughput or memory result; no queue signal was set. The prior frozen thresholds and STOP meanings are unchanged.
**Incidents:** persisted frontier/incidents/2026-12-01T163540Z-1940ab.md
**Utility:** 2 | removes the repaired evidence objection and leaves the remaining CI/source dependencies explicit.
