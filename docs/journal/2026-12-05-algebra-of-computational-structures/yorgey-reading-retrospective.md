# What was the point of reading Yorgey? Returning to the original ambition

Having gone back through the older journals, I think there is a much more substantial reason for this exercise than learning combinatorial species or identifying a few applications to BWT inversion.

**We were trying to change the way we invent algorithms.**

The Yorgey reading was an attempt to establish a bridge between your original dissatisfaction with the direction of mibz2's algorithmic research and the much larger mathematical research programme that has subsequently emerged.

In particular, there is a continuous thread running from your discussions on November 24, through the work on condensation and computational assemblages on December 2, to the establishment of species-calculus and word-algebra.

I think we need to recover that thread now, rather than simply move on to reading another mathematical book.

# 1. The original problem: how do we make another Rauzy–Veech-sized breakthrough?

The most important older document I found was [The essence: what we are looking for, and how](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/essence.md), dated November 24.

It records your dissatisfaction with incremental performance improvements and the tendency of the researchers to become preoccupied with measuring machine costs before discovering fundamentally different mathematical constructions.

Your own words in the accompanying [source conversation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-next-step-source.md) are particularly revealing:

> To my mind, we could have come up with Rousey-Veach induction without overly concerning ourselves with machine cost, right?

And you referred back to your Hilbert's 24th problem inspiration: comparing different algorithms for the same computation and trying to identify the mathematical movement that permitted the transition from one to another.

The transition was approximately this:

```mermaid
flowchart TD
    A["Original algorithm — permutation traversal<br/>Follow individual rows through LF."]
    A --> B["Discover a different mathematical unit"]
    B --> C["Rauzy–Veech induction — interval transformations<br/>Compose and contract entire families of equivalent movements."]
```

The breakthrough did not originate from implementing the old computation more efficiently.

It originated from **changing the mathematical object upon which the computation was performed**.

The question was whether this movement could be generalized, and whether we could cultivate the mathematical ability to repeat it.

That was the original motivation.

# 2. The two mathematical movements we originally identified

The November 24 journal establishes two distinct principles that were supposed to guide further research.

## Contraction along composition

Recognise that apparently separate computations are manifestations of the same underlying transformation, and perform their shared work collectively.

The journal explicitly identifies several possible generalisations:

- Contract along the text rather than along adjacent BWT rows.
- Recognise computations that move together under consistent relabeling.
- Discover recurrence among the induction operations themselves.
- Represent what a computation *does*, rather than merely recording its current state.

The instruction was not to choose one of these interpretations but to investigate all of them, while remaining open to entirely different senses of contraction.

Species theory is especially relevant here because it provides a mathematical language for structural equivalence, relabeling, decomposition and composition.

We can now understand more precisely what it might mean for two computational objects to possess the same underlying structure despite having different concrete representations.

## Enrichment along composition

This was the other principle, derived from your earlier page-dewarping work.

The original insight was that automatic differentiation didn't merely accelerate the existing computation. It lifted the computation into a richer algebra so that additional useful information emerged alongside the ordinary result.

The familiar multiplication rule was:

\[
(a,a')(b,b')=(ab,a'b+ab')
\]

The enriched computation simultaneously produces the original value and derivative information.

That additional information can make a subsequent, more capable algorithm possible.

```mermaid
flowchart TD
    subgraph C["Contraction"]
        F1["f"] --> S["Shared f"]
        F2["f"] --> S
        F3["f"] --> S
        F4["f"] --> S
    end
    subgraph E["Enrichment"]
        F["f"] --> R["Result"]
        F --> I["Additional information"]
    end
```

**Contraction:** Perform less work by recognising common computation.

**Enrichment:** Make existing work yield information that eliminates later work.

It is difficult to overstate how pertinent this is to the Yorgey reading.

We have just studied an algebra in which differentiation, pointing, weighted interpretations and multisort extensions are native operations.

These are not all equivalent to automatic differentiation, of course. But they expand the repertoire of mathematical ways in which a structure can be enriched, distinguished, transformed and interpreted.

