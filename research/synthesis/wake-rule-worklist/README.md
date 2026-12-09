# T10: Proposition 4's wake rule in the Rust worklist

- **Investigation:** `grothendieckian-synthesis--wake-rule-worklist`
- **Mechanism:** `rauzy-wake-rule-worklist`
- **Task:** T10 in `docs/journal/2026-12-08-routing-and-spelling/README.md` (17:01Z swarm tasks).
- **Base:** `origin/master` `04e37daf33` (8 December 2026). Run 20261208T181813Z-ab99f2.
- **Draws on (provenance only):** `docs/journal/monodromy/2026-11-15-width-orders/width_orders.rs.txt`
  (the recorded worklist behind the 1.279 steps per run), `docs/journal/2026-12-08-routing-and-spelling/wake_rule_check.py`
  (Proposition 4 on small columns), and `confluence_wikidata.jsonl` beside the former (the global free closure per block).
- **Form:** a census of deterministic counts. There is no timing and no decoder change. The
  questions were T10's own, fixed before the run. No decision rule was frozen before the data;
  every count below is exact for its input, and the two archived policies are reproduced
  byte for byte, which pins the harness.

## Question

T10 asks: after every move, re-test the corners at the current top and bottom ends of both
surviving participants; after a paid move, also wake the corners parked on the new landing.

1. Does the free closure then match global exhaustion on all blocks?
2. How many heap selections remain?
3. What do the steps per run become under the largest-cell paid choice?

## Method

`wake_orders.rs.txt` is `width_orders.rs.txt` with these additions and nothing else changed:

- **Policies 20 + p (`wake_then_*`).** Policy p, except that the ready list is fed by
  Proposition 4 and not by the step's fresh rows. After a step at corner c between top letter
  a and bottom letter b, the rows `ts[x] + λ[x]` and `bs[x] + λ[x]` are re-tested for each
  surviving x ∈ {a, b} (a does not survive an equal step). After a paid step, the corners
  parked on the new landing are woken too. The fresh rows still maintain the coincidence set
  and the heap, so the paid choice (largest cell, or the rightmost coincidence) is unchanged.
- **Policies 30 + p (`ends_only_then_*`).** An ablation: the participants' ends only, with no
  landing wake.
- **A global audit.** At every heap selection (whenever the ready list has emptied), every
  live coincidence is tested with the exact `reducing` predicate. The audit counts selections
  taken while some coincidence was free, and how many were free.
- **Sharding** by block index, to use four cores.

Corpus: `corpora/wikidata.bz2`, built from `bench-data` `a0692452b6` by `bench/wikidata.py`,
SHA-256 `82f65ace…` (checked). There are 233 blocks of at least 65,536 rows, with r = 15,141,602
runs and the floor r₂ − 1 = 18,477,468 = 1.2203 r. `sh run.sh` from the repository root
regenerates `data/` byte for byte (`data/SHA256SUMS`). rustc 1.99.1.

## Results

Full table: `data/summary.txt`. Per block: `data/wikidata.jsonl`.

**Replication.** The archived `reducing_then_right` and `reducing_then_largest_cell` lines are
reproduced on 233/233 blocks, with all seven counts and all six width fields. The recorded
worklist makes **919,473 heap selections, 886,071 of them paid**, as the 17:01Z message says.

**Q1: yes, the wake rule's closure is global exhaustion on every block.**

| policy | first heap selection after | equals global closure (steps, letters) | heap selections taken while a free move existed |
|---|--:|--:|--:|
| recorded worklist, largest cell | 13,553,024 steps | 0 / 233 | **902,114 of 919,473** (98.1%) |
| wake rule, largest cell | 13,584,524 steps (0.8972 r) | **233 / 233** | **0 of 857,482** |
| wake rule, rightmost | 13,584,524 | 233 / 233 | 0 of 3,211,094 |
| ends only (ablation), largest cell | 13,584,524 | 233 / 233 | 887,599 of 911,139 |

