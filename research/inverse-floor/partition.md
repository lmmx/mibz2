# How many original runs have to split?

12 December 2026, CM25. A conditional inaccessibility result for an acquisition method. Exact optima on one copy of the pinned corpus. This is a test of **which tasks have to be separated**, with no physical time assigned to an operation. The assumption that makes a run of input bytes one operation matters.

## Contract

Take [the suffix sweep](returns.md) and its h=1 eligible set U₀. This has 184,065,033 of the 209,706,557 raw ranks, including all 5,242,796 anchor ranks in A. Pick U contained in U₀. Keep all anchors. For x in U outside A, require Ψx in U. This says that, once a path has entered the shared part, it stays shared through its arrival at the next anchor. Let M be the number of positions removed from U₀. Each endpoint choice is allowed independently subject to those constraints. In particular the machine grants that sharing is still possible after an arbitrary allowed removal. An implementation that has to preserve the original multiplicity may face additional restrictions.

Divide each maximal L run at the right endpoint of A if necessary, for free. There were 239 such additional boundaries. Define

* C as the number of adjacent positions of opposite membership **inside** each remaining run, summed over runs.
* H as the number of runs with both memberships, even when they alternate many times inside it.

A reader requiring one contiguous subrange per use pays at least C extra pieces. A mechanism that can handle all the internal breaks in one operation might only care about H. The question is how small these can be subject to retaining a stated fraction of U₀ across the whole file. Different blocks may make different compromises. This is distinct from requiring that fraction on every block.

## The indivisible case

If no mixed run is allowed, start with each run touching the complement of U₀ excluded. When a run goes out, exclude every run meeting its LF image outside A. Both the run and its LF image are intervals. These exclusions are mandatory by the implication above. At termination all implications hold, so the result is the greatest possible compatible set, unless an anchor was lost. With the free cut this cannot happen.

| Operations at threshold one | Maximum remaining mass |
|---|---:|
| U₀ | 184,065,033 |
| Exclude the initially mixed runs in full | 63,140,071 |
| Also propagate exclusions along individual paths, allowing new splits | 22,963,946 |
| Enforce whole runs throughout | 19,178,434 |

[Code](avoidance.hpp), [results](avoidance.txt). Without even the free cut, only 193 of 431 blocks have any legal assignment under the whole-run rule, irrespective of mass.

## Exact trade with C

Place the vertices for U₀ outside A on the source side of a cut if **removed**. Give each vertex an arc to the sink of capacity q. A vertex y has an unbounded arc to LF(y) if the latter is an eligible non-anchor. For consecutive ranks in the same L run beyond A, give two eligible endpoints arcs to each other of capacity p. For one eligible endpoint give it an arc from the source of capacity p. Other pairs cost zero.

The finite cuts correspond exactly to allowed assignments and have cost qM+pC. A flow is a lower certificate even if the minimizing assignment for a separate budget is unknown. Each eligible non-anchor belongs to a consecutive group of at least two eligible ranks. It can have at most one neighbour outside U₀. Thus at p=q=1 each initial split has a different eligible endpoint. Sending one unit into that endpoint and directly to the sink proves optimality of the full set.

[Network and verifier](membrane.hpp), [results](membrane.txt). The source arcs and terminal arcs are implicit and the horizontal flow is signed. The verifier checks widths, conservation, capacities, dependencies and the primal counts. For general positive prices, the least removal among minimizing cuts is reached from the source along residual arcs. The greatest omits just the vertices with a residual path to the sink. Every minimizing removal set is closed under outgoing residual reachability. These statements follow by computing the unused capacity across a cut, including flow that crosses it backwards. In the ambiguous region each strongly connected component must move together. Taking them in reverse topological order gives another minimum at each step. [Checked extrema](extremes.txt). The initial small tests compared 166,112 objectives and intersections of the optimal deletion sets to exhaustive search.

As p/q increases, optimal removal sets nest. Divide by p and compare prices α=q/p and β<α on sets T and V respectively. Use intersection at the first price and union at the second. Both are closed under the implications. The split count is submodular, as can be seen separately on each adjacency. Thus the new sum of costs is smaller by at least (α−β)|T ∖ V|. Optimality forces T contained in V.

### The two exact thresholds