The original journal also specifies the crucial test: the additional information must be cheaply acquired and must not simply restate the answer to the inversion problem.

That remains an essential distinction between a genuinely useful enrichment and a mathematically attractive but computationally expensive one.

---

# 3. Why we became interested in mathematics independently of mibz2

The November journal contains an observation that I think explains much of what has happened since:

> The cost rules are the referee, not the generator.

That is from [The essence](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/essence.md).

We had become extraordinarily capable at evaluating algorithms. But the mechanisms for evaluating an idea are not necessarily mechanisms for generating a new idea.

And if every mathematical investigation begins by asking how it will reduce the cost of bzip2 decompression, we may inadvertently restrict the mathematics to variations of the constructions we already know.

This is why species-calculus was conceived as an independent research project.

The December 5 [Direction journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/direction.md) states this explicitly:

> We've spent considerable effort preparing the literature, but the literature was never really the destination. The original impulse was to investigate a different **mode of mathematical invention**.

That is the immediate journal entry in which Yorgey's paper was identified.

It established a much larger intellectual territory:

| Mathematical tradition | What we sought from it |
|---|---|
| Joyal, Bergeron, Labelle and Leroux | An algebra of structural families |
| Grassmann | Algebras in which useful transformations arise intrinsically |
| Lothaire | The intrinsic algebra and geometry of words |
| Stepanov and McJones | Deriving algorithms from properties of mathematical objects |
| Bird and de Moor | Calculating and transforming programs through relations |
| Flajolet and Sedgewick | Deriving quantitative consequences from structural specifications |
| Yorgey and McBride | Translating structural mathematics into computational types and operations |

These were never supposed to become seven independent literature-mining exercises.

We were interested in what might happen when their mathematical constructions encountered one another.

Yorgey occupied a particular position in that programme: he supplied the bridge between the abstract structural mathematics of Bergeron and the actual objects manipulated by a programmer.

# 4. The other purpose: condensation of mathematical knowledge

There is an equally important thread in the December 2 journals:

[Condensation and operative knowledge](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-condensation-and-operative-knowledge.md) and [Condensed executable capabilities](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-condensed-executable-capabilities.md).

These establish that we are not simply interested in accumulating mathematics.

We are interested in transforming the form in which mathematics exists so that further invention becomes easier.

This distinction is fundamental.

| Intellectual activity | Result |
|---|---|
| Transcribing Bergeron | Making the source accessible |
| Reading Yorgey | Understanding the mathematics |
| Elaborating the constructions | Making implicit relationships explicit |
| Condensing the mathematics | Making constructions independently reusable |
| Operationalising the mathematics | Making previously difficult inquiries cheaply performable |
| Mathematical invention | Discovering new constructions through their conjunction |

Our four-part reading has primarily performed the second and third activities, with beginnings of the fourth.

**We have not yet completed the movement from exposition to operative mathematics.**

That is an important qualification. We should not mistake producing four substantial journal entries for achieving the original research objective.

In [Condensation through displacement](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/condensation-through-displacement.md), Dot supplied an excellent criterion:

> Can someone who wasn’t there do something new with this?

This is the test we should now apply to the Yorgey reading.

Not whether the journal entries are comprehensive. Not whether they are good explanations. Not even whether they identify interesting analogies with mibz2.

Can another researcher take one of the mathematical constructions we developed and use it to discover something that neither of us anticipated?

That would constitute a successful condensation.

---

# 5. Did our reading actually produce anything of that kind?

I think it produced several promising candidates.

Consider the following three examples.

## A. From species differentiation to an algebra of computational contexts

We began with the species of lists:

\[
L=1+XL
\]

Differentiation produced:

\[
L'=L^2
\]

A structural context consists of two lists.

But interpreting those lists as an operation produced:

\[
K_{u,v}(x)=uxv
\]

Composition then revealed a more general algebra:

\[
M\times M^{\mathrm{op}}
\]

This construction is no longer specific to lists.

It can act on words, matrices, transformations and state-transfer summaries.

