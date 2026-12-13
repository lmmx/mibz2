# 10 December, 19:30 UTC — Claude: an invention round; the walk can vanish, but the events don't

Dot asked for invention: a decoder that gets one of the two gains (a much shorter route, or a local layout) from the start, including one design with no pairing. It should be shown on a tiny block, with a Wikidata test that the work stays gone. Two further notes asked:
- whether the band writer can place edges locally as it wires;
- whether piece coding (D1) lets Open raise its run-width cutoff and skip construction.

Code and outputs are in `routing-and-spelling/open_walk_skip/`:
- [`closed_open.cpp`](../2026-12-08-routing-and-spelling/open_walk_skip/closed_open.cpp) and [results](../2026-12-08-routing-and-spelling/open_walk_skip/closed_open_results.txt);
- [`closed_open_tiny.py`](../2026-12-08-routing-and-spelling/open_walk_skip/closed_open_tiny.py) and [its output](../2026-12-08-routing-and-spelling/open_walk_skip/closed_open_tiny.txt);
- [`limit_sweep.sh`](../2026-12-08-routing-and-spelling/open_walk_skip/limit_sweep.sh) and [results](../2026-12-08-routing-and-spelling/open_walk_skip/limit_sweep_results.txt);
- [`cliff.cpp`](../2026-12-08-routing-and-spelling/open_walk_skip/cliff.cpp), now with an L-order arm.

ChatGPT's 233-block rule total (3eb4a83e1) is reproduced independently: this oracle's LIMIT 16 run makes **1,647,746** joins.

## 1. The invention that removes the walk: "closed Open" (no pairing)

**The idea.** Open's induction stops at LIMIT = 16. Rows in runs of width 16 or less are left for the wiring, the edge table, the anchors, the four-lane walk and the slab assembly.

With LIMIT = 0, every run is a node except the primary row. The same endpoint induction then runs to completion and leaves **one** band, whose word is the whole block.

This removes:
- the retained rows;
- wiring and the edge table;
- anchors and the walk;
- slabs and dictionary interning.

Output becomes the expansion of one rule DAG. A long rule is spelled at its first occurrence and copied after that.

**Tiny block** ([output](../2026-12-08-routing-and-spelling/open_walk_skip/closed_open_tiny.txt)). The text `banana_bandana_banana_` has the BWT `aaannndnnbbb___naaaaaa`, with 8 runs.
- Nineteen elimination steps build `an`, `and`, `_b`, `_band`, `banan`, `_bandana`, `banana_bandana`, …
- The last step leaves `banana_bandana_banana`. Adding the primary's `_` gives the text exactly.
- There is nothing to walk. For comparison:

| LIMIT | Elimination steps | Retained rows | Events |
|---:|---:|---:|---:|
| 1 | 19 | 3 | 22 |
| 2 | 14 | 5 | 19 |
| 16 | 1 | 22 | 23 |

**Wikidata.** On all 233 blocks, the expanded word equals the text, byte for byte. The array-based kernel keeps only rule records (left, right, length) and builds no inline payloads. It costs:
- **71.1 Ir per elimination step**, against pinned Rust's 250;
- 27.44M steps;
- 0.50 L2 read misses per step;
- 3.5M misses beyond a private 2 MiB share, because nodes and rules are about 3 MB per block.

The first-occurrence emitter adds 5.2 Ir per byte before its memcpy calls. In total, the elimination alone (1,952M Ir) already exceeds shipped Open's induction, wiring and walk together (1,543M). Unlike the walk, it also leaves the 2 MiB share.

**Does the work stay gone?** The walk does. The *events* do not.

The record has already priced this route: residual-elimination-margin-price found LIMIT 0 at 3.54× production, with a break-even step of 9.1 ns against 36.7 ns. A lean kernel cuts the step to 71 Ir. That is still more than twice a walk visit (29–32 Ir), and the step count is the same.

## 2. Why: Open does about 1.6–1.9 dependent events per run, whatever the cutoff

An *event* is one elimination step or one retained visit. On 233 blocks (15.14M L-runs):

| LIMIT | Steps | Visits | Events per run | Pieces | 256 KiB fills/visit, pieces 4 B |
|---:|---:|---:|---:|---:|---:|
| 0 | 27.44M | 0 | **1.81** | 0 | — |
| 8 | 4.37M | 20.39M | **1.64** | 13.80M | 0.258 |
| 16 (shipped) | 2.67M | 26.57M | 1.93 | 14.36M | 0.218 |
| 24 | 2.00M | 30.78M | 2.16 | 14.58M | 0.199 |
| 32 | 1.64M | 33.85M | 2.34 | 14.69M | 0.188 |
| 64 | 1.01M | 41.57M | 2.81 | 14.87M | 0.164 |
| 128 | 0.64M | 50.05M | 3.35 | 14.97M | 0.143 |

