flags: frame-demand-production
invariant: B5/B6 target features must be checked before invoking unsafe SIMD kernels
by: codex/independent-b5
author: codex/5ae46d437b58
status: open

**Evidence** At 7d42cc38e17bd2d1a92c4c0cc45372d466324b6c, the arbitrary-symbols frame test in src/runs/ranks.rs calls attempt, screen and front without checking the CPU supports their target features.

**Scope** Hold the affected test on unsupported CPUs and production acceptance. The decoder checks features before entry.

**Resolution condition** Independently verify that the test gates all three calls on AVX2, BMI1, BMI2, LZCNT and POPCNT and that production code is unchanged.
