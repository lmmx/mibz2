# Forecast for long files, `bench-sparse-open-long-i9`

Written 2 January 2027, before any i9 sample of a long file of these kinds. The earlier forecasts, and the PASS of `bench-sparse-open-stream-i9`, stand as they are.

**Why another run.** The independent review found that peak memory grows with a slow caller, and checking that showed it also grows on long files with no pause (`RESULTS.md` section 8). The i9 run read at most 8 MB of output from `text`, `records` and `random`. So neither the memory nor the gain on long files of those kinds is known on the i9.

**Already known when this was written.** The i9's ratios on one copy of each file, CPU time included; peak memory on a 4-CPU VM posing as ten cores, mine and the reviewer's. On that VM long `records` and `random` read 8 to 14% slower in some sets of runs and level in others, with ten threads on four CPUs. That says little about the i9, but it is why those two ranges reach past 1.

## i9-10900K, 10 threads, the merged candidate over 0.5.43

| file | wall | CPU | peak RSS growth |
|---|---|---|---|
| Wikidata x4 | 0.85 to 0.89 | 1.05 to 1.12 | +5 to +20 MiB |
| text x20, x100 | 0.85 to 1.00 | 1.10 to 1.35 | x100: +30 to +90 MiB |
| records x20, x100 | 0.88 to 1.03 | 1.00 to 1.10 | x100: +50 to +110 MiB |
| random x20, x100 | 0.88 to 1.03 | 1.00 to 1.10 | x100: +40 to +100 MiB |

A caller that pauses for 3 ms: no more growth than without the pause, give or take 20 MiB.

**Expected answer: COSTS.** At least one file passes 64 MiB and `text` fails the CPU comparison of policy section 2d. The run is worth its 25 minutes for what it says about the gain that those costs buy.

## What would falsify it

- CLEAR: the VM's memory growth does not carry over.
- A long file slower beyond noise: the gain on one copy was the start of the file, not its rate.
- Growth on x100 more than 64 MiB above that on x20: the memory follows the input's length, which the code says it cannot.

## What it does not measure

One long stream instead of many joined, 4 threads, and several decoders at once. The release preflight covers 4 threads.
