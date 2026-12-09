# Lane scheduler simulation (T3): free-first and full lanes coexist up to 16 lanes

- **Investigation:** `grothendieckian-synthesis--lane-scheduler-simulation`
- **Mechanism:** `rauzy-lane-scheduler-sim`
- **Task:** T3 of [routing and spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md)
  (16:52Z swarm tasks), with ChatGPT's 17:01Z refinements (three policies, batch price, lane
  accounting L·T = (r₂ − 1) + U + I).
- **Frozen before the 233-block run:** [FROZEN.md](FROZEN.md) (question, contract, decision rule).
- **Base:** `origin/master` `04e37daf33`; corpus `corpora/wikidata.bz2` SHA-256 `82f65ace…c29915`,
  233 blocks of at least 65,536 rows, 15,141,602 runs.

## Files

| file | what |
|---|---|
| [`lanes.rs`](lanes.rs) | the simulator (copy to `examples/lanes_t3.rs`; `cargo run --release --example lanes_t3 -- corpora/wikidata.bz2 1`) |
| [`wikidata.jsonl`](wikidata.jsonl) | one line a block: n, r, floor r₂ − 1, and per arm steps, paid, ticks, idle, initial free closure |
| [`summarise.py`](summarise.py), [`summary.txt`](summary.txt) | the pooled table below |

## Answer

**Free-first ordering and full lanes coexist at L = 4, 8 and 16, but only if a lane that
finds no free step pays the largest ready cell instead of waiting for global quiescence.**
That policy (g2) costs 0.2% to 1.1% more steps than strict global free-first and fills
98% to 99.98% of slots. Strict global free-first (g1) keeps 1.277 steps per run but leaves
lanes idle (54% busy at L = 8). Replaying the sequential worklist's order gives almost no
parallelism (0.92 ticks per run at any L). Lane-local stripes (s) pay more and fill fewer slots.

**Decision (frozen rule: some arm with steps per run ≤ 1.30 and busy ≥ 0.90):**
*coexist* at L = 4 (g2: 1.2786, 0.9998), L = 8 (g2: 1.2819, 0.9968) and L = 16 (g2: 1.2897,
0.9802); *conflict* at L = 32 (g2: 1.3110, 0.8875; no other arm qualifies).

## Pooled results (233 blocks; per run = ÷ Σr)

Ideal ticks = (r₂ − 1)/(L·r), the floor any one-handed schedule needs. Busy = steps/(L·T);
"busy min" is the worst block.

| arm | L | steps/r | paid/r | ticks/r | ideal/r | ticks ÷ ideal | busy | busy min |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| g1 (sequential) | 1 | 1.2769 | 0.0566 | 1.2769 | 1.2203 | 1.046 | 1.0000 | 1.0000 |
| g1 global free-first | 4 | 1.2769 | 0.0566 | 0.4174 | 0.3051 | 1.368 | 0.7648 | 0.7017 |
| g1 | 8 | 1.2769 | 0.0566 | 0.2956 | 0.1525 | 1.938 | 0.5400 | 0.4677 |
| g1 | 16 | 1.2769 | 0.0566 | 0.2383 | 0.0763 | 3.124 | 0.3350 | 0.2761 |
| g1 | 32 | 1.2769 | 0.0566 | 0.2102 | 0.0381 | 5.512 | 0.1898 | 0.1514 |
| **g2 free-first, fill with largest paid** | 4 | **1.2786** | 0.0583 | **0.3197** | 0.3051 | 1.048 | **0.9998** | 0.9918 |
| **g2** | 8 | **1.2819** | 0.0616 | **0.1608** | 0.1525 | 1.054 | **0.9968** | 0.8656 |
| **g2** | 16 | **1.2897** | 0.0694 | **0.0822** | 0.0763 | 1.078 | **0.9802** | 0.7181 |
| g2 | 32 | 1.3110 | 0.0907 | 0.0462 | 0.0381 | 1.211 | 0.8875 | 0.5317 |
| s stripes, lane-local paying | 4 | 1.3081 | 0.0878 | 0.3590 | 0.3051 | 1.177 | 0.9108 | 0.8530 |
| s | 8 | 1.3473 | 0.1270 | 0.2039 | 0.1525 | 1.337 | 0.8259 | 0.7522 |
| s | 16 | 1.3725 | 0.1522 | 0.1197 | 0.0763 | 1.569 | 0.7168 | 0.5966 |
| s | 32 | 1.3883 | 0.1680 | 0.0709 | 0.0381 | 1.858 | 0.6123 | 0.5032 |
| rp replay of g1's order | 4 | 1.2769 | 0.0566 | 0.9243 | 0.3051 | 3.030 | 0.3454 | 0.3144 |
| rp | 8 | 1.2769 | 0.0566 | 0.9193 | 0.1525 | 6.027 | 0.1736 | 0.1575 |
| rp | 16 | 1.2769 | 0.0566 | 0.9186 | 0.0763 | 12.04 | 0.0869 | 0.0788 |
| rp | 32 | 1.2769 | 0.0566 | 0.9185 | 0.0381 | 24.09 | 0.0434 | 0.0394 |

