---
title: "A smaller block sort inside the shortcut table"
image: assets/social/blog-2026-12-06-a-smaller-block-sort-inside-the-shortcut-table.png
description: "Cutting text at every occurrence of a repeated string yields a smaller block sort of its own, whose runs let a single stored jump stand for several."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# A smaller block sort inside the shortcut table

Cutting text at every occurrence of a repeated string yields a smaller block sort of its own, whose runs let a single stored jump stand for several.
{: .post-dek }

6 December 2026 · 13 min read · [Research result](#6-what-does-this-mean-for-the-decoder)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

bzip2 compresses a block of text by sorting all of its rotations and keeping the last byte of
each sorted row, the Burrows–Wheeler transform (BWT). Undoing it means walking a permutation of
the rows, one byte per step. [Our last post on this line of work](2026-12-02-cutting-repetitive-text-at-its-commonest-three-bytes.md)
showed a faster way through repetitive text: keep only the rows whose rotation begins with the
block's most frequent three-byte string, call them **anchors**, and store a **shortcut table**
that says, for each anchor, which anchor the walk reaches next and which word of text it spells
on the way. Decoding then jumps from anchor to anchor and copies whole words.

That table stores every jump explicitly, four bytes per anchor. This post reports that it does
not need to. The anchors, the jumps between them and the words they spell are themselves the
Burrows–Wheeler transform of a shorter text: the original text rewritten as a sequence of its
words, each word treated as a single letter. We call it the **derived text**, and its
transform the **derived BWT**. A jump in the shortcut table is one ordinary inverse-BWT step in
the derived BWT, so it can be computed from the sequence of word labels instead of being stored.

The practical consequence comes from runs. Like any BWT of repetitive data, the derived one
has runs of equal letters, and every run moves as a block: consecutive anchors in a run go to
consecutive destinations. So one stored jump per run is enough. On 116 held-out blocks of a
Wikidata dump there are about four anchors per run, and a table built this way needs about
half the bytes for its jumps. On a small cloud virtual machine it spelled the blocks 4% to 7%
faster than the explicit table when the caches start cold, and 17% to 21% slower when they
start warm, inside the slowdown that was fixed as acceptable before the measurement. Both
tables were built offline; neither is yet in the decoder, and building this one inside the
decoder is still the open problem.

[Section 1](#1-the-words-as-letters) works the idea by hand on the same thirteen-byte example as
the last post. [Section 2](#2-why-the-order-survives) gives the short proof and what it lets
the table drop. [Section 3](#3-one-stored-jump-per-run) explains why runs make the table
smaller, and [section 4](#4-how-much-smaller-and-how-fast) gives the measurements, including
the general-purpose compressed layouts that lost by large factors. [Section 5](#5-where-do-the-runs-come-from)
says where the runs come from and how the construction composes, and
[section 6](#6-what-does-this-mean-for-the-decoder) says what remains.

## 1. The words as letters

The last post cut the thirteen bytes `bananabandana` before every occurrence of `an`. Read
the text as a circle, which is how the block sort sees it, and the cuts fall at positions 1,
3, 7 and 10. Between consecutive cuts lie four words: `an`, `anab`, `and`, and `anab` again,
the last one wrapping round from the end of the text to its first byte. (The last post also
kept the row where the text starts, which splits that wrapped word into `ana` and `b`.
[Section 5](#5-where-do-the-runs-come-from) returns to it; until then, the text is a circle.)

There are three distinct words. Give each a letter, ordered by the word followed by the cut
string: `anab·an` sorts before `an·an`, which sorts before `and·an`. So **A** is `anab`, **B**
is `an` and **C** is `and`. Rewritten in these letters, the circle of thirteen bytes becomes a
circle of four letters, **BACA**: the derived text.

Now sort the derived text's four rotations, exactly as bzip2 sorts a block. The figure puts
them beside the four rows of the original block that begin with `an`, rows 2 to 5 of its
thirteen.

<figure class="bf-fig">
<p class="bf-title">The rows beginning with “an” are the sorted rotations of BACA</p>
<svg viewBox="0 0 720 330" role="img" aria-label="Left: rows 2 to 5 of the sorted rotations of bananabandana, each beginning with an, and the byte before each rotation: d, n, b, b. Each rotation is divided into words at every an. Right: the four sorted rotations of the derived text BACA, which are ABAC, ACAB, BACA and CABA, with the letter before each: C, B, A, A. Lines join row 2 to ABAC, row 3 to ACAB, row 4 to BACA and row 5 to CABA. A key gives A as anab, B as an and C as and. The last letter of each derived letter's word is the byte in the original column: and ends in d, an in n, anab in b."><text class="bf-t-strong" x="20" y="26">Original block: rows that begin with “an”</text><text class="bf-t-strong" x="470" y="26">Derived text BACA, sorted</text><text class="bf-ttiny" x="20" y="50">row</text><text class="bf-ttiny" x="60" y="50">rotation, cut at each “an”</text><text class="bf-ttiny" x="330" y="50">byte before</text><text class="bf-ttiny" x="470" y="50">row</text><text class="bf-ttiny" x="510" y="50">rotation</text><text class="bf-ttiny" x="600" y="50">letter before</text><rect class="bf-card" x="14" y="62" width="370" height="34" rx="4"/><text class="bf-t" x="26" y="84">2</text><text class="bf-ts" x="60" y="84">anab | an | anab | and</text><text class="bf-t-strong" x="350" y="84">d</text><rect class="bf-card" x="14" y="104" width="370" height="34" rx="4"/><text class="bf-t" x="26" y="126">3</text><text class="bf-ts" x="60" y="126">anab | and | anab | an</text><text class="bf-t-strong" x="350" y="126">n</text><rect class="bf-card-hi" x="14" y="146" width="370" height="34" rx="4"/><text class="bf-t" x="26" y="168">4</text><text class="bf-ts" x="60" y="168">an | anab | and | anab</text><text class="bf-t-strong" x="350" y="168">b</text><rect class="bf-card-hi" x="14" y="188" width="370" height="34" rx="4"/><text class="bf-t" x="26" y="210">5</text><text class="bf-ts" x="60" y="210">and | anab | an | anab</text><text class="bf-t-strong" x="350" y="210">b</text><rect class="bf-card" x="464" y="62" width="240" height="34" rx="4"/><text class="bf-t" x="476" y="84">0</text><text class="bf-t" x="510" y="84">A B A C</text><text class="bf-t-strong" x="630" y="84">C</text><rect class="bf-card" x="464" y="104" width="240" height="34" rx="4"/><text class="bf-t" x="476" y="126">1</text><text class="bf-t" x="510" y="126">A C A B</text><text class="bf-t-strong" x="630" y="126">B</text><rect class="bf-card-hi" x="464" y="146" width="240" height="34" rx="4"/><text class="bf-t" x="476" y="168">2</text><text class="bf-t" x="510" y="168">B A C A</text><text class="bf-t-strong" x="630" y="168">A</text><rect class="bf-card-hi" x="464" y="188" width="240" height="34" rx="4"/><text class="bf-t" x="476" y="210">3</text><text class="bf-t" x="510" y="210">C A B A</text><text class="bf-t-strong" x="630" y="210">A</text><line class="bf-arrow" x1="386" y1="79" x2="462" y2="79"/><line class="bf-arrow" x1="386" y1="121" x2="462" y2="121"/><line class="bf-arrow" x1="386" y1="163" x2="462" y2="163"/><line class="bf-arrow" x1="386" y1="205" x2="462" y2="205"/><line class="bf-rule" x1="20" y1="246" x2="700" y2="246"/><text class="bf-ts" x="20" y="272">Key: A = anab, B = an, C = and (ordered by the word followed by “an”)</text><text class="bf-ttiny" x="20" y="298">Each letter before a derived row is the whole word that precedes the original row; its last byte is the original column’s byte.</text><text class="bf-ttiny" x="20" y="316">The two highlighted rows have a run in both columns: b, b on the left and A, A on the right.</text></svg>
<figcaption>Conceptual example, computed by hand and checked by program. The four rows of the original block that begin with “an” appear in the same order as the sorted rotations of the derived text, and the last column of the derived BWT (C, B, A, A) holds the whole word that precedes each row.</figcaption>
</figure>

Three things match. The order is the same: row 2 of the block, whose rotation reads
`anab|an|anab|and`, is the first derived rotation ABAC, and so on down. The derived BWT's last
column, **CBAA**, holds for each row the whole word that comes before it, where the original
column holds only that word's last byte. And the walk matches: in the original block, the walk
from one `an` row back to the previous `an` row passes through exactly one word, which is the
derived BWT's letter at that row. Stepping the derived BWT once is jumping the shortcut table
once.

## 2. Why the order survives

The general statement, proved for any text that is not a repetition of a shorter one, and
extended since to bzip2's exact conventions, is this. Let $w$ occur $k \ge 2$ times in a
cyclic text $T$. Cut $T$ before each occurrence into **return words** $r_0, r_1, \dots,
r_{k-1}$, order the distinct return words by $rw$, each word followed by $w$, and let $D$ be $T$ rewritten in those
letters. Then:

$$
\text{rows of } T\text{'s BWT that begin with } w \;=\; \text{rows of } D\text{'s BWT, in the same order,}
$$

the walk's first return from one of these rows to the next is one step of the inverse BWT of
$D$, and the bytes spelled on the way are the letter of $D$ at that row.

The proof rests on one small fact. No word $r\,w$ can be a proper prefix of another word
$r'\,w$: if it were, $w$ would occur inside $r'$, but $r'$ runs from one occurrence of $w$ up
to the next, so it contains none. Words with this property form a **prefix code**. Compare two rotations that begin with
different code words: they must differ somewhere inside the shorter word, because if they
agreed all the way to its end, the shorter word would be a prefix of the longer one. So the
comparison is decided by the two words alone. Comparing two rotations of $T$ that begin with $w$ is therefore the same as
comparing them word by word, which is comparing the rotations of $D$. The walk statement
follows because stepping backwards from one occurrence of $w$ to the previous one crosses
exactly one return word.

<aside class="il-gloss" markdown>**Derived sequences** are an old idea in the study of infinite words: Fabien Durand used them in 1998 to characterise substitutive sequences, rewriting a sequence as the series of its return words to a prefix. What is new here is the sort order. The rows of the block sort, and their order, pass through the rewriting unchanged, so the rewritten text is not only a coarser sequence but a smaller block sort with the same rows.</aside>

What does this buy a decoder? Inverting a BWT never needs the jump targets written down. The
standard inverse step finds where row $i$ goes from two counts: how many rows begin with a
smaller letter, and how many earlier rows have the same last letter. That is why bzip2 stores
only one column. The theorem says the shortcut table has the same structure, one level up. Its
jump targets are the inverse-BWT steps of the derived column, the sequence of word labels in
row order, so a table holding only those labels determines every jump. The explicit table
stores, for each anchor, a word label and a target packed into four bytes; on the Wikidata
blocks the target takes about fifteen of the thirty-two bits.

The obvious way to compute the targets is a general compressed index over the label sequence:
a structure that answers "how many times does this label occur before position $i$" for any
label. That turned out to be the wrong way, as section 4 shows. What made the representation
pay was the runs.

## 3. One stored jump per run

Look again at the figure's derived column, CBAA. Rows 0 and 1 of the derived BWT both begin
with A, and they go, in order, to the two rows whose last letter is A: rows 2 and 3. That is
the inverse BWT's general rule: the rows that begin with a given letter go, in order, to the
rows that end with it. (Section 1 read the walk backwards, from each row to the word before it; decoding runs
forwards, so here each row spells the word it begins with and goes to a row that ends with that
word.) So when the rows ending in A form one unbroken run, the rows beginning
with A move as one block, with every row shifted by the same amount. Store that amount once, at
the head of the block, and every row in it can find its target by adding the shift to its own
position.

<figure class="bf-fig">
<p class="bf-title">A run in the derived column moves its rows as one block</p>
<svg viewBox="0 0 720 250" role="img" aria-label="Two columns of the four derived rows. The left column is the first letter of each row: A, A, B, C. The right column is the last letter: C, B, A, A. Arrows go from the two A rows on the left, rows 0 and 1, to the two A rows on the right, rows 2 and 3, both shifted by plus 2. B at row 2 goes to row 1, and C at row 3 goes to row 0. Under the columns, the stored table: three bands instead of four jumps; band A covers rows 0 and 1 with shift plus 2, band B covers row 2 with shift minus 1, band C covers row 3 with shift minus 3."><text class="bf-t-strong" x="80" y="26" text-anchor="middle">first letter</text><text class="bf-t-strong" x="330" y="26" text-anchor="middle">last letter</text><text class="bf-ttiny" x="20" y="60">row 0</text><rect class="bf-cell-hi" x="60" y="42" width="40" height="28" rx="4"/><text class="bf-t" x="80" y="61" text-anchor="middle">A</text><text class="bf-ttiny" x="20" y="96">row 1</text><rect class="bf-cell-hi" x="60" y="78" width="40" height="28" rx="4"/><text class="bf-t" x="80" y="97" text-anchor="middle">A</text><text class="bf-ttiny" x="20" y="132">row 2</text><rect class="bf-card" x="60" y="114" width="40" height="28" rx="4"/><text class="bf-t" x="80" y="133" text-anchor="middle">B</text><text class="bf-ttiny" x="20" y="168">row 3</text><rect class="bf-card" x="60" y="150" width="40" height="28" rx="4"/><text class="bf-t" x="80" y="169" text-anchor="middle">C</text><rect class="bf-card" x="310" y="42" width="40" height="28" rx="4"/><text class="bf-t" x="330" y="61" text-anchor="middle">C</text><rect class="bf-card" x="310" y="78" width="40" height="28" rx="4"/><text class="bf-t" x="330" y="97" text-anchor="middle">B</text><rect class="bf-cell-hi" x="310" y="114" width="40" height="28" rx="4"/><text class="bf-t" x="330" y="133" text-anchor="middle">A</text><rect class="bf-cell-hi" x="310" y="150" width="40" height="28" rx="4"/><text class="bf-t" x="330" y="169" text-anchor="middle">A</text><line class="bf-arrow" x1="102" y1="56" x2="308" y2="128"/><line class="bf-arrow" x1="102" y1="92" x2="308" y2="164"/><line class="bf-rule" x1="102" y1="128" x2="308" y2="92"/><line class="bf-rule" x1="102" y1="164" x2="308" y2="56"/><text class="bf-ttiny" x="200" y="80" text-anchor="middle">both +2</text><text class="bf-t-strong" x="420" y="56">What is stored</text><text class="bf-ts" x="420" y="84">band A: rows 0–1, shift +2</text><text class="bf-ts" x="420" y="108">band B: row 2, shift −1</text><text class="bf-ts" x="420" y="132">band C: row 3, shift −3</text><text class="bf-ttiny" x="420" y="160">three shifts for four jumps</text><line class="bf-rule" x1="20" y1="196" x2="700" y2="196"/><text class="bf-ttiny" x="20" y="220">On Wikidata: 2.83 million anchors fall into 741 thousand bands, an average of 3.8 anchors per stored shift.</text><text class="bf-ttiny" x="20" y="238">A band is a run of equal letters in the last column, and the block of rows that begins with that letter in the same order.</text></svg>
<figcaption>Conceptual example (the derived BWT of section 1), with the Wikidata counts from the measurement. Each run of equal letters in the derived column is one band: its rows share a word and a shift, so the table stores one shift per band instead of one target per anchor.</figcaption>
</figure>

In the toy, four jumps need three stored shifts. On the 116 held-out Wikidata blocks there are
2.83 million anchors and 741 thousand runs in the derived columns, 26% of the anchors, so
nearly three anchors in four need no stored target at all. The run count also has a bound:
section 5 shows that the derived column can never have more runs than the block's own last
column.

The layout that worked keeps the lookup to two dependent memory reads. For each anchor it
stores one byte: the number of the anchor's band, counted from the start of a group of 256
anchors. Each group has a four-byte base count. Each band has four bytes, a 16-bit word label
and its 16-bit shift. To jump from an anchor, the decoder adds its byte to its group's base to
get its band, reads the band's word and shift, copies the word and moves to its own position
plus the shift. The per-anchor byte replaces the more usual single marker bit per anchor,
which is an eighth the size but needs the processor's bit-counting instruction to turn a
position into a band number.

## 4. How much smaller, and how fast?

Before any code was written, a decision rule was fixed: a layout passes if it needs at most
three-quarters of the explicit table's bytes for the jumps, and spells the blocks in at most
1.25 times the explicit table's time, in every measurement condition that met a stability
check. The dictionary of words is shared and identical in every layout, so only the bytes for
the jumps were compared.

The measurements cover the 116 held-out Wikidata blocks, 104 MB of output, on one pinned core
of a two-processor Haswell cloud virtual machine. Only the step that uses a prebuilt table was
timed. Each figure is the median of seven interleaved repeats. "Warm" means the table was already
in cache; "cold" means 64 MB of other data were read first to evict it. Each was measured in a
generic x86-64 build and in a build tuned to the processor. All 116 blocks decoded byte for byte identically to mibz2's own
decoder in every layout, and a check of the explicit table's own repeat-to-repeat spread
admitted all four conditions.

| Layout | Jump bytes (MB) | Warm, generic | Cold, generic | Warm, tuned | Cold, tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| Explicit table, one target per anchor | 11.33 | 21.4 ms | 40.5 ms | 21.0 ms | 41.2 ms |
| One shift per run, byte band numbers | 5.85 | 1.21× | 0.96× | 1.17× | 0.93× |
| One shift per run, bit markers | 3.50 | 1.82× | 1.26× | 1.28× | 0.92× |
| Compressed index, sixteen-way | 6.31 to 6.89 | 11× to 32× | 6.1× to 17× | 8.1× to 27× | 4.5× to 14× |
| Compressed index, binary | 5.46 to 6.44 | 31× to 101× | 17× to 54× | 24× to 79× | 13× to 41× |

The first row is in milliseconds and the others are ratios to it, so below 1 is faster. The
compressed-index rows give the range over their two variants, one walking forwards and one
backwards.

The run-based layout with byte band numbers passed in all four conditions. It needs 5.85 MB
for its jumps against 11.33 MB, 48% less. Including the shared 25.5 MB dictionary, the whole
table shrinks from 36.8 MB to 31.3 MB, 15% less. Cold, it was faster than the explicit table.
In the generic build it took 38.9 milliseconds against 40.5, faster in six of seven repeats. In
the tuned build it took 38.2 against 41.2, faster in every repeat, and its slowest repeat beat
the explicit table's fastest. Warm, it was 21% and 17% slower. With the table already in cache, the
second dependent read costs more than the smaller table saves; when the table has to come from
memory, the halved table wins. The warm pass is the narrower result: a slowdown of 1.21 against
a limit of 1.25.

The bit-marker variant is smaller still, 3.5 MB, and in the tuned build it was the fastest
cold layout of all. In the generic build, which has no bit-counting instruction, it was 82%
slower warm and failed. That is why the passing layout spends a byte per anchor.

The general-purpose compressed indexes, wavelet matrices over the label sequence, met the byte
rule easily and failed the time rule by factors of 4.5 to 101. A wavelet matrix answers "how
many of this label before position $i$" by descending one level per bit, or per four bits, of
the label, with a dependent memory read at each level; with between 2,700 and 8,500 distinct
words per block the labels need 12 to 14 bits. Counted in the measurement, the four layouts
made between 4 and 26 dependent reads per jump, against one for the explicit table. They ignore the runs, and the runs were the
whole point.

<aside class="il-gloss" markdown>**A move structure**, in Nishimoto and Tabei’s sense (2021), stores a BWT as its runs and walks it by keeping, for each run, where its block of rows goes. The run-based layout here is that idea applied to the derived BWT rather than the original one. The [last post](2026-12-02-cutting-repetitive-text-at-its-commonest-three-bytes.md#5-where-does-it-stop-working) measured a move structure on the original BWT. Here the derived BWT’s runs are 26% of its rows, and its rows are about a thirty-seventh as many as the block’s.</aside>

## 5. Where do the runs come from?

The derived column's runs could have been a lucky property of the measured blocks. A second
result says they are not. It describes exactly which runs of the original column survive into
the derived one.

Go back to the figure in section 1. The original column for the `an` rows reads d, n, b, b, and
the derived column reads C, B, A, A. The run b, b sits exactly where the run A, A does. In
general, take two adjacent rows of a block with the same last byte. The inverse step sends
them to two adjacent rows again, and if those also share a last byte, on again, and so on,
until it reaches a pair whose last bytes differ: a boundary between two runs of the original
column. Each run boundary is the end of one such chain of adjacent pairs. The result is that
two adjacent anchors lie in different runs of the derived column exactly when no other
adjacent pair of anchors lies further along their chain, up to and including its end. In the example, rows 4 and 5 both end in b, and
four steps lead them to rows 2 and 3. Those end in d and n, so they are a run boundary, and
they are themselves a pair of anchors. So rows 4 and 5 share a run in the derived column, while rows 2 and 3, the end of
their own chain, are split. The derived column
therefore never has more runs than the original column, and its run boundaries can be named
from the original column's run boundaries.

The theorem was checked against every possible last column over two letters up to length 14
and over three letters up to length 9, with every cutting string up to three letters: 879,779
cases and no failure. On the 116 Wikidata blocks its predicted boundaries matched the directly
computed ones row for row. Only about one in ten of the original column's run boundaries
reaches the anchors; those few have long chains, 127 pairs on average, while the rest end
after one or two. That is a structural fact about every construction of the table: whatever
builds it must, in effect, find those chain ends.

Three further results make the derived BWT a well-behaved object rather than a one-off trick.
Deriving twice is deriving once: the derived BWT of a derived BWT, at a string of its own
letters, is the derived BWT of the original text at the corresponding longer string, with the
same rows in the same order. So a longer cutting string can be reached from a shorter one by
working only on the shorter one's anchors. Second, a cutting string that ends partway through a
word still gives a derived BWT, provided the parent keeps its dictionary of words. Third, all
of this holds for bzip2's exact conventions: blocks that repeat a shorter text, sorts of several
independent cycles, and the row that marks where the text starts. That row splits one word
in two, as `anab` became `ana` and `b` in the last post, and it costs the table one exception
per block, which the measured layouts handle explicitly.

## 6. What does this mean for the decoder?

The chain of the argument is short. Cutting a text at a repeated string turns the rows that
begin with it into the block sort of a shorter text, whose letters are the words between cuts.
The shortcut table is therefore an inverse BWT one level up, and its jump targets follow from
the sequence of word labels. That sequence has runs, each of which moves as a block, so one
stored shift per run replaces about four stored targets. On held-out Wikidata blocks the
resulting table needs half the bytes for its jumps, is faster when the caches start cold and
slower when they start warm, and passes the rule fixed before the measurement.

None of this is yet a faster decoder. Every timing above uses a table built offline. A first
attempt to build the run-based table inside the decoder, writing it directly from the existing
builder's intermediate results, showed that the existing builder already finds exactly the
derived column's runs, with one extra band in most blocks for the start-of-text row. Writing the
smaller table therefore cost it nothing extra, but saved nothing either: most of that builder's
time goes on discarding the rows that are not anchors, which both tables need. Built and used
together, it still cost about two and a half times the shipped decoder's own table, Open, run with four walks at once, on
that machine, in measurements whose spread was too wide to admit any of them as a formal
result. A cheaper builder has to find the derived column's runs without visiting every
non-anchor row, and the chain result of section 5 says precisely what it must find.

All of the timings come from a small virtual machine, not from the workstation on which the
decoder's own performance is judged, and they measure one core. The cold result suggests the
smaller table should matter more when several decoder workers share a cache, but that has not
been measured. Several follow-up layouts, and ways of obtaining the derived column from the data bzip2
actually stores, are being worked on, and will be reported when their measurements are complete.

The general lesson reaches beyond bzip2. Any index that sorts rotations or suffixes and
cuts its text at a recurring string contains a smaller index of the same kind, and the
smaller one inherits the larger one's runs. Storing shortcuts between landmarks is then not a
separate data structure bolted onto the sort: it is the sort again, one level up, and the
techniques that make sorted indexes compact apply to it directly.

---

**Sources:**

- The [routing measurement](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/frontier/atlas/products/2026-12-06-derived-column-routing.md): the byte decomposition, every layout's timings in all four conditions, and the exactness counts, with its [registration](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/research/permutation-product-probes/derived-column-routing/registration.md) and [investigation record](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/research/permutation-product-probes/derived-column-routing/INVESTIGATION.md).
- The derived-BWT theorem and its proof, in the [experiment specification](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md); composition and words cut partway, in [a note on composition and branching](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md); bzip2's conventions, in [a note on extended derived BWTs and the primary index](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md).
- The [chain theorem for the derived column's runs](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md), with its exhaustive check and the Wikidata census.
- The [first attempt at building the run-based table](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md).
- F. Durand, “A characterization of substitutive sequences using return words”, Discrete Mathematics 179 (1998): derived sequences and return words.
- T. Nishimoto and Y. Tabei, “Optimal-time queries on BWT-runs compressed indexes”, ICALP 2021: the move structure.
- The earlier posts on [cutting at the commonest three bytes](2026-12-02-cutting-repetitive-text-at-its-commonest-three-bytes.md) and [Open's returns](2026-11-19-open-returns.md).
