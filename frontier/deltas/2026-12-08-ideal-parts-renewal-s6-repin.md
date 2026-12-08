claim: ideal-parts-model-renewal
by: claude-code
outcome: partial
evidence: master aec91bad (fingerprint 98f3f37a4a4259f2); docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s6-registration.md; ideal_oracles 6 passed 1 ignored; bench/ideal_screen.py --smoke SMOKE (VALID)

**What was asked:** restore current paired ideal-parts evidence, starting from the 0.5.24 lockfile fix named by the 7 December narrowing.
**What I found:** the lockfile fix alone would not have produced a runnable recipe. `bench/ideal_screen.py` refuses any fingerprint other than s5's frozen `a3608a9b…` before timing, and master is now `98f3f37a…` (#2663's A6a V2 default, 0.5.24 bump, and net-zero reverts). So a re-pin needs a new pre-data registration, not only a moved tag. Both lockfiles did fail `cargo metadata --locked` at master and pass after the sync.
**What changed:** both screen lockfiles at mibz2 0.5.24; new `renewal-s6-registration.md` (s5 unchanged except the pin and fingerprint, with the performance-input commits since `3d91c2f5` listed); `bench/ideal_screen.py` and the recipe comment point at s6 and its fingerprint; the queue line names the new pin; card question advanced.
**What's next:** after merge, dispatch `run-signal.yml` ready for `bench-ideal-screen` at the merge commit (standing queue authorisation), confirm `ready/bench-ideal-screen` there, then read the i9 bundle back under s5's frozen gate with an independent raw-control review.
**Caveats:** VM smoke timings are not data. `bench/test_ideal_screen.py`'s shallow-fallback test fails here on master too (this git prints `origin/HEAD -> origin/master`); the known `test_screen.py` reaping test fails in this container. `src/pooled.rs` and the research hooks were not audited beyond the oracle tests.
**Incidents:** none
**Utility:** 2 | turns a stale model into a queued, registered renewal on the shipped default.
