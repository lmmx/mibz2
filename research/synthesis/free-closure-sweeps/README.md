# Free-closure sweeps (T2)

Investigation `grothendieckian-synthesis--free-closure-sweeps`. Swarm task **T2** of
[the 8 December routing-and-spelling entry](../../../docs/journal/2026-12-08-routing-and-spelling/README.md#tasks-for-the-swarm-mined-from-this-entry-not-for-the-steering-chats):

> Per block, count the free-closure steps before the first forced paid step, and the number of
> right-to-left sweeps that reach the closure (a sweep takes every free step it meets).
> *Question:* can most of the induction run as streaming sweeps?

ChatGPT's 17:01Z answer measured the first half from MONODROMY's records (13,584,524 initial
free-closure steps on 233 blocks, 0.8972 per run, 70.16% of the recorded largest-cell schedule)
and left the sweep count unmeasured. This investigation measures both directly, on the same
233 blocks.

## Protocol (frozen before any measurement)

**Move system.** Exactly the 17:01Z reference
([`rauzy_lane_packet_check.py`](../../../docs/journal/2026-12-08-routing-and-spelling/rauzy_lane_packet_check.py),
[`wake_rule_check.py`](../../../docs/journal/2026-12-08-routing-and-spelling/wake_rule_check.py)):
bands are the runs of the block's BWT column L, in fixed row coordinates (a removed cell is a
hole, rows are never renumbered). A *corner* is a row c that is the top end of one band and the
bottom end of another. Its move is free when it is a tie (equal widths) or its landing is
already in the footprint (the set of all top and bottom ends). The **initial free closure** F is
the number of free moves taken from the initial geometry until no corner is free; by MONODROMY
8's confluence it does not depend on order.

**A right-to-left sweep.** A cursor x starts at n. Repeatedly: take the largest corner c ≤ x;
if it is free, apply its move; in either case set x = c − 1. A corner created or freed at a row
the cursor has already passed waits for the next sweep. The sweep ends when no corner ≤ x
remains. Sweeps repeat until one takes no move. Since the cursor never revisits a row, this is
a single streaming pass per sweep in which a newly created corner to the left of the cursor is
met in the same pass. Implemented with a max-heap of candidate rows, revalidated when popped.

**Arms.**

