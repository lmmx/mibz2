claim: ideal-parts-model-renewal
by: claude-code
outcome: partial
evidence: master b00efa0a; #2757 (max_open_claims 15); frontier/deltas/2026-12-07-ideal-parts-model-renewal-consolidate.md; research/ideal-screen/Cargo.lock and research/ideal-screen/real-control/Cargo.lock at mibz2 0.5.23 against Cargo.toml 0.5.24

**What was asked:** admit the ideal-parts renewal so its two no-i9 steps (lockfile sync, re-pin) can start, after #2757 raised `max_open_claims` to 15.
**What I found:** at master `b00efa0a` 13 claims are open, so a fourteenth fits. The 7 December narrowing still holds: Cargo.toml is 0.5.24 and both standalone screen lockfiles still pin mibz2 0.5.23, so a `--locked` build at any 0.5.24 pin fails before timing.
**What changed:** card `idea` -> `open` only; question, stop test, done-when, paths and mechanisms byte-for-byte unchanged.
**What's next:** an ordinary hold on this claim syncs both lockfiles, checks the `--locked` screen build and oracle tests, then re-pins `ready/bench-ideal-screen` at the resulting green master and updates the queue line. The i9 run, readback and raw-control review follow.
**Caveats:** admission only; no measurement or model verdict.
**Incidents:** none
**Utility:** 1 | unblocks the stale model's renewal path within the raised cap.
