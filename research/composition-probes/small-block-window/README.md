# Blocks of at most 1,200 rows take no place in the decoder's window

Investigation `decoder-composition--small-block-window`, mechanism `runt-exempt-block-window`.
Base: `origin/master` 371555799c7d (0.5.36).

## What it changes

`BzReader::parallel`'s scanner may run a fixed number of blocks ahead of the reader. 198 of the 431 blocks of `wikidata.bz2`
are the few rows lbzip2 leaves at the end of each chunk it compresses, and each takes one of those places. At 4 threads
pinned one a core the window has 12 places for three workers (3/12 since 0.5.26), so about 6 hold real work.

The change charges such a block nothing, up to as many of them again as the window has places. Each holds at most 62,160 decoded
bytes plus its own 1,200 symbols, whatever the input; its pooled symbol buffer stays with the scanner.

This is `runt-exempt-window-rows` (dropped 30 November, prototype `0d2cf189`), under the condition its drop note set for
opening it again: a smaller window, where the dilution is first-order. The classification by exact rows is that prototype's.

## Why it is the cost (exploratory, before the change; 4-CPU VM, T = 4, one binary)

| window | Wikidata x4, first run (15 rounds) | second run (12 rounds) | the same bytes from reference bzip2 -9, which writes no such blocks |
|---|---|---|---|
| 16 | | 0.950 [0.906, 0.997] | 0.990 [0.956, 1.026] |
| 24 | 0.911 [0.890, 0.933] | 0.885 [0.840, 0.933] | 0.982 [0.926, 1.041] |
| 48 | 0.889 [0.853, 0.927] | | |

Wider windows cost memory (45 to 51 MB at 24, 57 MB at 48). A scanner that decodes a queued block while its window is full
does not help at 12 places (`../full-window-scanner-decodes/`): the window is full of blocks waiting for the reader, not of work.

On the i9 the ceiling is the idle core time at 4 pinned threads, 12.1% of the call (255 ms of CPU in 4 x 72.5 ms, 0.5.35
release-scaling). At 8 threads and up the serial scan binds and little is expected.

## Frozen before timing the change: VM screen

One binary, switched per process, 4 CPUs, paired geometric mean with a 95% t interval, two separate runs of 15 rounds on
Wikidata x1 and x4 at T = 4, output hash equal on every run.

- **GO to the i9** if in both runs both Wikidata inputs have wall upper bounds at most 0.98, and peak memory at most 1.05;
  and no guard (reference-bzip2 Wikidata, text, random, runs, pattern at T = 4; Wikidata pinned to 2 CPUs at T = 2) has a wall
  lower bound above 1.02 or peak memory above 1.05.
- **STOP** if either run's Wikidata x4 interval reaches 1. Otherwise one repair, stated before its run.
- Prediction: Wikidata 0.91 (0.88 to 0.95), memory 1.02, guards level.

## Result as frozen: not a GO, not a STOP

T = 4, 15 rounds, wall ratio [95%], output hashes equal on every run.

| input | run 1 | run 2 | peak memory |
|---|---|---|---|
| Wikidata x4 | 0.916 [0.879, 0.955] | 0.913 [0.881, 0.946] | **1.081** (a third run of 12 rounds, wall 0.919 [0.888, 0.950]) |
| Wikidata x1 | 0.906 [0.876, 0.938] | 0.952 [0.917, **0.987**] | **1.070** (12 a side) |
| reference bzip2 -9 x4 | 1.015 [0.989, 1.041] | | 1.000 |
| text | 0.988 [0.937, 1.041] | | 1.010 |
| random | 0.977 [0.932, 1.025] | | 0.998 |
| runs | 1.017 [0.954, 1.085] | | 1.000 |
| pattern | 0.972 [0.932, 1.015] | | 0.998 |
| Wikidata x4, T = 2 on 2 CPUs | 1.003 [0.962, 1.046] | | 1.032 |

x1's second upper bound passes 0.98 and memory passes 1.05 on both Wikidata inputs. Every guard passes.

The memory is blocks, not the allocator: with glibc's mmap threshold fixed at 64 KiB the ratio is 1.082 (x1) and 1.072 (x4),
with one arena 1.090 and 1.078. It is about 3 MB on both inputs, the three or so more full blocks in flight.

## The one repair, stated before its run

Small blocks in flight are charged at most two places **between them**: the window is full when
`full blocks + min(small blocks, 2) >= slots`, or at twice `slots` blocks in all as before. Among small blocks the window then holds 10
full blocks, not 12; a stream with no small block keeps today's window exactly, so the guards should not move.
Two is chosen from the memory alone: about 1 MB a full block, and x1's 5% is 1.6 MB of its 3.

Same screen, same bars: two runs of 15 rounds on x1 and x4 with memory read from the same runs, then the guards if both pass.
A miss on any bar ends the investigation. Prediction: Wikidata 0.94 (0.91 to 0.97), memory 1.04.

## The repair's result: STOP

| input | run 1 | run 2 | peak memory, run 1, run 2 |
|---|---|---|---|
| Wikidata x1 | 0.922 [0.892, 0.952] | 0.946 [0.905, **0.988**] | 1.047, 1.049 |
| Wikidata x4 | 0.929 [0.909, 0.949] | 0.945 [0.907, **0.984**] | 1.031, 1.032 |

Memory now passes on both inputs. (It is not settled: a 9-round check of the tidied script afterwards, not part of the
screen, read x1 at wall 0.937 [0.897, 0.979] and memory **1.067**.) The second run's wall upper bounds miss 0.98 by 0.008 and 0.004, so the rule ends the investigation.
The guards were not run on the repaired form, and the bar is not moved.

What stands: all eight Wikidata intervals, before and after the repair, lie below 1 (points 0.906 to 0.952), so the dilution is a real
cost at 4 threads on this VM. What does not: that it is worth 2% or more in every run, or anything about the i9, which was not used. The bars here were
tighter than PERFORMANCE-POLICY (which accepts 10% memory growth and any gain beyond noise); they were this probe's price for an i9 run.

`prototype.patch` is the repaired form on 371555799c7d, off unless `MIBZ2_SMALL` is set. With it on, the 65 `parallel` library
tests pass (release build). It has no tests of its own, no many-tiny-blocks memory measurement and no independent review, so it is not a
production candidate. `paired.py` is the timing script (tidied after the runs, same method); only its summaries were kept, not the raw rows.

Reopen with a fresh registration timed on the i9 at 4 pinned threads, where the ceiling is 12.1%, using this repaired form
unchanged; or if the 4-thread window gets smaller than 12 places. Another run of this VM screen would not count.
