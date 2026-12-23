# B5: fuzz runs (cloud container, 15 December 2026)

`examples/fuzz.rs` on the fuzz profile (debug assertions and overflow checks on), built from
candidate source identical in its decoder to `976d0850` (the runs were at `7c1d0326`; later commits
add comments and tests only). Every case is held to libbzip2: never different bytes, never bytes
where libbzip2 fails, never a panic.

| mode | seconds | seed | cases | failures | log |
|---|--:|--:|--:|--:|---|
| `classic` (sequential decoder on both kernel sets, parallel decoder; all on the compact path) | 600 | 7 | 1,603,229 | **0** | [`data/fuzz-classic-600s-seed7.txt`](data/fuzz-classic-600s-seed7.txt) |
| `pipeline` (pipelined teams through each default entry point, held to the plain parallel decoder as well) | 300 | 11 | 8,089 | **0** | [`data/fuzz-pipeline-300s-seed11.txt`](data/fuzz-pipeline-300s-seed11.txt) |

The classic run's only divergence class is master's own: 139 randomised blocks that libbzip2
decodes and this decoder refuses by design (`Randomised`). CI's `fuzz-smoke` job runs the five
modes for 30 s each on the PR's exact head.
