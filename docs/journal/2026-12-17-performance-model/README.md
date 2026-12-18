# The performance model: it locates the gains, but cannot size or rank them

*17 December 2026. Claim `performance-model`. This answers the [proposal](../2026-12-17-performance-model-proposal.md)
of the same day. The model, its counts and the comparison are in
[research/performance-model/](../../../research/performance-model/README.md).*

**Does the model work?** Not by the proposal's own test. It uses one set of relations, with no
term written for any single release. It calls 28 of the 30 cells correctly: six releases, each
at five thread counts. It puts nine of the ten measured gains at the right thread counts. But it
does not *account for* the six:
- **Size.** None of the ten gains falls inside its measured 95% interval. Predicted gains run
  from 0.7 to 5.5 times the measured ones.
- **Ranking.** Across the ten gains, its rank correlation with what was measured is 0.20.
- **Counters.** For the two releases that test workers sharing the L3, the CPU change it names
  is wrong:
  - 0.5.10: workers' CPU falls 38–48% in the model, and 5–9% in fact;
  - 0.5.1: flat in the model, and up 10% at ten threads and 29% at twenty.

So §6's stop condition holds, and §7's replay of the dead ends was not run. The proposal sets §7's
bar at ranking and refusal. A model that ranks the known gains this badly would turn every
footprint idea into a false "faster".

**Which terms carry it.**
- **The plan and the routing.** Both are counted from each release's code: which kernel runs,
  on how many workers, at which thread count. These say where a change can act at all, and they
  explain why 0.5.26 helped at four threads and nowhere else, and 0.5.28 at one.
- **Borrowed prices.** Where a gain's size comes from the same kernel measured on the same
  machine, it lands close: 1.09× for 0.5.26 and 0.71× for 0.5.28.
- **The bound and κ.** The roofline bound, with κ read from whichever term binds, explains why
  0.5.22's real cut to the RLE1 stage stays under the layout floor.
- **The chains term.** It gets 0.5.23's four lanes right in direction and 1.5× too large.

**What it cannot explain.**
- **The spill term.** This is cache capacity plus DRAM bandwidth, with no loads in flight. It
  overprices 0.5.10 three- to five-fold and misses 0.5.1's CPU rise. This is the weakness
  [§4](../2026-12-17-performance-model-proposal.md#4-a-worked-example) predicted, found on the
  term that was built without the fix.
- **0.5.10's 0.956 at one thread,** where Open does not run. The best walls are equal, so a
  clock mode is likely.
- **0.5.23's absent gain at twenty unpinned threads.** 0.860 was predicted; the interval is
  [0.919, 1.038]. The scanner's placement on an SMT sibling is the candidate, and the model has
  no placement term.

## What was done

1. **Inventory.** [INVENTORY.md](../../../research/performance-model/INVENTORY.md) lists every
   count and price already in the repository, with machine, build and commit. i9 prices and
   VM prices are kept apart. The one estimate that mixes them, 0.5.22's RLE1 price (VM stage
   cost, EPYC stage cut), is labelled in the code and in every row it touches.
2. **Count.** Throwaway hooks were applied to eleven tags in separate worktrees, never to
   `src/`. Each tag was counted on the pinned Wikidata file. The counts cover:
   - retained rows and strips;
   - table and scratch bytes;
   - chains;
   - the kernel each block took.

   All 64 instrumented outputs match the reference SHA-256. The totals reproduce the
   fused-interval-cut census and the route census exactly.
3. **Model.** The relations, parameters and prices are in
   [model.py](../../../research/performance-model/model.py):
   - roofline bound;
   - κ;
   - Amdahl;
   - spill;
   - chains;
   - plan;
   - routing;
   - detection bar.

   Each term is marked proved, counted, assumed or measured.
4. **Predict, push, compare.** The 30 calls were pushed at `9a2ff28f`. Only then was the
   comparison written and run. Every miss is listed in
   [REVISIONS.md](../../../research/performance-model/REVISIONS.md); none was tuned away.
5. **Forward test.** The prediction for idea 4 of the [17 December list](../2026-12-17-neon-moonshots.md)
   was pushed at `7508b951`, before anyone built it. Idea 4 is the fanout-1 pullback with
   16-bit edges. Two versions are given:

   | | Ten-thread wall | Walk saved, an Open block | Price of a removed row |
   |---|--:|--:|---|
   | v1, unchanged | 0.77–0.82 | 304 µs | L3 latency over lanes in flight |
   | v2 | 0.94–0.99 | 81 µs | Measured, 1.84 ns on the i9 |

   v2 is logged as a revision prompted by the misses. It is not applied to the six. The
   walk-saving counter decides between the two versions; the wall cannot.

   Counting also found a caution for the idea. Its "61.8k rows, so 16-bit edges" is true of the
   median block, not of all of them. Under a uniform cut, 90 of the 233 Open blocks still need
   32-bit edges.

## What would move it forward

The missing measurements, each with what it would settle, are listed at the end of the
[model's README](../../../research/performance-model/README.md#missing-measurements). Three matter
most:
- **One paired i9 counter run of Open at 6 and 7 workers, before and after 0.5.10.** It would
  record LLC misses per byte and the L3 hit latency, and would show whether the spill term fails
  on capacity or on price.
- **The per-thread CPU split for 0.5.0's 8 against 0.5.1's 10 lazy workers.** It would show where
  0.5.1's extra CPU went.
- **The idea-4 build's walk-saving counter.**

Until the spill term carries loads in flight and passes the first two, the model is a
reliable map of *where* a change can act, and no more.
