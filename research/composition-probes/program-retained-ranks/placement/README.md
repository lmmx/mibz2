# Is `random`'s CI loss at #3940 a matter of where the code sits?

Diagnostic, frozen before its data. It decides no default and changes no source. Branch only: `sweep.yml` here is replaced by this job.

**Why.** CI's bench at #3940's `3e28f5db` has `random` at +6.9% [5.3, 8.6] at 1 thread and +7.4% [4.4, 10.5] at 2 on an EPYC 9V45. The
instructions executed and the four hottest functions' machine code are the base's. `mtf_avx2_compact` starts 16 bytes into a cache line in the
base and at 0 in the head.

**Arms.** `ab` built from master 371555799c (`base`) and 3e28f5db (`head`), each as shipped and with every function on a 64-byte boundary
(`-C llvm-args=-align-all-functions=6`: `base64`, `head64`), so that the hot functions' offsets agree in both. One process a decode, 24
rounds, the order rotated. `random` at 1 and 2 threads, `records` at 1. Scale 4, as CI.

**Machines.** Eight jobs. A runner's CPU cannot be chosen; every job is reported, and only those on an EPYC 9V45 decide.

**Rule**, `random` at 1 thread, geometric mean ratio with its 95% interval, on each deciding job:
- **Not reproduced:** `head/base` includes 1.
- **Placement:** `head/base` is wholly above 1.03 and `head64/base64` is wholly below 1.02.
- **The feature:** `head64/base64` is wholly above 1.02.
- **Unresolved:** anything else, jobs that disagree, or no such CPU drawn. No second dispatch to change an answer; one more only if no
  EPYC 9V45 was drawn.

**Prediction.** Placement, with `base64/base` near 1.07 too: the loss without the feature.

**Dispatch 1 (run 51590537464) measured nothing.** Builds side by side raced to install `rust-toolchain.toml`'s
clippy and rustfmt, some failed, and a bare `wait` hid that, so arms were missing. All eight jobs stopped before timing anything, one of them on
an EPYC 9V45. The harness is repaired and dispatched again. Arms, rule and prediction are unchanged.

**Dispatch 2 (run 51603685610, head 3e28f5db), stopped with two or three of eight jobs done** because #3940's head moved. `random` at 1 thread, `head/base`, then
`head64/base64`: EPYC 9V45 1.039 [0.996, 1.085], 1.004 [0.990, 1.019]; EPYC 9V74 1.000 [0.987, 1.014], 1.029 [0.992, 1.067]. By the rule the one deciding
job is *not reproduced*, on an interval too wide to exclude a 7% loss. A job that finished later is in the run's logs.

# Second test: the head that would ship

