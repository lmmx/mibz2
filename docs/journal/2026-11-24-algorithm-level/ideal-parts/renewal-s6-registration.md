# Pre-data diagnostic registration: the five-factor ideal-parts screen re-pinned to the guarded A6a V2 default

*Frozen diagnostic protocol under RULES C1a (`docs/team/RULES.md`) and `frontier/MODEL.md` for claim `ideal-parts-model-renewal`. Characterisation only: it decides no production merge or release gate. Written 8 December 2026 before any i9 data at this pin; any change after data requires a new registration with its reason. It supersedes `renewal-s5-registration.md` (retained intact) only in the baseline pin and its fingerprint. Every other part of s5 (cell, arms, pairing, seed, clock and cache controls, VOID and control rules, reported diagnostics, receipt publication gate) applies unchanged, and `research/ideal-screen/score.py` enforces it as written for s5.*

## 1. Why a new pin

s5 was measured once, at `3d91c2f5` (fingerprint `a3608a9babf26a8b`), giving the validated 2 December receipt (bundle `ideal-screen/run-20261202T112413Z`, SHA-256 `13241122…12ef`). Since then these performance-input commits have landed on `master`:

- `3b9b43ef` (#2663, i9-adopted): guarded A6a V2 becomes the default Open output stage (`src/open.rs`, `src/open/outq.rs`, `src/open/checks.rs`). This moves the C and D parts of the screened Open route, so the 2 December matrix cannot be carried forward by review; only a re-measurement renews it (consolidation delta `frontier/deltas/2026-12-07-ideal-parts-model-renewal-consolidate.md`).
- `ff7a43d2` (#2341) and its revert `6ea72c32` (#2394); `3c008980` (#2703) and its revert `4b8855f9` (#2709): net zero on the default path.
- `b4249953` (#2668, `src/pooled.rs`), `26c881e0` (#2669), `286de10c` (#2616): research features and an untimed Record hook, outside the shipped plan's timed path (not otherwise audited here).
- `a62c6de6`: the 0.5.24 version bump.
- `83e58c6f`, `1ecb9659`, `d3d795c3`, `afe34f05`: `examples/ab.rs` bench tooling, not on the decoder path.

## 2. The one changed parameter

- **Baseline pin:** an exact clean `master` commit whose `frontier.performance_input_fingerprint` is `98f3f37a4a4259f2d63b1f6b22782b3d7c7c12c0b83575e74d8410d247251424` (current `master` at `b00efa0a` and after), recorded in `plan.json` (`git.head`, `git.dirty == false`, `git.performance_fingerprint`). `bench/ideal_screen.py` refuses any other fingerprint before timing. If the fingerprint moves before the run executes, this registration lapses unrun and a new one re-pins.

Both standalone screen crates (`research/ideal-screen`, `research/ideal-screen/real-control`) carry lockfiles synced to mibz2 0.5.24, so the recipe's `--locked --release` builds succeed at this pin.

## 3. Pre-data checks at this pin (VM, not i9; not evidence)

- `cargo test --release --features "ideal-parts scan-oracle" --test ideal_oracles`: 6 passed, 1 ignored.
- `python3 bench/ideal_screen.py run OUT --smoke` (synthetic mixed-route corpus, any host): outcome `SMOKE (VALID; not the registered run)`; all 17 arms build, record, replay and pass the oracle checks on the A6a V2 route. Its timings are not data for this cell.
- `research/ideal-screen/test_screen.py`: 28 passed, 1 failed (`test_run_child_wait4_timeout_kills_process_group`, the known non-reaping-container limitation recorded in `frontier/deltas/2026-12-02-ideal-screen-run-admission.md`).

## 4. What a valid run will and will not say

It renews the same single cell as s5 (Wikidata x4, unpinned 10T request, i9) on the 0.5.24 default. A difference from the 2 December rows is a change of the decoder, not a replication failure: the two bundles are different pins and are never pooled. Text and other cells remain separate future registrations.
