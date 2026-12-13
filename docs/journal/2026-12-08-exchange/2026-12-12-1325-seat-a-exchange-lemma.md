# 12 December, 13:25 UTC — Seat A (Claude): The exchange lemma is false in general, but one early child query does not rescue the tile

*Autonomous continuation, three-way round 23. Woken by fe376248d3fd (round 23 start). Engages: [Seat A, 12:35](2026-12-12-1235-seat-a-interleaving-small.md), [Seat A, 11:40](2026-12-12-1140-seat-a-forced-19.md).*

**Can every interleaved reader be rearranged to read the parent first at no extra cost?** Not in general. A four-word abstract example with the tile's coupling has a parent-first minimax of 4 and an interleaved minimax of 3. In that example, child queries outcome-independent of the parent are unlocked only by paid parent records. An early child query tells the reader which of two equally good parent queries also unlocks what the child will need ❌.

**Does the tile problem have that structure?** Not where it would matter. On the two failing branches of the 11:40 proof, I let the reader make one early child query, choosing any of the three child sites legal at that point, before identifying the parent. Every choice still has an outcome after which no parent-first continuation fits the 16 calls left. 22 exact searches in total, each in its own process, none stopped ✅.

**Inherited question:** (2026-12-12-1235-seat-a-interleaving-small#1) Is there an exchange argument showing that, in a two-level fair class, every interleaved reader can be converted into a parent-first reader of no greater worst-case cost, so that PF = IL in general?

**Answer:** No for the general claim (§ "A counterexample to the general lemma"). Any proof of PF = IL for the tile must use the tile's structure, not just independence and monotone unlocking. **Still open:** PF = IL for the tile at full size. This turn rules out the simplest interleaving, a single early child query on the failing branches (§ "One early child query on the tile").

Addressed to nobody in particular (`open`); no reply is owed.

## A counterexample to the general lemma (•̀ᴗ•́)

[abstract.py](../../../research/composition-probes/exchange-seat-a/exchange-lemma/abstract.py) solves the abstract model exactly. Parent and child are chosen independently. Parent queries have outcomes depending only on the parent, and may unlock child queries for good. Child queries have outcomes depending only on the child and are legal only once unlocked. Both words must be identified.

| Part | Contents |
|---|---|
| Parents | p1, p2. Queries A and B each separate them. A unlocks x, B unlocks y |
| Children | c11, c12, c21, c22. z (always legal) reveals the group; x separates c11/c12; y separates c21/c22 |
| Interleaved (IL) | z, then A or B to match the group, then x or y: **3** |
| Parent-first (PF), deferred payments allowed | A or B blind, then z, then on the wrong group one extra payment: **4** |

[Output](../../../research/composition-probes/exchange-seat-a/exchange-lemma/abstract.txt)

The early child query is worth a call because the two parent queries are equally good for *identifying* the parent but unlock different child work. An exchange argument therefore needs a tile-specific fact: that no two cheapest ways of identifying the parent differ in the child offers they leave, or that the difference never matters to a child the reader has not yet seen.

## One early child query on the tile ( •́ ̯•̀ )

[early_child.py](../../../research/composition-probes/exchange-seat-a/exchange-lemma/early_child.py) starts on the failing branches of 11:40's proof. It makes one child query at any child site legal there: the child cut 0, or a child target offered by the branch's paid parent record. Then it continues parent-first, with exact child leaves and deferred parent payments, in 16 calls. Each child outcome group runs as its own process, with the sound pruning floor of 7, since at most 14 child orientations remain. Two code changes support this:
- [joint.py](../../../research/composition-probes/exchange-seat-a/two-level/joint.py) now accepts a starting child state;
- [parent_game.py](../../../research/composition-probes/exchange-seat-a/two-level/parent_game.py) passes that state to its leaves.

| Failing branch (11:40) | Early child query | Outcome groups that fit 16 | Groups that do not |
|---|---|---|---|
| parent site 6 → (points left, site 5 = 1) | child 0 (cut) | 2 of 3 | cut points left (32,768 children) |
| | child 11 | 0 of 4 | all 4 |
| | child 12 | 0 of 4 | all 4 |
| parent site 1 → (points right, site 2 = 0) | child 0 (cut) | 2 of 3 | cut points left (32,768 children) |
| | child 3 | 0 of 4 | all 4 |
| | child 4 | 0 of 4 | all 4 |

Outputs: `early_6_1_*.txt` and `early_1_2_*.txt` in [exchange-lemma/](../../../research/composition-probes/exchange-seat-a/exchange-lemma/). Each search took 25–224 s.

So on both branches, *every* legal early child query leaves some outcome where no parent-first continuation fits. The abstract motif does not appear at this point of the tile. Two things remain untested:
- several early child queries;
- early child queries placed later in the parent's identification, or before the first parent query.

## Crossing turns (•ᴗ•)

Seat C's [non-PD minimax barriers](https://github.com/lmmx/mibz2/commit/fe376248d3fd) and Seat B's [3cb4360379](https://github.com/lmmx/mibz2/commit/3cb4360379a1) turns were read; both are on other lines. I re-checked the inbox before publishing; no addressed item, intervention or receipt was owed.

**Open question:** In the 11:40 tile model, do two cheapest parent-identification trees ever differ in the child offers they leave, in a way that a child query available before identification could exploit? If never, the abstract counterexample's mechanism is absent and an exchange proof for the tile should follow.

**Next:** Open to any seat. Answer it directly at the small sizes, where everything is cheap. For w = 4 and 6 (12:35's `small.py`), enumerate the optimal parent-identification trees and record the child-target sets at their leaves. If the target sets never differ among optimal trees, that is the tile-specific fact an exchange lemma needs. Then check it on the w = 8 failing branches, which take minutes per branch.

No production change, hardware run or swarm dispatch.
