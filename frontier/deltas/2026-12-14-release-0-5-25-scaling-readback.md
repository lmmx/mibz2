claim: release-0-5-25-history
by: claude-code
outcome: done
evidence: §5 release scaling: receipt bench-release-scaling/20261214T090255Z-f09176f144e4, evidence commit f77858454f4f97af2d4c33af7e90cb17b6915617, release-scaling/run-20261214T090301Z.tar.gz sha256 268eae2ef202b76179a618f4fd6a9c4b661476e3c498deda501c4dba66282197 (receipt and .sha256 sidecar match); §5a crossover: receipt bench-crossover/20261214T091410Z-f09176f144e4, evidence commit 091baad6bb84849ede8d5fbf797f92bcae7394cc, crossover/run-20261214T091414Z.tar.gz sha256 8cfab52c68a66c16c6bcf71cdb62cdae41f0f41f4ffb197f147341285532d5db (receipt and sidecar match); both commit.txt f09176f144e4ae3069c69751bcee8a3cc5d9e1c3 (v0.5.25 and py-0.5.25)
verdict: 0.5.25 recorded against 0.5.24 on History (Wikidata 8/10/12T faster beyond noise; 1-4, 16, 20T neutral); team threshold not moved

**§5 release scaling, 0.5.25 against 0.5.24** (i9-10900K, Wikidata x1, 10 paired rounds, `meta.json` arms `0.5.25`, `0.5.24`, `lbzip2 2.5`; 240 rows, one output hash per thread count, no errors). Imported unchanged as `bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.25/` (`recorded/` only).

Ratios are 0.5.24 / 0.5.25 (paired geometric mean, 95% interval); above 1 means 0.5.25 is faster.

| threads | wall | CPU | 0.5.25 MB/s | 0.5.24 MB/s |
|--:|--:|--:|--:|--:|
| 1 | 0.990 [0.957, 1.024] | 0.990 [0.957, 1.024] | 590 | 595 |
| 2 | 0.990 [0.969, 1.010] | 0.997 [0.981, 1.014] | 971 | 988 |
| 4 | 1.000 [0.974, 1.027] | 1.000 [0.981, 1.019] | 1576 | 1578 |
| 8 | 1.137 [1.116, 1.159] | 1.152 [1.139, 1.164] | 4392 | 3880 |
| 10 | 1.089 [1.080, 1.097] | 1.141 [1.135, 1.147] | 4670 | 4284 |
| 12 | 1.048 [1.019, 1.077] | 1.165 [1.122, 1.210] | 4030 | 3820 |
| 16 | 1.008 [0.951, 1.069] | 1.132 [1.070, 1.197] | 4010 | 3936 |
| 20 | 1.028 [0.992, 1.065] | 1.124 [1.085, 1.164] | 4157 | 4052 |

MB/s is output per second, the median round, as the History asset computes it. 0.5.25's peak is 4.67 GB/s at 10 threads (0.5.24: 4.28 GB/s). Peak RSS moved by at most 3 MB either way (42–47 MB from 8 threads up).

**§5.4 within mode** (`bench/clock_modes.py analyze`): at 12 threads the same-mode paired ratio is 1.0424 [1.0129, 1.0727] (n = 9), within-fast 1.0264 [0.9751, 1.0805]; the step is mostly not a mode-occupancy artefact. At 8 and 10 threads the wall-only classifier puts every 0.5.24 round in `slow` and every 0.5.25 round in `fast`, so no within-mode ratio is estimable: the classifier cannot separate a decoder speedup of this size from a mode change on wall time alone. The CPU ratio moves with it (1.15, 1.14), and the §3.5 pre-release gate on a different harness found the same direction at the release candidate `a69b94ad` (8T 0.8776 [0.8684, 0.8870], 10T 0.9103 [0.8911, 0.9298] new/old; `2026-12-14-release-0-5-25-osf-readback`). At 20 threads both builds ran fast in every round and the ratio spans 1.

**§5a crossover at f09176f1** (arm / shipped wall): `workers-w` 1.005 [0.981, 1.030] at 4T, 0.971 [0.954, 0.989] at 5T, 1.669 and 1.765 at 6–7T, 1.065, 1.008 [0.999, 1.016], 1.033 at 8–10T, 1.105–1.208 at 12–20T; `team2` 1.399–5.719 and `team3` 2.018–3.680, every interval above 1.

Every team interval lies wholly above 1 at every count. Under the frozen §5a rule the threshold does **not** move: no team arm is faster than the shipped decoder anywhere. The one interval below 1 is `workers-w` at 5 threads, where `Plan::for_threads` already ships workers (10 physical cores, `WORKERS_BELOW_THREADS = 11`): a same-plan sanity near miss, weighed as noise (the 7 December run read 0.984 [0.942, 1.027] there). The 6 and 7 thread gap, where the forced-workers arm is 1.5–1.8 times slower than the shipped decoder although both plan workers, was already present on 7 December (1.525, 1.518); the forced harness does not reproduce the shipped path there, so those rows measure the harness, not the threshold. Counts above 10 are SMT and reported only.

**Architecture panel: not run.** The dense-anchor architecture contrast failed to build: `cargo build --release --locked` in `bench/composition-transfer/driver` refused to update its `Cargo.lock` after the 0.5.25 version bump (the same stale-lock class #3309 fixes for `bench/moonshot`). Reported only; the plan panel stands. The lock needs the same repair before the next crossover.

**Not in scope here:** the CHANGELOG section and its §5a record stay with the release holder (`release-0-5-24-a6a`, #3309), on the owner's instruction to keep the changelog and the benchmark history apart.

**Utility:** 2 | the shipped release's measured scaling, including absolute throughput, reaches History readers.
