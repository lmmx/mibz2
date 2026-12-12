# Which copies are independent, and how much of their history matters?

CN a, c–g. A question about the [first-use walk](effect.md). Suppose we have verified an expanded block but have not performed its long repeat copies. We would like to carry them out in a few rounds, in **any** order within each round. A copy cannot start until every hole in its source has been filled. What observations let the writer certify these groups as the source first appears?

The answer on the marked pin depends on the information at each decision. All numbers are for one copy. The order is the weighted reverse walk with threshold eight, so these are **1,962,331** later uses of long definitions, covering 186,630,309 bytes. There are **563,859** such definitions. Bind every use of a particular definition to the same round. This costs nothing in minimum rounds in this model, because those uses all read the same first physical interval. Their predecessors are identical.

| Allowed information for the group | Exact minimum rounds |
|---|---:|
| Dynamic maximum while a definition is open | 11 |
| Any function of width, expanded length and full raw length | 21 |
| Any function of width and expanded length | 21 |
| Same, required monotone in both | 46 |
| Any function of width | 164 |
| Consecutive width ranges | 309 |
| Any function of expanded length and an initial zero-weight bit | 522 |
| Width, expanded length and bottom five bits of the landing rank | 11 |
| Width, expanded length and one choice made at closure | 11 |

A function in this table is common to the 431 blocks. It may be designed with the **entire workload in advance**. Different functions for every block change the question. All grants of this kind are free. The only price here is inability to put dependent actions in the same round. This is a conditional inaccessibility result, with no lower bound on general decoder time.

Fix a budget of **16 rounds**. Of the 38,052 different (width, expanded length) keys, how few must use information beyond the key? **Exactly 47** keys need permission to vary. If every key has at most two options, the answer is **exactly 48**. For one such set of 48, just **79** of the 563,859 definitions must take the higher option. There is a rule at closure that attains these counts without being told which 79. It uses an offline table. Arithmetic certificates below.

## Why the widths must strictly decrease

Use any disjoint strips translating intervals of ranks by constants, with a unit cut on each orbit. Their image intervals partition the ranks as well. Any nonnegative fixed weight on each strip suffices. Start from every designated cut and follow the permutation until the next cut. Demand full coverage. On a first visit to a wider strip, align to its start, retaining the original offset, and follow its full width through translations until that width no longer fits. Close the frame, save the common exit and readjust by the offset. Reuse the frame on later calls. At equal widths a fresh strip is just a primitive in the current body. These are the strict rules from [the ledger](PLAN.md). Each aligned body applies to every offset from its starting strip. A saved translation is used only if the whole incoming interval fits.

Regard each first entrance to a declared frame D as a call from its parent, like every later reference. The body starts with D's own primitive. A root has weight one. Expand the resulting grammar from the paths. There cannot be a recursive encounter with a live definition on a covered exchange. Such an encounter would have to fit the nondecreasing active width back into its starting width. Equality means the same aligned interval returned to itself with no intervening cut. Similarly a walk at constant width cannot repeat the same aligned interval before closing. With the unit cuts, each successful expansion traces one of the original paths.

**Multiplicity lemma.** Every declared D appears exactly w(D) times in the expansion, where w is strip width. Every later call, like the first one, is from a strictly narrower parent.

Induct in the order of first primitive visits. If a strip is first encountered by declaring it, all occurrences of its primitive must be in that definition. Subsequent encounters are calls. Exactly w of its individual rows are covered, giving its multiplicity. If first encountered at equal width inside a parent, that parent already has the asserted multiplicity by induction. This one primitive inside it accounts for every row of the equal-width strip. It can never be separately declared or visited again. Unit primitives are immediate. These statements also imply the conservation equation

    w(D) = sum of widths of the parent calls to D in the short bodies,

counting root calls as one. The first term is positive and strictly less than w(D) by the opening rule. No later term can be as large as w(D). This proves the second assertion.

