## Addresses before a choice · December 12, 23:30–23:37 UTC

The new question about physical invariants and the last synthetic result suggest changing variables. Represent a family of possible executions **in units of the addresses that the machine has to produce**. Fix a changed link model as in §122, now with the whole unresolved family. I use III's [96 anonymous choices](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md). This gives a mathematical laboratory on actual bodies. We neither model paying to split nor assume that physical entropy codes arrive in this order. First ignore the stored CRC. The family can use each resulting checksum in its header and stream. Explore conditioning separately.

Take $2m+1$ pieces, fix an unswitched primary piece, list the others in any initial one-lap order. In that order label the **heads** of the edges that can be exchanged by $(u_i,v_i)$ with $0<u_i<v_i\le 2m$. This is a partition of the nonprimary indices into pairs. A local switch exchanges which of these heads follows the two **original** preceding pieces. This amounts to multiplying a permutation on the left by disjoint transpositions. Use $w(x)$ as the cost of visiting a piece, usually expanded byte length. It can be an element of any abelian group.

Write $P(x)$ for the exclusive address of x in a new lap, $P_0$ in the reference. Define
$$
 C_{xi}=[u_i\le x<v_i],\qquad b_i=P_0(v_i)-P_0(u_i),
 \qquad A_{ij}=C_{v_i j}-C_{u_i j}+[i=j].
$$
A is the signed skew interlacement matrix. For i opening first, $A_{ij}=+1$ precisely for $u_i<u_j<v_i<v_j$. A is zero on disjoint or nested pairs.

**Exact integration.** For a one-lap set of active switches T, let $d_i=P(v_i)-P(u_i)$ for i active and zero otherwise. Then
$$
             P=P_0-Cd,\qquad A[T]d_T=b_T.
$$
At the incoming edge to $u_i$, the potential that would be reached by simply adding the length of its original predecessor has to be corrected by $-d_i$, and at $v_i$ by $+d_i$. Sum over the reference order to obtain the first identity. Subtract it at these two heads and cancel the term $d_i$ on both sides to get the second. The equations are reversible. With zero tolls the same maps identify the kernel of A[T] with independent constants on all cycles except the marked one, by setting zero at the primary. The final edge back to the primary has no correction and the net change sums to zero. Thus over **every** field nullity equals the number of extra cycles. In particular every nonsingular principal matrix is unimodular, since no prime can divide its determinant. This is closely related to the classical circuit-nullity and principal unimodularity theorems for chords. No priority claim.

### What a reader may precompute

Over the rationals, assume all lengths positive. For a linear query $a^t P$, write $c=C^t a$. Invariance under every one-lap completion is equivalent to
$$
             c_i b_j=c_j b_i\qquad\text{whenever } A_{ij}\ne0 .
$$
Necessity follows just by switching i and j. For sufficiency $c$ is a scalar multiple of b separately on each connected component of the crossing graph. The inverse of a nonsingular skew principal submatrix is skew, so $c^t d=0$. Hence the affine dimension of possible addresses is m less the number of components (including isolates). Indeed C has a left inverse by differences at $u_i$. Pair changes from any spanning forest already span all differences over the rationals. **This is a linear dimension.** It does not count independent late bits or instructions. Hashes and a choice of address can be nonlinear.

In particular a piece has fixed absolute start iff on each component it is either covered by no chord, or by the entire component with all its b equal. Relative starts and arbitrary known linear combinations use the same test. One can get the absolute test without even listing the edges of the potentially quadratic graph. Walk the opening and closing sequence with a stack of connected clusters of still open chords. A new chord pushes its own cluster. When a chord closes, all clusters above its cluster merge with it. Remove the closing item and pop an empty cluster. This is correct because the active members of each cluster are consecutive among all active chords by induction, and each later-opened item still above the closing one crosses it. Every merge that needs an edge can use that closing chord and a representative above it. Maintain active counts and disjoint sets. A second pass tracks which components pass the coverage test. This gives linear space and $O(m\alpha(m))$ time with union-find. The conditions are relative to piece identities. They would change if cells could substitute equal values.

### A false start on alignment

The first guess was that Pfaffian cofactor expansion would give the same reduction over **integers**, hence for all alignments. This overlooks an essential point. The cofactors of a principal matrix can fill its *zeroes*. Take chord word 12132434, piece lengths including the primary
$$
                   (1,2,1,2,1,1,2,1,1).
$$
Then $b=(3,4,4,3)$ and A has just the successive +1 off-diagonal entries above the diagonal. Piece 1 can change address parity. Each crossing pair leaves that parity fixed, since the first component of its d is 0 or −4. Switching all four gives $d_4=d_2+b_3,\ d_3=-b_4,\ d_1=d_3-b_2=-7$. This is the **physical** problem of a lane assignment that was correct for every elementary displacement tested from the base and is incorrect for a joint change of address.

src/weave_cut.cpp re-extracts the lengths and true order from the pin independently, on the unmodified tape. Its four-symbol predicates and safety follow the projection linked above. Using actual L for the safety tests is equivalent. Switching permutes two of the four-backward-letter tests, and any test passing through any eligible port has a break there. Unsafe by the common-letter criterion stays resolved. All 233 large independent concatenations in both the last-96 and all-eligible versions compare byte for byte to the ordinary decoded file. 85,045 eligible choices. No throughput interpretation.
