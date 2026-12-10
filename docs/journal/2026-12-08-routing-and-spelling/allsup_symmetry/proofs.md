# Pair transport, corrections and residual routing

## What comes from the thesis

Page references use the printed pagination of J. D. Allsup, [*On groups and initial segments in nonstandard models of Peano Arithmetic*](https://etheses.bham.ac.uk/id/eprint/20/1/Allsup07PhD.pdf) (Birmingham, 2007).

* **Proposition 5.3.8, pp. 69–70.** In a nonstandard symmetric group factored as small-support elements times a set inducing the full symmetric action on a large subset, Allsup obtains a large subset with a subgroup acting fully there and with small support on the complement. We use just the step in the proof where an involution $t$ and a small-support factor $x$ give $\Gamma_0=\operatorname{supp}(x)\cup t(\operatorname{supp}(x))$. The involution makes the union invariant and closure of the size cut under addition keeps it small. The finite version below needs neither the factorization hypothesis nor any normal-subgroup conclusion.
* **Proposition 6.2.2, p. 80.** In the thesis setting, elements of $SL_n$ fixing pointwise a subspace of codimension in an additively closed initial segment form a normal subgroup. Conjugation transports fixed spaces. Intersection of two fixed spaces gives a subspace fixed by the product, hence subadditivity of fixed-space codimension. In finite dimensions the codimension of the full fixed space of $H$ is $\operatorname{rank}(I-H)$ by rank-nullity. We borrow this measure of support. The optimizer here can range over all linear maps. There is no determinant-one constraint.
* **Chapter 6 opening and §6.4, pp. 91–93.** We use preservation of a nondegenerate alternating form as the defining test for a symplectic map. Lemma 6.4.1 concerns reciprocal eigenvalues and their multiplicities. Conjecture 6.4.2 concerns normal subgroups of nonstandard projective symplectic groups. Neither result supplies a distance formula. The matching form, the rank bounds, the minimizing maps and the routing code below are finite arguments derived here.

## Closure and the interrupted pairs

Use column vectors, $Pe_i=e_{P(i)}$. On a block let $P=\Psi=\mathrm{LF}^{-1}$ and let $T$ be an involution pairing adjacent coordinates within translation strips of $P$. Each pair is sent to adjacent coordinates. Set $S=PTP^{-1}$. Draw the transpositions of $S$ and $T$ as two matchings. Delete common edges and isolated vertices. With adjacency in a **linear** order the remaining graph is a disjoint union of nontrivial alternating paths. The linear-order hypothesis matters. Cycles would need a separate calculation.

Let $b$ be the number of vertices in these paths, $c$ the number of paths and $e$ the number of paths with an even number of vertices. Write $B=\{i:PTi\ne TPi\}$. Then $P(B)$ is precisely the set of those $b$ vertices. Also $T(B)=B$. For any exception set $D$, its smallest $T$-invariant superset is $D\cup T(D)$, of size at most $2|D|$, since applying $T$ just swaps the two terms. This is the thesis step. It does not provide closure under $P$.

If $G$ is a permutation commuting with $T$ and $D=\{i:Pi\ne Gi\}$, agreement on both members of a $T$-orbit implies commutation there. Thus $B\subseteq D\cup T(D)$. The Hamming construction below changes only points in $B$, giving equality for that construction.

An interrupted pair is a two-point $T$-orbit whose two images fail to form a $T$-pair. Its image is one $S$-only edge, and conversely. The two matchings have the same total number of edges by conjugacy. Subtracting the shared edges leaves the same number $d$ of each colour, and the paths have $b-c$ edges. Therefore

$$
d=(b-c)/2
$$

**on every block**, before marking the primary. The number of interrupted singleton inputs is $b-2d=c$. Among even paths exactly half have one extra $S$-edge and half have one extra $T$-edge. Odd paths have equal colour counts. In particular $e$ is even.

For a single marked cycle, retain the primary if needed. For the pair-closed representation add its whole $T$-orbit if absent. If $u$ indicates an extra pair and $v$ an extra singleton, this gives $2(d+u)+v$ residual coordinates after absorbing other singletons and $d+u+v$ outer starts after retaining one per pair. These corrections are separate from $d$. A Hamming-based representation instead adds the primary to $D$ if absent. For a multicycle input counts over all coordinates need not equal visits on the marked cycle.

## Two optima from the same paths

For a candidate $G$ let $H=GP^{-1}$. Then $GT=TG$ iff $HS=TH$. Right multiplication by $P^{-1}$ gives $\operatorname{rank}(P-G)=\operatorname{rank}(I-H)$. For permutations the number of disagreements likewise equals the number of points moved by $H$.

**Hamming bound.** A path endpoint cannot be fixed by an intertwining permutation $H$ because its orbit sizes for $S$ and $T$ differ. Neighbouring interior vertices cannot both be fixed because their common edge occurs in exactly one matching. On a path of $k$ vertices this leaves at most $\lfloor(k-1)/2\rfloor$ fixed vertices. Thus the minimum number of disagreements is at least $\sum_C(\lfloor |C|/2\rfloor+1)$.

**Rank bound in every characteristic.** On a $k$-vertex path, $ST$ is a single $k$-cycle, going out by alternating vertices and back along the rest. Its fixed vectors are constant on the path over any field. Consequently $\operatorname{rank}(S-T)=b-c$. Putting $Y=I-H$ gives $S-T=YS-TY$, so $\operatorname{rank}Y\ge d$.

**Extra rank in characteristic two.** Restrict to the principal block on the path vertices. Both involutions preserve this subspace and its coordinate complement, so the principal block of $H$ still intertwines them, even if it is singular. A lower bound for that block holds for the full matrix. Now put $U=S-I$ and $V=T-I$. Write $A$ and $F$ for the matrices of edge columns $e_i+e_j$ of the respective matchings. In characteristic two,

$$
U=AA^\top,\qquad V=FF^\top,\qquad U^2=V^2=0.
$$

The columns of $[A\ F]$ are independent by removing a leaf at a time. Hence $\operatorname{im}U$ and $\operatorname{im}V$ are disjoint $d$-spaces. Put $W=\operatorname{im}Y$ and $W_0=Y(\operatorname{im}U)$. Because $HU=VH$, $H$ sends $\operatorname{im}U$ into $\operatorname{im}V$, so $W_0$ has dimension $d$. The image of $U-V=YU-VY$ has dimension $2d$ and lies in $W_0+V(W)$. It follows that $\dim V(W)=d$. But

$$
\dim V(W_0)=\operatorname{rank}(VYU)=\operatorname{rank}(VU)
=\operatorname{rank}(F^\top A)=d-e/2.
$$

Indeed $VHU=V^2H=0$. The cross matrix on each alternating path records which edges of opposite colours meet. In path order it is bidiagonal, possibly rectangular, with a triangular unit minor of order the smaller edge count. Summing the smaller counts loses one half per even path from the half-edge total $d$. Since $V(W_0)$ has codimension $e/2$ in $V(W)$, $\dim W\ge d+e/2$.

**Attainment.** Leave all common or isolated coordinates unchanged. Number each path starting at 1 with the first edge in $S$ when possible.

* On $2r+1$ vertices, cycle $1,3,\ldots,2r+1$ forward, fixing the evens. This carries the $S$-edges to the $T$-edges. It moves $r+1$ vertices and has rank cost $r$.
* Pair each $S$-heavy path of length $2r$ in vertices with a $T$-heavy path of length $2s$. Cycle the odd positions forward on the first and backward on the second. This costs rank $(r-1)+(s-1)$. All edges now agree except an extra edge on the first path's endpoints and a needed edge on the last two positions of the second. These four positions are distinct.
* For a permutation, swap the endpoints of the extra edge with those of the needed edge, one for one. This adds at most two to the rank. The even positions except the final one on each path stay fixed. The Hamming lower bound is attained, including paths of two vertices.
* When two is invertible, use a linear map instead of the two swaps. With $u=e_a-e_b$ and $v=e_c-e_d$ for the two disjoint edges, let $z=u-v$ and $Q=I-zz^\top/2$. Then $z^\top z=4$, $Q^2=I$ and $Qu=v$. The extra transposition is $I-uu^\top$, which $Q$ conjugates to $I-vv^\top$, leaving the aligned edges alone. The rank cost is one.

Rank costs add as upper bounds because $I-AB=(I-A)+A(I-B)$. These witnesses give equality in the preceding bounds. Thus

$$
\begin{aligned}
\min_{G\text{ permutation},\ GT=TG} d_H(P,G)
   &=\sum_C(\lfloor |C|/2\rfloor+1)=(b+c+e)/2,\\
\min_{G\text{ linear},\ GT=TG}\operatorname{rank}(P-G)
   &=\begin{cases}
   (b-c)/2 & \operatorname{char}K\ne2,\\
   (b-c+e)/2 & \operatorname{char}K=2 .
   \end{cases}
\end{aligned}
$$

Both rank minima have invertible witnesses. Restricting $G$ to permutations in odd characteristic would change the question.

## Removing singletons and bounding the reader

Let $X=\operatorname{Fix}(T)$ and $Y=P(X)$ in increasing order. Stable sorting the last column $L$ gives $P$ as the ordered list of source indices in that sort. Restricting a stable ordering to a subset gives the stable ordering of that subset. Hence $P(X[i])=Y[\Psi_{L[Y]}(i)]$. This identifies the singleton mapping, without giving a free way of acquiring its two lists.

On a retained set, let $R$ denote first positive return by $P$, after spelling the intervening path. First return permutes that set since on every touched cycle it just deletes omitted coordinates. Concatenate labels in orbit order, including the departing row and excluding the landing row. This preserves the marked spelling. For periodic inputs stop by the specified byte count, even on a repeated cycle. A separately kept singleton primary must be spliced out for any argument requiring a perfect matching, with its location and spelling retained for restoration.

To bound the number of residual transitions per outer record, make a maximal matching $M$ of nonloop undirected successor edges of $R$ between paired coordinates. Two-colour $T\cup M$ on those coordinates. Alternating paths and even cycles permit such a colouring. Keep one colour, choosing the component orientation to keep the marked row if paired, and always keep a separate singleton primary. A run of four skipped vertices on the marked cycle would have both interior vertices unmatched by $M$, since each has only skipped neighbours. Their common edge contradicts maximality. Thus a record advances at most four residual transitions. A closed one-vertex marked cycle is handled by the primary. This proof uses a maximal successor matching. Arbitrarily choosing one representative per pair does not suffice.

## Symplectic distance and the two-destination encoding

On the $2m$ paired coordinates, assume now that $T$ has no fixed points and $R$ permutes those coordinates. In characteristic two, $T$ is symmetric with zero diagonal and invertible, so $x^\top T y$ is nondegenerate alternating. Set $A=RTR^\top$. In $T\cup A$, count each shared edge as a doubled two-cycle. Denote the number of alternating components by $q$ to distinguish it from the earlier path count $c$. A component on $2r$ vertices contributes two $r$-cycles of $AT$. Hence $\operatorname{rank}(A-T)=2(m-q)$. For every symplectic $G$, $GTG^\top=T$ since $T^{-1}=T$, and

$$
A-T=(R-G)TR^\top+GT(R-G)^\top .
$$

Therefore $\operatorname{rank}(R-G)\ge m-q$. Write each component cyclically with $A$-edges $(a_i,b_i)$ and $T$-edges $(b_i,a_{i+1})$. Cycling the $a_i$ and fixing the $b_i$ maps the first matching to the second at rank cost $r-1$. The product $H$ over components gives a symplectic permutation $G=HR$ attaining **$m-q$**, the claimed $m-c$ with $c$ local to this second graph.

**The displacement bound is a theorem after renumbering.** Contract the $T$-pairs. Each component is a cycle, possibly a loop or two parallel edges. Orient each cycle and assign its vertices consecutive ID ranges in the following cyclic order within each range. Use the even local IDs in increasing order, followed by the odd local IDs in decreasing order. Consecutive IDs differ by at most two including wraparound. Give the outgoing incidence on each pair side 1 and the incoming incidence side 0. Each input pair $i$ maps to one oriented edge, so for some orientation bit $a_i$,

$$
R(i,a_i)=(j,1),\qquad R(i,1-a_i)=(j+\delta_i,0),\qquad |\delta_i|\le2.
$$

For at most 900,000 rows, $m\le450,000<2^{19}$. The base, displacement and orientation fit in $19+3+1=23$ bits per pair. This excludes spelling, offsets, any singleton splice, and the cost of finding and applying the numbering. This cycle colouring and the bounded-record matching above solve different problems.
