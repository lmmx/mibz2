# The scanner decodes a block while its window is full

Investigation `decoder-composition--full-window-scanner-decodes`, mechanism `window-full-scanner-decodes-a-block`.
Base: `origin/master` 371555799c7d (0.5.36).

## Question

At 4 threads pinned one a core, `BzReader::parallel` runs three workers and leaves the fourth core to its scanner
(`TRIMMED_AT_FOUR`). Three workers cannot keep up with the scanner, so its window fills and it sleeps. If it decoded a
queued block instead, would the call approach its total CPU divided by its cores?

## What bounds the gain (before any code)

From the 0.5.35 release-scaling rows (i9-10900K, Wikidata x1, pinned one a core, medians of 10), wall against process CPU / cores:

| threads | wall | CPU / cores | idle, the ceiling |
|---|---|---|---|
| 2 | 208.1 ms | 204.2 ms | 1.9% |
| 4 | 72.5 ms | 63.7 ms | **12.1%** |
| 8 | 42.6 ms | 32.1 ms | not reachable: the scanner binds, so its window does not fill |
| 10 | 41.9 ms | 26.7 ms | as 8 |

So this is a 4-thread change (and perhaps 4 to 6 unpinned, where the plan's own workers bind). At 8 threads and up the wall is
the same with 6, 7 and 8 workers (152.6, 151.5 and 152.6 ms on Wikidata x4, evidence ad89b75d): that is the serial scan, which other holders have.

Copying delivered bytes into the caller's buffer was priced first and is not worth removing: on a 4-CPU VM at 4 threads,
lent delivery took 1.021 [0.981, 1.063] of copied delivery's wall on Wikidata x4, 12 rounds.

Prior work: idle *workers* scanning ahead (`pooled-scan-hybrid`) is the opposite direction, for when the scanner binds. The
whole-block pool over any `Read` (#3923) has no scanner and takes 0.886 here; its admission is a separate question.

## Frozen before timing: VM screen

One binary, the behaviour switched per process. 4 CPUs, one decode a process (`ab child mibz2 T`), arm order alternated, paired
geometric mean ratio with a 95% t interval, 20 rounds. Exact output hash required on every run.

- **GO to the i9** if at T = 4 both Wikidata x1 and x4 have wall upper bounds at most 0.95, and no guard (text, random, runs,
  pattern) has a wall lower bound above 1.03, with median peak memory at most 1.10 on every input.
- **STOP** if either Wikidata upper bound is above 1. Otherwise one repair is allowed, stated before its run.
- Prediction: Wikidata 0.90 (0.85 to 0.96), text and random 0.90 to 1.00, runs and pattern 1.00.

## Result: STOP

T = 4, 20 rounds, output hashes equal on every run.

| input | wall | peak memory |
|---|---|---|
| Wikidata x1 | 1.020 [0.980, 1.062] | 1.064 |
| Wikidata x4 | 1.038 [1.006, 1.070] | 1.050 |

Both upper bounds pass 1, so the rule stops it, and no repair is taken. The scanner did decode: 243 to 254 of x4's 1,724 blocks, about
0.2 s of work. The workers went idle by as much, because the window was full of blocks already decoded and waiting for the reader,
not of work waiting for a worker. With the window widened to 24 places the helper added nothing measurable to the wider window alone
(0.889 [0.863, 0.915] against 0.911 [0.890, 0.933]). The guards were not run, since the objective had already failed.

Scope: one 4-CPU Xeon VM at T = 4; no i9 run. What the window was full of led to `../small-block-window/`.
