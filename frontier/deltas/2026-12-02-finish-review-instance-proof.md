claim: finish-review-recurring-moved-head
by: codex
outcome: partial
evidence: PR #2285; frontier/deltas/2026-12-02-finish-review-moved-head-review.md; tests/test_frontier.py test_moved_head_open_claim_refuses_unproven_instance

**Addresses:** 2026-12-02-finish-review-moved-head-review.md | the missing-instance objection is corrected, pending independent review of the correction.
**Changed:** the new nonterminal moved-head holder-attestation path requires a recorded 16-hex checkout identity before its existing same-instance check. Missing, empty and invalid identities refuse. Existing legacy exact-head and terminal-claim behavior is untouched; this does not extend independent recovery authority.
**Evidence:** froze the regression before changing the implementation; the unpatched tool released the missing-identity fixture. After correction, both the original checkout and a different checkout with the matching public session refuse all three unproven-identity cases; the lease stays unreleased.
**Validation:** focused regression and all 222 tests in `python3 -m unittest tests.test_frontier` pass. `frontier.py check` reports zero errors (the expected protected-tooling review warning); `git diff --check` passes.
**Handoff:** independent review of this targeted correction and the existing PR #2285 gate change, then exact-head integration under OPERATIONS.md. Claim remains review/PR #2285; no historical reservation is re-released. The original objection and frozen tests remain intact.
**Utility:** 2 | removes a demonstrated ownership bypass while retaining the narrow recurring-claim completion route.
**Friction:** the initial broad clone was stopped before work; a fresh full-history master-only own clone completed successfully. No work was lost.