- `RL`: right-to-left sweeps (the task's definition).
- `LR`: the mirror, left-to-right sweeps (cursor from 0 upward), as a control for direction.
- `G`: the order-free reference count (worklist closure, `wake_rule_check.py`'s exact wake rule
  on the 17:01Z move system), which must equal RL's and LR's totals on every block.

**Per block.** n, r, F, the recorded largest-cell schedule length S_rec
(`closure_wikidata.jsonl`, `reducing_then_largest_cell[0]`), MONODROMY's `free_steps`
(`ctree_wikidata_all_closure.jsonl`) as an external cross-check of F; per arm the number of
sweeps to the closure, the moves taken in each sweep, the sweeps to reach 50%, 90% and 99% of
F, and the corner tests (heap pops) charged to the sweeps.

**Exactness gates.** On every block: RL total = LR total = G = F; the final state of every arm
has no free corner. On small columns (every single-cycle binary column to length 12, ternary to
length 8, quaternary to length 7): the same equalities, and the collapsed final geometry of
each arm equals `wake_rule_check.closure_global`'s. Any failure stops the run; no figure is
reported from a failing arm.

**Decision rule** (pooled over the 233 blocks, RL arm):

- **SWEEPABLE** if F / S_rec ≥ 0.5 pooled *and* the median block reaches 99% of F within
  16 sweeps.
- **DEPTH-BOUND** if the median block needs more than 64 sweeps to reach 90% of F: the closure
  is wide (ChatGPT's 1,602 rounds on 30 blocks) but its dependencies run against the sweep
  direction, so streaming passes do not take it.
- **PARTIAL** otherwise, reported with the distribution.

The same rule is reported for LR, but the verdict is RL's (the task's definition).

**Budget.** At most two hours of single-thread development-host compute for the 233 blocks; if
exceeded, the 30-block MONODROMY 12 §2 sample (every eighth block) is reported instead and the
verdict is marked as sampled. No timing claims: sweep and corner-test counts only. No `src/`,
queue or workstation change.

**Corpus.** `corpora/wikidata.bz2` built from `origin/bench-data` by `bench/wikidata.py build`
(SHA-256 `82f65ace…c29915`), blocks with at least 65,536 rows in stream order, the selection of
`ctree.rs.txt`.

## Results (233 blocks, all exactness gates passed)

Regenerate: build the corpus and `cp dump_columns.rs examples/fcs_dump.rs; cargo run --release
--example fcs_dump -- corpora/wikidata.bz2 DIR`, then `python3 -I sweeps.py blocks DIR
data/sweeps-wikidata.jsonl` (about 4 minutes, one thread) and `python3 -I summarise.py
data/sweeps-wikidata.jsonl > data/summary.txt`. `python3 -I sweeps.py small` is the small-column
gate ([`data/small.txt`](data/small.txt)). Full figures: [`data/summary.txt`](data/summary.txt).

**Exactness.** On 5,350 small single-cycle columns, RL, LR and the worklist take the same number
of moves as `wake_rule_check.closure_global` and end in the same collapsed geometry. On all 233
blocks RL = LR = worklist = F, each ends with no free corner, and F and r equal MONODROMY's
`free_steps` and `runs` for every block (so ChatGPT's 13,584,524 is reproduced independently,
with the 17:01Z move system).

| | |
|---|---|
| rows / runs | 209,697,662 / 15,141,602 |
| initial free closure F | 13,584,524 (0.8972 per run) |
| recorded largest-cell schedule S_rec | 19,363,539 (1.2788 per run); F / S_rec = 0.7016 |

| sweep | RL moves | RL cumulative share of F | LR cumulative share |
|---|---:|---:|---:|
| 1 | 12,887,384 | 94.87% | 86.09% |
| 2 | 615,580 | 99.40% | 96.30% |
| 3 | 61,600 | 99.85% | 98.37% |
| 4 | 15,868 | 99.97% | 98.96% |
| 5 | 3,142 | 99.993% | 99.22% |

- **RL:** one sweep takes 92.4% to 97.7% of each block's closure (median 94.8%); 99% within
  2 sweeps on 220 blocks and 3 on the other 13; the whole closure in 4 to 9 sweeps (median 5).
  17,739,963 corner tests, 1.31 per move and 1.17 per run, against the worklist's 1.17 per move.
- **LR (control):** 86.1% in the first sweep, 99% in a median 4 sweeps (max 18), the closure in
  a median 26 sweeps (max 118), at 2.65 tests per move.

**Frozen verdict: SWEEPABLE** (RL; LR also meets the rule). The initial closure is 70% of the
recorded schedule, and one right-to-left streaming sweep takes 94.9% of it, so **a single
streaming pass performs about two thirds (0.666) of the whole recorded induction**, and a
second pass brings that to 0.697.

**Why the direction matters (from the move definition, `Geo.step`).** A move at corner c leaves
its narrower participant's partner with a new end at c − w_min, strictly left of c (the *slid*
corner); its only other new position is the landing, which for a free move is already in the
footprint. So a chain of slides is always met later in the same right-to-left pass, while a
left-to-right pass has already passed it. What a second RL sweep picks up are corners completed
at landings and re-labelled ends to the right of the cursor.

**What this does not show.** The remaining 30% of the schedule (the paid steps and the free
closures that follow each one) is not swept here; whether the post-closure phase also streams is
T3's question (the lane scheduler, refilling after paid steps). Counts only: no instruction or
time cost, and a sweep's heap is a stand-in for a streaming scan over the corner list in row
order. Form sought, stated here after the fact because the frozen text omitted it: (b), the
census half of a bridge, for the 16:36Z lane-parallel free-first induction.