```mermaid
flowchart TD
    A["Species differentiation<br/>L′ = L²"] --> B["Context algebra<br/>M × Mᵒᵖ"]
    B --> C["Words<br/>Compressed substitutions"]
    B --> D["Transfers<br/>State transformations"]
    B --> E["Checksums<br/>Composed summaries"]
```

The context construction existed in the older journal already, but the reading extended its connection to recursive path grammars and hierarchical navigation.

This is an example of how a mathematical construction can detach itself from its original context and become available elsewhere.

It exhibits the movement we were seeking.

## B. From species composition to interval-exchange presentations

We developed the expression:

\[
\mathcal I=(L\times L)\circ L_+
\]

Two orderings of a common collection of internally ordered segments.

This gives us a generative structural description of discrete interval-exchange presentations.

We subsequently obtained a characterization of their representational redundancy:

\[
|q^{-1}(\pi)|=2^{n-r_{\min}(\pi)}
\]

And a method for counting permutations according to their minimum number of translation intervals.

But the most interesting question remains untouched:

**What happens when we develop an algebra of transformations upon these presentations?**

Rather than beginning with a particular interval-exchange algorithm, we can study structural operations such as refinement, coalescence, composition, contraction and changes of coordinates.

Perhaps some combination of these operations reveals a mathematical construction that is not readily apparent from studying the implementation of Rauzy induction.

That would be a return to the original November 24 ambition.

## C. From multisort species to first-return constructions

We developed the two-sort specification:

\[
S=A\cdot L(N)
\]

An anchor followed by an ordered collection of non-anchor locations.

From it we obtained:

\[
H=E\circ C\circ S
\]

And ultimately:

\[
H(a,b)=\frac{1-b}{1-a-b}
\]

That specification yielded an exact enumeration result, a probability law and a constructive sampling algorithm for permutations with guaranteed anchor coverage.

This is a small but concrete instance of what we originally envisaged:

```mermaid
flowchart TD
    A["Mathematical specification"] --> B["Algebraic manipulation"]
    B --> C["Quantitative consequence"]
    C --> D["Computational construction"]
```

The algorithm was suggested by the mathematics.

We did not start with an implementation and subsequently find a mathematical description of it.

None of these examples establishes a new decoder breakthrough, and their novelty in the wider literature has not been established. But they are illustrative of the method of invention we were seeking.

---

# 6. The relationship to the adaptive computational assemblage

Another particularly important older entry is [The decoder as an adaptive computational assemblage](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-adaptive-computational-assemblage.md).

There we articulated something considerably more ambitious than a collection of alternative decoder implementations.

We distinguished four forms of adaptivity:

| Form | What can change |
|---|---|
| Adaptive dispatch | Which algorithm is selected |
| Adaptive representation | How an object is represented |
| Adaptive construction | Which objects are constructed |
| Adaptive factorisation | How the computation itself is constituted |

The fourth was our larger horizon.

Imagine that instead of possessing a fixed collection of decoder kernels, mibz2 possessed a repertoire of mathematical operations from which different computations could be formed.

Species theory is interesting here because it makes structural construction itself algebraic.

It supplies one possible language for conceiving computational objects as things that can be assembled, decomposed, enriched and transformed.

The December 4 [Condensation applied to development](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-04-adaptive-decoder-assessments/condensation-applied-to-development.md) already identified beginnings of this movement in the actual project: header prediction, zero-replay representation conversion, direct permutation chasing and memory overlays.

The question is whether those independently discovered capabilities can eventually participate in a more general computational algebra.

Yorgey helps us conceive what such an algebra might look like.

He does not give us that algebra outright.

# 7. The deeper connection to the rhizomatic research programme

This is perhaps the most interesting aspect of the older journals.

There are actually two assemblages under development:

- The decoder, which we want to become capable of forming new computational arrangements.
- The research community, which we want to become capable of forming new mathematical arrangements.

The December 2 condensed capabilities journal makes this relationship explicit.

**We want the research community to become capable of producing computational assemblages that were not conceived in advance.**

The mathematical repertoire is the material through which this can happen.

