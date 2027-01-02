# Forecast for long files, `bench-sparse-open-long-i9`

Written 2 January 2027, before any i9 sample of a long file of these kinds. The earlier forecasts, and the PASS of `bench-sparse-open-stream-i9`, stand as they are. A first version of this registration (digest `1818ca50286c`) was never queued: the independent review found that its files, joined 20 and 100 times, stopped before the memory levels off. The ranges below were revised with the reviewer's VM figures.

**Why another run.** The independent review found that peak memory grows with a slow caller, and checking that showed it also grows on long files with no pause (`RESULTS.md` section 8). The i9 run read at most 8 MB of output from `text`, `records` and `random`. So neither the memory nor the gain on long files of those kinds is known on the i9.

**Already known when this was written.** The i9's ratios on one copy of each file, CPU time included; peak memory on 4-CPU VMs posing as ten cores, mine and the reviewer's. The reviewer's median growth, in MiB, with no pause: `text` +62 at x100 and +74 at x400; `records` +84 at x100, +111 at x200, +115 at x400; `random` +72, +79 and +83. On my VM long `records` and `random` read 8 to 14% slower in some sets of runs and level in others, with ten threads on four CPUs. That says little about the i9, but it is why those two ranges reach past 1.

## i9-10900K, 10 threads, the merged candidate over 0.5.43

| file | wall | CPU | peak RSS growth, longer file |
|---|---|---|---|
| Wikidata x4 | 0.85 to 0.89 | 1.05 to 1.12 | +5 to +20 MiB |
| text x100, x400 | 0.85 to 1.00 | 1.10 to 1.35 | +50 to +100 MiB |
| records x100, x200 | 0.88 to 1.03 | 1.00 to 1.10 | +70 to +130 MiB |
| random x100, x200 | 0.88 to 1.03 | 1.00 to 1.10 | +55 to +100 MiB |

A caller that pauses for 3 ms: no more growth than without the pause, give or take 20 MiB.

**Expected answer: COSTS, with LOSS possible.** At least one file passes 64 MiB, and `text` fails the CPU comparison of policy section 2d. If `records` or `random` is less than 5% faster while its memory passes 64 MiB, the answer is LOSS, and these ranges allow that.

## What would falsify it

- CLEAR: the VM's memory growth does not carry over.
- A long file slower beyond noise: the gain on one copy was the start of the file, not its rate.
- Growth on `text` x400 more than 32 MiB above that on x100, or on `records` or `random` x200 more than 48 MiB above x100: the memory follows the input's length, which the code says it cannot.

## Size

About 32 minutes of the 38 left in the investigation's hour. From the i9's medians on one copy, an unpaused round of both builds takes 33 s; from a VM, a paused one takes about 60 s. That gives 32 unpaused rounds, 4 paused ones, a warm-up of both in each of the 4 batches, and about 3 minutes of building: some 1,920 s against a budget of 2,300 s. The first batch carries the builds and every paused round, some 800 s against its 1,100 s.

## What it does not measure

One long stream instead of many joined, the second code layout, 4 threads, and several decoders at once. The release preflight covers 4 threads.
