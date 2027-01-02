# Replay: ten workers of current source on the i9's cache shape

`trace/` prints one worker's allocations and destination; `trace.sh` records its accesses with Lackey through `filter.c`
(from #3936); `run.py` puts the four windows on one address map and runs `replay.c`. Four minutes to trace, 15 s an arm.

LRU or random L3, no prefetch, no timing. The same model at 0.5.35 gave 16,439 lines a block (#3936) where the i9's
memory controller read about 20,900 beyond output and input, so it is low by a fifth there; 0.5.38 has no i9 counters.
Input windows are recompressed with `bzip2 -9`, so their blocks hold 899,981 bytes after RLE1, not lbzip2's 900,000.

Lines a block (`data/replay-1.txt`), 14,062 of them output:

| arm | scratch refetched from DRAM | output refetched | written back |
|---|--:|--:|--:|
| shipped | 11,239 | 18 | 24,698 |
| output never cached: the floor | 1,833 | 0 | 1,753 |
| links live on the block's own output | 7,308 | 9 | 20,813 |
| rank queues and word arena there | 7,825 | 511 | 21,825 |
| page tape there | 8,418 | 17 | 21,928 |
| links there and symbols | 6,872 | 407 | 20,733 |
| links on the output of the **next** block | 9,574 | 5,028 | 27,915 |
| links four blocks ahead | 9,597 | 5,964 | 29,011 |
| 64 KiB first touches | 11,198 | 0 | 24,673 |
| 2 MiB first touches, neighbours sharing an extent | 13,074 | 53 | 26,225 |

With a random L3 victim: shipped 15,172, floor 3,798, links hosted 11,462, 2 MiB 16,426 and 2,037 (against 15,135
and 25 for 4 KiB). The page-size rows are in `data/replay-5-places.txt`.

**Two corrections to the 2 MiB rows, both ours.** The first run (`data/replay-1.txt`) gave each worker fixed places in the
output and lost 8,143 cleared lines a block. The second (`data/replay-2.txt`) took places as blocks came, but cut the
output every 14,062 lines where a block spans 14,063, so the last line of a block claimed the next place, and cleared
its extent, a whole block too early: 5,223 lines lost. Places are now taken at a block's own first line. `pool.c`, written
separately with the real pool, agrees: 0 to 196 lines. Wave 1's checks used the second number.

At 17 to 32 cycles a line and 4.89 GHz:

- all displacement by output is 3.0 to 5.7 ms of wall; hosting the links takes 1.3 to 2.4 of it;
- scratch laid on any block's output but its own loses more than it saves;
- 2 MiB pages would give back 1.9 to 4.0 ms: 2,000 to 4,300 more lines from DRAM and 10,200 to 14,000 more stores that hit L3.

## Netting hosted links, and after A2

Per block, LRU, links hosted against shipped: 3,931 fewer lines from DRAM, 741 fewer L3 hits, 950 more L2 hits, and **5,084
output lines that are now found in L3 instead of L2**, because the kernel cleared them long before they are overwritten.
A line from DRAM costs 17 to 32 cycles in the i9's own rows, which is its latency shared by some ten outstanding misses; by
the same sharing an L3 hit is 5 to 7 (derived, not measured). So the net is 37,000 to 96,000 cycles a block: **0.7 to 1.8 ms**
of the call, before the guess of a place, its misses and the lease are charged. The gross 1.3 to 2.4 ms above is not the prize.

With A2 (#4104) applied and retraced (`data/replay-4-a2.txt`): 11,294 refetched lines against 11,239, and 7,299 against 7,308
with links hosted. **The i9 contradicts this: A2 reads 172 MB more (`../TRAFFIC.md`).** This replay had no store that takes a line unread. The trace is
one worker, so the oversized buffers that A2 also ends at ten workers are not in it.

## An exchange rate

Between eight and ten workers each worker's share of L3 falls by 512 KiB and a block refetches 5,075 more lines. So near the
target, **64 KiB less live scratch or live output a worker is worth about 630 lines a block, 0.2 to 0.4 ms of the call**, whatever
buffer it comes from. It is a slope at one point of a simulated curve, for ranking ideas, not for promising gains.

## Two traps found in wave 4

- Under random victims a row depends on its length: the pools' shipped row is 13,649 lines at N=60, 16,136 at 120, 16,449 at 180. Compare only rows of equal N, and quote none below 180 as a level.
- With today's fill modelled as a claim (`../claim/claimf.c`), A2 less base is +1,627 lines a block in file order and +534 to +1,906 across orders and policies, against the i9's +2,886. The sign is right, the size a fifth to two thirds.

## The pool itself: `blocks.py`, `pool.c`, `pool_arms.sh`

The replay above gives every worker its own stream and no shared buffers. `pool.c` replays the pool: 60 blocks cut from the
same traces, `Pool::take` as shipped (window 40, last-in-first-out buffers), programs that travel in their buffer to whoever
spells them, exact places, and the worker with the least simulated time moving next. A plan takes 0.80 ms and a finish 0.55: the
finish is the i9's own (`stage-counters`, spelling, runs and CRC, 0.5.33), the plan is the rest of 0.5.38's core time.
Rows in `data/pool-1.txt`, lines a block at ten workers:

| arm | scratch from DRAM, LRU / random | output found in L3 | output from DRAM | written back |
|---|--:|--:|--:|--:|
| shipped | 11,883 / 16,320 | 23 | 0 / 28 | 26,224 / 28,811 |
| output never cached | 3,857 / 6,457 | | | 4,469 / 6,808 |
| buffers first in, first out | 13,156 / 17,054 | 24 | 0 / 28 | 27,242 / 29,386 |
| length published early, own worker spells | 12,148 / 15,955 | 23 | 0 / 28 | 26,183 / 28,414 |
| links on the block's own output | 9,182 / 13,307 | 5,659 | 10 / 732 | 23,382 / 26,707 |
| both | 8,429 / 12,518 | 5,186 | 0 / 371 | 22,490 / 25,509 |
| 2 MiB first touches | 13,755 | 13,502 | 191 | 27,924 |
| the same, cleared from the far end | 13,655 / 17,710 | 12,767 / 10,197 | 196 / 2,942 | 27,885 / 32,726 |

- **Programs hardly wait.** At ten equal-speed workers 10.5 are alive on average, ten of them being planned or spelled. A window
  of 12 changes nothing. The VM's 39 to 43 buffers come from ten threads on four CPUs.
- Four to six blocks in ten are spelled by a worker that did not plan them, and it costs little: the tape is by then in L3 anyway.
- The shipped order of reuse is right: first in, first out refetches 700 to 1,300 lines more.
- Displacement is what the floor leaves: 8,000 (LRU) to 9,900 (random) lines, **2.6 to 6.0 ms**.

Not in it: waiting for a page being cleared, prefetch, preemption, unequal cores, blocks unlike these 60, the start and end of a call.

## The real file: `real/`

Wave 2 audited the replay and found the inputs wrong, not the cache. The four windows had been recompressed, which removes every short
block and makes blocks 15% smaller than the file's; and each trace numbered the decoder's memory by itself, so a worker changing traces met cold
copies of its own buffers. `real/` replaces them:

- `pick.py` cuts 58 full and 52 short blocks out of `corpora/wikidata.bz2`, bits unchanged. The sample is within 1% of all 233 full
  blocks on rows kept, nodes, pages, symbols and size.
- `markers.patch` and `trace/` trace it in one process; `cut.py` cuts the trace; the file's own order of 1,724 blocks is replayed.
- `stage.c` is `pool.c` with short blocks, QLRU (`POL=2`, the policy documented for Skylake to Coffee Lake; none is documented for this
  chip), shuffled orders (`SHUF`), uneven and pausing workers, and the stage pools of `../ideas/FRONTIER.md` (`STAGE`, `LATE`, `SMALLBUF`).
- `huge.c` times 2 MiB clears, one at a time or ahead. It still reads the old cut.

Rows and arms: `../data/pool-real-wave2.txt`, `../data/pool-real-wave2-arms.txt`. Scratch lines from DRAM a block, ten workers:

| arm | LRU | QLRU | random |
|---|--:|--:|--:|
| shipped | 16,176 | 13,874 | 20,206 |
| output never cached | 7,342 | 7,196 | 10,980 |
| links on the block's own output, early length | 10,631 | 10,895 | 15,241 |
| 2 MiB first touches, far end first, scratch and output | 17,953 | 18,561 | 25,139 |
| shipped, eight workers | 11,589 | 9,624 | 16,668 |

**What changed.** The table before this section is superseded. "Programs hardly wait", "a window of 12 changes nothing" and "first in, first
out refetches more" are false on the real file: 14 to 15 programs are alive, a window of 12 idles workers 6% of the time, and
first in, first out is level (16,137 against 16,176).

**How far to trust one arm.** Two shuffles of the same blocks move the shipped count by up to 7% and a saving by up to half. A difference
under about 1,000 lines a block, or from one order, is not evidence. Report the file's order and two shuffles, under three policies.