For a later copy of D, its donor is the **physical interval of D's first appearance**, including the first physical appearances of any nested definitions. Every hole inside it is a later call of some F drawn while D was active. Its direct parent has width at least w(D), hence **w(F) > w(D)**. Neither placement of the as-yet unbound paths nor length of the bytes copied appears in this proof. A reverse stack can be used for equal widths without adding any hazard.

There is also a strict ordering by raw length. The first primitive of D is distinct from every earlier copy in that interval. With expansion the inequality can be weak. Equal expanded lengths force the initial primitive of D to have zero weight. For valid RLE1 this is a zero count. The very next step in this direction is one of the preceding four literals and has positive weight. For equal expanded lengths that step must already be the first primitive of F. So the bit for initial zero weight strictly breaks all such ties, assigning F before D. The argument assumes that no provisional cut divides a quartet and its count. It is false in general for arbitrary nonnegative strip weights.

[Independent expansion and dependency audit](levels.hpp) over 61,830 complete random exchanges with 304,910 dependencies and 28,438 equal expanded lengths. [Measured counts](levels.txt) for the marked scan and the two [provisional placements](pivot.md). On the marked file all 1,969,838 declarations, including short definitions, have the exact multiplicity. Among 2,507,784 physical hole dependencies, 152,088 have widths with the same highest set bit and 22 have equal expanded length. Of 52 distinct definition-level equal-length arcs across all three orders, all satisfy the tie rule. [Attribute checks](attributes.cpp).

## Exact online schedule

On the stack keep a maximum M per definition, starting at zero. For a later long request update the current M with the stored level of its source. At close assign level 1+M to future long requests of this definition. Pass **M** up to the parent, not 1+M. Its first appearance contains only the requests inside, without an extra request to itself. By induction M is exactly the maximum predecessor level. No explicit dependency graph is needed.

This gives the longest-path level of every definition, hence an optimal schedule. The separate checker enumerates the actual intervening holes by their coordinates and confirms the stack result at every long request. In the marked order only two requests reach level 11. There are already 1,065,084 in levels one and two. A discovery that assigns the level also certifies a convenient physical property. Since their source and destination byte sets cannot conflict, commands within one level can be pushed onto independent stacks and popped in any order, even in reverse. Implementations using an overrun outside a destination would need their own justification.

## When one local decision must serve multiple appearances

Contract all vertices with the same allowed key in the dependency graph. Strict edges point from a needed copy to a later user. A cycle after identification makes a rule impossible. Otherwise longest paths in this graph give both a necessary number of levels and a sufficient assignment. This permits the complete benefit of prior advice about every input, subject only to equal observations inducing equal choices.

For (w,n) also consider a monotone rule in which a wider, no longer donor must be assigned no later than a narrower, no shorter one. Add weak edges for these comparisons, which cost zero instead of one. The implementation sweeps from greater width to smaller, breaking ties by increasing length. A prefix maximum over length gives all previous weak requirements. Confirm against the full rectangular grid on the union graphs and selected individual cases. For width alone under a monotone rule, each actual dependency forces a boundary strictly above the smaller width and at most the larger. Take the smallest available right endpoint, hit every interval containing it and repeat. The intervals which force the selected boundaries are disjoint, proving optimality.

[Advice prices](advice.txt) · [checked witness paths](advice_path.tsv) · [width packings](levels.log). For all three layouts together the graph before contraction has 1,691,577 vertices and 2,416,600 distinct edges. The same 38,052 width and expanded length pairs need **27** levels, or 50 with monotonicity. Even adding the exact raw length leaves 27. The entire landing interval, specified by width and starting rank at the end of the common translation, in addition to these lengths reduces this to 14. The bottom nine landing bits already reach 14. Three suffice for 16. With a different monotone (w,n) table per block, 16 always suffices.

## Recording the choice in one evolving bit

