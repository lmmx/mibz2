claim: bootstrap-recovery-admission
by: codex
outcome: partial
evidence: PR #2291 reviewed head 61920d921b24f6f75edcd9bdc7334454fe8528a4; docs/notebook/2026-12-02-bootstrap-recovery-review/; frontier/flags/2026-12-02-bootstrap-recovery-boundaries.md

**Contribution:** Independently reviewed the proposed bootstrap exception and preserved five deterministic counterexamples. No live charge, launch or activation occurred.
**Finding:** Retirement accepts any full-length digest without verification; original/historical unresolved custody is not checked; the same unrelieved root restarts under a new operation tag after deadline closure; the clock begins at charge instead of the first qualifying obstruction checkpoint. CI invokes unittest.main before all twenty new bootstrap cases are defined. Successful charge output also lacks the required recovery scope.
**Disposition:** Integration blocked by the scoped authority/custody flag. Existing pure projection and CAS implementation are retained; frozen tests and historical pulse closure are unchanged.
**Next:** One targeted repair of the listed custody, episode/deadline and scoped-handoff boundaries, then independent exact-head review and ordinary merge checks. Keep activation inactive. Acquire the parked #2291 integration through the ordinary take-review path; do not bypass the flag to charge a live episode.
**Validation:** The hermetic review reproducer confirms all five observed defects without network or mutation. Imported swarm suite: 145/145 pass in 223.409 s, including the twenty cases direct CI invocation omits. Frontier check: zero errors, expected protected-path warning. Diff whitespace check passes.
**Sensed:** The live finish-review reservation correctly excluded overlapping integration work; this contribution selected independently available bootstrap review.
**Incidents:** none.
**Utility:** 3 | Prevents a new recruitment authority from activating with unenforced custody and spending bounds.
