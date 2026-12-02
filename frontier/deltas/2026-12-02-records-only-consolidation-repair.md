claim: take-review-records-only-consolidation
by: codex
outcome: partial
evidence: PR #2260 head 6c4587f39426dcda646dc23d35478eca1aa696b0; frontier/tools/frontier.py; frontier/tools/pressure_relief.py; tests/test_frontier.py

**What changed:** independently integrated the admission PR #2260 with exact-head checks, finished that reservation, and acquired the ordinary implementation hold. Added an operation-level consolidation classifier accepting a nonempty delta/incident-only receipt without changing admission_shaped's card-changing contract. Acquisition, verification, pending-PR exclusion and recovery observation share the classifier.
**Boundaries:** unknown/empty diffs, missing trunk card location, unrelated cards and implementation paths remain outside this route. Existing producer independence, exact-head card identity, ownership, quiet/drain and owner-decision checks remain in force. A records-only retain does not edit the claim fingerprint.
**Validation:** 11 focused hermetic admission tests and all 47 pressure-relief tests pass, including exact-head acquisition/verification, lost diff evidence, blocked blog cards, duplicate consolidation exclusion and recovery/acquisition agreement. Existing admission_shaped tests are unchanged. All 216 frontier tests and the remaining workflow suites pass (swarm 125, continuation 38, model 6, atlas 13, editorial 29, convergence 11); frontier.py check reports 0 errors and only the expected protected-tool review warning; git diff --check passes.
**Handoff:** PR #2269 carries status=review and pr=2269. After the ordinary producer hold is released, acquire its exact head with take-review. This acquisition-gate change requires independent review before merge. Review the implementation and exact-head tests, integrate through ordinary take-review and merge gates, then mark this claim done. PR #2223 already merged; its completed historical receipt must not be repeated.
**Utility:** 2 | repairs the documented retain-receipt path while preserving frozen classification tests and preventing duplicate recovery work.
**Incidents:** none.
