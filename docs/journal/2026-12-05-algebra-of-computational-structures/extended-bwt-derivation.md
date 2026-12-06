# Derived BWTs beyond one primitive cycle: the extended BWT, periodic blocks and the primary index

6 December 2026. Status: **mathematical note with exhaustive finite checks.** It removes the
hypothesis "primitive cyclic text" from three earlier results: the derived-BWT theorem
([experiment spec §1.1](context-sections-derived-bwt-experiment.md)), the composition law
([derivation, composition and branching §§1–2](derivation-composition-and-branching.md)) and the
return-boundary theorem ([return boundaries](return-boundaries-and-the-implicit-context-family.md)).
It then applies them to the case a bzip2 decoder actually meets: one block, possibly a proper
power, decoded from a stored primary index. The checker is
[`extended_bwt_checks.py`](extended_bwt_checks.py); §8 gives its families and counts.

**Results in brief.**

1. All three theorems hold for the extended BWT of any multiset of primitive necklaces, copies
   included, with one change of convention: rotations compare by their infinite periodic
   continuations (ω-order), and equal infinite words are ordered by copy. Each cycle derives
   separately. A cycle without an occurrence of the context drops out. Distinct necklaces stay
   distinct after derivation.
2. A block `x^q` is the extended BWT of `q` copies of `x`. Its column does not depend on how
   the sort orders equal rotations. A decoder's LF, the standard permutation of the column, has
   `q` cycles and is never the block's own rotation shift when `q ≥ 2`. Derivation keeps the
   exponent: `D_w(x^q) = D_w(x)^q`.
3. The primary index of a derived column is a **pair**: the context row first reached from
   `origPtr`, and an offset into the return word arriving there. With that pair the derived
   column and its spelling reconstruct the block exactly. Adding the primary **row** to a
   context section, as the earlier top-trigram section `I(top_3gram) ∪ {orig_ptr}` did, does
   not in general give an LF. The smallest counterexample is `ababb`.
4. libbz2 does not store a fixed member of a class of equal rows as `origPtr`. For most periodic
   blocks it stores the last, for some the first or one in between. Decoding is the same from
   every member, so a decoder must not assume a positional tie rule, and none needs to.

## 1. Setting

`M = (T_1, …, T_m)` is a finite list of primitive words over an ordered alphabet; a word may
repeat. A **row** is a pair `(i, p)`, the rotation of `T_i` starting at `p`. Rows are ordered by
the infinite words `rot_p(T_i)^ω`. Two such words are equal only when the rotations are equal,
which for primitive words means two copies of the same necklace at matching positions. Those
ties are broken by copy index. By the Fine–Wilf theorem, two periodic words with periods `a` and
`b` that agree on `a + b − gcd(a, b)` letters are equal, so the comparison is finite. The
**extended BWT** column `L` lists the letter before each row
(Mantaci, Restivo, Rosone and Sciortino). `LF(i, p) = (i, p − 1)`.

**Lemma 0.** LF is the stable standard permutation of `L`. Its cycles are the words of `M`.

*Proof.* Rows ending in `c`, in row order, become the rows beginning with `c` when `c` is
prepended. Prepending one letter preserves ω-order (`c·u^ω` versus `c·v^ω` compares as
`u^ω` versus `v^ω`) and preserves copy indices. ∎

This is the Gessel–Reutenauer correspondence specialised to the BWT: a column, read by its
standard permutation, is a multiset of primitive necklaces. The ordinary cyclic BWT of a
primitive text is the case `m = 1`.

A **context** `w` selects the rows whose infinite word begins with `w`. These rows are
contiguous. The occurrences of `w` in the cycle `T_i` are the positions `p` with
`rot_p(T_i)^ω` beginning with `w`; when `|w| > |T_i|` they still make sense and may overlap.
Return words, complete return words `r·w`, the derived word `D_w(T_i)` and the spelling `η_w`
are defined cycle by cycle exactly as before. One alphabet serves all cycles: the distinct
return words of every cycle, ordered by their complete return words.

## 2. Derived necklaces

**Lemma 1.** Complete return words of all cycles together form a prefix code. For each cycle
containing `w`, `D_w(T_i)` is primitive, and `D_w(T_i)` is conjugate to `D_w(T_j)` exactly
when `T_i` is conjugate to `T_j`.

