# Forecast A: the two blocks of a pair planned apart (frozen 27 December, before any code)

A change to the order of the pool's work, on top of the join. **Not part of the frozen candidate, which stays as it is under its check.**

## Why

Two blocks' symbols are read in one loop; today the same worker then plans both, one after the other. The block between two finished ones holds up the writing, so finished plans wait. Lines read from memory with ten workers and one 20 MiB cache:
5,122 a block on x4 for 3,773 shipped (`J-result.md`).

## What

When a pair has been read, the second block's symbols go to a common place, and the next worker that asks takes them before it takes anything new. The reader plans its first block as now.
Both blocks still count for the window; candidates before `next` are still planned before an epoch ends.

## Priced by simulation (`join/tests/orders.py wikidata.blocks 4 10 0.1`; five seeds; full blocks)

| | time of the call against pairs | buffers out, most / mean | finished plans waiting, mean | a plan waits, k cycles |
|---|---:|---:|---:|---:|
| shipped | | 17 / 10.8 | 0.96 | 415 |
| pairs (the join) | 1 | 33 / 16.6 | 6.76 | 2,397 |
| pairs, window of 2 a worker | 1.053 | 22 / 14.4 | 5.05 | 1,885 |
| finishes taken between a pair's blocks | 1.001 | 30 / 16.6 | 6.75 | 2,397 |
| **apart** | 1.001 | **24 / 12.6** | **2.76** | 979 |

The same with no jitter and with 40%, and with 4 and 20 workers. A smaller window and the finish in between do not answer it.

## Forecast, k cycles a full block on x4 at ten workers

- Extra lines from memory: 1,349 a block for the join; **about 420 (250-700)** apart, in proportion to the plans that wait.
- Given back: 18 with memory 100 dearer, 60 with 250.
- Paid: the second block's symbols (833 lines) come from another core's cache. They have mostly left the reader's second level already. Up to 10.
- Net **8 to 50**, that is 0.15 to 0.9 ms before any discount. With one worker nothing changes but the order: within 5.
- Memory: about 9 fewer block buffers at most, up to 10 more symbol buffers.

**Stop:** more than 700 extra lines a block over shipped in the same count; or one worker dearer by more than 5; or any new wait in a model of all interleavings.
**What it cannot say:** whether a line from memory costs 100 or 250 more on the target. The run of the join itself says more about that than any model.

# Result (27 December): stopped by the first rule

Built (`join/apart/`, 68 lines more in the pool), exact in every case run (448 whole files, 1,064 lines of made files, 3,000 damaged copies), no deadlock or lost buffer in 4.0 million states. Then counted with ten real threads and one last level of 20 MiB, three runs an arm:

| lines read from memory a full block | shipped | join | apart | apart over shipped |
|---|---:|---:|---:|---:|
| x4 | 3,562 (3,358-3,741) | 5,121 (4,984-5,236) | 4,684 (4,339-5,018) | **+1,122** (limit 700; forecast 420, 250-700) |
| Wikidata | 3,940 (3,355-4,732) | 5,378 (4,834-5,830) | 4,786 (3,964-5,231) | +846 |

- **What was wrong in the forecast:** it took the lines in proportion to the plans that wait. They lie on a bending curve: the first plans that wait cost about 410 lines each, the later ones 150. The change takes away 53% of the join's extra waiting plans and 28% of its extra lines.
- What it would have given back: 8 to 28 k cycles a block over the join, less up to 10 for symbols that change cores. At most 0.5 ms, more likely nothing that a run could show.
- One worker: +1.6 on the mean of three pairs, within the rule of 5. Memory at ten workers, the rest of the library's tests and an independent attack were not done: the rule had fired.
- The counts come from threads that run in turns, with more plans waiting than in the simulation for every decoder. Only the i9's own counters could reopen this: if the join there reads 1,000 lines a block or more from memory over shipped **and** they cost more than 200 cycles each, the patch is ready.

**Closed.** The candidate stays as it was; its price keeps the cost of the shared third level (`J-result.md`).
