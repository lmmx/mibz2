claim: ideal-parts-model-renewal
by: codex
outcome: done
evidence: master c0e9725a; PR #1820 (2753a6cc); src/open.rs; frontier/deltas/2026-11-30-permutation-atlas-valuation-2.md; bench/ideal-matrix-next 6b4b5f239b3d2830b75dcf9f79534ba1b2e474f2

**What was asked:** Resolve the consolidation advisory on the construction oracle in the model renewal.
**What I found:** PR #1820 already answered the advisory. On current master, construction Replay still calls `walk_slices` where production can call `lanes::walk`. The card already offers an eleven-arm cell over S/M/R/D, or a sixteen-arm cell after consumer-faithful C replay. The earlier delta omitted the advisory filename, so the consolidation projection requested the same narrowing again.
**Decision:** Retain the existing scope. The unsettled choice belongs to the registration. The driver port can proceed in either case.
**What's next:** The historical driver (`examples/character.rs` at 6b4b5f23) imports `mibz2::supplied_codes` inside the five-feature matrix build even for a run that never requests E. Merely filtering arm names leaves that compile dependency. The old Python runner and analyser also independently enumerate 44 arms, and the analyser rejects plans missing any of them. Port both against the same registered singles-and-pairs design. Estimate the log interaction of X and Y within each complete round as `log(t_XY) - log(t_X) - log(t_Y) + log(t_none)`; the old six-factor fraction fit requires measurements outside either proposed cell.
**What changed:** Recorded which two assumptions in the historical harness must change and linked the resolved advisory to its decision.
**Caveats:** Source inspection only. The matrix remains historical and the renewed cell has no measurements.
**Addresses:** 2026-11-30-permutation-atlas-valuation-2.md
**Retain obligations:** 82f9393d6296 | The card already scopes C replay correctly. The driver and paired analysis port remain takeable.
**Incidents:** none