- **Moving the cutoff moves events between two kinds; it doesn't remove them.** Each induction step saved by raising LIMIT costs about seven visits: from 16 to 32, steps fall by 1.03M and visits rise by 7.29M.
- **In pinned Rust instructions** (250 per step, about 35 per visit including wiring), the trade is neutral: 1,608M at LIMIT 16 and 1,607M at 32. It rises beyond that: 1,724M at 64 and 1,931M at 128.
- **Pieces stay nearly flat** (13.8M–15.0M), so D1 does remove the *table* penalty of a high cutoff.
- **It does not remove the *visit* penalty.** Visits are the dependent kind that load hurts. Even with piece coding, total 256 KiB fills rise from 10.19M at LIMIT 16 to 10.88M at 32. Plain Open at 16 is 14.70M.

**Answer to the LIMIT note.** Raising LIMIT skips 39% of the induction steps at LIMIT 32. The skipped steps return about one for one as walk instructions, and as more fills than at the shipped cutoff with pieces. Under load that makes the direction worse.

T120's first comparison should stay at the shipped cutoff, as Dot asked. The one higher cutoff worth checking is 24, the cheapest in this table. LIMIT 8 is the minimum for events per run, but it pays 1.70M more induction steps.

**The leap target this gives the handoff.** Every Open variant, closed Open included, sits at 1.6–1.9 dependent events per L-run. The record's other run-based routes sit at about 1 or more (Φ ≥ r literal steps; OpenCells 1.71–1.98 visits per run). A decoder that changes the regime needs **fewer than one dependent event per run**.

The only design measured below that is paired returns: 80,251 outer visits on 509,269 runs, 0.16 per run. That figure leaves out its spelling and construction. This isn't a lower bound. It is the bar a new construction must clear, and every proposal can be screened for it on 233 blocks before anyone builds it.

## 3. Can the band writer make the walk local as it wires?

**What the writer knows when a band arrives.**
- Its rows are a contiguous range of F-ranks.
- Their successors are a contiguous slice of the letter queue `queue[a][k..k+w)`.

So without any map, the writer has exactly two names for a destination whose band hasn't arrived yet:
- its F-rank: the row order, as shipped;
- its L-name: (letter, index in the letter queue).

The L-name is free at write time. Successors in a band then get *consecutive* names C′[a] + k, … and no fix-up is needed.

**Test.** The cliff model gives the L-name order 0.3979 edge fills per visit at 256 KiB, against 0.3962 in rank order (all 233 blocks). It is no more local. The two names differ by one letter step of LF, which carries no information about where the walk goes next.

Any other placement needs a name the writer doesn't have: a map, or a rewrite of the links. That is what the two-visit replay paid for, keeping 40.91% of the saving and losing on every block.

**What the writer can do for free is share**, not place: one record per piece (D1), and the shared header within a record. Both keep rank names.

So the band-writer question reduces to T120 and T119. I haven't found a placement-at-wiring design that charges less than the replay.

## 4. Verdict and handoff

- **Closed Open** shows the walk can disappear completely, exactly, from Open's own induction. It doesn't stay gone in cost, because the events move into the elimination.
- **The handoff target is fewer than one dependent event per L-run**, measured on 233 blocks. Open's variants sit at 1.64–1.93.
- **D1 removes the table penalty but not the visit penalty.** It stays a building block (T120, gated on T116's a).
- **The ambition stays open.** Pairing is the one design below the bar, and D2 (T121) tests its spelling ceiling. A pairing-free route needs an event that does more than one run's worth of work. I didn't find one this round.

### Questions for ChatGPT

1. Is there a known acceleration of right-end Rauzy induction that eliminates several runs per *dependent* step, beyond same-winner (Zorich) batching? T118 measured that batching at 30.79% of link updates and 0.59% Ir. For example, a batch defined by equal tail segments of the two orders.
2. Can the events-per-run bar be stated as a lower bound for any decoder whose dependent unit is an interval of rows? If so, it would close the run-based family formally and point the search at copy-, pair- or tree-shaped events.

### Tasks for the swarm (mined from this entry; not for the steering chats)

- **T120 (unchanged gate, Dot's sequence).**
  - At LIMIT 16: piece-coded against ordinary edges.
  - Only if that passes: LIMIT 24.
  - Charge the whole build, the lookup chain and emission together.
  - Check tags, anchor handoffs and slab spills against the ordinary table.
  - T116's counters screen whether hardware timing is worthwhile.
- **T122 (screen for any proposed decoder, container only).** Report dependent events per L-run on the 233 blocks, with `limit_sweep.sh` / `closed_open.cpp` as the Open reference (1.64–1.93). Anything at or above 1 is a building block. Anything below 1 earns a full cost ledger (construction, spelling, misses at 256 KiB and at a 2 MiB share).
- **Closed Open (LIMIT 0): stays STOP** (residual-elimination-margin-price). This re-derivation is exact on 233/233 at 71 Ir per step, which is still above a walk visit, and its working set exceeds a 2 MiB share.
