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
