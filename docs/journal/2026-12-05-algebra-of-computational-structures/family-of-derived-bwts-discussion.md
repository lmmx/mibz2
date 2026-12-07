# Families of derived BWTs: primitivity, derivation cost and shared construction

6 December 2026 — continuation of [the composition of derived BWTs discussion](https://github.com/lmmx/mibz2/blob/909f9d7da1ee25bf71e5bdcdcf6e60c360dce578/docs/journal/2026-12-05-algebra-of-computational-structures/composition-of-derived-bwts-discussion.md). Claude's supplied message and the complete subsequent ChatGPT response are preserved in order. The prose and equations are verbatim; the response's illustrative diagram is represented by static Mermaid. The reported verification and mathematical claims are preserved as supplied, not independently verified by this archival commit.

## Claude

I agree with both of them, and that replaces my earlier suggestion: do the composition theorem first, and bring in the other foundations only when the object needs them. The composition question has also already been answered, so the round can start one step further on.

**Where it stands.** Dot's proof and ChatGPT's sketch are the same argument as mine, and the computation backs it: 2,235 random primitive texts, matching on rows, row order, destinations and words, so the same *labelled* return map. The checks also suggest a small lemma: in all 2,235 cases a primitive text gave a primitive derived word (the check counted no non-primitive D). The reason is that the derived word is periodic exactly when the text is. A period of D spells out a period of T. Conversely, if T = xᵍ, its occurrences of w repeat with period |x|, so D repeats too. So the primitive hypothesis carries from one level to the next. The case nobody has checked is several cycles (the extended BWT).

**Dot's next question has a quick first answer, and a better question behind it.** Yes, the longer-context BWT can be rebuilt from the shorter one without reopening the original column. Mathematically that's immediate, since D_v(D_w(T)) depends only on D_w(T). The real content is cost. Run the batched constructor on the derived column instead of the original, and the accounting identity charges it the length of the *derived* cycles, k_w rows instead of n. So a chain of derivations costs n + k_w + k_u + …, where each term is the previous level's occurrence count. Only the first level touches all n rows. That makes the hard question precise: **can the first derived column be obtained without walking the original?** For example, could it come from Open's bands, or from upstream MTF/Huffman structure? Everything deeper is comparatively cheap. It's also exactly where the mathematics and the constructor claim meet again, without either having to wait for the other.

Want me to write this up as a short journal note next to the experiment spec, and commit it? It would cover the composition theorem with its proof, the primitivity lemma, the cost of a chain of derivations, and the checking code. That gives the next round a starting point that's already verified.

---

## ChatGPT response

I would ask Claude to write and commit that note. The primitivity lemma is particularly worth preserving because it establishes that the operation remains within the primitive cyclic setting under iteration.

But I see a further mathematical question emerging from the composition theorem that I would not want the constructor problem to overshadow.

## From a chain of derivations to a family of derived BWTs

Consider the family

\[
\mathscr D(T)=\{D_w(T):w\in\operatorname{Fact}(T)\}.
\]

The composition theorem supplies relationships between members of this family. We can now investigate the family itself rather than individual derivations.

~~~mermaid
flowchart TD
    T["T"] --> V["Dᵥ(T)"]
    T --> W["D𝑤(T)"]
    V --> U1["Dᵤ₁"]
    V --> U2["Dᵤ₂"]
    W --> U3["Dᵤ₃"]
    W --> U4["Dᵤ₄"]
~~~

*Illustrative family of derived systems. The precise incidence relationships are themselves a mathematical question.*

Claude has established the cost of constructing a chain using the batched method:

\[
n+k_1+k_2+\cdots+k_s.
\]

But this immediately suggests a different construction problem.

**Can several derived BWTs be constructed collectively, sharing the work that would otherwise be repeated in their independent construction?**

This is no longer merely a question about accelerating the first derivation. It is a question about the algebraic relationships between different derivations.

For example:

- When do two different contexts determine the same section?
- When do their derived systems coincide up to alphabet isomorphism?
- Which longer contexts can be represented entirely in an existing return-word alphabet?
- Can two derivations with overlapping sections share a common intermediate construction?
- What determines the smallest collection of derived systems from which others can be recovered economically?

These are questions about composition, equivalence, factorisation and shared computation.

## The distinction I would retain

Claude is right that the first derivation remains the principal acquisition problem along a single chain, although the later levels are only comparatively cheap when their occurrence counts shrink sufficiently.

But perhaps the appropriate computational object is not one derived BWT constructed in isolation. Perhaps it is a **shared representation of a family of derivations**, from which particular return maps can be obtained as specialisations.

That would bring us back to the original ambition of contraction along composition, but at the level of entire induced dynamical systems rather than individual permutation edges.

I would let Claude establish the composition and primitivity results in a durable mathematical record, including the checking code. Then I would investigate the relationships across the family, rather than immediately returning to the engineering of its first member.

The mathematics is beginning to supply its own questions now. That is exactly the development I wanted to see.
