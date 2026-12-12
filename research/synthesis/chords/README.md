# Projection onto chords of an ordered network

Independent synthesis, 12 December. [Question](STATE.md) · [Construction](network.hpp) · [Proof checker](test.cpp) · [Spectrum checker](spectrum.cpp)

The order and spelling problems share a smaller domain than the full set of induced phrases. Choose a spanning tree of overlaps. The chords left over are **already the ordered vertices of the next problem**, before we know any of the new paths. The noncommutative products on that tree have endpoint potentials, also available before we know any paths. We can even remove one more arc on a cycle per tree. The same geometry is available again, with a deterministic bound at the scale of the [gap spectrum](https://github.com/lmmx/mibz2/blob/1448ffb7d/research/foundations/connection-halving/README.md). The price in actual instructions for the graph construction here rules it out as a kernel.

## Data and problem

V vertices, E directed arcs of positive integral widths, including a protected arc of width one. Order the outgoing and incoming lists separately at each vertex. The sums there agree and are positive. An input slot at local offset i departs at exactly the same offset in the outgoing list. Taking an arc spells its label and delivers the corresponding slot at the other end in increasing order. The total mass N is the sum of arc widths. From the arrival of the protected arc, spell one lap including that arc last. Assume the slots form one orbit throughout the theorem. For the split graph, separate each vertex into an out copy and an in copy. Assume this bipartite graph is a pseudoforest, with at most one undirected cycle per component. Count multiplicities throughout.

For BWT inversion isolate the step arriving at p by cutting its L run into at most three pieces, one a singleton. Get the F intervals by histogram and stable counting. Make one vertex for each resulting translation strip i from F to L. These are the forward steps of the inverse. Scan the two partitions in order. An overlap of Lᵢ with Fⱼ gives an arc i→j with that width and the letter of i. Protect the arc of the singleton. Its arrival in j has exactly the offset of p. Each edge of the split graph exhausts at least one endpoint in the interval scan, so this graph starts as a forest. From here on omit all global strip and rank orders.

## Project one stage

Choose any undirected pseudoforest of arcs excluding the protected one. Remove those arcs. K unselected arcs remain. Each becomes a vertex of the next problem with precisely its old width. On that vertex slot x means **just after** taking slot x of its old arc. The next step takes the path of selected arcs ending in, and including, the next unselected arc. Read its word in that order. The unique incoming arc of the new vertex for the old protected unit is the new protection. This convention needs no rotation of the answer.

[Tree step](path.hpp). Open one extra arc d per unicyclic component, treating it temporarily as unselected. Apply the [two-ended projection](../trees/README.md) with a separate token at each end of *every* unselected arc. Here is the specific procedure.

* Peel the forest in linear time by degrees and XOR of incident indices. Each nonroot now knows its parent edge. Process child before parent. At a vertex every unselected incoming incidence contributes one token of entrance slots. Every unselected outgoing incidence contributes an exit token. At a selected child edge receive the child's entire remaining list on that side.
* Concatenate by the ends in the given order. A nonroot has just one missing interval, its parent edge. Zip from the left to that interval, then from the right back to it. Each pair closes a piece of width the smaller of the two end widths. Delete exhausted tokens. Return the whole list facing the missing interval, which has exactly the parent width by conservation. At a root simply zip to exhaustion.
* A pair gives a new arc between the two tokens' unselected arc names. Append it to both orders for a left pairing, prepend it to the two pending suffixes for a right pairing. At completion append suffixes. A tree path starts at the head of the entrance, ends at the tail of the exit, and passes through their nearest common ancestor, the current vertex. Its label is the selected path followed by the exit label. Store the three vertices and exit label, or use the exit label alone if the selected path is empty. A stack can expand the two parent paths in opposite directions. No path expansion occurs in the construction.

At every pairing the slots share the same itinerary to the current vertex from the entrance and back from the exit. Both have identical local offsets there. Induction establishes the stated progress without reading through the remaining list. For length or any group action assign potentials H on vertices in reverse peel order satisfying H(v)=H(u)W on a selected arc u→v of action W. Even when the parent lies downstream we can use inverses. The action from s through t to exit b is H(s)⁻¹ H(t) W(b). The code uses this for length. Read [the lift](../differences/README.md) for positions and CRC. It does not pay a separate CRC potential here.

Let T and U count components of the selection with zero and one cycle respectively. There are K+U intermediate vertices. The intermediate split graph is a **forest**, since each pairing exhausts at least one token forever. A root exhausts two at the last pairing. Each selected tree has exterior supply, since at least one positive edge enters or leaves any nonempty finite acyclic flow and a component with no selected edges is incident to exterior arcs. Thus there are at most 2(K+U)−(T+U) intermediate arcs. The parts in the split graph coming from different selected components are disjoint, even when they use opposite copies of the same real vertex.

[Rotation step](powers.hpp). Eliminate the intermediate vertex for d. No two temporary vertices are adjacent, since they belong to different original components. There is at most one self-loop by the split forest. Without a loop simply zip the incoming and outgoing lists, appending each outgoing label to its paired incoming label.

A loop of width k takes [a,a+k) to [b,b+k). Offset equality or only a loop means an invisible cycle and triggers refusal. Assume b>a and set h=b−a. In the two lists compact away the loop. Outside [a,b) match identical compact positions. In the middle write k=qh+r with 0≤r<h. Pair compact input a+t with

    a + (t − r mod h),     with q + [t < r] turns of the loop.

Indeed uncompressed motion adds h until passing the right edge of the outgoing loop, then compaction subtracts k. For b<a invert the matching, retaining the same number of turns for each matched pair. Make at most four linear zips, including the unchanged outside regions. Concatenate the incoming label, the loop label raised to that power and the outgoing label. Use the same generated arcs in the other order by replaying these at most four ranges in target order. Substitute the resulting incidence lists in place of the old ones. Both local orders are therefore available in linear time.

## Why projection repeats

Without a loop, removing the two copies of d leaves all their neighbours in separate trees with at most one exception, a single pair joined by the old path between those copies. Zipping the incident partitions gives a forest on the neighbour names. Reattaching the old trees can create at most one cycle, through the exceptional pair. The number of new arcs is at most the two degrees summed minus one.

With a loop the copies were adjacent and all remaining neighbours are in separate trees. Inside the middle, the compact partitions on a circle are related by a rotation. Cut at common endpoints if any. Every line component gives a forest. With no common endpoints, the circular scan gives at most one arc per endpoint, counting both partitions, and is connected since each successive arc shares an endpoint with the previous one. This permits one cycle. Count a cut of a partition even if it has just one member. Each outside region attaches to the middle through at most one neighbour, since one partition already has a boundary at each join. Thus it adds no cycles. For m and n external incident arcs the middle and outside zips together create at most m+n arcs. Indeed an outside partition split across a join adds at most one extra part on the two lists together, and the outside zip saves at least one. The removed loop was one additional arc.

Hence the new split graph is a pseudoforest. Each temporary elimination saves at least one arc. The final arc count E' is at most 2K−T. Since T=V−(E−K),

    V' = K,       E'−V' ≤ E−V.

## Select in linear time

[Procedure](choose.hpp). Omit the protected arc and orient the split graph with outdegree at most one. Remove leaves outwards from the leaf, then orient the remaining rings cyclically. Scanning adjacency to find a first live ring edge costs linear total work, since each such search starts in a different ring. Divide arcs by whether they are charged to a tail or to a head. Each class, back in the unsplit graph, is a pseudoforest since it has outdegree at most one everywhere, or indegree at most one everywhere. Take the heavier class. This removes at least half the unprotected mass. The unselected ordinary arcs are all in the *other* class, a useful extra condition.

Extend the chosen class to a maximal pseudoforest. Name components by a linear search, keeping one extra arc per cyclic component. Grow all cyclic components simultaneously through unassigned trees. If there are none, grow one tree, then accept any additional available arc. The graph without the protected arc is connected since a lap cut there still meets every vertex. Thus K=max(1,E−V). Across stages the live geometry is O(V initial) and mass drops to one. As controls use the lighter class, the maximum weight pseudoforest by descending greedy selection, and the maximum spanning tree. The greedy optimum follows from the matching description of the bicircular matroid. An edge can be assigned to one endpoint injectively exactly for a pseudoforest. These partial transversals form a matroid by augmenting paths. Only the two class policies have the stated linear implementation.

## A finer bound

[Two-stage selection](SPECTRUM.md). Put gaps between the adjacent slots within a vertex. Each arc transports its own interior gaps. These form disjoint paths, possibly singletons. A cycle would take both flanks together through the protected unit. There are D=E−V paths by subtracting N−E arrows from N−V gaps. At the first stage a gap is exactly an interior of an F strip. This identifies the initial paths with the **edges** of the ordinary translation gap paths, omitting the empty ones. A translation path of l vertices contributes m=l−1 here.

Projection keeps the gap **arrows** in the unselected arcs as its new gaps. Consecutive survivors in an old path correspond exactly to a new gap arrow. Indeed successive surviving interiors have a common itinerary in between. The zips preserve every such pair. A tree pairing is cut only at exhaustion of a token. At a rotation the outer cuts are old arc boundaries at one side. An interior wrap changes the number of loop visits. Conversely every interior of a new arc certifies a common sequence of old arcs. Thus paths only shorten or vanish.

For the first of two stages take the heavier class and extend. For the second, take every width ≥2 direct continuation, meaning its path traverses only the exit arc. These are exactly the aliases of old labels. They form a pseudoforest. Indeed, if the leftover ordinary arcs had outdegree at most one, each new vertex has at most one direct continuation of width ≥2, since an intersection of two local intervals is a single interval. The protected unit cannot occur at this width. The indegree case is symmetric. Extend again to a maximal pseudoforest.

**Every old path of m gaps leaves at most floor(m/2) gaps after the pair.** If two consecutive old arrows survived both stages the middle gap would have given a direct continuation of width at least two, selected in the second stage. A path has just m−1 arrows. The count follows.

Therefore the total sum of D over stages is at most twice

    S = Σ over initial paths of (1+floor(log₂ m)) = Σ ceil(log₂ l).

Every stage after the first costs a number of vertices equal to the preceding D, since D=0 finishes. Total processed vertices are at most V+2S and total arcs at most V+4S. Ordered construction costs O(V+S) word operations and implicit rule words, with quotient and remainder, plus O(N) final expansion. Each non-alias node expands at least two older words, including a loop's powers with multiplicity. A parent walk costs at most a constant per child reference. This is an endpoint representation of paths, a different object from the binary grammar in the independent halving proof. The spectrum here is after isolating the mark.

## What it buys and costs

[Synthetic log](chord.log). Across 238,440 trials compare 369,931 successful projections at **every surviving slot**, including next slot, exact spelled word, mark, total coverage and split invariant. The tests include 40,000 generated networks with freely reordered port lists, the others from marked columns. There are 305,304 exhaustive small optimum checks and 10,098 observed rings at output. [The spectrum audit](gap.log) restricts to full laps and also checks every gap, every projected arrow and the individual two-pass bound. Its synthetic cases include [the all-orders obstruction](../obstruction/README.md) and a long rotation. The ASan and UBSan run on the four base policies covered the synthetic set and the first five pinned blocks.

[Rotations](rot.csv) illustrate why powers matter. L=1 followed by 899,999 zeros at p=0 takes one pass with a power of 899,997, whereas the forest-only control drops one unit per pass. [Forced cases](chord-chain.csv) include an 899,859-byte primitive example for which any solitary-side scheme charging each carried member pays 899,858 products. Maximum weight here uses two stages with 4,647 nodes and 1,960 descriptors. This is an escape from that restriction.

[Four policies](chords.csv), [fifth policy](spectrum.csv). Compare every output byte and CRC after scalar RLE1 on all 431 blocks. The primary controls cap the lighter and tree-only runs at 14 stages and finish by solving all residual slots densely if necessary. The following totals are for **one copy of the 233 large blocks**, with 209,697,662 raw positions, 15,141,618 isolated vertices and 18,477,718 arcs.

| Policy | After one stage | After two | Max passes | Nodes | Word records |
|---|---:|---:|---:|---:|---:|
| Maximum weight | 24,858,358 | 3,555,821 | 6 | 20,679,464 | 7,935,955 |
| Heavier class | 52,967,073 | 16,480,153 | 9 | 23,184,752 | 11,227,351 |
| Maximum tree | 25,614,874 | 4,160,989 | 6 | 20,854,452 | 7,849,804 |
| Two-stage | 52,967,073 | 16,941,566 | 9 | 23,123,836 | 11,004,321 |

The two-stage schedule has 3,336,100 initial paths, S=12,612,246 and total D=7,982,244. Only 219,523 wide direct arcs needed special treatment over all second passes. Across [all blocks](gap-pinned.log) it checks 264,884,516 gap positions. Only 20 self-loops appear in the maximum weight policy on the large blocks. The gain from powers on the rotation example has very little counterpart on this corpus.

[Instruction screen](bill.ir) starting from trusted runs using the heavier policy. See [bill.cpp](bill.cpp). The scope includes the histogram, preparation, selection, projection, recurrence, spelling and RLE1. It excludes all earlier entropy and MTF decoding, final CRC, comparison and the destruction after delivery. On Callgrind 3.24, GCC 14.2, this executable proof costs **37,378,877,769 instructions**, including over 3 billion in acquiring the first graph alone. Capacities for just the two retained word and tree tables sum to 706,833,072 bytes with 6,951,008 peak on one block. Valgrind warned of brk growth. Native and profiled outputs agreed. Before extracting the common selection helper the [first build](first.ir) had 37,557,475,430 instructions. This rejects the implementation. It cannot be priced as an improvement over Open. The graph algorithm declines a short orbit and uses trusted-input assertions. A real decoder owes the production semantics for repeats, truncations, error handling and any fallback.

## Reproduction

After [fixture recovery](../diagonal/replay.sh), run `bash research/synthesis/chords/replay.sh "$w"` from the repository root, with w the fixture directory. The optional instruction screen in this directory uses

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -O3 -g -std=c++17 -DNDEBUG -I"$inc" -mbmi2 -mavx2 -mpopcnt bill.cpp -o /tmp/chbill
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file=/tmp/ch.cg /tmp/chbill "$w/blocks" 1 233
callgrind_annotate --inclusive=yes --auto=no /tmp/ch.cg | head -59
~~~
