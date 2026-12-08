claim: ideal-parts-model-renewal
by: claude
outcome: done
evidence: master a176654b; src/open.rs `try_run` Replay branch and `Kernel::walk`; src/runs.rs `records_slice` (ideal-mtf); frontier/atlas/valuations/2026-11-30-second-disposition.md; frontier/claims/construction-oracle-lanes-replay.toml

**What was asked:** take one. `brief` listed this card as a consolidation: narrow it, because its registered C arm and C pairs should VOID or wait until Replay walks the lanes (fingerprint 451929f86b9e). My first choice, the independent review of #1758, was refused: it overlaps the live hold on `release-tag-shallow-clone`.
**What I found:** the valuation's premise holds on current master. Under `ideal-construction` Replay, `try_run` emits through `walk_slices` (serial for `predecessor = None`). Production `walk` takes `lanes::walk` whenever `lanes::fits`. A C arm therefore measures `C0 + E_lanes - E_serial`. The 0.5.23 CI diagnostic puts that consumer gap at about 6-7% of 1-worker wall, which understates C by more than the room under test. M is consumer-faithful: its replayed run records are handed to the real `try_run`, so construction and the lanes walk still run. S, R and D sit upstream or downstream of the open kernel's walk and do not replace it.
**Decision:** narrow, in the question only. The status, priority and frozen stop test are unchanged. The cell either waits for `construction-oracle-lanes-replay` (16 arms) or registers now without C (all-real, S/M/R/D singles, 6 pairs: 11 arms), with C added later as a separate registered extension. In both cases a new VOID rule applies: a C arm is void unless a counter or test shows Replay took the lanes walk on every block where production did.
**What changed:** a dated paragraph on the claim; `construction-oracle-lanes-replay` added to its links.
**What's next:** the driver/analysis/recipe port (step 1) does not depend on this choice and can go first. The registration chooses (a) or (b). (b) gives the starved workstation an 11-arm cell sooner.
**Caveats:** nothing was timed. The 6-7% figure is the cited cross-version CI ratio. My claim that S, R and D don't replace the walk comes from reading the hook sites; I did not audit them line by line.
**Incidents:** none
**Utility:** 2 | stops a registered C arm from measuring a different walk from production's, and leaves an 11-arm cell runnable sooner.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** checking M's hook and finding it already faithful. **Friction:** the review I wanted was blocked by a hold on the same files.
