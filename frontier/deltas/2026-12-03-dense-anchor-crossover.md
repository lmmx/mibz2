claim: dense-anchor-crossover
by: codex
outcome: partial
evidence: #2428; 8d9d17cd7e7e2fdf525b03bf6c52ebd9c6eefb0a; docs/journal/2026-12-03-dense-anchor-crossover.md; #2391; #2422

**What was asked:** favour guarded low-thread adoption through existing crossover, dispatch calibration and release machinery.
**What I found:** #2422's shipped-relative ratios are 0.821/0.931 at 1/4T and 1.079/1.180/1.227 at 8/10/12T. Intermediate counts and port performance remain unknown. Research T means T workers plus scanner and caller; production trims depend on placement. The research pool requires whole input, so directly wrapping it in BzReader would not preserve streaming/memory contracts.
**What changed:** extended the existing composition-transfer driver/scorer and bench-crossover recipe with a recurring architecture panel: 1–8/10/12T primary, every 1–8T guard, physical pinned and unpinned modes, actual build records, complete-pair rejection and all credible losses reported. Existing transfer decisions are unchanged. Documented integration into §5a/§5c and the minimal guarded production successor, without a second threshold or default activation.
**Validation:** nine scorer tests passed; release build and clippy on available Rust 1.90.0; full-output SHA-256 parity and plan-metadata smoke at 1/2T passed on synthetic multistream input. Smoke timings are not evidence. Registered workstation Rust remains 1.99.1. Shell recipe syntax and frontier check passed (release-doc authority warning corresponds to the explicit user instruction).
**What's next:** independent recipe/registration review, pinned-toolchain CI, exact ready pin and existing bench-crossover queue ownership, then physical readback. No run is queued by this contribution. Use the result to bound a minimal production-pipeline port, then its own §2c/C6/§1–2 and §5c/§3.5 gates. The present PR is not that port and does not satisfy adoption.
**Caveats:** per-arm RSS, malformed-input qualification, held-out block guards and high-concurrency non-regression of the actual port remain outstanding. Do not use the research Vec-output panel as their substitute. Guard noise is unresolved, not waived.
**Incidents:** persisted frontier/incidents/2026-12-03T090000Z-dense-crossover-setup.md
**Utility:** 2 | makes the missing architecture curve reproducible in the existing lifecycle; no delivered decoder gain yet.
