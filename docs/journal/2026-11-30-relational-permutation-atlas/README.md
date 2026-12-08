# Relational permutation atlas

30 November 2026. The maintainer requested preservation of the preceding response verbatim, and a separate formal work entry. The response's prose, headings, links, emphasis, tables, formulas, figure text and captions are preserved below; the chat visualisations are represented by static SVGs and the transient citation is replaced by its two model-card links. The response is a research proposal, not measured decoder performance. The separate work entry is [permutation-atlas-relations](../../../frontier/claims/permutation-atlas-relations.toml).

---

I think the Tubeulator work offers a way of making the permutation atlas considerably more rhizomatic **at the mathematical level**, not just at the level of how the agents collaborate.

The direction I would investigate is transforming the atlas from a catalogue of desirable mathematical objects into a **relational space of economically traversable transformations between objects**.

In other words, not simply asking how to construct a particular permutation representation more cheaply, but discovering the geography of permutation representations themselves.

## 1. What Tubeulator reveals

Your two models learn different properties of the same underlying network of 490 stations.

![Distance field and next-hop policy](tubeulator.svg)

**Distance field**

$V(s,t)\approx d(s,t)$

How far is any point from any other?

**Next-hop policy**

$\pi(a\mid s,t)$

What local movement takes me towards any destination?

