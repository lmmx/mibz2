# The decoder as an adaptive computational assemblage

2 December 2026 — conversation response. Prose preserved verbatim; chat diagrams and interactive examples are represented as Mermaid, Markdown tables and formulas. Transient citations are replaced by ordinary source links, recovered by bibliographic identity where necessary. The archive preserves the original interpretation and speculative status; it is not a new implementation or a systematic novelty review.

I think your connection to the hybrid-system work is exactly the right one. But I would extend that earlier conception in a fairly radical way.

When we originally described mibz2 as a hybrid dynamical system, we were principally concerned with **how the constituent computations interact during decompression**.

What we are now beginning to glimpse is a system in which the constituent computations themselves need not be determined in advance.

The decoder could retain a repertoire of exact mathematical operations, representations and construction techniques, and form a different computational assemblage according to the structure of the compressed material and the material conditions of its execution.

That is more ambitious than adaptive dispatch. It is a conception of **adaptive factorisation of a computation**.

I've reread the original [hybrid-system analysis](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/reading/hybrid-dynamical-systems/relevance/decoder-as-hybrid-system.md), the [ideal-parts methodology](https://github.com/lmmx/mibz2/blob/master/frontier/MODEL.md) and our recent condensation discussions. I think there is a substantial continuity between them.

## 1. From a hybrid system to a system with a variable computational constitution

Our original hybrid-system description was something like this:

~~~mermaid
flowchart TD
 S["Serial scanner<br/>Huffman decoding"] --> A["Worker<br/>MTF → Construct<br/>Emit → RLE/CRC"]
 S --> B["Worker<br/>MTF → Construct<br/>Emit → RLE/CRC"]
 S --> C["Worker<br/>MTF → Construct<br/>Emit → RLE/CRC"]
 A --> D["Ordered delivery"]
 B --> D
 C --> D
 D -. Credits .-> S
~~~

*The earlier hybrid model: a coupled collection of service stations, with continuous execution and discrete admission, ownership and completion events.*

This was already a considerable improvement over treating the decoder as a linear sequence of functions.

It showed us why reducing the cost of a single operation does not necessarily reduce wall time, why different stages mask one another, why changing memory consumption can change the performance of other workers, and why removing two costs together can have a disproportionately large effect.

However, there is a revealing sentence at the end of the original hybrid-system analysis:

> Routing per block is fixed by the block's content: a deterministic choice of demand, given the corpus.

What I am proposing is that we remove this simplifying assumption from the next conception of the decoder.

Not by introducing nondeterminism for its own sake, but by allowing the execution to discover and construct new opportunities as it progresses.

The earlier hybrid system describes the dynamics of a given computational architecture. The extended hybrid system would also describe **the formation and transformation of that architecture during computation**.

## 2. What would an adaptive computational assemblage actually be?

There are at least four increasingly ambitious forms of adaptivity.

| Form | What changes during decompression |
|---|---|
| Adaptive dispatch | Which existing decoder is selected for a block |
| Adaptive representation | How different regions of a block are represented |
| Adaptive construction | Which mathematical objects are constructed, and when |
| Adaptive factorisation | How construction, navigation, emission and parallel execution are combined |

Mibz2 already does the first. Our current research is moving into the second and third. The fourth is the larger horizon.

Imagine the inverse BWT not as a single table that must be built, but as a mathematical object that admits several exact modes of access.

~~~mermaid
flowchart TD
 P["One underlying inverse permutation<br/>Regions have different computational properties"] --> A["Direct navigation<br/>Irregular regions"]
 P --> B["Affine transport<br/>Wide shared intervals"]
 P --> C["Labelled shortcuts<br/>Repeated long words"]
 P --> D["Run-skipping<br/>Thick strips"]
 A --> E["One exact emitted stream<br/>Shared ordering, length and validity contract"]
 B --> E
 C --> E
 D --> E
~~~

*Conceptual architecture: heterogeneous representations of the same permutation, selected and potentially constructed at different scales.*

A region with extensive affine structure might never require a dense navigation table.

A region containing highly repeated words might be represented through labelled shortcuts.

An irregular region might retain ordinary direct navigation because the cost of discovering structure exceeds the benefit.

