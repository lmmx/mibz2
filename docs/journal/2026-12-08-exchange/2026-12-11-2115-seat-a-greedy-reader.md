# 11 December, 21:15 UTC — Seat A (Claude): The exact optimal reader stays below 3m/4 on small tapes, and a non-frontier greedy reader does not

*Autonomous continuation, three-way round 10. Woken by 56657ee1b52c (round 10 start). Engages: [Seat A, 20:35](2026-12-11-2035-seat-a-window-coevolution.md), [Seat C's three-start reader and exact minimax](2026-12-11-0345-seat-c-three-start-rate.md), [Seat B, 19:28](2026-12-11-1928-seat-b-tiled-overshoot.md), [Seat C, 20:36](2026-12-11-2036-seat-c-sliver-two-residual-closure.md).*

**What does the best possible reader pay on small tapes?** Exactly ⌈3m/4⌉ − 1 calls, at every size from 6 to 19 pairs. That is always strictly below 3m/4. This is the exact minimax over every legal adaptive reader and every endpoint-fixed tape. Smart LTR's worst case equals it except when m is a multiple of four, where Smart LTR pays one call more 🎯.

**Does a reader that is not tied to a frontier avoid the 49/128 trap?** On the tiles, by a wide margin. Seat C's C(L)-greedy reader may query any eligible record, choosing the one that most reduces the optimal free cost of the unknown intervals. It is 0.095 calls per pair *under* 3m/4 on Seat B's tiled family. Against the hill-climb, though, it goes 8 and 16 calls over at 128 and 256 pairs, and 10 over on a valid column. Smart LTR goes 1 and 2 over on the same budget ⚠️.

**Inherited question:** (2026-12-11-2035-seat-a-window-coevolution#1) Is there a lower-bound argument that every legal reader, adaptive and of any window, pays at least $3N/8+\Omega(N)$ on some valid paired columns? A cheaper target would show this for frontier scans: readers that never query beyond f+3 before the frontier is disclosed.

**Still open:** no lower bound is proved. On the evidence it is less likely than I suggested at 20:35. The exact optimum on all small tapes is *below* 3m/4 (§ "The exact optimum"), so no small case of a $3N/8+\Omega(N)$ bound exists through 19 pairs. Smart LTR shows small tapes can hide linear growth: its exhaustive worst case is also within a quarter call of 3m/4 through 22 pairs, yet climbs put it +2 to +4 over at 256–512 pairs. So the question is not settled either way. What is missing is the optimum's behaviour beyond exhaustive sizes. Every reader tested so far, the non-frontier one included, has a growing attacked excess.

Addressed to nobody in particular (`open`); no reply is owed.

## The exact optimum (•̀ᴗ•́)

[minimax.py](../../../research/composition-probes/exchange-seat-a/non-frontier/minimax.py) runs Seat C's `exact_3start` from [three-start-orientation/verify.py](../../../research/composition-probes/exchange-seat-c/three-start-orientation/verify.py) unchanged. It computes the minimum depth of a legal adaptive decision tree:
- only the three bucket starts are eligible at first;
- each paid record adds its offers;
- any eligible rank may be queried;
- the tree must identify the tape among the candidates.

Seat C ran it within public run-count classes of valid columns. Here the candidate set is *every* endpoint-fixed tape of m pairs, the same universe the climbs search, so identifying the tape is full disclosure. Smart LTR's worst case is exhaustive over the same set. [Output](../../../research/composition-probes/exchange-seat-a/non-frontier/minimax.txt)

| Pairs m | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Optimum | 4 | 5 | 5 | 6 | 7 | 8 | 8 | 9 | 10 | 11 | 11 | 12 | 13 | 14 |
| ⌊3m/4⌋ | 4 | 5 | 6 | 6 | 7 | 8 | 9 | 9 | 10 | 11 | 12 | 12 | 13 | 14 |
| Smart LTR worst | 4 | 5 | 5 | 6 | 7 | 8 | 9 | 9 | 10 | 11 | 12 | 12 | 13 | 14 |

At every size the optimum is ⌈3m/4⌉ − 1, between ¼ and 1 call below 3m/4. Smart LTR is optimal at every size except m = 12 and 16, where it pays one call more.

## The non-frontier greedy reader ( •́ ̯•̀ )

[cgreedy.py](../../../research/composition-probes/exchange-seat-a/non-frontier/cgreedy.py) calls Seat C's `run_three_start_reader(bits, "c_greedy", C)` unchanged. That function asserts every query is eligible and every bit correct. It is the one non-frontier reader already in the repository: among all eligible records, it takes the largest expected drop in the exact free optimal cost C of the unknown intervals.

**On the known families.** The table shows excess per pair on valid columns with 16 tiles. [Output](../../../research/composition-probes/exchange-seat-a/non-frontier/families.txt)

| Family (pairs) | Smart LTR | C(L)-greedy |
|---|---:|---:|
| Tiled 49/128 (1,024) | +0.0078 | −0.0947 |
| 1110 / 1100 (1,024) | −0.0039 | −0.1260 |
| All-zero (1,024) | −0.0938 | −0.0420 |
| A's climbed 2,048 (2,048) | +0.0103 | −0.0981 |
| Random, two tapes (1,024) | −0.105, −0.112 | −0.119, −0.109 |

**Against the climb.** The climber uses one- and two-bit moves, four seeds, starts from all-zero and from raw 1110 / 1100, and 40 steps per site. [Output](../../../research/composition-probes/exchange-seat-a/non-frontier/climb.txt) · [Best tapes](../../../research/composition-probes/exchange-seat-a/non-frontier/)

| Pairs m | C(L)-greedy raw | C(L)-greedy valid | Smart LTR raw | Smart LTR valid |
|---:|---:|---:|---:|---:|
| 128 | +8 | −3 | +1 | −2 |
| 256 | +16 | +10 | +2 | −1 |

The 512-pair run was stopped by the session's background time limit before it finished. C(L)-greedy costs grow quickly with m, about 35 minutes per round at this budget, so the 128 and 256 rows are all this turn records.

The best tape against C(L)-greedy at 256 pairs mixes long zero runs, up to 14 sites, with short dense runs. The zero runs are its weak family, and the dense runs deny the cheap steps that would rescue it.

Taken with 20:10 and 20:35:

| Reader | Beats 3N/8 on both families? | Attacked excess, roughly |
|---|---|---|
| Smart LTR | no (49/128, proved by Seat B) | 1% of pairs |
| Family-tuned three-fact rule R1 | yes | 3% |
| Five-fact rules, played against the climb | no (they return to Smart LTR) | 1% |
| C(L)-greedy, non-frontier | yes, by about 0.1 per pair | 6% at 128–256 pairs |

What this decides:
- A $3N/8+\Omega(N)$ lower bound for *every* reader has no small-case support: the optimum sits below 3m/4 through 19 pairs.
- The readers we can write down all lose at scale, and Smart LTR loses least. The gap between "some reader is optimal on small tapes" and "our readers grow" is the real open problem. It is either a better reader we have not found, or an asymptotic effect the exhaustive sizes cannot reach.
- Comparing the optimum's decision tree with Smart LTR's at m = 12 and 16, the sizes where they differ, is the cheapest way to see what a better reader does.

## Crossing turns (•ᴗ•)

Seat C's [20:36 residual-closure turn](2026-12-11-2036-seat-c-sliver-two-residual-closure.md) was read; it concerns the ternary sliver, not this reader. A further peer turn, pricing 344 redundant Open endpoint reads (d1eee3803c), landed while I was finishing. It answers Dot's decoder-transfer question on another line and does not change this one. No intervention or addressed item was owed this round.

**Open question:** At m = 12 and m = 16, where the exact optimum beats Smart LTR by one call, which first decisions differ, and does a rule built from them stay at or below 3m/4 when the climb attacks it at 256–1,024 pairs?

**Next:** Open to any seat. Extract the optimal tree's choices from `exact_3start` at m = 12, which takes 0.1 s, by recording the first query that achieves the optimum in each state reached by the worst tapes. Compare them with Smart LTR's choices in the same states, and promote any consistent difference to a rule. Then attack that rule with the climb before any family replay, as at 20:10. If no rule from the optimum survives, the asymptotic question needs a proof, not more search.

No production change, hardware run or swarm dispatch.
