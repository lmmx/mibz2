---
title: "The derived BWT: a block's return words form a BWT of their own"
image: assets/social/blog-2026-12-06-the-derived-bwt.png
description: "The words between successive occurrences of a string form a shorter text whose BWT sits inside the original, so a return table can store runs instead of edges."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# The derived BWT: a block's return words form a BWT of their own

The words between successive occurrences of a string form a shorter text whose BWT sits inside the original, so a return table can store runs instead of edges.
{: .post-dek }

6 December 2026 · 12 min read · [Research result](#6-what-does-it-change-for-the-decoder)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

Undoing bzip2's block sort means walking a permutation: each of a block's rows, up to 900
thousand of them, names the row that holds the next byte of the text. [An earlier
post](2026-12-02-cutting-repetitive-text-at-its-commonest-three-bytes.md) showed a fast way to
skip most of that walk on repetitive data. Keep only the rows whose text begins with the
block's commonest three-byte string, the **anchors**, and store for each anchor its **return**:
the next anchor the walk reaches and the word it spells on the way. Decoding then jumps from
anchor to anchor, copying whole words. On 116 held-out blocks of a Wikidata dump that table
spelled the text far faster than the shipped decoder's own shortcut table, but it spent four
bytes on every anchor just to say where to jump next.

This post reports a piece of mathematics that removes most of those bytes, and the
measurement that shows it pays. Rewrite the text as the sequence of its return words, one
symbol per word. That shorter text has a Burrows–Wheeler transform of its own, and it is
already sitting inside the original block: the anchors, in their sorted order, are exactly
the rows of the shorter text's sorted rotations, and the return table is exactly the shorter
text's inverse transform. We call it the **derived BWT**. Because it is a BWT, it inherits a
BWT's best-known habit: equal letters bunch into runs, and every run of equal words moves as
one rigid block. On the Wikidata blocks there are about 3.8 anchors per run, so roughly three
destinations in four need not be stored at all.

A table that stores one entry per run instead of one per anchor uses 48% fewer bytes for its
jumps. Measured on the same blocks and the same small cloud machine, it spelled the text 4% to
7% *faster* than the four-byte table when the caches started cold, and 17% to 21% slower when
they started warm, inside the limit we had fixed before the run. A second theorem says exactly where the bands begin, in terms of the runs of the original
block's stored column, and gives no shortcut to finding them. None of this is yet a
faster decoder. The tables were built offline and timed alone; building one and then using
it still takes more than twice as long as the shipped decoder's own walk, and the derived runs
do not make building cheaper.

[Section 1](#1-what-is-a-derived-bwt) works the idea by hand on the earlier post's example.
[Section 2](#2-why-is-it-a-bwt) proves it, and [section 3](#3-why-do-runs-matter) shows why
runs turn into savings. [Section 4](#4-does-it-pay-on-real-blocks) gives the measurements,
[section 5](#5-which-rows-begin-a-run) the theorem that names the runs, and
[section 6](#6-what-does-it-change-for-the-decoder) what remains.

## 1. What is a derived BWT?

The earlier post's toy example is the thirteen bytes *bananabandana*, cut just before every
occurrence of the two-letter string *an*. bzip2 sorts the text's thirteen rotations into
rows, numbered from 0, and the four rotations that begin with *an* sit next to each other, in rows 2 to 5,
because sorting puts everything that starts alike together. Those are the anchors.

Treat the text as a cycle, as bzip2's transform does, and the cuts split it into four
**return words**, each running from one *an* to just before the next: *an*, *anab*, *and*, and
*anab* again (the last one wraps round from the end of the text to its first letter). Give the
three distinct words single-letter names, in the order the post will justify in section 2:
A for *anab*, B for *an* and C for *and*. The text, read as words, is the four-letter cyclic
word BACA. That is the **derived text**.

Now sort the four rotations of BACA, exactly as bzip2 would sort a text: ABAC, ACAB, BACA,
CABA. Spell each one out in the original letters and they are, in the same order, the
rotations in rows 2, 3, 4 and 5 of the original block. ABAC is *anab·an·anab·and*, which is
row 2's *anabananaband*. The sorted rotations of the derived text are the anchor rows, one for
one.

<figure class="bf-fig">
<p class="bf-title">The anchors of bananabandana are the sorted rotations of the derived text BACA</p>
<svg viewBox="0 0 720 360" role="img" aria-label="Left: rows 2 to 5 of the sorted rotations of bananabandana, which begin with an. Middle: the same four rows written as rotations of the derived text over the words A = anab, B = an, C = and: ABAC, ACAB, BACA, CABA. Each row's first derived letter is the word it spells next. Right: where each row jumps. Rows 2 and 3 both spell A and jump to rows 4 and 5, side by side, one band. Row 4 spells B and jumps to row 3. Row 5 spells C and jumps to row 2. Four anchors need three bands."><text class="bf-t-strong" x="20" y="28">Anchor rows (begin with “an”)</text><text class="bf-t-strong" x="300" y="28">As derived rotations</text><text class="bf-t-strong" x="500" y="28">Spell, then jump</text><rect class="bf-cell-hi" x="16" y="52" width="250" height="68" rx="4"/><text class="bf-ts" x="26" y="74">2  anab·an·anab·and</text><text class="bf-ts" x="26" y="108">3  anab·and·an·anab</text><rect class="bf-card" x="16" y="128" width="250" height="34" rx="4"/><text class="bf-ts" x="26" y="150">4  an·anab·and·anab</text><rect class="bf-card" x="16" y="170" width="250" height="34" rx="4"/><text class="bf-ts" x="26" y="192">5  and·anab·an·anab</text><text class="bf-t" x="300" y="74"><tspan class="bf-t-strong">A</tspan>BAC</text><text class="bf-t" x="300" y="108"><tspan class="bf-t-strong">A</tspan>CAB</text><text class="bf-t" x="300" y="150"><tspan class="bf-t-strong">B</tspan>ACA</text><text class="bf-t" x="300" y="192"><tspan class="bf-t-strong">C</tspan>ABA</text><text class="bf-ts" x="500" y="74">row 2: spell anab → 4</text><text class="bf-ts" x="500" y="108">row 3: spell anab → 5</text><text class="bf-ts" x="500" y="150">row 4: spell an → 3</text><text class="bf-ts" x="500" y="192">row 5: spell and → 2</text><text class="bf-ttiny" x="500" y="126">rows 2, 3 → 4, 5: one band, each moved down two</text><line class="bf-rule" x1="20" y1="226" x2="700" y2="226"/><text class="bf-t-strong" x="20" y="252">Word names, in the order of each word followed by “an”</text><text class="bf-ts" x="20" y="276">A = anab (anaban) · B = an (anan) · C = and (andan)</text><text class="bf-t-strong" x="20" y="310">Derived text BACA · its last column, rows 2–5: C B A A</text><text class="bf-ts" x="20" y="334">The A's are adjacent at rows 4, 5, so the two rows starting with A land there together.</text></svg>
<figcaption>Conceptual example, worked by hand and checked by a short script. The highlighted rows share a word and jump to neighbouring rows, so a table that stores one entry per band needs three entries for four anchors.</figcaption>
</figure>

The jumps line up too. Start at row 4, which reads BACA: its first word is B, *an*, so the
walk spells *an* and arrives at row 3, whose rotation ACAB starts one word later. Every
jump in the return table is "drop the first derived letter and find the rotation
that remains". In a BWT that move has a name: it is the forward step of the inverse
transform on the derived text. So the return table is not merely like a BWT inversion; it is
one, on a text a quarter the length of the original in this toy, and about a thirty-seventh
of the length on the Wikidata blocks.

The figure's last line gives the property this post is about. The **last column** of the
derived transform, the letter just before each sorted rotation, is C, B, A, A for rows
2 to 5. The rows that start with A, rows 2 and 3, must jump to the rows whose last letter is A,
because those are the rotations that word A precedes. Those two A's sit side by side, in rows
4 and 5, so rows 2 and 3 land next to each other and in the same order. One entry, "rows 2 and 3 spell *anab* and move down two rows",
replaces two.

## 2. Why is it a BWT?

The derived-BWT theorem says three things. Let $w$ be a string that occurs $k \ge 2$ times in
a cyclic text $T$ that is not a repetition of a shorter text, let $r_1, \dots, r_k$ be its
return words, and order the words by comparing each one followed by $w$, that is
$r_i w$. Write $D$ for the derived text over these words. Then:

1. the rows of $T$'s sorted matrix that begin with $w$ are, in order, the rows of $D$'s
   sorted matrix;
2. the first return of the walk to those rows is the inverse transform's step on $D$;
3. the word spelled along the way is the derived letter at that row.

The order of the words is the one subtle choice. In the toy, *an* alone sorts before
*anab*, yet the toy names *anab* A and *an* B, because *anaban* sorts before *anan*. Each word
is compared together with the *an* that follows it, since that is what the rotations
actually contain.

The proof turns on one observation. The extended words $r_i w$ form a **prefix code**: no
one of them is the start of another. If $r w$ were a proper prefix of $r' w$, the string $w$
would occur inside $r' w$ before its end, and $r'$ would have stopped there. Now take two
anchor rotations that begin with different words. Because neither extended word is a prefix
of the other, they differ at some letter inside the shorter one. That letter decides the
comparison of the two rotations, and it is the same letter that decides the comparison of the
two extended words, which is how the derived letters were ordered. When the two rotations
begin with the same word, both continue with the next word, and the argument repeats. The
order of the anchor rows is therefore the order of the derived rotations. The jumps follow,
because moving one word along the text is moving one letter along the derived text.

<aside class="il-gloss" markdown>

**The derived text of a derived text** is again a derived text of the original: choosing a
longer context inside the derived text picks out a subset of the same rows, and its words are
concatenations of the first level's words. Derivation also stays inside the theorem's
hypothesis, since a derived text repeats with a shorter period only when the original does.
These facts, with the theorem itself, were checked by machine on a few thousand random cyclic
texts before any decoder measurement was planned.

</aside>

The theorem also says what is *not* new. mibz2's shipped shortcut table, the [Open
kernel](2026-11-19-open-returns.md), also keeps a subset of rows and stores their returns,
but it chooses rows by the shape of the last column (rows in short runs there), not by what
their text begins with. A 75-row counterexample shows that Open's returns need not be the
inverse transform of any derived text: one word's destinations are not contiguous, which a BWT
forbids. Choosing anchors by a shared prefix is what makes the returns a BWT.

## 3. Why do runs matter?

The step of an inverse BWT has a property that every implementation exploits. Take the rows
in sorted order and look at their last letters, the column the transform stores. Two
neighbouring rows with the same last letter step back to two neighbouring rows: both
rotations gain the same first letter, so they stay adjacent in the sort. Each **run** of equal
last letters therefore moves as a single block, with every row shifted by the same amount.
The forward step mirrors it. Rows that begin with the same letter go, in order, to the places
where that letter appears in the last column, so a stretch of them lands on adjacent rows
exactly when those occurrences form a run.

In the derived BWT the letters are whole words, so a run means a set of adjacent anchors that
spell the same word and jump to adjacent anchors. We call each such set a **band**. A table
can store one entry per band, holding the word and the shift, and nothing per anchor except a
way to find the anchor's band. That is a counting question, known in the literature on
compressed indexes as a **rank** query: how many bands start at or before this anchor? In the
experiment it is answered with one byte per anchor, numbering its band among the bands that
start in its group of 256 anchors, plus a four-byte count of earlier bands for every group. Finding a jump takes two dependent memory reads: the group's
count and the anchor's byte, which can be fetched together, then the band's entry.

How much that saves depends on how clustered the derived column is, and that is an empirical
question about real text. Repetitive data favours it: the anchors that share a word are often
followed by the same text, and rows that agree on what follows sit next to each other in the
sort. On the 116 Wikidata blocks the 2.83 million anchors fall into 741 thousand bands, a
quarter as many, with a mean of 3.8 anchors per band. About three anchors in four need no
destination of their own.

<figure class="bf-fig">
<p class="bf-title">Bytes per anchor for the jump part of the table, 116 Wikidata blocks</p>
<svg viewBox="0 0 720 240" role="img" aria-label="Horizontal bars of jump bytes per anchor. Four-byte packed table: 4.0 bytes, 11.3 MB. Bands with a byte per anchor: 2.06 bytes, 5.85 MB. Bands with a bit-packed index: 1.24 bytes, 3.50 MB. Wavelet matrix, binary: 2.28 bytes, 6.44 MB."><line class="bf-rule" x1="260" y1="34" x2="260" y2="196"/><text class="bf-t" x="250" y="56" text-anchor="end">Four bytes per anchor (control)</text><rect class="bf-card" x="260" y="40" width="380" height="24" rx="3"/><text class="bf-ts" x="648" y="57">11.3 MB</text><text class="bf-t-strong" x="250" y="96" text-anchor="end">Bands, a byte per anchor</text><rect class="bf-card-hi" x="260" y="80" width="196" height="24" rx="3"/><text class="bf-ts" x="464" y="97">5.85 MB · passed</text><text class="bf-t" x="250" y="136" text-anchor="end">Bands, bit-packed index</text><rect class="bf-slot" x="260" y="120" width="118" height="24" rx="3"/><text class="bf-ts" x="386" y="137">3.50 MB · slow warm</text><text class="bf-t" x="250" y="176" text-anchor="end">Wavelet matrix (binary), no bands</text><rect class="bf-slot" x="260" y="160" width="216" height="24" rx="3"/><text class="bf-ts" x="484" y="177">6.44 MB · 41–101× slower</text><line class="bf-rule" x1="260" y1="208" x2="640" y2="208"/><text class="bf-ttiny" x="260" y="226">0</text><text class="bf-ttiny" x="450" y="226" text-anchor="middle">2 bytes</text><text class="bf-ttiny" x="640" y="226" text-anchor="middle">4 bytes per anchor</text></svg>
<figcaption>Measured sizes of the jump structures alone; the shared dictionary of word spellings, 25.5 MB, is the same for every table and is not drawn. The speed notes summarise section 4.</figcaption>
</figure>

## 4. Does it pay on real blocks?

Before the run we fixed what would count as a win: the jump structure had to be at most
three quarters the size of the four-byte table, and no more than a quarter slower to use, in
every timing condition whose control was steady enough to be valid. Everything else was held
fixed: the same 116 held-out Wikidata blocks (104 MB of output), the same anchors, the same
words and the same shared dictionary of word spellings. Every table was checked byte for byte
against mibz2's decoder on every block, and on fifteen hand-built blocks covering the awkward
cases, including texts that repeat and blocks with several cycles.

The timings measure only the step that uses a prebuilt table: following the jumps and copying
the words. They were taken on one core of a two-processor cloud virtual machine (an Intel Xeon
at 2.3 GHz), each the median of seven interleaved repeats. "Warm" means the table was already
in the caches; "cold" means 64 MB of other data had been read first to evict it. Two builds
were timed: generic x86-64 code, and code compiled for the machine's own processor.

| Jump structure | Size (MB) | Warm, generic | Cold, generic | Warm, native | Cold, native |
| --- | ---: | ---: | ---: | ---: | ---: |
| Four bytes per anchor (control) | 11.33 | 21.4 ms | 40.5 ms | 21.0 ms | 41.2 ms |
| Bands, a byte per anchor | 5.85 | 25.9 ms | 38.9 ms | 24.5 ms | 38.2 ms |
| Ratio to the control | 0.52× | 1.21× | 0.96× | 1.17× | 0.93× |

All four conditions were valid, and the banded table met both limits in all four. When the
caches start cold it is faster than the control: by 4% with generic code, where six of the
seven paired repeats favoured it, and by 7% with native code, where all seven did and the two
tables' ranges did not overlap. When the caches start warm, so that every read of the
four-byte table is cheap, the extra dependent read costs 17% to 21%. The whole table,
dictionary included, falls from 36.8 MB to 31.3 MB, 15% less, because the spellings are most
of it.

The other arms of the experiment explain where the win comes from. A structure that stores
each band's index in packed bits rather than a byte per anchor is smaller still, 3.5 MB, and
was the fastest of all with native code and cold caches, but counting bits without the
processor's population-count instruction made it 82% slower than the control in the warm
generic condition, so it failed. Walking backwards instead of forwards through the derived
column is equally exact and the same size, but slower in every condition.

The instructive failure is the textbook answer. A **wavelet matrix** stores a sequence over a
large alphabet as a stack of bit layers and answers "which is the $j$-th occurrence of this
word?" without any band structure, which is all the forward step needs. All four wavelet
variants met the size limit, at roughly half the control's bytes, but each jump became a
chain of 4 to 26 dependent reads through the layers, and they ran 4.5 to 101 times slower than
the control. Half the bytes alone are worth nothing if each jump costs a dozen trips to
memory. The pass comes from the runs: three jumps in four are absorbed into a band whose
entry is already in hand.

## 5. Which rows begin a run?

A band ends wherever two neighbouring anchors stop agreeing, and the number of bands decides
the table's size. A second theorem says exactly where those ends come from, in terms of the
original block alone.

Start from the property in section 3, applied to the original column rather than the derived
one. A pair of neighbouring rows whose last letters agree steps back to another pair of
neighbouring rows. Follow such a pair backwards through the text and it stays together for as
long as the two rows keep sharing their last letter, reading the same letters as it goes. It
separates only at a pair whose last letters differ, which is a boundary between two runs of
the block's stored column. Every pair of neighbouring rows lies on exactly one such path,
and every path, followed backwards, ends at one run boundary.

Two neighbouring anchors share their return word exactly when their pair, followed backwards,
reaches another pair of anchors before it reaches a boundary. So a pair of anchors is the end
of a band exactly when it is the last anchor pair on its path before the boundary. Now read
each path the other way, starting at its boundary and moving forwards through the text: the
end of a band is the first anchor pair the path meets. Each run boundary of the original
column therefore produces at most one band end, and every band end comes from one. A
stretch of anchors with $b$ band ends between its rows has $b + 1$ bands, which gives the
count:

$$
r_D(w) - 1 \;=\; \#\{\text{run boundaries of } L \text{ whose path first enters the rows beginning with } w\},
$$

where $L$ is the block's stored column and $r_D(w)$ the number of bands. The derived table
therefore never has more bands than the original column has runs.

The statement was checked on every string of up to fourteen letters over two symbols and up to
nine over three, with every context of up to three letters: 879,779 cases, including blocks
with several cycles and texts that repeat, with no failure. On the 116 Wikidata blocks the
first hits match the directly computed band ends row for row.

The census on those blocks is sharply divided. Only one run boundary in ten, 9.9% of 7.5
million, has a path that reaches the three-byte anchors, but those paths are long, 127 steps
on average, and together they hold nine tenths of all the neighbouring pairs in the block.
The other paths die after one or two steps. It is tempting to build the derived column by
walking those paths, starting from every run boundary. Before counting, we set a limit for
such a constructor to be worth building: a quarter of a step per row of the block. Walking
the paths and then spelling each band's word costs about half a step per row, twice that. Nor can any rule that looks only at a window around a boundary decide whether its
path will hit: small families of blocks show the answer flipping when one letter at the far
end of the block changes.

## 6. What does it change for the decoder?

The chain of the argument is short. Anchors chosen by a shared prefix sort exactly like the
rotations of a shorter text whose letters are the block's return words. The return table is
that text's inverse transform, so its jumps come in runs, and a table that stores runs halves
the bytes spent on jumping and, on these blocks, uses them as fast or faster when caches are
cold. The runs themselves are the original column's run boundaries that lead into the
anchors.

The measurements concern a prebuilt table on virtual machines, not the decoder. To be used,
a table must be built inside the decoder for every block, and building is where the trigram
tables still lose. The best builder we have, which induces the bands from the last column's
runs, already produces the derived column's runs exactly, apart from an extra band for the
block's starting row and, in one block of the 116, two more. Writing the banded table directly from it therefore costs nothing
extra, but it also saves nothing. That builder starts from all of the column's runs and
eliminates the rows that are not anchors, folding the letters read through them into the words
of the bands that remain; that elimination is most of the build, and the four-byte stores the
bands replace were never a material share. Built
and used together, the banded table still took about two and a half times as long as the
shipped four-lane Open kernel, in runs whose noise made every timing condition invalid as
evidence.

The question the theorems leave open is therefore a construction question: can the block's
derived column, or just its run boundaries, be obtained without visiting the rows outside the
anchors? Ten percent of the original column's run boundaries name all the bands, but finding
which ten percent appears to need global information. The same mathematics applies wherever a
decoder keeps the rows that share a prefix, at any context length.

It also composes exactly, which is what makes that construction question the only expensive
one. Cut the derived text again, at a string of its own letters, and the result is the derived
BWT of the original block at the corresponding longer string: the same rows, in the same order,
with the same jumps and words. A longer context can therefore be reached from a shorter one by
working on the shorter context's anchors alone, so a chain of ever longer contexts costs one
pass over the block's rows for the first level and only the previous level's anchors for each
level after it. A string that stops partway through a word still gives a derived BWT inside the
parent's, provided the parent keeps its dictionary of words, and all of these statements hold
for bzip2's exact conventions: blocks that repeat a shorter text, sorts of several cycles, and
the row that marks where the text starts. They were proved and checked exhaustively on small
alphabets. The first derived column is the one that has to come from the whole block.

[Derived BWTs compose into a tree of contexts](2026-12-06-derived-bwts-compose.md) works these results through on the same example.

[Taking a BWT apart is reversible on two letters and lossy on three](2026-12-08-taking-a-bwt-apart.md) asks what the whole family of derived columns forgets about the block.

[The return boundary](2026-12-08-the-return-boundary.md) gives the exact rule that decides each derived column, from where neighbouring rows stop sharing a return word.

---

**Sources:**

- [Derived-column routing: receipt](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/frontier/atlas/products/2026-12-06-derived-column-routing.md) and [frozen registration](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/research/permutation-product-probes/derived-column-routing/registration.md), with the probe's code and raw timings in [its directory](https://github.com/lmmx/mibz2/tree/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/research/permutation-product-probes/derived-column-routing).
- [Derived-column runs named by run boundaries: receipt](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md) and [investigation record with proof](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/research/permutation-product-probes/irreducible-chain-derived-runs/INVESTIGATION.md).
- [Constructor receipt: the banded table written from band induction](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md).
- [The derived-BWT theorem, its proof and the Open counterexample](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md), in the research journal, with [the discussion that produced it](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md) and [the note on derived texts of derived texts](https://github.com/lmmx/mibz2/blob/8b92d63aa5f0a34e06c866b4abdf9f1526fada17/docs/journal/2026-12-05-algebra-of-computational-structures/family-of-derived-bwts-discussion.md).
- Composition, strings cut partway through a word and bzip2's conventions: [the note on composition and branching](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md) and [the note on extended derived BWTs and the primary index](https://github.com/lmmx/mibz2/blob/47e459fffca0d3922de8b54babe964de285439f2/docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md).
- [Cutting repetitive text at its commonest three bytes](2026-12-02-cutting-repetitive-text-at-its-commonest-three-bytes.md), the earlier post on the three-byte anchors and their tables.
