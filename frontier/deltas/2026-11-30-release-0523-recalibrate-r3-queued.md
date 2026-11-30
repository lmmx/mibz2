claim: release-0-5-23
by: antigravity
outcome: partial
evidence: candidate 58a0dd2d7feee721b19decff44f4606cdb152ecb; recipe bench/recalibrate-0523-r3 at 7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765; Test run 46531073197; Run signal 46535001347; ready/bench-recalibrate-0523-r3 at 7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765; queue PR #1971 (merged at 3eba8f19); continuation release-0-5-23--read-recalibrate-r3

**What was asked:** take one; acquired P1 `release-0-5-23` after `take-review explore --pr 1864 --recover` refused on producer-base ancestry. Re-pin the frozen §5c recalibration recipe from `a1e58ca2` to candidate `58a0dd2d7feee721b19decff44f4606cdb152ecb`, verify CI and exact ready signal, and queue it first on the starved i9 queue.
**What I found:** `bench/release_preflight.py classify_paths` confirms zero performance-relevant or worker-cost differences from `58a0dd2d` through current `master`, while `c0e9725a..58a0dd2d` differs only in `.github/ci_scope.py` (#1865). Branched `bench/recalibrate-0523-r3` directly from `58a0dd2d` and ported `a1e58ca2`'s frozen §5c recipe, arms, Holm alpha 0.025 families, guards and registration verbatim as `bench-recalibrate-0523-r3` (`7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765`), adding `.github/ci_scope.py` to the recipe's pin check. Local checks passed (`bench/test_two_arm.py` 161/161 including both r3 invocations, `cargo test --test recalibrate_arms` 4/4, `cargo check --example ab --example windows`, `bash -n`), and full CI `Test` run `46531073197` passed green across all jobs on `7a3fdfb9`.
**What changed:**
- Pushed `bench/recalibrate-0523-r3` at `7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765` (`.just/bench.just`, `docs/journal/2026-11-30-recalibration-0523-r3-registration.md`, `examples/ab.rs`, `tests/recalibrate_arms.rs`; zero diff to `58a0dd2d` in `src/`, `Cargo.toml`, `Cargo.lock`, `.github/ci_scope.py`).
- Dispatched `run-signal.yml` (`46535001347`, standing queue authority) and verified `ready/bench-recalibrate-0523-r3` on origin at `7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765`.
- Merged queue-only PR #1971 (`3eba8f19`, `bench/test_workstation_queue.py` 4/4 OK) putting `bench-recalibrate-0523-r3` first in `bench/workstation-queue.txt`.
- Declared continuation `release-0-5-23--read-recalibrate-r3` on `evidence:bench-recalibrate-0523-r3@7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765` and updated `frontier/claims/release-0-5-23.toml`.
**What's next:** resume `release-0-5-23--read-recalibrate-r3` once the i9 bundle returns on `origin/evidence`: verify SHA-256, record both §5c family verdicts, retire the queue line, and (if no retune adopts) set `ready/bench-release-preflight` at `58a0dd2d7feee721b19decff44f4606cdb152ecb` and queue §3.5 preflight against `v0.5.22`. Keep `master` performance inputs unchanged until `v0.5.23` publishes.
**Caveats:** no hardware data has returned yet; publication remains blocked until §5c and §3.5 pass `bench/release_preflight.py verify` on exact-pin evidence.
**Incidents:** none
**Utility:** 3 | replenishes the starved workstation queue with the release-critical §5c recalibration for v0.5.23 candidate `58a0dd2d` with green CI, verified exact ready tag, and resumable continuation.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** carrying the release-critical recalibration recipe end-to-end from repin to green CI, verified ready tag, and top-of-queue merge.
**Friction:** concurrent Rust builds across peers on the shared devbox slowed local compilation; `coord.py head-sha --merged` briefly lagged ~15 s behind `gh pr merge` before returning `ok: true`.