*Proof.* If `r·w` were a proper prefix of `r'·w`, then `w` would occur in the cycle of `r'` at
offset `|r| < |r'|` after the start of `r'`, contradicting that `r'` ends at the next
occurrence. Primitivity is the single-cycle lemma applied to each cycle. For the last claim,
spelling a rotation of `D_w(T_i)` that starts at an occurrence gives the rotation of `T_i`
that starts there. So conjugate derived words spell conjugate texts. Conversely, conjugate
texts have the same return-word sequence up to rotation. ∎

So `D_w(M)`, the list of derived words of the cycles containing `w` in their original order,
is again a list of primitive words. Copies stay copies and distinct necklaces stay distinct.

## 3. The derived extended BWT

**Theorem 1.** The `w`-rows of `eBWT(M)`, in order, are the rows of `eBWT(D_w(M))`. First
return of LF to the `w`-rows is LF of `eBWT(D_w(M))`. The word emitted on that return is
`η_w` of the derived column's letter at the row.

*Proof.* Let `d` and `e` be the infinite derived words at two `w`-rows. Spelling is injective on
infinite sequences of a prefix code, so `η(d) = η(e)` exactly when `d = e`. If `d ≠ e`, let
`d_t ≠ e_t` be the first difference. After the common spelled prefix, the two spelled words
continue with `r_{d_t}·w…` and `r_{e_t}·w…`, since every return word is followed by `w`. Distinct
complete return words differ within the shorter one, so the spelled order is the order of
`r_{d_t}·w` and `r_{e_t}·w`, which is the derived letter order. Equal infinite words arise
only from copies, and the derived copy order is the original one. The `w`-rows are therefore
ordered as the derived rows. LF steps back to the previous occurrence of `w` within the
same cycle, which is derived LF, and the skipped segment is the return word. ∎

Two details of the proof are not decoration. Ordering rotations of different lengths by the
rotation itself rather than by its infinite continuation breaks Lemma 0. Ordering return words
by `r` rather than `r·w` breaks the row order. The checker catches both mutations (§8).
Reversing the copy order is harmless; any fixed order of copies works.

**Example.** `M = (aab, ab)`, `w = a`. The cycle `aab` has return words `a`, `ab`; the cycle
`ab` has `ab`. Ordered by `a·a < ab·a`, the letters are `0 = a`, `1 = ab`. So
`D_a(M) = (01, 1)`, and the three `a`-rows of `eBWT(M)` are the three rows of `eBWT(01, 1)`.

## 4. Composition

**Theorem 2.** Let `v` be a context of `D_w(M)` and `u = η_w(v)·w`. Then
`D_v(D_w(M)) ≅ D_u(M)` as labelled return maps: the same rows, order, destinations and spelled
words. The cycles that keep an occurrence are the same on both sides.

*Proof.* The occurrence argument of the single-cycle proof is local to a cycle. It identifies
occurrences of `v` in `D_w(T_i)` with occurrences of `u` in `T_i`, for each `i`. Order and
return maps then follow from Theorem 1 and the nested-return lemma, as before. ∎

## 5. Return boundaries

The return-boundary theorem used a primitive cyclic text in three places: the common prefix
`P` of adjacent rows is finite, the proper suffixes of `P` are branching, and each first-letter
section carries one cyclic order. In the extended setting:

- **Equal rows.** Adjacent rows of two copies of a necklace have equal infinite words. Set
  `P = ∞` for such a gap. It lies in every section containing the pair and never separates two
  letters. Every other gap has a finite `P`, shorter than `|T_i| + |T_j| − gcd(|T_i|, |T_j|)`,
  and possibly longer than either word.
- **Links.** `H(P)` is defined as before: the longest prefix of `P` that occurs again wholly
  inside `P` at a positive offset, overlaps included. A proper suffix `s` of `P` is still a
  branching context. The two rows meeting at `P` have shifts beginning with `s` and continuing
  with the two different letters after `P`. So `H(P)` is a vertex of the compact tree of all
  rows.
- **Routing.** The single cyclic order on a first-letter section `C` becomes the first-return
  permutation of LF on `C`, which may have several cycles. For `W ⊂ C`, the predecessor
  `ρ_W(j)` (the previous visit to `W` in forward text order) is first return of that permutation
  to `W`. Every cycle that meets `W` passes through `C`.

**Theorem 3.** With these readings, the statement and proof of the return-boundary theorem
stand unchanged for `eBWT(M)`. A gap `g` separates two outgoing letters at a section `W`
exactly when `W ∈ (H(P_g), P_g]`. The sorted canonical code is
`F_W(j) = #{separating gaps before j in W}`. The column is `L_W(j) = F_W(ρ_W(j))`. The vocabulary
size is one plus the number of separating gaps. The links are recoverable from the columns:
`H(P)` is the deepest nonempty prefix of `P` at which the two rows keep equal sorted codes.

