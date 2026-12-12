# Which parts of an address can be unsettled?

[Question](PLAN.md) · [fixed-timeline obstruction](../two_heads/README.md) · [D's half-line experiment](https://github.com/lmmx/mibz2/tree/259ff95cb/research/composition-probes/provisional-rank-groups)

The result changes the decision about **when to finish a line**. The answer is allowed to be missing even where its relative rank spells a letter. Credit from service already seen can then be used to acquire other answers, without knowing when they will be used. On the exact square schedule, **1,489 initial store slots** at the large-block median versus 1,472 with free subsequent completion. Extra stores at 1.25% of native plus final deposits. This leaves an ordering problem and all the important physical acquisition costs.

## A partial permutation that already spells

Use the granted mask and bound names from D. The top two bits of every word, every vacant low field and the group permutation digits are supplied. The digits include any high bits chosen during binding. They are an observation of the *final order*, not of distances between addresses. In the verifier the input is a completed binding. Only this projection, the assignment of native to final positions and their occupancy are used before deposits. In particular this assumes the hard name choices have been made. Every actual address value used in a word is obtained by composing the appropriate deposited native edges, including the word's own native edge. Native occurrences map to the same physical line under binding.

Within an order-coded group put its words in the supplied order of their outgoing targets. Number from zero in this order. Let A be the subset whose true targets are known. Fill the remaining word at rank j with j, or with t+j−r where r is the closest known lower rank and t its target. This is the **pointwise least** strictly increasing assignment satisfying the observations. The true assignment witnesses space. It follows inductively that the stand-ins remain in range and below the corresponding true targets. Any disclosures can only raise them. One genuine word at the requested position suffices for the query, including its spelling. A target accidentally equal to an unknown stand-in does not confer authority.

Pay even for changing an unused field. Between two such extensions, whenever the lower word's new value would reach or exceed its neighbour's old value, the higher neighbour must change at or before the lower. These are all the constraints. Otherwise even the new lower word is below the old upper. Enforce the constraints on every step while changing only from the old values to the new. With two aligned halves a shortest sequence for these endpoints is obtained as follows.

1. Try either half first. The useful stores alternate because consecutive writes to the same half can always be joined.
2. Process each group in descending rank. Give each change the earliest stage with the right half and at least the stage of any required higher neighbour. This simultaneously minimizes every stage for that start.
3. Take the shorter solution. Unchanged words survive. No intermediate store may corrupt a spelling, even if the stores are moved earlier across a request. A one-word patch in an ordinary line also has that property.

[Extension](utility.hpp), [update](order.hpp), [exhaustive subsets on 2,750 small problems](tiny.cpp), [checks](tiny.txt). This minimality is for fixed endpoints, direct changes and aligned half-line stores. Other choices of stand-ins can alter the cost. In the square B run the chain can require twelve stores in one update. There is a substantive distinction between one actual target and one physical write.

## Credit acquired on earlier requests

Use D's overlap writer and ordered requests. At issue i, let V denote the number of **earlier** distinct final lines. Let g count through i, g⁺ through the following site, capped at one lap. The latter is observable from the current deposited native edge. Let N be distinct native lines deposited, J patch stores through i. The direct square needs its current and following native edge. Thus N≥g⁺ and g⁺≤g+1. The bill and its extra component are

    C = 2(g+N)+J = 2(g+g⁺)+i+p
    p = 2(N−g⁺)+J−i.

After the first request, the current native line is already present. Without speculative purchases only a *new next* line can require a deposit, and then g⁺ also increases. At ordinary lines a request can always be met with at most one patch. So **p cannot increase** under minimal acquisition on ordinary lines. It can decrease even when the letters have no repetition at all. Extra order-maintenance stores on exceptional lines must be counted separately.

For preceding service costs rₕ, let R = Σₕ<ᵢ (rₕ/2−2). The two registers have only one prior job possibly unfinished at issue i, with at most 35 ticks left. Thus the issue time is at least Σ rₕ/2 − 17 by integrality. Let E bound the maximum excess of output store count over visit count on any prefix. No more than i+E output stores can have been served. Therefore the free store count Fᵢ satisfies

    Fᵢ ≥ i+R−17−E.

After the first 512 lines, R−4V cannot decrease. A repeat contributes at least zero, a fresh line costs at least 12 ticks, and a fresh line beyond 4096 costs 36. These facts depend on the prescribed preloaded fast sets. They fail for arbitrary caches with free warming of new lines. The individual model prices can be generated from history by [the prefix-optimal interval test](https://github.com/lmmx/mibz2/blob/b9938c064/research/inverse-floor/advance.md). This does not give a real processor perfect replacement.

With L the largest initial deficit seen **earlier**, it is sufficient that

    p ≤ L+R−4V−17−E−6.

This uses 2(g+g⁺)≤4V+6. With ordinary words, once the test holds beyond 512 it continues to hold if we spend only its surplus. Before then do just the necessary work. On first deposit write the two complete halves with all currently derivable addresses. At an incomplete later visit pay a patch for the requested half, also settling all possible fields on that half. To spend surplus, try the remaining slots in increasing physical order within that same store or pair of stores. Each new source costs two. Check actual service at every deadline. On order-coded lines fill all now derivable slots and use the comparison-preserving update. The provisional decision allows one later patch per visit. Extra ordered stores can break the induction. The verifier monitors exactly this, including the realized E, and pays all such stores in the actual lead. There is **no theorem** that an arbitrary history of hard slots stays within a fixed allowance.

## Executions

[Controller and reader](execute.hpp) · [replay](verify.cpp) · [receipts](trial.csv) · [summary](prices.txt). All 431 blocks checked for the square and controls for the fourth power. Solve the earlier binding, perform real deposits, read the line in its actual state at every visit and check every address, spelling, output byte, block CRC, return, complete final line and four-copy fold. Check D's controls against every archived row for these powers. The early patch count on D's large blocks omits the small blocks present in our totals.

| Square | Median startup | Extra issues ×1 | % of 26,870,308 |
|---|---:|---:|---:|
| Visit-only grant | 1,472 | free | |
| E complete | 3,850 | 0 | 0 |
| D half through 4,096 | 2,511 | 343,021 | 1.2766 |
| X single through 4,096, hard eager | 1,525 | 4,346,682 | 16.1765 |
| P allow order-coded partial | 1,489 | 4,427,366 | 16.4768 |
| M buy minimally throughout, refill on every patch | 1,489 | 6,039,517 | 22.4765 |
| F spend current slack after 512 | 1,713 | 264,574 | .9846 |
| C reserve with actual E granted | 1,489 | 327,727 | 1.2197 |
| B fixed reserve 64 | **1,489** | **336,045** | **1.2506** |
| Z zero allowance for output excess | 1,489 | 327,510 | 1.2189 |

M, C, B, Z and O (running maximum excess) had **identical lead on every block**. The largest observed E was 55. For B the sufficient inequality with actual E never broke after entry, including the hard updates. The monitor records 80 departures for C and 3,896 for Z, even with no change to the exact peak. The latest partial first deposit in B is line 4,098, median 2,819. No 4,096 cutoff is imposed. The median paired gap to the optimistic visit-only price is ten stores. B issues 10,099 corrections on order-bearing lines, 5,258 beyond a single write per positive correction operation. Just spending present slack (F) raises the initial deficit on all 233 large blocks. K is a useful implementation counterexample. Skipping a nonempty incomplete group when the particular requested word is ready changes D's median to 2,470. The D control uses the stricter rule.

The fourth power loses the unit of spare work per visit. Even setting all r to four leaves just one tick per request and the overlapping output already consumes that on most of this stream. D 18,657, X 10,239, P 9,561, M 8,547 vs free completion 7,484. No transfer of the square result by analogy.

Every count above is conditional on the bound program, charged response sequence, unlimited retention, immediate visibility and the ability to advance this **list** of deposits. The admission choices in B use no future issue sequence or upcoming expansion count. This is weaker than a causal writer. To issue a future operation early enough one still has to find its operands and placement. Neither the rank assignments nor the route nor the list are free in a decoder. The calculation also omits arithmetic, actual load and port interference, store forwarding, selection, CRC service and acquisition from compressed input. It is not a claim about elapsed speed.

Run `bash research/synthesis/provisional/replay.sh "$scratch" "$data" 3` with absolute paths and the [pinned data](../diagonal/replay.sh). Reuses the [original model preparation](../rotate/inputs.sh). A natural next test is [III’s construction with names assigned before linking](https://github.com/lmmx/mibz2/blob/b9938c064c37b025d2888df2d188c7d6f9f67847/research/inverse-floor/naming.md). Can locating the operand be part of exposing the order, without an intervening native table?
