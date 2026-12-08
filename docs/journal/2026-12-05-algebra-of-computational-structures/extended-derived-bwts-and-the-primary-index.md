# Derived BWTs on several cycles, non-primitive blocks and bzip2's primary index

6 December 2026. Status: **mathematical note with exhaustive finite checks.** It settles the
first open item of [derivation, composition and branching](derivation-composition-and-branching.md)
§6. The theorems there and in [return boundaries](return-boundaries-and-the-implicit-context-family.md)
were stated for one primitive cyclic text. Here they are restated and proved for the extended BWT
of a multiset of necklaces. Non-primitive blocks and bzip2's `origPtr` then follow as special
cases. The checker is [extended_derived_bwt_checks.py](extended_derived_bwt_checks.py). It uses
only the standard library and runs in about 35 seconds.

## Summary

1. **The derived-BWT theorem, composition and branching hold verbatim for the extended BWT.**
   Rows are compared as infinite periodic words, and LF is the stable ranking of the column.
   Necklaces that never meet the context drop out of the derived multiset. A necklace that meets
   it once becomes a derived necklace of length one, whose single letter spells the whole
   necklace.
2. **A non-primitive block `x^q` is the extended BWT of `q` copies of `x`.** Under the stable LF,
   which is what bzip2's decoder computes, its column has `q` cycles, not one. Every statement
   above therefore applies to it, with the copies carried along in order.
3. **The return-boundary theorem holds for multisets with one change.** The cyclic order on each
   first-letter section becomes the first-return *permutation* on that section, and it may have
   several cycles. Adjacent identical rows (copies) never separate a letter. The family of
   nonempty sections forgets how many necklaces there are. `abcd`, `{ab, cd}` and
   `{a, b, c, d}` have the same family.
4. **bzip2's primary index transports to every section as a pair `(π_W, δ_W)`**, a derived row and
   a byte offset inside its outgoing return word. With it, the derived column reproduces bzip2's
   output for *any* column and any `origPtr`, including malformed columns whose walk does not
   close after a whole number of laps. This proves the three-case primary-row rule of the
   [derived-column routing registration](../../../research/permutation-product-probes/derived-column-routing/registration.md)
   in general. The third case, a cycle that misses the section, cannot occur in a valid block.
5. **The family together with `origPtr` determines `π_W` only inside `origPtr`'s first-letter
   section.** Outside it, `abbc` and `abcb` have the same family and the same primary row but
   different transported primaries.
6. **The real encoder.** For 13,742 small blocks, `bz2.compress` emits exactly the column of
   sorted rotations, and its `origPtr` names a row equal to rotation 0. In the 178 periodic
   blocks it names the last copy 152 times, the first 24 times and a middle copy twice. Neither a
   decoder nor the transport may assume which copy it names, and neither needs to.

## 0. Setting