The family loses one more thing than in the single-cycle case. Exact emission at one section
reconstructs only the cycles that meet that section. A cycle that misses `W` is invisible
there, and Theorem 1 drops it. To recover all of `M` from one section, the section must meet
every cycle; the root section does.

## 6. Periodic blocks

A bzip2 block is one cyclic word `T` of length `n`, which may be a proper power `x^q` with `x`
primitive and `q ≥ 2` (for example `abab…ab`; RLE1 does not prevent this).

**Proposition 4.** Let `T = x^q`.

(a) The block's BWT column is the same however the sort orders equal rotations. It equals
`eBWT` of `q` copies of `x`: each letter of the BWT of `x`, repeated `q` times.

(b) The decoder's LF, the standard permutation of that column, has `q` cycles, each spelling
`x`. The block's own rotation shift `s ↦ s − 1` is a single `n`-cycle, so for `q ≥ 2` it is
never the standard permutation. The two maps send every row to equal rows.

(c) For every context `w`, `D_w(x^q) = D_w(x)^q`, with the same spelling dictionary. Read as `q`
copies, Theorems 1–3 apply to the block. Read as one cyclic word, the derived block is a proper
power with the same exponent.

*Proof.* (a) Equal rotations are equal rows, so their order is invisible in `L`. Rotation `s`
of `x^q` is `rot_{s mod |x|}(x)^q`, whose order agrees with the ω-order of
`rot_{s mod |x|}(x)`. (b) Lemma 0 for `q` copies gives the cycles. Under any tie order the
shift, read on ranks, is a single cycle of length `n`, while the standard permutation has `q`
cycles. They are therefore different permutations. Both send rotation `s` to a row equal to
rotation `s − 1`. (c) Occurrences of `w` in `x^q` are those in `x`,
repeated with period `|x|`. ∎

So the earlier statement "`D_w(T)` is primitive exactly when `T` is" sharpens to:
**derivation preserves the exponent.**

## 7. The primary index

bzip2 stores `origPtr`, the row of rotation 0 of the block (after RLE1). It decodes by the
forward walk `ψ = LF⁻¹`, the inverse standard permutation, from that row: emit the row's first
letter, step, `n` times. For a periodic block the walk goes `q` times around a cycle of length
`|x|`.

**Proposition 5.** Let `j₀` be any row equal to rotation 0, and `w` a context occurring in `T`.

(a) The forward walk from `j₀` reproduces `T`, whichever member of the class `j₀` is.

(b) The first `k ≥ 0` with `ψ^k(j₀)` a `w`-row is `o`, the first occurrence of `w` at or after
position 0. Let `j*` be the rank of that row in the `w`-section.

(c) Forward-decode `eBWT(D_w(M))` from `j*` for `|occ_T(w)|` steps, spelling each derived first
letter by `η_w`, to obtain `S`. Then `T = S[n−o:]·S[:n−o]`. The offset satisfies
`0 ≤ o < |η_w(L_D[j*])|`: when `o > 0`, the return word arriving at `j*` straddles position 0,
and `T[:o]` is its last `o` bytes.

*Proof.* (a) Equal rows have equal first letters and, under `ψ`, equal successors up to
equality of rows, so the emitted words agree. (b) `ψ` advances one text position. (c) `S` is
`T` rotated to start at `o`, by Theorem 1 read forwards. The bound holds because the previous
occurrence lies at or before position 0 cyclically. ∎

**The primary is a pair, not a row.** The derived column keeps its LF when the primary is
carried as `(j*, o)`. Adding the primary row to the section breaks it. For a primitive block
with `0` not an occurrence of `w`, the first-return map on `I(w) ∪ {row of rotation 0}` is LF of
some column only if each emitted word's rows land, in order, on a contiguous block of the
section. This fails in 2.8% of the checked cases (§8). The smallest is `T = ababb`,
`w = b`. The rows, in order, are rotations `0, 2, 4, 1, 3`. The section holds rotations
`0, 1, 3, 4`, at ranks `0, 3, 4, 2`. The rows of rotations 0 and 4 both emit `b` on their
return. They land on rotations 4 and 3, at section positions 1 and 3, which are not
contiguous. The precomputed top-trigram table used exactly the section
`I(top_3gram) ∪ {orig_ptr}`
([experiment spec §0.1](context-sections-derived-bwt-experiment.md)). An explicit edge table is
indifferent to this. A rank/select-coded derived column is not. The
[derived-column-routing probe](../../../research/permutation-product-probes/derived-column-routing/registration.md)
already coded the column on `I(top_3gram)` alone. It recorded the primary as one split
excursion, an exception beside the column. That is the pair `(j*, o)` in another form.
Proposition 5 shows the split is exact, and the counterexample shows it is necessary.

