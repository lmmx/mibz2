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
