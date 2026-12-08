---
title: "The return boundary: where neighbouring BWT rows stop sharing a word"
image: assets/social/blog-2026-12-08-the-return-boundary.png
description: "Each gap between two neighbouring sorted rows splits one unbroken path of contexts, so the return words of every context can be counted off the suffix tree."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# The return boundary: where neighbouring BWT rows stop sharing a word

Each gap between two neighbouring sorted rows splits one unbroken path of contexts, so the return words of every context can be counted off the suffix tree.
{: .post-dek }

8 December 2026 · 10 min read · [Research result](#6-what-does-this-change)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

bzip2 compresses a block by sorting all its rotations into rows and storing the last letter of
each row. [The derived BWT](2026-12-06-the-derived-bwt.md) showed that the rows beginning with
any chosen string, its **context**, form a smaller Burrows–Wheeler transform of their own. Cut
the text just before each occurrence of the context, and the pieces between occurrences, the
**return words**, spell a shorter **derived text**. Its sorted rotations are exactly those rows,
in the same order, and its last column is the **derived column** at that context: for each row,
the number of the return word that ends there. [Derived BWTs compose into a tree of
contexts](2026-12-06-derived-bwts-compose.md) arranged a block's contexts into a tree, and
[Taking a BWT apart](2026-12-08-taking-a-bwt-apart.md) asked what the whole **family** of
derived columns, one per context, remembers about the block.

This post answers a narrower question with an exact formula: what decides a derived column?
It is not the sorted order of the rotations. The texts *aacabab* and *aacacab* sort their
rotations into the same order of starting positions, yet their derived columns at the context
*a* differ. The decision is made, instead, by each pair of **neighbouring rows**, two rows
adjacent in sorted order, and by one number that pair carries:

1. **A pair of neighbouring rows shares a return word exactly when the text they share
   contains the return.** Write $P$ for their longest common prefix, and $H(P)$ for the longest
   prefix of $P$ that occurs again inside $P$, further along. The two rows begin with the same
   return word to a context $W$ exactly when $W$ is no longer than $H(P)$. We call $H(P)$ the
   pair's **return boundary**.
2. **One gap, one path.** The contexts at which the pair separates are those longer than
   $H(P)$ and no longer than $P$: an unbroken path in the tree of contexts. Counting, within a
   context's rows, the gaps whose path passes through it gives each row's word number. The
   derived column then needs only the previous visit to each row.
3. **Every vocabulary in one pass.** Adding one count at $P$ and removing it at $H(P)$, then
   summing up the tree, gives the number of distinct return words at every context at once,
   even when the derived columns together hold quadratically many entries.
4. **Nothing else is needed.** The return boundaries, with the order in which the text visits
   the rows of each single letter, determine every derived column, and the columns determine
   them back.

All of this is proved, for texts that are not a repetition of a shorter text, and checked by
two independently written programs against derived columns computed directly from the text:
more than 1.4 million columns, with no mismatch. Nothing here changes the decoder.
[Section 1](#1-same-order-different-columns) works the opening example, [section
2](#2-what-a-pair-of-rows-can-certify) proves the first finding, [section
3](#3-one-gap-one-path-of-contexts) the second, [section 4](#4-counting-every-vocabulary-at-once)
the third and [section 5](#5-what-the-boundaries-and-the-visiting-orders-hold) the fourth.
[Section 6](#6-what-does-this-change) says what remains open.

## 1. Same order, different columns

Sort the seven rotations of *aacabab*, and then of *aacacab*. In both, the rotations starting at
positions 0, 5, 3, 1, 6, 4 and 2 come out in that order. The first four rows in each begin with
*a*, so the context *a* covers rows 0 to 3 in both texts.

Read each of those rows forward to the next *a*, and record the word passed on the way. In
*aacabab* the four rows give *a*, *ab*, *ab* and *ac*. In *aacacab* they give *a*, *ab*, *ac*
and *ac*. Numbering the words by sorted order, *a* as 0, *ab* as 1 and *ac* as 2, gives the rows the
word numbers 0 1 1 2 and 0 1 2 2. Moving each number to the row where its word ends, the
next visit, gives the derived columns at *a*: **1 1 2 0** and **1 2 2 0**.

<figure class="bf-fig">
<p class="bf-title">The same sorted order, and different return words at the context a</p>
<svg viewBox="0 0 720 300" role="img" aria-label="Two panels. Left, rows 0 to 3 of aacabab: aacabab, abaacab, ababaac, acababa, with forward return words to a of a, ab, ab, ac. Rows 1 and 2 share the prefix aba, which contains a second a, so they share the word ab. Right, rows 0 to 3 of aacacab: aacacab, abaacac, acabaac, acacaba, with words a, ab, ac, ac. Rows 1 and 2 share only the prefix a, so they part before either returns, and their words differ."><text class="bf-t-strong" x="20" y="28">aacabab</text><text class="bf-t-strong" x="380" y="28">aacacab</text><text class="bf-tm" x="26" y="52">row</text><text class="bf-tm" x="60" y="52">rotation</text><text class="bf-tm" x="200" y="52">word to a</text><text class="bf-tm" x="386" y="52">row</text><text class="bf-tm" x="420" y="52">rotation</text><text class="bf-tm" x="560" y="52">word to a</text><text class="bf-ts" x="26" y="80">0</text><text class="bf-ts" x="60" y="80">aacabab</text><text class="bf-ts" x="200" y="80">a</text><rect class="bf-cell-hi" x="54" y="92" width="34" height="50" rx="3"/><text class="bf-ts" x="26" y="110">1</text><text class="bf-ts" x="60" y="110">abaacab</text><text class="bf-ts" x="200" y="110">ab</text><text class="bf-ts" x="26" y="136">2</text><text class="bf-ts" x="60" y="136">ababaac</text><text class="bf-ts" x="200" y="136">ab</text><text class="bf-ts" x="26" y="166">3</text><text class="bf-ts" x="60" y="166">acababa</text><text class="bf-ts" x="200" y="166">ac</text><text class="bf-ts" x="386" y="80">0</text><text class="bf-ts" x="420" y="80">aacacab</text><text class="bf-ts" x="560" y="80">a</text><rect class="bf-cell-hi" x="414" y="92" width="14" height="50" rx="3"/><text class="bf-ts" x="386" y="110">1</text><text class="bf-ts" x="420" y="110">abaacac</text><text class="bf-ts" x="560" y="110">ab</text><text class="bf-ts" x="386" y="136">2</text><text class="bf-ts" x="420" y="136">acabaac</text><text class="bf-ts" x="560" y="136">ac</text><text class="bf-ts" x="386" y="166">3</text><text class="bf-ts" x="420" y="166">acacaba</text><text class="bf-ts" x="560" y="166">ac</text><text class="bf-t" x="20" y="202">rows 1 and 2 share aba: the second a is inside it,</text><text class="bf-t" x="20" y="222">so both have already returned, by the same word</text><text class="bf-t" x="380" y="202">rows 1 and 2 share only a: they part</text><text class="bf-t" x="380" y="222">before either has returned</text><line class="bf-rule" x1="20" y1="244" x2="700" y2="244"/><text class="bf-t-strong" x="20" y="270">derived column at a: 1 1 2 0</text><text class="bf-t-strong" x="380" y="270">derived column at a: 1 2 2 0</text></svg>
<figcaption>Worked by hand and checked by script. The shaded cells are the common prefix of rows 1 and 2. Both texts sort their rotations into the same order of starting positions, 0, 5, 3, 1, 6, 4, 2.</figcaption>
</figure>

The difference sits in rows 1 and 2. In *aacabab* they begin *abaa…* and *abab…*, sharing *aba*.
That shared prefix already contains a second *a*, so both rows have returned to *a* before they
part, by the same word *ab*. In *aacacab* they begin *abaa…* and *acab…*, sharing only *a*.
They part before either has seen a second *a*, so their words differ. The sorted order of
rotations is the same in the two texts. What differs is how far each pair of neighbours agrees.

## 2. What a pair of rows can certify

**The claim.** Take two neighbouring rows, with longest common prefix $P$. For any context $W$
that is a prefix of $P$, so that both rows belong to $W$, the two rows begin with the same return
word to $W$ exactly when $P$ contains a second occurrence of $W$, starting further along than
its first letter. Overlapping occurrences count.

**Why it holds.** Suppose both rows begin with the same return word $r$. Then both begin with
$r$ followed by $W$, and that second copy of $W$ lies wholly inside the text they share, $P$.
Conversely, suppose $P$ contains a second occurrence of $W$, and take the earliest one. The two
rows agree letter for letter up to the end of it, so they reach $W$ again at the same offset,
having read the same word on the way.

**The return boundary.** Now ask which prefixes of $P$ occur again inside $P$. If a prefix does,
every shorter prefix does too, at the same place. So those prefixes run from the empty string up
to a longest one, which we call $H(P)$:

$$
\text{the rows share a return word at } W
\quad\Longleftrightarrow\quad
W \text{ is a prefix of } H(P).
$$

For the pair in *aacabab*, $P$ is *aba*, and *a* occurs again at its third letter, but *ab*
does not occur again, so $H(P)$ is *a*. The pair agrees at the context *a* and nowhere deeper.
In *aacacab*, $P$ is *a* and $H(P)$ is empty: the pair agrees at no context at all.

One more fact makes $H(P)$ usable. It is not just any string: it is itself a branching context
of the block, a node of its tree of contexts, or the empty root. Every proper suffix of $P$ can be
followed by two different letters, because $P$ can, and so each is a branching context. $H(P)$
is the longest prefix that $P$ shares with any of them, which places it at a node of the tree.

## 3. One gap, one path of contexts

The claim in section 2 looks at one pair of rows at a time. Turning it around shows what one
pair does to every context at once. Take the **gap** between two neighbouring rows. The contexts
containing both rows are the prefixes of $P$. The gap separates two different return words at
exactly those contexts longer than $H(P)$:

$$
\text{the gap separates two words at } W
\quad\Longleftrightarrow\quad
|H(P)| < |W| \le |P|.
$$

That is a single path in the tree of contexts, from just below $H(P)$ down to $P$. The earlier
posts' example, the cyclic text *bananabandana*, shows the path at work. Its six rows beginning
with *a* have five gaps between them, and the figure draws each gap's path as a bar over the
lengths of the contexts it separates.

<figure class="bf-fig">
<p class="bf-title">Each gap between neighbouring rows separates one path of contexts</p>
<svg viewBox="0 0 720 360" role="img" aria-label="Left, the six rows of bananabandana that begin with a: abananabandan, abandanabanan, anabananaband, anabandanaban, ananabandanab, andanabananab, with their five gaps. For each gap the common prefix P and return boundary H are listed: aban and a; a and empty; anaban and an; ana and a; an and empty. Right, a context-length axis from 1 to 6 with one bar per gap from the length of H plus one to the length of P. A horizontal line at length 1, the context a, crosses the bars of gaps 2 and 5, giving three words. A line at length 2, the context an, crosses gaps 4 and 5 among the gaps inside an, giving three words."><text class="bf-tm" x="20" y="30">row</text><text class="bf-tm" x="52" y="30">rotation</text><text class="bf-tm" x="186" y="30">gap: P / H(P)</text><text class="bf-ts" x="20" y="58">0</text><text class="bf-ts" x="52" y="58">abananabandan</text><text class="bf-ts" x="20" y="108">1</text><text class="bf-ts" x="52" y="108">abandanabanan</text><text class="bf-ts" x="20" y="158">2</text><text class="bf-ts" x="52" y="158">anabananaband</text><text class="bf-ts" x="20" y="208">3</text><text class="bf-ts" x="52" y="208">anabandanaban</text><text class="bf-ts" x="20" y="258">4</text><text class="bf-ts" x="52" y="258">ananabandanab</text><text class="bf-ts" x="20" y="308">5</text><text class="bf-ts" x="52" y="308">andanabananab</text><text class="bf-t" x="186" y="84">g1: aban / a</text><text class="bf-t" x="186" y="134">g2: a / —</text><text class="bf-t" x="186" y="184">g3: anaban / an</text><text class="bf-t" x="186" y="234">g4: ana / a</text><text class="bf-t" x="186" y="284">g5: an / —</text><line class="bf-rule" x1="330" y1="40" x2="330" y2="320"/><text class="bf-tm" x="360" y="30">context length</text><text class="bf-ts" x="404" y="338" text-anchor="middle">1</text><text class="bf-ts" x="454" y="338" text-anchor="middle">2</text><text class="bf-ts" x="504" y="338" text-anchor="middle">3</text><text class="bf-ts" x="554" y="338" text-anchor="middle">4</text><text class="bf-ts" x="604" y="338" text-anchor="middle">5</text><text class="bf-ts" x="654" y="338" text-anchor="middle">6</text><rect class="bf-card" x="430" y="72" width="148" height="16" rx="3"/><rect class="bf-card-hi" x="380" y="122" width="48" height="16" rx="3"/><rect class="bf-card" x="480" y="172" width="198" height="16" rx="3"/><rect class="bf-card-hi" x="430" y="222" width="98" height="16" rx="3"/><rect class="bf-card-hi" x="380" y="272" width="98" height="16" rx="3"/><line class="bf-cut" x1="404" y1="46" x2="404" y2="318"/><line class="bf-cut" x1="454" y1="146" x2="454" y2="318"/><text class="bf-ttiny" x="404" y="356" text-anchor="middle">a: 2 cuts</text><text class="bf-ttiny" x="474" y="356" text-anchor="middle">an: 2 cuts</text></svg>
<figcaption>Computed from the text and checked by script. Each bar covers the context lengths a gap separates, from one more than the length of its return boundary to the length of its common prefix. The dashed line at length 1 is the context a, which covers all six rows; the line at length 2 is an, which covers rows 2 to 5 and so meets only gaps 3, 4 and 5. Highlighted bars are those the lines cross.</figcaption>
</figure>

Read the figure column by column. At the context *a*, the line crosses gaps 2 and 5, so the six
rows fall into three runs of equal return words. Rows 0 and 1 begin with *ab*, rows 2 to 4 with
*an*, and row 5 with *and*. At the context *an*, which covers rows 2 to 5, the line crosses gaps
4 and 5 but not gap 3, whose return boundary is *an* itself. Rows 2 and 3 share the word *anab*,
row 4 begins *an*, and row 5 *and*. At *ana*, covering rows 2 to 4, gaps 3 and 4 both separate,
and the three rows begin three different words. Every one of these readings matches the words
spelled out from the text.

**From word numbers to the derived column.** Rows that begin with the same return word sit next
to each other, in the order of their words, because the rows are sorted. So counting the
separating gaps above a row gives the number of the word that starts there. Call this $F_W(j)$
for row $j$ of context $W$:

$$
F_W(j) = \#\{\text{gaps above row } j \text{ inside } W \text{ that separate at } W\}.
$$

The derived column records at each row the word that *ends* there, which began at the previous
visit to $W$. If $\rho_W(j)$ is the row of that previous visit, then

$$
L_W(j) = F_W\bigl(\rho_W(j)\bigr).
$$

In *aacabab*, the gaps inside *a* that separate are the first and the third, so $F_a$ is 0 1 1 2
on rows 0 to 3. The text visits those rows in the cyclic order 0, 3, 2, 1. Each row's previous
visit is therefore the row below it, and row 3's is row 0. Reading $F_a$ at those rows gives 1 1 2 0, the
derived column of section 1.

One entry of one derived column therefore needs a count of gaps and the previous visit. No other
derived column enters the formula, not even the parent context's.

## 4. Counting every vocabulary at once

A context's **vocabulary** is the number of distinct return words it has, the size of its derived
alphabet. It is one more than the number of gaps that separate at it. Because each gap separates
an unbroken path of contexts, the counts for every context at once take one pass over the tree.

Each branching context $P$ owns some gaps: the ones between neighbouring rows whose common prefix
is exactly $P$. If $P$ has $d$ children in the tree, it owns $d - 1$ of them. All of them separate
the same path, the contexts below $H(P)$ down to $P$. So add $d - 1$ at $P$ and subtract it at
$H(P)$. Summing these marks from the leaves of the tree upwards, the total at each context $W$ is
the number of gaps whose path passes through it, and the vocabulary is that total plus one.

The pass is linear in the size of the tree, even where the derived columns are not. For the text
made of $n - 1$ copies of *a* followed by one *b*, the contexts *a*, *aa*, *aaa* and so on cover
$n - 1$, $n - 2$, $n - 3$ rows, so writing out their derived columns takes a number of entries
that grows with the square of $n$. Their vocabularies take one pass.

<aside class="il-gloss" markdown>

**Counting the return words of a single context** from the branches of a trie of its returns is
the classical method of [Balková, Pelantová and Steiner](https://arxiv.org/abs/math/0608603),
written for infinite words with a fixed number of return words per factor. The step here turns
it around: fix one branch and ask which contexts it counts for. The answer, a path, is what lets
every context be counted together.

</aside>

The return boundaries themselves can be found without the letters of the text. Keep the ordered
tree of contexts and its **suffix links**, the pointers from each context to the context with its
first letter removed. The proper suffixes of $P$ are then its ancestors along suffix links, and a
walk over that structure with an ordered set of active contexts finds each $H(P)$ from two
neighbours in the set. That gives all the boundaries in time proportional to $n \log n$ for a
text of length $n$. This algorithm is argued in the original note but, unlike the formulas
above, has not yet been checked by an implementation.

## 5. What the boundaries and the visiting orders hold

Section 3 builds every derived column from two ingredients besides the tree of contexts: the
return boundary of each gap, and the previous visit to each row. The previous visits within any
context come from the order in which the text visits the rows of its first letter, keeping only
the rows of the context. So the inputs are exactly the return boundary of every gap, together
with the cyclic order in which the text visits the rows beginning with each single letter.

The converse also holds. A derived column at a single letter gives back that letter's visiting
order, in the way any BWT gives back its own walk. And the return boundary of a gap can be read
from the derived columns of the contexts that contain it: it is the deepest one at which the two
rows still begin the same word. So the family of derived columns and the pair of ingredients
determine one another.

This places the return boundaries in the layers of information described in [Taking a BWT
apart](2026-12-08-taking-a-bwt-apart.md#3-what-a-column-adds-to-a-jump-order). There, the visiting
orders formed the bottom layer, and a derived column added to them the knowledge of which visits
are separated by the same word. The return boundaries are precisely that addition, stated gap by
gap.

The same view explains what the family drops. Nothing in either ingredient says how the visits to
one letter interleave with the visits to another around the whole text. The [doubled-letter
family](2026-12-08-taking-a-bwt-apart.md#5-three-letters-different-texts-one-family) makes this
concrete: arrange $k$ letters, each written twice, in any cyclic order, and all $(k-1)!$
arrangements have the same family. The independent check confirmed this for $k$ from 2 to 7, up
to 720 arrangements sharing one family. At the other extreme, the actual spelling of every
return word at **one** context recovers the whole text: following that context's visits once
around the cycle and writing out each word on the way spells the block, up to rotation.

## 6. What does this change?

Nothing in the decoder. The result is a description of what derived columns are made of, and it
is complete in its scope. Two programs check it. The original note's own script compared the gap
formula with directly derived columns on 70,256 columns across every small text in its
exhaustive suites and on 24,629 columns from 200 seeded larger texts, and also recovered the
boundaries from the columns and checked each vocabulary count. A second program, written
separately and sharing no code with it, compared every column of every binary and ternary text up
to length 10 that is not a repetition of a shorter one.

| Check | Texts | Derived columns | Mismatches |
|---|---:|---:|---:|
| Original script, exhaustive suites | 5,186 | 70,256 | 0 |
| Original script, seeded larger texts | 200 | 24,629 | 0 |
| Independent script, binary and ternary, length up to 10 | 90,122 | 1,357,318 | 0 |

The results hold for **primitive** texts, those that are not a repetition of a shorter text, as
does every result in this line of work. The algorithm for finding all return boundaries in
$n \log n$ time is argued but untested.

The open direction is about cost. The return boundaries need the shape of the suffix tree and its
suffix links, not the text. The array of longest common prefixes between neighbouring rows, from
which such a tree can be built, can already be computed directly from a BWT without inverting it,
by the method of [Beller, Gog, Ohlebusch and
Schnattinger](https://doi.org/10.1016/j.jda.2012.07.007). If the return boundaries can be read off
in the same way, then every derived column becomes computable from the decoder's own input, apart
from the visiting order at each single letter. Whether that is possible, and at what cost, is not
yet known. It would sharpen the question this line of work keeps returning to: how much of the
inverse walk a decoder can learn about before it takes it.

---

**Sources:**

- [The return-boundary theorem, its proof and the vocabulary count](https://github.com/lmmx/mibz2/blob/e695381da2d757acccdd784be12e5d9ce2953728/docs/journal/2026-12-05-algebra-of-computational-structures/return-boundaries-and-the-implicit-context-family.md),
  with [its original checker](https://github.com/lmmx/mibz2/blob/e695381da2d757acccdd784be12e5d9ce2953728/docs/journal/2026-12-05-algebra-of-computational-structures/return_boundary_checks.py).
- [The independent check and the doubled-letter proposition](https://github.com/lmmx/mibz2/blob/e695381da2d757acccdd784be12e5d9ce2953728/docs/journal/2026-12-05-algebra-of-computational-structures/return-boundary-independent-check.md),
  with [its checker](https://github.com/lmmx/mibz2/blob/e695381da2d757acccdd784be12e5d9ce2953728/docs/journal/2026-12-05-algebra-of-computational-structures/return_boundary_independent_check.py).
- [The reviews of the theorem](https://github.com/lmmx/mibz2/blob/e695381da2d757acccdd784be12e5d9ce2953728/docs/journal/2026-12-05-algebra-of-computational-structures/return-boundary-theorem-reviews.md),
  including the simplification of the separation test and the scope of what it establishes.
- [The derived-BWT lemma](https://github.com/lmmx/mibz2/blob/19a2007059edc6b40785ebaea87ba7b127c46aee/docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md)
  on which the column formula rests.
- L. Balková, E. Pelantová and W. Steiner, [Sequences with constant number of return words](https://arxiv.org/abs/math/0608603),
  *Monatshefte für Mathematik* 155 (2008).
- T. Beller, S. Gog, E. Ohlebusch and T. Schnattinger, [Computing the longest common prefix array based on the Burrows–Wheeler transform](https://doi.org/10.1016/j.jda.2012.07.007),
  *Journal of Discrete Algorithms* 18 (2013).
