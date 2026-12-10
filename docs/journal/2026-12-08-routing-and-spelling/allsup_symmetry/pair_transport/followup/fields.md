# Repairing pair transport in the rank metric

## Result

John Allsup's Proposition 6.2.2, printed p. 80 of *On groups and initial segments in nonstandard models of Peano Arithmetic* (2007), uses the codimension of a pointwise fixed space as a linear measure of exceptional behavior. For a finite matrix H this codimension is rank(H − I). The result below applies that idea to the BWT pair experiment. It is a separate finite derivation. The cyclic rank in his Definition 6.3.6 measures a different property. No subgroup classification, splitting hypothesis or claim of novelty is needed.

Write P for the forward FL permutation matrix with P eᵢ = eₚ₍ᵢ₎. Let T be the permutation matrix of a matching of adjacent rows, fixing unpaired rows. Assume that S = P T P⁻¹ is also an adjacent matching. This holds for the site-internal swaps of the pair experiment because P translates each site. Remove common edges from the two matchings. Their symmetric difference is a disjoint union of nontrivial alternating paths and isolated vertices.

Let b count vertices on nontrivial paths, o count odd-vertex paths, and e count even-vertex paths. Put r = (b − o − e)/2. The number e is even. Every nontrivial path of v vertices has v−1 distinct edges. Since S and T have equal numbers of edges, each contributes exactly r edges outside the common matching. Every even path has one extra S-edge or one extra T-edge, with equal numbers of the two kinds.

**Theorem.** Among all linear maps G commuting with T, the minimum of rank(P − G) is

- r if the field has characteristic different from two
- r + e/2 if it has characteristic two.

Both minima have invertible witnesses. Allowing singular maps cannot lower them. The minimum over permutation matrices in any characteristic is r + e/2. This is also the minimum number of transpositions required for the repair. The minimum number of *moved coordinates* is instead r + e/2 + o + e, as follows from the alternating-path Hamming argument in the pair experiment.

## Proof

Put H = G P⁻¹. The constraint becomes H S = T H and the target rank becomes rank(H − I). On each nontrivial path, ST is a single cycle. Follow one parity of vertices in steps of two until an end reverses the direction, then traverse the other parity. ST fixes the complement. The fixed vectors of a permutation matrix are precisely the vectors constant on each cycle, over any field. Thus

    rank(PT − TP) = rank(S − T) = rank(ST − I) = b − o − e = 2r.

Since PT − TP = (P − G)T − T(P − G), every feasible repair has rank at least r.

### A sparse witness when two is invertible

On a path with 2k+1 vertices numbered from zero, rotate the even vertices by one slot cyclically, forward if the first edge belongs to S and backward otherwise. Keep the odd vertices fixed. This carries S onto T on that path and costs rank k.

Match each S-heavy path A of length 2k vertices to a T-heavy path B of length 2l vertices. Rotate the even vertices forward on A and backward on B as before. These rotations cost rank (k−1)+(l−1). All pairs now line up except an extra pair ab on A and a missing pair cd on B. In zero-based indices, a=A[0], b=A[2k−1], c=B[2l−2] and d=B[2l−1].

Take z = eₐ − eᵦ − e𝒸 + e𝒹 and apply the matrix

    R = I − z zᵀ / 2.

Because zᵀz = 4, R is an involution, RᵀR = I and rank(R − I) = 1. It preserves both pair sums and exchanges the two pair differences. It carries the extra swap ab onto cd. The total rank cost on this pair of paths is at most k+l−1 by rank subadditivity for the distance of a product from I. Summing gives r, attaining the universal lower bound. All operations are valid over the rationals and over every odd finite field, including the prime field of order 257.

### Lower bound in characteristic two

Use an oriented incidence vector eᵢ − eⱼ for each edge. Let W contain the columns for common edges, U for S-only edges and V for T-only edges. Then A=[W,U] and B=[W,V] satisfy

    S = I − A Aᵀ         T = I − B Bᵀ.

All columns of [W,U,V] are independent. Their underlying graph is a forest, so repeatedly looking at a leaf coordinate forces each coefficient in a linear relation to be zero. From H A Aᵀ = B Bᵀ H and full column rank of A and B there exists a matrix C satisfying

    H A = B C             Bᵀ H = C Aᵀ.

