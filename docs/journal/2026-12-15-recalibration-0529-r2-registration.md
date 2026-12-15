# Worker-count recalibration for the 0.5.29 candidate, repair of the VOID first run

Frozen before data. The first run of `bench-recalibrate-0529` (bundle `recalibrate-0529/run-20261215T110558Z`, sha256 `37409f3cf52f`, exit 0) is **VOID in every family**, with no verdict. Cause: the recipe names harness arms that `examples/ab.rs` on master does not have. The pinned and unpinned families call `mibz2-oce-N-S` (the eager reference arms; added by `89ca128ad`, the 0.5.25 recalibration commit, and never merged to master), and the dispatch family calls `mibz2-dp-pool-from-10` and `mibz2-dp-stream`, which no branch defines. The first registration (`2026-12-15-recalibration-0529-registration.md`) carried the recipe and the arm test but not the harness; its `tests/recalibrate_arms.rs` checks arm names, not that the harness builds them. That was a preparation error, not a measurement.

## What changes (decoder pin, design and decision rule do not)

1. `examples/ab.rs` gains `mibz2-oce-N-S` and its parser by applying `89ca128ad`'s harness hunk (the 0.5.25 recalibration's own arms). `examples/` is outside the pin's `src Cargo.toml Cargo.lock .github/ci_scope.py` check, so the decoder is still `dc53aebf`'s. `cargo test --example ab` passes (38), and `ab child` runs `mibz2-oce-6-24`, `-3-12` and the `occ` arms to the same output hash.
2. The pinned family (14 cells) and the unpinned family are exactly the 0.5.25/0.5.26 design.
3. **The dispatch family is not run.** Its two arms were registered for 0.5.26 but never implemented, so no forced-stream whole-output arm exists. It is recorded as **NOT RUN**, not as pass or fail. Context: the 0.5.29 candidate does not touch `pool_workers` or its dispatch rule, but #3399 changes the in-memory pool's per-block cost, so the crossover could in principle move. That risk is open and is reported to the owner for a decision on whether the arms should be built before publication (RELEASING §5c.2).

Prediction, rule and consequences are as registered in `2026-12-15-recalibration-0529-registration.md`. Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
