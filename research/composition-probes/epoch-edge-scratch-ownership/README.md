# The direct route's schedule has nothing left to give

Investigation `decoder-composition--epoch-edge-scratch-ownership`. Research only: no `src/`, queue or
release change. v0.5.35 (`de62367f`), staged by `stage.py`, on a 4-vCPU VM. Rules were frozen in
[PROTOCOL.md](PROTOCOL.md) before each timing.

**Result.** `decode_parallel`'s direct route decodes whole blocks independently, and that division is
already close to its limit. Four changes of ownership or order were priced against the whole call. One was
built, and it stopped at its ceiling. A perfect schedule of the same blocks on ten workers would save
0.7% on Wikidata x4, 0.5% on distinct blocks and 1.8% on x1. A faster call needs less work in a block, or
less cost for its output pages.

## What the order of work really requires

| dependency | needed by the format? | what it costs today |
|---|---|---|
| a block's start bit | yes, but any worker may find it | a parallel scan first: 2.4 ms of 288 here; 23.9 core-ms on the i9, about 1.7% of a call |
| a block's place in the output | yes: the lengths of the blocks before it | idle while waiting: 0.1% (4 workers), 0.5-1.8% (10, replayed) |
| the combined CRC | yes, but it folds after the join | nothing measurable |
| scratch freed after the join, by the caller | **no** | 0.6 ms on x1 and x4, 1.3 ms on distinct blocks |
| programs kept until their place is known | no: a consequence of the second row | 4.5 programs live on average at 10 workers |

## 1. Freeing scratch inside the epoch: STOP

The caller frees every worker's scratch alone, after the join. Earlier i9 rows hinted that this mattered:
kept scratch made even *first* calls 0.981 and 0.972. Twelve paired rounds, one call a process, 4 workers,
default build:

| against `base` | x1 (76.0 ms) | x4 (287.9 ms) | 1,200 distinct (455.4 ms) |
|---|---|---|---|
| `leak`: the release made free (oracle) | 0.998 [0.981, 1.016] | 1.005 [0.991, 1.020] | 1.003 [0.944, 1.065] |
| `own`: each worker frees its own | 1.002 [0.989, 1.016] | 1.006 [0.993, 1.019] | 1.027 [0.971, 1.087] |

Even a free release gains nothing that can be resolved, so rule 1 stops it. The mechanism did work: in `own` the time from
join to return fell from 0.56-1.28 ms to 0.02. The cost moved into the workers' last millisecond instead.
All 108 outputs matched one-thread `decode`. The aligned build was not run, because the rule had already
stopped. **The i9's 2-3% on first calls is therefore still unexplained**; on this machine it is not the release.

## 2. A better order of blocks: bounded at 0.5-1.8%

`live.py` traces every block's plan and emit time, then replays them under the pool's own `take` rule. At
4 workers it gives 285.3 ms for x4, where the measured call less its scan is about 285.5.

| 10 workers, replayed | idle, window 40 (shipped) | span at window 20 | at window 10 |
|---|--:|--:|--:|
| x4 | 0.7% | 1.015 | 1.360 |
| distinct | 0.5% | 1.051 | 1.195 |
| x1 | 1.8% | 1.017 | 1.351 |

Idle time is all that any reordering of independent blocks can remove. A smaller look-ahead only loses.
The replay uses this VM's block times and has no cache or memory contention between workers.

## 3. Retained programs do not overflow the i9's cache

A program is a 60-70 KiB dictionary plus its page tape, roughly 230 KB on x4 at two bytes a code (derived
from the retained-row count, not measured). With 4.5 to 4.9 live on average that is 1 to 2 MB, against 20 MB of L3.

## 4. Fresh output does not slow the stages that never touch it: NONE

Second call in a process, 12 paired rounds at 4 workers, x4:

| summed over blocks | fresh output | kept output | ratio |
|---|--:|--:|---|
| plan (Huffman to chase) | 786.8 ms | 785.0 | 1.005 [1.001, 1.009] |
| emit (spelling, CRC, stores) | 339.0 | 213.9 | 1.579 [1.568, 1.591] |
| call | 286.1 | 253.6 | 1.128 [1.123, 1.133] |

On this VM the cost of fresh pages stays where the pages are written. Going from 1 to 4 workers adds
1.5% to plan time, so there is almost no contention here either.

## 5. Finding fewer block starts: a bound, not built

A worker that has read a block's Huffman codes knows where the next block starts, so scanning for that start
is redundant. Several chains, each needing one scanned entry point, could skip most of the scan. The most
this can save is the scan itself, about 1.7% of an i9 call. It would hold blocks far from the front, so it
gives some of that back in retained programs. The existing AVX2 finder (`atlas-magic-avx2`) aims at
the same cost without the change of schedule.

## What is still open

On the i9 (v0.5.33 stage counters) MTF, Pass 1, induction, wiring and chase cost **490 M more cycles** on the
direct route than on the stream route: about 100 core-ms, or 10 ms of a ten-worker call. Wiring alone goes from
236 M to 399 M. Only part comes with extra instructions (271 M). Sections 3 and 4 remove two explanations,
the second only for a machine with a 2 MiB L2. The i9 has 256 KiB.

**Next decisive test:** `bench-stage-counters-i9`'s harness with one more arm, the direct route into a
kept destination. If the excess goes with fresh pages, it belongs to the first-touch work and makes that
prize about 10 ms larger. If it stays, it is the direct route's own construction, and worth a
kernel-level comparison with the stream route. It is not queued: the queue file is under another live hold.

**A small observation for `parallel-decoder-pool-and-sysfs-cache`.** `Machine::here()` still reads two sysfs files a
CPU on every call to fill `phys`, which the direct route's admission never uses. The whole probe is 44 us
on 4 CPUs, 3.4 us of it for each CPU's pair. That does not explain the i9's 0.46 ms gap on small files.

## Reproduce

`stage.py DEST de62367f...`, build `--example edges`, then `run.py` for section 1. Sections 2 to 4 used the same
tree with `trace.patch` applied, `live.py` and `inflate.py`. Raw rows and printed tables are in `results/`.
