# The decisions that can affect payment

Independent synthesis · 12 December. [Planning note](PLAN.md) · [Tile obstruction](../uncertain/README.md) · [Seat D](https://github.com/lmmx/mibz2/commit/e8ecc0a7a) · [Move widths](../directors/README.md)

Moving from unordered **rows** to unordered **runs** changes the answer. If only equal-width neighbours in disjoint pairs can exchange, 10,440 of the 12,029 cyclic candidates on the pin already fall in invariant follower counts. The signed sum turns on only 1,919 of 4,590,635 unresolved orders. A single necessary condition for a full lap eliminates over eight million bytes of provisional reserve in one copy. **Identifying the sensitive decisions was expensive.** This is a study of the power of a particular observation, not a proposal to build millions of packets for the benefit of thousands of queries.

## Model

Take disjoint consecutive pairs of maximal runs in physical L order from zero. A public packet gives both its (letter, width) records. When order is hidden use one binary variable for their orientation, zero placing the lesser letter first. A final unpaired run is fixed. Every input to the evaluator is independent of the true bits. Use four policies.

1. All pairs may exchange.
2. Strict. As in 1 except that any pair sharing a letter with either neighbouring pair, including a single last neighbour, is fixed. This is sufficient for every realization still to have all the same maximal runs.
3. Equal. Only equal-width pairs may exchange. The width at every slot stays fixed.
4. Both restrictions.

With strict off two neighbouring runs may merge. The model concerns order in a column. It does not preserve *coded* lengths, CRC, MTF state or validity of all alternatives. Other open switches still vary independently. Grant a full-orbit promise on the actual input when making length claims, as in the [diagonal](../diagonal/DIAGONAL.md). Every witness of variation is only claimed among those assignments still allowed by the stated observations.

**Optional guard.** When n>1 a full orbit cannot have a fixed row. The starting F rank of either run in a pair is public since their letters differ. A whole run consists of fixed rows iff its F rank equals its physical start. Both possible starts are given. Thus we can forbid the orientation that would have fixed rows without inspecting the true bit. There is no need to calculate the rest of the permutation for this guard. Inputs with no feasible orientation are outside this test. The remaining cube can still contain multiple cycles. The test code checks the actual layout is consistent with the promise.

## Composition and observation

For a letter a and a boundary x, G(x)=C[a]+rank(a,x) depends only on the order at the unique packet containing x internally, and then only if one run there is a. Every composition of d such queries, followed by **any** scalar observation at its terminal, has a decision tree of depth at most d. A variable may be met more than once. Represent the scalar by its multilinear polynomial on the Boolean cube. At a decision join the two child polynomials L,R by L+X(R−L), reducing X²=X everywhere. [Code](algebra.hpp). The same implementation works if the packet is longer but has two possible internal orders of equal inventory, by changing the one-step lookup. All arithmetic uses ordinary integers here.

Pull back [0,n) by a⁴ to decide whether a has any quartet in any assignment. Skip impossible letters. Otherwise pull back each F boundary by a⁴. Differences give every cyclic follower count. Sum with weights 1, b−1 and max(0,b−1) to get candidate number, signed correction and allowance for any prefix of the corrections. The terms have degree at most four. The sum of the constant and all positive nonconstant coefficients is an upper bound on the scalar for **every** assignment, with no knowledge of order inside unresolved pairs. This bound can depend on which layout the variables call zero. Here that convention is fixed by the alphabet. A reserve of the positive terms of the *count effects* bounds in-place growth even if some candidate tokens are skipped. A short marked cycle would break the use of the all-rows sum.

Test two hazards on the same variables. Count occurrences of a⁵ and a⁴b⁴ for b different from a. This is zero exactly when there is no overlapping cyclic pair including a candidate following a single equal step. Any start at distances two or three would also yield an adjacent one. Separately test the seam. For j=1,2,3,4 count a candidate reaching the primary p at step j. The preceding j letters are a iff Gʲ(p+1)−Gʲ(p)=1. For j<4 the following 4−j letters starting at p must also be a. Test this with two terminal comparisons on G^(4−j) of 0 and n. Multiply. Sum over a and j. If **both** hazards vanish and a full lap is verified, the cyclic number and signed correction are exact for the marked finite parse, n≥4. No hazard occurs on the actual fixtures. If present, general greedy conflict handling or fallback is still due.

## How much must be disclosed?

The multilinear representation of any function on the Boolean cube is unique. This follows by evaluating at zero then at indicator vectors in increasing order of size, determining the next coefficient every time. Thus the set of variables in nonzero nonconstant terms is exactly the smallest nonadaptive query set valid over the entire cube. For a vector take the union. Cancellation can occur across the many prefix counts. The *same question on one actual assignment* has another exact answer.

For the latter **offline** value, complement variables whose true value is one, moving the actual assignment to zero. To certify the answer by revealing some actual bits, hit every nonconstant monomial support by one such bit. This is necessary as unhit terms survive unchanged in a unique multilinear polynomial. It suffices because the others vanish. [Exact search](certify.hpp) forces every singleton, branches on a shortest surviving set and prunes by a packing of disjoint supports. In addition a real adaptive policy in the original coordinates selects the bit with maximum sum of floor(256 / term size) over all active terms containing it, low index first. Condition on its answer, re-collect equal terms and repeat. Only those queries consult the orientation bits. This policy is not necessarily optimal.

## Pinned results

The 424 blocks with at least four rows. Seven shorter blocks need no correction. One copy, 209,706,540 rows here, signed total −6,361, sum of positive corrections 4,391. [Unguarded census](actual.csv) and [summary](report.txt) · [All eight certificate rows per block](cert.csv) and [summary](cert.txt). The count column below is the number of actual cyclic candidates in invariant (a,b) counts. Global, minimum and asked concern the signed correction **and the two hazard values together**. A weaker requirement to determine only pass or fail in cases that fail might allow less.

| Permissions | Fixed-row guard | Unknown bits | Count | Global | Minimum on input | Asked | Reserve upper in bytes |
|---|---|---:|---:|---:|---:|---:|---:|
| All | off | 7,573,935 | 19 | 5,945 | 5,485 | 5,636 | 9,311,397 |
| All | on | 7,573,450 | 22 | 5,460 | 5,000 | 5,151 | 223,315 |
| Strict | off | 4,095,728 | 478 | 3,906 | 3,695 | 3,776 | 7,526,051 |
| Strict | on | 4,095,358 | 493 | 3,536 | 3,325 | 3,406 | 151,067 |
| Equal | off | 4,590,635 | 10,440 | 1,919 | 1,821 | 1,853 | 8,576,844 |
| Equal | on | 4,590,221 | 10,684 | 1,505 | 1,407 | 1,439 | 42,528 |
| Both | off | 2,727,061 | 10,860 | 1,377 | 1,322 | 1,344 | 7,351,022 |
| Both | on | 2,726,729 | 11,077 | 1,045 | 990 | 1,012 | 30,590 |

At equal widths the guard fixes only 414 orientations, reducing the largest remaining per-block reserve upper to 760 bytes on block 5. Even with n/16 rounded down plus 64 bytes the **allowance fits on each block**. The allowance need not sum to maximum actual aggregate allocations at a particular instant. For D the relevant columns of cert.csv are `same=1,strict=0,guard=1,reserve_upper`, block zero based. This discovery still depends on the expensive packet list. The 1,439 answers for exact length touch pairs covering 3,590 rows. The union of variables for every follower is 1,542, only 37 more than the signed global bill. The positive correction with hazards needs 1,079 globally, 845 at the actual minimum and 908 queried.

**Debits.** A real tape of unordered pairs is not supplied by the [word arithmetic](../directors/README.md), which produces widths and ranks. This verifier sees all runs to construct lists indexed by letter. Each logical part is seven ints. In the equal case without guard another 1,310,190 lookups cost 13,248,067 comparisons. The adaptive policy repeatedly scans polynomials. The offline minimum already knows the answer. None are free. This is a change in the space of feasible observations. There is no evidence yet of a change in the paid regime.

[Fixture test](trial.cpp), [certificate test](cert.cpp), [independent pointwise test](tiny.cpp), [receipt](tiny.txt), [minimum subset control](proof.cpp), [receipt](proof.txt). 615,068 small realizations including unsafe overlaps and short cycles. 3,500 random polynomial systems checked by subset enumeration. The power, seam, weighted sums and variable dependence are checked independently against direct cyclic evaluation, and the marked sizes on eligible controls. Reproduce using `bash research/synthesis/payments/replay.sh "$w"` with the [fixtures](../diagonal/replay.sh) in absolute w.
