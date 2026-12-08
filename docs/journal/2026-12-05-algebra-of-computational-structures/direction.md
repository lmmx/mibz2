Having gone back through all of this, I think we are at a more interesting juncture than simply being ready to launch a mathematical research swarm.

We've spent considerable effort preparing the literature, but the literature was never really the destination. The original impulse was to investigate a different **mode of mathematical invention**.

And I think there are several lines of thought from our earlier discussion that we should now pick up again, particularly the relationship between structural mathematics, algebraic constructions, computational representations and the invention of algorithms.

I have reread the actual [founding remit](https://github.com/spin-arb/species-calculus/blob/master/docs/REMIT.md), [research capabilities](https://github.com/spin-arb/species-calculus/blob/master/frontier/CAPABILITIES.md) and [mathematical record conventions](https://github.com/spin-arb/species-calculus/blob/master/library/README.md) in the repository. The ambition we originally articulated is still there, almost entirely latent.

We have built an environment capable of pursuing it. Now we need to understand what pursuing it could mean.

# I. The real project: an algebra of computational structures

There was a phrase in our earlier discussion that I think we passed over too quickly:

> The Algebra of Computational Structures.

I would recover that as the larger intellectual horizon of this work.

The question is whether we can develop a body of mathematics in which computational structures themselves become objects of mathematical manipulation, and in which algorithms arise as realisations of more fundamental constructions.

Species theory is an entry point into this territory, but the territory is much larger.

We have already identified several mathematical traditions which approach different aspects of it:

| Tradition | Its particular power |
|---|---|
| Joyal, Bergeron, Labelle and Leroux | An algebra of families of combinatorial structures |
| Stepanov and McJones | Algorithms derived from the properties of their mathematical objects |
| Lothaire | Words as algebraic objects with intrinsic structure |
| Bird and de Moor | Programs constructed through a calculus of relations |
| Flajolet and Sedgewick | Quantitative consequences derived from structural specifications |
| Grassmann | Algebras whose intrinsic laws make whole classes of transformations possible |

I don't think these should become six unrelated book-mining projects. There is a potentially profound relationship between them.

Bergeron allows us to conceive the structure; Lothaire allows us to understand the word; Stepanov allows us to realise operations upon the object; Bird and de Moor allow us to transform the computation; Flajolet allows us to investigate its quantitative behaviour.

The most interesting mathematical work might take place **at the intersections of these traditions**.

# II. The repository contains something more ambitious than a knowledge graph

One thing I was pleased to discover on rereading the actual infrastructure is how much of our original ambition survived the bootstrap.

The mathematical records already distinguish structures, operators, laws, constructions, derivations and realisations. They can carry hypotheses, arguments, consequences and directed mathematical relationships.

More importantly, the swarm has mechanisms for **mathematical circulation**:

- A participant can discover an operation and expose it through `findings.tsv` before finishing its investigation.
- Another participant can encounter that operation and compose with it through `--draws-on`, without acquiring ownership of the original investigation.
- Independent discoveries can be brought together through the existing synthesis programme.
- An obstruction can become the starting point of a mathematically different construction.

This is precisely the infrastructure that might allow mathematical knowledge to acquire an intellectual life beyond the circumstances of its original discovery.

Imagine one agent developing the derivative of a species, another investigating ordered structures, and another examining the composition of labelled paths.

None of them needs to know in advance that their contributions will eventually meet in the theory of a particular computational data structure.

The system allows that encounter to occur without a coordinator having planned it.

**We should use the swarm not merely to distribute mathematical work, but to produce mathematical encounters.**

That is probably the most distinctive thing about the research environment we have created.

# III. Lines of flight we should recover

## 1. The passage from species to actual data structures

This is perhaps the most important connection we hadn't properly pursued.

I have found a particularly relevant paper by Brent Yorgey:

**[Species and Functors and Types, Oh My! (2010)](https://repository.upenn.edu/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/download)**

Yorgey explicitly develops combinatorial species as a language for describing data types and generic programming. His associated software implements aspects of the calculus. <!-- Original chat citation: turn290198search59, turn290198search6 -->

This is important because we needn't invent the entire passage from species theory into programming ourselves.

There is already a mathematical tradition in which the algebraic structure of a datatype determines the operations that can be performed upon it.

And it leads to something even more exciting.

### A differential calculus of data structures

Conor McBride developed the observation that the derivative of a regular datatype describes its **one-hole contexts**.

His subsequent work on *dissection* distinguishes the constituents to the left and right of that hole, allowing a structure to be transformed whilst traversing it. <!-- Original chat citation: turn531479search4, turn531479search6 -->

Consider the species of lists:

\[
L(X)=1+XL(X)
\]

Differentiating gives the structural identity

\[
L'(X)\cong L(X)\cdot L(X).
\]

A list with one distinguished position removed becomes two lists: everything preceding the hole and everything following it.

```text
A word with a distinguished constituent

[a][b][c][x][d][e][f]
          ↓
[ a b c ][□][ d e f ]
```

*Structural differentiation exposes the context surrounding a constituent.*

Now consider that context as an operation upon a word:

\[
K_{u,v}(w)=uwv.
\]

These contexts themselves compose:

\[
K_{u,v}\circ K_{a,b}
=
K_{ua,bv}.
\]

This gives an algebra of contexts. It is closely related to a product of the word monoid and its opposite monoid.

One can investigate the composition, representation, caching and incremental modification of these contexts without necessarily constructing the words they ultimately produce.

Now think of the word grammars in `mibz2`, whose intermediate words are generated through concatenation and subsequently expanded.

Could structural differentiation furnish a general calculus of their internal contexts, allowing operations on the grammar to be derived from the mathematical structure rather than implemented individually?

This is not merely another approach to enumeration. It is a passage from combinatorial differentiation to the construction of computational operations.

I would pursue this line quite seriously.

**Relevant research:** McBride's [Clowns to the Left of Me, Jokers to the Right: Dissecting Data Structures](https://strathprints.strath.ac.uk/34659/), alongside Yorgey's work and Bergeron's treatment of differentiation.

## 2. Species, words and the Burrows–Wheeler transform

The Gessel–Reutenauer correspondence is an even more direct mathematical bridge than we appreciated.

There is a bijection between words over a totally ordered alphabet and finite multisets of primitive necklaces.

The BWT is closely connected to the inverse of this correspondence.

This is not a speculative analogy between species and compression. It is an established mathematical connection. <!-- Original chat citation: turn290198search0, turn290198search1 -->

The diagram of mathematical territory is roughly:

```mermaid
flowchart TD
    W["Words<br/>Ordered alphabet"] -->|Standardisation| P["Standard permutations<br/>Order and transport"]
    P -->|Cycle decomposition| N["Primitive necklaces<br/>Word combinatorics"]
    P -->|Cycle decomposition| C["Cycle constructions<br/>Species calculus"]
```

*Proposed research bridge between established mathematical constructions.*

But here is where it becomes particularly interesting.

I found a paper by Gessel, Restivo and Reutenauer from 2012 which goes further. It relates a variant of the correspondence, using alternate lexicographic order, to continued fractions and the decomposition of the enveloping algebra of a free Lie superalgebra.

**[A Bijection Between Words and Multisets of Necklaces](https://reutenauer.math.uqam.ca/wp-content/uploads/2024/05/Alternating-lexico.pdf)**

<!-- Original chat citation: turn290198search0, turn290198search1 -->

Your `mibz2` repository has actually encountered this literature before. I found it in the [monodromy literature investigations](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-lyndon-literature.md).

So this is not an entirely unexplored lead. What remains open is the **integration of this mathematics into an operative structural calculus**.

We have been discussing Grassmannian algebra, words, permutations, interval exchanges and the BWT as though these were largely separate intellectual excursions.

The literature suggests that they already intersect in quite substantial ways.

I would particularly like to recover the relationships between:

- Ordered alphabets and standard permutations.
- Primitive words, conjugacy and Lyndon factorisations.
- Necklaces and species of cycles.
- Free Lie algebras and canonical decompositions.
- The order structures governing BWT inversion.

This might ultimately be a much more mathematically fertile route than asking whether a particular combinatorial enumeration algorithm can accelerate decompression.

## 3. A return to Grassmann through interval exchanges

This is a new lead that emerged from my reading for this discussion, and it might be especially interesting to you.

In July 2026, Sébastien Ferenczi and Luca Zamboni published a preprint:

**[Order Symmetry and Orthogonality of Trajectories in Discrete Interval Exchange Transformations](https://arxiv.org/abs/2607.03785)**

They establish a relationship between the ordering of intervals, the symbol counts of trajectories, and a skew-symmetric matrix determined by the departure and arrival orders. In particular, the Parikh vectors of periodic trajectories are orthogonal with respect to this matrix. <!-- Original chat citation: turn290198academia64 -->

A Parikh vector records how many times each symbol occurs in a word, without retaining their order.

The structural relation is of the form

\[
u^{\mathsf T}\Omega v=0.
\]

Here \(u\) and \(v\) represent the symbol counts of trajectories and \(\Omega\) represents an alternating bilinear form determined by the interval ordering.

This is rather exciting because your decoder already interprets the LF permutation as a discrete interval exchange. That interpretation is explicitly developed in your [Rauzy–Veech research notes](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-rauzy-veech.md).

We are suddenly back in the territory of alternating forms, orthogonality and exterior algebra.

The original invocation of Grassmann need not remain a philosophical metaphor.

Could the algebraic constraints on trajectories furnish certificates, restrictions on possible orbit decompositions, or constructions of orbit statistics without visiting every constituent row?

There are genuine questions here about the information available from interval widths and ordering alone.

I searched mibz2's records and found previous encounters with Ferenczi and Zamboni, but not an established investigation of this particular orthogonality theorem.

I would not claim that the theorem gives a faster decoder. The relationship between orbit statistics and the exact ordered itinerary still needs to be established. But it is one of the most interesting specific research leads to have emerged from this discussion.

## 4. Newton iteration upon structures themselves

Another idea we mentioned without properly developing it was Bergeron's chapter on combinatorial functional equations.

The fundamental question is:

**Can we solve equations whose unknowns are families of mathematical structures?**

Consider a recursive species equation

\[
Y=H(X,Y).
\]

We ordinarily think of Newton's method as a numerical procedure. But there are combinatorial Newton methods that operate at the level of structural specifications.

I found an important development of this territory:

**[Algorithms for Combinatorial Structures: Well-Founded Systems and Newton Iterations](https://arxiv.org/abs/1109.2688)** — Carine Pivoteau, Bruno Salvy and Michèle Soria.

The authors explicitly bring together Joyal's species theory and Flajolet and Sedgewick's constructible classes. They develop well-foundedness checks, combinatorial Newton iteration, generating-series computation and extensions to combinatorial differential systems. <!-- Original chat citation: turn302018academia63, turn302018search2 -->

This is particularly pertinent to the intellectual experiment because it establishes a passage from:

```mermaid
flowchart TD
    S["Structural specification"] --> W["Well-founded system of equations"]
    W --> G["General construction method"]
    G --> C["Computational and analytical consequences"]
```

Rather than commissioning an algorithm for each separately conceived structure, we can investigate general methods for constructing solutions to structural specifications.

This could become an entire intellectual programme within species-calculus.

It also gives us a much more substantial connection between Bergeron and *Analytic Combinatorics* than merely including both books in a reading list.

## 5. Molecular species, symmetry and the construction of representations

I think we underappreciated the importance of molecular and atomic species.

Molecular decomposition studies species through their components under the action of relabelling. In a given finite degree, transitive families can be understood through their stabiliser groups.

This gives us a language for asking which apparently different mathematical objects possess the same underlying symmetry structure.

The computational significance is not immediately an algorithm, but a way of studying **which distinctions a representation genuinely needs to retain**.

Suppose two representations differ internally but realise the same abstract operation. Under what conditions can their difference be forgotten?

In mibz2, this question is already very concrete.

The [step-split path DAG investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-step-split-path-dag.md) found that two different cycles could have identical contracted endpoints, lengths and emitted words, while possessing different intermediate row geometry.

That is a mathematical obstruction: a word-only representation cannot reconstruct all the geometry.

Species-calculus could develop a much broader theory of such distinctions.

| Information preserved | Operations potentially supported |
|---|---|
| Cardinality | Counting |
| Isomorphism type | Classification |
| Word and length | Labelled emission |
| Ordered internal structure | Splitting and local modification |
| Full coordinate correspondence | Exact permutation queries |

The interesting question is not simply how to compress a mathematical object. It is **how to discover the appropriate quotient of that object for the operations we require**.

This would connect species, symmetry, representation theory and the permutation-compression work already underway in mibz2.

## 6. Recovering the original Grassmannian ambition

The *Extensor-Coding* paper remains an excellent model of the kind of intellectual achievement we are interested in.

Brand, Dell and Husfeldt use exterior algebra to perform computations concerning paths and multilinear terms. The algebraic operation itself eliminates contributions containing repeated vectors. <!-- Original chat citation: turn302018academia60 -->

The important act is choosing a mathematical environment in which the desired property arises intrinsically.

This suggests a general research practice:

When faced with a difficult computational condition, investigate whether there is an algebra in which that condition becomes an identity, a vanishing relation, an invariant, a decomposition or a consequence of the construction.

Virtual species are worth investigating in this spirit. Formal differences of species make cancellations mathematically meaningful. Exterior algebras, transformation monoids and semirings provide other kinds of intrinsic computational behaviour.

I would want the agents to become familiar with these different mathematical environments and, eventually, inventive in their choice of them.

# IV. What would constitute a breakthrough for mibz2?

I want to be quite precise here, because much of the mathematics we discussed has already appeared in your decoder research.

I've searched its actual recent records. You already have investigations into:

- Selective labelled first returns.
- Exact composition of interval permutations.
- Signed-band reversal.
- Path DAGs retaining intermediate geometry.
- Associative RLE1 boundary summaries.
- State-parametric CRC composition.

For example, the [RLE1 and CRC transfer summary](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-rle1-crc-transfer-summary.md) establishes an exact associative composition that accounts for both expansion and CRC.

This is already the kind of algebraic programming we have been discussing.

I think we should recognise that fact and raise our ambitions accordingly.

The opportunity is not for species-calculus to tell mibz2 that associative composition exists. Your agents know that.

The opportunity is to establish a mathematical environment in which these independently discovered operations can be understood as **realisations of more general constructions**, and in which genuinely different factorisations of the decoding problem become available.

For instance, suppose a labelled path carries a value in an arbitrary monoid \(M\). A return-map construction could combine its values along each contracted path.

Different choices of \(M\) would yield different interpretations of the same construction:

| Choice of algebra | Interpretation |
|---|---|
| Natural numbers under addition | Path lengths |
| Free monoid of bytes | Emitted words |
| Transformation monoid | State transitions |
| Suitable CRC composition algebra | Checksum summaries |
| Word-context algebra | Nested substitution contexts |

The research opportunity is to understand when we can transport, compose, specialise or fuse these interpretations, and what representation of the underlying path makes this economical.

Crucially, not all these algebras are commutative. Extending the ordinary weighted-species treatment to order-sensitive computational interpretations would itself be an interesting mathematical undertaking.

Your existing permutation atlas already provides an excellent place to test the resulting constructions. Its separation between mathematical product, constructor and actual decoder valuation is exactly what we would need.

I would regard a novel representation that can be constructed directly from the upstream run records, and which makes several existing decoder operations intrinsic to its algebra, as a particularly meaningful breakthrough.

The ultimate performance test would remain the same: paid construction, consumption, memory traffic and whole-decoder correctness.

# V. The next intellectual environment

I would now organise the larger endeavour conceptually as follows.

```mermaid
flowchart TD
    A["Algebra of computational structures"]
    A --- S["Species theory<br/>Construction"]
    A --- W["Words<br/>Lothaire"]
    A --- P["Program algebra<br/>Bird–de Moor"]
    A --- Y["Symmetry<br/>Groups & actions"]
    A --- G["Generic algorithms<br/>Stepanov"]
    A --- Q["Analysis<br/>Flajolet–Sedgewick"]
```

*Intellectual territories that could contribute to a common mathematical research direction. Not proposed departments or assigned swarm roles.*

I wouldn't establish all these repositories simultaneously.

Species-calculus should remain a genuine independent investigation of structural mathematics. But the emerging calculus may reveal particular needs for complementary mathematics.

My next additions to the intellectual environment would be relatively small, targeted sources:

| Source | Why now |
|---|---|
| [Elements of Programming](https://www.elementsofprogramming.com/) | The free author-published text connects transformations, orbits and algebraic properties directly to algorithms. |
| [Enumerative Combinatorics on Words](https://www-igm.univ-mlv.fr/~perrin/Recherche/Publications/BookChapters/enhandbook.pdf) | A compact bridge between word combinatorics, necklaces, permutations and BWT. |
| Yorgey's species paper | The passage from structural mathematics to data types. |
| McBride's dissection paper | Structural differentiation as an operation on computational objects. |
| Pivoteau, Salvy and Soria | General algorithms arising from structural specifications. |
| Ferenczi and Zamboni's 2026 preprint | A particularly direct encounter between algebraic geometry of trajectories and your decoder mathematics. |

The Stepanov book's free availability is confirmed by its authors' website. <!-- Original chat citation: turn302018search0 --> We need not commission wholesale transcription of another monograph yet.

I would introduce these sources according to the mathematical demand arising from the research.

# VI. How I would actually set the system in motion

There is one practical matter I discovered when inspecting the repository.

The current standing rules and source registry still describe the **2013 public manuscript as the admitted mathematical territory**. The full 1998 monograph is explicitly treated as bibliographical context, not yet an admitted source.

We need to widen that remit deliberately, assuming you have the necessary rights to consult the supplementary material.

There is also an authentication warning in the published Frontier Status: its bootstrap snapshot couldn't fetch `origin/master` and consequently reported a fail-closed quiet state. That may simply reflect the environment in which the mirror was generated, but the first Claude session should verify live access before recruitment.

Neither issue requires new research infrastructure.

## First: admit the expanded mathematical territory

I would give Claude this owner instruction, suitable for preservation in the repository without revealing private storage arrangements.

> Extend the admitted mathematical territory of species-calculus to the complete English edition of Bergeron, Labelle and Leroux, Combinatorial Species and Tree-like Structures (1998), including its exercises, appendices and additional mathematical developments.
>
> The founding 2013 manuscript remains a distinct source with its own locators and provenance.
>
> Authorised researchers may consult legitimately accessible supplementary literature, whether publicly available or privately held, subject to its applicable permissions. Preserve precise ordinary bibliographical provenance and content pins where appropriate, without disclosing confidential access or storage arrangements. Do not reproduce source transcriptions in the research library.
>
> The mathematical destination remains the generative calculus established in docs/REMIT.md. Develop the relationships between structural construction, differentiation, symmetry, enrichment, transport, recursive equations and computational realisation.
>
> The newly available territory should expand the opportunities for autonomous mathematical invention. Do not impose a fixed curriculum, assign chapters to agents or turn coverage into the sole measure of progress.
>
> Adapt the source admission rules and research surface as needed, preserving the existing autonomous protocol.

Provide the private access instructions separately, so they are not accidentally copied verbatim into the repository's owner-decision journal.

## Then: launch the first swarm

I would still use the unqualified `swarm` command.

We have already written an unusually substantial founding remit. The new mathematical directions I've discussed are opportunities, not eight assignments to distribute among eight agents.

Let the independent researchers encounter the material.

Afterwards, read the resulting library and deltas, paying particular attention to whether the researchers are establishing relationships that other researchers can actually use.

Then I would introduce a reciprocal encounter with mibz2: its agents receive access to the emerging mathematical calculus, while species-calculus researchers may encounter the mathematical questions and obstructions arising from the decoder.

Not compulsory application. Intellectual circulation.

# VII. What success would look like

I would distinguish four increasingly ambitious achievements.

**I. Mathematical substance**

The library contains locally intelligible constructions, identities and arguments.

**II. Mathematical composition**

Researchers independently combine earlier contributions to obtain consequences that were not explicitly extracted from a source.

**III. Mathematical invention**

The calculus gives rise to new abstract computational objects, representations or families of algorithms.

**IV. Computational realisation**

Those constructions demonstrate useful properties in actual software, potentially advancing mibz2 or producing independent mathematical software.

We should not evaluate this project merely by how many pages it covers, how many theorems it proves or how many records it produces.

The most interesting evidence will be a mathematical construction that **could not have been obtained by simply extracting the next passage of the book**.

A construction arising through the encounter and composition of several previously independent pieces of mathematics.

That is why I think your swarm architecture is especially appropriate for this project. It supplies the social and computational conditions for such encounters, while species theory supplies mathematical operations through which encounters can become constructions.

I have reviewed the founding repository, source rules, research programmes and relevant existing decoder investigations, alongside the additional literature identified above. The proposed extensions are research directions, not established new algorithms; I have not modified either repository or independently verified the new papers' full arguments.

But my conviction about the direction has strengthened.

**The goal is to cultivate an autonomous mathematical community whose accumulated knowledge increases its capacity to invent mathematics, and whose mathematics increases its capacity to invent computation.**

That is considerably more ambitious than mining Bergeron. And it is precisely the line of flight I would now follow.