Give each key k a subset T(k) of levels. At any closure assign the least member strictly above M. If none exists the table fails. Induction gives the earliest possible schedule for these sets, so failure proves impossibility. Equivalently the successive keys on **every directed path** must fit, in order, into their allowed level sets. The forward implication is immediate. A failure of the greedy procedure traces back to a path by following any currently tight predecessor at each step. The placed levels on that path alone are the same.

For L levels an infeasible path gives a positive disjunction of availability entries. Suppose the first failure is at vertex m. Let the greedy matches before it be at d₁…dₘ₋₁, with d₀=0, dₘ=L+1. At least one vertex j of this path must permit some level strictly between dⱼ₋₁ and dⱼ. Otherwise no match can arrive before dⱼ by induction. This is at most L−m+1 entries, including the possibility of an empty contradiction. This distinguishes the observed greedy history from a table that can accommodate it.

[Construction](twoslots.cpp). An offline sweep chooses up to two slots per key. In descending width order the lower bound on each occurrence is one plus its largest already assigned predecessor. A necessary upper bound is L+1 minus the longest remaining path length measured in vertices. The larger slot is set to the largest of the lower bounds. Occurrences that cannot wait for that slot must agree on a common earlier slot. Try endpoints, midpoint and choices weighted by remaining path length. Another sweep constructs from the opposite end then reverses time. A final independent replay uses the ordinary least available member online, in every case.

[Table search results](twoslots.txt). Two slots suffice even at 11 levels for the union. One fails there even at 26. A choice that carries **one evolving bit** beyond key and table is therefore exact at 11. The maximum that decides this bit is still work. A trivial implementation retaining four level bits and no advisory dictionary might be considerably cheaper. In particular the 162,489-entry table achieving 11 with five low landing bits on the marked program would need 81,245 bytes just to store its nibble values, even with free indexing. The 38,052-entry version at 16 rounds needs 19,026 bytes just for a single value per key plus the extra choices, keys and lookup mechanism. These are counts for these literal implementations.

## How few keys really need the freedom?

Fix L=16 and use the marked layout only. A key is flexible if its assignments may differ among its occurrences. For a proposed set of flexible keys, keep each of their vertices separate and contract the others. A failed chain of 16 genuine edges in this quotient gives a necessary **set of repairs**. At every junction note whether the arriving vertex and the departing vertex are the very same declaration. If different, record their common key. At least one recorded key must be flexible. Otherwise every arrival and next departure still get equal times, forcing 17 different levels. This characterization is also sufficient with no restriction on how many values a flexible key may take.

[Search reduction](minor.hpp). When all keys are merged, 32,364 of the 800,190 distinct arcs can be in a violation. Count every sequence of genuine edges, allowing identifications in between. There are 1,229,929,047 such length-16 witnesses. For each key the number eliminated by making it flexible is computable using the path counts arriving at its vertices with each length and the counts leaving with complementary length. Multiply the two sums, subtract the sum of products at identical vertices. Strictly decreasing widths ensure each path has at most one junction at that key. A greedy largest reduction followed by deleting redundant choices gives 51. This is not optimal.

To get closer, assign nonnegative prices to keys. For each path charge a key only at a junction that changes the vertex. For each length and ending vertex, the least price extension uses either the same vertex or the cheapest earlier occurrence with the key's price added. Evaluate the reverse recurrence too. Joining the two sides produces many low-price witnesses without visiting all combinations. Require each witness set to have total price at least one and minimize the sum of prices, adding witnesses as needed. The integer version chooses keys. The solver is only a means of searching for the following finite certificates.

**Any number of levels at a flexible key.** [Upper list](keys16.ub), [lower lists](keys16.lb), [standalone replay](keycheck.py), [results](keys16.txt). Collapse the keys outside the exhibited 47, then assign earliest times. Maximum 16. For the lower bound split on key (10,66).