Frozen before its data. Head `21115bc3d4400290bd5f465c7b2c7987d012da1b`, whose four hot functions start at the same offsets in a cache line as 3e28f5db's
(`mtf_avx2_compact` at 0, against 16 in the base). Same arms, machines and base source (master's `src/` has not moved). Changed for power, and for no
other reason: 120 rounds of `random` at 1 thread and 60 at 2, `records` dropped.

**Rule.** `random` at 1 thread, all rounds of all EPYC 9V45 jobs taken together, paired within a round, geometric mean and 95% interval:
- **No loss:** `head/base` wholly below 1.03.
- **Placement:** `head/base` wholly above 1.03 and `head64/base64` wholly below 1.02.
- **The feature:** `head64/base64` wholly above 1.02.
- **Unresolved:** anything else, or no EPYC 9V45 drawn. One more dispatch only if none was drawn.

2 threads is reported beside it. **Prediction:** placement, with `head/base` 1.04 to 1.07.

# Corrections (24 December 2026, before any EPYC 9V45 job of the second test has reported), for review 6498257690

1. **A `records` loss was left out of the first test's reading.** The same EPYC 9V45 job has `records` at 1 thread at 1.043 [1.020, 1.067] as built and 1.009
   [0.999, 1.020] aligned. CI had it at +4.0% [1.8, 6.2] on that CPU. It is inside the policy's 5%, and it is a loss seen twice. The second test
   dropped `records` for time without saying that it had shown one.
2. **`mtf_avx2_compact`'s offset does not explain that job.** It is at 0 in both `head` and `head64`, yet `head64/head` is 0.949 [0.943, 0.956] on `random`. It moves from 16 to
   0 between `base` and `base64`, yet that ratio is 0.982 [0.940, 1.027]. Where something else sits may still be the cause. "Placement" in the
   rule means any placement, and no function is named.
3. **The pooled interval treats rounds from different machines as independent**, so it is too narrow where jobs disagree. Every job is reported beside it.

# Second test, read back (run 51612008472): Unresolved, no EPYC 9V45

By the rule. All eight jobs succeeded and none drew that CPU (`results/second-test.txt`, every round). So there is no pooled figure. `random`, `head/base` as built, then `head64/base64`:

| job | CPU | 1 thread | aligned | 2 threads | aligned |
|---|---|--:|--:|--:|--:|
| 1 | EPYC 7763 | 1.002 [1.000, 1.005] | 1.001 [0.999, 1.004] | 0.985 [0.970, 0.999] | 1.020 [1.000, 1.040] |
| 6 | EPYC 7763 | 1.002 [1.000, 1.004] | 0.998 [0.996, 1.001] | 1.002 [0.980, 1.024] | 1.009 [0.984, 1.034] |
| 7 | EPYC 7763 | 1.002 [1.000, 1.004] | 0.999 [0.996, 1.002] | 0.994 [0.978, 1.010] | 1.001 [0.980, 1.023] |
| 8 | EPYC 7763 | 1.004 [1.001, 1.007] | 1.002 [0.999, 1.006] | 0.995 [0.975, 1.015] | 0.995 [0.976, 1.014] |
| 2 | EPYC 9V74 | 0.986 [0.975, 0.998] | 1.007 [0.998, 1.016] | 0.977 [0.955, 0.999] | 0.998 [0.975, 1.022] |
| 3 | EPYC 9V74 | 1.004 [0.993, 1.016] | 0.994 [0.984, 1.005] | 0.980 [0.957, 1.003] | 0.985 [0.963, 1.007] |
| 4 | Xeon 6975P-C | 0.979 [0.973, 0.985] | 1.002 [0.995, 1.009] | 0.979 [0.964, 0.994] | 1.017 [0.995, 1.039] |
| 5 | Xeon 6975P-C | 0.975 [0.969, 0.980] | 0.998 [0.992, 1.005] | 0.989 [0.968, 1.011] | 0.981 [0.960, 1.002] |

- On these three CPUs `random` is at most 0.4% slower at 1 thread and nowhere slower beyond noise at 2. CI's loss has been seen on the EPYC 9V45 alone.
- With every function on a 64-byte boundary, no job is slower beyond noise at 1 thread (at most 0.7%). At 2, job 1 is, by 2.0% [0.0, 4.0]. On the Xeon the as-built head is 2 to 3% *faster*, and `base64` gains the
  same: how the build is laid out moves `random` by that much there, with no feature involved.
- None of this says what happens on an EPYC 9V45. The rule allows one more dispatch, because none was drawn. It waits until the 0.5.36 History
  charts are published, so as not to take their runners.

# Last dispatch, read back (run 51644712078): Unresolved, no EPYC 9V45

By the rule, and the rule allows no further dispatch, so this diagnostic closes unresolved. All eight jobs succeeded and none drew that CPU
(`results/last-dispatch.txt`, every round). `random`, `head/base` as built, then `head64/base64`:

| job | CPU | 1 thread | aligned | 2 threads | aligned |
|---|---|--:|--:|--:|--:|
| 1 | EPYC 7763 | 1.004 [1.000, 1.008] | 1.000 [0.997, 1.003] | 0.983 [0.962, 1.004] | 1.001 [0.983, 1.019] |
| 2 | EPYC 9V74 | 1.002 [0.990, 1.014] | 0.999 [0.990, 1.009] | 0.994 [0.967, 1.021] | 1.004 [0.982, 1.025] |
| 3 | EPYC 9V74 | 0.993 [0.979, 1.007] | 0.997 [0.988, 1.005] | 0.990 [0.964, 1.016] | 1.003 [0.979, 1.027] |
| 4 | EPYC 9V74 | 1.004 [0.993, 1.015] | 1.003 [0.995, 1.010] | 1.014 [0.993, 1.036] | 0.993 [0.970, 1.016] |
| 6 | EPYC 9V74 | 0.999 [0.993, 1.006] | 1.001 [0.991, 1.011] | 0.995 [0.971, 1.019] | 0.994 [0.974, 1.014] |
| 7 | EPYC 9V74 | 1.002 [0.995, 1.010] | 0.995 [0.980, 1.009] | 1.000 [0.971, 1.030] | 0.990 [0.968, 1.012] |
| 5 | Xeon 8573C | 0.978 [0.974, 0.983] | 0.999 [0.991, 1.007] | 0.976 [0.955, 0.998] | 0.990 [0.970, 1.011] |
| 8 | Xeon 8370C | 0.992 [0.989, 0.996] | 1.001 [0.997, 1.004] | 0.992 [0.966, 1.018] | 0.999 [0.973, 1.026] |

- No job here is slower beyond noise at either thread count, as built or aligned. Both dispatches together: sixteen jobs on five CPUs. At 1 thread
  `head/base` is at most 0.4% slower, and at 2 threads no as-built job is slower beyond noise.
- The cause of CI's loss on the EPYC 9V45 is **not known**. These jobs cannot say whether it is placement or the feature there, and the CPUs above
  are not evidence about that one.
- CI's 2-thread figures time the streaming decoder. Pull request 4028 changes that decoder's kernel at 2 and 3 threads, so once it merges they
  need measuring again at the head that would merge. The 1-thread figures are not affected by it.
