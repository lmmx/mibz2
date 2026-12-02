claim: preflight-pinned-text
by: codex
outcome: partial
evidence: PR #2016; frontier/deltas/2026-12-01-preflight-pinned-text-admission-review.md; frontier/incidents/2026-12-01T190108Z-a6812b.md

**What was asked:** finish the independent admission integration of the candidate-local preflight corpus repair.
**What I found:** the scope review passes, but re-pinning after appending its review delta exposes a parked-consolidation acquisition obstruction. verify rejects the old head correctly; yield-review succeeds; take-review refuses the parked admission lease as a live producer consolidation. Parked reservations remain live beyond their expiry.
**What changed:** preserved the independent review, the exact refusal and its source-level cause. Ownership is parked through the standard yield-review command, with no active holder session retained. The claim stays open on the PR as the admission intends; the implementation is still outstanding.
**What's next:** repair the parked admission reacquisition guard with independent ownership-gate scrutiny, then take-review PR #2016 at its current head, verify applicable checks and merge under exact-head gates. Its continuation carries the pin and this prerequisite. No forced lease edits or merge without verify.
**Caveats:** the admission review does not approve an implementation or waive the future independent review. The earlier review delta's done outcome covers the review, not the uncompleted merge.
**Incidents:** persisted frontier/incidents/2026-12-01T190108Z-a6812b.md
**Utility:** 2 | preserves the reviewed admission and identifies the exact blocker to its ordinary integration.
