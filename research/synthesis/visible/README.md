# A visible name can be chosen independently of all its children

Independent synthesis · 12 December. [Closed frontier and ten-row test](../selection/WITNESS.md) · [Reduction](force.hpp) · [Price certificates](check.py) · [Packed evaluator](image.hpp)

Take the same strict definitions as before. Any of them may be exposed as one name. A visit costs four bytes including the name. A visible nontrivial name costs 8 bytes of directory and its exact forward spelling, with no sharing between names. A byte needs no directory. Do not charge joins, gaps or the construction of the definitions. This is a bounded question about the logical executable image. It prices neither the acquired data nor a general optimal decoder.

## Arbitrary choices at individual occurrences

Purchasing a name once permits its use wherever encountered. For a fixed set Y of names, take the shallowest available one on every expansion path. This discards visits without activating new names. Thus even the optimum over separate choices at every occurrence can be found among subsets of names. Inside a purchased word every child can be assembled privately. Give i the width Wᵢ and the number dᵢ of internal joins as in [selection](../selection/README.md). Let

* Rᵢ be the number of appearances of i left after stopping at purchased proper ancestors.
* Eᵢ be the extra visits needed if i is expanded, stopping at purchased proper descendants.

A caller p contributes either zero or Rₚ accessible lanes according as it is purchased or absent, with one contribution per edge. Start at Wᵢ and subtract the inaccessible lanes from each caller. The extra cost is dᵢ plus the E values of all children absent from Y, again with multiplicities. Both calculations run on the graph, one in each order. Neither depends on the choice at i. The saving from adding i is

    4 Rᵢ Eᵢ − price(i).

Both factors decrease weakly as Y grows. From a lower and upper set of selections, permanently exclude any undecided i with nonpositive saving at the lower set and include any with nonnegative saving at the upper. If both tests work take exclusion. This preserves **an** optimum. Simultaneous fixes are valid because the inequalities hold everywhere compatible with the old decisions. For the total visit count insert purchased names from widest to narrowest, saving WᵢEᵢ at each step, since no proper ancestor has been purchased yet.

[431 blocks](census.csv). In at most eleven evaluations of the pair of extremes, 332,131 names go on, 1,257,747 off and 379,963 stay open. Contract paths through exclusions and cut them at purchases. There are 13,358 components of unknowns, the largest with 2,631 names. This is still a global problem.

## A certificate of what is left

In the expansion tree, removing a join saves one visit. That saving is achieved by any purchase on the path to the join, including the name at the join. Count a join exactly once when the path avoids all purchases. Above the unknowns use a constant consisting of four times the visit count with all unknowns on, plus the forced directory and spelling prices. To [generate the remaining paths](paths.cpp), take any first unknown i with multiplier Rᵢ computed with all unknowns on. Follow any path in the contracted graph, multiplying by the multiplicity of each edge. On ending at j multiply by 4Eⱼ with all unknowns on. This accounts for the joins at j or in the excluded descendants before a further undecided name. A path of just one name is allowed. The recurrence partitions exactly the additional visits of the all-off case, and every selected intermediate name suppresses exactly the terms containing it. No expansion of underlying letters is involved. Pinned totals are 3,722,024 rows, 18,381,497 incidences and 19 names at most per row. Such enumeration may be expensive.

Pay cᵢ for each chosen name and wₚ for each path left uncovered. Put any charge yₚ on each path between zero and wₚ with the sum touching each name at most cᵢ. Every legal plan costs at least the sum of y, since each covered path can be assigned to just one chosen name. If this cannot certify a good plan, branch on one name. In the off branch drop that name from the constraints. In the on branch pay it and remove every path touching it. The maximum lower bound in each separate leaf can be rounded **up** to whole bytes. A branch certifies the minimum over its leaves.

[Linear proposals](linear.py) · [Search](certify.py) · [Independent integer verification](check.py) · [Certificate counts](verified.csv). The checker needs only the path list and the generated certificate, and uses unbounded Python integer arithmetic. It recomputes the price of the selected plan and checks both sides of every split, including the capacity of every path and purchase. The floating point solver supplies proposed charges only. The initial fractional estimate summed to 93,742,031 bytes, with fractional name choices in 40 blocks. Exact certificates require at most two levels of decisions in this run. 474 leaves, 718,239 nonzero charges and denominators at most two at the leaves. Block 51 alone has a fractional estimate of 697,105.5 against the independently certified 697,136. No general integrality is assumed.

## What the reader can do

[Trial](trial.cpp) · [Blocks](actual.csv) · [Totals](report.txt). Build the two orders for the call closure of the selected names, with their old projected primary. In each remaining slot, emit the visible name if present. An internal-only definition expands until the first visible names or literals. Give these extra visits new indices at the end of the route vector. In the forward direction use the reverse order of the expansion. The last edge always lands at the original matched position. This realizes the arbitrary plan and keeps the same exterior permutation. The interpreter receives a packed u32 array, an array of pairs of u32 values, a flat byte vector, a mark and field width. Its RLE1 state continues across names. The trial compares every byte, lap and CRC.

| All 431 blocks | Visits | Nontrivial labels | Spelling bytes | Logical bytes |
|---|---:|---:|---:|---:|
| Closed | 18,251,173 | 524,488 | 18,193,342 | 95,393,938 |
| Arbitrary | 18,317,230 | 445,058 | 16,912,791 | **93,742,175** |

There are 326,621 interior states on top of 17,990,609 exterior ranks, and 103,669 different internal-only names used in exterior slots. All fields fit. 254 blocks improve. The small [UBSan program](tiny.cpp) enumerated 304,187 plans on 16,541 full-lap inputs, verified every marginal on each subset, checked that forcing preserved an optimum, and interpreted 34,981 images including unfinished RLE1 cases. Exactly 16 small inputs beat closure, reproducing the independent occurrence-choice test.

**Decision.** The extra freedom saves only 1,651,763 bytes (1.73%) and increases visits. Set aside further optimization inside this representation. The linear-program search alone took about 49 seconds. The dictionaries ignore the [other order's information on shared spellings](https://github.com/lmmx/mibz2/blob/27638e168/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1514-inverse-lexical.md). More important, even free spellings would leave over 73 MB of links at the chosen plan. One useful question is which consequences of the links a consumer needs before seeing their precise ranks. The other pressing one is how many compressed addresses need a previous physical answer.

Run `bash research/synthesis/visible/replay.sh "$w"` on an absolute [fixture directory](../diagonal/replay.sh). This run used NumPy 2.3.5 and SciPy 1.17.0. The `vis` subdirectory receives the paths, decision trees and proofs. Different solver choices can give different optimal programs or proofs. Reproduction compares exact prices.