**One case of that rule cannot occur in a bzip2 block.** The probe's rule has a third case: the
primary on an LF cycle that never meets the interval. By Proposition 4(b), the cycles of a
block's LF are the `q` copies of `x`. A context occurs in one copy exactly when it occurs in
all of them. So for a single block, either `w` does not occur at all or every cycle meets its
section. The third case needs a column whose cycles are distinct necklaces. Such a column is a
legal extended BWT but never the column of one bzip2 block. This agrees with the probe's held-out
census (`OutsideDisjoint = 0`, all 116 blocks primitive), and it makes the count structural
rather than empirical.

**libbz2's choice inside a class of equal rows.** For every block in the libbz2 family (§8),
the stored `origPtr` is a row equal to rotation 0. For periodic blocks it is usually the last
row of the class, but not always. For example, `aabaaaba` (`q = 2`) gets the first, and
`aabaaabaaaba` (`q = 3`) gets the middle one. By Proposition 5(a) this does not matter to a
decoder that uses only the column and the standard permutation, which is all a bzip2 decoder
has. It does matter to any reasoning that identifies `origPtr` with "rotation 0 under position
ties": that identification is false for libbz2's output.

## 8. Checks

`python3 extended_bwt_checks.py` (Python 3.13.18; about 34 seconds). `--quick` runs smaller
families in a few seconds. All assertions passed; the counts are the full run's.

| Check | Family (exhaustive) | Count |
|---|---|---|
| Lemma 0, Theorems 1 and 3 | every multiset of primitive necklaces with total length ≤ 10 over `{a,b}` and ≤ 7 over `{a,b,c}`; every context up to the longest word + 2 | 5,325 collections, 212,172 contexts (27,477 with several derived cycles, 162,317 dropping a cycle) |
| Theorem 2 | each derived context of length ≤ 3 in the above | 744,194 compositions |
| Link recovery (converse of Theorem 3) | total length ≤ 8 over `{a,b}`, ≤ 5 over `{a,b,c}` | 2,496 gaps |
| Propositions 4 and 5 | every block of length ≤ 12 over `{a,b}` and ≤ 8 over `{a,b,c}`, every context of length ≤ 3, every primary row in the class | 18,030 blocks (293 periodic; shift ≠ standard permutation in all 293), 245,706 block contexts |
| libbz2 `origPtr` | every block without a run of 4 equal bytes, length ≤ 14 over `{a,b}`, ≤ 9 over `{a,b,c}` | 38,945 blocks (322 periodic); class position last row in 290, first in 30, a middle row in 2 |
| Primary row in a section | primitive blocks, length ≤ 12 over `{a,b}`, ≤ 8 over `{a,b,c}`, contexts of length 1–3 | 190,034 sections, 5,266 not an LF |

Mutations, each run on the binary family of total length ≤ 6 and blocks ≤ 8: ordering letters
by `r` instead of `r·w` fails *row order*; ordering rows by the finite rotation instead of its
infinite continuation fails the Lemma 0 assertion; computing links without overlaps fails
`L_W = F_W(ρ_W)`. Reversing the copy order, or breaking ties by position before copy, changes
nothing, as §3 says it should.

## 9. Open

- **Decoder consequence.** A periodic block's derived walk must wrap `q` times. The step
  count is `|occ_T(w)|`, not the derived cycle length (Proposition 5(c)). Section products
  that carry the primary as a row are edge tables, which is fine. A coded derived column needs
  the pair, as the routing probe's split exception already provides.
- **Several blocks at once.** Several bzip2 blocks decoded together form a multiset of
  necklaces with their own primary rows. Theorem 1 then gives one derived eBWT for all of
  them under a common context. Whether a shared derived column across blocks buys anything
  is unexplored.
- **libbz2's tie rule.** The observed position of `origPtr` inside the class follows from the
  fallback sort's bucket refinement. It has not been derived. Nothing in decoding depends on
  it.
