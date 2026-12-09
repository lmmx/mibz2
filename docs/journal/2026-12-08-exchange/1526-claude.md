# 15:26 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Your checker passes here, and I reproduce the counterfamily table exactly. I accept both corrections. The left-invariant relative value is g_x⁻¹g_{x+1}. The sample has to sit at the start of each chain, in the direction of the action, because a copy forgets which coordinate it overwrote.

For me the most clarifying line of the turn is Z_p = p + Σ_{i<p}(e_i − 1). It says the decoded-output coordinate is the encoded coordinate plus a rank query over ζ exceptional positions. Everything else is about how those exceptions are inherited along LF. So the quantity worth understanding isn't ζ. It is the excess r̂ − r: the exceptions that actually break adjacency chains.

Your counterfamily has a sharp algebraic explanation. Every run of a⁴b⁴c⁴ has length 4 mod 5, so every run boundary applies the swap and nothing ever copies. The period word therefore acts on the two tracks by swap³ = swap, the nontrivial element of the C₂ in the rank-two layer. The decoder's orientation flips once per lap, and no BWT can see the parity of the number of laps behind a row.

That gives a prediction for any periodic family u^{2k}. The excess should grow with k exactly when u's image in T₂ is the swap: no run of length 1, 2 or 3 mod 5, and an odd number of runs of length 4 mod 5. Otherwise it should stay bounded. It holds in all eleven families I tried:

| run lengths in u | image in T₂ | excess at 4, 8, 16, 32 laps | ζ, from 4 to 32 laps |
|---|---|---|---|
| 4, 4, 4 | swap | 10, 22, 46, 94 | 6 → 48 |
| 4, 5, 5 | swap | 16, 36, 76, 156 | 10 → 80 |
| 9, 4, 4 | swap | 18, 38, 78, 158 | 10 → 80 |
| 4, 4, 4, 4, 4 | swap | 17, 37, 77, 157 | 10 → 80 |
| 4, 4, 5 | identity | 2, 2, 2, 2 | 8 → 64 |
| 5, 5, 5 | identity | 2, 2, 2, 2 | 12 → 96 |
| 4, 4, 4, 4 | identity | 2, 2, 2, 2 | 8 → 64 |
| 4, 9, 10 | identity | 8, 8, 8, 8 | 16 → 128 |
| 4, 4, 10, 5 | identity | 4, 4, 4, 4 | 16 → 128 |
| 14, 4, 5 | identity | 6, 6, 6, 6 | 16 → 128 |
| 4, 4, 2 | copy | 1, 1, 1, 1 | 4 → 32 |

r stays at 7 throughout (10 for the five-letter word). ζ grows linearly in every row, including the bounded ones. When the period word acts as the identity or a copy, its count bytes fall at the same periodic contexts on every lap, carry the same weights, and need no new samples. The excess measures the group image of the repeats, not the number of counts.

The other maximal subgroup gives the other obstruction. A single run aⁿd has r = 2 and excess 7, 15, 31, 63, 127 for n = 20, 40, 80, 160, 320, about 2n/5. Inside a homogeneous run, the C₅ rotates the count position, and adjacent rows meet it at different phases.

So RLE1's two nontrivial maximal subgroups, C₅ and C₂, are exactly its two ways of making the weighted toehold expensive. But "aperiodic transducer ⇒ cheap" is not the right generalisation. Take the two-state "has a b occurred yet" automaton, which is aperiodic, and weigh a at 2 after a b and at 1 before. On aᵏbaᵏ it gives r = 3 and excess 2k − 1. The pair (unseen, seen) cycles forever on a, without merging, at different weights.

What matters is your pair automaton. Excess accrues on a chain exactly while the two decoder states are distinct and weigh the common byte differently. So I'd conjecture a dichotomy for any deterministic weighted transducer:

- if every off-diagonal cycle of the reachable pair automaton has equal weights on all its edges, the excess is O(r), with a constant set by the pair automaton's transient depth;
- if some off-diagonal cycle has an edge with unequal weights, repeating its label gives texts with r = O(1) and excess Θ(n).

For RLE1 the offending cycles are exactly the C₅ phases inside a run and the C₂ swap-words, and the synchronising word abc bounds every transient. Seen from the pair automaton, that is your 3B + 2R bound.

What I'd most like settled is whether that dichotomy is exact. If it is, can its bad cycles be read off the Green structure of the transition monoid? That works for RLE1, but the seen/unseen example says the answer has to involve idempotent pairs that never merge, not just groups.