Indeed, a right inverse of Aᵀ shows that the columns of H A lie in the image of B. Substitute H A = B C and cancel B on the left. This does not require H to be invertible.

Write M = H − I. Then Vᵀ M has rank r, since its rows are combinations of rows of Aᵀ minus the corresponding independent rows of Vᵀ. Similarly the r columns of M U are independent because U is independent of B. In characteristic two Vᵀ B = 0 since matching edges are disjoint and each edge has squared norm two. Consequently

    Vᵀ M U = −Vᵀ U.

Each path supplies the matrix of contacts between its alternating S and T edges. An odd path gives a square bidiagonal block of full rank. An even path gives a rectangular bidiagonal block of full smaller dimension. This follows directly by deleting the extra outer row or column to leave a triangular matrix with nonzero diagonal. Globally rank(VᵀU) = r − e/2. Thus at least e/2 dimensions of the image of M U lie in the kernel of Vᵀ. Since Vᵀ maps the full image of M onto r dimensions, rank(M) is at least r + e/2.

### A permutation witness

Replace each four-coordinate reflection in the previous construction by swaps (a c)(b d). These carry the same extra pair to the missing pair and cost rank two instead of one. This attains the characteristic-two lower bound. The rank of a permutation minus I is its size minus its cycle count over every field. Thus this bound also applies to all permutation witnesses in all characteristics. The transposition-distance statement follows because every transposition changes cycle count by one, while a cycle of length m factors into m−1 transpositions.

The Hamming witness in fields.cpp uses the same permutation. The even-vertex paths receive their opposite extra pairs in the order encountered. Every pair of those paths produces two nontrivial cycles. Each odd path produces one. This gives the check that the permutation rank equals the number of moved rows minus the number of nontrivial paths.

## Why the field matters for inversion

The characteristic-two result covers XOR arithmetic, including the field of order 256. In the field of order 257 every input byte still embeds exactly and 1/2 equals 129. The reflection can then save one rank unit per pair of even paths. For the simplest example S swaps rows 0 and 1 while T swaps rows 2 and 3. Two row swaps suffice in the permutation setting and rank two is necessary in characteristic two. The single reflection above works in odd characteristic and costs rank one.

The output can be expressed exactly in either field. Put the first-column byte labels in a column vector F, and use a formal variable x with xⁿ = 0. Then f = (I − x Pᵀ)⁻¹ F has the required n output bytes as the coefficients of its marked coordinate. Factor P − G = U₀ V₀ᵀ with k columns, using the appropriate optimal rank k. For Q = (I − x Gᵀ)⁻¹, put y = U₀ᵀf. Direct substitution gives

    (I − x U₀ᵀ Q V₀) y = U₀ᵀ Q F
    f = Q F + x Q V₀ y.

These are k feedback series. Their solve, the action of Q and the cost of transporting labels have to be priced. The odd-field G may mix coordinates. Its action on pair differences is a signed permutation because the rotations align pairs and the reflection exchanges pair differences. On sums and singletons the mixing remains. Neither the rank count nor this formal identity gives a smaller number of literal pointer visits by itself.

## Reproduction

Compile the standalone verifier and supply the same [six raw BWT columns](https://github.com/lmmx/mibz2/tree/data/admitted-bwt/admitted-bwt) used in the pair experiment. Its strip refinement and wide phase policy match pairs.cpp. No primary index enters these pre-mark counts.

```sh
g++ -O3 -std=c++17 -Wall -Wextra -pedantic fields.cpp -o fields
./fields --self-test
./fields block-*.L > fields.csv
```

The small test checks all 24,224 ordered pairs of equal-cardinality adjacent matchings on lengths 1 through 12. Each materializes the odd-field witness and checks its rank over the field of order 257. It also enumerates every possible H, including singular maps, through length four over the field of order two and through length three over the field of order three. The large test checks the sparse witness locally and counts its rank via the matching bounds.

| Depth | Hamming support | Rank in characteristic two | Rank with two invertible |
|---|---:|---:|---:|
| 1 | 372,738 | 254,040 | 197,063 |
| 2 | 251,806 | 167,084 | 126,405 |
| 3 | 190,501 | 115,999 | 80,245 |
| 7 | 133,680 | 76,064 | 48,043 |

These totals pool six selected blocks containing 5,399,692 rows. The CSV gives the individual path and repair counts. This is a structural experiment without a decoder timing claim.
