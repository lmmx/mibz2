# How many forward ranges must the reader see?

Independent foundations inquiry, 12 December 2026. [D's one rendering](https://github.com/lmmx/mibz2/blob/ece864ec2f2e1cb136b04d94f495bb9ad0d90455/research/composition-probes/deferred-placement/README.md) and [price of checks](https://github.com/lmmx/mibz2/blob/e78dad843/research/composition-probes/deferred-placement/GEOMETRY.md) raise a question about *successive physical addresses*. Separate three ways in which this matters.

* Given both of the actual orders but still withholding the choice, **6,212** forward contiguous reads are necessary and sufficient over the 233 changed blocks, down from 11,256 and 11,524 in starting-row order. A single majority bit learned in advance changes the exact answer to **6,135**. The new [96-switch cases](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md), if reduced to their two demonstrated orders, have another exact formula and require **4,897**.
* Even a reader that can start an eight-byte load at any address may be forced to assemble the word from more than one range. In the original experiment the minimum such count, summed over the worse order on each changed block, is **4,750**. If we require the range optimum too it is **4,882**. One obstruction is a compulsory closed loop of byte addresses. All ranges, minima and information claims here are at the level of individual cells written once and read in order. All three sets of layout witnesses were checked. On the original supplied pairs the full streams, block CRCs and reader folds replayed across both orders for the symmetric and two majority layouts.
* If instead **lengths** are uncertain and the producers and reader all go forward, there is a tradeoff about which knowledge buys fewer reads. The price with a budget of J ranges, k writers and B cells filled to capacity is $(k-1)\log_2 B-\lfloor k/2\rfloor\log_2 J+O_k(1)$ common advice bits. There is also a formula with slack and an exact finite result for two writers.

As in [Address](../address/README.md), the models price particular information and placement obligations. No elapsed improvement is inferred. In particular, the first two answers give away a great deal of information, including the two routes and the decomposition into interchangeable pieces. This is a study of what we should want to know and when. The original experiments remain the source of the observed controls. Section numbers refer to the independent working record.

## 119. What if the charge is successive physical reads?

Read D's [pieces experiment](https://github.com/lmmx/mibz2/tree/ece864ec2/research/composition-probes/deferred-placement) and the [fixed-weight result](https://github.com/lmmx/mibz2/blob/6d091fe6e/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-independent-tile.md). The two are complementary. Even full early knowledge of lengths need not place the answer under a late order. Reconsider D's actual two-choice pairs, one rendering each. How many successive ranges are even in principle needed? This question is different from counting intervals of *writers*.

Use unique cell identities. A written cell used once may not be substituted by a different equal byte. One copy only. Reading is a sequence of increasing contiguous physical spans in the order of the answer, no transposition by the reader. Any positive piece lengths, placements of arbitrary individual cells and also gaps, so the negative claim includes fragmenting any piece in any way. If two possible streams have d different outgoing links each, each needs one plus the number of its failed adjacencies in physical order. The sum of the two failed counts is at least d by capacity. Thus the larger number of reads is at least $1+\lceil d/2\rceil$. Any physical separation of internal common adjacencies cannot improve this bound. Here d is exactly three times the number t of selected triples, between 27 and 78 on the supplied pin witnesses.

Look first for an even number t of triples. In the original path, the alternate replaces the incoming edges of each triple by a cyclic permutation of their destinations. Keep exactly half of the switches and leave all other edges. If the traversal remains one path this solves the problem exactly. For t odd keep the floor of half, again requiring one path. On one remaining triple, a destination x has an alternate y occurring strictly later in this **new** path. This follows because a cyclic shift cannot move all positions backwards. Write the path as A B C with x first in B and y first in C. The segments are nonempty since no switched destination is the primary. Store B A C instead. This removes two original links and adds one alternate and one link to the primary from B's end, outside both orders. Each now loses exactly $3\lfloor t/2\rfloor+2$ links, attaining the lower bound. The stored order need not start with the primary.

The missing premise is a subset of the desired size that still yields one path. Check on *all* supplied cases. Also check every other size. When they exist the entire Pareto frontier is known by a matching argument and the same cut.


### Exact result on the two stored witnesses

reader.hpp and test_reader.cpp, reader_0.csv. All 233 nontrivial blocks admit single paths for **every** switch count. A direct traversal tests masks in increasing numerical order at fixed count. Only 14,137 masks tested in total, maximum 1,298 per block for the whole suite of counts. This is a search on the supplied cases. Existence and search cost on arbitrary switch sets are left open.

Over these blocks $t$ ranges from 9 to 26, totalling 3,945 switches on 12,068 pieces. Every rendered piece had positive length and the shortest has one byte. The optimum per block for both alternatives is $1+\lceil 3t/2\rceil$, from 15 to 40. **6,212 physical reads** in either choice over the changed blocks, versus 11,256 and 11,524 for row order. There were 5,228 and 5,241 physical seams inside an eight-byte word. As usual no reset until block end. For 198 other blocks add one read each to either total.

The test uses D's [selections](https://github.com/lmmx/mibz2/blob/ece864ec2/research/composition-probes/deferred-placement/selections.tsv) on the original pin, supplied entropy (see Reproduction), and dense recovery of the path and cuts. It rebuilds both permutations. It parses and expands RLE1 **within** each piece directly into the proposed layout. It joins physically adjacent slices in each proposed consumption, computes CRC and the reader fold across the slices, and writes both total streams. All block CRCs match. Fold sums 9775254206421024466 and 5170300617206174751. The two full streams match the expected SHA-256s from [D's script](https://github.com/lmmx/mibz2/blob/ece864ec2/research/composition-probes/deferred-placement/verify.sh). The original also compared bytewise with libbz2. Optimized and ASan/UBSan builds agree throughout. This counts forward contiguous ranges, not hardware reads or misses. No claim of elapsed gain or of economical early availability. The lengths for this example are fixed and the decoder knows the *family* of both orders, including their cuts. Only the actual member is allowed to be late.

### All efficient pairs of costs

Subtract one from each number of reads. At a block with t switches the full nondominated frontier, allowing fragmentation even at individual cells, consists of
$$
 (3s,3t-3s)\quad(0\le s\le t),\qquad
 (3s+2,3t-3s-1)\quad(0\le s<t).
$$
The constructions above realize all these points. For the lower bound consider the physical successor edges on distinct labelled **cells**. There are at most $B-1$. The two targets have $B-1-d$ shared edges. To make total excess exactly d all of these shared edges must be present, every physical edge must belong to the union and there can be no gaps. The same endpoints are then forced. After contracting the shared chains, the conflict edges split into disjoint alternating length-six cycles in the bipartite graph of departures and arrivals. A perfect matching on each takes all three links of one order. Hence both costs must be multiples of three. The two integer restrictions, sum at least d and divisibility at equality, give precisely the asserted lower envelope. The construction for one outside edge changes the first physical piece as necessary. If all writers are free none of this depends on the assignment of cells to writers.

## 123. Two obligations on the same reader

D asks how many physical ranges remain necessary when verification can combine across ranges but the consumer needs complete words in order. If a carry register is allowed, §119 applies literally. There is a different question if the reader wants to *load* each full word directly, from contiguous but possibly unaligned addresses in one fixed layout. What is the smallest number for which this is impossible? Word assembly counts here mean the word **does not** have that layout. No count is charged on the last zero to seven bytes. This question is independent of the machine instruction used to make up a word, including any unused parts of adjacent loads or SIMD shuffles.

Use D's original two orders with triples. Take the worse of the two costs on each changed block separately. Then sum over the 233 changed blocks. Here are the exact optima. For the assembly-only optimum the last column gives a particular set of witnesses, with **no** claim it is optimal on that column.

restriction | least worst number of assembled words | worst number of ranges in a witness
---|---:|---:
unrestricted single placement | **4,750** | 6,748
attain smallest possible number of ranges | **4,882** | **6,212**

Thus **96 blocks have incompatible optima**. The penalty in assembled words at minimum range count is zero, one, two, three or four on 137, 67, 23, 5 and 1 blocks respectively. The row-order control requires 9,623 and 9,833 assemblies in the two streams separately (not a sum of blockwise maxima). Two joins inside a single word can require just one assembly. Most full words in this experiment are unequivocally direct loads. Saving hundreds of assemblies alone would be a very weak explanation of a large time improvement.

### A covering problem with an extra condition

Each full eight-byte word demands seven particular directed adjacencies. Make a bipartite graph. One part indexes words of the first reading and the other indexes words of the second reading. Join two words when their requested adjacencies disagree at a departure or at an arrival. Any layout's set of assemblies is a vertex cover. Conversely, remove all words in a cover. The remaining directed requirements are a partial injective map. If they contain no directed cycle they can be completed to a physical line by concatenating paths. Every cycle of length at least two is an obstruction. Thus the characterization is exact even with arbitrary fragmentation of the writers and even with freedom to change every address.

In the paired data each conflicting edge comes from a **piece join**. All internal edges have at most one possible successor and predecessor. So the lower bound can be calculated without looking at most of the cells. Enumerate all inclusion-minimal vertex covers in each connected component using subsets of the smaller colour class. The other side required is the neighbourhood of its omitted subset. Keep only minimal results. Combine by ordinary two-cost addition and discard dominated costs for the lower bound. Nonminimal extra assemblies might still break cycles, and incomparable or even dominated *choices* at a fixed budget must not be discarded when testing feasibility. Enumerate all minimal choices in the budget rectangle, using cost domination only to bound how much budget is needed at the other components.

For a selected cover, temporarily keep every internal piece adjacency and all required joins. Any resulting cycle of pieces needs a broken edge. If it is a join, charge every still-direct word requiring that join. Inside a piece test edges near both ends, and a full eight consecutive edge positions away from those ends if available. This suffices since the phase requirements repeat in the interior, out of reach of the words in the cover and of the final partial word. The checker tests the first and last 24 positions. A surviving word lives in only one component of the temporary partial permutation, so these extra charges on different cycles never share a newly removed word. Splitting at one chosen internal edge of a cycle is always allowed. It is enough to find witnesses at the lower bound, or separately certify an obstruction.

**The conflict bound misses by exactly one.** Summed lower 4,749. Only block 52 requires more. It needs 22 on the worse reading. Its minimum total cover size is 42, so to fit 21 on each reading the two cover sizes must be precisely 21 and 21. All 24 such choices force a cycle of required adjacencies. A second test imposes the seven edges of every remaining full word on the *individual cells* of this block, then squares the successor function through more than the full number of bytes. In each case a cycle survives. The shortest of the 24 cycles witnessed by the test contained 22,195 byte identities. Imposing only local fan-in and fan-out inequalities would be wrong even on the actual cases.

### Exact cost among the layouts attaining the range bound

Even t forces whole switches at exactly half of the triples by §119. For odd t with d=3t the sum of losses is at most d+1. A missing common edge costs one and also forces a spare physical adjacency, costing one more, since at most d of the nonshared edges can be kept (they have just d sources). Thus all common edges survive. Equality with d is impossible by divisibility. The physical order must take exactly d−1 edges from the differing choices and have one edge outside the union, or a gap playing that role. One alternating six-cycle loses a single match, since each component has an equal number of departures and arrivals. All but that cycle are wholly matched. Necessarily $\lfloor t/2\rfloor$ complete switches change and the incomplete one uses one link of each reading. There are three ways in that cycle to take one edge from each matching without conflict. These cases exhaust the possibilities, even if fragmentation inside pieces was allowed at the outset. Reject sets containing a closed chain. Any two open paths can be concatenated.

Enumerate those choices while accumulating the sets of words affected by each missed adjacency on each side. Prune by monotonicity once the worse count cannot improve a feasible result. Stop a block at the optimum from the unconstrained calculation if reached. This is the integer search in joint_reader.cpp. As an independent numerical calculation, address_audit.py places binary variables on directed piece joins and words needing assembly. Impose indegree and outdegree at most one, a word variable whenever one of its joins is not chosen, and the two range budgets when used. For the joint case, if a cheaper solution contains a directed cycle, forbid that simultaneous choice and solve again. All optima agree. The audit also checked both sets of witnesses at all **209,691,304** individual byte addresses. Integer search and explicit witnesses are the evidence for exactness, irrespective of floating point solver tolerances.

These numbers concern prescribed logical identity. If a reader can replace bytes by equal bytes in different places, compute a word from aggregate information, read in a different order or skip visiting addresses altogether, it changes the problem.

## 121. How many of the late choices must be early?

Use one independent bit per changed block of §119. Each bit prescribes the block's reading order. Assume a free public description of the family, including lengths, and arbitrary knowledge of their *actual* values when choosing a common **advice** word. On this word alone, every piece can be rendered at addresses consistent with the word before learning any more about the actual choices. The reader learns them all. As there is only one instance of each output cell, it can only take its cells from those addresses. Count a new range at each new block. Allow layouts across block boundaries, holes and arbitrary interleaving. Restricting locations to any one block can only improve the attainable excesses in §119, so all lower bounds continue to apply. Concatenating block layouts realizes every upper bound.

If each block i must respect a prescribed cap $J_i\ge1$, the exact number of advice bits is
$$
 \#\{i:\ J_i<1+\lceil d_i/2\rceil\}.
$$
The projection on any such coordinate of any one-advice class must be a singleton. Conversely disclose those bits and use the corresponding exact order, leaving the symmetric construction everywhere else. Of the 233 choices this requires 70 bits at 28 ranges per changed block, 36 at 32, 8 at 36 and zero at 40. With no penalty on a large number of forward reads, the whole disclosure can be late.

### Exact zero to one bit threshold under an aggregate cap

Now bound the **sum** over changed blocks, subtracting the unavoidable 233 first ranges. The sum of $d_i=3t_i$ is $W=11835$. No advice is possible exactly from 5,979 excess reads on up (6,212 total), since the worst late decision can be made separately at each block. A single advice bit permits exactly **5,902** excess in the worst case (6,135 total), improving even on disclosing the single most expensive coordinate.

To attain it use the two balanced layouts on even $t_i$ (in fact use the same half-switch layout twice). On the eight odd $t_i<13$ cases keep the two orders tied by the single wasted edge from §119. On each of the remaining 115 odd cases, take $s=(t_i-13)/2$ entire switches in layout zero and $(t_i+13)/2$ in layout one. The sum of the two losses on each such block is $d_i$ and their difference in magnitude 39. Simply disclose which of these two readings has the strict majority among these 115. The larger correctable difference in votes only helps. The worst excess is
$$
 (11835+8-39)/2=5902 .
$$

Here is a small integer certificate for optimality. For any one layout choose a dominating point (possibly itself) on the §119 frontier for each block. The costs after subtracting the 233 are of the form
$$
 (W+C+3\sum_i \sigma_i v_i)/2,\qquad
 0\le v_i\le t_i,\qquad C=\sum_i [v_i\not\equiv t_i \pmod 2].
$$
Here $v_i$ are integers and each sign can be chosen either way by the reader's actual request. This follows by taking sum and difference of the two frontier losses. Pair each full choice vector with its complement. Below $W/2$ a layout serves at most half the vectors. To cover them all by two layouts each would have to serve exactly half and in particular at least one of **every complementary pair**. Thus if
$$
 \max_v (3\min_{\sigma}|\sum_i\sigma_i v_i|-C)\le31
$$
any two layouts require worst excess at least $(W-31)/2$. The maximum in this inequality is exactly 31.

For the upper certificate take the t's in descending order. Store a subset of the integers −26 through 26, initially just 0, with cost 0. For the next t branch on all $0\le v\le t$. Replace the subset S by $((S-v)\cup(S+v))\cap[-26,26]$ and add the parity cost. It is nonempty and symmetric. This restriction **can only increase** the final minimum absolute value, which is safe. Discard a state if a stored subset of it already has at most its cost. Every common continuation preserves inclusion and adds identical costs, so no possible larger maximum is lost. In two_layouts.py at most 116 states survive at any step. Maximum 31, achieved by gap 13 with cost 8. This bound is finite and uses the actual list of t's. It does not assert that the best discrepancy formula has a fixed value on arbitrary data.


### A total allowance J for general excess and arbitrary layout freedom

At h independent binary choices, let $d_i$ be the number of **different successor edges** in each order absent from the other. Identities include every individual cell. Let
$$
 V(x)=[z^x]\prod_{i=1}^h(1+z^{d_i}),\qquad B_J=\sum_{x\le J}V(x).
$$
A complete endpoint layout chooses one of the two orders in every block and stores it contiguously. It covers exactly $B_J$ of the $2^h$ vectors. A general advice value can cover at most
$$
 U=\min\left(2^h,\min_{a>J}\left\lfloor
 \frac{\sum_{x<a} (a-x)V(x)}{a-J}\right\rfloor\right)
$$
vectors. The inner minimum may take integer a up to $\sum d_i$; on intervals between consecutive integers the ratio is monotone or constant, with limiting outside bound $2^h$.

Indeed for each advice and each i the two excesses have sum at least $d_i$ by the physical adjacency bound. Lower them if necessary to nonnegative numbers with sum $d_i$. Average the convex decreasing function $(a-x)_+$ at the total excess over all vectors. Given the other coordinates, the sum of this function at the two possible values is maximized at endpoint choices with losses $(0,d_i)$ or its reversal, by convexity. Successively do this at each coordinate. Every covered vector already contributed at least $a-J$ to that sum. This proves the bound *even when fragmented layouts can be more successful than every endpoint layout*. In particular it would be unjustified to use $B_J$ itself as the upper bound on a class.

Thus the number of bits is at least $\lceil\log_2(2^h/U)\rceil$. There is a cover by at most
$$
 \left\lceil(2^h/B_J)\ln B_J\right\rceil+\lfloor 2^h/B_J\rfloor
$$
endpoint layouts. Choose the first summand's number independently uniformly at random, leaving expected uncovered count at most $2^h/B_J$ by one-point symmetry and the exponential bound. Add one layout per uncovered vector. This is an existence estimate, not a recommendation to enumerate the codebook. Taking $a=J+1$ shows $U\le(J+1)B_J$, so the resulting bit count is known within $O(\log(h+1)+\log(J+1))$ even without any additional information. E.g. with equal fixed positive d and a fraction $0\le c\le1/2$ of the full hd excess, the cost is $(1-h_2(c))h+O(\log(h+1))$ bits by binomial estimates, where $h_2$ is binary entropy.

early_reader.py uses integer bounds and also compares with disclosing a subset outright or two complementary endpoint orders. See advice.csv. The cap counts *total reads on the changed blocks* below.

reads | bits necessary at least | bits sufficient at most | disclosing coordinates only
---:|---:|---:|---:
233 | 233 | 233 | 233
1,233 | 136 | 144 | 181
3,233 | 45 | 53 | 99
4,233 | 20 | 29 | 62
5,233 | 6 | 14 | 29
6,135 | 1 | 1 | 2
6,212 | 0 | 0 | 0

The last-but-one row uses the discrepancy certificate in addition. Every cap less than 6,135 requires at least two bits. All rows charge advance advice, not the lengths, order and masks that have to be acquired and acted upon. The initial choice of one of two alternatives per block is a thought experiment on actual witnesses. This does not assume that there really are 233 free bits in a physical scanner.

## 122. The newer 96 decisions, restricted to the verified pair

In [the new experiment](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md) the original and one other verified order differ by **t disjoint transpositions** of the destinations of links, with no three-cycles. Primary is never a switched destination. The number t is even, since the two completed permutations with the final edge to primary are cycles of the same length. Here is the exact answer for *any* such pair. No test of a subset-existence premise is needed.
$$
 \boxed{\ \text{minimum worst number of forward reads}
        =1+t+[t\equiv2\bmod4]\ } .
$$

Contract common edges. From the first path, with the remaining switches marked as chords between paired starting points, some two chords must cross if any are left. Otherwise an innermost chord has no endpoint of any other remaining switch between its two endpoints. Flipping it would create a separate closed circuit never touched by another switch, contradicting the required final path. Flip two crossing chords. This always leaves one path. The first flip would have separated a cycle from the path and the second exchanges the successors of a vertex on the path and one on that cycle, joining them. Continue. Thus **every even number** of switches, from none to all, is attainable while preserving one path.

If t is divisible by four take half the switches. The shared-adjacency lower bound of §119 gives the result. Otherwise equality with that lower bound would require a perfect matching in every alternating four-cycle, so exactly half of the switches, an odd number, would have been made with all common edges and both endpoints retained. Impossible by parity. Take $t/2-1$ complete switches. At one remaining chord again change A B C to B A C. This loses two original edges and gains one alternate edge, resulting in excesses t and t+1. The lower bound is attained.

In [pivot.tsv](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.tsv), $\sum t=4556$ with 108 blocks at two modulo four. The success criterion is the sum over changed blocks of the worse number at each block (independent choices). Thus 4,897 forward ranges are necessary and sufficient. This computation uses the published switch counts and the theorem. It uses the pair, not all $2^{96}$ alternatives, and is different from the byte replays in §119.

### The observation needed by the reader

These counts permit immediate consumption of contiguous unaligned words with a register for up to seven carried bytes at a genuine gap. A latch that permits crossing a range boundary without changing the physical load would change the unit of measurement. If each borrowed word has to be present as one contiguous load with **no** register assembly or copy, take the union of all required within-word successor edges, including any tail edges that must also be contiguous. Feasibility is exactly that the union is a set of vertex-disjoint directed paths including isolated vertices. Necessity holds because physical succession is such a system. Sufficiency follows by concatenating the paths. In particular two different compulsory successors of a cell already make this impossible. This criterion allows arbitrary unaligned loads. If each such load must also start at the same alignment, a common address modulo word size for each cell becomes necessary. Changes of mod-eight position are evidence against that stronger service. Counts of checks per slice in [D's geometry note](https://github.com/lmmx/mibz2/blob/e78dad843/research/composition-probes/deferred-placement/GEOMETRY.md) concern yet another service. Combining verification across ranges does not change which **addresses** have to be read in this model.

## 120. Physical reading can reverse the information law

Specify what is unknown to the writers. The answer in §119 assumed arbitrary layouts and two known permutations with a late choice. The following version prices uncertain extents instead. It is a continuous tradeoff between a price for information and a price for ranges, including charges that would be missed by bounding the number of intervals in which each writer's cells lie.

### Online in the forward direction

As in the [address argument](../address/README.md), k≥2 fixed simultaneous producers have positive lengths $x_i$ summing to B. There are $B+s$ addressed cells in a line with $0\le s\le B$. Each producer must write its units **in their logical order** before learning how far it gets. With common advice fixed, the address of the jth unit is fixed whenever that unit is reached. There is no subsequent move or interaction with another writer. All the units remain live. Reading is the concatenation of the k producers' words in fixed order by **at most J forward contiguous ranges**, $1\le J\le B$. No skips within a read and no overlaps. The reader can be told the actual addresses after writing for free. Charge only the minimum common address advice, in bits, needed by the simultaneous writers.

Let $h=\lfloor k/2\rfloor$ and $g=s+1$. Up to additive $O_k(1)$, the answer is
$$
 \boxed{
 (k-1)\log_2 B
 -\min(J-1,k-1)\log_2 g
 -h\log_2\min(J,1+B/g)
 } .
$$
In particular with no slack and $J=B^\theta$ the coefficient is $k-1-\theta\lfloor k/2\rfloor$. Allowing a writer's stream to be *generated backwards* eliminates this effect at full occupancy, since paired producers can then grow towards each other with the whole result readable in a single range. Knowing one's own length beforehand also changes the law.

#### Converse

In a nonempty advice class let $M_i$ be writer i's largest length. Its full address list of length $M_i$ consists of at most J forward intervals, by considering a vector attaining this maximum. These lists are injective individually. They may intersect one another. Put all their segment start addresses and the one-past-capacity sentinel in a set U of size at most $kJ+1$.

For any vector in the class, the cell y holding the last unit of i lies between $u-g$ and $u-1$ for some $u\in U$. In fact proceed physically forward from y to the very next occupied cell, or the sentinel. There are at most s holes. If there is a next occupied cell, its preceding unit in the stream of its owner cannot be its physical predecessor, since we just saw a gap or a final unit. Thus it is one of the segment starts. Since the full list is injective, the possible lengths of i number at most $\min(B,(kJ+1)g)$.

Use the anchor proof of the [address argument](../address/README.md). Some vector a has at least half the class gaining length over a in at most h coordinates. Specify which these are and their new lengths. For every other producer the new cells form a subset of its old cells. Remove the new gainers' claims from those old disjoint sets. The numbers of cells remaining empty in them, each at most s, recover all the other lengths. Their sum is already fixed. With r gainers the count is bounded by a constant times
$$
 \min(B,(kJ+1)g)^r g^{k-r-1}.
$$
Thus the class has size $O_k(g^{k-1}\min(J,1+B/g)^h)$.

If J<k, at most J−1 producer boundaries can have a discontinuity in the actual read sequence. At every other boundary from i to $i+1$, the last address of i is one less than the first of $i+1$, which is fixed throughout the class. That fixes $x_i$. Choose the exceptional boundaries and each corresponding length in $O_k(g)$ ways apiece, and use the total to find $x_k$. This gives $O_k(g^{J-1})$ vectors. Divide the $\binom{B-1}{k-1}$ possible demands by these class bounds and take logs. This proves the lower bound including for s=B where $g$ slightly exceeds B.

#### Construction

For J≤k, take J consecutive groups of writers. Give all lengths except the last within each group. Round up the first J−1 group totals to multiples of $\lfloor s/J\rfloor+1$ and give these rounded totals. The last group gets the remaining capacity. The actual addresses of all starts within each group are now known. Use one range per group. This gives $O_k(B^{k-J}(1+B/g)^{J-1})$ advice values. For k<J<4k simply use the construction for k.

For J≥4k, round each writer's length up to whole chunks of $g'=\lfloor s/k\rfloor+1$ cells. The sum T of rounded lengths in chunks has at most k+1 possibilities given B and $g'$. No more than s cells extra are used. Form consecutive pairs with one last singleton if necessary. Tell their rounded totals in chunks, costing at most $O_k((1+B/g)^{\lceil k/2\rceil-1})$ choices including T. Allocate consecutive physical regions accordingly.

Let $c=\lfloor J/(2k)\rfloor$, $L=\lceil T/c\rceil$. For each pair also tell the right writer's rounded chunk count **modulo L**. This has at most $O_k(1+B/(gJ))$ possibilities. The left writer starts at the left and writes forward. The right writer first uses the known residual number of chunks at the far right, if any, then uses groups of L chunks each, stepping left between groups but always writing forward *inside* a group. It can start each group at a known address without knowing how many more it will require. The padding of its last chunk is simply never written. There is no contact between these writings. A singleton writes forward. Each right writer takes at most c+1 ranges, each other writer one. This fits J. The total count of choices matches the formula after taking logs. All address calculations take constant work per group or writer with elementary integer arithmetic.


### Exact finite answer for two forward writers with no slack

For k=2, s=0 and all B−1 possible positive splits, the least number of advice **values** is
$$
 \left\lceil \frac{B-1}{\max(1,2J-3)}\right\rceil .
$$
The additive constant inside the denominator is real. Two forward reads are as restrictive as one.

Suppose a single advice value covers c≥2 splits in increasing order of the first length. There is one nonempty fixed left prefix A, one nonempty fixed right prefix Z, and p=c−1 other nonempty sets $U_1,\ldots,U_p$ gained by the left in turn. These are exactly the sets relinquished by the right by prefix compatibility and full occupancy. Thus the logical sequences of cells at the extreme splits are of the form
$$
 A,Z,U_p,\ldots,U_1\quad\hbox{and}\quad A,U_1,\ldots,U_p,Z .
$$
Within the U's the orders could differ. The p+1 directed joins between sets in each extreme are all absent from the other. Hence the larger number of reads is at least $1+\lceil(p+1)/2\rceil$. For odd p equality would force identical internal orders, preservation of every internal join and all physical edges in the union, as in §119. Contract the sets. A must be first and must address either end of the line $U_1,\ldots,U_p,Z$. Thereafter only the **whole** route from that end is possible, precluding the balanced loss. Thus for either parity the bound is $2+\lceil p/2\rceil$.

Conversely store the order for the middle split, say $A,U_1,\ldots,U_v,Z,U_p,\ldots,U_{v+1}$ with $v=\lfloor p/2\rfloor$. Choose the same forward order inside each set for both writers. Addresses of successive units in each producer are now prefix-compatible. At split j with $j\ne v$ exactly $1+|j-v|$ joins are lost, from moving $|j-v|$ sets from one side to the other. The worst reaches the bound. Any set of the allowed size therefore works as a class.

## Reproduction

From this directory. Python 3.11+, GCC with C++20. NumPy required for the byte-address audits and SciPy with MILP for the independent numerical check. The exact combinatorial programs need neither. The layout file generated by loop_words.py gives physical positions as a list of piece/begin/end triples. The physical reads and assemblies are verified by following the byte identities. The first run below needs only the observations included here.

~~~sh
set -eu
d=$(mktemp -d)
python3 -B forward_checks.py
python3 -B two_layouts.py reader_0.csv
python3 -B early_reader.py reader_0.csv > "$d/advice.csv"
cmp "$d/advice.csv" advice.csv
python3 -B loop_words.py reader_widths.tsv > "$d/layouts.csv"
cut -d, -f1-12 "$d/layouts.csv" | cmp - words.csv
python3 -B check52.py reader_widths.tsv
g++ -std=c++20 -O3 -Wall -Wextra joint_reader.cpp -o "$d/j"
"$d/j" reader_widths.tsv "$d/layouts.csv" > "$d/joint.csv"
cmp joint.csv "$d/joint.csv"
OPENBLAS_NUM_THREADS=1 python3 -B address_audit.py reader_widths.tsv "$d/layouts.csv" "$d/joint.csv"
~~~

The forward layouts passed 107,005 small cases, 2,000 further cases up to 1,199 cells and a check of the converse on arbitrary maximum address lists over 91,064 nonempty class caps. The two-writer extremal test examined all 409,110 physical orders in the unit-set endpoint test through p=7. The integer discrepancy certificate prints 26, 31, 13, 8, 116 for window, score, gap, parity cost and peak retained states. The byte-position check verified each layout against both readings. The solver needed 221 cycle exclusions in my numerical repeat. This number can depend on the solver.

To reproduce the observations and re-render both original streams, set BASE to an **absolute** checkout of b292a2add4cf6718ae054369fb510fead4fc6c84 and WIKI to the original compressed copy, SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915. Linux, little-endian, Rust 1.90.0 here. The dselections.tsv file is exactly D's. The observation is the trusted binary entropy tape used in [Interruptions](../interruptions/README.md#reproduction), not a saved decoder result.

~~~sh
set -eu
d=$(mktemp -d)
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$BASE"}
EOF
cargo build --release --manifest-path "$d/Cargo.toml" --target-dir "$d/target"
"$d/target/release/observation" "$WIKI" >"$d/entropy"
git show ece864ec2f2e1cb136b04d94f495bb9ad0d90455:research/composition-probes/deferred-placement/selections.tsv >"$d/dselections.tsv"
g++ -std=c++20 -O3 -Wall -Wextra reader_widths.cpp -o "$d/w"
"$d/w" "$d/dselections.tsv" < "$d/entropy" | cmp - reader_widths.tsv
export WORK="$d" RESULTS="$d"
bash reader_check.sh
for s in 0 -1 1; do cmp "$d/reader_$s.csv" "reader_$s.csv"; done
bash reader_check.sh -san
for s in 0 -1 1; do cmp "$d/reader-san_$s.csv" "reader_$s.csv"; done
~~~

In reader_0.csv the column mask gives the selected switched triples in selection order before an optional rotation. For odd cases the checker makes the first eligible rotation in piece index order. The signed CSVs use the two majority layouts. In this small census the script does repeated verification and emits large temporary files, and has no standing as a decoder benchmark. All evidence uses one copy. Independent repeated copies provide no early information in these models.
