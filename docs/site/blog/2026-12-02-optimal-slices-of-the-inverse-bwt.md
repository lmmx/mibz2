---
title: "Optimal slices of the inverse BWT, found fast and exactly"
image: assets/social/blog-2026-12-02-optimal-slices-of-the-inverse-bwt.png
description: "The slice cost that keeps the walk inside each slice provably suits a fast exact solver, whose best slices find a block's digits and whitespace unprompted."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Optimal slices of the inverse BWT, found fast and exactly

The slice cost that keeps the walk inside each slice provably suits a fast exact solver, whose best slices find a block's digits and whitespace unprompted.
{: .post-dek }

2 December 2026 · 11 min read · [Research result](#6-where-this-stands-and-what-comes-next)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

To undo the [Burrows–Wheeler transform](https://en.wikipedia.org/wiki/Burrows%E2%80%93Wheeler_transform)
(BWT), a bzip2 decoder walks a chain through each block. It starts at one row of the block's
sorted table of rotations, emits a byte, jumps to the row that holds the next rotation, and
repeats, once for each of up to 900,000 bytes. We call that jump the **next-row map**: a
permutation $p$ of the block's rows. mibz2 stores it as a table of four-byte entries, about
3.6 MB for a full block, and the walk reads it in an order that looks random to the
processor's caches, which hold far less than that. [An earlier
post](2026-11-01-inverse-bwt-memory-interference.md) measured what those cache misses cost.

**This post is about cutting that map into slices**: contiguous ranges of rows, chosen so
that something useful is true inside each one. A slice might be meant to fit in a cache, to
need only a short lookup directory, or to keep the walk inside it for as long as possible.
Choosing the best cuts is a classic optimisation, and for a whole block the obvious exact
method is far too slow. A recent paper on near-Monge dynamic programming offered a fast exact
method, provided the cost of a slice has a particular structure. We asked which of ten
natural slice costs have it.

**What we found.** Three of the ten have the structure perfectly. Two more break it only in a
sparse, predictable set of places, which the fast method tolerates. One of those two scores a
slice by how many of the walk's steps stay inside it, and for that cost we proved the
breakage is always smaller than twice the number of pieces the map is made of. An exact
solver built on that proof slices a whole 900,000-row block in under 1.2 seconds,
where the textbook method would take tens of billions of steps. Its optimal slices, found
with no knowledge of the alphabet, turn out to be the block's digits, its whitespace and its
lowercase letters, and they keep the walk inside them three to five times more often than
chance. The other costs break the structure densely, so no such shortcut applies to them.

[Section 1](#1-why-the-map-comes-in-bands) recaps why the map comes in bands.
[Section 2](#2-what-makes-slicing-fast) states the condition that makes slicing fast, on a
seven-row example. [Section 3](#3-which-costs-have-the-structure) gives the census of the ten
costs. [Section 4](#4-why-the-locality-cost-is-always-sparse) proves the bound for the
locality cost, [section 5](#5-what-the-optimal-slices-find) shows what its optimal slices
find, and [section 6](#6-where-this-stands-and-what-comes-next) says what is and is not yet
known.

## 1. Why the map comes in bands

The rows of the sorted table are in order of the rotations they hold, so every row whose
rotation begins with the digit 0 comes before every row beginning with 1, and so on through
the byte values. A contiguous range of rows is therefore a range of first bytes: all the
rotations that start with a digit, say.

[The post on inverse-BWT navigation](2026-11-08-inverse-bwt-navigation.md#2-why-does-every-run-give-one-shift)
showed that the next-row map is not an arbitrary permutation. Over a run of equal bytes in the
transformed block, consecutive rows jump to consecutive rows: if row $i$ goes to row $d$, then
row $i+1$ goes to row $d+1$. So the map is a sequence of **bands**, maximal ranges of rows
$[s_t, s_{t+1})$ on which $p(x) = d_t + (x - s_t)$. A block has far fewer bands than rows. A 900,000-row block of a Wikidata JSON dump, which
compresses well, has 66,401 bands. Blocks of Markdown, Rust source and repository JSON, which
compress less well, have between 256,000 and 375,000. Every slicing in this post cuts only between bands, so the problem has $B$ items, the
bands, rather than $n$ rows.

## 2. What makes slicing fast

Suppose each slice of consecutive bands, from band $i$ up to but not including band $j$, has
a cost $C(i, j)$. The best way to cut bands $0$ to $v$ is found by trying every position $u$
for the last cut:

$$F[v] = \min_{0 \le u < v} \bigl( F[u] + C(u, v) \bigr).$$

This dynamic program is exact, and it does about $B^2/2$ steps. At 375,000 bands that is
about 70 billion, too many to run for every block.

A large family of faster methods depends on the **Monge condition**. Take four slices: an
outer one, a slice nested inside it, and two that overlap. The condition says that the outer
and nested pair never cost less than the overlapping pair:

$$C(i, j{+}1) + C(i{+}1, j) \;\ge\; C(i, j) + C(i{+}1, j{+}1).$$

When this holds everywhere, the best last cut moves only forwards as $v$ grows, and the
search for it can be narrowed instead of repeated. Each test of the inequality that fails is
a **violation**. Yanqiao Chen's paper on dynamic programming with few violations of the
Monge inequalities[^chen] shows that if a cost is a Monge cost minus $r$ simple rewards, each
of which breaks the inequality in one place, the exact answer still takes only about
$(B + r)\log^3 B$ steps. So the question for any slice cost is how many violations it has:
none, a number proportional to $B$, or a fixed share of all $B^2/2$ tests.

A small example shows how a reasonable cost can fail. Suppose each slice gets a directory of
its band starts, searched by binary search, so a lookup costs about $\log_2$ of the number of
bands plus one, and a slice's cost is its rows times that. Take three bands of widths 1, 5
and 1:

<figure class="bf-fig">
<p class="bf-title">One Monge test on seven rows, and how a wider middle band breaks it</p>
<svg viewBox="0 0 720 250" role="img" aria-label="Two toy blocks scored by the binary-search cost, rows times log of bands plus one. Widths 1, 5, 1: the outer and inner pieces cost 19.00, the two overlapping pieces 19.02, a difference of minus 0.020, a violation. Widths 1, 4, 1: 16.00 against 15.85, plus 0.150, no violation."><text x="70" y="40" text-anchor="end" class="bf-ts"></text><rect x="80" y="20" width="31" height="28" rx="3" class="bf-card"/><text x="95.5" y="39" text-anchor="middle" class="bf-t">1</text><rect x="114" y="20" width="167" height="28" rx="3" class="bf-card-hi"/><text x="197.5" y="39" text-anchor="middle" class="bf-t">5</text><rect x="284" y="20" width="31" height="28" rx="3" class="bf-card"/><text x="299.5" y="39" text-anchor="middle" class="bf-t">1</text><text x="80" y="14" text-anchor="start" class="bf-ts">bands of widths 1, 5, 1 (7 rows)</text><text x="80" y="78" text-anchor="start" class="bf-t-strong bf-ts">outer + inner</text><rect x="80" y="86" width="235" height="12" rx="3" class="bf-slot"/><text x="323" y="97" text-anchor="start" class="bf-ttiny">all 3: 7 × log₂4 = 14.00</text><rect x="114" y="102" width="167" height="12" rx="3" class="bf-slot"/><text x="289" y="113" text-anchor="start" class="bf-ttiny">middle: 5 × log₂2 = 5.00</text><text x="80" y="144" text-anchor="start" class="bf-t-strong bf-ts">two overlapping</text><rect x="80" y="152" width="201" height="12" rx="3" class="bf-pill-ready"/><text x="289" y="163" text-anchor="start" class="bf-ttiny">first 2: 6 × log₂3 = 9.51</text><rect x="114" y="168" width="201" height="12" rx="3" class="bf-pill-ready"/><text x="323" y="179" text-anchor="start" class="bf-ttiny">last 2: 6 × log₂3 = 9.51</text><text x="80" y="210" text-anchor="start" class="bf-t">19.00 − 19.02 = -0.020: violates Monge</text><text x="410" y="40" text-anchor="end" class="bf-ts"></text><rect x="420" y="20" width="35" height="28" rx="3" class="bf-card"/><text x="437.5" y="39" text-anchor="middle" class="bf-t">1</text><rect x="458" y="20" width="149" height="28" rx="3" class="bf-card-hi"/><text x="532.5" y="39" text-anchor="middle" class="bf-t">4</text><rect x="610" y="20" width="35" height="28" rx="3" class="bf-card"/><text x="627.5" y="39" text-anchor="middle" class="bf-t">1</text><text x="420" y="14" text-anchor="start" class="bf-ts">bands of widths 1, 4, 1 (6 rows)</text><text x="420" y="78" text-anchor="start" class="bf-t-strong bf-ts">outer + inner</text><rect x="420" y="86" width="225" height="12" rx="3" class="bf-slot"/><text x="653" y="97" text-anchor="start" class="bf-ttiny">all 3: 6 × log₂4 = 12.00</text><rect x="458" y="102" width="149" height="12" rx="3" class="bf-slot"/><text x="615" y="113" text-anchor="start" class="bf-ttiny">middle: 4 × log₂2 = 4.00</text><text x="420" y="144" text-anchor="start" class="bf-t-strong bf-ts">two overlapping</text><rect x="420" y="152" width="187" height="12" rx="3" class="bf-pill-ready"/><text x="615" y="163" text-anchor="start" class="bf-ttiny">first 2: 5 × log₂3 = 7.92</text><rect x="458" y="168" width="187" height="12" rx="3" class="bf-pill-ready"/><text x="653" y="179" text-anchor="start" class="bf-ttiny">last 2: 5 × log₂3 = 7.92</text><text x="420" y="210" text-anchor="start" class="bf-t">16.00 − 15.85 = +0.150: obeys Monge</text></svg>
<figcaption>The binary-search cost, rows × log₂(bands + 1), on two toy blocks. With a middle
band of width 5, the outer and nested slices cost 0.020 less than the overlapping pair, so the
inequality fails; with width 4 it holds. Worked by hand; the census found exactly this case as
the smallest violation.</figcaption>
</figure>

The wide middle band is counted once in the nested pair but twice in the overlapping pair,
and the logarithm grows too slowly to make up the difference. Real BWT bands have exactly
this shape: a few very wide bands among many narrow ones.

## 3. Which costs have the structure?

We wrote down ten slice costs that a decoder might plausibly want to minimise and counted
their violations exactly, in integer or exact rational arithmetic, on real bands from four
corpora and on four synthetic permutations. The costs fall into four groups.

**Exactly Monge.** A slice's rows times its number of bands (the cost of scanning a directory
linearly), its rows squared, and the variance of its band starts never violate the inequality.
For the first two the proof is one line of algebra: the difference between the two sides is
the sum, or twice the product, of two band widths, which are positive.

**Sparse.** Two costs violate it, but sparsely. The binary-search cost with the logarithm
rounded up to a whole number of comparisons fails exactly the tests whose two overlapping
slices hold a power-of-two number of bands, whatever the data. That is about $N\log N$
failures among $N^2/2$ tests, or 1.6% at 1,024 bands. The locality cost, which section 4 takes up, fails 0.0007% to 0.019% of
tests on real blocks.

**Dense.** The unrounded binary-search cost of the example above and the squared error of a
straight-line fit to the band starts fail a fixed share of all tests on real blocks: 11% to 69% for the first, depending on
corpus and direction of the map, and 29% to 45% for the second. For the line fit, a single merged pair of bands in an
otherwise uniform synthetic map was enough to make 31% of tests fail. The worst-case error of
a straight-line fit sits between the groups, failing 1% to 3% of tests. It has no sparse
certificate, though, and fails already on four bands of widths 1, 2, 1 and 1.

**Reversed.** Two costs that count what a slice's image touches (how many distinct
destinations, and how many separate pieces its image falls into) satisfy the inequality with
the sign reversed, everywhere. That structure suits a different family of problems, not this
minimisation.

<figure class="bf-fig">
<p class="bf-title">Share of Monge tests each cost fails, on a Wikidata block</p>
<svg viewBox="0 0 720 310" role="img" aria-label="Violation shares on a Wikidata block, 1,024 bands. Three costs never violate. Squared span minus kept transitions: 0.0009 percent. Binary-search cost rounded up: 1.568 percent. Straight-line fit worst error: 3.0 percent at 256 bands. Straight-line fit squared error: 45 percent. Binary-search cost unrounded: 69 percent."><line x1="300" y1="20" x2="300" y2="260" class="bf-rule"/><text x="300.0" y="278" text-anchor="middle" class="bf-ttiny">0.0001%</text><line x1="350" y1="20" x2="350" y2="260" class="bf-rule"/><text x="350.0" y="278" text-anchor="middle" class="bf-ttiny">0.001%</text><line x1="400" y1="20" x2="400" y2="260" class="bf-rule"/><text x="400.0" y="278" text-anchor="middle" class="bf-ttiny">0.01%</text><line x1="450" y1="20" x2="450" y2="260" class="bf-rule"/><text x="450.0" y="278" text-anchor="middle" class="bf-ttiny">0.1%</text><line x1="500" y1="20" x2="500" y2="260" class="bf-rule"/><text x="500.0" y="278" text-anchor="middle" class="bf-ttiny">1%</text><line x1="550" y1="20" x2="550" y2="260" class="bf-rule"/><text x="550.0" y="278" text-anchor="middle" class="bf-ttiny">10%</text><line x1="600" y1="20" x2="600" y2="260" class="bf-rule"/><text x="600.0" y="278" text-anchor="middle" class="bf-ttiny">100%</text><text x="290" y="38" text-anchor="end" class="bf-ts">span × bands (linear directory)</text><circle cx="300" cy="33" r="5" class="bf-pill-ready"/><text x="312" y="38" text-anchor="start" class="bf-ttiny">none, ever</text><text x="712" y="38" text-anchor="end" class="bf-ttiny">exact Monge</text><text x="290" y="68" text-anchor="end" class="bf-ts">squared span</text><circle cx="300" cy="63" r="5" class="bf-pill-ready"/><text x="312" y="68" text-anchor="start" class="bf-ttiny">none, ever</text><text x="712" y="68" text-anchor="end" class="bf-ttiny">exact Monge</text><text x="290" y="98" text-anchor="end" class="bf-ts">variance of starts</text><circle cx="300" cy="93" r="5" class="bf-pill-ready"/><text x="312" y="98" text-anchor="start" class="bf-ttiny">none, ever</text><text x="712" y="98" text-anchor="end" class="bf-ttiny">exact Monge</text><text x="290" y="128" text-anchor="end" class="bf-ts">squared span − transitions kept</text><rect x="300" y="116" width="47.71212547196626" height="14" rx="3" class="bf-pill-ready"/><text x="353.71212547196626" y="127" text-anchor="start" class="bf-ttiny">0.0009%</text><text x="712" y="128" text-anchor="end" class="bf-ttiny">sparse, proved ≤ 2B</text><text x="290" y="158" text-anchor="end" class="bf-ts">span × ⌈log₂(bands+1)⌉</text><rect x="300" y="146" width="209.76730291742098" height="14" rx="3" class="bf-pill-ready"/><text x="515.7673029174209" y="157" text-anchor="start" class="bf-ttiny">1.568%</text><text x="712" y="158" text-anchor="end" class="bf-ttiny">sparse, N log N</text><text x="290" y="188" text-anchor="end" class="bf-ts">straight-line fit, worst error</text><rect x="300" y="176" width="224.16509761790837" height="14" rx="3" class="bf-pill-ready"/><text x="530.1650976179084" y="187" text-anchor="start" class="bf-ttiny">3.043%</text><text x="712" y="188" text-anchor="end" class="bf-ttiny">intermediate (N = 256)</text><text x="290" y="218" text-anchor="end" class="bf-ts">straight-line fit, squared error</text><rect x="300" y="206" width="282.66062568876714" height="14" rx="3" class="bf-card-hi"/><text x="588.6606256887671" y="217" text-anchor="start" class="bf-ttiny">45%</text><text x="712" y="218" text-anchor="end" class="bf-ttiny">dense</text><text x="290" y="248" text-anchor="end" class="bf-ts">span × log₂(bands+1)</text><rect x="300" y="236" width="291.9267135255934" height="14" rx="3" class="bf-card-hi"/><text x="597.9267135255934" y="247" text-anchor="start" class="bf-ttiny">68.95%</text><text x="712" y="248" text-anchor="end" class="bf-ttiny">dense</text><text x="450" y="298" text-anchor="middle" class="bf-ttiny">share of tests that fail the Monge inequality (log scale), 1,024 bands of real text</text></svg>
<figcaption>Measured exactly on the first 1,024 bands of a Wikidata block's next-row map
(the straight-line worst-error cost on 256 bands, the largest its exact rational computation
reached). The other three corpora fall in the same groups, with the ranges given in the
text.</figcaption>
</figure>

The dense group is a useful negative fact: costs built from the smooth logarithm or from a
least-squares line, which are natural choices for a lookup directory, cannot use these fast
exact methods on real BWT data.

## 4. Why the locality cost is always sparse

The cost that keeps the walk inside a slice is

$$C(u, v) = \gamma\,(s_v - s_u)^2 \;-\; \lambda \cdot W(u, v),$$

where $W(u, v)$ counts the steps of the walk that start and end inside the slice. The first
term charges for a slice's size, so the optimiser cannot simply take the whole block; the
second rewards it for each step of the walk it contains. The squared size is exactly Monge
(section 3). The reward is where violations come from, so the question is how many separate
rewards there are.

Each band's image $p(I_a)$ is a contiguous range of rows, and the images of all the bands
cover the rows exactly once, just as the bands themselves do. So there are two ways of cutting
the same line of $n$ rows into $B$ intervals: by bands, and by images of bands. Overlay the
two sets of cuts. Each piece of the overlay is a run of rows that lies in one band $b$ and in
the image of one band $a$: a group of steps that all go from band $a$ into band $b$, and that
a slice keeps exactly when it contains both $a$ and $b$. Two sets of $B-1$ interior cuts make
at most $2B-2$ cuts together, so the overlay has at most $2B - 1$ pieces.

<figure class="bf-fig">
<p class="bf-title">Bands, their images, and the overlaps between them</p>
<svg viewBox="0 0 720 205" role="img" aria-label="Twelve rows cut into four bands, and separately into the four bands' images. Overlaying the two sets of cuts gives seven pieces, each an overlap from one band's image into a band."><text x="80" y="39" text-anchor="end" class="bf-ts">bands</text><rect x="90" y="20" width="141" height="28" rx="3" class="bf-card"/><text x="162.0" y="39" text-anchor="middle" class="bf-t">b0</text><rect x="234" y="20" width="93" height="28" rx="3" class="bf-card"/><text x="282.0" y="39" text-anchor="middle" class="bf-t">b1</text><rect x="330" y="20" width="189" height="28" rx="3" class="bf-card"/><text x="426.0" y="39" text-anchor="middle" class="bf-t">b2</text><rect x="522" y="20" width="141" height="28" rx="3" class="bf-card"/><text x="594.0" y="39" text-anchor="middle" class="bf-t">b3</text><text x="80" y="89" text-anchor="end" class="bf-ts">images</text><rect x="90" y="70" width="189" height="28" rx="3" class="bf-slot"/><text x="186.0" y="89" text-anchor="middle" class="bf-t">p(b2)</text><rect x="282" y="70" width="141" height="28" rx="3" class="bf-slot"/><text x="354.0" y="89" text-anchor="middle" class="bf-t">p(b0)</text><rect x="426" y="70" width="141" height="28" rx="3" class="bf-slot"/><text x="498.0" y="89" text-anchor="middle" class="bf-t">p(b3)</text><rect x="570" y="70" width="93" height="28" rx="3" class="bf-slot"/><text x="618.0" y="89" text-anchor="middle" class="bf-t">p(b1)</text><text x="80" y="149" text-anchor="end" class="bf-ts">overlaps</text><rect x="90" y="130" width="141" height="28" rx="3" class="bf-pill-ready"/><text x="162.0" y="149" text-anchor="middle" class="bf-t">2→0</text><rect x="234" y="130" width="45" height="28" rx="3" class="bf-pill-ready"/><text x="258.0" y="149" text-anchor="middle" class="bf-t">2→1</text><rect x="282" y="130" width="45" height="28" rx="3" class="bf-pill-ready"/><text x="306.0" y="149" text-anchor="middle" class="bf-t">0→1</text><rect x="330" y="130" width="93" height="28" rx="3" class="bf-pill-ready"/><text x="378.0" y="149" text-anchor="middle" class="bf-t">0→2</text><rect x="426" y="130" width="93" height="28" rx="3" class="bf-pill-ready"/><text x="474.0" y="149" text-anchor="middle" class="bf-t">3→2</text><rect x="522" y="130" width="45" height="28" rx="3" class="bf-pill-ready"/><text x="546.0" y="149" text-anchor="middle" class="bf-t">3→3</text><rect x="570" y="130" width="93" height="28" rx="3" class="bf-pill-ready"/><text x="618.0" y="149" text-anchor="middle" class="bf-t">1→3</text><line x1="232.5" y1="14" x2="232.5" y2="164" class="bf-cut"/><line x1="280.5" y1="14" x2="280.5" y2="164" class="bf-cut"/><line x1="328.5" y1="14" x2="328.5" y2="164" class="bf-cut"/><line x1="424.5" y1="14" x2="424.5" y2="164" class="bf-cut"/><line x1="520.5" y1="14" x2="520.5" y2="164" class="bf-cut"/><line x1="568.5" y1="14" x2="568.5" y2="164" class="bf-cut"/><text x="90" y="190" text-anchor="start" class="bf-ts">4 bands and their 4 images share no cut, so the common refinement has 2 × 4 − 1 = 7 pieces: 7 overlaps.</text></svg>
<figcaption>Conceptual: twelve rows in four bands. Each overlap piece is a group of walk steps
from one band (the first number) into another (the second). However the bands are arranged,
there are at most 2B − 1 pieces, and fewer when cuts coincide.</figcaption>
</figure>

Each overlap between two different bands is one of Chen's simple rewards: the slice from $u$
to $v$ earns it exactly when $u \le \min(a, b)$ and $\max(a, b) < v$. So $r < 2B$ for every
permutation, every block and every choice of $\gamma$ and $\lambda$, and the fast exact
method always applies. On full real blocks there were 1.2 to 1.5 rewards per band. The
costs in the dense group have no such count, because their violations come from the band
widths themselves, as the seven-row example showed.

We implemented the method as a standalone solver in safe Rust, using exact 128-bit integer
arithmetic so that ties resolve exactly as in the textbook program. It reproduces that
program's answer and its chosen cuts on all 5,913 permutations of up to seven rows, on 500
seeded random instances and on real band windows, with no mismatch. On 4,096 real bands it was
19 to 37 times faster than the textbook program, depending on corpus and build. The textbook
program cannot reach full 900,000-row blocks at all. The solver took 0.16 to 0.19 s on a
Wikidata block of 66,401 bands, and 0.66 to 1.19 s on the denser corpora. It used about 230
bytes per band.
These timings come from a two-core cloud virtual machine, pinned to one core.

## 5. What the optimal slices find

We then solved 150 real blocks exactly, at several settings of the size penalty, and asked
how many of the walk's steps the optimal slices keep inside themselves. The fair comparison is
random mixing: if the walk's next row were chosen at random, a slice holding a fraction $f$ of
the rows would keep a fraction $f$ of its steps, so slices of the sizes found would keep the
sum of $f^2$ over the slices.

<figure class="bf-fig">
<p class="bf-title">Steps kept inside the optimal slices, against random mixing</p>
<svg viewBox="0 0 720 282" role="img" aria-label="Kept transitions against the random-mixing expectation for the same slab sizes. Wikidata 22.1 percent against 6.1, digits slab. Markdown 13.9 against 3.0. Rust source 21.0 against 3.9, whitespace slab. Repository JSON 26.3 against 5.6, digits slab."><line x1="200" y1="16" x2="200" y2="236" class="bf-rule"/><text x="200" y="254" text-anchor="middle" class="bf-ttiny">0%</text><line x1="340" y1="16" x2="340" y2="236" class="bf-rule"/><text x="340" y="254" text-anchor="middle" class="bf-ttiny">10%</text><line x1="480" y1="16" x2="480" y2="236" class="bf-rule"/><text x="480" y="254" text-anchor="middle" class="bf-ttiny">20%</text><line x1="620" y1="16" x2="620" y2="236" class="bf-rule"/><text x="620" y="254" text-anchor="middle" class="bf-ttiny">30%</text><text x="190" y="42" text-anchor="end" class="bf-ts">Wikidata JSON dump</text><rect x="200" y="24" width="309.82" height="14" rx="3" class="bf-card-hi"/><text x="515.8199999999999" y="35" text-anchor="start" class="bf-ttiny">22.1% kept</text><rect x="200" y="42" width="85.68" height="10" rx="3" class="bf-slot"/><text x="291.68" y="51" text-anchor="start" class="bf-ttiny">6.1% if mixed at random (3.6×)</text><text x="200" y="68" text-anchor="start" class="bf-ttiny">largest slab in the first block: '0'..'9', 146.5 KiB</text><text x="190" y="96" text-anchor="end" class="bf-ts">Markdown docs</text><rect x="200" y="78" width="194.17999999999998" height="14" rx="3" class="bf-card-hi"/><text x="400.17999999999995" y="89" text-anchor="start" class="bf-ttiny">13.9% kept</text><rect x="200" y="96" width="42.14" height="10" rx="3" class="bf-slot"/><text x="248.14" y="105" text-anchor="start" class="bf-ttiny">3.0% if mixed at random (4.6×)</text><text x="200" y="122" text-anchor="start" class="bf-ttiny">largest slab in the first block: 'o'..'r', 71.4 KiB</text><text x="190" y="150" text-anchor="end" class="bf-ts">Rust source</text><rect x="200" y="132" width="293.3" height="14" rx="3" class="bf-card-hi"/><text x="499.3" y="143" text-anchor="start" class="bf-ttiny">20.9% kept</text><rect x="200" y="150" width="53.9" height="10" rx="3" class="bf-slot"/><text x="259.9" y="159" text-anchor="start" class="bf-ttiny">3.9% if mixed at random (5.4×)</text><text x="200" y="176" text-anchor="start" class="bf-ttiny">largest slab in the first block: control bytes to space, 131.0 KiB</text><text x="190" y="204" text-anchor="end" class="bf-ts">repository JSON</text><rect x="200" y="186" width="368.2" height="14" rx="3" class="bf-card-hi"/><text x="574.2" y="197" text-anchor="start" class="bf-ttiny">26.3% kept</text><rect x="200" y="204" width="78.96" height="10" rx="3" class="bf-slot"/><text x="284.96" y="213" text-anchor="start" class="bf-ttiny">5.6% if mixed at random (4.7×)</text><text x="200" y="230" text-anchor="start" class="bf-ttiny">largest slab in the first block: '0'..'9', 133.5 KiB</text><text x="380" y="272" text-anchor="middle" class="bf-ttiny">share of next-row steps that stay inside their slab, average over each corpus's blocks</text></svg>
<figcaption>Measured on 116 Wikidata blocks, 13 Markdown, 10 Rust and 11 repository JSON
blocks, at the penalty setting whose largest slices span about 70 to 170 thousand rows. The
labels give the largest slice in each corpus's first block, as the range of first bytes it
covers.</figcaption>
</figure>

The optimum keeps 3.6 to 5.4 times more steps inside its slices than random mixing would. The
slices it finds are recognisable, though nothing told the solver what a byte means. On the
Wikidata dump and the repository JSON, the largest slice is the roughly 140,000 rows that
begin with a digit. Numbers are runs of digits, so once the walk is among rotations that start
with a digit, it tends to stay there. On the Rust source the largest slice is every row
that begins with a space, newline or other control byte, which is mostly indentation. With a
weaker size penalty the slices grow to cover the lowercase letters, about 400,000 rows, and
keep 65% to 74% of all steps.

**The large slices have a simpler explanation as well.** Cutting the block into two equal
halves keeps 61% to 74% of steps, about as many as the optimum's half-block slices, because
the halfway row falls among rotations beginning near the letter a, which already separates
lowercase letters from digits and punctuation. The exact optimum adds most at the smaller
scale, where slices of 70 to 170 thousand rows pick out the digits or the whitespace. It also
leaves many tiny slices beside the large ones; adding a fixed charge per slice, which keeps
the cost exactly Monge, would remove them.

## 6. Where this stands, and what comes next

This is a mathematical and structural result. The theorems are proved and checked
exhaustively on small permutations; the violation census and the locality measurements are
exact counts on real blocks; the solver timings come from a cloud virtual machine. Nothing here
is in mibz2's decoder, and no decoding speed is claimed: whether slices that keep the walk
inside them make the walk faster depends on how a decoder would use them, which has not been
built or measured.

The argument in brief:

1. The next-row map is a sequence of bands, far fewer than its rows.
2. Slicing it optimally is a dynamic program, and that program is fast when its cost is Monge
   or has few violations.
3. Of ten natural costs, the one that rewards keeping the walk inside a slice always has fewer
   than $2B$ violations, because two cuttings of one line into $B$ intervals overlap in fewer
   than $2B$ pieces.
4. So an exact solver slices a whole block in about a second, and its slices pick out the
   text's own character classes.

The next questions follow from that. One is whether a walk that keeps its current slice of
the table in the processor's second-level cache, or stores a slice like the digits in a more
compact form, decodes text faster. Another is whether the fixed per-slice charge produces
cleaner slices on the dense corpora, where the same structure is present but weaker. A third
is whether the overlap argument bounds other costs a decoder might want, since any cost that
rewards keeping pairs of bands together inherits it.

---

**Sources:**

- [The frozen registration](https://github.com/lmmx/mibz2/blob/8f813c76f66ce12dde300e81f0603983775c403d/research/permutation-product-probes/near-monge-partitions/registration.md): the theorems, the ten costs and the decision rules, fixed before any data.
- [The result record](https://github.com/lmmx/mibz2/blob/8f813c76f66ce12dde300e81f0603983775c403d/frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md): every count, timing and locality table, with a note on the convention used to count the rounded binary-search failures.
- [The solver and raw data](https://github.com/lmmx/mibz2/tree/8f813c76f66ce12dde300e81f0603983775c403d/research/permutation-product-probes/near-monge-partitions): the safe Rust crate, its verification stage, and the tab-separated results.
- [The research note that proposed this test](https://github.com/lmmx/mibz2/blob/8f813c76f66ce12dde300e81f0603983775c403d/docs/journal/2026-11-30-permutation-arxiv-leads/README.md), section 1.

[^chen]: Yanqiao Chen, *Min-Plus Products and Dynamic Programming with Few Violations of the Adjacent Monge Inequalities*, arXiv:2611.34733v1, 25 November 2026.
