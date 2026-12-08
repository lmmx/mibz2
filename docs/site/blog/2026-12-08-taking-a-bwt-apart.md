---
title: "Taking a BWT apart is reversible on two letters and lossy on three"
image: assets/social/blog-2026-12-08-taking-a-bwt-apart.png
description: "One-letter derived columns rebuild every deeper column and even the block itself on two letters, but distinct three-letter texts can share them all."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Taking a BWT apart is reversible on two letters and lossy on three

One-letter derived columns rebuild every deeper column and even the block itself on two letters, but distinct three-letter texts can share them all.
{: .post-dek }

8 December 2026 · 12 min read · [Research result](#6-what-does-this-change)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

bzip2 compresses a block by sorting all its rotations into rows and storing the last letter of
each row, the **last column**. [The derived BWT](2026-12-06-the-derived-bwt.md) showed that the
rows beginning with any chosen string, its **context**, form a smaller Burrows–Wheeler
transform of their own. Cut the text before each occurrence of the string, and the pieces
between occurrences, the **return words**, spell a shorter **derived text**. Its sorted
rotations are exactly those rows, in the same order. Its last column is the **derived
column** at that context. [Derived BWTs compose into a tree of
contexts](2026-12-06-derived-bwts-compose.md) then showed that the contexts of one block nest
into a tree, and that each derived column can be built from its parent's.

Taking a block apart this way replaces one column with a whole family of smaller ones, one per
context. This post asks what that family forgets about the block. The question matters for
mibz2 because a decoder that works on derived columns must know which information it can drop
and which it must keep elsewhere. The answer has four parts, each proved and each checked by
machine on every small case:

1. **The one-letter columns decide everything deeper.** Given the derived columns at the
   single letters, and the shape of the tree (which rows each longer context covers), every
   deeper derived column follows. No information about the block lives only in the deeper
   columns.
2. **A column remembers more than the order of its jumps.** Two texts can visit the rows of
   each letter in exactly the same order and still have different one-letter columns, because a
   column also records which jumps spell the same word.
3. **On two letters the family is faithful.** The two one-letter columns determine the
   original block, including blocks that repeat a shorter text.
4. **On three letters it is not.** The texts *aabbcc* and *aaccbb* have different last
   columns and identical families. With more letters the loss grows faster than factorially:
   with each of $k$ letters used twice, $(k-1)!$ distinct texts share one family, and on three
   letters fourteen of them do.

Nothing here changes the decoder. [Section 1](#1-what-the-family-records) works the family out
on the six-letter example, [section 2](#2-the-one-letter-columns-decide-the-rest) proves the
first finding, [section 3](#3-what-a-column-adds-to-a-jump-order) the second, and
[sections 4](#4-two-letters-the-block-comes-back) and
[5](#5-three-letters-different-texts-one-family) the binary and ternary cases.
[Section 6](#6-what-does-this-change) says what remains open.

## 1. What the family records

Take the six-letter cyclic text *aabbcc*. Its six rotations, sorted, are *aabbcc*, *abbcca*,
*bbccaa*, *bccaab*, *caabbc* and *ccaabb*, rows 0 to 5. The rows beginning with *a* are rows 0
and 1, so the context *a* has two occurrences. Cutting before each gives two return words, *a*
and *abbcc*.

The derived column names return words by number rather than by spelling. As in the earlier
posts, the words are ordered by comparing each one followed by the context: *a·a* sorts before
*abbcc·a*, so *a* is word 0 and *abbcc* is word 1. Each row's derived letter is the word that
ends there, the stretch of text read since the previous occurrence. Row 0 is reached after
reading *abbcc*, and row 1 after reading *a*, so the derived column at *a* is **1 0**. The
contexts *b* and *c* give **1 0** by the same reasoning. Every two-letter string in *aabbcc*
occurs once, so every deeper context is a single row, with the one-letter column **0**.

That is the whole **family**: for every context, the set of rows it covers and its derived
column, written with word numbers. Neither the rows' texts nor the words' spellings are kept.
That is deliberate, because the family is meant to be the information a derived-column decoder
works with, and the letters a word spells are stored separately, in a dictionary.

Now do the same for *aaccbb*, in which the *b*'s and *c*'s swap places. Its sorted rotations
are *aaccbb*, *accbba*, *baaccb*, *bbaacc*, *cbbaac* and *ccbbaa*. Each letter again covers two
adjacent rows, each two-letter string again occurs once, and each one-letter column is again
**1 0**. The two families are identical, yet the blocks differ: their last columns are
*caabcb* and *babcca*.

<figure class="bf-fig">
<p class="bf-title">aabbcc and aaccbb: different blocks, the same family of derived columns</p>
<svg viewBox="0 0 720 330" role="img" aria-label="Two panels. Left, the six sorted rotations of aabbcc with last letters c, a, a, b, c, b. Right, the six sorted rotations of aaccbb with last letters b, a, b, c, c, a. In both, the letters a, b and c each cover two adjacent rows, and each one-letter derived column reads 1 0. Every deeper context is a single row. The families agree; the last columns differ."><text class="bf-t-strong" x="20" y="28">aabbcc</text><text class="bf-t-strong" x="380" y="28">aaccbb</text><text class="bf-tm" x="26" y="50">row</text><text class="bf-tm" x="56" y="50">rotation</text><text class="bf-tm" x="156" y="50">last</text><text class="bf-tm" x="386" y="50">row</text><text class="bf-tm" x="416" y="50">rotation</text><text class="bf-tm" x="516" y="50">last</text><rect class="bf-cell-hi" x="16" y="58" width="200" height="56" rx="4"/><rect class="bf-card" x="16" y="118" width="200" height="56" rx="4"/><rect class="bf-cell-hi" x="16" y="178" width="200" height="56" rx="4"/><text class="bf-ts" x="26" y="80">0</text><text class="bf-ts" x="56" y="80">aabbcc</text><text class="bf-ts" x="156" y="80">c</text><text class="bf-ts" x="26" y="104">1</text><text class="bf-ts" x="56" y="104">abbcca</text><text class="bf-ts" x="156" y="104">a</text><text class="bf-ts" x="26" y="140">2</text><text class="bf-ts" x="56" y="140">bbccaa</text><text class="bf-ts" x="156" y="140">a</text><text class="bf-ts" x="26" y="164">3</text><text class="bf-ts" x="56" y="164">bccaab</text><text class="bf-ts" x="156" y="164">b</text><text class="bf-ts" x="26" y="200">4</text><text class="bf-ts" x="56" y="200">caabbc</text><text class="bf-ts" x="156" y="200">c</text><text class="bf-ts" x="26" y="224">5</text><text class="bf-ts" x="56" y="224">ccaabb</text><text class="bf-ts" x="156" y="224">b</text><text class="bf-t" x="228" y="92">a: column 1 0</text><text class="bf-t" x="228" y="152">b: column 1 0</text><text class="bf-t" x="228" y="212">c: column 1 0</text><rect class="bf-cell-hi" x="376" y="58" width="200" height="56" rx="4"/><rect class="bf-card" x="376" y="118" width="200" height="56" rx="4"/><rect class="bf-cell-hi" x="376" y="178" width="200" height="56" rx="4"/><text class="bf-ts" x="386" y="80">0</text><text class="bf-ts" x="416" y="80">aaccbb</text><text class="bf-ts" x="516" y="80">b</text><text class="bf-ts" x="386" y="104">1</text><text class="bf-ts" x="416" y="104">accbba</text><text class="bf-ts" x="516" y="104">a</text><text class="bf-ts" x="386" y="140">2</text><text class="bf-ts" x="416" y="140">baaccb</text><text class="bf-ts" x="516" y="140">b</text><text class="bf-ts" x="386" y="164">3</text><text class="bf-ts" x="416" y="164">bbaacc</text><text class="bf-ts" x="516" y="164">c</text><text class="bf-ts" x="386" y="200">4</text><text class="bf-ts" x="416" y="200">cbbaac</text><text class="bf-ts" x="516" y="200">c</text><text class="bf-ts" x="386" y="224">5</text><text class="bf-ts" x="416" y="224">ccbbaa</text><text class="bf-ts" x="516" y="224">a</text><text class="bf-t" x="588" y="92">a: column 1 0</text><text class="bf-t" x="588" y="152">b: column 1 0</text><text class="bf-t" x="588" y="212">c: column 1 0</text><line class="bf-rule" x1="20" y1="252" x2="700" y2="252"/><text class="bf-t" x="20" y="278">Deeper contexts: every two-letter string occurs once, so each is a single row, column 0.</text><text class="bf-t-strong" x="20" y="306">Last columns: caabcb against babcca. Same family, different blocks.</text></svg>
<figcaption>Worked by hand and checked by script. The family records, for each context, which rows it covers and its derived column with words numbered by their order; it keeps no spellings. In aabbcc the long word at a is abbcc, in aaccbb it is accbb, and both are simply word 1.</figcaption>
</figure>

The figure already shows where the information goes. At the context *a*, the long return word
passes through the other two letters, *b* before *c* in one text and *c* before *b* in the
other. The column at *a* records only that there are two different words and which one comes
first in sorted order. The order in which the excursion meets the other letters is exactly what
it does not record. Sections 4 and 5 show when that loss matters. First, the opposite question:
what in the family is redundant?

## 2. The one-letter columns decide the rest

**The claim.** Fix a block, and suppose we know its derived columns at the single letters and
the shape of its tree: for each longer context, the range of rows it covers, but not its column.
Then every deeper column is determined. This is proved, and it has been checked by an
independent implementation. Over every primitive text using all of three letters up to length
10, and all of four letters up to length 8, it rebuilt 200,153 derived columns from the
one-letter columns and the tree, with no mismatch against columns computed from the text.

**Why it holds.** Take a longer context $W$ beginning with the letter $c$. Every occurrence of
$W$ is also an occurrence of $c$, so a return word of $W$, the text between two successive
occurrences of $W$, is a run of consecutive return words of $c$. The figure shows this on the
earlier posts' example, *bananabandana*, with $c = a$ and $W = an$.

<figure class="bf-fig">
<p class="bf-title">A return word of “an” is a sequence of return words of “a”</p>
<svg viewBox="0 0 720 250" role="img" aria-label="The cyclic text bananabandana drawn as a strip of thirteen letters. Below it, cuts before every a split it into the a-words an, an, ab, and, an, ab, numbered 1, 1, 0, 2, 1, 0 by their sorted order. Above it, cuts before every an split it into the an-words an, anab, and, anab. Each an-word is a run of consecutive a-words: an is (1), anab is (1, 0), and is (2). Equal sequences mean equal words."><text class="bf-tm" x="20" y="34">cuts before “an”</text><g><rect class="bf-card-hi" x="72" y="44" width="38" height="26" rx="3"/><text class="bf-ts" x="91" y="62" text-anchor="middle">…b</text><rect class="bf-card-hi" x="112" y="44" width="78" height="26" rx="3"/><text class="bf-ts" x="151" y="62" text-anchor="middle">an</text><rect class="bf-card-hi" x="192" y="44" width="158" height="26" rx="3"/><text class="bf-ts" x="271" y="62" text-anchor="middle">anab</text><rect class="bf-card-hi" x="352" y="44" width="118" height="26" rx="3"/><text class="bf-ts" x="411" y="62" text-anchor="middle">and</text><rect class="bf-card-hi" x="472" y="44" width="120" height="26" rx="3"/><text class="bf-ts" x="532" y="62" text-anchor="middle">ana…</text></g><g><text class="bf-t" x="92" y="104" text-anchor="middle">b</text><text class="bf-t" x="132" y="104" text-anchor="middle">a</text><text class="bf-t" x="172" y="104" text-anchor="middle">n</text><text class="bf-t" x="212" y="104" text-anchor="middle">a</text><text class="bf-t" x="252" y="104" text-anchor="middle">n</text><text class="bf-t" x="292" y="104" text-anchor="middle">a</text><text class="bf-t" x="332" y="104" text-anchor="middle">b</text><text class="bf-t" x="372" y="104" text-anchor="middle">a</text><text class="bf-t" x="412" y="104" text-anchor="middle">n</text><text class="bf-t" x="452" y="104" text-anchor="middle">d</text><text class="bf-t" x="492" y="104" text-anchor="middle">a</text><text class="bf-t" x="532" y="104" text-anchor="middle">n</text><text class="bf-t" x="572" y="104" text-anchor="middle">a</text></g><text class="bf-tm" x="20" y="104">text</text><text class="bf-tm" x="20" y="146">cuts before “a”</text><g><rect class="bf-card" x="112" y="124" width="78" height="26" rx="3"/><text class="bf-ts" x="151" y="142" text-anchor="middle">an</text><rect class="bf-card" x="192" y="124" width="78" height="26" rx="3"/><text class="bf-ts" x="231" y="142" text-anchor="middle">an</text><rect class="bf-card" x="272" y="124" width="78" height="26" rx="3"/><text class="bf-ts" x="311" y="142" text-anchor="middle">ab</text><rect class="bf-card" x="352" y="124" width="118" height="26" rx="3"/><text class="bf-ts" x="411" y="142" text-anchor="middle">and</text><rect class="bf-card" x="472" y="124" width="78" height="26" rx="3"/><text class="bf-ts" x="511" y="142" text-anchor="middle">an</text><rect class="bf-card" x="552" y="124" width="40" height="26" rx="3"/><text class="bf-ts" x="572" y="142" text-anchor="middle">a…</text></g><g><text class="bf-t-strong" x="151" y="172" text-anchor="middle">1</text><text class="bf-t-strong" x="231" y="172" text-anchor="middle">1</text><text class="bf-t-strong" x="311" y="172" text-anchor="middle">0</text><text class="bf-t-strong" x="411" y="172" text-anchor="middle">2</text><text class="bf-t-strong" x="511" y="172" text-anchor="middle">1</text><text class="bf-t-strong" x="572" y="172" text-anchor="middle">0</text></g><text class="bf-tm" x="20" y="172">a-word number</text><line class="bf-rule" x1="20" y1="190" x2="700" y2="190"/><text class="bf-t" x="20" y="214">an = (1)   ·   anab = (1, 0)   ·   and = (2)</text><text class="bf-t" x="20" y="238">Two an-words are equal exactly when their sequences of a-word numbers are equal.</text></svg>
<figcaption>Conceptual example, checked by script. The a-words are numbered by their sorted order: ab (0), an (1), and (2). The last a-word, ab, wraps from the end of the text to its first letter, and so does the last an-word, anab.</figcaption>
</figure>

Two facts turn this picture into a reconstruction.

**Equal words have equal sequences, and only they do.** Every return word of $a$ begins with
$a$ and contains no other $a$, so a string made of such words can be split back into them in
only one way. Two return words of $W$ are therefore the same word exactly when their sequences
of $a$-word numbers are the same. Those numbers are known from the column at $a$: sorting the
column lists, row by row, the number of the word that begins there. So the column at $a$ tells us
which rows of $W$ begin the same return word, without spelling any of them.

**Equal words sit together, in order.** The derived-BWT theorem says that $W$'s rows are the
sorted rotations of its derived text, so the rows that begin with the same return word are
adjacent, and the groups appear in the order of the words. Numbering the groups from the top
of $W$'s range of rows gives each row the number of the word that begins there.

What remains is to move each number to the row where its word ends, which is where the derived
column records it. The column at $a$ also determines the jumps between its rows, as any BWT's
last column determines its inverse walk. Following those jumps from a row of $W$ until the
walk next reaches a row of $W$ gives the next occurrence. So each row of $W$ receives the number
of the word read since the previous visit, and that is $W$'s derived column. The tree supplies
the one thing this cannot: which rows belong to $W$.

<aside class="il-gloss" markdown>

**The [return-boundary links](2026-12-08-the-return-boundary.md)** were the earlier description of the deeper columns: a formula
that reads, from where adjacent rows stop agreeing, which contexts each pair of neighbouring
rows separates. It looked like a third source of information beside the one-letter columns
and the tree. The reconstruction shows it is a consequence of them, a point first suggested by
class counts in which adding the links never split a group of texts that the columns and the
tree had already joined.

</aside>

The proof says nothing about cost. It walks every excursion, which is as much work as reading
the block, so it establishes what the family contains, not a fast way to build it.

## 3. What a column adds to a jump order

The derived column at a letter determines the walk among that letter's rows: the order in which
the text visits them. One might expect the converse, that the visiting order is all the column
holds. It is not. Compare *aacbac* and *abacac*. In both, the rows beginning with *a* are three
adjacent rows, and the text visits them in the same cyclic order: top, bottom, middle, top. The
*b* and *c* rows are visited in matching orders too. The derived columns at *a* differ: **1 2 0**
for *aacbac* and **1 1 0** for *abacac*.

The difference is in the words. Cutting *aacbac* before each *a* gives three different return
words, *a*, *acb* and *ac*. Cutting *abacac* gives *ab* and then *ac* twice. A column records
which visits are separated by the same word, and the visiting order alone cannot say so. The
column is therefore a strictly richer summary than the order of the jumps, and these two texts
are a minimal witness.

The family's information thus comes in layers, each strictly finer than the next, with a pair
of texts that separates every adjacent pair of layers.

<figure class="bf-fig">
<p class="bf-title">Four layers of information, and the texts that tell each pair apart</p>
<svg viewBox="0 0 720 330" role="img" aria-label="A vertical stack of four layers. At the top, the block's last column. Below it, the whole family of derived columns, which is equivalent to the one-letter columns with the tree. Below that, the one-letter columns alone. At the bottom, the visiting orders at each letter. Between layers, a pair of texts that agree on the lower layer and differ on the upper: aabbcc and aaccbb between the block and the family, aababc and aabbac between the family and the one-letter columns, aacbac and abacac between the columns and the visiting orders."><rect class="bf-card-hi" x="20" y="16" width="330" height="44" rx="5"/><text class="bf-t-strong" x="36" y="43">The block (its last column)</text><rect class="bf-card" x="20" y="96" width="330" height="58" rx="5"/><text class="bf-t-strong" x="36" y="120">The whole family of derived columns</text><text class="bf-ts" x="36" y="142">= one-letter columns + the tree (section 2)</text><rect class="bf-card" x="20" y="190" width="330" height="44" rx="5"/><text class="bf-t-strong" x="36" y="217">The one-letter derived columns</text><rect class="bf-card" x="20" y="270" width="330" height="44" rx="5"/><text class="bf-t-strong" x="36" y="297">The visiting order at each letter</text><line class="bf-arrow" x1="185" y1="60" x2="185" y2="94"/><line class="bf-arrow" x1="185" y1="154" x2="185" y2="188"/><line class="bf-arrow" x1="185" y1="234" x2="185" y2="268"/><text class="bf-ts" x="200" y="82">forget the spellings</text><text class="bf-ts" x="200" y="176">forget the tree</text><text class="bf-ts" x="200" y="256">forget word equality</text><text class="bf-t" x="380" y="72">aabbcc / aaccbb (section 5)</text><text class="bf-ttiny" x="380" y="88">nothing is lost on two letters (section 4)</text><text class="bf-t" x="380" y="170">aababc / aabbac</text><text class="bf-ttiny" x="380" y="186">“ab” covers two rows in one, one row in the other</text><text class="bf-t" x="380" y="250">aacbac / abacac</text><text class="bf-ttiny" x="380" y="266">columns 1 2 0 and 1 1 0 at a</text></svg>
<figcaption>Conceptual summary of proved results, with each separating pair checked by script. Each pair of texts agrees on the layer below it and differs on the layer above. The arrows point from more information to less.</figcaption>
</figure>

The middle step is worth one example. *aababc* and *aabbac* have the same three one-letter
columns, but in *aababc* the string *ab* occurs twice, so two of the three *a* rows continue
alike and form a context of their own, while in *aabbac* each *a* row continues differently.
Their trees differ, and so do their families.

The counts show how much the tree adds. There are 89 primitive texts of length 6 that use all
three letters. Their one-letter columns sort them into 36 groups, and the columns with the tree
sort them into 48. Adding any deeper column changes nothing, as section 2 predicts. The table
gives the counts up to length 10.

| Length | Texts | Groups by one-letter columns | Groups by columns and tree, or whole family |
|---:|---:|---:|---:|
| 6 | 89 | 36 | 48 |
| 7 | 258 | 109 | 155 |
| 8 | 720 | 352 | 517 |
| 9 | 2,016 | 1,034 | 1,620 |
| 10 | 5,583 | 3,115 | 4,813 |

## 4. Two letters: the block comes back

On a two-letter alphabet the top step of the figure loses nothing. The derived columns at *a*
and at *b* determine the block's last column. The statement holds for every block, including
one that repeats a shorter text, such as *abbabb*, where bzip2's sorted rows come in equal
groups and the decoder's walk falls into several cycles.

It follows from two results developed separately. The [extended-BWT
theorem](2026-12-06-derived-bwts-compose.md#4-blocks-that-repeat-themselves) of the previous
post says that a repeating block's column is the transform of several copies of its root, so
derived columns behave on such blocks exactly as on ordinary ones. A theorem from our companion
project on the [algebra of words](https://github.com/spin-arb/word-algebra) concerns the visiting
orders themselves. On two letters, the pair of visiting orders, at *a* and at *b*, fixes the
walk among all the rows, and so the column. There is exactly one exception, when both orders are
trivial. For a single text or a repeating block, the number of cycles of the walk then settles
it, and either order reveals that number.

The intuition is that on two letters each return word to *a* is an *a* followed by a run of
*b*'s. The column at *a* therefore ranks the runs of *b*'s between consecutive *a*'s by length,
and the column at *b* does the same for the runs of *a*'s. The theorem shows that these two orders
and their visiting orders can be interleaved in only one way. An exhaustive check of all 745
primitive binary texts up to length 12 found no two with the same pair of one-letter columns,
and a later check covered repeating blocks and other multi-cycle cases.

## 5. Three letters: different texts, one family

With a third letter, interleaving is no longer forced. Section 1's pair generalises at once.
Take $k$ letters, write each twice in a row, and arrange the doubled letters in any cyclic
order. On three letters that gives *aabbcc* and *aaccbb*; on four it gives six texts, from
*aabbccdd* to *aaddccbb*. Each letter covers two rows whose return words differ, so each one-letter
column is **1 0**. Every two-letter string occurs once, so every deeper context is a single row.
The family is the same for all $(k-1)!$ arrangements, which is 2 on three letters, 6 on four and
5,040 on eight. This construction and its proof were checked exhaustively up to seven letters.

The doubled letters are only the simplest case. The companion project has since classified the
texts in which every letter occurs once or twice. For each choice of which letters occur once
and which twice, all such texts fall into a single family. With every letter used exactly twice, that family holds

$$\frac{(2k-1)!}{2^k} - \frac{(k-1)!}{2}$$

distinct texts: 14 on three letters and 312 on four. The 14 three-letter texts of length 6 that
share the family of *aabbcc* are the largest such group at that length. At lengths 7 and 8 the
largest groups have seven and six members, and at length 8 the 720 primitive texts form 517
families.

The family thus forgets the cross-letter routing of the excursions: which other letters a
return word passes through, and in what order. Section 1 showed this happening. On two letters
there is only one other letter to pass through, so nothing is lost. On three, the order of
visits to the other two letters is free wherever the counts and orders of words do not pin it
down.

The same theme appears one layer down, in how visiting orders assemble into a text. The
companion project has found that, on two letters, a visiting order at *a* that some text
produces and a visiting order at *b* that another text produces need not come from any one
text; the smallest such pair occurs with three of each letter. On three letters, three visiting
orders can be compatible pair by pair and still fit no single text, the shortest such triple
having eleven letters. Taking a block apart is easy; putting the pieces back together is where
the constraints live.

## 6. What does this change?

The argument is a chain. The family of derived columns is generated by its smallest members,
the one-letter columns, once the tree says where each deeper context sits, so nothing about the
block is stored only in the deeper columns. Those columns hold more than the visiting order at
each letter, because they also record which visits are separated by the same word. On two
letters they hold everything: the block comes back. On three or more they lose the order in
which excursions meet the other letters, and the number of texts that share a family can grow
faster than factorially in the alphabet size.

For mibz2 none of this is a decoder result. bzip2 blocks use up to 256 distinct byte values,
so they are firmly in the lossy case, and the reconstruction of section 2 costs as much as
reading the block. What it settles is a question of bookkeeping. A decoder that routes through
derived columns can drop the deeper columns and rebuild them from the one-letter columns and
the tree, if that ever proves cheaper. It cannot drop the words' spellings: the dictionary that
the previous post found necessary to locate a context is also the only record of how excursions
interleave the letters.

The open questions are now precise. What is the smallest extra information that makes the
family faithful on three or more letters? The companion project has shown that some natural
candidates, such as adding the count of each pair of adjacent letters, still fail, while others
succeed on restricted classes of text. And can that extra information be read from a block more
cheaply than the block itself? The second question is the one that leads back to decoding.

[The derived BWT](2026-12-06-the-derived-bwt.md) introduced derived columns, and [Derived BWTs
compose into a tree of contexts](2026-12-06-derived-bwts-compose.md) built the tree this post
relies on.

---

**Sources:**

- [The proof that one-letter columns and the tree determine the family, and the separating
  pair *aacbac* and *abacac*](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-columns-and-context-family-reconstruction.md),
  with [the independent check](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-reconstruction-check.md)
  and [its checker](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/depth_one_reconstruction_check.py)
  (200,153 columns, no mismatch).
- [The second reading of that proof, and how it refines the earlier note on branching](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-reconstruction-independent-verification-and-enrichment.md).
- [The binary reconstruction result and the three-letter counterexample](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/binary-reconstruction-and-higher-alphabet-forgetting.md),
  and [the class counts with and without the tree](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/context-family-fibres-and-interval-tree-conjecture.md).
- [The return-boundary theorem's independent check](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/return-boundary-independent-check.md),
  with the proof of the doubled-letter family and its exhaustive checks.
- [The question that framed this line of work, what a representation can afford to forget](https://github.com/lmmx/mibz2/blob/0de94f623731a47b0f5c9eb7ce23f435f0c0aa5f/docs/journal/2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md).
- word-algebra, [the extended-BWT local first-return laws](https://github.com/spin-arb/word-algebra/blob/48a204322ed810a8c132a0f3542f5448a24a8c93/library/laws/ebwt-multi-necklace-first-return.md),
  including binary injectivity at a fixed number of cycles.
- word-algebra, [the classification of context-family fibres](https://github.com/spin-arb/word-algebra/blob/48a204322ed810a8c132a0f3542f5448a24a8c93/library/laws/context-family-fibres-and-enrichment.md),
  including repeating blocks, the once-or-twice collapse and the failed enrichments.
- word-algebra, [local cyclic-order realisability](https://github.com/spin-arb/word-algebra/blob/48a204322ed810a8c132a0f3542f5448a24a8c93/library/laws/local-cyclic-order-realisability.md),
  with the binary and three-letter assembly obstructions.
- I. M. Gessel and C. Reutenauer, *Counting permutations with given cycle structure and descent set*, Journal of Combinatorial Theory, Series A 64 (1993), the correspondence between such walks and multisets of necklaces.
- S. Mantaci, A. Restivo, G. Rosone and M. Sciortino, [An extension of the Burrows–Wheeler transform](https://doi.org/10.1016/j.tcs.2007.07.014), *Theoretical Computer Science* 387 (2007).
