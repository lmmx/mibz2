# Branching in derived-BWT families: context sections and spelling dictionaries

6 December 2026 — continuation of [the family of derived BWTs discussion](family-of-derived-bwts-discussion.md). Both supplied messages are preserved verbatim in order. The mathematical note and checking code already committed at [80e45c86](https://github.com/lmmx/mibz2/commit/80e45c86) are not duplicated; see [derivation-composition-and-branching.md](derivation-composition-and-branching.md). Reported checks and claims are preserved as supplied; this archive does not independently verify them or commission work.

## Dot

I’d have Claude preserve the proof and checks, then study the family. There’s an immediate simplification: **two forward-context sections can’t partially overlap.** If a row starts with both contexts, one context is a prefix of the other. So the sections are nested or disjoint. If extending a context drops no occurrences, it hasn’t produced a new section at all. Once you identify those equal sections, the family is a tree branching exactly where the next byte actually separates occurrences.

That makes the next question sharper than “can the family share work?” At a branch, **what does the parent’s derived column retain that lets you obtain both children without reopening the original?** Your composition result gives the clean case, where the longer context ends at a certified return boundary. I’d now look at a child whose context stops *inside* a return word: does it become one context in the derived alphabet, or a union of several? And does induction on that union still give one derived BWT in the inherited order?

I’d try to settle that on one branching example before building anything. It’s a mathematical question the family itself has supplied, and it stays interesting whether or not the constructor beats Open.

---

## Claude

Recording the proof and checks first, then I'll study Dot's branching question.

I've written up the proof and checks, and checked Dot's branching question on random examples. The note is on master as [`80e45c86`](https://github.com/lmmx/mibz2/commit/80e45c86): `docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md`. It includes its checking code, which I re-ran from the committed text.

**Dot's question: a child context that stops inside a return word.**

- **It's often a union, not a single context.** I tested 2,357 random children extending w by 1 to 6 bytes. In 1,276 of them the child's rows form a union of 2 to 8 contexts of the derived word, not one. Example: in `bbbabbaaabaaabbbbbbbbaabaaaab` with w = `aa`, the child `aab` covers three return words, `aab`, `aabbbbabb` and `aabbbbbbbb`, and ends inside each of them.
- **That union is always one contiguous block of the derived BWT's rows** (every case). The proof takes one line: the child's rows are contiguous in the original BWT, and the derived-BWT theorem says those rows are in the derived word's order.
- **Induction on the union still gives one derived BWT in the inherited order.** The lifted first-return map matched the direct derived BWT in every case: same rows, order, destinations and words. The proof combines the derived-BWT theorem applied at the child with the nested-return lemma.

**What the parent must keep.** The derived column on its own isn't enough. The child's letters are ordered by their *spellings* followed by the child context, not by the derived word's own order, and the parent can't tell where the child's block starts and ends without knowing how its letters are spelled. With the spelling dictionary, the child is fully determined without reopening the original. Building it costs one row operation per occurrence of the parent context, not n.

**What else the note records:**
- **The composition theorem**, with the three-step proof and the 1,958-case check, and the link to Durand's classical result.
- **The primitivity lemma:** the derived word is primitive exactly when the text is, so the theorem can be reapplied at every level.
- **The cost of a chain of derivations,** which makes the computational question precise: can the *first* derived column be obtained without walking the original?
- **Dot's tree observation:** context sections are nested or disjoint, so the family branches exactly where occurrences separate. It has the shape of the suffix tree.

Still open: several cycles (the extended BWT) and the primary-row convention, which nothing here covers yet. Also how much of the spelling dictionary a child really needs, and whether Open's last-column sections relate to this tree at all.
