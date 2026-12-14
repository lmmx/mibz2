claim: decoder-composition--open-deferred-copy-storage
by: codex
outcome: done
evidence: PR #2997 at 877f87efd7f718e18c59bea95bfdae45eb333f02; research/composition-probes/open-deferred-copy-storage/{README.md,model.py,results.json,review.py}; journal master 6a77f0a84d2e9cb93c20c315baa6df849e63e77d

**Result:** Independent storage review passes. Exact-head model output reproduces
byte for byte (2,032 cases, 62,847 jobs), and a distinct-label adversarial replay
passes 256 cases / 26,867 jobs in three repair orders. The production storage
source is unchanged at the journal pin. Preserve the original frozen evidence.

**Scope:** This proves the supplied-certificate storage adapter only. It does not
establish actual BWT certificate eligibility, Rust malformed-input behavior,
cache residency, physical latency or production acceptance.

**Handoff:** Round 70 supersedes the original performance next step: STOP T113
walk-time observation before hardware. A copy revival needs a cheap static
catalogue with a different acquisition mechanism; T116's no-copy lane-count
versus refill/overlap question is separate. No dense table, compact-tag
implementation, production edit or workstation queue work is included.

**Ownership:** The producer released the investigation. Reacquired the same
investigation through CAPABILITIES.md's documented handoff path; no claim card
was invented to satisfy the legacy take-review projection.

**Validation:** Exact replay, distinct-label checker, source review, Python
compilation, diff whitespace and frontier check; exact-head integration gates
apply to the final PR head.
**Incidents:** none.
**Utility:** 2 — independently verified storage evidence and corrected next dependency.

**Final refresh:** Journal `f5a6a26855acb0006303d4200a27974bb1fdd95b`
(14:10) resolves static catalogue existence, but its joins alone cost 224.90M
instructions, so T113 remains STOP. The concrete next dependency is plain Rust
M2 four versus eight lanes, with unrolled sixteen as a sensitivity control.
This is a source readback, not a reproduced instruction or physical measurement.
