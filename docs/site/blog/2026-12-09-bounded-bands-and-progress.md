---
title: "A band cap cannot guarantee recompression progress"
image: assets/social/blog-2026-12-09-bounded-bands-and-progress.png
description: "A two-band rotation can lose just one row per round; a guard on progress and fragmentation bounds the work of building shortcuts."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# A band cap cannot guarantee recompression progress

A two-band rotation can lose just one row per round; a guard on progress and fragmentation bounds the work of building shortcuts.
{: .post-dek }

9 December 2026 · 6 min read · [Research result](#what-this-establishes-for-a-decoder)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

A compressed description can stay small while the algorithm rebuilding it does almost no
useful work. Our study of inverse Burrows–Wheeler transforms gives a particularly small
example: a legal recompression schedule keeps only two bands, intervals whose rows share
one shift and one carried word. Yet it removes just one row each round. On a block of $n$ rows it takes $n-1$ rounds.

The constructive result is a guard that measures progress as well as fragmentation. It
permits some temporary growth, bounds the number of bands by five times the starting count,
and finishes in logarithmically many rounds. These are mathematical bounds on constructing
navigation information for a single-cycle row permutation. They are not a measured improvement to bzip2 decoding speed.

## What a band saves

The BWT sorts a block's cyclic rotations into rows. Inverting it follows a permutation of
those rows. Over a run of equal letters, neighbouring rows move by the same displacement.
A **band** is an interval of rows on which that displacement, and the information carried
by the move, stay constant.

For example, take the five-row map $0\to1$, $1\to2$, $2\to3$, $3\to4$, $4\to0$.
The first four arrows form one band: source rows zero through three, displacement plus one.
The last arrow forms another: source row four, displacement minus four. Two records describe
five arrows.

During recompression, an arrow can stand for a whole word of original steps. Replacing two
successive steps by one shortcut removes an intermediate row while retaining what those
steps spell. Now a band must agree on that **itinerary**, too: equal displacement alone is
not enough. Two shortcuts can land the same distance away while spelling different words.
The [earlier navigation post](2026-11-08-inverse-bwt-navigation.md) explains the original
one-step bands; the distinction becomes essential when we compose them.

## Two bands, one row of progress

Label the long band in the example $A$ and the wraparound band $B$. Following the cycle
spells $AAAAB$. Contract the pair just before the word ending in $B$, repeatedly:

| Round | Words carried by the surviving rows | Rows left | Bands |
| --- | --- | ---: | ---: |
| Start | $A, A, A, A, B$ | 5 | 2 |
| First | $A, A, A, AB$ | 4 | 2 |
| Second | $A, A, AAB$ | 3 | 2 |
| Third | $A, AAAB$ | 2 | 2 |
| Fourth | $AAAAB$ | 1 | 1 |

Each shortcut stores the concatenated word, so nothing is forgotten. Each round passes a
rule saying that the band count must not grow. Yet only one row disappears. Extending the
initial run of $A$ gives the same execution for any block length.

This is a counterexample to the **cap as a progress guarantee**, not a claim that every
band-neutral algorithm must choose this execution. A power rule can collapse repeated
$A$ steps together. More restrictive zero-growth policies have their own obstructions;
the journal also constructs a family requiring order $\sqrt n$ rounds just to remove half
the rows under its zero-growth stretch rule. The simple rotation isolates the logical
mistake without needing that larger construction: limiting today's representation does
not limit how often it must be scanned.

If round $t$ scans $d_t$ bands, the relevant construction work is proportional to
$W=\sum_t d_t$, not just the largest $d_t$. Two records scanned a million times still cost
a million rounds.

## A guard that pays for progress and repairs boundaries

The guarded builder tracks two quantities. One is the number $N$ of rows still alive. The
other is the **fringe** $F$: among pairs of originally adjacent rows, how many have exactly
one row still alive? Deleting a row can create a fringe; deleting the remaining neighbour
can retire it. This records the fragmentation that deletions leave behind.

Let $D$ be the starting number of bands and put $s=D-1$. The nontrivial case has $D>1$.
For a proposed batch, let $M$ be the number of rows it removes. Its additive score $J$
credits retired fringe and charges newly exposed boundaries, with the guarantee that the
next fringe is at most $F-J$.

The guard uses two cases:

- With little fringe, $F\le6s$, accept enough combined progress:
  $M/N+J/(8s)\ge p/2$.
- With more fringe, require a repair: $J\ge p(F-4s)$.

Here $p$ is the removal rate supplied by the construction's comparison with a random legal
batch. At full budget, a batch combining compatible powers with one pair pass supplies
$p=1/3$. The actual guarded choice is deterministic. The overlap graph of bands can be
coloured with four colours; testing the six ways to choose two colours for one side, and
selecting the best scored items within budget, finds a qualifying batch. A cheaper
heuristic proposal may go first if it passes the same guard.

Why does this suffice? Starting with no fringe, a low-fringe round can raise it only to
$8s$, and a high-fringe round reduces it. The number of bands is at most $D+F/2$, so it
never exceeds $5D$. Meanwhile the combined quantity $\ln N+F/(8s)$ drops by at least
$p/4$ each round. A round that removes little mass must pay by repairing fringe; it cannot
repeat that bargain indefinitely.

For fixed positive $p$, the resulting guarantees are

$$
R=O(\log n),\qquad
W=O\!\left(D[1+\ln(n/D)]\right),\qquad
\max_t d_t\le5D.
$$

The difference from the cap is substantive. The guard permits temporary splits that help
remove rows, and demands a decrease in a quantity that accounts for their future cost.

## The progress test must also be cheap

A mathematical progress test would be little help if evaluating it required a fresh walk
through every original row. The follow-up construction stores, at band endpoints, the
number of holes to the left in original row order. Across an itinerary band this number
changes by a constant. That lets the builder transport the samples to new cuts and score
the next round in time proportional to its band count.

Intersecting the source and destination intervals similarly rebuilds the bands with ordered
scans, without sorting destinations. It can retain formal derivation identities rather
than test whether differently constructed words happen to be equal. That finer
representation still satisfies the bound, although its counts need not match a checker
that merges all equal flattened words.

For prescribed output cuts, isolate the marked rows first. The resulting initial band count
is $D=O(r+m)$, where $r$ is the original run count and $m$ the number of marks. Linking marks
as their words concatenate permits a final linear readout of encoded offsets, decoded
offsets and run-length-decoder state. The acquisition bound adds $O(m)$ work and uses
$O(D)$ working words. Keeping an entire output grammar has a separate storage cost.

## What this establishes for a decoder

Three kinds of evidence answer different questions:

| Evidence | What it tells us | What it does not tell us |
| --- | --- | --- |
| The rotation witness and guard proof | A band cap alone is insufficient; a specified guarded construction bounds rounds and total band work | Its elapsed time on a processor |
| Integrated Wikidata census | In 233 selected full blocks, 209,697,662 encoded rows contain 15,141,602 BWT runs, about 7.22% | How many bands a particular guarded execution will scan |
| A measured decoder comparison | Time for specified implementations, input and hardware, including construction and emission | A general theorem for all inputs |

The census totals come from summing the archived per-block rows, not from treating a
Wikidata-like synthetic input as Wikidata. They explain why work in run space is attractive.
They are neither a guarded-builder benchmark nor a speedup factor. The archive's development-host
cut-acquisition timings concern separate reference implementations and exclude output emission.

The proved builder gives a bounded way to acquire navigation information. Turning that into
faster decompression still requires pricing its scans, colouring, record traffic and output
emission together against the existing decoder on the same input and hardware. The
[Taking a BWT apart](2026-12-08-taking-a-bwt-apart.md) result concerns what derived columns
remember; this result concerns how much work a sequence of exact transformations can cost.
Exactness, compactness and progress each need their own argument.

## Sources

- [Rotation witness, deterministic guard and marked acquisition proof](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-exchange/1943-chatgpt.md).
- [Endpoint scoring and linear reconstruction](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-exchange/1951-chatgpt.md).
- [Zero-growth stretch obstruction and its scope](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-exchange/1846-chatgpt.md).
- [Integrated Wikidata per-block census](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/strata/wikidata_strata.csv), [input manifest](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/strata/manifest.json) and [measurement scope](https://github.com/lmmx/mibz2/blob/a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/README.md).
