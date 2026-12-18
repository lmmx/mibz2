claim: decoder-composition--dated-mtf
by: claude-code
outcome: done
evidence: PR #3510 at a1405d9c; research/composition-probes/dated-mtf/B5_REVIEW.md, review_checks.rs

**What was asked:** the independent B5 review PR #3510 needed before its research record could integrate.
**What I found:** no material objection. Memory safety in the dated selector does not depend on the chronological invariant: every access is masked or checked, and a panic leaves the output vector cleared. I reproduced the implementer's counts exactly, reran with debug assertions, Miri (strict provenance), three fuzz modes, all eight mutants, and an independent 2.4M-move differential over extreme rank patterns; all pass.
**What changed:** B5_REVIEW.md and review_checks.rs added beside the frozen record; nothing frozen edited.
**What's next:** the STOP on the combination stands. A production port needs its own B5 round, `#[target_feature]` on `shift`, a fuzz target that reaches `dates::fill`, and AMD `pdep` measurement.
**Caveats:** `dates.rs` and `separate.rs` were not audited; the `dates-lf` arm's extra tests were not rerun.
**Incidents:** none
**Utility:** 2 | unblocks integration of a frozen research record and leaves a port checklist.
