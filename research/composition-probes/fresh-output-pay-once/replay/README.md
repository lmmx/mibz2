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
| 64 KiB first touches | 11,463 | 235 | 25,107 |
| 2 MiB first touches, neighbours sharing an extent | 15,362 | 5,223 | 33,285 |

With a random L3 victim: shipped 15,172, floor 3,798, links hosted 11,462, 2 MiB 17,534 and 5,260 (against 15,135
and 25 for 4 KiB in the same model). The page-size rows are in `data/replay-2.txt`.

**Correction.** The first page-size run (`data/replay-1.txt`, `global-*`) gave each worker fixed places in the output. The four
traces drift apart by up to a block, so neighbours stopped writing together and 8,143 output lines were lost. Places are now
taken in the order blocks start to be written, as the pool does.

At 17 to 32 cycles a line and 4.89 GHz:

- all displacement by output is 3.0 to 5.7 ms of wall; hosting the links takes 1.3 to 2.4 of it;
- scratch laid on any block's output but its own loses more than it saves;
- 2 MiB pages would give back 3.0 to 5.7 ms in refetches (2.4 to 4.6 with a random victim). That is a price nobody had. What clearing 2 MiB costs a core on
  the i9 is still unknown.

## Netting hosted links, and after A2

Per block, LRU, links hosted against shipped: 3,931 fewer lines from DRAM, 741 fewer L3 hits, 950 more L2 hits, and **5,084
output lines that are now found in L3 instead of L2**, because the kernel cleared them long before they are overwritten.
A line from DRAM costs 17 to 32 cycles in the i9's own rows, which is its latency shared by some ten outstanding misses; by
the same sharing an L3 hit is 5 to 7 (derived, not measured). So the net is 37,000 to 96,000 cycles a block: **0.7 to 1.8 ms**
of the call, before the guess of a place, its misses and the lease are charged. The gross 1.3 to 2.4 ms above is not the prize.

With A2 (#4104) applied and retraced (`data/replay-4-a2.txt`): 11,294 refetched lines against 11,239, and 7,299 against 7,308
with links hosted. A2 removes stores, not lines: a tape that is zeroed and then written brings in the same lines. The trace is
one worker, so the oversized buffers that A2 also ends at ten workers are not in it.

## An exchange rate

Between eight and ten workers each worker's share of L3 falls by 512 KiB and a block refetches 5,075 more lines. So near the
target, **64 KiB less live scratch or live output a worker is worth about 630 lines a block, 0.2 to 0.4 ms of the call**, whatever
buffer it comes from. It is a slope at one point of a simulated curve, for ranking ideas, not for promising gains.
