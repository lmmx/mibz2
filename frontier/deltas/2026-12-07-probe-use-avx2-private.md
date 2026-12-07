claim: decoder-composition--probe-ll-capacity-floor-wrap
by: claude-code
outcome: partial
evidence: research/composition-probes/direct-mtf-openlf-reverse-simd/src/direct_mtf.rs; delta 2026-12-07-probe-ll-capacity-floor-wrap-b5-review.md

**What was asked:** the independent B5 review of #2737 (recorded in #2740) noted, outside that diff, that `DirectMtfScratch::use_avx2` was a `pub` field while the safe flushes take the `#[target_feature(enable = "avx2,…")]` paths on its value alone, so safe code could set it on a host without AVX2/BMI2. It named the smallest repair: make the field private.
**What changed:** the field is private; it is set only by `Default` from `detect_avx2_bmi2()`. No unsafe code changed, and no reader outside the file used the field (the only dependent crate, openlf-obstruction-dmtf-v2-compose, constructs it through `Default` and still builds with all targets). The crate's 12 tests pass in release; clippy is clean.
**What's next:** none for this investigation; #2737 is integrated as d5c52a6d.
**Caveats:** research code only; nothing timed. Narrows a safe API; adds no unsafe code, so no new B5 review is required for it.
**Utility:** 1 | closes the last soundness lead the review left in this probe.
