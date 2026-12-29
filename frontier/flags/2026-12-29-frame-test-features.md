flags: frame-demand-production
invariant: B5/B6 target features must be checked before invoking unsafe SIMD kernels
by: codex/independent-b5
author: codex/5ae46d437b58
status: resolved
resolved_by: codex/independent-b5

**Evidence** At 7d42cc38e17bd2d1a92c4c0cc45372d466324b6c, the arbitrary-symbols frame test in src/runs/ranks.rs calls attempt, screen and front without checking the CPU supports their target features.

**Scope** Hold the affected test on unsupported CPUs and production acceptance. The decoder checks features before entry.

**Resolution condition** Independently verify that the test gates all three calls on AVX2, BMI1, BMI2, LZCNT and POPCNT and that production code is unchanged.

**Resolution** I independently compared 8c4674c204b2529ce5e6caa6034fa195cb238c99 with 7d42cc38e17bd2d1a92c4c0cc45372d466324b6c. The only source edits are in the test module. The new early return precedes all three calls. Its `on()` helper requires AVX2 and BMI1 through `Kernels::detect().avx2` and checks BMI2, LZCNT and POPCNT directly. This resolves the CPU feature objection. I did not implement the decoder or the correction.
