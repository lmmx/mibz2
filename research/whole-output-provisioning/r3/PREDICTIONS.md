# Predictions, written 22 December 2026

## What had been seen first

r2's VM reuse factorial and sequence study, the i9 result of `bench-direct-prefault-r2-i9`, #3634's
and #3653's VM tables, and **one unpaired VM pass of each growth arm**, smallest file first (total
ms: fresh 2,868, resize 2,742, copy 2,944, replace 3,264, map 2,455, roomy 2,140). No repeated
growth measurement, and no i9 measurement of any kept buffer on `decode_parallel`'s direct route.

## A. Growing a kept room (VM, 4 workers)

Six pieces of the distinct Wikidata corpus, 250 to 651 MB decoded, each decoded once in one process.
Total time is every call, every free and the final free. Arms against `0`, all fresh:

| arm | smallest first | largest first | mixed |
|---|--:|--:|--:|
| resize (#3628's growth) | 0.95 | 0.86 | 0.93 |
| copy | 1.00 | 0.86 | 0.95 |
| replace | 1.08 | 0.86 | 1.00 |
| map | 0.86 | 0.86 | 0.86 |
| roomy | 0.85 | 0.85 | 0.85 |

In every order 76% of the decoded bytes land on pages an earlier file already touched, so a growth
that costs nothing should give the same ratio in all three. Peak RSS: `copy` up to 1.5 times fresh,
because two buffers are alive while it copies; the others within 2%.

**Selection rule.** The arm that goes to the i9 is the one with the lowest geometric mean of the
three total ratios over both builds, among arms whose output is exact and whose peak RSS is at most
1.05 times fresh in every order. `roomy` is the ceiling, not a candidate: it assumes a size. If no
candidate's total interval is wholly below 1 in at least two orders of the default build, none goes.

## B. Reuse on the i9 (10 workers, `bench-output-reuse-i9`)

Ratios to `0`, the direct route with everything fresh. Repeat is a process's median later call.

| arm | x4 repeat | distinct repeat | first call, both |
|---|--:|--:|--:|
| api (public `decode_parallel`) | 1.00 | 1.00 | 1.00 |
| B, destination kept | 0.88 (0.82-0.94) | 0.91 (0.86-0.96) | 1.00 (0.98-1.02) |
| S, scratch and block buffers kept | 0.99 | 0.99 | 1.00 |
| W, threads kept | 0.99 | 0.99 | 1.00 |
| SW | 0.98 | 0.98 | 1.00 |
| BSW | 0.86 | 0.90 | 1.00 |

Why 0.88: the plain x4 call spends 238 ms of system CPU, about 24 ms a worker in 136.5 ms. Keeping the
buffer removes most of it, and gives some back because the copy then writes to lines that are no
longer in cache. The VM's 0.77-0.80 is not expected here.

Peak RSS within 2% of fresh. Process wall moves the same way and less, since it includes reading,
hashing and start-up. Small files (32 of 4 blocks): B 0.95, BSW 0.80. Guards: B 0.90-1.01.

## C. Sequences on the i9

The selected arm: 0.92 of fresh total in each order on the first lap, 0.90 on the second, when every
file fits. `roomy` within 0.01 of it. First call 1.00.

## Outcome of part A, added after the VM run

Six rounds, default / aligned build, total against fresh (`results/growth.md`):

| arm | smallest first | largest first | mixed |
|---|--:|--:|--:|
| resize | 1.056 / 0.962 | 0.843 / 0.868 | 0.927 / 0.925 |
| copy | 1.075 / 0.971 | 0.815 / 0.905 | 0.892 / 0.932 |
| replace | 1.058 / 0.993 | 0.811 / 0.920 | 0.907 / 0.894 |
| **map** | **0.890 / 0.843** | **0.852 / 0.915** | **0.869 / 0.879** |
| roomy | 0.897 / 0.894 | 0.830 / 0.933 | 0.854 / 0.853 |

`map` and `roomy` came out near 0.86 in every order, as predicted. `resize` and `copy` did worse than
predicted when files grow, and `resize` broke the peak-memory limit (1.110; predicted within 1.02).
The rule selects **`map`**: 0.874 over the six, no more peak memory than fresh beyond 2%. Parts B and C
stand as written.

The runner's order put `0` before `map` in 18 of these 36 groups, but before `resize`, `replace` and
`roomy` in 24, so those three have a small order imbalance. The i9 order is balanced for every pair.
