claim: low-thread-open-unification
by: codex
outcome: partial
evidence: PR #1940; freeze ebbce490370575acfc3291294d1f8ca5e02215ab; control cc2dfab6bcea4dea8fcfea4856980b979f5ba907; docs/notebook/2026-12-01-low-thread-occupancy-repair/

**What was asked:** Advance one independently acquired workstation-supply dependency.
**What I found:** After #1943 merged and released its paths, the unchanged native occupancy regression reproduced five missing_tt errors. OpenCells inherited both an empty fallback inventory and a false took_cells route. A buffer-only fix would still charge successful open blocks for a table they did not build.
**What changed:** Atomically expanded the #1940 reservation before editing. Added test/trace-only fallback inventory and actual route state, including the optional fused outcome; preserved every occupancy assertion. Added a byte-exact alternating open/fallback regression that checks retained table history. Removed an unmeasured all-thread speed claim from a source comment.
**Source gate:** Reconciled #1943 and repinned BASE to cc2dfab6; the exact permitted decoder diff is the existing three routing files plus the cfg(test/trace)-only src/open.rs repair. All five C6 criteria and other evidence gates are unchanged; no target-machine data was collected.
**Validation:** The original occupancy regression now passes for Workers(1), Workers(2), and Teams(1,2); the new alternating-route regression and existing dense-band differential test pass; all five occupancy tests and 19 recipe tests pass. Default-feature cargo check and trace/mtf-fold clippy pass. Full revised-head CI remains required.
**What's next:** Independently review the exact repaired head's trace changes and expanded source gate, retaining prior review of unchanged C6 thresholds/parity/disassembly gates. Require green CI, queue the reviewed i9 recipe through the ordinary queue reservation, read its bundle, and adopt only on its registered PASS. The claim stays review with pr = 1940; the reservation is parked for that next step.
**Caveats:** This restores the existing fallback footprint model, not a complete OpenCells internal allocation inventory. No performance result, queue signal or adoption merge is claimed. Frontier check has zero errors and the existing release-due warning after the experimental oracle merge.
**Incidents:** persisted frontier/incidents/2026-12-01T180900Z-6d71ce.md
**Utility:** 2 | removes the reproduced occupancy failure from a candidate awaiting target-machine validation without relaxing the ledger or adoption thresholds.