And certain regions might initially be left entirely unmaterialised, with their navigation information constructed only if the emerging traversal requires it.

The important difference is that these would not necessarily be competing implementations of inverse BWT. They would be compatible mathematical operations within a single implementation.

## 3. We already have the beginnings of the mathematical language

Let $p$ be the forward inverse-BWT navigation permutation, and let $\lambda(x)$ be the byte emitted at row $x$.

Ordinary traversal implements the operation:

$$
x\longmapsto (p(x),\lambda(x)).
$$

A shortcut of depth $k$ implements:

$$
x\longmapsto
\left(
p^k(x),
\lambda(x)\lambda(p(x))\cdots
\lambda(p^{k-1}(x))
\right).
$$

The two operations are not rivals. They are different exact ways of advancing the same computation.

We can generalise this to a locally chosen depth $k(x)$:

$$
\mathcal A(x)=
\big(p^{k(x)}(x),W_{k(x)}(x)\big).
$$

Provided the emitted word, continuation coordinate, remaining length and marked-row semantics are correct, a traversal can combine different shortcut depths and ordinary steps without altering the mathematical output.

~~~mermaid
flowchart TD
 A["Elementary navigation: a → b → c → d → e → f → g → h → i → j"] --> B["Mixed exact operations: abc | d | e | fgh | ij"]
 B --> C["abcdefghij"]
~~~

*The same sequence can be actualised through different exact segmentations of its traversal.*

Our [certified hybrid labelled permutation product](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-selective-partial-contraction.md) already establishes much of this contract.

There is an important subtlety: the mixed shortcut map need not itself remain a permutation. Different shortcut starting points can overlap or have the same destination. Exact traversal is what must be preserved, rather than bijectivity of every intermediate representation.

This is potentially liberating. We needn't insist that the computational object the decoder uses have the same global structure as the mathematical object from which it is derived.

We can preserve the semantics while changing the organisation of their execution.

## 4. The evidence that makes me think this is possible

There are five discoveries in our existing research which, taken together, suggest that this is more than a speculative architectural ambition.

### A. The inverse permutation contains heterogeneous computational regimes

Our transport-geometry investigation found that neither the frequency of a word nor the global run density of the BWT is sufficient to determine the complexity of transporting that word.

Two words occurring equally often can have radically different transport geometries.

~~~mermaid
flowchart TD
 A["Word A — coherent transport: 8 source rows"] -->|One translation| B["8 consecutive destination rows"]
 C["Word B — fragmented transport: 8 source rows"] -->|Multiple fragments| D["8 separated destination rows"]
~~~

*Conceptual illustration: equal occurrence counts do not imply equal representational complexity.*

This is a mathematical reason to distrust global representation choices.

A block classified as generally difficult to contract may contain extremely attractive local structures. Conversely, a highly repetitive block can contain regions whose construction is disproportionately expensive.

The [transport-geometry receipt](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md) supplies adversarial single-cycle examples establishing this independence.

We now have a reason to look for **local computational opportunities**, rather than merely classifying whole blocks.

### B. We can recognise some opportunities before constructing them

The boundary identity we discussed earlier gives us:

$$
T_w(b)-T_w(a)=b-a
$$

as an exact certificate of coherent transport over the corresponding source interval.

And the fragment-count identity:

$$
m(cu)=r_c(I(u))+h_c(u)
$$

allows the complexity of a child representation to be assessed without first materialising its destination coordinates.

This is extraordinarily important for adaptive computation.

An adaptive system cannot afford to construct every possible representation and subsequently choose the cheapest. It would spend more on selection than it saved on execution.

But these identities suggest that some choices can be made through relatively cheap structural observations.

That is the computational significance of condensation here: the mathematics makes the decision about whether to perform a computation cheaper than performing the computation itself.

### C. The most useful shortcuts need not form a disjoint decomposition

The selective-contraction research compared two approaches:

- Choosing disjoint shortcuts along the permutation orbit.
- Choosing potentially overlapping shortcuts from BWT interval structure.

The interval-based selection produced 21–39% fewer visits and was 3.0–4.6 times faster to construct offline in the tested comparison.

