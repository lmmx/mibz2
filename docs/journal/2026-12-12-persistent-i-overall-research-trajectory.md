# Persistent I — The overall research trajectory

*12 December 2026 · ChatGPT response, recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

I've committed Part III directly to master.

**[Persistent I — From mathematical representation to direct action](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-3.md)** · [Commit `4bc52d5`](https://github.com/lmmx/mibz2/commit/4bc52d5a41f2c42027020aa31b7d3fcf0f5e0c9c)

The full response prose is preserved, with interactive visualisations converted into static Markdown.

---

# Persistent I — The overall research trajectory

*Discover Compositional Decompression*

Looking back over the whole investigation, including the earlier screenshots before these latest 27, I would divide it into **eight broad research phases, with five particularly important changes of intellectual perspective**.

The striking thing is how far it has travelled from the original implementation it began developing.

## 1. Why we launched it

The original problem was that mibz2's research collective had accumulated substantial mathematical knowledge without producing the next major performance breakthrough.

| | |
|---|---:|
| Fully paid baseline | 151.92 ms · 5.52 GB/s |
| Destination | 83.88 ms · 10 GB/s |
| Elapsed time to eliminate | 68.04 ms |
| Required reduction | 44.8% |

The existing research relay was good at proving conjectures, finding counterexamples and developing mathematical results through successive encounters.

However, it was struggling to turn that mathematics into a different computational organisation.

We therefore wanted Persistent I to perform a different intellectual function: **sustained constructive synthesis**.

It would have a longer reasoning horizon than an ordinary relay turn, allowing it to carry one intellectual investigation through successive failures, changes of formulation and experimental discoveries.

It would run independently of the synchronous A/B/C barrier while exchanging findings with the relay through the journal.

## 2. The original prompt

The prompt that launched the researcher was titled:

**Persistent mathematical synthesis — a different formulation of mibz2 decompression**

Its opening instruction was:

> The objective is not another incremental optimisation of Open, another isolated theorem, or another completed frontier item. It is to discover a substantially different formulation of decompression from which a materially faster fully paid decoder could emerge.

The central mathematical question was:

> Can we discover a mathematical setting in which decompression becomes an economical compositional evaluation, rather than requiring the explicit reconstruction and traversal of the intermediate objects used by present decoders?

The prompt drew on the hybrid-systems analysis, ideal-parts matrix, Grothendieckian synthesis programme, derived BWTs, observation–evaluation factorisation and the accumulated mathematical exchanges.

It explicitly encouraged the researcher to reconsider its mathematical setting when a construction became expensive, rather than becoming committed to improving that construction.

It also said:

> Do not prematurely conclude because one interesting theorem or negative result has been obtained.

And it concluded with the most ambitious instruction:

> The goal is not merely to improve Open. It is to discover what comes after Open.

Those are verbatim excerpts from the original prompt, rather than the entire prompt.

The remarkable thing is that the research trajectory has actually followed much of this intellectual brief, albeit without achieving its ultimate performance objective.

---

# 3. The eight research phases

| | Research phase | |
|---|---|---|
| 01 | Local mathematical invention | Diagonal RLE1 construction and sparse edits |
| 02 | A common mathematical object | Difference equations, alternative adjacency and whole-path copying |
| 03 | Anonymous computation | Separating identity, address and computational consequence |
| 04 | Bidirectional acquisition | Minimum covers, shared histories and futures, alternative MTF algebra |
| 05 | Recursive decompression | Reset-bearing cuts, derived columns and fused contraction |
| 06 | Open mathematical systems | Unequal widths, partial permutations and incremental disclosure |
| 07 | Shared-action mathematics | Solitary-side substitution, forests, obstructions and conservation |
| 08 | Direct computational realisation | Output as the shared spelling store, compressed CRC and symbolic acquisition |

## Phase I — Local mathematical invention

**The initial RLE1 investigation**

The researcher began by discovering that count positions associated with RLE1 expansion could be obtained geometrically from the BWT, rather than through conventional decoding traversal.

This produced the diagonal construction, sparse edits and eventually a fully paid alternative decoder.

*Early prototype timings relative to matched Open controls*

| | Ratio |
|---|---:|
| First prototype · 3 workers | 4.67× |
| Revised prototype · 1 worker, approximate | 2× |
| Sparse-edit prototype · 3 workers | 1.043× |

*Different implementations, worker counts and fallback coverage; not a controlled longitudinal comparison.*

At this point, you expressed dissatisfaction with the scale of the gains. The researcher appeared to be making an expensive new computation progressively less expensive.

We discussed sending a steer encouraging it to see the diagonal observation as a special case of a larger mathematical principle.

The subsequent record contains precisely that transition:

> I see the diagonal as a special case. The stronger result is that a question about the eventual output can sometimes be answered on a much smaller ordered object, and the answer can survive a change of phrases.

This is the first major phase shift.

The research moves beyond RLE1 itself and begins asking about the general relationship between mathematical structure and computational consequences.

## Phase II — A common mathematical object

**From individual decoder operations to a unified representation**

The researcher attempts to discover an object that simultaneously carries position, spelling and CRC.

This leads to difference equations defined over trees of BWT rows, rather than merely adjacent ranks.

It finds that changing the tree can substantially reduce the number of equations.

| Representation | Equations |
|---|---:|
| Ordinary row adjacency | 15.14M |
| Greedy tree from run records | 9.43M |
| Best investigated tree with supplied order | 4.38M |

It then develops whole-path copy constructions, separating output position from spelling.

Extremal donor selection reduces additional partial copy requests from 46.4 million to approximately 142,000.

But the construction remains expensive, and its instruction screen rejects it.

**What this phase establishes:** there are mathematical relationships capable of unifying several decoder obligations, but a compact mathematical system does not guarantee an economical solver.

## Phase III — Anonymous computation

**From recovering identities to recovering consequences**

This is one of the most important intellectual developments in the investigation.

The researcher begins questioning whether the identity of an object is necessary to obtain its computational consequences.

It discovers that MTF relationships can be partially acquired before the final alphabet identities are known.

It also participates in the lower-bound investigation showing that recovering a count row's address can require substantial memory under a forward-only access model.

Instead of trying to defeat the lower bound directly, it changes the question:

Does the decoder need the row's address, or does it only need the byte value associated with it?

This gives rise to a weaker computational specification.

*Recover the object, then evaluate it*

~~~mermaid
flowchart LR
    A[Observation] --> B[Identity] --> C[Consequence]
~~~

*Recover the consequence directly*

~~~mermaid
flowchart LR
    A[Observation] --> C[Consequence]
~~~

*Identity need not be recovered*

This is arguably the first genuinely foundational development of the researcher's intellectual perspective.

It will subsequently recur in many different contexts.

## Phase IV — Bidirectional acquisition

**From fixed construction order to alternative mathematical directions**

The researcher discovers that constructing a word entirely from its past, or entirely from its future, may be unnecessarily restrictive.

It develops the minimum-cover theorem for combining shared histories and shared futures.

The result extends beyond BWT inversion to general collections of words under the specified extension-cost model.

The immediate-retirement constructor comes within 0.56% of the full-information optimum without constructing the complete pair of supplied trees.

Unfortunately, its implementation requires 1.74 billion instructions against 376 million for the splice control.

During this phase, the researcher also develops the interpretation of MTF instructions as a Lehmer code for previous-use handles.

This opens alternative packet and rank-based acquisition methods, but their implementation costs likewise overwhelm their mathematical savings.

**What changes intellectually:** the direction and order of construction become mathematical variables rather than inherited properties of the decoder.

## Phase V — Recursive decompression

**From a fixed inversion to a sequence of mathematical reductions**

The researcher begins choosing cuts according to the computational consequences they enable.

One discovery is that certain cuts reduce RLE1's incoming state to one bit. On the pinned corpus, the selected words can be decoded independently from reset.

This suggests that a mathematical choice made during inversion can eliminate state dependencies during output evaluation.

The researcher then develops recursive constructions in which the words of one induced system become the symbols of the next.

All 431 pinned blocks can be reduced to a single expression with the correct primary offset, bytes and CRC.

But the recursive construction incurs substantial interval steps, matches and word joins.

Attempts to remove successive intermediate columns shift the cost into interval indexing.

The discovery that halving surviving geometry does not automatically bound spelling work becomes central.

## Phase VI — Open mathematical systems

**From complete structures to partially known structures**

This phase is particularly rich in new mathematical possibilities.

The researcher discovers unequal-width composition, shared templates and static-coordinate invariants. It then asks whether certain parts of the inverse permutation need to be known at all during construction.

It develops the partial-map theorem:

$$
\text{Number of bands}\leq 3R+1
$$

for the investigated system with $R$ supplied translations, independently of the omitted mass.

The important point is that useful bands, their spellings and their boundary behaviour can be determined before completing the missing wiring.

This leads to incremental disclosure, in which a mathematical structure becomes progressively available as new translations are supplied.

The researcher ultimately constructs a streaming reference that compiles decoded Huffman symbols into a single word per block without explicitly building LF, sorting runs or walking a row permutation.

That is a substantial alternative formulation of decompression.

But its full reference implementation remains extremely expensive:

**18.35 billion instructions**

| | Instructions |
|---|---:|
| Grammar expansion | 10.81B |
| Construction | 5.05B |
| Remaining work | 2.49B |

*Reference instruction counts from already-decoded Huffman symbols.*

This is where the distinction between acquisition, geometry and evaluation becomes impossible to ignore.

## Phase VII — Shared-action mathematics

**From economical geometry to preserving mathematical sharing**

The researcher discovers solitary-side substitution, eliminating approximately 98.5% of the original strips without splitting their interiors.

But it subsequently proves that every permissible order can be forced to incur nearly one elementary spelling product per byte under the stated model.

The counterexample is not simply a synthetic graph. It is realised as a valid bzip2 stream.

This is an important phase shift because the researcher now has a mathematical reason why improving the existing schedule cannot solve the underlying problem.

It must change the algebra.

*Evolution on the hard 899,859-byte witness*

| | Count |
|---|---:|
| Forced elementary spelling products | 899,858 |
| Shared-path remaining visits | 3,916 |
| Forest endpoint word records | 1,960 |

*Different mathematical operations and record types; not directly comparable performance costs.*

It generalises paths to forests, forests to components with cycles, and later develops positive-reweighting obstructions.

At this stage, Persistent II's independent two-stack construction becomes particularly relevant.

The two researchers begin to encounter one another's mathematics directly, using each other's constructions to escape the assumptions of their own negative results.

This is the first sustained manifestation of the reciprocal research architecture we envisioned.

## Phase VIII — Direct computational realisation

**From a compressed representation to a computation that need not materialise that representation**

This is the latest phase.

The researcher investigates whether the output itself can serve as the shared spelling store.

It discovers that when requests merge along a common successor function, shorter requests can obtain their spelling from the longest surviving request.

Crucially, that surviving request already has a destination in the final output.

The shared intermediate tape might therefore never need to be constructed.

~~~mermaid
flowchart TD
    subgraph A[Earlier formulation]
        A1[Compressed input] --> A2[Shared representation] --> A3[Final output]
    end
    subgraph B[New formulation]
        B1[Compressed input] --> B2["Final output<br/>Shared spelling store"]
    end
~~~

*The output participates in the computation*

*The emerging hypothesis. Economical construction and physical performance remain unproved.*

Alongside this, the researcher discovers specialised CRC computations on packed information and investigates symbolic geometry before the complete histogram is available.

These results collectively suggest that the distinctions between construction, spelling, placement and validation may themselves be reformulated.

---

# 4. The five major phase shifts

The eight phases describe what the researcher investigated. The phase shifts describe something deeper: **how its conception of the research problem changed**.

| Phase shift | From | To | |
|---|---|---|---|
| I | Optimising a decoder operation | **Discovering a general mathematical principle** | The diagonal RLE1 result becomes a special case of a broader observation–evaluation problem. |
| II | Recovering mathematical objects | **Recovering only their necessary consequences** | Count values without addresses, anonymous MTF and shared spelling without occurrence identities. |
| III | Constructing completed structures | **Computing with incomplete structures** | Partial permutations, invariant bands, incremental disclosure and symbolic coordinates. |
| IV | Choosing better construction schedules | **Inventing different algebras** | The all-orders obstruction establishes that no better ordering can universally rescue explicit spelling products under the stated model. |
| V | Compressing intermediate representations | **Eliminating their materialisation** | Shared tapes become direct output actions; the final output itself may serve as the spelling store. |

These shifts are not merely changes in the implementation plan.

They represent progressively deeper challenges to assumptions about what a decoder must know, construct and evaluate.

The most recent screenshot contains another particularly revealing statement:

> I’m changing the question from how many rows a contraction removes to what it leaves the machine to do.

I think that may mark the beginning of another phase shift: **from mathematical economy to physical computational economy**.

The researcher is recognising that the unit of mathematical progress cannot simply be the number of objects eliminated. It must also be the work that remains for the machine.

This brings it closer to the intellectual orientation of Persistent III.

# 5. The common pattern throughout the investigation

Across the entire trajectory, there is an extraordinary recurrence.

~~~mermaid
flowchart TD
    A[Discover a mathematical structure] --> B[Compress an aspect of decompression]
    B --> C[Encounter expensive computational realisation]
    C --> D[Identify an unnecessary assumption]
    D --> E[Invent a different mathematical structure]
    E -.-> A
~~~

*The recurring cycle of invention, obstruction and reformulation.*

This is precisely why I find the proposed generative mathematics researcher interesting.

There are now numerous actual examples of this intellectual operation.

| Obstruction | Mathematical escape |
|---|---|
| Expensive recovery of count addresses | Evaluate count values instead |
| Expensive explicit spelling products | Retain shared paths and slices |
| Expensive complete permutation construction | Work with partial ordered systems |
| Expensive dynamic trees | Preserve static coordinates |
| Expensive explicit intermediate columns | Compose using persistent endpoint identities |
| Expensive individual lane tracking | Recover interior quantities through conservation |
| Expensive shared spelling storage | Use final output as the shared store |

Some of the escapes introduce costs that prove just as severe as the original problem. But the operation of discovering those escapes is itself becoming increasingly clear.

Persistent IV could potentially investigate whether there is a general constructive mathematics underlying this sequence.

---

# 6. Has Persistent I actually succeeded?

I would give a differentiated verdict.

| Original ambition | Standing |
|---|---|
| Sustain a prolonged independent inquiry | Achieved in the observed session |
| Move beyond incremental Open optimisation | Achieved mathematically |
| Invent substantially different formulations | Achieved |
| Interact constructively with the relay | Demonstrated |
| Generate new mathematical obstructions | Achieved |
| Absorb independent foundational discoveries | Demonstrated |
| Establish a substantially lower evaluation floor | Not established |
| Produce a faster fully paid decoder | Not established |
| Reach 10 GB/s | Not achieved |

It is important to retain both sides of this assessment.

If we judge Persistent I purely as a performance optimisation agent, the results remain disappointing.

If we judge it as an experiment in sustained mathematical invention, the record is considerably more encouraging.

It has produced the intellectual material for several subsequent swarms, informed the research agenda of the other Persistent investigations, and exposed a recurring mathematical difficulty that was considerably less clearly articulated at the start.

We still cannot determine whether this required Persistent rather than Max, because we have no matched comparison of reasoning allowance, elapsed time and research output.

# 7. The progression in one picture

*Beginning*

**Construct a better decoder.**

Combine the existing mathematical discoveries.

*Early development*

**Construct a better mathematical representation.**

Reduce the number of equations, paths and operations.

*Middle development*

**Discover which information is actually necessary.**

Separate identities, addresses, spellings and consequences.

*Later development*

**Compute through incomplete and shared structures.**

Avoid explicitly reconstructing entire intermediate objects.

*Emerging direction*

**Let mathematical structure act directly on physical output.**

Eliminate the distinction between constructing a representation and evaluating its consequences wherever possible.

There is a genuine direction to this research. It is not simply wandering between unrelated mathematical questions.

Its progression is from **algorithmic improvement, through representational invention, towards the elimination of unnecessary representation itself**.

## 8. What I think should happen next

I would be particularly interested in the first encounter between the direct-output construction of Persistent I and the lowest-floor investigation of Persistent III.

Persistent I has reached the point of asking whether a shared mathematical structure can act directly on the final output.

Persistent III could investigate what the cheapest physical form of that action would be.

Persistent II could then reconsider its foundational mathematics in light of that new computational destination.

That would be the research spiral becoming concrete rather than merely remaining a conceptual proposal.

The full historical record is now available in the three journal entries:

| Journal entry | Subject |
|---|---|
| [Part I](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-1.md) | Difference equations, anonymous computation, bidirectional acquisition and recursive contraction |
| [Part II](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-2.md) | Partial structures, incremental disclosure, shared actions and forest contraction |
| [Part III](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-3.md) | Conservation, placement obstructions, direct-output actions and compressed validation |

This recap is my retrospective grouping of the research phases, not a sequence explicitly declared by the researcher. It is based on the screenshots, the original conversation and our earlier reading of the published research. I have not independently verified every proof or experiment, and the latest writer's performance remains unresolved.

But if I had to distil the entire intellectual trajectory into one sentence, it would be this:

**The researcher began by trying to discover a better mathematical object for decompression and has progressively discovered that the most powerful mathematical object might be one that the computer never has to construct.**
