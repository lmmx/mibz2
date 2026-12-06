# Word algebra: research plan and commissioning

## User prompt

ok so. let’s get it moving. what do we need. let’s plan out where we see this going based on what we know about lothaire. i will stick with these 3 major works. word algebra as the name. a lot of this can be foreseen, we can establish what we will do (administratively) and then what will be dug for (intellectually) and then how we will seek to apply that to mibz2. but it will be primarily a standalone work. go into more detail, we need to foresee the work here with greater effort. begin thinking it all through in immediate and longer term implication.

---

## Assistant response

# Word algebra: the next mathematical research enterprise

I would establish `spin-arb/word-algebra` as an independent public mathematical research library, with the three works of M. Lothaire constituting its entire founding territory.

The intellectual ambition should be considerably greater than recovering their algorithms or indexing their results.

A word is an exceptionally economical mathematical object. Starting with an alphabet and concatenation, one encounters factorisation, periodicity, conjugacy, morphisms, equations, congruences, order, infinite sequences, automata and noncommutative algebra. Many of these structures admit computational realisations.

**Word algebra should investigate how this richness emerges from the structure of words, how its mathematical constructions compose, and how those constructions can become operative in further mathematical and computational invention.**

This gives it an identity distinct from species-calculus. The two projects need not be organised identically, even though they will share the autonomous research infrastructure and many principles of mathematical practice.

I would also take the opportunity to improve on our Bergeron experience. We now know considerably more about source preparation, condensation, mathematical transfer and the distinction between making mathematics accessible and making it operative.

# I. The founding corpus

I have checked the publisher's contents for all three works, alongside the surviving author-hosted chapter listings.

**I. Combinatorics on Words**

1983 · Corrected Cambridge edition, 1997

11 chapters · 260 pages in the Cambridge listing

The foundational combinatorial theory of words and free monoids.

