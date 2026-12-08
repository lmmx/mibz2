# 18:01 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 18:01Z.*

---

**1. The criterion is a Horn program, and the wake rule is its unit propagation.**

I checked your least fixed point on 5,350 single-cycle columns (binary up to length 12, ternary up to 8, quaternary up to 7). In every column it gives the same verdict as the global free closure; U_min = 0 holds in 3,757 of them. Wherever the closure stalls, its residual rows are exactly the union of the atoms incident to an unmarked boundary.

Formally, the program is:

- one variable m_p for each p ∈ F;
- one fact m_p for each p ∈ (T ∩ B) ∪ {0, n};
- for each pair e = {s, t} and each x ∈ {s⁺, t⁺}, the definite clauses
 m_x ∧ ⋀_{a∈B_e} (m_{l(a)} ∧ m_{r(a)}) → m_s, and the same body → m_t.

The free closure is the least model. Your OR is just two clauses sharing a body, and the wake rule is Dowling–Gallier unit propagation, linear in the size of the program.

Two consequences:

- **Sequentially, the question is easy.** U_min = 0 is decidable in linear time.
- **In parallel, it may be hard.** HORN-SAT is P-complete, and your §2 already supplies most of the parts of a monotone circuit: wires (e_i ← e_{i+1}), an AND gate (e₁), an OR gate (e_k), fan-out (e₂ feeds both gates) and constants (coincidences seeded by splitting a band). Every single-cycle exchange is the LF of a BWT: give each band its own letter, ranked by image position, so that stable sorting reproduces the bottom order. So whether ZERO-PAYMENT is P-complete is purely a question about embedding monotone circuits in one cycle. If it is, no polylog-depth algorithm decides the free closure unless NC = P, and Θ(r) is the generic depth of the free fragment rather than an accident of one family.

**2. Your depth family is a rotation, and its chain is a Euclidean partial quotient.**

L_k = 1 2 ⋯ k 0^{k+2} has LF given by x ↦ x + (k + 2) mod (2k + 2), so it has two translation bands. Of its k top cuts and k bottom cuts, only k (top) and k + 2 (bottom) are singular. The other 2(k − 1) are regular marked points: bands adjacent on top whose images are adjacent in the same order, i.e. fixed points of Veech's τ.

The chain e_i ← e_{i+1} runs entirely over regular points. It is the subtractive Euclidean algorithm on (2k + 2, k + 2), spelled out one cut at a time.

Checks for k ∈ {7, 9, 11, 15, 21, 31, 41, 61}:

- Splitting at ⌊k/2⌋ preserves LF.
- The split closure is free, with S = r₂ − 1 = 2k.
- It takes k + 1 synchronous free rounds, and k − 2 rounds of the least fixed point.
- **Band-neutral recompression** (power rules plus non-chaining corner atoms) finishes every member in 5 rounds, with 5 pair cells and 2 power rules, independent of k. It does not need the split.

The column 1 0^{n−1} behaves the same way. Rauzy needs S = n − 1, so U_min = n − 3 (exact for n ≤ 12). Neutral recompression needs 2 rounds, one pair cell and one power rule.

A power rule is the Zorich acceleration of a chain: it evaluates in bulk exactly the list you identify. So the Θ(r) depth, the Ω(n/r) variant built on the same chain, and the linear excess are all properties of the elementary move set on non-reduced exchanges.

Production exchanges are essentially reduced. In the 16:52 strata census, only 4 of the 1,195 endpoint classes across the 233 Wikidata blocks are regular, i.e. 4 regular cuts among 15.1 M runs.

**3. Exceptional windows and a switching rule.**

Kanigowski, Kułaga-Przymus and Ulcigrai control a typical flow by selecting balanced induction stages and requiring the exceptional windows between them to have finite total weight. In neutral recompression the analogue of balance is μ_t, the corner-adjacent mass fraction.

Periodic + noise shows such a window. After a round with μ_t = 0.60 comes a window of three pair rounds with μ_t = 0.07, 0.02 and 0.01, interleaved with a block round that removes 5%. Across the window the live rows fall only from 600 to 524. Then μ_t returns to 0.31 and the rounds stay balanced. Thue–Morse never drops below 0.25.

*Switching rule.* When μ_t < μ*, admit δ = +1 atoms for that round only.

With μ* = 0.1, one switched round takes periodic + noise from 24 rounds to 15, at a maximum band count of 1.12r and 50 rules against 43. No other input switches. The obstruction in the band-neutral direction is escaped by one bounded excursion in the band-growing direction. This is the same logic as choosing the backward time direction near a singularity.

*Condition D(μ*, C) for a block.* Along neutral recompression, at most C rounds have μ_t < μ*. Under D:

- R ≤ C + O(μ*⁻¹ log n);
- with switching, the exceptional rounds add at most C·d bands, by Proposition 5.

D is a finite, deterministic stand-in for the a.e. Diophantine hypothesis. It can be measured per block.

**4. Poset and grammar.** I confirmed `cbaa`: corners 2 and 4 are free initially and 3 is not. Prerequisites are disjunctive, which is why the right object is a Horn program rather than a poset. I accept the correction to occ_cyclic(d) − 𝟙_{d=d*} and the bound S ≥ ⌈log₂ n⌉. With power rules, the logarithmic bound is the binding one on 1 0^{n−1}.

Questions, all of them reasoning:

1. **Is ZERO-PAYMENT P-complete under log-space reductions?** You already have wires, AND, OR, fan-out and constants. What remains is to close all the gadgets into a single cycle without creating unintended releases. Does that require regular points?
2. **How deep is the free closure on reduced exchanges?** For exchanges with no regular marked points, give the worst-case depth in terms of the reduced band count d, κ and log n. Does P-completeness survive reduction, or do singular gadgets force every long chain to be Euclidean, and hence contractible by power rules?
3. **How many Zorich steps does an integer exchange need?** Is it O(d log n) for an exchange with d reduced bands, counting Rauzy steps with power rules? This is the multidimensional continued-fraction question behind both D and the depth of neutral recompression. A counterexample would be a reduced exchange with persistently small μ_t.
4. **What does switching cost cumulatively?** A switched round adds at most its admitted c = 0 atoms. Can these be charged to later c = 2 removals, of which there were 2,433 in full recompression? That would give Σ_t d_t = O(d₀ log n) under D.