* If fixed, 101 path witnesses of total integer weight 3,058 need coverage. The maximum weight covered by any other key is 66.
* If flexible, consider 99 witnesses that cannot be repaired there. Their weight is 1,088, maximum per other key 24.

Both give at least 47 by rounding up. The checker reconstructs the junctions and weights using only indices into the original declarations and edges, independent of the search reduction, LP, rounding or path counts.

**One bit at a flexible key.** Consider two paths each of L genuine edges, changing declarations at the same key k. The first arrives there at declaration m after h edges and departs from x. The second arrives at y after a edges and departs from **m**, with h<a. Suppose all other changes preserve time. Then

    time(x) ≤ h < time(m) ≤ a < time(y).

This would require three options at k. The union of the other changed keys is therefore another necessary repair set even if k itself is flexible. It has a different logical origin than a single long chain.

[Certificate](binary16.tree) · [checker](bitcheck.py) · [receipt](binary16.txt). Branch on whether a given key is flexible. At each leaf use a collection of positively weighted witnesses which cannot be satisfied by the already selected keys. Ignore already excluded keys in computing the maximum coverage per remaining choice. Include the cost of all already selected choices. All 31 leaves force at least **48** flexible keys. There are 356 distinct witnesses in the proof, two of the new kind. All comparisons at replay use integers.

[Upper table](binary16.schedule) of 48 width, length, low, high tuples. Compute fixed advice for every other key by processing wider keys first. Give the fixed key the largest of its incoming earliest requirements. For a flexible key assign its first legal choice separately to each occurrence. This generates a fixed table plus the public pairs. Now replay the ordinary online rule at closure in actual discovery order on every block. Only 3,241 of 563,859 declarations see paired options. Of these, 79 take the higher one. No occurrence list or assignment bits are supplied on that second pass. The checker uses the explicit dependency graph for its maximum. The stack construction obtains the same maximum during the actual walk.

For **this specified set** of 48, at least 79 must take the higher level, even allowing arbitrary changes to the slot values. [Short proof replay](bitdebt.py). In the quotient that keeps these declarations separate, the longest path ending at i sets its earliest possible time. Likewise the path starting at i sets the latest bound. Within a key the lower option cannot exceed the smallest latest bound, and the higher one cannot precede the largest earliest time. This forces 77 higher and 117 lower choices. Temporarily give every remaining occurrence the lower choice. A violating chain must change the choice at some optional endpoint of an identification inside the chain. Free those endpoints entirely and look again. Two such chains have disjoint sets of two and three possible endpoints, so two more high choices are necessary. This does not minimize changes relative to an arbitrary preferred value per key.

[Integer bounds on the other budgets](bandproof.txt). At 11 levels on the marked lap, even allowing every flexible key any number of levels, **609 to 756** keys must be released. Across all three orders at 16 levels the analogous range is **195 to 265**. The lower numbers use weighted paths alone, the upper numbers actual assignments with verified edges. The ranges remain open. Achieving these round counts by the direct stack maximum is easy. Requiring the same answer whenever two chosen attributes coincide creates the difficulty.

## Scope and replay

The graph knows the effects of long repeats and the ordered constraints on the physical copies. Its rounds grant a completed early service, concurrent execution within a round, and advice when specified. The result does not cover algorithms that change sources, partially read a still open donor, interleave the original route with actual copying, or alter what constitutes a primitive. It has no units of seconds.

    ./levels.sh && python3 levels.py
    ./attributes.sh && ./advice.sh && python3 advice.py
    ./choicelevel.sh && ./twoslots.sh && python3 twoslots.py
    python3 keycheck.py
    python3 bitcheck.py
    python3 bitdebt.py
    python3 bandproof.py

The last four commands require only the regenerated attributes.bin and the committed certificates. They use Python with NumPy. To also repeat the searches see [recipe](reprice.sh). These use the copy of HiGHS in SciPy 1.17.0. A different search order can give different optimal solutions.