| Required fraction | Allowed M | Exact minimum C |
|---|---:|---:|
| 99.9% | 184,065 | 2,451,633 |
| 99% | 1,840,650 | 1,482,239 |

For 99.9%, M+C ≥ 2,635,698 as above. The ambiguous components at price one have size at most two here. A [verified sequence](sandwich.cpp) of partial choices reaches the exact budget. The existence of increments of two by itself would not imply this.

For 99%, the largest removal at price three is 1,704,159 and the smallest at four is 2,036,522. Only 332,363 positions are undecided in between. Keep the certain deletions, count the incident fixed adjacencies as unary costs and retain every remaining implication. [Restricted price search](pricecut.cpp) intersects the two bounding affine objectives successively. At price **7/2** one can remove 1,830,606 through 1,913,542 at the extremes. Only the extremes are implied by this calculation. Whole-block choices at that price reach 1,482,240 splits with room for six additional positions. Every tie changes C by an even number. Paying slightly above the minimum at this price can therefore help with a hard limit on M.

[Correction](roundcut.py). Remove a further six positions, zero-based ranks 26765, 526150, 828540, 654661, 453919, 842517 in block 32. The new answer saves one split. [Full-rank check](roundcheck.cpp) recomputes eligibility by a different dense method and verifies a flow directly at the final capacities, without using any bracketing prices to derive its bound. It expands the chosen assignments back to raw ranks and checks all implications and adjacencies.

    2M + 7C ≥ 14,056,968
    C ≥ ceil((14,056,968 − 2 × 1,840,650) / 7) = 1,482,239.

[Receipt](roundcheck.log). The resulting assignment pays five units above the weighted optimum. Both exact thresholds are conditional on this partition rule. There is no assumption of a universal correspondence between a mathematical split and a physical instruction.

## One payment per mixed run

For each run, introduce two nodes i and o and a priced arc i→o. Give each variable rank v in it the unbounded arcs v→i and o→v. If some position is permanently out, identify i with the source. An entire run removed can put both nodes on the source side. An entire run retained can put both on the sink side. Mixed status forces the priced arc to be cut, once. This gives H exactly while retaining the earlier path implications. The adjacency arcs can be included simultaneously.

[Single-charge results](hyper.txt) and [explicit block choices](hyper_choices.tsv). A separate certificate for each weighted minimum is verified in [the engine](hyper.hpp).

| Required fraction | Lower bound on H | Exhibited H | C in this assignment |
|---|---:|---:|---:|
| 99.9% | 423,332 | 426,625 | 2,524,286 |
| 99% | 289,182 | 293,689 | 1,899,886 |

The last column refers only to the exhibited choices. Larger C there does not alone prove that a different assignment cannot achieve both minima.

## A joint obstruction

[Two simultaneous prices](jointcuts.txt) give that stronger result. The [implementation](jointcuts.cpp) uses both kinds of edges and verifies the actual weighted objective of every selected assignment. It agrees with 14,474 small exhaustive checks.

    2M +  C +  5H ≥  4,986,577
    4M + 7C + 48H ≥ 33,195,282.

At 99% coverage every assignment attaining the minimum C must touch at least **322,022 mixed runs**, strictly more than the feasible 293,689. Every assignment attaining the minimum H requires at least **1,676,516 splits**, strictly more than the feasible 1,482,239. At 99.9% the corresponding lower bounds are 433,363 mixed runs and 2,485,322 splits, again both strictly too high.

Thus the most economical representations for these two possible units of work are provably incompatible. Even perfect knowledge of every destination cannot remove this conflict. A joint operation allowing a role change in an otherwise atomic unit, a different eligibility test, or a change in how an arrival continues could escape the contract. The price of supplying the classifications is wholly uncharged here.

## Reproduction

Run [the projection census](returns.md) first. The slowest step is the first price table. The last full-rank verifier independently certifies the 99% result without reading that price table. The binary restrictions and assignments live under the ignored target directory.

    ./avoidance.sh && python3 avoidance.py
    ./membrane.sh && python3 membrane.py && python3 frontier_cost.py
    ./extremes.sh && python3 extremes.py
    ./sandwich.sh && ./pricecut.sh && python3 roundcut.py && ./roundcheck.sh
    ./hyper.sh && python3 hyper.py
    ./jointcuts.sh && python3 jointcuts.py
