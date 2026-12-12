# What a tile inventory implies about a path

12 December. [Seat D](https://github.com/lmmx/mibz2/commit/e8ecc0a7a) asks which follower counts are already invariant at this observation. There is a linear construction for the entire **possible support** of an arbitrary fixed power of one letter. It handles paths that repeatedly visit the same region whose order we do not know. Combining it with a small, in general costly, test for positive counts gives an exact diagnosis on the fixtures. A negative answer to a useful part of D's question follows. At every measured scale, **every actual nontrivial positive follower count can still change.**

## Observation

At known physical cuts of L give the counts of each letter in each tile. No internal ordering. Allow **every** interleaving with the given counts. A measured choice of cuts is made at multiples of W *actual* maximal runs, but the observation does not promise their number, lengths or maximality. The alternatives may have several cycles and need not be valid bzip2 blocks with the original header. No error, CRC or finite-lap inference from this test. It concerns all cyclic a⁴b occurrences as a property of the columns. A positive guarantee survives stronger observations. A variation result may cease to hold.

For a letter a and exclusive boundary t put G(t)=C[a]+rank(a,t). The number of aᵏb is Gᵏ(C[b+1])−Gᵏ(C[b]). Place all the a letters last or first in every tile to attain the minimum or maximum of G pointwise. By monotonicity the same two configurations attain every minimum and every maximum of each iterate. If both endpoints are fixed the difference is fixed. If the two layouts give different differences they witness variation. Neither converse holds. In [seven rows](slide.txt), with zeros in the first five F positions, L = 100, any permutation of 001, then 0, the two images of the 1-bucket boundaries after four steps can both shift by one while the count of 00001 stays one. The [survey](survey.txt) finds a more dangerous failure. At W=32, 702,038 pairs have moving endpoints yet *zero* difference under both arrangements. Which of those are really impossible?

## The support without enumerating placements

[Code](path.hpp). Closed intervals in this section. For a tile occupying L positions [u,v] with m>0 copies of a, their ranks in the first column occupy [l,r] with r=l+m−1. The origins x of these stable-rank arrows have form

    x(s) = s + δ(s),       u−l ≤ δ(s) ≤ v−r,      l ≤ s ≤ r.

Precisely the nondecreasing choices of δ are feasible. Choosing the number of non-a letters preceding each occurrence is sufficient. Across tiles the bands of δ are themselves ordered since their endpoints are cumulative non-a counts minus C[a]. Every nondecreasing partial choice extends, even for many visits within a single tile. The remaining slots can be any order of the other letters. Simultaneous attainability is only asserted for **one letter** at a time.

A path in the forward stable sort takes x(s) to s, emitting a. A self-loop supplies arbitrary depth exactly where the band contains zero. No other path can reach such a loop in a single realization. Every path on a single letter with distinct first two positions is strictly directional because these arrows are increasing on their domain. Reflect the row axis for increasing paths, negating displacements. For a decreasing path the successive positive step lengths cannot increase since the targets decrease. Conversely a path satisfying the individual bands and this one order restriction extends to a full column. This is the consistency condition that independent choices at every step can lose.

Let m_d(x) be the **least possible first step** of a strictly decreasing path of d arrows beginning at x. Missing means infinity. Use m₀=0 on the whole bucket. For each target s with band [L,H], all possible origins at the next depth are precisely

    s + max(1, L, m_d(s))   through   s + H.

The sufficiency uses a suffix witness attaining m_d(s). To minimize the first step at an origin take the greatest admissible s. Only report inside the a bucket until the final application. Then report in all of L. This is already O(kn) for all letters with array costs. Spans have increasing right endpoints. Visit targets from right to left, retaining the last unassigned upper boundary. Positions skipped to the right of a span can never be supplied by smaller targets.

**Act on whole ranges of different steps.** Store the finite costs in pieces. A value on a piece is constant or ceil((s−c)/j) for some j≤d. Intersect the two lists, cost pieces and tile bands. Split once to apply the maximum with a constant and discard the part over H. On such an intersection [A,B] the right endpoints of the nonempty origin intervals rise by one, so their union is an interval. Invert its left bound to get the greatest admissible target, capped by B. A constant lower cost t gives s = x−t before the cap. A sloped cost gives

    s = floor((jx+c)/(j+1)),     x−s = ceil((x−c)/(j+1)).

Beyond the cap the cost is x−B. This proves closure. Overlay from right to left as before. Each intersection creates at most four pieces. For fixed k the two directional lists and self-loop report therefore take linear work in the number of occupied tile and letter pairs plus the alphabet. The constant in this argument can grow with k. The implementation additionally does binary searches for each follower bucket. A sorted sweep or fixed alphabet pays for these too. This answer determines whether any completion has any path from a specified interval. The optimal witnesses for different origins can be incompatible.

## Positive values

[Secondary exact test](pair.hpp). Impose fences lo≤G(t)≤hi at any cuts. The pointwise lower map is the maximum of the base minimum and all lo−max(0,t−x), evaluated at x. The upper is the minimum of the base maximum and hi+max(0,x−t). Both are nondecreasing with steps zero or one. The coupled description is feasible iff the lower does not exceed the upper. If a feasible interval at one x is split into two subintervals, both restricted problems are feasible. For example the lower map raised by the cone from any allowed value at x stays below the old upper. Every map corresponds to an actual allocation by its unit steps.

Evaluate both k-step endpoints on both extreme maps. Any discrepancy from the proposed answer settles variation. When both endpoints are absolutely fixed the answer is certified. Otherwise choose a first uncertain input along either orbit, where the occurrence of the input itself is certain, and bisect its allowed values. Try fixing each extreme separately as a shortcut. The two recursive subproblems cover every realization and make progress, refining at most two paths of k steps. This can take exponential search in k and the bit depth. There is a 4,096-node budget per ambiguous positive case in the pinned run. No exhaustion. In particular the support test avoids this search on large families of zero ties.

## Evidence

[Small support tests](tiny.cpp), [receipt](tiny.txt). All cuts and all possible counts of one letter through n=8, all possible values of C[a], depths 1, 2, 3, 4 and 7, then randomized sparse cases. 375,348 instances, 1,141,259 underlying maps and 26,327,316 interval tests. Independent reconstruction and checking of the exact minimum in both directions at every row. [Fenced difference test](paired.cpp), [receipt](paired.txt). Exhaustive through eight positions at depth four. Among 2,452,585 intervals, 340 constant positive answers with sliding endpoints, all caught. Only decisions about follower counts are tested.

[All 431 pinned blocks](trial.csv) · [Totals](report.txt) · [Test](trial.cpp) · [First envelope survey](survey.cpp). One copy, 1,884,804 ordered pairs of letters present. 12,030 true cyclic occurrences including the degenerate one on a one-row column. That is the sole invariant positive count.

| W | Guaranteed zero | Can change | Of which zero in both extremes | Positive in both with common count and moving endpoints | Occupied entries | Directional output pieces |
|---:|---:|---:|---:|---:|---:|---:|
| 2 | 1,878,973 | 5,830 | 2,293 | 29 | 15,148,086 | 31,969 |
| 8 | 1,852,078 | 32,725 | 27,531 | 82 | 11,867,513 | 886,310 |
| 32 | 1,683,345 | 201,458 | 196,417 | 280 | 6,709,472 | 6,534,588 |
| 128 | 1,396,055 | 488,748 | 485,521 | 207 | 2,513,894 | 4,101,383 |
| 512 | 1,181,254 | 703,549 | 700,581 | 203 | 859,356 | 1,422,734 |
| 2,048 | 944,827 | 939,976 | 937,778 | 201 | 300,680 | 514,075 |

At 32 the sweep touched 26,387,163 nonempty intersections. These include intermediate depths. Even an interval algorithm without per-row dependence can perform more actions than there are runs. Building the inventory sees every run. The alternative counts use no reads inside it, and are checked using separate exact ranks. All positive ties varied. The experiment gives no timing claim.

The next question is which of these variations remain if the [already acquired widths](../directors/README.md) stay fixed, and whether one can obtain the *scalar* capacity without fixing each follower. To reproduce with GNU C++ 14 run `bash research/synthesis/uncertain/replay.sh "$w"` on an absolute [fixture directory](../diagonal/replay.sh).