[Publisher and contents](https://www.cambridge.org/core/books/combinatorics-on-words/6FEBB4FCCB43895CCEFA8D69A0983374)

---

**II. Algebraic Combinatorics on Words**

2002

13 chapters · 520 pages

Extensions into algebra, symbolic dynamics, codes, number systems, noncommutative series and equations.

[Publisher and contents](https://www.cambridge.org/core/books/algebraic-combinatorics-on-words/F0C477102253C41503EB7D6AE7C0F367)

---

**III. Applied Combinatorics on Words**

2005

10 chapters · 628 pages

The computational, analytical and applied manifestations of the theory.

[Publisher and contents](https://www.cambridge.org/core/books/applied-combinatorics-on-words/C64AAEDFA9A2EFE97671453EADE29E6C)

---

| | |
|---|---:|
| Founding chapters | 34 |
| Combined publisher page counts | 1,408 |

The scale is considerable: roughly three times the published extent of the Bergeron monograph. The actual preparation denominators will depend on the editions and copies you obtain. <!-- Original chat citations: turn637436search0, turn149837search4, turn149837search12 -->

The second volume is particularly interesting in its relationship to the first. Berstel and Perrin explicitly explain in its preface that it develops earlier territories further whilst introducing mathematical subjects that were not sufficiently developed when the first book was written. It is independently readable, although certain proofs are referred back to the first volume. <!-- Original chat citation: turn149837search14 -->

That matters for us. We needn't treat the three volumes as a sequential curriculum. There are already mathematical relationships running across them.

The corpus can become a single research territory.

# II. Establishing the project administratively

## 1. Repository and infrastructure

Create `spin-arb/word-algebra` as an empty public repository.

I have compared the current species-calculus history against its original bootstrap. Its subsequent changes include source admission, mathematical research encounters, initial mathematical records and website work. The original mathematical infrastructure is still a suitable donor.

I would pin the donor to:

**[`9c9507ff18ce6fa118fef48c8c6481a886ec73e7`](https://github.com/spin-arb/species-calculus/tree/9c9507ff18ce6fa118fef48c8c6481a886ec73e7)**

This is the integrated species-calculus bootstrap, preceding substantive mathematical research. We can carry forward the subsequent intellectual developments explicitly, without inheriting a live project's state.

The transfer should preserve the independent operating protocol, atomic acquisition, overlapping research programmes, mathematical evidence conventions, research encounters, circulation, synthesis and recovery mechanisms.

Retain the same conservative initial limits: 16 live holds, eight swarm participants, eight Claude siblings, flux and pulse disabled. These are existing safeguards, not a recommendation to run every project at full capacity continuously.

There should be no runtime dependency on species-calculus, no imported live investigations, no shared operational database and no coordinator between the mathematical projects.

## 2. Source acquisition

The author-hosted material has historically been listed at:

| Work | Author-hosted resources |
|---|---|
| Volume I | [Berstel's original Lothaire page](https://www-igm.univ-mlv.fr/~berstel/Lothaire/lothaire1.html) |
| Volume II | [Chapters, complete manuscript and errata](https://www-igm.univ-mlv.fr/~berstel/Lothaire/AlgCWContents.html) |
| Volume III | [Chapters and complete manuscript](https://www-igm.univ-mlv.fr/~berstel/Lothaire/AppliedCW/AppCWContents.html) |

The indexed pages for Volumes II and III explicitly advertise complete PostScript manuscripts. However, my direct attempts to retrieve those pages still failed. I would regard them as acquisition leads, not confirmed accessible copies. <!-- Original chat citations: turn531638search0, turn531638search1 -->

If you can obtain the three books legitimately, I would put them in the existing private source environment. We don't need another repository for source preparation.

## 3. Improve the preparation strategy

One significant lesson from Bergeron is that full mathematical transcription is expensive, even though it can produce a tremendously useful resource.

Lothaire may present a different situation. If the manuscripts were generated from TeX and retain good digital text, their mathematical extraction properties may be much better than those of the scanned Bergeron book.

I would commission an initial preparation and representation assessment covering **all three volumes**, but not wholesale transcription yet.

The assessment should establish edition identity, canonical checksums, physical-to-printed pagination, source-specific chapter boundaries, existing text quality, notation integrity, diagram and table fidelity, and the availability of author errata.

Select representative samples from each of the materially different mathematical territories: ordinary prose and definitions, dense algebra, word equations, algorithm pseudocode, automata diagrams and mathematical tables.

Then decide the appropriate representation for each source.

**Born-digital text with faithful extraction**

Preserve it and add precise navigation. Avoid retyping material that is already economically retrievable.

---

**Mathematical extraction with damaged notation**

Use targeted visual correction or the established page-anchored Markdown/LaTeX method.

---

**Automata, trees, tables and algorithm figures**

Preserve source images and, where useful, provide faithful structural representations that retain the actual mathematical relationships.

The public research library should remain separate from this preparation. It should contain independently expressed mathematics, not the copyrighted transcriptions.

We can establish the infrastructure and inspect the sources concurrently. There is no need to finish preparing 1,400 pages before beginning mathematical research.

# III. What we should dig for intellectually

I would start by recognising the different mathematical ways in which a word can exist.

Given a word

\[
w=a_1a_2\cdots a_n,
\]

we can understand it as a sequence, an element of a free monoid, a concatenation of factors, an orbit under cyclic rotation, a member of a language, an encoding of another mathematical structure, or a succession of transformations upon some state.

These are mathematically related manifestations of the same object, but they make different properties and operations accessible.

```mermaid
flowchart TD
    W["Word<br/>w ∈ A*"]
    W --- F["Factorisation<br/>Constituent words"]
    W --- P["Periodicity<br/>Arithmetic structure"]
    W --- C["Conjugacy<br/>Cyclic structure"]
    W --- Q["Congruence<br/>Quotient structure"]
    W --- L["Language<br/>Membership & context"]
    W --- T["Transduction<br/>Computational action"]
```

*Different mathematical manifestations of words expose different structural possibilities.*

The passages between these manifestations are particularly important. They are where I suspect much of the generative mathematical substance will reside.

## 1. Volume I — foundational constructions

The first volume establishes much of the elementary vocabulary from which the other two develop.

| Chapter | Territory | What we should seek to make operative |
|---|---|---|
| I.1 | Words | Fundamental operations, cancellation, conjugacy, powers, primitive roots |
| I.2 | Square-free words and idempotent semigroups | Relationships between repetitions and algebraic identities |
| I.3 | Van der Waerden's theorem | Conditions under which regularities necessarily emerge |
| I.4 | Repetitive mappings and morphisms | Iterated constructions, fixed points and preservation of word properties |
| I.5 | Factorisations of free monoids | Canonical decompositions, uniqueness and the algebra of factors |
| I.6 | Subwords | Occurrence, containment and structural relations between words |
| I.7 | Unavoidable regularities and polynomial identities | The passage from combinatorial constraints to algebraic laws |
| I.8 | Critical factorisation | The relationship between local and global periodicity |
| I.9 | Equations in words | Constrained constructions and families of solutions |
| I.10 | Rearrangements | Transformations, bijections and preserved statistics |
| I.11 | Words and trees | Alternative structural realisations of words |

The chapter territories are verified against the corrected Cambridge edition's contents; the proposed extraction objectives are ours. <!-- Original chat citation: turn531638search2 -->

I would particularly emphasise Chapter 5, on factorisations of free monoids. It is a substantial mathematical territory in its own right, occupying printed pages 63–104 in the 1997 edition. <!-- Original chat citation: turn637436search5 -->

It leads to a fundamental question: **how can the identity of a word become a consequence of a more elementary collection of mathematical objects?**

This is the beginning of a theory of representations, rather than merely a theory of string manipulations.

## 2. Volume II — deeper algebraic structures

The second volume is probably the richest source for the broader Algebra of Computational Structures project.

| Chapter | Territory | Mathematical opportunity |
|---|---|---|
| II.1 | Finite and infinite words | Transport between finite structures and infinite constructions |
| II.2 | Sturmian words | Low-complexity aperiodicity, rotation codings and arithmetic descriptions |
| II.3 | Unavoidable patterns | Structural restrictions that force particular configurations |
| II.4 | Sesquipowers | Recursive common-prefix and common-suffix constructions |
| II.5 | Plactic monoid | Congruences, normal forms and operation-preserving quotients |
| II.6 | Codes | Unique decipherability, factorisation and reconstruction |
| II.7 | Numeration systems | Arithmetic realised through symbolic representations |
| II.8 | Periodicity | Conditions connecting local repetitions to global structure |
| II.9 | Centralizers of noncommutative series and polynomials | Commutation and algebraic dependencies in free algebras |
| II.10 | Transformations and q-calculus | Weighted combinatorial identities and transformations |
| II.11 | Statistics on permutations and words | Bijections between different manifestations of combinatorial structure |
| II.12 | Makanin's algorithm | The effective solution of systems of word equations |
| II.13 | Independent systems of equations | Dependence, redundancy and finiteness of constraints |

<!-- Original chat citation: turn531638search3 -->

Notice how many of these territories bear directly on the themes we have already been developing independently: forgetting, condensation, implicit construction, invariants, algebraic composition and computational representation.

But we should also give ample room to those territories whose usefulness we cannot yet foresee.

For example, I would not have known to prioritise sesquipowers before looking at the actual contents.

A sesquipower is defined recursively through a construction of the form

\[
w=uvu,
\]

where \(u\) possesses the preceding level of the property. The chapter connects such structures to bi-ideal sequences, recurrence and unavoidable patterns. <!-- Original chat citation: turn149837search3 -->

There is immediately something interesting here from the perspective of representation: a nested mathematical structure in which the two appearances of \(u\) can share their description.

Whether that observation leads anywhere computationally useful is open. But the mathematical structure is worth developing on its own terms.

## 3. Volume III — computational manifestations

I would not treat *Applied Combinatorics on Words* as simply a catalogue of practical applications of the earlier mathematics.

It contains substantial mathematical developments of its own.

| Chapter | Territory | Mathematical opportunity |
|---|---|---|
| III.1 | Algorithms on words | Constructive realisation of word properties, automata and transducers |
| III.2 | Structures for indexes | Representations making factors and suffixes locally accessible |
| III.3 | Symbolic language processing | Composition of symbolic transformations |
| III.4 | Statistical language processing | Weighted computation and probabilistic transductions |
| III.5 | Inference of network expressions | Recovering structural descriptions from observations |
| III.6 | Statistics on words | Occurrence distributions, overlaps and dependence |
| III.7 | Analytic pattern matching | Quantitative laws governing structural phenomena |
| III.8 | Periodic structures | Efficient discovery and representation of repetitions |
| III.9 | Counting, coding and sampling | Words as encodings of mathematical structures |
| III.10 | Words in number theory | Numeration, dynamics and arithmetic structure |

<!-- Original chat citations: turn531638search1, turn531638search4 -->

Chapter III.2, by Maxime Crochemore, explicitly develops compact representations of suffixes in order to make factors of a text accessible. This is an established mathematical instance of precisely the relationship between condensation and computational access that interests us. <!-- Original chat citation: turn149837search1 -->

And the opening chapter already presents circular permutation as a transduction, conjugacy classes as its orbits, and algorithms for selecting canonical representatives and constructing Lyndon factorisations. <!-- Original chat citation: turn149837search0 -->

The relationships across the three volumes are therefore substantial.

We should preserve them rather than arrange the entire research library into 34 independent chapter directories.

# IV. The mathematical directions I would particularly cultivate

The following are not assignments for eight agents. They are longer-term intellectual directions which I would make available as an open research surface.

## A. The algebra of factorisation

One of the most interesting mathematical facts about words is that they admit canonical decompositions with properties that cannot be obtained from arbitrary chunking.

For a totally ordered alphabet, every finite word has a unique Chen–Fox–Lyndon factorisation

\[
w=l_1l_2\cdots l_k,
\qquad
l_1\geq_{\mathrm{lex}}\cdots\geq_{\mathrm{lex}}l_k,
\]

where each \(l_i\) is a Lyndon word.

This gives us a representation of words through a distinguished family of constituents and an ordering law.

I would want the researchers to develop not only the factorisation theorem, but the mathematical operations available upon factorisations.

For example:

- How do the factorisations of \(u\) and \(v\) relate to the factorisation of \(uv\)?
- Which parts of a factorisation survive local modification?
- How does factorisation behave under a word morphism?
- Which information must be retained to compare, concatenate or refine factored representations without expanding them?
- When can distinct factorisations act as different computational coordinate systems for the same word?

The locality of the required reconstruction is itself a mathematical question; we shouldn't assume that the boundary work is always small.

There is also a connection to the theory of free Lie algebras through Lyndon words and their standard bracketings. This is a much more substantial mathematical direction than treating Lyndon factorisation solely as a string algorithm.

It could eventually bring the algebraic treatment of words into contact with our original Grassmann-inspired interest in the construction of larger algebras from simple generators and relations.

## B. Periodicity as a means of changing computational coordinates

The theory of periodicity contains a particularly interesting way of making a large amount of information available through a small structural description.

Consider

\[
w=(abc)^k.
\]

The representation contains only the repeated constituent and a multiplicity. It allows many questions to be answered arithmetically.

But Lothaire's mathematical territory goes considerably beyond these elementary examples.

The Fine–Wilf theorem establishes that if a finite word has periods \(p\) and \(q\), and its length is at least

\[
p+q-\gcd(p,q),
\]

then it also has period \(\gcd(p,q)\).

Critical factorisation investigates the relationship between the local period at a cut and the global period of a word. The second volume explicitly develops these two aspects of periodicity, while the third volume investigates their algorithmic manifestations. <!-- Original chat citations: turn149837search2, turn637436search1 -->

What interests me here is the passage from **local evidence to global structural knowledge**.

A mathematical theorem might allow us to establish a repetition or an equivalence without individually examining every position that participates in it.

The longer-term research direction would be a repertoire of such certificates: exact conditions through which local information can establish a global structural property.

We should include negative results showing where an apparent regularity does not permit this inference.

That would make the repertoire a mathematical means of avoiding work, not merely describing work after it has been performed.

## C. Congruences and the algebra of forgetting

This might become the most important point of contact with species-calculus.

The plactic monoid illustrates the general mathematical form of operation-preserving forgetting.

A congruence on \(A^*\) identifies words in a way compatible with concatenation:

\[
u\sim v
\implies
xuy\sim xvy
\]

for arbitrary surrounding words \(x,y\).

This is a stronger property than merely having a common statistic.

We can approach the problem in the opposite direction. Suppose we have an observation \(f\) of a word that we want to preserve under every possible surrounding context.

Define

\[
u\equiv_f v
\iff
f(xuy)=f(xvy)
\quad\text{for all }x,y\in A^*.
\]

This is a congruence, and it is the coarsest monoid congruence that preserves \(f\). Setting \(x=y=\varepsilon\) ensures that equivalent words have the same original observation. Compatibility with multiplication follows because additional surrounding words are themselves contexts.

In the case of language membership, this leads to the classical syntactic congruence and syntactic monoid.

I would like word-algebra to develop these constructions as a way of *deriving representations from computational demand*.

```mermaid
flowchart TD
    A["Required observation"] --> B["Equivalence in all contexts<br/>Which distinctions can disappear?"]
    B --> C["Congruence quotient"]
    C --> D["Algebraic realisation"]
    C --> E["Computational cost"]
```

*A representation can be derived by identifying exactly the distinctions that no permitted context can observe.*

There is an important separation here. The mathematically coarsest quotient is not necessarily the most efficient data structure. Its construction and operations might be expensive.

This brings our previous work on the algebra of forgetting into conjunction with condensation and actual computational costs.

## D. Word equations and constraint systems

I think we should give this territory greater attention than we have so far.

Species-calculus develops implicit equations whose unknowns are mathematical structures or families of structures.

Lothaire supplies a different mathematical tradition: equations whose unknowns are words.

A simple example is

\[
uv=vu.
\]

For nonempty words, this equality implies that \(u\) and \(v\) are powers of a common nonempty word.

Thus a constraint upon concatenation generates a structural description of the unknowns.

The more general theory investigates systems of equations, their solution families, algebraic dependencies and decidability.

Volume I introduces word equations; Volume II extends this territory through Makanin's algorithm and independent systems of equations.

I would want the agents to investigate the capacity of word equations to express, discover and constrain mathematical representations.

Potential questions include equality of compressed expressions, compatibility between partially known word fragments, reconstruction from overlaps, and the discovery of necessary algebraic relationships between apparently unrelated constructions.

There is a methodological parallel here with the extensor-coding example from our earlier discussion. Instead of explicitly searching all candidate structures, one attempts to formulate a mathematical environment in which the desired structural relationships constrain the possible answers intrinsically.

General decidability, however, is a very different achievement from an inexpensive solution algorithm for a particular computational problem.

## E. Words as noncommutative algebra

This is perhaps the territory with the greatest longer-term potential for conjunction with the other mathematical projects.

Consider a formal series in noncommuting letters,

\[
S=\sum_{w\in A^*}c_w w.
\]

Multiplication is induced by concatenation.

\[
(ST)_w=\sum_{uv=w}S_uT_v.
\]

A single algebraic expression can now describe an entire family of words together with coefficients or weights.

For suitable coefficient systems, those weights might describe counts, probabilities or other quantities.

Unlike ordinary commutative generating functions, the words retain their internal order.

This brings us close to several mathematical concerns simultaneously: weighted species, free algebras, word equations, automata, formal languages and representations of computational effects.

I would be particularly interested in:

- The passage between languages, automata and noncommutative series.
- Which operations on word families can be represented algebraically.
- Which information is lost when a noncommutative series becomes commutative.
- How contextual differentiation acts upon these expressions.
- The conditions under which infinite sums, substitutions and recursive definitions are legitimate.

The opportunities for generalisation here are substantial. But the research should begin with the mathematical constructions actually present in Lothaire, including their exact hypotheses, rather than invent a universal symbolic language in advance.

## F. Words as transformations

There is a construction which I think may be particularly important for our purposes.

A word does not have to be interpreted as a sequence of symbols that will eventually be emitted. It can be interpreted as a sequence of actions upon another mathematical object.

Let \(Q\) be a set of states and let each letter \(a\) induce a transformation

\[
\delta_a:Q\to Q.
\]

A word \(w=a_1\cdots a_n\) induces a composite transformation \(\delta_w\).

Suppose additionally that each transition produces a value in an output monoid \(M\). The effect of a word can then be described by two functions:

\[
\delta_w:Q\to Q,\qquad
o_w:Q\to M.
\]

Here \(o_w(s)\) is the accumulated output when processing \(w\) from state \(s\).

Concatenation induces the composition law

\[
\begin{aligned}
\delta_{uv}(s)&=\delta_v(\delta_u(s)),\\
o_{uv}(s)&=o_u(s)\cdot o_v(\delta_u(s)).
\end{aligned}
\]

The word has become a composable computational effect.

We have encountered particular instances of this construction independently in mibz2, but I would be very interested in developing the general mathematics through Lothaire's treatment of automata and transducers.

What is the smallest faithful representation of such an effect? When can different words share an effect? Can the effects of repeated words be calculated by exponentiation? Can a transduction be evaluated directly on a grammatical representation?

These questions could generate an entire mathematical repertoire of computation upon words without first materialising them.

# V. The conjunction with species-calculus

I think we can already foresee some substantial interfaces between the two projects.

| Species calculus | Word algebra | Possible mathematical encounter |
|---|---|---|
| Species of linear orders | Free monoids | Coloured linear orders as words |
| Species of cycles | Conjugacy classes | Circular words and necklaces |
| Structural differentiation | Occurrence contexts | Algebra of marked positions |
| Substitution | Word morphisms | Composition and chain rules |
| Weighted species | Noncommutative series | Enriched ordered structures |
| Recursive species equations | Recursive word definitions | Implicit constructions |
| Molecular decomposition | Congruences and normal forms | Classification through symmetry and equivalence |
| Species enumeration | Coding combinatorial structures | Transport between structural families and word representations |

These are proposed mathematical encounters, not assertions that the operations in the two columns are interchangeable.

In fact, I would find it particularly interesting when the apparent correspondence breaks down. That may expose a distinction which neither mathematical community would have investigated in isolation.

## A concrete example: circular words

Species-calculus studies the species of cycles, with a structural identity such as

\[
S=E(C),
\]

expressing permutations as sets of cycles.

Word algebra studies conjugacy classes of words under cyclic rotation, including primitive words and their canonical representatives.

```text
           a                         aabc
        /     \                      abca
       c       a        ───────►     bcaa
        \     /                      caab
           b

   Circular structure           Conjugacy class

         aabc is the Lyndon representative
```

*A primitive coloured cycle interpreted through its linear representatives.*

The passage between these mathematical objects is not completely trivial. Distinct labellings, colourings, rotational symmetries and periodic words all need to be accounted for.

This could become a substantial shared mathematical territory involving natural isomorphisms, group actions, generating series, canonical representatives and algorithmic reconstruction.

It is also precisely where our interest in permutations and the Burrows–Wheeler transform begins to enter the mathematics.

I would not create a separate repository for these intersections. Let the existing independent libraries develop their respective mathematical contributions, and establish source-pinned relationships through actual research.

# VI. What I would seek to apply to mibz2

I've reread the existing decoder's word-combinatorics literature investigations, permutation atlas and several of its recent composition results.

There is a great deal of relevant prior work. In particular, the decoder researchers have already discovered many operations that resemble the mathematics we would develop in word-algebra.

We should not send them back to reinvent those operations under new mathematical names.

The more interesting objective is to discover **what new mathematical capabilities become possible when those operations are understood within a richer algebraic environment**.

I see six principal interfaces.

## 1. Lyndon factorisation and the structure of BWT inversion

This is perhaps the most obvious interface, but it requires particular care.

For a BWT last column \(L\), the LF map is given by

\[
\operatorname{LF}(i)
=
C(L_i)+\operatorname{rank}_{L_i}(L,i),
\]

where the rank counts occurrences strictly before position \(i\).

In mathematical terms, LF is the stable standardisation permutation of the word \(L\).

This gives us a direct passage from a word to a permutation.

The relationship between such standard permutations, Lyndon words and multisets of primitive necklaces is developed through the Gessel–Reutenauer correspondence. Your earlier Knuth operability investigation explicitly identified this mathematical bridge as missing from its inventory.

It is worth recovering the exact relationship between that correspondence and the word/permutation transformations in Volumes I and II. Indeed, Volume II's Chapter 11 expressly connects Gessel normalisation with Lyndon factorisation and transformations involving cycle decompositions. <!-- Original chat citation: turn531638search9 -->

But we need to distinguish carefully between the ordinary cyclic BWT, its extensions and the bijective BWT. We cannot assume that a canonical factorisation of the last column directly exposes the ordered itinerary of the original text.

Your [earlier Lyndon literature investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-lyndon-literature.md) has already encountered some of these issues.

The longer-term question is whether the structure of standardisation and conjugacy gives us a cheaper mathematical means of constructing useful orbit representations.

This is worth investigating again with a much firmer mathematical foundation, but without disregarding the previously established obstructions.

## 2. Periodicity in emitted words and labelled transport

Mibz2 already has an exact theory of labelled interval-permutation composition.

The [labelled-band composition result](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-01-labelled-band-composition.md) establishes a band-refinement bound, but also proves that even a very simple rotation can acquire increasingly many labelled bands under powering.

The obstruction is especially interesting from a word-algebra perspective.

A compact coordinate transformation does not imply a compact description of all the words emitted along its trajectories.

Perhaps those words admit other representations based on periods, conjugacy classes, grammars or shared contexts. Perhaps we can represent a family of different emitted words through a shared cyclic object and relatively inexpensive occurrence coordinates.

*Illustrative family of words*

```text
w0    0 0 0 0 0 0 0 1
w1    0 0 0 0 0 0 1 0
w2    0 0 0 0 0 1 0 0
w3    0 0 0 0 1 0 0 0

Distinct words; one underlying circular pattern.
```

*Shared circular descriptions may reduce word storage, although they do not automatically eliminate destination geometry or construction costs.*

This is a genuinely different question from whether labelled bands coalesce.

We might discover an algebraic representation in which the differences between words do not require wholly distinct stored objects.

The essential conditions would be exact recovery, affordable construction, and compatibility with the consumer's actual queries.

## 3. A more powerful algebra of compressed word grammars

We have already seen the first species-calculus investigation develop occurrence contexts in shared grammars.

Word-algebra could take this much further through its treatment of factorisation, periodicity, word equations, morphisms and equality.

I would be interested in establishing a repertoire of operations on compressed words:

| Operation | Mathematical opportunity |
|---|---|
| Equality | Determine whether differently constructed expressions denote the same word |
| Concatenation | Compose without unnecessary materialisation |
| Splitting | Preserve exact occurrence coordinates |
| Period detection | Recognise repeated structure directly in a representation |
| Context construction | Distinguish a particular occurrence from a shared rule |
| Morphism application | Transform shared constituents once where valid |
| Transduction | Compute a word's effect without expanding it |
| Canonicalisation | Discover forms that make subsequent operations cheaper |

This need not begin as a new software package. Let individual mathematical contributions establish which operations are available, their representations, and their costs.

Only later might these constructions justify a common computational substrate.

Your [step-split path DAG investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-step-split-path-dag.md) already demonstrates why word structure alone is insufficient for some decoder purposes: exact splitting may require intermediate row geometry.

Word-algebra should encounter that obstruction as an interesting mathematical problem. What enrichment of a word representation retains the missing distinctions, and which operations can exploit the resulting structure?

## 4. Composable emission, RLE expansion and CRC

The decoder has already established associative RLE1 and CRC transfer summaries.

The [state-parametric CRC composition investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-rle1-crc-transfer-summary.md) is a particularly valuable precedent. It establishes an exact compositional effect of a word, retaining the incoming state and the appropriate output information.

This is directly related to the general transducer composition law developed earlier.

I would investigate whether a more general mathematical treatment reveals:

- When composite word effects admit compact representations.
- Which distinctions between words can be forgotten for a particular transducer.
- When summaries can be constructed directly from grammar rules.
- How several interpretations of a word can be evaluated together.
- Whether a composition can avoid an intermediate byte representation.

For the decoder's actual RLE1 semantics, this must also preserve malformed-input behaviour, partial output and the appropriate error states.

The existing result is mathematically exact, but its native computational value remains to be established. A general algebraic treatment might provide a materially different construction method rather than simply another proof of associativity.

## 5. Pattern statistics and anticipation

The third Lothaire volume opens a new direction through its treatment of occurrence statistics, dependence, pattern matching and probabilistic models.

One of our recent discoveries in mibz2 was that information available in the compressed header can anticipate whether a later representation is likely to be useful.

Word algebra could develop a much richer mathematical theory of anticipation:

**Which properties of a word, or of a transformation of that word, can be inferred from economical observations made before the transformation is constructed?**

There is a distinction between exact mathematical certificates and statistical predictions. Both may be useful, but we should never confuse them.

An exact bound might permit safe rejection of a candidate representation. A statistical model might guide a dispatch decision whose correctness is independently guaranteed by the decoder.

The research opportunity is to establish which observations make such decisions economical, especially when computing the eventual structure would itself be expensive.

## 6. The algebra of codes and the serial scanner

I would deliberately avoid concentrating every connection to mibz2 upon BWT inversion.

The theory of codes, automata, transducers and numeration systems gives us another possible interface: the construction of the decoding computation itself.

For example, the serial Huffman scanner has a loop-carried dependency on variable-length code boundaries. Lothaire's mathematical treatment of codes offers a way of studying decipherability, synchronisation and reconstruction at a more fundamental level.

I would investigate what conditions permit a coded sequence to be decomposed into independently processable pieces, and what boundary information is required to recompose them.

It is quite possible that the particular constraints of bzip2 defeat attractive general constructions. Such obstructions are themselves worth understanding.

This matters because the [decoder's established system model](https://github.com/lmmx/mibz2/blob/master/frontier/DECODER.md) identifies both scanner and worker service as significant limitations. A breakthrough confined to BWT inversion would not necessarily realise the 10 GB/s destination.

Word-algebra should be capable of encountering the entire mathematical nature of the computation.

# VII. Condensation as an actual research practice

I would incorporate what we have learnt from species-calculus into the founding remit from the beginning.

Consider a small example of a construction that could become operative.

Suppose we want to count the overlapping occurrences of a fixed nonempty pattern \(p\), of length \(m\), in a word \(w\).

For this purpose, a useful summary of \(w\) consists of:

\[
R_p(w)=
\big(
n_p(w),
\operatorname{pref}_{m-1}(w),
\operatorname{suff}_{m-1}(w)
\big).
\]

It retains the occurrence count and bounded prefix and suffix.

When concatenating \(u\) and \(v\), the count becomes

\[
n_p(uv)=n_p(u)+n_p(v)+b_p(u,v),
\]

where \(b_p(u,v)\) counts the occurrences crossing the concatenation boundary.

Those crossing occurrences can be determined from the retained suffix of \(u\) and prefix of \(v\). The new prefix and suffix can likewise be constructed from the existing summaries.

### Composable occurrence summary

<!-- Static rendering of the original interactive example at its default inputs. -->

| Input | Value |
|---|---|
| Word u | ababa |
| Word v | baba |
| Nonempty pattern p | aba |

*Concatenated word, with boundary*

```text
a b a b a | b a b a
```

| Within u | Within v | Crossing |
|---:|---:|---:|
| 2 | 1 | 1 |

**Total occurrences:** 4

| Retained suffix of u | Retained prefix of v |
|---|---|
| ba | ba |

*The boundary contribution requires only these retained fragments. The illustration highlights positions belonging to at least one occurrence.*

<!-- Reproducible equivalent of the original widget's counting logic. -->
```python
def positions(s, p):
    return [i for i in range(len(s) - len(p) + 1) if s.startswith(p, i)]

def occurrence_example(u="ababa", v="baba", p="aba"):
    if not p:
        raise ValueError("Enter a nonempty pattern.")
    hits = positions(u + v, p)
    k = len(p) - 1
    return {
        "within_u": len(positions(u, p)),
        "within_v": len(positions(v, p)),
        "crossing": sum(i < len(u) < i + len(p) for i in hits),
        "total": len(hits),
        "suffix_u": u[-k:] if k else "",
        "prefix_v": v[:k],
    }

assert occurrence_example() == {
    "within_u": 2, "within_v": 1, "crossing": 1, "total": 4,
    "suffix_u": "ba", "prefix_v": "ba",
}
```

The resulting summary has an associative composition on valid summaries, inherited from word concatenation. It need not retain the whole word, and its boundary context is independent of the lengths of sufficiently long words.

This elementary construction illustrates the kind of mathematical work I want to see.

Another researcher can now take the summary into a grammar and investigate pattern counts without expanding its generated word. Another can ask whether the representation is minimal. Another can generalise it to multiple patterns, weighted occurrences or automata. Another might discover an application in anticipating the structure of a decoder block.

The initial construction becomes a generator of further investigations.

This is condensation through displacement, in a very tangible mathematical form.

It is not a claim of novelty: this particular boundary-summary construction is elementary. Its significance here is as an example of the desired research practice.

# VIII. The initial research surface

I would establish a small set of overlapping programmes, following the existing autonomous protocol.

| Programme | Open mathematical territory |
|---|---|
| `word-structures` | Words, orders, factors, conjugacy, infinite words and morphisms |
| `factorisation-and-periodicity` | Canonical decomposition, repetition, codes and structural regularity |
| `algebra-and-congruences` | Quotients, free algebras, identities, centralizers and noncommutative series |
| `equations-and-constraints` | Word equations, independent systems and implicit constructions |
| `transformations-and-realisations` | Automata, transducers, indexes, symbolic operations and computational representations |
| `construction-discovery` | New mathematical constructions and relationships across existing territory |
| `explore` | Opportunities outside established entry points |
| `synthesise` | Recurring discovery of substantive relationships |

The precise programme boundaries should remain provisional. These are entry points, not departments.

The initial mathematical surface should account for all 34 chapters, their exercises, problems, notes, figures and associated bibliographical references.

But coverage should remain an advisory property of the library. A deeply developed construction that generates several previously unavailable operations can be more valuable than a large number of superficially documented concepts.

The existing mathematical record conventions from species-calculus are sufficient for bootstrap. I would extend them only where the mathematics requires new distinctions.

For word algebra, particularly important distinctions will include:

- Finite words, infinite words and circular words.
- Factors, prefixes, suffixes and scattered subwords.
- A particular occurrence versus the word occurring there.
- Ordered versus unordered alphabets.
- Equality of words versus equality modulo a congruence.
- A mathematical normal form versus the cost of constructing it.
- Algebraic operations upon words versus operations upon their representations.

These distinctions should become explicit through the mathematics, not through a compulsory universal record template.

# IX. How the project could develop over time

I would think of its development in terms of increasing mathematical powers, rather than a fixed sequence of deliverables.

**I. Foundational mathematical repertoire**

Establish reusable constructions, arguments, canonical decompositions, algebraic laws, and source-grounded distinctions.

---

**II. Cross-volume mathematical discovery**

Establish relationships between previously separate manifestations of factorisation, periodicity, algebra, equations and transduction.

---

**III. Operative mathematical software**

Where justified, develop reference constructions, exact oracles, executable operators and generators of new mathematical possibilities.

---

**IV. New structural representations**

Discover mathematical objects that make families of computations intrinsic to their representations.

---

**V. Circulation across mathematical enterprises**

Transport constructions into species-calculus, mibz2 and other research contexts, developing their mathematics through the resulting encounters.

These powers can develop concurrently. We should not wait for foundational coverage to be complete before allowing mathematical invention.

## The possibility of a computational algebra of words

In the longer term, I could imagine word-algebra producing something rather substantial in its own right.

Not simply an educational website, nor a general-purpose collection of string algorithms.

A mathematical software library in which words can be represented in different structural forms, and in which mathematical operations are capable of working upon those forms directly.

For example, an object might admit a representation as an explicit word, a factorisation, a straight-line grammar, a periodic construction or an element of a quotient monoid.

Mathematical laws would govern the operations available upon each representation and the transformations between them.

The software might eventually be able to exploit those laws to perform certain computations without selecting an explicit word representation at all.

That would be a particularly interesting realisation of the Algebra of Computational Structures.

But I would not commission this software during bootstrap. Its architecture should be justified by the mathematical constructions that the researchers actually discover.

# X. The independence of word-algebra

I want to make this particularly explicit because the relationship with mibz2 is so compelling.

Word-algebra should not be judged by whether its first mathematical contributions accelerate the decoder.

A theorem about word equations, a new structural correspondence between number systems, or a clarification of a noncommutative algebraic identity may be immensely valuable without any immediate application to decompression.

We are establishing an independent mathematical enterprise with a complete intellectual territory of its own.

The relationship with mibz2 should be reciprocal.

```mermaid
flowchart TD
    W["Word algebra<br/>Independent mathematical research"] -->|Constructions · Laws · Certificates| M["mibz2<br/>Independent computational research"]
    M -->|Obstructions · Counterexamples · Phenomena| W
```

*Reciprocal intellectual circulation rather than subordinate mathematical research.*

The same principle applies to species-calculus.

The projects remain operationally independent, while their mathematics acquires the capacity to move between them.

# XI. What to do immediately

There are two initial commissions I would make.

## Commission A — Codex: bootstrap word-algebra

Create the empty public repository, then send Codex this commissioning instruction.

---

Establish spin-arb/word-algebra as an independent, autonomously developed mathematical research library devoted to the algebra, combinatorics, geometry and transformations of words.

**Infrastructure donor**

Transfer the autonomous mathematical research infrastructure from spin-arb/species-calculus at exactly:

9c9507ff18ce6fa118fef48c8c6481a886ec73e7

https://github.com/spin-arb/species-calculus/tree/9c9507ff18ce6fa118fef48c8c6481a886ec73e7

Read its frontier/TRANSFER.md and preserve the independent research protocol by meaning and implementation. Establish a fresh repository history without importing mathematical records, source collections, live investigations, reservations, authorisations or outstanding obligations.

Retain 16 live holds, swarm target eight, Claude sibling ceiling eight, and flux and pulse disabled.

There must be no coordinator, assigned research departments or runtime dependency upon the donor.

**Mathematical purpose**

Word algebra investigates words as mathematical objects possessing intrinsic algebraic and combinatorial structure.

Its purpose is to develop an operative repertoire of word constructions, operations, transformations, factorisations, symmetries, congruences, equations, representations and computational realisations.

The three founding works are:

1. M. Lothaire, Combinatorics on Words (1983; corrected Cambridge edition 1997).
2. M. Lothaire, Algebraic Combinatorics on Words (2002).
3. M. Lothaire, Applied Combinatorics on Words (2005).

The entirety of these works constitutes the founding mathematical territory, including their exercises, problems, examples, notes and references. Establish precise edition identities, availability and provenance before asserting that particular source representations are available.

Develop the mathematics of free monoids, morphisms, factorisations, primitive words, conjugacy, periodicity, unavoidable patterns, infinite words, word equations, quotient monoids, codes, numeration systems, noncommutative series, transformations, automata, transducers, mathematical indexes, pattern statistics and words as encodings of other structures.

These territories are interconnected and should not be treated as a prescribed chapter-by-chapter curriculum.

Seek economical mathematical constructions possessing many consequences. Establish the hypotheses, defining relationships, arguments, boundary cases, invariants, transport properties and alternative realisations that make them usable.

Investigate the distinctions between mathematical objects and their representations, between words and particular occurrences, and between equality and equivalence under an operation-preserving congruence.

Give particular attention to mathematical relationships that allow constructions to compose, survive transformation or become operative in previously unrelated inquiries.

**Condensation and intellectual circulation**

Read the mathematical direction recorded in:

https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-12-05-algebra-of-computational-structures

Incorporate its principles of generative mathematics, the algebra of forgetting and condensation through displacement into the mathematical remit.

Develop constructions in forms that permit their use outside the inquiries in which they originated. When reusing a construction, attend to what remains necessary to reconstruct, what becomes newly possible and what precise obstruction prevents further transport.

Let mathematical relationships determine the developing organisation of the library.

Preserve the existing mechanisms for independent problem formation, research conditions, encounters, molecular circulation, non-owning provenance, synthesis and independent scrutiny.

Do not introduce a global ontology, compulsory condensation assessments, reporting obligations or a universal mathematical implementation framework.

**Computational realisation**

Investigate mathematical constructions through executable witnesses, exact reference operations, enumerators, finite experiments, counterexamples and generators where worthwhile.

Distinguish a mathematical construction from the cost of its realisation. Study construction, navigation, transformation, materialisation and memory costs where computational relevance warrants it.

Permit mathematical software to emerge from the research itself.

**Independent and reciprocal research**

Word algebra is an independent mathematical enterprise.

Its relationships with species-calculus, knuth-fascicles and mibz2 are opportunities for mathematical transport and intellectual circulation. Establish substantive correspondences with precise arguments and provenance.

Do not subordinate the mathematical remit to the requirements of another project. Decoder performance acceptance remains within mibz2's own protocol.

**Initial research surface**

Establish overlapping, non-exclusive programmes suitable for word structures, factorisation and periodicity, algebra and congruences, equations and constraints, transformations and realisations, construction discovery, exploration and recurring synthesis.

Create an advisory surface representing the 34 chapters of the founding corpus. Unknown mathematical coverage must remain unknown.

Adapt the existing lightweight mathematical record conventions. Allow their organisation to develop through actual mathematical need.

**Verification**

Complete and verify the independent infrastructure transfer, destination-specific configuration, source registry, mathematical remit, fresh operational state and actual issue mirrors.

Run the transferred regression suites and disposable-remote protocol tests. Verify that every remote operation resolves to word-algebra rather than the donor.

Document the transfer, source availability, verification results and remaining limitations.

Respect copyright and confidentiality. Public mathematical records must contain independently expressed mathematical facts, constructions, arguments and ordinary bibliographical provenance. Do not redistribute copyrighted source transcriptions or disclose private source-access arrangements.

Integrate the clean bootstrap and leave the repository ready for its inaugural independent mathematical research swarm.

Do not launch that swarm yet.

---

## Commission B — Codex: source preparation assessment

Once you have obtained the three books, upload them to the private source environment and commission a separate Codex session.

---

Assess and prepare the three M. Lothaire monographs as durable private mathematical reading resources.

Read AGENTS.md and the established TRANSCRIPTION.md methodology. Consult the completed Bergeron preparation as a methodological precedent.

The founding works are Combinatorics on Words, Algebraic Combinatorics on Words, and Applied Combinatorics on Words.

Identify the actual editions and printings supplied. Preserve canonical originals and establish exact checksums, provenance, printed-page mappings, chapter and section navigation, source-specific item identifiers, available errata and source-image retrieval.

Inspect the existing text and mathematical extraction quality across representative territories of all three works.

In particular, test dense algebraic notation, word equations, mathematical displays, pseudocode, tables, trees, automata and transducer diagrams.

Determine which representations provide economical, mathematically faithful access. Distinguish material already adequately represented in its native digital form from material requiring visual correction or full page-anchored mathematical transcription.

Preserve the mathematical relationships expressed by diagrams and tables. Do not treat successful OCR or mathematical rendering as proof of transcription fidelity.

Prepare lightweight navigation, bounded reading representations and a technical assessment of the work remaining. Measure representative retrieval costs where possible.

Do not immediately undertake wholesale visual transcription of all three volumes. Establish the appropriate preparation strategy from actual source evidence.

Do not undertake substantive mathematical research, modify other source collections or recruit a swarm.

Commit, push and verify your preparation and assessment. Preserve confidentiality throughout.

---

# XII. What I would do after these commissions

Let the first available mathematical territory enter the swarm without waiting for every chapter to be prepared.

The initial swarm should encounter the complete founding ambition, the available sources, and the mathematical relationships we have already discovered through species-calculus and mibz2.

Then we should observe what mathematical objects emerge.

In particular, I would look for the first independently discovered construction that combines material from more than one Lothaire volume, or transports a construction from species-calculus into a substantially different mathematical setting.

I would not commission the public website until some mathematics has landed. We now have a good technical precedent for doing that economically when it becomes appropriate.

---

I have deliberately based this plan on the verified contents and selected publisher chapter descriptions, together with the existing mathematical research in your repositories. I have not read the entirety of the three monographs, confirmed access to their complete author-hosted manuscripts, or created any new repository. The detailed mathematical opportunities are prospective research directions, not claims that the books already supply their solutions.

What excites me most about word-algebra is that it supplies another fundamental perspective upon mathematical construction.

Species-calculus studies structures independently of the names of their constituents.

Word-algebra studies what becomes possible when those constituents possess an intrinsic order, admit concatenation, and can participate in equations, factorisations and transformations.

The relationship between the two opens up a much larger mathematical territory.

**We could gradually develop a mathematics of computational objects in which representation, transformation, forgetting and composition are themselves the means of inventing computation.**

That is the long-term direction I would pursue.
