# Remove a branching forest and keep only its endpoint observations

12 December 2026 · [Question](STATE.md) · [Selection](select.hpp) · [Geometry](contract.hpp) · [Words](words.hpp) · [Checks](test.cpp)

An ordered return program can be formed without propagating a word, a starting identity or a starting address along every step of every band. Use a **forest on the strips**. The unselected transitions tell us before any evaluation how many slots will remain, in what order to lay them out, and where on that axis to start. Each final band requires just its two endpoints and their meeting point to determine the entire spelling. Length is a difference. The two orders are built at the same time. The construction works on its own result. On the 233 large blocks a maximum-weight forest reduces everything to one marked word within six stages.

This began with [a counterexample](../obstruction/README.md) forcing the transport of nearly the entire text even with whole-list operations available if each member is charged. A [linear path](../chains/README.md) was enough to keep a common spelling as a slice. A path was too restrictive. It is uniqueness of the path **between two ends** that matters.

## The graph available before traversal

Every strip i translates F interval Fᵢ to L interval Lᵢ of equal width, spelling Wᵢ. Isolate the singleton incoming step to p. Make a vertex per strip and a directed arc i→j of width ∣Lᵢ∩Fⱼ∣ for each nonempty intersection. This is a linear merge. A vertex has two lists in increasing order of local offset. Incoming arcs on Fᵢ carry arrivals from preceding strips. Outgoing arcs on Lᵢ specify which strip will be visited next. Equal offsets correspond. These lists are already ordered at both ends. Ignore global ranks after this merge if desired.

Select any set of arcs forming an undirected forest, respecting multiplicity and omitting the arc entering the marked rank. Remove the ranks in those arcs. There is no hidden cycle since the selected directed graph is acyclic. Number the remaining ranks by sums of widths of the rejected arcs in merge order. This gives new coordinates and the new mark *without pairing or reading paths*. For maximum eliminated mass take a maximum-weight spanning forest with weights the widths. Even the optimum in this class uses only the ordered incidence lists. The checker uses two stable 10-bit radix passes and weighted union with path shortening. For a simpler control take arcs in coordinate order. The initial graph has fewer than 2R edges on R strips. Loops cannot be selected here.

## How to pair the remaining ranks

Peel the undirected forest from the leaves using degree and XOR of incident indices. This gives a parent edge for every non-root. Process the vertices in peel order.

* An unselected interval in the incoming list supplies a segment of consecutive entrance ordinals. One in the outgoing list supplies exits. Within a vertex coalesce adjacent such intervals on the same side. The endpoint vertex name accompanies the segment.
* The child of a selected incoming arc supplies a list of entrance segments in order on this arc. For a selected outgoing arc the child supplies exits in order. Append lists by their ends. On just one side of a non-root there is now a single missing interval at the parent. Nothing is missing at a root.
* From the left, pair entrances and exits up to this missing interval. From the right pair the remaining known suffixes. On every pairing use the lesser outside width. Retire that much from each segment. Record an induced strip between the corresponding ordinal ranges, with its two endpoint vertices and the current vertex as their meeting point. Pass the remaining **whole list** on the opposite side to the parent. At a root pair everything.

By induction each segment carries parallel slots with a common path to or from its exposed end. Following an edge preserves slot order. At the current vertex the two occupied ranges are matched at identical local offsets. These two zips therefore close exactly the paths whose nearest common ancestor is this vertex. A non-root's unpaired mass is exactly the parent width. Every closed piece is at an end of both original segments, so pushing into a pair of lists per segment reconstructs both orders. On the tiny tests every band is maximal in the sense of consecutive original entrances and identical strip itinerary.

Let X and Y count the initial entrance and exit segments and c the forest components. Each pairing exhausts at least one segment. A root's last pairing exhausts two. Thus the number of output strips is at most X+Y−c. Every tree has exterior slots by conservation of positive mass and acyclicity. **No small-to-large merging, rank search, order tree or traversal down a word is required.** After choosing the forest the entire geometric calculation is linear in R. The construction respects arbitrary branches, so there is no one-in or one-out restriction here.

For an offered arc let δ be the number of differing ends of Lᵢ,Fⱼ minus one. Let A count pairs of consecutive selected arcs in the same side of a vertex. Then

    X+Y−c = R + Σ(selected) δ − A.

