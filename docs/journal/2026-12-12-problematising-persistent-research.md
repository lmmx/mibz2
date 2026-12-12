# Problematising the Persistent research programme

*12 December 2026 · ChatGPT response, recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown and Mermaid.*

Committed directly to `master`.

**[Persistent III — Midday research update](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-iii-midday-update.md)** · [Commit `6355e3b`](https://github.com/lmmx/mibz2/commit/6355e3bfe650beef39fa325b34b20efbc6795224)

The complete response prose is preserved, with the interactive visualisations converted into static Markdown. The screenshot archive remains a chat attachment.

---

# Problematising the Persistent research programme

I think we should now subject the entire research programme to the same degree of intellectual criticism that the researchers have been applying to their individual constructions.

We've reviewed an extraordinary quantity of mathematical activity. But there is a danger in our retrospective interpretation: because each investigation has developed coherently, and because their discoveries increasingly resemble one another, we may be mistaking **intellectual convergence for convergence upon a solution**.

Those are not the same thing.

I want to examine not only what the researchers have discovered, but whether their discoveries reveal something problematic about the questions we originally commissioned them to investigate.

## 1. Have we been optimising the wrong kind of mathematical economy?

Throughout the investigations, we have repeatedly celebrated a reduction in the number of mathematical objects.

| | Reduction | |
|---|---:|---|
| **Solitary-side substitution** | 98.5% | Original strips eliminated geometrically |
| **Predictive ordering** | 82% | Reduction from 18.67M to 3.36M counted ordering events |
| **Shared spelling** | 75.1% | Reduction in stored spelling for width-16 interior requests |
| **Static slices** | 94.2% | Rank requests eliminated by the improved reference |

*Different experimental quantities and baselines; these reductions cannot be combined or interpreted as decoder speedups.*

And yet none of these extraordinary reductions has produced a corresponding fully paid performance gain.

Perhaps we should stop interpreting this as a temporary difficulty in implementing the mathematics.

Perhaps it is telling us that **the number of mathematical objects is fundamentally the wrong proxy for the computational cost we are trying to eliminate.**

A compact representation can demand expensive interpretation. An expanded representation can permit extremely cheap SIMD operations. An algorithm that performs more logical work can finish sooner because that work is independent, contiguous and predictable.

Persistent I's immediate flat-spelling result is particularly important here. Its more explicit representation outperformed the sophisticated on-demand expression evaluator in the archived pool.

That is a counterexample to our own enthusiasm for non-materialisation.

We may need to replace our conception of mathematical economy with something closer to *economy of physical execution*, in which the price of an operation depends on the context in which it occurs.

## 2. Are the three researchers actually as independent as we think?

We launched them with different intellectual orientations.

| Researcher | Original orientation | Emerging orientation |
|---|---|---|
| I | Constructive synthesis | Eliminate unnecessary computational knowledge |
| II | Foundational invention | Discover structural invariants and direct construction laws |
| III | Inverse computational design | Discover economical evaluation and exceptional-event representations |

But look at what they have actually spent much of their time doing.

All three repeatedly investigate interval systems, contractions, shared words, reduced permutations, endpoint relationships and alternative forms of spelling.

Their convergence might be evidence that they are approaching an important common mathematical structure.

**Alternatively, they might be converging because they share an inherited conception of the problem.**

They have read the same journal, absorbed the same mathematical vocabulary, worked with the same corpus and been exposed to the same successful historical invention: Open.

Even when they attempt to transcend Open, they may remain intellectually within its mathematical world.

~~~mermaid
flowchart LR
    subgraph S[Inherited mathematical problem space]
        I[I] --- C["Convergence<br/>within the setting"]
        II[II] --- C
        III[III] --- C
    end
    C --> X["Does the breakthrough require escaping the setting itself?"]
~~~

This is a serious problematisation of our original Grothendieckian ambition.

We asked the researchers to discover a different mathematical setting. But perhaps we have given them so much accumulated mathematics that they have become exceptionally good at exploring the internal possibilities of that mathematics, rather than discovering its exterior.

I would want at least one intellectual trajectory to question whether contraction, induction and compressed permutation geometry should remain the organising concepts at all.

## 3. Have we confused compressibility with decompression?

The underlying assumption throughout much of the research is that because the original information has a compact description, the process of recovering it should admit a correspondingly compact computation.

But there is no general reason why that must be true.

Consider two kinds of complexity:

| Descriptive complexity | Computational complexity |
|---|---|
| How much information is required to specify an object? | How much work is required to realise that object? |
| Can many words share one representation? | Can their occurrences be evaluated without costly dependencies? |
| Can a permutation be specified compactly? | Can its consequences be computed cheaply? |
| Can ordering be described by sparse exceptions? | Can those exceptions be acquired and applied economically? |

A compressed description might actually encode a very difficult computation.

This is particularly relevant to bzip2 because the compressed input contains information about the text through the lexicographic ordering of its rotations, rather than directly through its final output order.

We have repeatedly discovered that the spelling is economical but the **relationship between spelling and position** is expensive.

Persistent I's placement obstruction makes this especially clear: even when considerable information about RLE1 edits is held fixed, their placement can encode an arbitrary permutation.

That result does not prove an expensive decoder is inevitable. But it challenges the intuition that a small number of spelling descriptions necessarily means a small amount of ordering work.

Perhaps the breakthrough requires abandoning the expectation that the *representation* of the computation should resemble the compression of the *data*.

## 4. The irregular remainder may expose the central flaw

I think the most important observation in the latest recordings is that approximately 17% of the bytes account for nearly 63% of Open's visits.

*Composition of decoded material · Reported historical analysis*

| | Irregular remainder | Other material |
|---|---:|---:|
| Share of bytes | 17% | 83% |
| Share of visits | 63% | 37% |

**≈8.3×**

The relative visit density per byte in the irregular material compared with the remainder.

*Derived from the reported proportions. This does not imply an 8.3× difference in elapsed-time cost per byte.*

What if the research has predominantly been directed towards the part of the decoder that is already mathematically tractable?

Open is already exceptionally good at exploiting repeated structure.

Its remaining work may be disproportionately composed of the cases that resist precisely the kinds of mathematics we have been developing.

In that case, inventing more powerful methods of grammatical sharing and geometric contraction might have diminishing returns.

The GUID investigation is interesting because the individual identifiers are largely unique. There is comparatively little opportunity to share their complete spelling.

Yet their constituent symbols, lengths, boundaries and ordering mechanisms have structure.

This suggests a distinction much deeper than long words versus short words.

### Equality of content versus equality of action

**Sharing through content**

~~~text
A B C D
A B C D
A B C D
A B C D
~~~

The data repeats, so its evaluation can be shared.

**Sharing through transformation**

~~~text
A 7 C 9
B 2 E 1
D 8 F 0
C 4 A 6
~~~

The data differs, but the operation applied to it may be identical.

We have done a tremendous amount of mathematics in the first category.

Perhaps the more important invention lies in the second.

But even here, I want to problematise our latest enthusiasm. SIMD, stable partitioning and batched permutation operations already embody versions of action sharing. Simply identifying this concept does not constitute a breakthrough.

The new mathematics would need to establish how a substantially larger portion of the **actual dependent routing computation** can be converted into independent or collective operations, without paying an equivalent cost to discover the groups.

That is the hard part.

---

## 5. The oracles may be giving us a misleading conception of possibility

Persistent III was launched partly because we discovered the 62.19 ms and 78.39 ms oracle floors.

These experiments established that certain arrangements of supplied information permit very fast decoding consequences.

But there is a subtle danger.

An oracle that supplies an economically evaluable object can demonstrate the value of that object. It does not demonstrate that the object is economically constructible.

We now have many examples of this.

| Supplied mathematical object | Evaluation | Fully paid alternative |
|---|---:|---:|
| Persistent II's final copy plan | 209 ms | 3,739 ms |
| Persistent II's unordered records | 259 ms | 3,739 ms |
| Height-theory records | 347 ms | 6,072 ms |

*Single-worker VM experiments from different investigations. The numbers are not directly comparable across rows.*

The gaps are enormous.

Perhaps the cheap evaluation is cheap precisely because the expensive computation has already been performed in the creation of its input.

The research question should therefore not simply be:

> How do we construct this valuable oracle object cheaply?

It should also be:

> Is there a mathematical reason to believe that this oracle object admits a cheap constructive origin?

That is a much stronger demand.

## 6. The acquisition problem may not be a stage of decompression

This is where I think our original inverse-design conception needs to evolve.

We have generally treated the decoder as possessing two conceptual sides:

$$
\text{Compressed input}
\xrightarrow{\text{acquisition}}
\text{Representation}
\xrightarrow{\text{evaluation}}
\text{Output}.
$$

Persistent I improves acquisition. Persistent II invents representations. Persistent III establishes evaluation opportunities.

This seems like a sensible division of intellectual labour.

But what if this division itself perpetuates the problem?

Every time we invent an economical representation, we create another acquisition problem. Every time we discover a cheaper evaluator, we must construct something that it can evaluate.

The breakthrough may not consist in discovering the correct intermediate representation.

It may consist in discovering a computation that cannot meaningfully be divided into acquisition and evaluation in this way.

*Our inherited conceptual model*

~~~mermaid
flowchart LR
    A[Input] -->|Acquire| B[Representation]
    B -->|Evaluate| C[Output]
~~~

*Alternative conception*

~~~mermaid
flowchart TD
    A[Compressed observations become available] --> B["Joint evolution of sufficient state<br/>Acquire · route · certify · resolve · emit"]
    B --> C[Exact ordered output]
~~~

*A speculative architectural reformulation, not an established executable decoder.*

This is where the symbolic pre-EOB contacts, anonymous MTF, sparse candidate certification and incremental disclosure become especially interesting.

They all suggest that different computational consequences can become available at different moments, without the entire underlying structure becoming known.

But their existing implementations have not demonstrated that enough of this information becomes available early enough, or cheaply enough, to justify the new organisation.

We need to establish that rather than assume it.

---

## 7. Have the researchers become trapped in a recurring dialectic?

There is an almost uncanny pattern in their investigations.

~~~mermaid
flowchart TD
    A[Discover a compressed mathematical object] --> B[Encounter expensive acquisition]
    B --> C[Invent a weaker representation]
    C --> D[Encounter expensive evaluation]
    D --> E[Invent another mathematical object]
    E -.-> A
~~~

*Is this a spiral towards a breakthrough, or a cycle of relocating computational costs?*

Our previous interpretation was that this sequence represented intellectual development.

And it does.

But its repetition is now sufficiently pronounced that we should ask whether it also constitutes a failure mode.

The researchers encounter an expensive operation, invent a mathematical escape from it, and discover another expensive operation.

At each step, the mathematics becomes richer. The decoder does not become proportionately faster.

There may be an important mathematical reason for this.

Perhaps some quantity is being approximately conserved across these transformations: not necessarily a number of operations, but some combination of information acquisition, dependency resolution, data movement and output placement.

I am **not** proposing that such a conservation theorem has been established.

But it would be a fascinating research question.

When we eliminate one kind of computational obligation, which other obligations must increase? Under what assumptions can they all decrease simultaneously?

This is potentially a much more concrete subject for our proposed Persistent IV than the general ambition of generative mathematics.

Instead of merely generating transformations, it would investigate **which transformations can escape the apparent tradeoffs that have characterised every existing invention**.

## 8. Are we still treating physical performance as an external test of mathematics?

The research generally proceeds like this:

1. Invent mathematics.
2. Construct an executable reference.
3. Measure it.
4. Discover that it is slow.
5. Return to the mathematics.

That is intellectually productive, but it treats the physical machine largely as an examiner of completed mathematical constructions.

What if the physical constraints ought to enter the mathematics itself?

For example, a useful mathematical operation on this machine might not be defined merely by its semantic effect or its number of logical operations.

Its definition might also include:

| Physical property | Mathematical question |
|---|---|
| Locality | Which information must be simultaneously available? |
| Dependency depth | Can multiple evaluations proceed without one determining the address of the next? |
| Working-set size | Can the relevant state remain in private cache? |
| Vectorisability | Can one operation act on several independent instances? |
| Communication | Which information must pass between workers? |
| Placement | Can the consequence be written where it will ultimately be consumed? |

Two mathematically equivalent algorithms may have profoundly different properties under these constraints.

Perhaps the new mathematical setting should be one in which these physical distinctions are represented intrinsically.

The aim would no longer be to discover an elegant mathematical object and then find out whether it runs well.

The aim would be to discover an object whose very construction reflects the physical organisation of economical computation.

---

# 9. We should re-examine what the 10 GB/s target demands

| | Time |
|---|---:|
| Fully paid reference | 151.92 ms |
| Target | 83.88 ms |

**55.2% remains · 44.8% removed**

*Required reduction in fully paid elapsed time.*

Consider also the earlier physical experiments.

| Existing physical measurement | Time |
|---|---:|
| Best composed oracle | 62.19 ms |
| Oracle with real MTF/RLE2 | 78.39 ms |
| Pool with real scanning but supplied downstream information | 98.74 ms |
| Fully paid pool reference | 151.92 ms |

The real-scanning pool already exceeds our target despite receiving substantial information for free.

This should profoundly influence the research.

Even if we found a wonderful new mathematical method for inversion tomorrow, the resulting decoder could still fail because the remaining computational architecture consumes too much of the budget.

Conversely, the measured oracle floors are not universal lower bounds. A different architecture could change them.

What we need is not simply a cheaper inversion algorithm, but a **different joint physical regime for the entire computation**.

That may require changing how the entropy stream is processed, how work is distributed, how much information is materialised, and how output is produced and consumed.

## 10. Three competing breakthrough hypotheses

I would now deliberately distinguish three hypotheses rather than assume the latest convergence is the correct direction.

*Hypothesis A*

### The missing mathematical representation

There exists a compressed geometry in which acquisition, ordering, spelling and placement are jointly economical.

**Supporting evidence:** two-stack mathematics, right-end addresses, shared actions, predictive event systems.

**Problem:** every substantial realisation so far has encountered expensive acquisition or evaluation.

**Decisive test:** a new representation whose acquisition and evaluation both demonstrate credible savings against the corresponding paid obligations.

*Hypothesis B*

### The missing mathematics of irregularity

The greatest opportunity lies in collectively evaluating unique or weakly repetitive material through shared computational actions.

**Supporting evidence:** the concentration of visits in short irregular regions, anonymous ranks, predictive ordering and fixed-width evaluation.

**Problem:** finding the collective actions may be as expensive as the operations they replace.

**Decisive test:** substantially fewer dependent operations on held-out irregular material, including the full price of acquiring and placing it.

*Hypothesis C*

### The missing computational architecture

The breakthrough does not require an extraordinarily compact representation. It requires a different organisation of information availability, memory traffic and independent execution.

**Supporting evidence:** flat spelling, the absorbing-sentinel tour, and the historical oracle crossing obtained by removing unnecessary scratch traffic.

**Problem:** current measured improvements remain modest and sensitive to concurrency.

**Decisive test:** a fully paid interaction experiment establishing that several changes jointly move the decoder into a materially cheaper physical regime.

These hypotheses are not mutually exclusive.

But treating them separately is important. Otherwise, every new discovery gets assimilated into the same optimistic interpretation, and we never find out whether that interpretation is wrong.

---

# 11. What I would want the three researchers to confront

I would not yet give them another set of specific implementation assignments.

Instead, I would want each to encounter a serious intellectual challenge to the direction it has developed.

| Researcher | Problematisation |
|---|---|
| **I — Constructive synthesis** | Are you genuinely eliminating work, or discovering alternative ways of representing work that ultimately must still be performed? What would collective evaluation look like where the spelling itself does not repeat? |
| **II — Foundational invention** | Are your structural invariants describing the complexity that matters physically? Can you discover a mathematical setting in which dependency, locality and simultaneous execution are intrinsic rather than subsequent implementation concerns? |
| **III — Inverse computational design** | Are your cheaper evaluation destinations constructively accessible, or cheap precisely because the oracle has already performed the difficult computation? Can acquisition and evaluation be co-designed rather than successively restored? |

There is also a challenge common to all three:

**What would convince you that your current intellectual direction is fundamentally mistaken, rather than merely incompletely implemented?**

I think every researcher should have an answer to that question.

Without one, Persistent risks becoming an inexhaustible generator of increasingly sophisticated reformulations of an unproductive idea.

## 12. What would constitute genuine progress from here?

We should increasingly distinguish between four levels of achievement.

| Achievement | What it establishes |
|---|---|
| A theorem or exact construction | Something mathematically new is possible. |
| A cheaper supplied evaluator | There is a computational destination worth investigating. |
| A cheap constructive origin | There is a credible path from the compressed input to that destination. |
| A fully paid physical improvement | The mathematics has changed the performance of the decoder. |

The first two levels are now extremely well populated.

The third is the principal research deficit.

The fourth remains largely unrealised.

This is why I would not judge the next phase by how many new mathematical structures the researchers produce. I would judge it by whether they establish a **constructive bridge between the mathematical possibilities already discovered and a genuinely different physical computation**.

# 13. A problematisation of our own research method

We have encouraged interiority, independence, escalation, reciprocal transformation and intellectual risk.

Those were worthwhile experiments.

But there is also a danger that we are creating an intellectually self-reinforcing environment. Every mathematical discovery generates journal entries, new conjectures, new swarms and further mathematical investigations.

The system is very good at reproducing the conditions for mathematical activity.

It is not yet demonstrably good at reproducing the conditions for a performance breakthrough.

That distinction matters enormously.

Perhaps the next escalation should not be towards more abstraction, more researchers or even more synthesis.

Perhaps it should be towards making the collective capable of **questioning its own mathematical conception of progress**.

I still believe the Persistent experiment has produced substantial research value. The executable constructions, counterexamples and structural theorems are real achievements. But the accumulated evidence now demands more than another expression of confidence in their eventual synthesis.

My strongest current hypothesis is that we have spent too much effort seeking a compression of the mathematical representation of decompression, when what we actually need is a different organisation of its execution.

The two might eventually coincide. But we have no right to assume that they will.

I would preserve this uncertainty when we formulate the coordinated interventions. This assessment draws on all three recorded trajectories and our previously inspected journal evidence; the proposed common tradeoff, action-economy hypothesis and alternative architecture are interpretations to investigate, not established mathematical results.

**Perhaps what comes after Open is not a more powerful mathematics of compression. Perhaps it is a mathematics of computation in which the distinction between compressible and incompressible material becomes much less important.**