[Selective partial contraction, #2257](https://github.com/lmmx/mibz2/pull/2257)

This is an especially interesting discovery from the perspective of assemblage.

A disjoint decomposition requires us to settle in advance how the orbit is partitioned. An overlapping repertoire instead retains several potential ways of advancing the computation.

Only the shortcuts actually encountered during traversal need to be actualised.

We move from a predetermined decomposition to a collection of compatible computational possibilities.

### D. The construction of a representation need not precede its consumption

Our `decoder-composition-capability` investigation already contains your earlier direction towards **demand-driven selective construction and consumption**.

It proposes constructing regions only when required, consuming them immediately and retaining only information with credible reuse value.

[Existing investigation contract](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition-capability.toml)

This potentially breaks another assumption we have inherited from conventional BWT inversion:

$$
\text{Construct everything}\rightarrow
\text{Traverse everything}
$$

Instead, construction and traversal could interpenetrate.

**Conventional eager execution**

~~~mermaid
flowchart LR
 A["Construct"] --> B["Consume"]
~~~

Full representation retained between phases

**Demand-driven execution**

~~~mermaid
flowchart LR
 A["C"] --> B["E"] --> C["Direct"] --> D["C"] --> E["E"] --> F["Direct"] --> G["C"] --> H["E"]
~~~

Potentially smaller live construction footprint

*Illustrative execution schedules, not measured time or memory traces. C = construction; E = emission.*

The critical question is whether such interpenetration removes actual work or merely rearranges it.

Lazy construction alone is not inherently advantageous. In a permutation traversal, a row may be visited only once, so naively memoising every encountered row could be pure overhead. The useful form of laziness would operate on *shared structures*: constructing something that benefits many subsequent occurrences, or immediately consuming a representation without paying to store and reload it.

### E. The permutation contains exploitable locality geometry

Our [near-Monge investigation](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md) discovered that certain contiguous partition objectives have sparse mathematical obstructions, even when more familiar objectives are densely non-Monge.

Its exact partition solver achieved approximately 19–37 times the speed of its naive dynamic-programming comparator on the smaller tested partition problems.

More interestingly, real BWT transitions showed locality enrichment of 1.42–5.44 times relative to random mixing with the same partition sizes.

We must qualify this: full-block optimisation is still far too expensive to insert naively into decompression, and the discovered row spans are not equivalent to actual cache-resident byte footprints.

But it reveals something important about the material we are working with.

The inverse permutation isn't merely a collection of irregular pointers. It has a geometry which admits relatively coherent regions and relatively sparse relationships between certain representations of those regions.

That geometry could eventually inform both representation choice and execution placement.

---

## 5. The mathematical problem I would now formulate

Rather than asking:

*What is the fastest representation of the inverse BWT?*

I would ask:

**What is the cheapest exact composition of partial representations capable of actualising the required output?**

Suppose we have a repertoire of mathematical operations:

$$
\mathcal{K}=\{K_1,K_2,\ldots,K_m\}.
$$

Each operation has a domain of validity, a construction cost, an execution cost, a memory requirement and an exact semantic contract.

For each region $R$, the decoder could choose an operation or composition of operations. But the economically appropriate choice depends not just on the region's geometry.

It also depends on what the decoder has already constructed.

For example, an interval constructor may be expensive if it has to build its own rank index, but cheap if the relevant run directory already exists from another computation.

A shortcut dictionary may be cheap to extend if its existing word representation can accommodate a new word without extra allocation.

A dense representation may be faster in isolation but cause another worker's table to be displaced from cache.

So the cost of an operation is not an intrinsic scalar property of that operation.

It is a property of its **relationship to the current assemblage**.

I would express its marginal value schematically as:

$$
V(K,R\mid s)=
\Delta C_{\text{remaining}}
-C_{\text{discovery}}
-C_{\text{construction}}
-C_{\text{transition}}
-C_{\text{externality}}
$$

where $s$ describes the decoder's current material and computational state.

The externality term includes effects on other computations: cache pressure, allocation pressure, synchronisation, and resource contention.

This isn't a validated performance model. It is a proposed way of formulating what the next mathematical investigation could be concerned with.

### A simple example of the economics

**Should the decoder construct a shortcut family?**

*Illustrative costs, in nanoseconds. Reuse means subsequent uses of a shared representation, not necessarily repeated visits to one row.*

| Interactive input | Initial value | Original range |
|---|---:|---|
| Incremental construction cost | 30 ns | 5–100 ns, step 5 |
| Saving per use | 15 ns | 5–50 ns, step 5 |
| Number of useful occurrences | 4 | 1–20 |

$$
\text{net}=\text{uses}\times\text{saving}-\text{build cost}
$$

| | Initial configuration |
|---|---:|
| Construction expenditure | 30 ns |
| Avoided future work | 60 ns |
| Net | +30 ns |

**Construction is worthwhile under these assumptions**

For negative net: **Retain the existing representation**; for zero: **Break-even**.

*Actual selection must also account for discovery, dispatch, memory and uncertainty.*

The adaptive decoder would effectively confront many such decisions.

But we must avoid implementing them as thousands of expensive little optimisation problems. Ideally, the mathematical discoveries themselves would condense the decision into a few cheap predicates, bounds or table-construction operations.

The selector should disappear into the computation wherever possible.

## 6. How this changes the hybrid-system formulation

Our earlier model used:

$$
\mathcal H=(C,F,D,G)
$$

with continuous service progress and discrete changes in ownership, admission and completion.

I would now expand the state to include the **currently actualised computational representation**.

Schematically:

$$
s=(x,\mathcal R,\mathcal P,\mathcal Q,\theta)
$$

| State component | Meaning |
|---|---|
| $x$ | Current navigation, output and remaining-length state |
| $\mathcal R$ | Materialised representations and shared intermediates |
| $\mathcal P$ | Available execution modes and current parallel factorisation |
| $\mathcal Q$ | Queues, ownership and output obligations |
| $\theta$ | Relevant material conditions, including cache and contention |

The jump map $G$ could now describe not only starting and finishing work, but constructing, extending, composing, replacing or discarding representations.

A region might initially be represented by direct navigation. Discovery of a coherent interval could enable a jump into a more powerful representation. That representation could subsequently be composed with another operation, or released when its remaining value disappears.

~~~mermaid
flowchart TD
 A["Direct execution<br/>Always available"] -->|Discover| B["Affine transport<br/>Shared destinations"]
 A -->|Discover| C["Labelled contraction<br/>Shared emitted words"]
 B --> D["Composed capability<br/>Construct and consume"]
 C --> D
 D -. Release / fallback .-> A
~~~

*Proposed variable-representation hybrid system. These transitions require exact semantic and resource guards.*

In mathematical terms, we can still have a hybrid system with a fixed repertoire of possible transitions. We needn't literally change its governing equations during execution. Rather, the state can contain a changing graph of representations and computational dependencies.

That gives us a rigorous way to investigate a seemingly fluid architectural idea.

And it preserves the important lesson of the original hybrid-system research: correctness, termination and resource bounds cannot be inferred simply from attractive local behaviour.

Construction must be bounded, fallback must remain available, and the system must not indefinitely refine representations without making progress towards output.

---

## 7. The assemblage in Deleuze and Guattari's sense

I think *agencement* — the French term conventionally translated as assemblage — is particularly appropriate here.

In *A Thousand Plateaus*, Gilles Deleuze and Félix Guattari develop a conception of arrangements of heterogeneous material and expressive components, with relations that can stabilise or transform those arrangements. The assemblage is not simply a collection of things. Its unity arises through what those things do together. [Assemblage — J. Macgregor Wise](https://www.cambridge.org/core/books/abs/gilles-deleuze/assemblage/59105F070FCF36FC9061B54909317404)

Applied cautiously to our computational work, I see several aspects.

### The AND rather than the OR

We have habitually asked questions of the form:

- Should we use OpenCells **or** a move structure?
- Should we use direct navigation **or** grammar contraction?
- Should we construct eagerly **or** lazily?

But the actual breakthroughs increasingly arise from conjunctions.

OpenCells **and** selective contraction.

Boundary transport **and** labelled first-return maps.

Direct navigation **and** shared shortcut words.

Permutation emission **and** RLE1 **and** CRC.

The conjunction changes the capability of the whole. It is not merely the coexistence of independently useful components.

This is especially evident in the selective-contraction obstruction: selective contraction with a single-byte fallback is economically unsuccessful. Selective contraction with Open run-skipping may become an entirely different computational proposition.

Its value exists in the alliance.

### Territorialisation and transformation

A decoder representation establishes a particular organisation of the compressed material.

A dense table organises it as individually navigable rows. A move structure organises it as translated intervals. A first-return map organises it around retained anchors and the words connecting them.

In our analogy, each establishes a computational territory.

But these territories needn't govern the entire block indefinitely. An interval may be detached from one representation, refined, and incorporated into another.

I would not equate these technical operations directly with Deleuze and Guattari's philosophical concepts. Nevertheless, their distinction between relatively stabilised arrangements and the processes that transform them is useful here. [Assemblage — J. Macgregor Wise](https://www.cambridge.org/core/books/abs/gilles-deleuze/assemblage/59105F070FCF36FC9061B54909317404)

### The abstract machine

There is also a useful distinction between the particular implementation and the abstract relationship that its implementation actualises.

Consider labelled interval composition.

It can be actualised through a dense table, through a pair of ordered interval partitions, through a sparse coordinate representation or through an executable word DAG.

What is preserved is not the concrete arrangement of memory. It is a relationship between coordinates, emitted words and composition.

Perhaps the real object of our Atlas research is precisely this: to isolate mathematical relationships that can be actualised through different material arrangements.

The analogy would be that the Atlas increasingly contains diagrams of computational possibilities, rather than merely a catalogue of particular implementations.

## 8. Has anything like this been done before?

I wouldn't yet claim that the general idea of heterogeneous adaptive decompression is unprecedented. There are several relevant precedents.

I couldn't confidently identify the particular Mozilla research you remember, but I found some useful neighbouring work.

| Research | Relevant idea |
|---|---|
| [Zstandard](https://github.com/facebook/zstd/blob/dev/lib/common/huf.h) | Selects between Huffman decoding implementations using precomputed performance heuristics. |
| Kärkkäinen, Kempa and Puglisi — [*Slashing the Time for BWT Inversion*, 2012](https://doi.org/10.1109/DCC.2012.18) | Combines interleaving, multiple-symbol navigation and exploitation of repetition through Precopy. |
| [Nishimoto and Tabei — move structures](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.ICALP.2021.101) | Constant-time navigation over compressed permutation intervals. |
| [Brown and Langmead — RunPerm, 2026](https://arxiv.org/abs/2602.11029) | Efficient construction and compact length-capped move structures, including BWT inversion with run-bounded extra workspace. |
| Avnur and Hellerstein — [Eddies, 2000](https://courses.cs.duke.edu/spring03/cps216/papers/avnur-hellerstein-2000.pdf) | Dynamically reorganises database query execution during computation. |

Of these, **Eddies** is perhaps the most interesting conceptual neighbour.

Its authors recognised that the information required to choose an appropriate query execution plan might become available only while the query itself is executing. They therefore investigated execution arrangements that could adapt as data and resource conditions became apparent.

The analogy with mibz2 is unusually close.

We do not necessarily know which permutation representations are worth constructing until some of the compressed material has been examined. Nor can we always know the most appropriate degree of parallelism independently of the work being generated.

There is also an entire established field of algorithm selection, dating at least to John Rice's [1976 formulation](https://doi.org/10.1016/S0065-2458%2808%2960520-3).

What I think might distinguish our direction is not algorithm selection by itself, but the conjunction of **local decoder-side representation invention, exact mixed traversal, selective materialisation, and dynamically composed construction and consumption, all within an unchanged legacy compression format**.

Whether that specific architecture would be novel requires a much more systematic literature investigation. But the research question is substantive regardless of the eventual novelty claim.

---

## 9. What the ideal-parts research tells us about assemblages

I think the ideal-parts work has given us an empirical means of investigating something very close to co-functioning.

Recall the historical eight-worker experiment:

*25 November historical ideal-parts experiment*

| | Time |
|---|---:|
| All parts real | 195 ms |
| Scanner ideal | 189 ms |
| Construction ideal | 184 ms |
| Both ideal | 125 ms |

| | |
|---|---:|
| Scanner alone | −3.1% |
| Construction alone | −5.6% |
| Independent multiplicative expectation | −8.5% |
| Observed joint idealisation | −35.9% |

[Historical model evidence](https://github.com/lmmx/mibz2/blob/master/frontier/MODEL.md)

Neither idealisation appeared particularly valuable independently. Together, their effect was extraordinary.

That does not mean we can achieve the oracle's idealisation in production. But it shows why studying each component in isolation can obscure the possibility of much more powerful compositions.

The ideal-parts methodology measures these relationships through four-corner contrasts.

For two transformations $P$ and $Q$:

$$
I(P,Q)=
\log T_0-\log T_P-\log T_Q+\log T_{PQ}
$$

A negative value indicates a supermultiplicative time saving in that measured context.

This is not a formal measure of a philosophical assemblage. But it is a practical experimental means of asking whether the conjunction of two computational capabilities creates a value that neither possesses independently.

### Extending ideal parts to ideal relationships

The original experiments largely idealise the costs of particular stages.

What if we also idealised the costs of their *relationships*?

For example:

| Relationship to idealise | Research question |
|---|---|
| Construction → emission | What if constructed information never had to be written to and reloaded from an intermediate representation? |
| MTF → permutation construction | What if the required structural information were generated directly by the preceding stage? |
| Permutation → RLE1 | What if the permutation product already exposed the information needed for run expansion? |
| RLE1 → CRC | What if checksum contributions could be composed directly from shared words? |
| Workers → shared cache | What if each worker's representation adapted to the aggregate live footprint? |

This would change the direction of ideal-parts research.

Rather than only asking which individual computation has the most remaining cost, we would ask **which computational boundary need not exist in its current form**.

That is a very different search space.

---

# 10. The further horizon: seven possible offshoots

These are prospective research directions, not a proposal to immediately register seven new claims. They are ways in which I think the present discoveries could proliferate.

### I. A multiresolution inverse permutation

Imagine representing the permutation simultaneously at several potential resolutions.

~~~mermaid
flowchart TD
 A["Coarse transport"] --> B["Intermediate bands"]
 B --> C["Individual rows"]
 A --> D["Mixed representation"]
 B --> D
 C --> D
~~~

*Different regions could remain at different resolutions, with refinement only where necessary.*

The representation could initially remain coarse wherever an exact certificate supports it. Refinement would occur where the coarse operation ceases to be useful or valid.

Our labelled-band composition theorem supplies a starting point. The number of bands in the raw composition is bounded by:

$$
B_{p\circ q}\leq\min(n,B_p+B_q-1).
$$

But the same research establishes a tight counterexample: repeated powers can generate linearly increasing fragmentation, even for a very simple rotation with one exceptional label.

[Labelled interval composition and power fragmentation](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-01-labelled-band-composition.md)

This is an argument against indiscriminate global refinement. It suggests pursuing **selective deepening**: allowing one region to acquire a high-order representation while another retains an elementary one.

### II. A decoder with an economy of materialisation

The decoder could maintain a finite construction budget rather than a fixed representation size.

A promising structure would receive additional construction work only while its expected remaining benefit justifies that work.

The symbolic transport research supplies a cheap means of estimating some candidate costs. The direct endpoint induction work supplies alternative construction operations. The selective contraction work supplies an exact way to retain only useful shortcuts.

These could potentially become different parts of one economic mechanism.

The key danger is that discovery itself becomes an expensive search. We would want small deterministic candidate families, certified rejection predicates and conservative resource bounds, not an optimiser that spends longer planning the decode than decoding.

One interesting offshoot would be an *anytime* constructor: after each bounded increment of construction, the decoder has a usable exact representation and can begin or continue consumption.

No intermediate investment is required to succeed completely before it becomes useful.

### III. Compression of computation across multiple stages

We currently distinguish repeated bytes from repeated permutation paths.

But there is a third kind of repetition: repeated downstream transformations of those bytes.

Suppose a shared labelled word $w$ occurs many times in the output.

Rather than storing only the bytes of $w$, could its mathematical representation also carry some of the computational consequences of emitting it?

For example, a CRC admits algebraic concatenation. For a compatible polynomial convention, the checksum of $uv$ can be obtained by combining the checksum contributions of $u$ and $v$, with a transformation depending on the length of $v$.

A repeated word could therefore potentially carry reusable checksum information.

RLE1 is more complicated because the state at the boundary of a word matters. But that suggests another mathematical object: represent a word as a finite-state transducer acting on the incoming RLE state.

Instead of storing merely:

$$
w
$$

we might store something closer to:

$$
\big(
w,\ \text{length},\
\text{RLE transformation},\
\text{checksum contribution}
\big).
$$

Such objects could potentially compose algebraically.

This does not eliminate the necessity of writing the decoded bytes. Nor is it certain that CRC composition or transducer summaries would outperform SIMD processing of ordinary materialised output. They must be priced honestly.

But it raises an important question: **why should a condensed mathematical word cease to be condensed at the boundary of the next computational stage?**

### IV. Navigation as a memory-placement problem

The near-Monge research suggests that the permutation's geometry may contain regions with unusually coherent locality.

This opens another avenue. Could we adapt the placement and encoding of navigation records to the geometry of the actual traversal?

A region with strong local connectivity might use short local offsets. A sparse relationship between regions might require a wider coordinate or explicit transition.

This could resemble an assemblage of locally addressed computational territories connected through relatively sparse interfaces.

The possible benefits are reduced table footprint, fewer expensive memory accesses and greater concurrency before exceeding shared-cache capacity.

The mathematical challenge is to discover an appropriate partition without performing an expensive global list-ranking or graph-partitioning operation.

And the experimental challenge is to establish that fewer memory bytes really produce a faster consumer. Our previous band-native study reduced storage from 421 MB to 131 MB while increasing consumer time by a factor of 3.3.

Compactness is not synonymous with computational condensation.

### V. Adaptive parallel factorisation

The present architecture largely allocates whole blocks to workers. But if representations differ in cost, construction and memory demand, perhaps the desirable unit of parallelism should also change.

A block with coherent transport might admit a different form of parallel execution from a fragmented block. Certain shared structures could be built cooperatively and then consumed independently.

There is already relevant evidence beyond the permutation research.

The V8 seam-aware streaming pool achieved a local Wikidata wall-time ratio of **0.740** relative to its equal-core production comparator, with lower process CPU consumption and 740/740 exactness checks across the broader experimental family.

[Streaming and equal-core composition evidence](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-decoder-composition-v7v8-rescue-and-streaming.md)

The contended VM measurements did not meet all the strict timing confidence bars, and physical-i9 validation remains necessary. But the mechanism is relevant: changing how work is distributed can be more consequential than making one kernel faster.

I would eventually explore adaptive choices between block parallelism, intra-block parallelism and shared construction, driven by the actual workload structure and memory budget.

### VI. The decoder as an interpreter of a small computational algebra

This is perhaps the most speculative extension.

We could conceive of a repertoire of exact transformations including:

| Transformation | Effect |
|---|---|
| Compose | Combine two navigation maps |
| Restrict | Select the relevant region |
| Refine | Split a representation at a structural boundary |
| Contract | Replace a path with an exact labelled shortcut |
| Reverse | Change traversal orientation |
| Lift | Translate between coordinate systems |
| Emit | Actualise a word or output region |

Instead of treating every newly discovered algorithm as a wholly separate decoder, we might discover that many algorithms are expressions in a small algebra of computational transformations.

This would give the research swarm something particularly valuable: an executable mathematical language in which it can generate new algorithms.

Our AlexNot discussion becomes directly relevant.

A symbolic search could investigate combinations of transformations, using exact checkers to eliminate invalid expressions and cheap cost bounds to remove uneconomic candidates.

The resulting useful expressions could then be compiled or manually lowered into specialised Rust implementations.

I would keep that generative activity primarily in research tooling rather than putting a general-purpose interpreter in the production hot loop.

The research language should be rich. The final machine instructions should remain economical.

### VII. Decompression as the actualisation of latent structure

The most distant possibility is a different conception of what a decompressor does.

Conventionally, compression discovers structure and encodes it, while decompression executes the inverse of that encoding.

But the BWT is unusual. Its transformed representation can retain mathematical relationships that were never explicitly identified as reusable decoder operations by the compressor.

The decoder can potentially discover those relationships itself.

It could identify common transport, useful repeated paths, coherent geometry, algebraically composable output operations and opportunities for shared construction, all from the existing compressed material.

It would not merely recover the original bytes. It would discover an economical computational route by which those bytes can become actual.

And crucially, the bzip2 format would not have to change.

---

## 11. How much performance might this unlock?

The immediate evidence suggests why we should be excited, but also why we cannot yet extrapolate confidently.

The earlier constructor audit found that the trigram propagation step alone cost **593–621 ms**, against an available emission-saving budget of only **62–90 ms**.

[Paid-gap synthesis](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-synthesise-paid-gap-locus.md)

*Historical paid-constructor obstruction*

| | Indicative time |
|---|---:|
| Propagation cost | ~607 ms |
| Available saving budget | ~76 ms |
| Illustrative cost after 80.5% step reduction | ~118 ms |

*The third bar is conditional arithmetic using an unchanged average step cost, not a measured selective constructor. Its changed fallback also changes the available emission-saving budget.*

Even the remarkable 80.5% elimination of propagation steps might not suffice on its own.

That is precisely why the conjunction with cheap geometric construction, reuse-aware selection and run-skipping fallback matters.

We need several discoveries to become operative together.

At the whole-system scale, the scanner remains a separate binding constraint. Using the currently cited i9 station demands, the following illustrates what would happen under hypothetical improvements.

| Scanner improvement | Worker improvement | Optimistic station-limited ceiling |
|---:|---:|---:|
| 0% | 30% | 5.99 GB/s |
| 20% | 30% | 7.49 GB/s |
| 30% | 35% | 8.56 GB/s |
| 40% | 45% | 9.99 GB/s |
| 45% | 50% | 10.90 GB/s |

These are not forecasts. They exclude residual delivery and coupling costs, and assume the existing station definitions and resource allocation remain meaningful.

But they demonstrate why I think our 10 GB/s ambition invites architectural invention.

The largest advances may not come from independently accelerating the scanner and the worker. They may come from discovering a computational arrangement in which their relationship changes, and some of their existing work disappears entirely.

## 12. Returning to condensation

There is something almost recursive about this entire research direction.

~~~mermaid
flowchart TD
 A["Information<br/>Compressed material"] --> B["Representation<br/>Shared transport and repeated words"]
 B --> C["Computation<br/>Composable exact operations"]
 C --> D["Research knowledge<br/>Executable mathematical capabilities"]
 D --> E["New computational possibilities<br/>Available to subsequent inquiry"]
 E -.-> C
~~~

*Condensation at several scales, with operative research knowledge feeding back into computational invention.*

The compressed file condenses information in one sense.

The new permutation representations condense shared behaviour.

The mathematical identities condense the knowledge required to discover and construct those representations.

The executable research capabilities condense the reasoning that future participants would otherwise need to repeat.

And the swarm itself becomes an assemblage capable of producing new computational assemblages.

That is why I would resist turning the direction prematurely into a fixed architecture specification.

We have an increasingly powerful experimental means of allowing its constitution to develop through the actual mathematical discoveries, rather than designing the entire system in advance.

## 13. Where I would take the research next

If I were choosing a single intellectual direction to explore further, it would be **a certified, selectively materialised algebra of labelled permutation operations**.

Not another abstract framework. A small executable mathematical object capable of expressing direct steps, affine interval transport, variable-depth shortcuts and first-return contractions, with compatible output semantics.

The central experiment would be whether a decoder constructed from these operations can pay materially less for construction and consumption together than its best fixed-representation alternative.

Everything else could grow from the discoveries made during that investigation.

But I would not interrupt the current swarm or ask all participants to converge on this formulation. Several of the independent investigations are already approaching it through their own questions.

We should see which mathematical conjunctions become possible in practice.

**The ultimate ambition would not be to discover the best inverse-permutation representation. It would be to discover a computational system capable of forming the appropriate representation of each part of the permutation as the computation unfolds.**

That is the genuinely ambitious horizon I see here.

I have grounded this interpretation in our existing hybrid-system model, the ideal-parts experiments, the Atlas proofs and experimental results, and the current decoder-composition investigations. The larger architectural proposals are my extrapolations; they have not yet been implemented or validated as a whole. I haven't changed the repository.
