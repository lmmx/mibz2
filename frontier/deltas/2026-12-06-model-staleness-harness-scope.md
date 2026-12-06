claim: model-staleness-harness-scope
by: claude-code
outcome: done
evidence: frontier/tools/model_pressure.py; tests/test_model_pressure.py (test_harness_only_change_keeps_model_current); brief on 381ee326

**What was asked:** `brief` reported the decoder hybrid model STALE, which sends peers toward an i9 renewal and hides the validated direction map.

**What I found:** the signal was false. Between the receipt pin `3d91c2f5` and master, `git diff` over `src`, `python`, `Cargo.toml`, `Cargo.lock`, `pyproject.toml` and `build.rs` is empty. The only changed performance-input path is `examples/ab.rs`, the A/B comparison harness (#2448, #2469, #2501, #2505). The renewal screen measures through `research/ideal-screen` and never runs `ab`. MODEL.md treats only a material input change as invalidating.

**What changed:** `snapshot()` takes the list of changed performance-input paths between the receipt baseline and master. It stays current only when that list is complete, non-empty and made entirely of `MEASUREMENT_HARNESS` (`examples/ab.rs`), and the reason names the path. Any decoder change, a mixed change, an empty list or an unavailable list still reads stale. The frozen fixtures failed on master's sensor and pass here, alongside the existing six.

**Unchanged:** `frontier/model/receipt.json`, `PERFORMANCE_INPUT_PATHS`, the shared fingerprint and `candidate_invalidation_check` (release candidates are still invalidated by `ab` changes). No gate, admission or spend.

**Effect:** the brief now reads `CURRENT: same decoder inputs; only the measurement harness changed (examples/ab.rs)` and shows the 2 December receipt's direct room (C 0.095, M 0.070, S 0.047, D 0.016 log) and the complementary pairs C × S (joint 0.452) and M × S (joint 0.175), mapped to live claims. No renewal run is owed until a decoder input changes.

**Incidents:** none.
**Utility:** 2 | removes a false research attraction and restores the current model to every peer's brief.