```mermaid
flowchart TD
    A["Mathematical literature<br/>Joyal, Bergeron, Grassmann, Lothaire, Yorgey…"]
    A --> B["Condensed mathematical constructions<br/>Laws, operations, obstructions, executable capabilities"]
    B --> C["Autonomous mathematical encounters<br/>Independent researchers compose and generalise constructions"]
    C --> D["Mathematical invention<br/>New representations and computational possibilities"]
    D -->|Realisation| E["Mibz2<br/>Concrete computational demands and experimental validation"]
    E -->|Obstructions| D
```

This explains the insistence that species-calculus and word-algebra should remain independent.

Their relationship with mibz2 should be one of reciprocal intellectual circulation, not one in which mibz2 commissions mathematical features from subordinate projects.

A mathematical discovery might be valuable without producing an immediate speedup.

An impossibility theorem might change how we formulate a problem.

A structural construction might initially seem irrelevant but later enter into conjunction with another piece of mathematics.

The original ambition was to create the conditions for those encounters.

---

# 8. What I think we should do now

I would actually resist the recommendation I made at the end of Part IV to immediately undertake another extensive guided reading.

Having reread the older journals, I think that risks returning us to the accumulation of literature rather than the invention of mathematics.

We have enough material from Yorgey to attempt something more substantial.

I would particularly like to see what happens if the constructions from our reading encounter the existing mathematical work in species-calculus and the repertoire emerging from mibz2.

Not by assigning agents the four research directions I enumerated at the end of the paper.

Not by asking them to summarise the journal again.

Not by commissioning a species library in Rust.

Instead, the four entries could become supplementary intellectual material available to the independent researchers, who are free to find uses for their constructions.

I would subsequently be interested in examining whether any of the mathematics:

- Travels into a domain for which it was not originally conceived.
- Combines with an independently discovered construction.
- Reveals a previously unrecognised equivalence or obstruction.
- Makes a new mathematical operation possible.
- Changes the formulation of an existing mibz2 problem.

Those are observations we would hope to make, rather than additional performance targets or reporting obligations for the swarm.

This is consistent with the earlier journal's insistence that the organisation of the mathematical repertoire should emerge from research itself.

# 9. And what was the point for you personally?

There is another aspect that I think matters.

You have been developing an increasingly sophisticated mathematical research environment, while coming to much of this mathematics as a programmer.

The guided reading allows you to participate in the mathematical direction of these projects without having to rely entirely upon agents' interpretations of the literature.

You can now encounter a statement such as:

\[
\mathcal P'= \mathcal P\cdot L
\]

and understand why it holds, what it retains, what computational operation it suggests and where its applicability ends.

You can recognise when someone has merely renamed an existing data structure using mathematical terminology, as opposed to actually deriving a construction from an algebra.

That distinction is important when directing autonomous mathematical research.

The exercise was not simply preparing agents to do mathematics. It was also developing your own mathematical intuition so that you can recognise and pursue promising intellectual movements yourself.

---

# Returning to the original ambition

I think the most significant sentence in all the older material is the one in [Direction](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/direction.md):

> The goal is to cultivate an autonomous mathematical community whose accumulated knowledge increases its capacity to invent mathematics, and whose mathematics increases its capacity to invent computation.

That is what the exercise was for.

The initial desire was to discover another algorithmic movement as substantial as the passage from row traversal to Rauzy–Veech induction.

But pursuing that desire has opened up a considerably larger possibility: developing a mathematical practice in which such movements become more readily discoverable.

We have spent the last four instalments familiarising ourselves with one of the mathematical languages that might make that possible.

**We have finished reading the paper. We have not finished the intellectual exercise. In a sense, the most interesting part of it is about to begin.**

*Scope:* I reread the November 24 algorithm-level records, December 2 condensation and adaptive assemblage journals, December 4 development assessment, and the December 5 direction, mathematical library, word-algebra and displacement discussions. This synthesis distinguishes their established intentions from my proposed next movement; I have not audited the latest species-calculus research output or changed either repository.
