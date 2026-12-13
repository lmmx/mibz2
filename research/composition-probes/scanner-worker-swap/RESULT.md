# Role transposition on the last two permitted CPUs · paid result

One C5 `bench-release-scaling` attempt under the frozen [plan](PLAN.md) and run card `scanner-worker-swap-queue`. NEW Worker `67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991` has a tree identical to the green `ad7679f133286f082a269952a2d4f029ece5a7e4` (#3155). Its parent is OLD Issuer `b772bec115f1d46c3ad7f6020575ad7b1af7336d` (#3154), which [#3162](../../../frontier/deltas/2026-12-13-scanner-worker-swap-queue-lineage.md) needed so that a single-branch fetch reaches both pins. The first signal, at `ad7679f1`, ended before any timing and is not part of this result.

## Evidence

- Attempt `bench-release-scaling/20261213T020542Z-67aa05c1f6e4`, 02:05:42Z to 02:17:05Z, exit 0, i9-10900K.
- Bundle `release-scaling/run-20261213T020549Z.tar.gz` on `origin/evidence` at `eac89643b76675678f609e2e43b53d334c82f893`, 34,193 bytes. Its SHA-256 `6e14ef0f21be1bdd4dd1809e23d17d810463e66a3f07543b4372207d62c8461b` matches the receipt and the sidecar.
- [readback.py](readback.py) was frozen and pushed at 02:05:34Z, before the result. Its plumbing was checked against the #3152 bundle. It applies only the instrument and topology assertions of [scanner-edge/readback.py](../scanner-edge/readback.py):
  - pins and their order;
  - 431 windows;
  - 240 successful rows of 209,700,196 bytes with hash `a8830caee5c511a6`;
  - recorded equal to raw;
  - `ab summary` reproduced byte for byte;
  - the 20-CPU/10-core i9 with siblings i and i+10;
  - the spinner on 19, overlapping only at ten;
  - masks 0..9 and 0..7;
  - scanner, reader and seven or six numbered workers.

  All of them pass. The `ab` used was built at `ad7679f1`, whose `examples/` is identical to that of `67aa05c1` and `97c58e60`.
- Output: [paid.txt](paid.txt). Reproduce from a verified extraction with `python3 -B research/composition-probes/scanner-worker-swap/readback.py "$R" "$AB"`.

## Frozen decision

| Requested | Worker median wall ms | Issuer median wall ms | Issuer / Worker wall, paired 95% | CPU ratio |
|---:|---:|---:|---|---|
| **10** | 52.15 | 61.10 | **1.167 [1.155, 1.179]** | 0.984 [0.977, 0.991] |
| 8 | 54.70 | 54.60 | 0.991 [0.976, 1.006] | 1.006 [0.996, 1.016] |

**VALID. Supports a material role premium.** The lower bound at ten, 1.155, exceeds 1.100. Issuer was slower in all ten pairs, with Worker first in every pair. The eight-request control lies wholly inside [0.950, 1.050], which supports specificity descriptively. Other widths are descriptive, and their intervals are wide: 12, 16 and 20 all span 1.

## What it says, and what it does not

With both roles pinned to the same pair, the arm that gives CPU 9 to the issuer takes about 9 ms (17%) longer than the arm that gives it to worker zero. The Issuer arm also spends slightly *less* process CPU. The lost time is therefore elapsed time that the other workers do not fill, not extra work. On this workload, at this width, the position of the sole issuer has considerably more leverage than the position of one substitutable worker.

Descriptive only, across separate runs and not a frozen comparison: #3152's End arm, with the scanner alone on 9, had a median of 61.40 ms, close to this Issuer arm's 61.10. Its Inner arm, with the scanner on 8 and the other endpoint free, had 48.30 ms. This run's Worker arm, with the scanner on 8 and worker zero on 9, had 52.15 ms. Most of the endpoint cost that #3152 found accompanies the issuer. A smaller cost, perhaps a few milliseconds, may accompany a worker there. That second difference has no paired interval and must not be read as one.

Limits:

- CPU 9 is the SMT sibling of the spinner's CPU 19. This test cannot separate a pure SMT cost from other properties of that position, and it makes no claim about equal worker loads, dedicated ownership or job allocation.
- The scanner and worker-zero tick samples in [paid.txt](paid.txt) show activity only.
- Lab source only. No retry, integration or adoption. Both lab arms and the carrier branch stay unmerged with their refs retained.
