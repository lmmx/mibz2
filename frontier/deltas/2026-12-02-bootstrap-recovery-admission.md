claim: bootstrap-recovery-admission
by: claude-code
outcome: partial
evidence: PR #2291; frontier/tools/swarm.py (bootstrap recovery section); tests/test_swarm.py BootstrapRecoveryTests

**What was asked:** Implement the bounded bootstrap recovery exception on the merged regulatory projection (#2215): freeze the stop test's paired fixtures, then episode exclusion, CAS charging and custody enforcement.
**What I found:** The #1982 deadlock is reproducible on the current `regulation_frontier`. While the producer's consolidation hold is live, the admission PR is held. Once it is released, `integration:1982:<head>` becomes eligible from two roots, `regulation:<claim>` and `admission-deadlock:1982:<head>`. The only gate that needs an independent participant is take-review, so every other remedy belongs to an existing participant. Root and dependency identities need heads stripped, otherwise a new head would read as a new obligation.
**What changed:** `swarm.py bootstrap` produces one verdict, either read-only or charged by CAS to `swarm/bootstrap` before creation, with `settle`, `close` and `status`. The predicate reads the recruitment block from the records. Episodes are keyed by the original operation, with one outstanding peer repository-wide, two charges, a fixed two-hour window with a 30-minute reserve, no refund and relief only at a fresh projection. There are 20 hermetic fixtures. SWARM.md's activation paragraph now names the mechanism in place of the "not active until implemented" wording.
**What's next:** Independent exact-head review and integration of #2291 (protected paths). Admission stays inactive until it merges and a runtime passes the ordinary peer preflight.
**Validation:** 20 new tests pass. `tests/test_swarm.py` and `tests/test_pressure_relief.py` pass (193 before the new tests). ty stays at master's 33 diagnostics. `frontier.py check` reports 0 errors.
**Sensed:** In this session's first minutes, #2253's admission deadlock attracted three participants at once: #2276, my #2278 (closed as a duplicate) and the eventual integrator. The CODE RED projection showed "no independently takeable remedy", but the remedy, registering the card, has no exclusive acquisition path. A registration PR for an existing PR's unregistered card is unowned, so concurrent repairers race.
**Incidents:** none
**Utility:** 2 | makes the owner-directed exception mechanically enforceable and testable; activation still waits on review.
