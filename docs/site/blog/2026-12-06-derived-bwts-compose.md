---
title: "Derived BWTs compose into a tree of contexts"
image: assets/social/blog-2026-12-06-derived-bwts-compose.png
description: "Cutting a derived text again is cutting the original at a longer string, so a block's derived BWTs grow as one tree that bzip2's quirks cannot break."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Derived BWTs compose into a tree of contexts

Cutting a derived text again is cutting the original at a longer string, so a block's derived BWTs grow as one tree that bzip2's quirks cannot break.
{: .post-dek }

6 December 2026 · 12 min read · [Research result](#6-what-does-this-change)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

bzip2 compresses a block by sorting all its rotations and storing the last letter of each
sorted rotation, a sequence called the **last column**. A decoder rebuilds the text by a
**walk**: from each row of the sort it can work out the row that holds the next rotation of
the text, and visiting rows in that order spells the block one byte at a time. That walk is
most of the cost of decoding. One way to shorten it is to keep only the rows whose rotation
begins with a chosen string, and to store, for each such row, a **jump** to the next kept row
together with the bytes passed on the way, so the decoder copies whole words instead of single
bytes.

[The derived BWT](2026-12-06-the-derived-bwt.md), the previous post, found that those jumps
are themselves a Burrows–Wheeler transform. Pick a string that occurs in the
block, say *an*, and cut the text just before each occurrence. The pieces, called **return
words**, run from one occurrence to just before the next. Rewrite the text as its sequence of
return words, one new letter per distinct word, and you have a shorter **derived text**. The
theorem says that this shorter text's sorted rotations are exactly the block's rows that begin
with *an*, in the same order, and that jumping from one such row to the next is the shorter
text's own inverse transform. The shorter text's last column, sitting at those rows, is the
**derived column**. On real data it comes in long runs of equal letters, so a table of jumps
could store one entry per run instead of one per row, and it halved the bytes spent on jumping.

That result was about one string at a time. This post is about what happens when the
operation is repeated, and whether it survives contact with what bzip2 actually stores. There
are three findings, each proved and each checked by machine on every small case:

1. **Derivation composes.** Cutting the derived text again, at a string of its own letters,
   gives exactly the derived BWT of the original block at a longer string: the same rows, in
   the same order, with the same jumps and the same words. So the derived BWTs of one block are
   not a loose collection; they form a tree, and each level can be built from the level above
   it, touching only that level's rows.
2. **A string that stops partway through a word still works,** provided the level above keeps
   the spellings of its words. Its rows are a contiguous stretch of the parent's rows, and the
   jumps restricted to them are again a derived BWT.
3. **bzip2's conventions do not break it.** A block that repeats a shorter text has a column
   whose decoder walk has several cycles rather than one, and the theorem holds unchanged for
   such columns. The row bzip2 stores to say where the text starts moves into any derived
   column as a pair, a row and a byte offset, and with that pair the derived column reproduces
   bzip2's output exactly, for every block and every stored start.

None of this changes the decoder yet. Its use is to say what a decoder that works on derived
columns may rely on, and where the cost of building one must lie: in the first column, the
only one that has to be read from the whole block. [Section 1](#1-cutting-a-derived-text-again)
works composition on the previous post's example, [section 2](#2-why-composition-holds) proves
it, and [section 3](#3-the-tree-of-contexts) draws the tree, including strings that stop inside
a word. [Section 4](#4-blocks-that-repeat-themselves) handles repeating blocks,
[section 5](#5-where-the-text-starts) the stored start, and
[section 6](#6-what-does-this-change) what follows.

## 1. Cutting a derived text again

The previous post's example is the thirteen bytes *bananabandana*. bzip2 treats a block as a
cycle, so the end wraps round to the start, and it sorts the thirteen rotations of that cycle
into rows numbered 0 to 12. The rotations beginning with *an* sit together in rows 2 to 5,
because sorting puts everything that starts alike side by side.

Cut the cycle before every *an* and it falls into four return words. Reading from the *an* at
position 3 (counting from 0), they are *anab*, *and*, *anab* and *an*, the last wrapping from
the end of the block round to its start. The derived text names the three distinct words with
single letters, A for *anab*, B for *an* and C for *and*, so the block read as words is the
four-letter cycle ACAB. The letters are ordered by comparing each word followed by the next
*an*, since that is what the rotations contain: *anaban* sorts before *anan*, which sorts
before *andan*, so A comes before B, and B before C.

Now treat ACAB as a text in its own right and cut it again, before every A. It falls into two
return words of its own, AC and AB. Spell them back into bytes: AC is *anab·and*, the seven
bytes *anaband*, and AB is *anab·an*, the six bytes *anaban*.

Go back to the original block and cut it instead before every occurrence of the longer string
*anaban*, which is the word A followed by the *an* that every word is followed by. It occurs
twice, at positions 3 and 10. Its return words are *anaband* and *anaban*. They are the same
two words, at the same places, and the same holds for their rows: the rotations beginning
with *anaban* are rows 2 and 3, the two rows of ACAB's sort that begin with A. Two cuts at
short strings did the work of one cut at a long string.

<figure class="bf-fig">
<p class="bf-title">Cutting bananabandana twice, or once at a longer string</p>
<svg viewBox="0 0 720 290" role="img" aria-label="Three rows of boxes over the same thirteen bytes, read from position 3. Top: cut before every an, the block falls into anab, and, anab, an, named A, C, A, B. Middle: the derived text ACAB cut before every A falls into AC and AB. Bottom: the block cut before every anaban falls into anaband and anaban, the same two pieces spelled in bytes."><text class="bf-t-strong" x="20" y="30">Cut before every “an”</text><text class="bf-tm" x="20" y="48">words of the block</text><rect class="bf-card" x="200" y="22" width="160" height="40" rx="4"/><text class="bf-t" x="280" y="47" text-anchor="middle">anab</text><rect class="bf-card" x="360" y="22" width="120" height="40" rx="4"/><text class="bf-t" x="420" y="47" text-anchor="middle">and</text><rect class="bf-card" x="480" y="22" width="160" height="40" rx="4"/><text class="bf-t" x="560" y="47" text-anchor="middle">anab</text><rect class="bf-card" x="640" y="22" width="70" height="40" rx="4"/><text class="bf-t" x="675" y="47" text-anchor="middle">an</text><text class="bf-t-strong" x="280" y="84" text-anchor="middle">A</text><text class="bf-t-strong" x="420" y="84" text-anchor="middle">C</text><text class="bf-t-strong" x="560" y="84" text-anchor="middle">A</text><text class="bf-t-strong" x="675" y="84" text-anchor="middle">B</text><text class="bf-t-strong" x="20" y="134">Cut ACAB before every A</text><text class="bf-tm" x="20" y="152">words of the derived text</text><rect class="bf-card-hi" x="200" y="124" width="280" height="40" rx="4"/><text class="bf-t-strong" x="340" y="149" text-anchor="middle">A C</text><rect class="bf-card-hi" x="480" y="124" width="230" height="40" rx="4"/><text class="bf-t-strong" x="595" y="149" text-anchor="middle">A B</text><line class="bf-arrow" x1="340" y1="170" x2="340" y2="222"/><line class="bf-arrow" x1="595" y1="170" x2="595" y2="222"/><text class="bf-tm" x="350" y="200">spell</text><text class="bf-tm" x="605" y="200">spell</text><text class="bf-t-strong" x="20" y="252">Cut before every</text><text class="bf-t-strong" x="20" y="270">“anaban”</text><rect class="bf-card-hi" x="200" y="232" width="280" height="40" rx="4"/><text class="bf-t" x="340" y="257" text-anchor="middle">anaband</text><rect class="bf-card-hi" x="480" y="232" width="230" height="40" rx="4"/><text class="bf-t" x="595" y="257" text-anchor="middle">anaban</text></svg>
<figcaption>Conceptual example, worked by hand and checked by script. Box widths follow byte lengths, and the block is read from position 3, wrapping round at the end. The middle row's two derived words, spelled out, are the bottom row's two return words: deriving twice at short strings equals deriving once at the longer string.</figcaption>
</figure>

## 2. Why composition holds

Write $D_w(T)$ for the derived text of a block $T$ at the string $w$, and $\eta_w$ for the
dictionary that spells each derived letter back into bytes. The composition theorem says: if
$v$ is a string of derived letters, and $u = \eta_w(v)\,w$ is its spelling followed by $w$,
then

$$
D_v\bigl(D_w(T)\bigr) \;\cong\; D_u(T),
$$

where the equivalence means the same rows of $T$, in the same order, with the same jumps and,
once spelled, the same words. In the example $w$ is *an*, $v$ is the single letter A and $u$
is *anab* followed by *an*.

The proof has three steps, and each is short because the previous post's theorem has already
done the hard part.

**The same places.** An occurrence of $v$ in the derived text spells $\eta_w(v)$, and the next
derived word begins with $w$, so $u$ occurs at the matching place in $T$. The converse needs
the one property that makes derivation work. A return word followed by $w$ contains $w$ only
at its start and its end, because the word stops at the first new occurrence. So scanning an
occurrence of $u$ for the places where $w$ begins finds exactly the boundaries of the words
that make up $v$; the parse cannot slip.

**The same order.** The previous post's theorem says the rows of $T$ that begin with $w$ are
sorted exactly as the rotations of $D_w(T)$. The rows that begin with $u$ are a subset of
them, and the rotations of $D_w(T)$ that begin with $v$ are the matching subset. Restricting
two identical orders to matching subsets leaves identical orders.

**The same jumps and words.** The rows that begin with $u$ lie inside the rows that begin
with $w$. Jumping forward from one $u$-row until the next $u$-row can be done in one go
through the original block, or in steps from $w$-row to $w$-row and stopping at the first
$u$-row. Both arrive at the same row, and the bytes read on the way are the same bytes, so
the spelled words agree.

One more fact keeps the process going. The theorem requires a text that is not a repetition
of a shorter one, and derivation preserves that: if $D_w(T)$ were a repetition $s s \cdots s$,
then $T$ would be the repetition of $\eta_w(s)$. So a derived text can always be derived
again.

The statement about places is close to a classical result of Fabien Durand on derived
sequences in symbolic dynamics, that a derived sequence of a derived sequence is a derived
sequence. What is added here is that the sorted order of the rows composes as well, which is
what makes the result a statement about Burrows–Wheeler transforms. The theorem was checked
on 1,958 random texts over two and three letters, of lengths 10 to 69, deriving twice at
contexts of up to four symbols each time, with every row, order, jump and word compared and no
disagreement.

## 3. The tree of contexts

Composition turns the derived BWTs of a block into a tree. Two strings' sets of rows are
either nested or disjoint, because a row that begins with both strings begins with the
shorter as a prefix of the longer. The set of rows that begin with a string is called its
**context interval**, and a longer string that keeps every occurrence of a shorter one has the
same interval, so the distinct intervals form a tree. It branches exactly where the next byte
separates occurrences: in *bananabandana*, all four occurrences of *an* continue with *a* or
*d*, three of them with *ana* and two with *anaban*.

<figure class="bf-fig">
<p class="bf-title">Nested context intervals of bananabandana, and how each child is reached from “an”</p>
<svg viewBox="0 0 720 236" role="img" aria-label="Thirteen sorted rows of bananabandana, numbered 0 to 12, drawn as a strip. Bars beneath show the nested context intervals: a covers rows 0 to 5, an rows 2 to 5, ana rows 2 to 4, anaban rows 2 and 3, and rows 5 for and. Notes say that anaban is the derived context A, a single derivation step, while ana is the union of derived contexts A and B and stops inside a word."><text class="bf-tm" x="20" y="36">sorted rows</text><g><rect class="bf-slot" x="120" y="20" width="42" height="26"/><text class="bf-ts" x="141" y="38" text-anchor="middle">0</text><rect class="bf-slot" x="162" y="20" width="42" height="26"/><text class="bf-ts" x="183" y="38" text-anchor="middle">1</text><rect class="bf-cell-hi" x="204" y="20" width="42" height="26"/><text class="bf-ts" x="225" y="38" text-anchor="middle">2</text><rect class="bf-cell-hi" x="246" y="20" width="42" height="26"/><text class="bf-ts" x="267" y="38" text-anchor="middle">3</text><rect class="bf-cell-hi" x="288" y="20" width="42" height="26"/><text class="bf-ts" x="309" y="38" text-anchor="middle">4</text><rect class="bf-cell-hi" x="330" y="20" width="42" height="26"/><text class="bf-ts" x="351" y="38" text-anchor="middle">5</text><rect class="bf-slot" x="372" y="20" width="42" height="26"/><text class="bf-ts" x="393" y="38" text-anchor="middle">6</text><rect class="bf-slot" x="414" y="20" width="42" height="26"/><text class="bf-ts" x="435" y="38" text-anchor="middle">7</text><rect class="bf-slot" x="456" y="20" width="42" height="26"/><text class="bf-ts" x="477" y="38" text-anchor="middle">8</text><rect class="bf-slot" x="498" y="20" width="42" height="26"/><text class="bf-ts" x="519" y="38" text-anchor="middle">9</text><rect class="bf-slot" x="540" y="20" width="42" height="26"/><text class="bf-ts" x="561" y="38" text-anchor="middle">10</text><rect class="bf-slot" x="582" y="20" width="42" height="26"/><text class="bf-ts" x="603" y="38" text-anchor="middle">11</text><rect class="bf-slot" x="624" y="20" width="42" height="26"/><text class="bf-ts" x="645" y="38" text-anchor="middle">12</text></g><text class="bf-tm" x="20" y="74">derived row</text><text class="bf-ts" x="225" y="74" text-anchor="middle">ABAC</text><text class="bf-ts" x="267" y="74" text-anchor="middle">ACAB</text><text class="bf-ts" x="309" y="74" text-anchor="middle">BACA</text><text class="bf-ts" x="351" y="74" text-anchor="middle">CABA</text><rect class="bf-card" x="120" y="92" width="252" height="24" rx="3"/><text class="bf-t" x="130" y="109">a</text><rect class="bf-card" x="204" y="126" width="168" height="24" rx="3"/><text class="bf-t" x="214" y="143">an</text><rect class="bf-card" x="204" y="160" width="126" height="24" rx="3"/><text class="bf-t" x="214" y="177">ana</text><rect class="bf-card" x="330" y="160" width="42" height="24" rx="3"/><text class="bf-tm" x="337" y="177">and</text><rect class="bf-card-hi" x="204" y="194" width="84" height="24" rx="3"/><text class="bf-t" x="212" y="211">anaban</text><text class="bf-t" x="400" y="177">ana: rows of A and of B, stops inside a word</text><text class="bf-t" x="400" y="211">anaban: rows of A, one derivation step</text></svg>
<figcaption>Conceptual example, checked by script. Each bar is the set of sorted rows whose rotation begins with that string, and the derived rows are the rotations of the derived text ACAB in sorted order. Inside the rows of “an”, every child is a contiguous run of derived rows: one that ends where a word ends is a single derived context, and one that ends inside a word can be a union of several.</figcaption>
</figure>

**Descending a branch costs only the parent's rows.** The previous post's builder for a
derived column costs one step per row of every cycle it meets, which for the first level is
every row of the block. By composition, a child is built as the derived column of the parent's
derived text, so it costs one step per parent row. A chain of ever longer strings
$w \subset u_1 \subset u_2 \subset \cdots$ therefore costs $n + k_w + k_{u_1} + \cdots$ steps,
where $n$ is the block's length and $k$ is the number of occurrences at each level. Only the
first term involves the whole block.

**A child that stops inside a word.** A child string need not end where a parent word ends.
In the example, *ana* keeps three of the four occurrences of *an*: the two followed by
*anab*, where *ana* ends inside the word, and the one followed by *an* again, where it ends one
letter into the next word. Its rows are 2, 3 and 4, which in the derived sort are every
rotation of ACAB beginning with A and the one beginning with B. That is not one context of the
derived text but a union of two, and it can be a union of many more. It is still a block of
adjacent derived rows, and the jumps restricted to it are still a derived BWT: jumping from
derived row to derived row and stopping at the first row in the block gives exactly the
derived BWT of the original at *ana*. Here the jump from the row reading ACAB passes over C,
so the child sees the merged word AC, spelled *anaband*.

There is one condition. The child's words must be ordered by their spellings followed by the
child string, and that order cannot in general be read off the derived letters alone, as
abstract symbols. In the example the child's words are A, AC and B, and the letters cannot
say whether A sorts before AC, since one is a prefix of the other; spelled and followed by
*ana*, they are *anabana* and *anabandana*, and the letter after the common *anaban*
settles it. The parent must keep its dictionary, the spelling of each of its words.
With it, the child's interval and the order of its letters follow without reopening the
block. The checks covered 2,357 random children extending their parent by one to six bytes:
the rows were contiguous every time, and the restricted jumps matched the directly computed
derived BWT every time. The child was a single derived context in 1,081 cases and a union of
two to eight in the other 1,276.

## 4. Blocks that repeat themselves

All of this was first proved for a text that is not a repetition of a shorter one. bzip2 has
no such restriction. A block can be *banban*, the word *ban* twice, and then its sorted
rotations come in identical pairs.

| Row | Rotation | Last letter |
| ---: | --- | --- |
| 0 | anbanb | b |
| 1 | anbanb | b |
| 2 | banban | n |
| 3 | banban | n |
| 4 | nbanba | a |
| 5 | nbanba | a |

A decoder never sees the rotations, only the last column, *bbnnaa*. It rebuilds the
walk by the standard rule: the $k$-th occurrence of a letter in the last column goes to the
$k$-th row beginning with that letter. Applied to *bbnnaa*, that rule does not produce one
cycle through all six rows. It produces two cycles of three, rows 0, 2, 4 and rows 1, 3, 5,
each spelling *ban*. bzip2 still prints *banban* because its walk takes six steps from the
stored start and goes round one three-row cycle twice.

A column whose walk has several cycles is exactly what the **extended BWT** describes. Defined
by Mantaci, Restivo, Rosone and Sciortino, it sorts the rotations of several cyclic words
together, comparing each rotation as the infinite word it repeats, and puts equal rotations in
order of the word they belong to. A repeating block $x^q$ is the extended BWT of $q$ copies of
$x$, and the decoder's walk is that transform's walk.

The derived-BWT theorem, composition and the branching statement all hold verbatim for the
extended BWT. Each cycle derives on its own. A cycle in which the string never occurs drops
out. A cycle in which it occurs once becomes a derived word of one letter that spells the
whole cycle. Copies stay copies, in the same order, and two cycles that differ stay different
after deriving. For a repeating block, the derived column at any string is the derived column
of $q$ copies of the derived text of $x$. The proofs need only three facts, all of which hold
for infinite periodic words: occurrences parse uniquely, extended return words are a prefix
code, and jumps to nested sets of rows agree.

Every collection of cyclic words of total length up to 11 over two letters and up to 7 over
three was checked, 7,373 collections, 3,138 of them with copies. Every context of up to three
letters was derived and compared, 186,858 rows in all, together with 293,618 compositions and
256,236 children that stop inside a word. Nothing disagreed. A second, independently written
checker reached the same conclusions on a slightly different family.

<aside class="il-gloss" markdown>

**What the family forgets.** The derived columns of a block together do not record how many
cycles it has. The single cycle *abcd*, the pair *ab* and *cd*, and the four one-letter cycles
*a*, *b*, *c*, *d* have the same family of derived columns, in which every nonempty column is a
single row. Whether a
column has one cycle is a property of the block's own column, which a family of derived
columns built from it loses, so a decoder that wants to reject malformed input must check the
block's own column or carry the starting pair of section 5.

</aside>

## 5. Where the text starts

A bzip2 block stores one more number besides its column: the **primary index**, the row of
the sorted rotations that equals the block as written. Decoding starts there and walks
forward. A derived column holds only the rows that begin with its string, and the starting row
is usually not one of them. How does a decoder that works on the derived column know where to
start?

The answer is a pair. Walk backwards from the starting row, one byte at a time, until the
first row that begins with the string. That row's place among the derived rows is the derived
start, and the number of bytes walked is the **offset**. In *bananabandana* the block as written
is row 6. Three steps back, past the final *a*, *n* and *a*, the walk reaches position 10,
which is the anchor in row 2, the first of the derived rows. So the pair is derived row 0 and
offset 3.

<figure class="bf-fig">
<p class="bf-title">Starting a derived walk three bytes early, then dropping those bytes</p>
<svg viewBox="0 0 720 150" role="img" aria-label="The derived walk from the first derived row spells anab, an, anab, and, which is anabananaband. The first three bytes, ana, are greyed out as the offset; the thirteen bytes from there on, wrapping round to the start of the walk, read bananabandana, which is bzip2's output."><text class="bf-t-strong" x="20" y="34">Derived walk from derived row 0, spelled</text><rect class="bf-slot" x="20" y="52" width="114" height="36" rx="3"/><text class="bf-tm" x="77" y="75" text-anchor="middle">ana</text><rect class="bf-card-hi" x="134" y="52" width="38" height="36" rx="3"/><text class="bf-t" x="153" y="75" text-anchor="middle">b</text><rect class="bf-card" x="172" y="52" width="76" height="36" rx="3"/><text class="bf-t" x="210" y="75" text-anchor="middle">an</text><rect class="bf-card" x="248" y="52" width="152" height="36" rx="3"/><text class="bf-t" x="324" y="75" text-anchor="middle">anab</text><rect class="bf-card" x="400" y="52" width="114" height="36" rx="3"/><text class="bf-t" x="457" y="75" text-anchor="middle">and</text><rect class="bf-card" x="514" y="52" width="114" height="36" rx="3"/><text class="bf-t" x="571" y="75" text-anchor="middle">ana</text><text class="bf-ts" x="636" y="75">… wraps</text><text class="bf-ts" x="77" y="110" text-anchor="middle">offset: 3 bytes</text><text class="bf-ts" x="77" y="126" text-anchor="middle">dropped</text><line class="bf-rule" x1="134" y1="104" x2="628" y2="104"/><text class="bf-t-strong" x="381" y="128" text-anchor="middle">bananabandana: bzip2's output, 13 bytes</text></svg>
<figcaption>Conceptual example, checked by script. The derived walk starts at the first anchor at or before the block's start and spells whole words; dropping the offset aligns its output with bzip2's. The words are anab, an, anab and and; the offset splits the first into ana, dropped, and b, kept, and the dropped bytes return as the output's last three when the walk comes round.</figcaption>
</figure>

Decoding is then: walk the derived column forward from the derived start, spell each word,
drop the first offset bytes, and stop after the block's length. The offset is always smaller
than the length of the word it falls in, because the starting row lies inside that word's
stretch of text. It is zero exactly when the starting row itself begins with the string.

**The theorem covers any column, not only valid ones.** For any last column and any stored
start, bzip2's walk emits the column's length in bytes. If the starting row's cycle meets the
derived rows, those bytes are exactly the derived walk's spelled output from the derived start,
with the offset dropped, including walks that stop partway round a cycle. If the cycle never
meets the derived rows, bzip2 prints that cycle's own bytes repeated, and the derived column
has nothing to say. That last case cannot happen in a valid block, because every cycle of a
valid block is a copy of the same word, and a string that occurs in one copy occurs in all of
them. A cycle that misses the derived rows therefore proves the column did not come from any
block. The check enumerated every column over two letters up to length 9 and over three up to
length 6, with every row as the stored start and every context of up to two letters: 88,414
cases, 35,076 of them walks that stop partway round a cycle, with the derived reconstruction
equal to bzip2's output in every one.

**Why a pair and not a row.** An earlier design simply added the starting row to the set of
derived rows. That breaks the structure. In any BWT, the rows preceded by the same letter step back,
in order, onto consecutive rows, because prefixing one letter to rotations keeps their sorted
order; this is what lets runs be stored as one entry. In the five-letter block *ababb* at the string *b*,
the added row and an existing derived row are both preceded by the word *b* on their backward
jumps, but land on rows that are not adjacent in the enlarged set, which a BWT never allows, so the enlarged set's jumps are no longer the walk of
any column. Among 190,034 small cases this happened in 5,266. Keeping the start outside the
column, as a row and an offset, never breaks it.

**Which copy bzip2 stores.** For a repeating block the stored start could be any of the $q$
identical rows. We ran Python's bz2 module, which uses the reference libbzip2 compressor, over
every block of up to 14 bytes over two letters and up to 9 over three that has no run of four
equal bytes, so that bzip2's first step, which shortens such runs, leaves the block unchanged:
38,945 blocks. In every case its stored start was a row equal to the block as
written. Among the 322 repeating blocks it stored the last
copy 290 times, the first 30 times and a middle one twice; *aabaaaba* gets the first copy,
*aabaaabaaaba* a middle one. A decoder must therefore not assume which copy it is given. It
does not need to: the walk from any copy prints the same bytes, and the pair is defined from
whichever copy is named.

## 6. What does this change?

The argument is a chain. Derivation preserves the hypothesis of the derived-BWT theorem, so
it can be repeated. Repeating it at a string of derived letters is the same as deriving once
at a longer string, and a string that stops inside a word still yields a derived BWT inside
its parent's, provided the parent keeps its dictionary. All of this holds on bzip2's real
inputs, repeating blocks included, and the stored start moves into every derived column as a
row and an offset that reproduce bzip2's output exactly.

For a decoder, two consequences follow. The first concerns correctness: a decoder may route
through a derived column at any string without special cases for repeating blocks or for the
stored start, provided it carries the pair, and a cycle that misses the derived rows is a
signal that the input is malformed. Turning that statement into a test against libbzip2's
output, for every column and every stored start, is the condition for any derived path to
enter mibz2's source. The second concerns cost. Every level below the first is built from its
parent's rows alone. The expensive step is the first derived column, the only one that has to
be read from the whole block, and every builder tried so far, in the previous post and
since, costs more than the decode it would replace. Composition does not cheapen that step. It shows that
it is the only one worth attacking, and it opens a second route: building a short, frequent
context first and reaching deeper columns through the shorter derived text, which is the
measurement now under way.

The general lesson is about structures with a self-similar form. Once an operation's output
has the same type as its input, as a derived BWT is again a BWT, the questions worth asking
are whether the operation composes and whether its edge cases survive the real format. Here
both answers were yes, and the open question that remains is how to start the tree.

---

**Sources:**

- [The note on composition, the context tree and branching inside return words](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md), with [its checking code](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/derived_bwt_branching_checks.py).
- [The note on derived BWTs over several cycles, repeating blocks and bzip2's primary index](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md), with [its exhaustive checker](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/extended_derived_bwt_checks.py).
- [The independent note on the extended BWT, repeating blocks and the primary index](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/extended-bwt-derivation.md), including the *ababb* counterexample and the libbzip2 census, with [its checker](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/docs/journal/2026-12-05-algebra-of-computational-structures/extended_bwt_checks.py).
- [The derived-column routing registration](https://github.com/lmmx/mibz2/blob/45d083191ea4b7a9f378251ff1863f4bd48c8c2b/research/permutation-product-probes/derived-column-routing/registration.md), whose three-case rule for the starting row the primary-index theorem proves in general.
- [The derived BWT](2026-12-06-the-derived-bwt.md), the previous post, with the theorem's proof and its first measurement.
- F. Durand, [A characterization of substitutive sequences using return words](https://doi.org/10.1016/S0012-365X%2897%2900029-0), *Discrete Mathematics* 179 (1998), on derived sequences.
- S. Mantaci, A. Restivo, G. Rosone and M. Sciortino, [An extension of the Burrows–Wheeler transform](https://doi.org/10.1016/j.tcs.2007.07.014), *Theoretical Computer Science* 387 (2007).