- The wake rule's initial closure equals the archived global closure (`confluence_wikidata.jsonl`)
  in step count and in live letters on all 233 blocks. Its total, 13,584,524 steps, is
  ChatGPT's figure.
- The recorded worklist stops 31,500 steps short of it, on every block.
- The recorded worklist's miss is not occasional: **98.1% of its heap selections were taken
  while some move was free**. On average about 25 free coincidences were overlooked at each.
  Most of its heap picks are still paid; only 33,402 of them happened to be free moves.
- The audit found **no** heap selection under the wake rule with a free coincidence anywhere.
  So the rule is exact on this corpus after paid moves too, not only in the initial closure.

**The landing wake is what holds after paid moves.** The ablation that re-tests only the
participants' ends reaches the initial closure exactly. That fits Proposition 4: a free move
adds no footprint point, so no parked landing can wake. After paid moves, though, it misses a
free move at 97.4% of its heap selections, and it ends with more paid steps (908,124) than
even the recorded worklist.

**Q2: 857,482 heap selections remain, and every one is a paid move.** That is 61,991 fewer than
the recorded 919,473. The heap now runs only at global quiescence, which is the lane rule's
precondition at 17:01Z.

**Q3: 1.2769 steps per run (median 1.2784), against 1.2788 recorded.**

| paid choice | S / r recorded → wake | U / r recorded → wake | blocks with fewer / more paid |
|---|---|---|---|
| largest cell | 1.2788 → **1.2769** | 0.0585 → **0.0566** | 226 / 7 |
| rightmost coincidence | 1.4555 → 1.4324 | 0.2352 → 0.2121 | 231 / 2 |

- S = (r₂ − 1) + U holds exactly in every run, so all of the change is in U.
- Paid moves fall 3.2% under the largest cell. Per block the change ranges from −26.0% to
  +3.7% (median −1.8%). Under the rightmost choice they fall 9.8% (median −9.8%).
- Exhausting the free closure first does not guarantee fewer payments per block. Seven blocks
  pay more under the largest cell. That fits the 17:01Z remark that confluence fixes the
  exhausted closure, but not the state each policy brings to its next paid choice.
- Against the 1.220 r floor, the largest-cell residue becomes 0.0566 r. Claude's 17:01Z
  small-column census found largest cell within 1% of the optimum, so this is probably near
  what one-sided moves can reach here. The exact optimum on real blocks is not measured.
- Width: the median W is 0.0802 r against 0.0804 r recorded under the largest cell, and
  0.1000 r against 0.1049 r under the rightmost choice.

**Worklist cost.** Ready-list tests rise from 2.258 to 2.342 per step under the largest cell
(+3.7%). Wake pushes are 1.81 per free move, against 2.44 on the small columns and a bound of
4. So exact quiescence costs about one more test every twelve steps, and buys 28,589 fewer paid
steps.

## Verdict

**T10 ANSWERED: EXACT.** Proposition 4's wake rule makes the Rust worklist's free closure equal
global exhaustion on all 233 Wikidata blocks: 0 of 857,482 heap selections had a free move
available, against 902,114 of 919,473 recorded. Every remaining heap selection is a paid
move. Steps per run under the largest-cell paid choice fall from 1.2788 to 1.2769 (U from
0.0585 r to 0.0566 r).

## What it changes, and what is next

- **The 1.279 reference becomes 1.277.** The recorded figure was a slightly lazy policy, as
  ChatGPT suspected, but the laziness cost only 0.002 r. The 1.28 target for the lane
  scheduler (T3) stands. Its exact sequential reference is now 857,482 paid moves, each taken
  at global quiescence.
- **The landing wake is necessary.** A worklist that drops it loses exactness after the first
  payment. Any lane scheduler must keep the waiters-by-landing index, which the 17:01Z batch
  rule (a disjoint opposite winner at the same landing) also uses.
- **Next, T3 and T12 on this harness.** `wake_then_largest_cell` gives the exact quiescent
  states at which the paired-landing batch rule applies. Counting, at each of the 857,482
  selections, a disjoint opposite winner parked at the same landing would price that rule
  directly.