A **multiset** `M` is a list of primitive necklaces `x_1, …, x_m`, and the same necklace may
appear more than once. A **row** is `(i, p)`, necklace `i` read from offset `p` as the infinite
periodic word `ω(i, p)`. Rows are sorted by `ω` (the order used by Mantaci, Restivo, Rosone and
Sciortino's extended BWT). Rows of identical copies tie, and the tie is broken by necklace index.
Copies are listed consecutively. The column `L` holds each row's preceding symbol, and
`LF(i, p) = (i, p − 1)`.

*The stable ranking of `L` is this LF.* Rows with equal `ω` have equal `L` symbols, and their
predecessors also have equal `ω`, in the same order of necklace index. A stable ranking keeps that
order. The checker asserts this for every multiset it enumerates.

*Enumeration.* By the Chen–Fox–Lyndon theorem, each word has a unique non-increasing
factorisation into Lyndon words. So enumerating words of length `N` enumerates each multiset of
primitive necklaces of total length `N` exactly once, and repeated factors are the copies.

*Finite keys.* Two different periodic words with periods `a` and `b` cannot agree on `a + b`
letters (Fine and Wilf). Prefixes of length `2N + 2` therefore decide the order, and every finite
longest common prefix is shorter than that.

A **context** `w` selects the rows `ω(i, p)` that begin with `w`. Since `ω` may be longer than its
necklace, `w` may be too: `aba` occurs in the necklace `ab`. The **return word** at an occurrence
runs to the next occurrence in the same necklace, or around the whole necklace when there is only
one occurrence. The derived letters are ordered by complete return words `rw`.

## 1. The derived-BWT theorem on the extended BWT

**Lemma 1′.** For a necklace `x` that contains `w`, `D_w(x)` is primitive. For two such necklaces,
`D_w(x)` and `D_w(y)` are conjugate if and only if `x` and `y` are. Necklaces that do not contain
`w` contribute nothing.

*Proof.* If `D_w(x) = s^q` with `q ≥ 2`, then `x = η_w(s)^q`. Conjugate derived words spell
conjugate necklaces. Conversely, conjugate necklaces have rotated return sequences. ∎

So `D_w(M)` is again a multiset of primitive necklaces. Copies stay copies and distinct necklaces
stay distinct. Keep the original necklace order for the derived multiset.

**Theorem 1.** Let `w` occur in `M`.

1. The `w`-rows of `M`, in order, are the rows of `D_w(M)` in order, ties included.
2. First return of LF to them is the stable LF of `D_w(M)`'s column.
3. The word emitted on that return is the derived letter at the row.

*Proof.* Take derived rows `X` and `Y`. The bytes of `η(X^∞)` are `ω` at the corresponding
original row. Its parse into return words is forced, because the occurrences of `w` in an
infinite word determine it. Hence `η(X^∞) = η(Y^∞)` exactly when `X^∞ = Y^∞`. Otherwise let `j` be
the first index at which `X^∞` and `Y^∞` differ. The bytes agree up to the `j`-th return word, and
continue with `x_j w` and `y_j w` respectively. These are distinct elements of a prefix code (§1.1
of the [experiment](context-sections-derived-bwt-experiment.md)), so the bytes compare as the
letters do. Ties are copies in both orders, and both are broken by the inherited necklace index.
This proves (1). LF on a `w`-row steps backwards through its own necklace until it reaches the
previous occurrence, and that is derived LF. The bytes skipped form the return word. Copies return
to copies of the same index, so this LF is the stable ranking. ∎

The checker covers every multiset of total length at most 11 over `{a, b}` and at most 7 over
`{a, b, c}`: 7,373 multisets, 3,138 with copies. It checks every context of length at most 3, so
91,315 derived multisets and 186,858 rows. Rows, order, destinations and emitted words agree in
every case. 147,622 necklaces vanished and 112,884 became single derived letters.

## 2. Composition and branching

The proofs of composition (`D_v(D_w(M)) ≅ D_{η_w(v)w}(M)`) and of branching inside return words
use only three facts: occurrences parse uniquely, complete return words form a prefix code, and
first returns nest. All three hold for infinite periodic words. One step needs care. In an
occurrence of `u = η_w(v)·w`, are the successive starts of `w` exactly those spelled by `v`? Yes.
Each `r w` with `r` a return word contains no occurrence of `w` at a positive offset before `|r|`,
and that is a property of the string `r w` alone, so it holds in any necklace.

**Checked:** all derived contexts `v` of up to two derived letters, at every `w` of length at most
3, on the same multisets. This gives 293,618 compositions, with the same rows, order,
destinations and spelled words. It also covers 256,236 proper children `x` of `w`, with
`|x| − |w| ≤ 3`. In every case the set `U` is contiguous and lifts to `D_x(M)`. `U` is a union of
several derived contexts in 10,630 cases.

## 3. Non-primitive blocks

bzip2 sorts the `n` cyclic rotations of a block. When `B = x^q`, rotations `p` and `p + |x|` are
equal strings. The column is the same whatever the tie order. It is the column of `bwt(x)` with
each symbol repeated `q` times. A decoder sees only this column and builds the stable LF from it.
By §0, that LF is the extended BWT of `q` copies of `x`. It has `q` cycles, each spelling `x`.
bzip2's forward walk of `n` steps from `origPtr` goes `q` times round one of them, which is why it
still prints `x^q`.

Everything in §§1–2 therefore applies to non-primitive blocks in multiset form. The derived
column at `w` is that of `q` copies of `D_w(x)`. The single-cycle statement in
[derivation §1](derivation-composition-and-branching.md) ("`D_w(T)` is primitive if and only if
`T` is") is the case `q = 1` of Lemma 1′.

The checker builds each periodic block's column twice, once by sorting rotations and once as the
extended BWT of its copies. The columns are identical, and the ordered keys agree row by row.

## 4. The return-boundary theorem for multisets

**Theorem 3.** Take the ordered compact trie of the infinite words `ω` of all rows. On it, the
following determine each other:

1. the canonical column of every nonempty context section;
2. the links `P ↦ H(P)` on adjacent gaps with a finite common prefix, the positions of the
   **copy gaps** (adjacent identical rows), and, on each first-letter section, the first-return
   permutation of LF.

*Proof (the changes).* For a finite gap `P`, the original argument applies to infinite words. The
rows' equal outgoing letters at `w` force `w` to be a prefix of `H(P)`. `H(P)` is a vertex
because every rotation of a row is a row, so each proper suffix of `P` inherits the two following
letters that separate the rows. A copy gap joins identical infinite words. Those rows have the
same return word at every context and never separate a letter. Hence
`F_W(j) = #{finite gaps g in [ℓ, j) : W ∈ (H(P_g), P_g]}`.

The previous visit `ρ_W(j)` is now the previous occurrence in **the same necklace**. It is
obtained by restricting the first-letter section's permutation, by nested returns. So again
`L_W(j) = F_W(ρ_W(j))`. Conversely, stable ranking of the canonical column at a first-letter
section `C` gives back that permutation (§0, copies included). Recovering `H(P)` and the linear
vocabulary count are unchanged, since copy gaps contribute nothing. ∎

**Checked:** every multiset of total length at most 12 over `{a, b}` and at most 8 over
`{a, b, c}` (18,030 multisets). That is 267,316 canonical columns against direct derivation and
sorting, with 268,682 gap tests and 17,128 copy gaps. The checks covered the links, the formula
for each entry, the recovery of the links from the columns, the bottom-up vocabulary count, and
the preorder-neighbour construction of `H(P)`.

**What the family forgets: the number of necklaces.** Each first-letter section keeps its own
cycles. Which cycle of one section belongs to the same necklace as a cycle of another is exactly
the interleaving that the family already forgets. Among the 14,385 distinct families in that
range, 972 contain multisets with different numbers of necklaces. 78 of them contain both a single
primitive text and a multiset of several necklaces. The smallest example is `abcd`, `{ab, cd}`
and `{a, b, c, d}`. Every nonempty section of each is a singleton, with column `0`.
Single-cycleness is a property of the root column alone. The converse statement in the return
boundaries note changes accordingly. Exact emission at one section recovers only the necklaces
that contain its context, so recovering `M` needs sections that meet every necklace, for example
all first-letter sections.

## 5. bzip2's primary index

Let `r₀` be the row named by `origPtr`. For a section `W`, follow LF backwards from `r₀` until the
first `W`-row. Call that row's index inside `W` **`π_W`**, and the number of steps **`δ_W`**.
Then `δ_W` is smaller than the length of the outgoing return word at `π_W`, because `r₀` lies
inside that excursion. `δ_W = 0` exactly when `r₀ ∈ W`.

**Theorem 4.** For any column `L` of length `n` and any `origPtr`, bzip2 emits `n` bytes by
walking forward from `r₀`. These are:

- if `r₀`'s cycle meets `W`: bytes `δ_W … δ_W + n − 1` of the spelled forward derived walk that
  starts at `π_W`;
- otherwise: the bytes of `r₀`'s own necklace, repeated from `r₀`.

*Proof.* Forward bzip2 steps are inverse stable LF, and they stay in `r₀`'s necklace. If that
necklace contains `w`, Theorem 1 makes the forward walk from `π_W` spell the necklace from the
occurrence `δ_W` bytes before `r₀`. Dropping `δ_W` bytes aligns it, and laps repeat. If the
necklace does not contain `w`, the walk never enters `W`. ∎

For a **valid** block `B = x^q`, the walk takes `k_W` derived steps and spells `n` bytes. The
output is `S[δ:] + S[:δ]`. The third case is impossible, because every cycle is a copy of `x` and
meets every nonempty section. A cycle that misses a section therefore certifies that the column
is not the BWT of any block. These are the registration's cases `Inside` (`δ = 0`),
`OutsideMeeting` (one excursion split at `δ`) and `OutsideDisjoint`. The 116 held-out Wikidata
blocks had `OutsideDisjoint = 0`, as they must.

**Checked:**
- Every block over `{a, b}` up to length 12 and over `{a, b, c}` up to length 7, with **every copy
  of rotation 0** as primary: 11,469 blocks, 212 of them periodic, and 146,066 section transports.
- Every column (as every multiset) over `{a, b}` up to length 9 and over `{a, b, c}` up to 6, with
  every row as `origPtr` and every context of length at most 2. This gives 28,418 `Inside`, 37,292
  `OutsideMeeting` and 22,704 `OutsideDisjoint` cases. 35,076 of them are walks that stop partway
  through a lap. The derived reconstruction equals bzip2's output in every case.

**What the family determines.** If `W` lies in `origPtr`'s first-letter section `C₀`, then `π_W`
is a function of `C₀`'s first-return permutation and `r₀`: walk that permutation from `r₀` until
it enters `W`. The first `W`-row reached is the same by nested returns. This was checked for
112,760 sections. Outside `C₀` it is not determined. `abbc` and `abcb` have the same family of
nonempty sections and the same primary row `0`. Their `b`-section is rows 1–2 in both, but
`π_b = 1` and `π_b = 0` respectively. Over `{a, b, c}` up to length 7 there are 1,910 such pairs
outside `C₀` and none inside it. `aabbcc` and `aaccbb` give another example, with
`(π_b, δ_b) = (1, 3)` and `(0, 1)`. In no case is `δ_W` a function of canonical columns, since it
counts bytes. It needs the spelling dictionary.

## 6. The real encoder

The checker parses one-block streams from Python's `bz2.compress`. The parser reads the header,
the Huffman tables, MTF and RUNA/RUNB, and is not a general decoder. It uses every block over
`{a, b}` up to length 14 without a run of four, so that RLE1 is the identity: 13,742 blocks.
In every case, the encoder's column equals the column of sorted rotations and the row named by
`origPtr` equals rotation 0. Walking from it reproduces the block, and 172,364 section transports
from the encoder's own `origPtr` reproduce it too.

In periodic blocks the encoder's choice among the `q` equal rows varies. The (copy index, number
of copies) counts were `(1, 2)` 120, `(0, 2)` 22, `(2, 3)` 18, `(3, 4)` 8, and two each of
`(0, 3)`, `(1, 3)`, `(4, 5)`, `(5, 6)` and `(6, 7)`. The transport is defined from the LF orbit
of whichever copy is named, so it needs no tie rule.

## 7. Scope and open questions

- A bzip2 stream of several blocks is several separate BWTs, not one extended BWT. Nothing here
  merges blocks.
- The sentinel (`$`-terminated) BWT is the case `M = {T$}` with `$` smallest. `T$` is primitive.
- Open: whether a family together with the root column, which fixes the necklace count and
  interleaving, admits a cheaper description than the column itself. Open also: the information
  content of `{π_W}` across sections outside `C₀`. The checker gives the counts of collisions but
  no characterisation.
