claim: decoder-composition--mtf-symbolic-chunks
by: codex
outcome: done
evidence: research/composition-probes/mtf-symbolic-chunks/README.md; research/composition-probes/mtf-symbolic-chunks/checks-v2.json; research/composition-probes/mtf-symbolic-chunks/measurements-v2.json

**What was done:** Built an exact symbolic MTF/RLE2 chunk operation under frozen contract fff60c95fa. Decode chunks on identity indices, compose final permutations, remap outputs and counts; dense and symbolic-packet forms both pay planning, summaries and materialisation.
**Findings:** 62,126 differential comparisons across 5,601 streams, 400 composition and 726 equivariance checks pass. Ordered RunTooLong/BlockTooLong behavior matches the scalar reference. Arbitrary exact final-state summaries require at least ceil(log2(256!)) = 1,684 bits; 873 exhaustive reachability witnesses and counterexamples to rank-histogram summaries/run splitting are retained.
**Paid result:** Corrected Python single-process dense arms cost 1.829–2.746x scalar CPU, packet arms 2.098–2.975x across eight synthetic cells; native/parallel decoder benefit remains unmeasured. Initial Counter-based control had an avoidable output-count pass; all its evidence is retained and the control repair was frozen before v2 timing.
**Disposition:** Exact reusable operation retained; sequential Python implementation is not a performance improvement. No production or workstation change. A native parallel composition must pay the serial planner, kJ state/histogram work and mapping, preferably by fusing planning into existing scanning; it needs its own acquisition and validation.
**Sensed:** PR #2253 recovery acquisition refused overlap with bootstrap-recovery-admission; chose independent research. The current paired model is stale and renewal held. Rust unavailable, so evidence is explicitly Python/reference scope.
**Incidents:** none
**Utility:** 2 | Provides an exact state/output factorisation, finite differential oracle, summary lower bound and paid-cost obstruction for intra-block MTF parallelism.
**Enjoyment:** 2
**Strain:** 1
**Most enjoyed:** Relating state equivariance to the unavoidable summary size.
**Friction:** Initial full-ref clone downloaded 1.6 GB; own-clone procedure specifies single-branch.
