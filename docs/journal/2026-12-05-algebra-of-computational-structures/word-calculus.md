Yes. I think Lothaire is the strongest candidate for the next independent mathematical research project, particularly given what has already emerged from species-calculus.

But I would distinguish its intellectual purpose quite carefully.

Species-calculus investigates **the generative algebra of combinatorial structures**.

A Lothaire-based project could investigate **the intrinsic algebra, geometry and transformations of words**.

These would be complementary mathematical enterprises, capable of developing independently and encountering one another through substantive mathematical relationships.

## 1. Lothaire is an entire mathematical territory

I've revisited the contents of the three volumes. Their scope is considerably broader than string algorithms.

**I. Combinatorics on Words**

1983 · Cambridge reissue 1997

Free monoids, morphisms, factorisations, periodicity, subwords, equations, rearrangements and trees.

The foundational algebra of words. <!-- Original chat citations: turn120729search0, turn120729search2 -->

---

**II. Algebraic Combinatorics on Words**

2002 · 520 pages

Sturmian words, the plactic monoid, codes, numeration systems, noncommutative series, transformations, permutation statistics and systems of word equations.

This is arguably the richest territory for our particular mathematical ambitions. <!-- Original chat citations: turn120729search6, turn371408search4 -->

---

**III. Applied Combinatorics on Words**

2005

Automata, transducers, suffix structures, contexts of factors, pattern matching, periodic structures, counting, sampling and coding.

The passage from the mathematics of words to computational realisations. <!-- Original chat citations: turn120729search4, turn371408search33 -->

I would give particular attention to the exercises and problems, just as we have with Bergeron. The preface to Volume II explicitly identifies these as places where the mathematical developments are extended. <!-- Original chat citation: turn120729search10 -->

## 2. There is already a deep connection to the algebra of forgetting

Chapter 5 of *Algebraic Combinatorics on Words* concerns the plactic monoid.

This is an extraordinarily appropriate subject given our recent discussions.

Start with the free monoid of words \(A^*\). Apply Schensted insertion to a word \(w\), producing a tableau \(P(w)\).

Now identify words whenever they produce the same tableau:

\[
u\sim v\iff P(u)=P(v).
\]

The remarkable property is that this equivalence is a monoid congruence. It respects concatenation. The resulting quotient is the plactic monoid. Its defining relations were established by Knuth. <!-- Original chat citations: turn339958search0, turn339958search1 -->

```text
      132       ≡       312
        \               /
         \             /
          +-----+-----+
                ↓
              ┌───┬───┐
              │ 1 │ 2 │
              ├───┼───┘
              │ 3 │
              └───┘

         Same insertion tableau
```

*Distinct words become the same element of a new algebra, while multiplication remains well-defined.*

This is not merely an example of compressing words. It is a mathematically principled forgetting of distinctions that permits the construction of a new algebraic object.

And look at the connections we suddenly have:

- Knuth's combinatorial mathematics.
- Species and the classification of structures.
- Lothaire's word algebra.
- Our own investigation into operation-preserving quotients.

This is exactly the kind of encounter we want.

## 3. A potential sister project

I would call the repository **`spin-arb/word-calculus`**.

The intellectual remit could be:

> Develop an operative mathematical calculus of words, their factorisations, transformations, symmetries, congruences, representations and computational realisations. Investigate the structural relationships through which words become objects of algebraic construction.

In particular, I see several fertile territories.

| Mathematical territory | Generative possibilities |
|---|---|
| Free monoids and morphisms | Composition, substitution and transport |
| Lyndon factorisations | Canonical decomposition of words |
| Periodicity | Arithmetic representations of repeated structure |
| Congruences and quotient monoids | Operation-preserving forgetting |
| Codes | Unique decomposition and reconstruction |
| Word equations | Structural constraints and implicit constructions |
| Automata and transducers | Executable transformations of words |
| Contexts of factors | Occurrence identity and structural differentiation |
| Noncommutative series | Algebraic manipulation of families of words |

These are mathematical opportunities, not proposed swarm departments.

## 4. The relationship to mibz2 is especially direct

I would supplement Lothaire with Dominique Perrin and Antonio Restivo's [Enumerative Combinatorics on Words](https://www-igm.univ-mlv.fr/~perrin/Recherche/Publications/BookChapters/enhandbook.pdf).

Its contents explicitly connect Lyndon words, necklaces, circular codes, de Bruijn cycles, BWT inversion, the Gessel–Reutenauer bijection and suffix arrays. <!-- Original chat citation: turn371408search32 -->

This could supply the mathematical bridge between species-calculus and word-calculus.

```mermaid
flowchart TD
    S["species-calculus<br/>Structural constructions"] ---|Contexts · Necklaces| W["word-calculus<br/>Algebra of words"]
    S ---|Quotients · Representations| M["mibz2<br/>Computational realisation"]
    W ---|BWT · LF · Grammars| M
```

*Independent research territories with mathematically substantive interfaces.*

I wouldn't subordinate word-calculus to the decompressor. Its mathematical independence would be essential to its fertility.

## 5. What I would do differently this time

We have learnt quite a lot from preparing Bergeron.

I would not immediately commission transcription of all three Lothaire volumes. Instead, I would establish the available editions, inspect their existing mathematical text layers and determine what preparation is genuinely necessary.

The old author-hosted manuscript URLs remain inaccessible through my browser tools, so their present availability needs further verification.

Then I would transfer the swarm infrastructure from a clean, pinned species-calculus revision, preserving the mathematical practices we have developed without importing its domain-specific research state.

**Word-calculus would be the next experiment in condensation through displacement.** Can the intellectual practices we are developing in species-calculus themselves be transported into another mathematical discipline?

And can the mathematics produced by these two independent communities enter into conjunction, generating constructions that neither would have discovered alone?

That is what makes establishing another project interesting to me, rather than simply the opportunity to accumulate another collection of mathematical books.