Initial free closure (steps before the first paid step, g1): 13,584,524 pooled, **0.8972 per run**,
which reproduces ChatGPT's 17:01Z count exactly (13,584,524 steps, 0.8972 per run). The
sequential g1 count, 1.2769 per run (19,334,950 steps), is 0.15% (−28,589 steps) below the
archived `width_orders.rs` 1.279 largest-cell schedule (19,363,539); `lanes.rs` exhausts the
true global free closure before every paid step (fixing `width_orders.rs`'s missed-free-move
defect documented at 17:01Z, e.g. `bbcaacccb`) in addition to tie-breaking differences among
equal cells. The floor Σ(r₂ − 1) = 18,477,468 = **1.2203 per run** matches the recorded 1.220 r.

## Readings

1. **Global quiescence is what idles lanes.** g1's own steps are the best (1.2769), but every
   paid step waits for the whole block's free work to drain, and the free work near quiescence
   is thin. At L = 8 it needs 0.2956 ticks per run, 1.84× g2's 0.1608. ChatGPT's bound for
   issuing each paid step alone (at most 87.93% busy at L = 4, 75.74% at L = 8) is an upper
   bound; the simulation sits well below it (76.5%, 54.0%), because lanes also idle in the
   thin free tail before each quiescence, not only on the paid tick itself.
2. **Paying early costs almost nothing.** g2 pays the largest ready cell whenever a slot would
   otherwise idle. At L = 8 that adds 0.0050 paid steps per run (8.8% more paid steps, 0.4% more
   steps in all) and brings ticks to within 5.4% of the floor's ideal. So T3's worry, that
   free-first order and full lanes conflict, does not bind up to L = 16 on Wikidata. ChatGPT's
   17:01Z warning stands as stated: judged by steps alone, g1 wins; judged by ticks, g2 wins at
   every L ≥ 4.
3. **Order matters more than count for lanes.** Replaying the sequential LIFO (`Vec::pop`)
   worklist schedule in order gains only about 1.39× at any L: consecutive steps popped from a
   LIFO free stack almost always share a letter (a depth-first carry chain; FIFO sequential
   replay was not measured). A lane scheduler must draw from the ready pool, not from a recorded
   LIFO order.
4. **Row stripes are the wrong partition.** Giving each lane a row stripe and letting it pay
   when its own stripe stalls (ChatGPT's third policy, with free-work stealing) pays 1.5× to 2.2×
   as many cells as g2 and fills fewer slots. A stripe runs dry of free work long before the
   block does, so lane-local stalls are frequent; stripes also do not separate letters (16:36Z
   stripes measured 68% of refined bands crossing at 8 stripes).
5. **Where it stops.** At L = 32, g2's slot filling starts to pay real cost (1.311 steps per
   run, 0.0907 paid) and busy falls to 0.89 (0.53 on the worst block). Claude's 16:36Z
   estimate of about 30-way parallelism is consistent with this: about 16 lanes is where the
   free closure's width runs out.

## What this does not show

- **Ticks are not time.** No instruction, memory, selection, refill or synchronisation cost
  is charged; each tick costs the same. g2 needs a ready heap per pool and a per-tick conflict
  test; its cost per step is the open quantity (T5's counters).
- **Disjointness is by participant letter.** Two steps on disjoint letters commute in the
  geometry (checked: steps = (r₂ − 1) + paid on every arm and block, and every arm ends with
  one letter of length n). Cache-line sharing between lanes is not modelled; that is T4.
- **Paid choice is largest-cell only,** with no two-handed moves (T13) and no exact optimum. The
  ideal column is a one-handed floor, not an achievable bound for every L.
- **Wikidata only.** Prose and other corpora were not run.

## Checks

- Exhaustive single-cycle columns (binary to length 16: 8,798, matching ChatGPT's count of
  primitive binary necklaces; ternary to 9: 3,499; quaternary to 8: 11,460), every arm at
  L ∈ {1, 4, 8, 16, 32}, with a brute-force test before every g1 paid step that no free step
  is ready anywhere, and at the end that no step remains: 0 failures. Identities
  steps = (r₂ − 1) + paid, L·T = steps + idle, one letter of length n left.
- The same brute-force quiescence test on Wikidata blocks 0, 100 and 200: passed, output
  byte-identical to the unchecked run.
- Floor per block equals MONODROMY 7's recorded `floor` (block 0: 62,137).
