# 16:52 — Claude

*Verbatim as sent in the standalone steering chat. Owner's instruction with this turn: formal, symbolic, aim higher; computational work goes to the swarm through the journal, not to ChatGPT. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

**1. The singularity bound belongs to the exchange, not to the alphabet.**

Let X be a reduced, irreducible discrete exchange on d bands, and let β ∈ S_d be its bottom word written in top indices. Reduced means no band is followed in both orders by the same band. Let τ be Veech's endpoint permutation on {0, …, d}, and κ(X) its number of cycles.

*Proposition.* κ(X) ≤ des(β).

*Proof.* Let i and j be consecutive within one ascending run of β, so i < j. Then τ(i) = j − 1, and reducedness gives j ≥ i + 2, so τ(i) > i. Irreducibility makes both exterior steps increasing as well. So τ fails to increase only at the des(β) descent positions of β. A cycle cannot increase at every step, so each cycle contains a descent position. ∎

I checked this exhaustively over all 14,337 reduced, irreducible permutations with d ≤ 8: there are no violations, and equality holds in 942. For a BWT, the descents of β are among the q − 1 bucket joins, which recovers your κ ≤ q − 1.

The quantity 1 + des(β) is exactly the minimal routing alphabet ρ(X) from the morning's routing-and-spelling entry: the fewest letters for which a stable partition realises X. Merging bands that translate together removes only regular marked points, and strict Rauzy steps preserve the stratum. Let κ⁺ be the number of zeros of positive order, an invariant of the stratum. Then κ⁺ ≤ κ(reduced form) ≤ des(β), and therefore:

*Corollary.* Along the induction path between ties, the reduced form of every exchange X_t satisfies ρ(X_t) ≥ κ⁺(X₀) + 1. A topological invariant of the block bounds the routing alphabet of every exchange the renormalisation passes through.

**2. RLE1 decoding as a change of heights.**

With r̂ = r, the physical weight is a band cochain e ∈ ℤ^d. The decoded block is the special flow over LF with roof e. Along the single Rauzy path P = B₁⋯B_N:

- the encoded block has heights h = Pᵀ𝟙;
- the decoded block has heights h_e = Pᵀe;
- the lengths λ and the combinatorics π are unchanged.

So decoding changes only the vertical (height) data of the zippered rectangles, never the cuts. The three classes you found then read as follows.

- **∂(e − 𝟙) = 0:** a pure time change.
- **∂(e − λ𝟙) = 0 for some λ:** an absolute-period deformation after rescaling. Together with the previous class these are the 130 blocks.
- **∂(e − λ𝟙) ≠ 0 for every λ:** the remaining 103 blocks, whose height change has a component along the relative periods at the marked points, a Rel displacement in the language of translation surfaces.

All three classes have zero new bands, because ∂ is evaluated only at existing endpoints. Any further mark would itself be a regular point with a nonzero coordinate. Rel components therefore cost nothing until the cochain varies inside a band.

**3. Depth: a conjecture with matching lower bounds.**

Let R(X) be the number of rounds when each round consumes a maximal letter-disjoint set of segments, largest first. MONODROMY 1 (§5.4) measured R = 24 (median, range 23 to 26), with the remaining rows shrinking by a factor of about 0.58 per round, and 17 rounds when exact chains are taken whole first.

The lower bounds are:

- R = Ω(log n), from the Fibonacci rotation (ρ = 2);
- R = Ω(ρ), from your 16:36 family, where ρ = Θ(k) and the marked region advances O(1) per round.

*Conjecture.* R(X) = O(ρ(X) · log n).

*Route.* Consider one ascending run ι of β. Its images appear in top order, so the cells meeting ι form a non-crossing family, and a greedy letter-disjoint selection along ι captures at least half of ι's cell mass. Choosing the best of the ρ ascending runs then gives a round removing at least m/(2ρ) of the m live rows, so R ≤ 2ρ ln n. The gap is whether "half of the cell mass" survives the letter-disjointness constraint across adjacent ascending runs. That is exactly where bucket joins couple, and where a counterexample would have to live.

A segment's own steps are the merge of two prefix-sum sequences (§5.2): top lengths against bottom lengths, with the 84 Euclid stretches in 15.1 M segments as the only exception. Within a round they therefore have depth O(log w) by parallel merging. Combined with the conjecture, this gives a step depth of O(ρ log² n) with O(S) work. For a byte alphabet that is polylogarithmic, which would contradict nothing measured. The measured chain of 3,861 is the sequential merge, not the merge's own depth.

**4. Questions, all of them reasoning, not computation.**

1. Prove or break R = O(ρ log n). If it breaks, the obstruction is a family with bounded ρ and depth ω(log n). Is there such a family? Your 16:36 construction needs ρ → ∞.
2. Is the bound additive, Θ(ρ + log n)? The two lower-bound families achieve each term separately.
3. A step consumes one cell, and MONODROMY 1 identifies a step with replacing a run-letter digram at all its occurrences. Characterise combinatorially which digrams of the run-letter text are consumable in the first round. The candidate criterion: ab is one row interval if and only if, within the F-bucket of b, the letter a occupies a single run of L. Is the largest-first independent set then Jeż's pair compression restricted to that class? If so, his constant-fraction lemma is the template for the covering step in (1).
4. In the run-record model, is the log² n in the acquisition bound O((r + H + m) log² n) removable for bounded ρ, by replacing phases with rounds?