Your [distance field model](https://huggingface.co/permutans/tube-distance-field) learns the pairwise distance relation. Your [next-hop policy](https://huggingface.co/permutans/tube-nexthop-policy) learns how to act locally given an arbitrary destination.

The empirical difference is striking:

| Model | Reported result |
|---|---|
| Distance field | Mean absolute error of 0.66 minutes |
| Routing from the distance predictions | 43% success |
| Next-hop policy | 100% rollout success |
| Next-hop policy cost | 1.09× optimal travel time |

([Distance field model card](https://huggingface.co/permutans/tube-distance-field), [next-hop policy model card](https://huggingface.co/permutans/tube-nexthop-policy))

An accurate description of the space does not necessarily yield an effective means of navigating it.

This is immediately relevant to mibz2: **knowing that an ideal permutation product would be valuable does not tell us how to reach it economically.**

And the rhizomatic connection is not that every station has a direct physical edge to every other station. It is that no station is privileged as the necessary origin of navigation. The relation is queryable from any point towards any other, through the locally available connections.

## 2. The atlas is currently a collection of destinations

I've read the [permutation atlas](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md), today's [persistent mathematical research programme](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-30-permutation-research-programme.md) and the original counterfactual experiments.

The historical prebuilt products demonstrate substantial potential:

![Consumer time on 116 held-out Wikidata blocks](consumer-times.svg)

*Historical warm Haswell VM measurements. Construction costs excluded. F3c is a diagnostic ceiling with significant transcript-dependence concerns.*

But these are desirable destinations to which we have not yet discovered sufficiently economical routes.

The atlas currently preserves products, constructors and valuations separately. This is already a valuable departure from linear, application-driven development: the existence of a mathematical object is not contingent on our ability to construct it profitably today.

I would extend this separation one step further:

**The transformations between representations should themselves become first-class mathematical research objects.**

Instead of thinking primarily in terms of:

![Arborescent research](arborescent.svg)

*Arborescent research: separate construction branches, each pursuing its own predetermined product.*

Think instead in terms of:

![Relational atlas](relational.svg)

*Hypothetical relational atlas. Connections represent candidate transformations to investigate, not established implementations.*

The second topology makes a new kind of question possible. What can we derive from a representation that already exists, without returning to the raw permutation and beginning construction again?

## 3. An all-against-all geometry of permutation representations

Let the objects of the atlas be representations of a finite permutation $p$, possibly carrying additional structure such as labels, anchors or a distinguished orbit.

An object could be:

- An explicit permutation array.
- A run-length description of the BWT.
- A piecewise-translation representation.
- A labelled interval-exchange map.
- A compressed representation of selected permutation powers.
- An induced first-return map.
- A grammar of recurring orbit words.

Each has different computational affordances. Some are cheap to construct, others cheap to navigate, others cheap to compose.

Instead of developing an isolated constructor for each, we could investigate the directed relations

$$
R_i \xrightarrow{T_{ij}} R_j
$$

where $T_{ij}$ is a certified mathematical transformation, with an associated economic cost.

For a particular input family, hardware configuration and set of operations, we might then define:

$$
D(R_i,R_j)=
\inf_{\gamma:i\leadsto j}\operatorname{Cost}(\gamma)
$$

This would be the analogue of your Tubeulator distance field: the cheapest known route from one mathematical representation to another.

The cost should include memory traffic, intermediate materialisation, preprocessing, peak memory and execution time. It need not be symmetric, and the cheapest route may change according to the material conditions of computation.

A fully explicit permutation might be expensive to compress, whilst expanding its compressed representation is comparatively straightforward.

Crucially, I would not materialise an enormous all-pairs matrix. The all-against-all relation is a **principle of accessibility**, not an obligation to enumerate every connection.

And unlike stations, some representations genuinely discard information. A labelled contraction of one orbit cannot necessarily reconstruct every cycle of the original permutation. Those transformations are directed and conditional on their exact contracts.

## 4. The distinction between a permutation and its navigability

There is another, deeper interpretation of your Tubeulator work.

A finite permutation is already a directed graph in which every vertex has precisely one incoming and one outgoing edge. Its connected components are cycles.

But its explicit successor relation is only one possible description of its dynamics.

Consider a labelled permutation where traversing an edge emits a symbol.

![Original labelled orbit and contracted orbit](contraction.svg)

*Exact labelled contraction: repeated paths become reusable words. The return from anchor 6 to anchor 0 carries the remaining labels.*

This is essentially what your first-return products exploit. We are not changing the underlying permutation's dynamics; we are changing the granularity at which we can traverse them.

For an anchor set $A$, define:

$$
\tau_A(x)=\min\{k>0:p^k(x)\in A\}
$$

and the induced map

$$
R_A(x)=p^{\tau_A(x)}(x).
$$

Retain the corresponding ordered word of labels, and a single dependent memory lookup can replace a whole sequence of dependent lookups.

The important insight is that **there need not be one privileged scale of navigation**.

We could develop exact operations that traverse permutations at multiple scales, with different local representations of their dynamics, rather than insisting upon a single globally uniform encoding.

Different regions of the same permutation might lend themselves to different mechanisms: translation bands, repeated words, algebraic powers, small explicit tables or conventional traversal.

This is closer to a multiplicity than merely selecting the best of several monolithic representations.

## 5. There is already a promising mathematical opening in today's work

The new [labelled first-return bands result](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-11-30-labelled-return-bands.md) is particularly relevant.

It establishes that the number of first-return bands is bounded by

$$
B\leq\min(|A|,a+d+e)
$$

where $a$ counts anchor intervals, $d$ counts translation or label discontinuities, and $e$ counts changes in anchor membership.

The contribution reports a proof and exhaustive checks on 125,162 small instances.

What I find interesting is that the bound is **independent of the longest return time**.

The geometry of the output may therefore be substantially simpler than the trajectories through which we conventionally construct it.

This suggests turning the constructor problem inside out.

Rather than following every trajectory until its destination becomes known, could we discover the discontinuities which distinguish entire families of trajectories?

![Row-wise computation and band-wise computation](bands.svg)

One possible line of mathematical investigation would be to propagate discontinuities backwards through the inverse permutation, towards the anchors, rather than propagating every anchor forwards.

The proof of the band bound already contains the germ of this idea: a distinction between adjacent anchor trajectories can be traced back from its first obstruction.

We could investigate whether this boundary propagation can itself be performed in interval space, sharing calculations across neighbouring trajectories.

This is not yet an efficient algorithm. The propagation might still require expensive chasing, and the bound on the number of final bands does not bound the cost of computing them or their words.

Nevertheless, it identifies a genuinely different mathematical object on which to operate: **the dynamics of distinctions between trajectories, rather than the trajectories themselves.**

## 6. Constructor golf as an exploration of passages

The latest [BandBipartite constructor](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md) is instructive here.

It avoids the previously unsuccessful post-wiring row chase by performing contraction upstream in band space. Yet its paid cost is still prohibitive, particularly in census, elimination, rank compaction and wiring.

Under a rhizomatic approach, we needn't regard BandBipartite solely as a failed route to F1a.

It has also produced intermediate operations whose value might lie elsewhere:

| Discovered mechanism | Potential lateral application |
|---|---|
| Band overlap | Exact interval composition |
| Word-pair census | Reusable dictionary discovery |
| Disjoint-class contraction | Independent orbit elimination |
| Rank compaction | Coordinate translation and sparse maps |
| Sequential band-order wiring | Cache-efficient materialisation |
| Labelled return-band certificate | Batched first-return computation |

Each is potentially a connection into another area of mathematics.

The unsuccessful constructor may have discovered a highly useful primitive for an altogether different product. Its original destination need not determine the meaning or value of its discoveries.

This is one way I would operationalise Deleuze and Guattari's notion of asignifying rupture within the research itself: the failure of a particular construction does not terminate the connections made along its route.

## 7. A next-hop policy for mathematical construction

Here is where I would bring your two Hugging Face models back into the picture.

Imagine a constructor research environment that could answer questions of the form:

> Given the structural information I already possess, and the mathematical object I wish to obtain, what is the most economical next transformation?

The policy would be conditioned on both the current representation and the desired product.

$$
\pi(T\mid R_{\mathrm{current}},R_{\mathrm{target}},z)
$$

Here $z$ represents the relevant structural and computational conditions: run count, band widths, label reuse, cycle structure, available scratch space and expected consumer.

Potentially the best constructor is not a named, indivisible algorithm, but an itinerary through a space of mathematical operations.

I would not initially train a GNN for this. The more interesting research is establishing the underlying geometry, acquiring exact transformation mechanisms and understanding their costs.

Your Tubeulator results provide a useful warning against confusing good cost prediction with good sequential decision-making. An eventual learned policy might suggest routes through the atlas, but it should never substitute approximate predictions for exact permutation semantics.

There may also be economical **shared subroutes**: one intermediate structure could support several products without being constructed separately for each. This goes beyond an ordinary shortest-path graph and towards a network of composable operations with shared costs.

## 8. How I would operate this through the acentric swarm

I would retain the four existing research activities — product discovery, constructor golf, incubation and valuation — but encourage their participants to investigate **relations**, not merely individual objects.

A participant could discover a transformation between two previously unrelated representations. Another could establish the conditions under which it is economical. Another might find a mathematical generalisation. A later participant could compose it with an existing operation to arrive at an entirely different product.

No participant would need to prescribe the eventual route.

A minimal extension to the existing research receipts could record the following:

**Transformation receipt**

*Illustrative research record, not a proposed mandatory protocol.*

| | |
|---|---|
| Source | Labelled interval map |
| Destination | Labelled first-return bands |
| Mechanism | Inverse propagation of discontinuities |
| Certificate | Exact destinations, words and anchor-cycle semantics |
| Cost | Unknown; measure propagation, word construction, indexing and memory |
| State | Mathematical research hypothesis |

The existing atlas could then develop its relational structure through accumulated research, rather than through a comprehensive schema imposed in advance.

I would begin with a small panel of exact representations and investigate the most credible lateral transformations between them. Compare direct constructions, composed constructions and constructions reusing upstream intermediates. Preserve their respective costs, obstructions and domains.

There is no need for a new coordinator, graph database, global optimiser or additional regulatory machinery to begin doing this. The existing receipt system and swarm provide a sufficient medium.

## 9. The philosophical significance

I think the distinction can be expressed through five properties of the rhizome:

| Rhizomatic principle | Consequence for the permutation atlas |
|---|---|
| Connection | Investigate transformations between arbitrary compatible representations. |
| Heterogeneity | Connect combinatorics, compression, symbolic dynamics, graph algorithms and hardware locality. |
| Multiplicity | Permit several coexisting representations and scales of navigation within a permutation. |
| Asignifying rupture | Preserve reusable mathematical discoveries after failed application experiments. |
| Cartography | Continually discover and revise the geometry of economical construction. |

But we should keep Rosenstiehl and Petitot's closing caution in mind. A graph is not inherently rhizomatic, and a shortest-path algorithm is not inherently acentric. A graph can itself be subjected to a rigid hierarchy or a central optimisation objective.

Nor should we prohibit hierarchical data structures: a tree may be the most economical representation in a particular region. The rhizomatic quality arises from the freedom to enter, leave, combine and transform these structures, rather than from banning trees.

---

What excites me most about this direction is that mibz2 could become a laboratory for **the computational geometry of finite permutations**.

Rather than only inventing compressed data structures, you would be discovering the relations between them; rather than only optimising traversal, you would be investigating the cost of changing the very space in which traversal takes place.

The decoder would provide the material test of those discoveries.

I've grounded this interpretation in both Tubeulator model cards and the current atlas receipts, including today's constructor and band-bound work. The relational atlas and boundary-propagation approach are my proposed extensions, not existing capabilities or demonstrated speedups. Current decoder valuation also remains obstructed by the [construction oracle's mismatch with the four-lane consumer](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/valuations/2026-11-30-second-disposition.md).

**The atlas need not merely describe what mathematical objects we wish existed. It can become a cartography of the ways in which one mathematical object becomes another.**
