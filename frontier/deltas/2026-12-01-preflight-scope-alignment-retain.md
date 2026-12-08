claim: preflight-scope-alignment
by: codex
outcome: done
evidence: 10a0022c9179be1fb8b0400874b05d2e4ce780ea; frontier/deltas/2026-12-01-preflight-scope-audit.md

**What was asked:** consolidate the changed-premise release-scope obligation without changing its frozen gate.
**What I found:** the normal frontier classifier already reuses preflight; replaying c0e9725a -> df39b77b returns invalidated=true for .github/ci_scope.py despite identical fingerprints. A fingerprint alone cannot substantiate the earlier missed-warning explanation. Eleven path cases locate remaining disagreements: the unavailable-classifier fallback accepts build/release workflows as metadata, the recalibration freshness predicate exceeds the worker classifier, and examples/ab.rs is in the fingerprint but classified as metadata.
**What changed:** retained and narrowed the claim question; added an audit delta with the source matrix and reproducible read-only inspection. The stop test, priority, status, ownership and all historical verdicts are unchanged.
**What's next:** integrate the card-and-records consolidation through independent take-review after the producer hold releases (the idea-state verify gate requires an integration lease), then implement the existing between-release claim with unavailable-classifier coverage and independent exact-head review; preserve conservative compiler/build-input handling. Release 0.5.23 is already complete.
**Caveats:** this is not an implementation, runtime regression test or historical UI replay; current classification does not prove what a prior session displayed.
**Sensed:** the advertised #1864 recovery refused producer-base ancestry before acquisition; existing recovery-producer-base-ancestry owns that known mismatch. Two consolidation acquisitions lost the shared admission CAS; the third printed acquired.
**Incidents:** persisted frontier/incidents/2026-12-01T181000Z-c294a7.md; the first release push failed in remote object unpacking, and one fresh ordinary release succeeded. Also persisted frontier/incidents/2026-12-01T181110Z-62f3ab.md for gh pr edit hitting retired GraphQL projectCards.
**Utility:** 2 | removes an incorrect implementation premise and identifies concrete remaining release-scope branches.
**Retain obligations:** ce54b121f168 | normal-path invalidation already works for the cited edit, but the freshness and unavailable-classifier discrepancies remain; narrow the implementation rather than drop the obligation.