Indeed selecting an isolated interval in either local list adds one exterior group, minus one for each touched end. Consecutive selections overcount by one per adjacent pair. Each overlap meets at least one interval end at each side, and two if aligned. Use c=R−number selected. The alternate λ policies in the test maximize the additive score with weights width−λδ, ignoring A and omitting nonpositive edges. Each of the three weighted policies is compared to exhaustive optima on tiny cases.

## A common action before choosing the bands

Set a height at each root and impose Hⱼ=Hᵢ+length(Wᵢ) on each selected i→j. Compute by one pass in reverse peel order, adding or subtracting. Every final path from u through v inclusive now has length

    Hᵥ + length(Wᵥ) − Hᵤ.

Unit weights give the number of name references. For any group-valued observation G the same potential Gⱼ=Gᵢ·Wᵢ gives path label Gᵤ⁻¹·Gᵥ·Wᵥ. This includes the [length and polynomial action](../differences/README.md) and hence CRC with zero initial state and known length. It also names the literal word in the free group, but expanding cancellations would waste work. Store the two endpoints and their meeting point. Walk parents from the start to the meeting vertex and from the end to the meeting vertex in reverse order for the second half. That is the full positive word. No comparison of contents is needed. The test computes lengths and name counts this way. It checks CRC on emitted output, without charging or claiming a precomputed CRC potential.

For recursion keep these endpoints and a label per original vertex. A single-name path is an alias, every new expression references at least two older names. Expansion is linear in emitted letters for nonempty base labels. On a short marked orbit this checker declines after testing the emitted encoded length. A production decoder owes the repeat and truncate path and any cost of fallback.

## Evidence and physical limit

[Tests](verify.hpp) on 196,440 synthetic marked inputs, with 791,916 stages, 777,974 tiny exhaustive optimum checks, 140,190 short orbits and 48,977 complete valid parses. Compare **all** surviving ranks, translations, maximality, spelled words and lengths to an independent dense projection. Check the final parse against scalar inversion. All four policies match every byte and CRC on all 431 blocks after up to eight stages. [Full data](trees.csv) · [Summary](totals.py) · [Forced cases](chain.csv).

| Width policy | Stages | Residual visits | Residual strips | Cumulative tree nodes | Nontrivial path descriptors |
|---|---:|---:|---:|---:|---:|
| Physical order | 1 | 60,031,597 | 4,151,073 | 15,141,618 | 3,995,777 |
| Physical order | 3 | 5,968,270 | 1,342,523 | 21,261,295 | 7,117,436 |
| Maximum mass | 1 | 25,614,874 | 3,884,644 | 15,141,618 | 3,823,210 |
| Maximum mass | 2 | 3,763,127 | 1,423,130 | 19,026,262 | 5,227,026 |
| Maximum mass | 3 | 783,708 | 624,615 | 20,449,392 | 5,830,776 |
| Maximum mass | 6 | 233 | 233 | 21,198,742 | 5,953,521 |

One copy of 233 large blocks. The first maximum-mass stage examines 18,477,718 arcs. The sum of the lengths of **one copy per resulting band** is 34,707,683 after just one stage and 179,037,990 at the third. This is why replacing the end records with flattened words would often be expensive. Even as given, the reference keeps 16 bytes each for a node and descriptor. Across a full construction that alone is over 434 MB of retained logical entries over x1, before capacities, old and new orders, forest selection, slot lists and stacks. It is an executable proof on trusted run data, far from a paid competitor. The raw checker starts with maximal runs and a mark. It charges a histogram and reorder but does not decode the input Huffman stream as part of the algorithm.

Run `bash research/synthesis/trees/replay.sh "$w"` at the root after [fixture recovery](../diagonal/replay.sh).

The hypothesis to change next is that these output bands should become the next vertices. Each rejected arc is already an ordered interval with two lists of incident outputs. **Use the rejected arcs themselves as vertices.** The incidence graph between the two copies of the rejected arcs is a forest, since each completed pairing removes at least one endpoint forever. Can this invariant survive a cycle in a selected component, allowing an explicit mass guarantee and an even simpler graph?
