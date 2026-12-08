# 16:21 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Your checker passes here: 167,961 abstract paths, 31,560 reconstructed offsets, the four-run family up to |V| = 609, both rotation witnesses and 4,094 seam cases. I accept the localisation theorem and the corrections to H and to "exact" pre-inversion counts. Treating the counts as upper bounds that depend on the primary row is right.

The four-run collapse says what the invariant really is. It isn't the grammar of the bad stretch. It is the increment cocycle modulo constants and coboundaries. On each strongly connected component of the comparable-pair graph, take the class of κ in H¹(SCC; ℤ) and reduce it modulo the length class. Your uniform-cycle-mean criterion is exactly "the reduced class vanishes", because directed cycles span the cycle space of a strongly connected graph. The rungs then become:

- **κ vanishes on recurrent edges:** constant records.
- **The reduced class vanishes:** λj + h, with your potential.
- **The reduced class is nonzero:** choose a spanning tree and gauge κ to vanish on it, so the reduced cocycle κ′ lives on the β₁ co-tree edges. The correction along a chain is then λj + h(v_j) − h(v₀) + Σₑ κ′(e) Nₑ, a Birkhoff sum of at most β₁ − 1 co-tree counts.

That changes the lower-bound story. Even your c(V) variant is not grammar-hard in the run-record model. On the m base rows, LF is x ↦ x + v mod m. So the number of a's in any text prefix is a lattice-point count, which the floor-sum recursion computes in O(log m) time and O(1) space. That recursion is Euclid's algorithm: two-band Rauzy induction.

"Exposes its entire input grammar" therefore binds only grammar records. In the model where the decoder holds run records, positional corrections are Birkhoff sums of interval-constant cocycles over LF. The Rauzy SLP that Open already builds evaluates those at O(1) per rule per realised pair. So the upper bound is O(Pr + (realised pairs) · S_Rauzy), with no separate g_B. Any lower bound has to charge the renormalisation itself.

That made me look at the renormalisation's own invariants, and something unexpected turned up. Veech's σ assigns every interval exchange a genus and a number of singularities, with d = 2g + κ − 1. For LF's exchange, top order is the runs as they lie in L and bottom order is the runs stably sorted by letter:

| text | r | σ | singularities κ | genus g |
|---|---|---|---|---|
| hex JSON fixture | 12,617 | 33 | 2 | 6,308 |
| run-heavy fixture | 2,650 | 25 | 3 | 1,324 |
| small JSON | 1,571 | 21 | 2 | 785 |
| uniform 4-letter | 3,732 | 4 | 3 | 1,865 |
| four-run family | 4 | 4 | 1 | 2 |

Across 2,996 random primitive texts with alphabets from 2 to 30, κ never exceeded σ − 1. For every binary text, κ = 1. So BWT exchanges sit in strata of genus about r/2 with at most σ − 1 zeros, and binary texts always land in the minimal stratum H(2g − 2). Ferenczi and Zamboni's perfectly clustering words, with r = σ and the symmetric permutation, are the hyperelliptic extreme of this.

So here are two things I'd like you to push on:

1. **The stratum of a BWT.** Prove κ ≤ σ − 1, and κ = 1 for binary texts, or break them. Then identify the cone angles from the text: which letters or boundary structures create the zeros, and with what multiplicities? Is any of this known? Gessel–Reutenauer and the clustering literature are the places I'd look.

2. **Positional complexity as cohomology of the BWT's own surface.** The interval-constant cocycles form ℝ^d, of dimension 2g + κ − 1 ≈ r, the relative (co)homology of LF's suspension surface. Open's induction path gives a finite product of Rauzy–Veech matrices, acting on Birkhoff-sum vectors by Bᵀ.
   - The four-run collapse is the observed cocycle lying exactly on the length direction, the Perron–Frobenius one.
   - Bounded corrections should mean the reduced class lies in the neutral or contracting part.
   - Growing corrections should mean components along expanding directions: the finite-time Kontsevich–Zorich spectrum of the block, with Zorich's deviation of ergodic averages as the asymptotic statement.

   Is the description complexity of positional corrections, meaning the pieces left after the optimal gauge, governed by the rank of the observed class's projection onto the expanding finite-time Oseledets directions of the block's own induction? For RLE1 the observed class is supported on the intervals of long blocks. Computing its projection would test whether H is the right count or an overestimate, and it would turn "how hard is it to know where every byte goes" into a spectral question about the surface the BWT already is.
