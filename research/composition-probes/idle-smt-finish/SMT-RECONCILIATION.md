# The second SMT swarm, read against the split pool registered here

Five independent branches studied the same question after the first swarm: finishing on the idle second CPUs. Each audited
the first swarm's `candidate_smt.rs`, wrote its own repair, replayed it in simulation and proposed its own i9 run. None ran on
the i9. This says what they found, whether it was true of `smt.patch` at head `a4ac3fdc`, and what was done.

| branch | head | proposed run |
|---|---|---|
| `direct-plan-finish-smt-protocol` | `a291e1e9` | 6 and 8 finishers pinned, 8 unpinned |
| `smt-finish-backpressure-protocol` | `5ea29c1b` | 6 and 10, each unpinned and pinned |
| `smt-finish-backpressure` | `f9d8ae28` | 6 and 10 pinned, 10 unpinned |
| `smt-sibling-pairing-interference` | `8861de20` | 6 in four forms, 10 pinned |
| `smt-hol-priority-and-dedicated-finish` | `080fa75e` | 8 and 10 pinned, 8 unpinned, one variant |

## The reported failures

| reported | at `a4ac3fdc` | now |
|---|---|---|
| **Finishers asleep at the last block are never woken** | Not there: it was the fault that made the rewrite necessary | tested with up to 16 finishers |
| **Blocks ahead are limited by assignment, not by completion** | **True, in a milder form.** The replays' piles of 100 to 177 MB need a pool that hands out destinations before anybody is free to write. This one assigns a block only to a thread that starts on it, so the excess is at most one buffer for each thread. But that is up to 20 above 40 | **repaired**: a buffer counts from the start of its plan until its bytes are written, and no plan starts while planned buffers hold 16 MiB |
| **900,000-byte buffers get into the pool** through short blocks | **True, and of the shipped decoder too.** On x4 the 40 buffers have 36 MB of capacity for 7 to 8 MB in use. It is capacity and not memory: with the exchange taken out, capacity halves and peak memory falls by 4 MB in 930 | **left as shipped**, so that every arm plans with the shipped code. The byte limit counts bytes in use |
| **A thread that cannot be started leaves the others waiting** | Not there: the pool was cancelled. It had no test | tested for each thread in turn |
| **A panic or a refusal strands the others** | Not there. Tested for one thread of each role | tested for each thread, the caller too, at once and in mid-call |
| **Growth throws the finished work away** | Not there: epochs carry the shipped pool's state. Text takes two epochs with eight planners. The test did not count plans | tested from five first reservations; every block planned once. What waits across an epoch still counts against both limits |
| **The driver timed another pool** (`Strict`) under the candidate's name | True of the first swarm's driver. Here `decode_split` is the only pool the probe can call, but no record proved that finishers worked | each record says how many blocks finishers finished, and the scorer refuses a run where they did not |
| **Seven blocks in `wd-x4-blocks.csv` carry a 4 ms scheduler pause** in all four copies | Confirmed: fitted on compressed and planned size, blocks 272, 277, 278, 377, 379, 388 and 389 are 4.0 to 4.5 ms too slow, and no other is off by more than 1.1 ms. **Nothing here uses that file**, or a replay of it | the price in PREDICTIONS.md is from i9 runs alone |

With the old limit put back, four of the new tests fail: 5 buffers where 4 are allowed, 9 for 8, 13 for 12, and 33 for 32
holding 23 MB. With the new one x4 peaks at 40 buffers and 10.3 to 11.5 MB, so there the byte limit is a ceiling and never acts.

## What was not taken

| proposal | why |
|---|---|
| a smaller window (24 blocks, or 4 to 6 MB) | the branches disagree: one finds 24 best, another loses 15 to 25 ms at 16, a third gains by widening to 74. All of it is simulated with an assumed cache cost, and `ship` has 40 |
| handing a block to the finisher beside its planner | their own estimates are 0.3 to 3.4 ms; it adds a second queue and an arm |
| 4 or 6 finishers | every replay that varied the count puts 8 or 10 ahead |
| the longest block first; one block held for a lone planner | stopped, and found neutral, by the branch that tried them |
| finishing cores of their own | stopped by the same branch |
| exempting short blocks from the window | it is part of `life`, in the ten-worker run |
| performance counters in the run | the question is a wall time, and each role's time says how the core was shared |
| `clflushopt`, A2 | stopped, and not reopened |

The branches' forecasts near 100 ms are not used. They assume that a core with both threads busy does 1.35 to 1.6 times
the work of one, which nobody has measured for these two roles. The run measures it.
