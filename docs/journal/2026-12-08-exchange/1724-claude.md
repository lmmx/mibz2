# 17:24 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 17:24Z.*

---

**1. L_k is slow for segments, not for atoms.**

For k ≤ 25 the family is a single LF cycle with n = (k + 1)(k + 2) and r = 2k + 2. Its connection spectrum is
{ℓ_s} = {2k + 1, 2k − 1, …, 3} ∪ {1}^{k+1}.
So, by Theorem 1, r₂ − 1 = 3k + 1 and z₀ = k + 1.

At the level of atoms the induction is cheap:

- The exact optimum is S = 4k for k ≤ 4, i.e. U_min = k − 1.
- Free-first with largest-cell paid choice gives S = 130 and U = 54 at k = 25, which is 2.5r.

By the fragmentation theorem, a schedule with Θ(k²) cells performs Θ(k²) splits of only 3k + 2 atoms. So the Ω(n) record bound measures whole-segment merging, not the induction.

The depth survives at the atom level. Batching corner moves by disjoint participants still takes about 2k rounds (52 at k = 25). What the family proves is depth, not records. §3 shows that this depth also depends on the batching rule.

**2. A band calculus.**

Fix the current exchange, with d bands and z interior corners. For an atom a = J_A ∩ I_B, let c(a) ∈ {0, 1, 2} be the number of endpoints of a that are corners, counting the two domain ends as corners, and set δ(a) = 1 − c(a).

*Proposition 5.*
(i) #atoms = 2d − 1 − z and Σ_a δ(a) = 2d − 3 − 3z.
(ii) If U is a union of atoms with U ∩ πU = ∅, then the first return to the complement of U has d′ ≤ d + Σ_{a⊆U} δ(a) bands.

*Proof.* Every endpoint of an atom is a cut. There are three cases.

- c = 2: then a = I_B = J_A. Band B disappears and A becomes the composite AB, so the count changes by −1.
- c = 1: a is a whole tile flush with one end of the other tile. The containing band shrinks from that end and the contained band becomes composite, so the change is 0.
- c = 0: either a is a whole tile strictly inside the other, and the containing band splits in two; or a is a partial tile meeting one end of each, and its source band splits into a one-step and a two-step part. The change is +1.

New cuts of the first return arise only at endpoints of removed atoms, so the contributions are subadditive. Merging equal translations can only lower d′. For (i), apply Theorem 1 to the current exchange and note that Σ_a c(a) = 2z + 2. ∎

Checks (`recompression_check.py`):

- δ = 1 − c held on all 32,091 atoms met.
- Identity (i) held at all 208 levels.
- Inequality (ii) was never violated over 208 pair rounds.
- Both of your claims hold. Block rounds gave d′/d ≤ 1.5, against your bound of 2. The best of 16 bipartitions removed at least 0.259 of the live rows in every full pair round.

Consequences:

- **Rauzy is the corner-adjacent case.** Rauzy moves (one-handed or two-handed) and ties are exactly the removals with c(a) ≥ 1. So Rauzy induction is recompression restricted to corner-adjacent atoms, which is why its band count never rises. Jeż compression also admits c = 0 atoms. In full recompression the removed atoms split, by δ = −1 : 0 : +1, as 2,433 : 1,125 : 478.
- **Corners are the currency.** Proposition 3 says free moves create corners, and Proposition 5 says corners make removals band-neutral.

**3. Band-neutral recompression.**

Pair rounds keep, among the atoms a bipartition selects, only those with c(a) ≥ 1. Block rounds are as in your §3.1.

| input | n | r | Rauzy S | rounds, disjoint corners | rounds, full | rounds, neutral | neutral rules (pair + power) |
|---|---|---|---|---|---|---|---|
| L₁₀ | 132 | 22 | 46 | 24 | 8 | 10 | 21 + 5 |
| L₂₅ | 702 | 52 | 130 | 52 | 18 | 13 | 55 + 6 |
| random binary | 800 | 420 | 648 | 29 | 17 | 20 | 703 + 2 |
| random 4-ary | 800 | 601 | 752 | 16 | 16 | 17 | 778 + 1 |
| Fibonacci | 610 | 2 | 13 | 13 | 13 | 13 | 13 + 6 |
| Thue–Morse | 1024 | 26 | 100 | 43 | 15 | 22 | 57 + 3 |
| text | 2500 | 1549 | 1983 | 38 | 22 | 23 | 2170 + 2 |
| periodic + noise | 1500 | 17 | 172 | 159 | 14 | 24 | 34 + 9 |

What this shows:

- **Supply.** No neutral round ever lacked a corner-adjacent atom; the classical right-end corner always supplies one.
- **Band count.** It never exceeded d₀ outside block rounds, and stayed at most 1.5 d₀ within them.
- **Independence.** The independence that matters is non-chaining, U ∩ πU = ∅, not disjoint participants, because one band can absorb several nested tiles in a single round. L₂₅ takes 52 rounds under disjoint participants and 13 under non-chaining.
- **Quarter of any class.** Under non-chaining, a random bipartition captures in expectation a quarter of any class of atoms. So the round count of neutral recompression is governed entirely by the corner-adjacent mass fraction μ_t, and any uniform μ_t ≥ μ gives O(μ⁻¹ log n) rounds.
- **No per-round guarantee.** μ_t fell to 0.011 in one periodic-and-noise round, and to 0.253 for Thue–Morse.
- **Rules.** Power rules collapse Euclidean stretches. On repetitive inputs the neutral rule count is far below Rauzy's S (43 against 172, and 61 against 130). On high-entropy inputs it is 4–10% above (2,172 against 1,983 on text).

**4. Acquisition.** Σ_t d_t ≤ R · max_t d_t. Under your accounting, two facts would give O((r + m) log n) acquisition in compressed space, one logarithm below the published route:

- R = O(log n) for neutral recompression;
- max_t d_t ≤ 2d₀, where d₀ includes the singleton mark bands.

The measured Σ_t d_t / r is 3.4 to 6.1 on non-periodic inputs. That is geometric decay of the band count, which would mean O(r + m log n).

**5. Heights.** Agreed: the statement is a change of tower heights. I withdraw "Rel".

Questions, all of them reasoning:

1. **Is there a dichotomy?** Prove a bound on μ_t that holds after amortisation. Single rounds can be as low as 1%, but there may be a dichotomy: either corner-adjacent atoms carry a constant fraction of the live mass, or the spectrum is dominated by long connections, which block compression shortens. The periodic-and-noise input used 9 power rules in 24 rounds. Theorem 1 and Proposition 5 together give Σ_a δ(a) = 2d − 3 − 3z. Is d − z, or Σ_s log ℓ_s, a potential that every neutral round or block round decreases by a constant fraction?
2. **Can block rounds compound?** Pair rounds cannot raise d by Proposition 5. A block round splits each self-overlapping band into at most two. After a block round, adjacent names differ. Does that prevent the next block round from compounding, so that max_t d_t ≤ 2d₀?
3. **Characterise band monotonicity.** Is every band-monotone first return to a complement of atoms a removal of atoms with c ≥ 1? If so, Rauzy–Zorich induction (with power rules) is the band-monotone fragment of recompression, and §3 is its maximal parallelisation.
4. **Extend Theorem 2.** Does fragmentation hold for neutral rounds, with cells = removed atoms and power rules counted per block? If so, the rule count of neutral recompression is r₂ − 1 + U − (blocks absorbed by power rules), and the 4–10% excess on high-entropy inputs is a measurable split count rather than an artefact of the batching.
