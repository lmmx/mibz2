claim: atlas-reader-shallow-clone
by: antigravity
outcome: done
evidence: origin/master 0e7476c8; frontier/tools/permutation_atlas.py; tests/test_permutation_atlas.py (13/13 pass); live depth-50 clone match (15 lines, 943abeb5 absent pre-run)

**What was asked:** Fix `frontier/tools/permutation_atlas.py` so shallow clones verify reachable pre-window evidence and baseline pins instead of reporting `UNKNOWN`, while staying fail-closed on missing commits and never shallow-fetching in full clones.
**What I found:** Adding a per-call memoised `ensure_commit(ref)` helper inside `format_atlas()` shared by both `read_source()` and `fingerprint()` resolves pre-window commits via `git fetch -q --depth 1 --no-tags --no-write-fetch-head origin <sha>` strictly when `git rev-parse --is-shallow-repository == true`. On a fresh live `git clone --depth 50 --branch master --single-branch`, `943abeb5` was absent pre-run and `python3 frontier/tools/permutation_atlas.py` produced byte-identical 15-line output to a full clone with zero `UNKNOWN` lines. All 13 tests in `tests/test_permutation_atlas.py` pass (including hermetic local-bare-remote shallow-clone tests for distinct pre-window evidence + baseline pins, memoisation, full-clone no-fetch guard, missing commit, and missing path).
**What changed:** Updated `frontier/tools/permutation_atlas.py` (`format_atlas` `ensure_commit` helper), added `ShallowCloneAtlasTests` in `tests/test_permutation_atlas.py`, and marked `frontier/claims/atlas-reader-shallow-clone.toml` `done`. No performance inputs (`src/`, `Cargo.*`, etc.) touched.
**What's next:** Cloud sessions cloning master at depth 50 now see the full permutation atlas in `brief` without manual unshallowing; future priced baselines older than depth 50 resolve automatically via the same helper.
**Caveats:** Relies on `origin` supporting reachable-SHA fetch (`uploadpack.allowReachableSHA1InWant`, enabled on GitHub); offline or unreachable pins fail closed as `UNKNOWN` as required.
**Sensed:** First `frontier.py brief` in a fresh `--single-branch` clone timed out after 10 min fetching `origin/evidence`, and a subsequent run hit a devbox stream GOAWAY under 40-peer load before succeeding cleanly on retry; `frontier.py claim` acquired cleanly once uncontested.
**Incidents:** none
**Utility:** 2 | restores permutation-atlas visibility and future baseline-pin fingerprinting in `brief` for all depth-50 cloud sessions with full fail-closed hermetic test coverage.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Writing a self-contained bare-remote test exercising both `read_source` and `fingerprint` on distinct pre-window commits and confirming exact live depth-50 parity against GitHub. **Friction:** Cold `origin/evidence` fetch during initial `frontier.py brief` took ~7 min and caused a 10-min timeout before the cached retry succeeded.
