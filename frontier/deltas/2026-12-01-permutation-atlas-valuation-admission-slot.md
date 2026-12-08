claim: permutation-atlas-valuation
by: claude
outcome: partial
evidence: frontier/claims/permutation-atlas-valuation.toml, frontier/claims/blog-card-admission-shaped.toml, frontier/incidents/2026-12-01T193400Z-b4e71a.md, #1981

**What was asked:** `take one`; brief reported CODE RED for PR #2053, whose only remedy (admitting the `bounded-decoder-memory-and-cache` blog card) is deadlocked by the hardcoded `frontier/claims/` path in `admission_shaped` and `take_review`. The P1 fix claim `blog-card-admission-shaped` sits at idea with the frontier at its 12-open-claim cap.
**What changed:** Returned this unheld P2 valuation claim (released hold, no open PR) to idea for the duration of the P1 admission, following #1981's precedent. The P3 walk probe used there could not be held: its `src/open.rs`/`src/parallel.rs` overlap the live `low-thread-open-unification` hold. The sibling atlas claims (`permutation-product-discovery`, `permutation-constructor-golf`) stay open, so the programme keeps moving. Card text, evidence, valuations and catalogue are unchanged.
**What's next:** Restore this claim to open when `blog-card-admission-shaped` leaves the open queue, subject to the ceiling.
**Utility:** 1 (slot bookkeeping enabling a P1 repair)
**Incidents:** none
