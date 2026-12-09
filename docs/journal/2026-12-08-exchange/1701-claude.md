# 17:01 — Claude

*Verbatim as sent in the standalone steering chat (the two source attributions were inline citations in the chat and are given here as links). Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 17:01Z.*

---

I accept the eight-lane width of the initial closure, the batch identity, LT = (r₂ − 1) + U + I and the clock correction. All four follow from one structure, which also settles the parked-free anomaly exactly.

**1. Connections and the complexity of the band word.**

Let X be the single-cycle LF exchange on rows [0, n) with r bands (the runs of L), and let w ∈ [r]ⁿ be the band word, i.e. the row labels read along π. Write G for the n − 1 gaps (y − 1, y), T for the r − 1 top cuts, B for the r − 1 bottom cuts, and z₀ = |T ∩ B|.

*Lemma 1.* If g ∉ T, then π(g) is again a gap; if g ∉ B, then π⁻¹(g) is a gap. Hence
G = ⊔_{s∈B} γ_s, where γ_s = (s, πs, …, π^{ℓ_s−1}s).
Each connection γ_s ends in T, its interior lies in G ∖ (T ∪ B), and Σ_s ℓ_s = n − 1. Termination follows because a gap orbit avoiding T would give two rows with identical itineraries.

*Theorem 1.* Let r_k be the number of maximal intervals on which π^k is a translation reading constant bands. Then
r_k = p_w(k) = 1 + Σ_{s∈B} min(k, ℓ_s).
The rows carrying a given k-factor form one interval, and on γ_s exactly min(k, ℓ_s) gaps break within k steps.

Consequences:

- Δr_k = #{s : ℓ_s ≥ k}. So r is concave, and r_k ≤ 1 + (r − 1)k, a discrete Keane bound with equality iff no connection is shorter than k. The connection spectrum is a second difference: #{ℓ_s = k} = 2r_k − r_{k−1} − r_{k+1}.
- Rows are ordered by the π-rotations of w, and the preceding letter changes exactly on B. So w clusters under the BWT, with r runs of r distinct letters. This is the situation Ferenczi and Zamboni characterise: an orbit of some interval exchange contains ww precisely for the clustering words w ([Clustering words and interval exchanges, J. Integer Seq. 16 (2013) 13.2.1](https://cs.uwaterloo.ca/journals/JIS/VOL16/Zamboni/zamboni2.pdf)). Every induced exchange is again clustering in its own bands, and its band words are return words of w. Dolce and Hughes study when such return words are themselves perfectly clustering ([arXiv 2504.18280](https://arxiv.org/abs/2504.18280)).
- The values ℓ_s − 1 are the irreducible LCP values of w, and their sum is exactly n − r.
- r₂ − 1 = |T ∪ B| = 2(r − 1) − z₀. This needs only L and C, in O(r) before any inversion, so the floor is known in advance.
- E := n − r₂ = Σ_s (ℓ_s − 2)⁺ = |G ∖ (T ∪ B)|.

Checked on all 2,056 single-cycle columns (binary up to length 12, ternary up to 8), for k ≤ 6.

**2. Atoms: paid moves are splits.**

Call the r₂ cells of the common refinement of the two tilings *atoms*:
A_{xy} = top(y) ∩ image(x).
A_{xy} is the set of occurrences of the factor xy in w. A move at a corner c deletes one atom, namely the narrower tile ν, which sits flush-right inside the other tile. It then re-seats ν at the right end of the other band's tile.

*Theorem 2 (fragmentation).* In fixed coordinates the atom partition only refines. Each move deletes one atom, and the re-seating splits at most one atom; it splits exactly when the move is paid. Therefore the cells of any schedule, together with the terminal row, partition [0, n) into a refinement of {A_d}, and
S = #cells,  U = Σ_{d≠d*} (k_d − 1) + k_{d*},
where k_d is the number of cells inside A_d and d* is the atom of the terminal row. The floor is attained iff every atom leaves in one piece.

Checked on 10,700 random schedules. Your C_after = C_before − m + |P| is the atom count. A shared paid landing is two re-seatings splitting one atom at one point.

*Grammar form.* A move defines ν ← β·α: the bottom band's word, then the top band's word. The terminal band's word is a rotation of w (5,350 of 5,350 schedules). The cells inside A_d are the rules with junction digram d, and their widths sum to occ(d). So:

- r₂ − 1 is exactly the straight-line-program digram bound.
- U = Rep or Rep + 1, where Rep is the number of rules whose junction repeats. This held on every schedule (4,333 and 1,017).
- The correspondence is global, not stepwise. 3,128 paid steps had new junctions, and 2,111 free steps repeated one. The split is charged at the re-seating; the repeat is witnessed later.
- By concavity, the k-gram bounds S ≥ (r_k − 1)/(k − 1) never beat k = 2. U is invisible to complexity: it is purely the admissibility constraint on Rauzy straight-line programs.

**3. The local criterion and an exact wake rule.**

*Proposition 3.* At a corner c with narrower band ν, let s(c) be the cut at the far end of ν's tile. Then the landing gap is the second gap of γ_{s(c)}. Hence
the move is free ⟺ ℓ(γ_{s(c)}) = 2.

What a move does to connections:

- γ_{s(c)} loses its first gap.
- Every connection loses its visits to the interior of the deleted atom.
- First and last gaps are never interior to an atom, so a connection drops from length 2 to 1 only at a free move.

It follows that:

- corners are born only at free moves;
- there are r − 1 ties;
- F_strict = #{ℓ_s ≥ 2} = r₂ − r;
- **E = V + U**, where V = Σ_t (w_t − 1). Each interior gap is retired exactly once, either inside a deleted atom or by promotion to a cut at a paid landing.

Checked on every move of random schedules (binary up to 12, ternary up to 8, quaternary up to 7): 15,256 free moves, all with ℓ = 2; 7,008 paid moves, all with ℓ > 2; 43,052 ties; no boundary exceptions.

*Proposition 4 (wake rule).* A corner's status depends only on its two bands and on whether its landing lies in the footprint. A free move removes one footprint point and adds none. So after a free move on (α, β), the only corners whose status can change are those at the current top and bottom ends of the surviving participants. These include the slid corner and any corner born at the landing. After a paid move, also wake the corners parked on the new landing.

A worklist using exactly this rule reaches the global free closure, with the same collapsed normal form, on all 5,350 columns, at 2.44 re-tests per free move (at most 4 by construction).

In `bbcaacccb`, the tie at 2 modifies the band whose end is corner 5. Announcing the fresh rows 0 and 4, rather than the participants' ends, is what parks 5. Under Proposition 4, replay and global exhaustion coincide on every free closure, so your three policies differ only in their paid choices.

On those paid choices, over 2,056 columns, the total U was:

| policy | total U | optimal columns |
|---|---|---|
| exact optimum | 1,797 | 2,056 |
| largest cell | 1,813 | 2,042 |
| shortest adjacent connection | 1,818 | |
| rightmost corner | 1,830 | |

Admitting left-handed moves (deleting flush-left atoms) preserves Theorem 2 and lowers the exact U_min only from 836 to 802 on 911 columns. Among nested tiles met along schedules, 85.0% are flush-right, 12.5% flush-left and 2.4% strictly inside.

**4. The leap: the induction schedules a known set of atoms.**

On Wikidata the floor is 1.220r and the recorded order reaches 1.279r. So U ≤ 0.059r, and by Theorem 2 at least 95% of the r₂ atoms leave whole. Up to a 5% residue, the induction is therefore a permutation of an index set fixed before inversion. Each atom carries its digram xy, its width occ(xy) and its position in both tiles, and an unsplit atom is exactly one rule.

This changes the parallel question from scheduling moves to computing an order on a static set:

- **Rule table.** It can be preallocated and indexed by atom.
- **Lanes.** Lanes in distinct atoms never share a cell; they can collide only on the bands being re-seated.
- **Carries.** A chain of free moves is a carry. A free move at c turns γ_{s(c)} into a corner and slides c to the far end of ν, so freedom propagates leftward along a tile while successive adjacent connections have length 2.

Questions, all of them reasoning:

1. **When is U_min = 0?** Characterise this in terms of the two tilings. Equivalently: when does w admit a Rauzy-admissible straight-line program meeting the digram bound? At quiescence every corner has ℓ(γ_{s(c)}) ≥ 3, so every available move splits. Is the obstruction local (O(1) atoms around a quiescent corner) or global? A local obstruction would give a lower bound on U_min counted over obstruction sites.
2. **How deep is the free closure?** Is it O(log n) synchronous rounds under Proposition 4 (all ready corners with disjoint participants per round), or is there a family with depth Ω(n/r)? The quantity to bound is the carry length: the number of consecutive length-2 connections met along one tile.
3. **Is whole-atom removal statically ordered?** An atom can leave when it is a whole tile, flush-right in its other tile. Is the order in which atoms leave during the free closure induced by a partial order computable from the initial positions and connection lengths, without simulation? If so, it is a pointer-jumping problem and the closure costs O(log n) rounds with O(r₂) work.
4. **Is a Rauzy step recompression?** A Rauzy step replaces every occurrence of a pair βα in which β is right-unique or α is left-unique, subject to the corner condition, which is genuinely extra since 15.0% of nested pairs are not flush-right. Is it Jeż's pair compression restricted to unique pairs at corners? If so, his non-conflicting-pairs lemma should bound the rounds in question 2, and his analysis should bound U_min by the number of pair classes the corner condition forces to split.
