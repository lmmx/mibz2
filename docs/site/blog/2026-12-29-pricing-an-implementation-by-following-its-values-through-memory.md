---
title: "Pricing an implementation by following its values through memory"
image: assets/social/blog-2026-12-29-pricing-an-implementation-by-following-its-values-through-memory.png
description: "Tracking value lifetimes tells us when memory can be reused and what work that entails, so we can check and price alternatives on paper from the same description."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Pricing an implementation by following its values through memory

Tracking value lifetimes tells us when memory can be reused and what work that entails, so we can check and price alternatives on paper from the same description.
{: .post-dek }

29 December 2026 · 26 min read · [Research in progress](#11-what-has-been-established-and-what-has-not)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

An algorithm says which values have to be computed. It usually leaves open where each value is kept, for how long, and how
many copies of it exist. Those choices belong to the implementation, and much of the work of making a decoder faster consists of
changing them: a list is no longer written down, or a buffer that has served its purpose is used again for something else.

Every such change raises two questions. Is the output still right? And what does the change save, once the work it adds has been
counted? We had been answering the first with a review or a proof, and the second with a
[performance interface](2026-12-18-performance-interface-and-ideation.md), a small program that predicts what a piece of code will cost.
Yet both answers start from the same facts. To know whether a buffer can be reused, we have to find the last moment at which
anything might read its old contents. To know what the reuse costs, we have to find which of those contents must first be copied
somewhere else. This post is about establishing those facts once and using them for both.

It reports an idea in development, tried so far on small parts of mibz2, our bzip2 decoder. We first described each design by the copies it
makes. That was enough to reject an unsafe reuse of memory and to accept a repaired version, and it showed that the repair used as
much memory as the reuse had saved. We then read the relevant choices out of existing Rust, where a number we had
already recorded, the count of pages in a block, gave the exact difference in work.

A total can be that simple. A decoder that changes method part-way through is harder to price, because what remains to be done depends on what has
been done already. We found two short stretches of real data that affect storage in the same way, would trigger the change at the same word, and need the same
work overall. When the change comes, one has moved 8 bytes and the other 80. Three separate summaries, each correct, cannot tell them apart. The description
therefore has to record each possible outcome together with the work done to reach it. None of this has produced a faster decoder, and we
have not shown that the method saves effort overall.

[Section 1](#1-one-table-and-three-places-to-put-two-values) works through a small case by hand. Sections [2](#2-why-counting-instructions-was-not-enough) and
[3](#3-what-a-description-of-the-work-cannot-tell-us) explain how our cost models led here, and what they leave out.
[Section 4](#4-how-other-systems-decide-when-storage-can-be-reused) turns to systems that already reason about storage, and
[section 5](#5-the-read-that-only-a-failure-would-make) to a mistake in mibz2 that needed a small algebra of ordered effects. Sections
[6](#6-which-values-does-a-write-destroy) to [8](#8-how-little-do-we-need-to-know-to-price-a-change) apply it, including the part
that did not help. Sections [9](#9-when-does-the-decoder-have-to-switch) and [10](#10-what-had-been-done-by-the-time-it-switched) find where it is too small, and what has to be added.

## 1. One table, and three places to put two values

Suppose a decoder has a table of four links, A, B, C and D, each two bytes long. It has finished following them, and now needs
somewhere to keep two temporary codes, x and y, also two bytes each. It will write both and later read both back. There is one
complication: on rare inputs the decoder gives up part-way, and starts again from the table.

The figure shows three designs. All of them compute the same values.

<figure class="bf-fig">
<p class="bf-title">Three ways to hold two temporary codes</p>
<svg viewBox="0 0 720 232" role="img" aria-label="Three designs for holding two temporary codes x and y beside a table of four links A B C D. Separate space keeps the table and moves 8 bytes. Reusing the table overwrites A and B, needs no extra memory and cannot restart. Saving A and B first needs the same extra memory as separate space and moves 16 bytes, or 24 with a restore."><text class="bf-ts" x="20" y="20" text-anchor="start" style="font-size:14px">Design</text><text class="bf-ts" x="210" y="20" text-anchor="start" style="font-size:14px">Link table</text><text class="bf-ts" x="412" y="20" text-anchor="start" style="font-size:14px">Extra memory</text><text class="bf-ts" x="530" y="20" text-anchor="start" style="font-size:14px">Bytes moved</text><text class="bf-ts" x="632" y="20" text-anchor="start" style="font-size:14px">Can restart?</text><text class="bf-t" x="20" y="60" text-anchor="start" style="font-size:14px">Separate space</text><rect x="210" y="36" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="230" y="60" text-anchor="middle" style="font-size:15px">A</text><rect x="250" y="36" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="270" y="60" text-anchor="middle" style="font-size:15px">B</text><rect x="290" y="36" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="310" y="60" text-anchor="middle" style="font-size:15px">C</text><rect x="330" y="36" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="350" y="60" text-anchor="middle" style="font-size:15px">D</text><rect x="412" y="36" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="432" y="60" text-anchor="middle" style="font-size:15px">x</text><rect x="452" y="36" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="472" y="60" text-anchor="middle" style="font-size:15px">y</text><text class="bf-t" x="530" y="60" text-anchor="start" style="font-size:14px">8</text><text class="bf-t" x="632" y="60" text-anchor="start" style="font-size:14px">yes</text><text class="bf-t" x="20" y="116" text-anchor="start" style="font-size:14px">Reuse the table</text><rect x="210" y="92" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="230" y="116" text-anchor="middle" style="font-size:15px">x</text><rect x="250" y="92" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="270" y="116" text-anchor="middle" style="font-size:15px">y</text><rect x="290" y="92" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="310" y="116" text-anchor="middle" style="font-size:15px">C</text><rect x="330" y="92" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="350" y="116" text-anchor="middle" style="font-size:15px">D</text><text class="bf-t" x="412" y="116" text-anchor="start" style="font-size:14px">none</text><text class="bf-t" x="530" y="116" text-anchor="start" style="font-size:14px">8</text><text class="bf-t" x="632" y="116" text-anchor="start" style="font-size:14px">no</text><text class="bf-t" x="20" y="172" text-anchor="start" style="font-size:14px">Save, then reuse</text><rect x="210" y="148" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="230" y="172" text-anchor="middle" style="font-size:15px">x</text><rect x="250" y="148" width="40" height="36" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="270" y="172" text-anchor="middle" style="font-size:15px">y</text><rect x="290" y="148" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="310" y="172" text-anchor="middle" style="font-size:15px">C</text><rect x="330" y="148" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="350" y="172" text-anchor="middle" style="font-size:15px">D</text><rect x="412" y="148" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="432" y="172" text-anchor="middle" style="font-size:15px">A</text><rect x="452" y="148" width="40" height="36" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="472" y="172" text-anchor="middle" style="font-size:15px">B</text><text class="bf-t" x="530" y="164" text-anchor="start" style="font-size:14px">16, or 24</text><text class="bf-t" x="530" y="182" text-anchor="start" style="font-size:12px">with restore</text><text class="bf-t" x="632" y="164" text-anchor="start" style="font-size:14px">yes, after</text><text class="bf-t" x="632" y="182" text-anchor="start" style="font-size:12px">the restore</text><rect x="20" y="208" width="14" height="14" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="40" y="220" text-anchor="start" style="font-size:13px">links the decoder started with</text><rect x="270" y="208" width="14" height="14" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="290" y="220" text-anchor="start" style="font-size:13px">temporary codes</text></svg>
<figcaption>Conceptual. The bytes moved are those written and read for the codes, plus any copying of A and B. The picture shows memory after the codes have been written.</figcaption>
</figure>

The first design writes the codes into separate space. The second writes them over A and B, which needs no extra memory and moves
no extra bytes, but a restart would then read x where it expects A. The second design is therefore correct only if a restart can no
longer happen. The third saves A and B before overwriting them, and puts them back if a restart is needed.

The third design is correct, and it is also a poor bargain. Its backup is exactly as large as the separate space that reusing the table
was meant to avoid, and it moves at least twice as many bytes as either of the others. We can see this without running anything,
because the copy that makes the restart safe is the same copy that has to be paid for.

The example depends on keeping a **value** distinct from the **memory** that holds it. The table's memory lasts as long as the
decoder. The value A lasts only while something might still ask for it, and it can outlive its place in the table if it has been
copied elsewhere. We call that span the value's **lifetime**. The code on the usual path does not show where the lifetime ends, because
the restart that needs A again may be written in another function.

## 2. Why counting instructions was not enough

We did not begin with lifetimes. Early work on mibz2 went by trial: build a change, time it, and keep it if it won. As the gains became smaller we began to count instructions first, because a count is cheap and repeats exactly.
[It stopped predicting time](2026-12-19-from-cache-traces-to-compiled-loops.md#1-when-cutting-instructions-stops-cutting-time) in December.

The clearest case was a loop in [Open](2026-11-19-open-returns.md), the method mibz2 uses on repetitive data. The loop repeatedly subtracts one length from
another, and in most of its steps it also joins two pieces of text. When the same length is subtracted several times running, the
steps can be taken together, just as $17-3-3-3-3-3=2$ can be done as one division. We tried this batching, which is
[named after Anton Zorich](2026-11-12-rauzy-technical-companion.md), on 233 blocks of a Wikidata dump. It executed
[33.1% fewer instructions per original step](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-18-instruction-count-ideation-round3.md)
than the loop then in use, and took 27.3% longer.

<figure class="bf-fig">
<p class="bf-title">Fewer instructions, the same words to write</p>
<svg viewBox="0 0 720 226" role="img" aria-label="Bar chart of batched elimination relative to one step at a time. Instructions per step 0.67, batches 0.62, reads of a neighbouring link 0.96, words written 1.00, kernel time 1.27."><text class="bf-ts" x="20" y="20" text-anchor="start" style="font-size:14px">Batched, relative to one step at a time (1.0 = unchanged)</text><text class="bf-t" x="20" y="57" text-anchor="start" style="font-size:14px">Instructions per step</text><rect x="270" y="40" width="194.0" height="24" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="472.01" y="57" text-anchor="start" style="font-size:14px">0.67</text><text class="bf-t" x="20" y="93" text-anchor="start" style="font-size:14px">Batches in place of steps</text><rect x="270" y="76" width="178.6" height="24" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="456.64" y="93" text-anchor="start" style="font-size:14px">0.62</text><text class="bf-t" x="20" y="129" text-anchor="start" style="font-size:14px">Reads of a neighbour’s link</text><rect x="270" y="112" width="279.3" height="24" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="541.27" y="129" text-anchor="end" style="font-size:14px">0.96</text><text class="bf-t" x="20" y="165" text-anchor="start" style="font-size:14px">Words written</text><rect x="270" y="148" width="290.0" height="24" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="568.0" y="165" text-anchor="start" style="font-size:14px">1.00</text><text class="bf-t" x="20" y="201" text-anchor="start" style="font-size:14px">Kernel time</text><rect x="270" y="184" width="369.2" height="24" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="647.17" y="201" text-anchor="start" style="font-size:14px">1.27</text><line x1="560" y1="34" x2="560" y2="216" style="stroke:var(--bf-ink);stroke-width:1.4;stroke-dasharray:4 3"/></svg>
<figcaption>Measured on 233 Wikidata blocks. Instructions and time are relative to the loop in use, with the time a median of 15 paired rounds in the default build on a four-CPU Intel Xeon virtual machine (range 1.02 to 1.33). The other three counts come from a later comparison with that loop after its bounds checks were removed, which takes the same steps.</figcaption>
</figure>

Batching reduced the bookkeeping, but every joined piece of text still had to be written, and nearly every link to a neighbour still
had to be read. It also added a comparison to find where each run of equal steps ended, and the processor often guessed the outcome wrongly. The
values the algorithm had to produce were unchanged, and so was most of the work of producing them.

This was the reason for describing kinds of work separately. A
[cost map](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-19-cost-map.md) of the decoder counts steps, joins, bytes
written and other quantities [defined by the mathematics](2026-12-19-costs-defined-by-the-proof.md), and attaches a measured price to each. For a
fixed implementation this worked well: in most stages whose work varies, the counts explained 96 to 99% of the variation in time between blocks.

It worked less well for choosing between implementations. Three versions of the same loop took exactly the same steps on every
block, yet on our ten-core Intel i9 they took 25.7, 23.4 and 18.8 ms. No prediction made from the steps alone could tell them apart. One
important difference was how the links were held in memory: the fastest version read them at 16 bits, and so avoided a delay that
occurs when a value is written at one width and read back at another. 

Our forecasts met the same limit. For proposals that recombined operations we had already measured, the
[predictions were within about 1.3 percentage points](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/research/cost-map/calibration-record-2026-12-20.md).
For new operations they were typically too optimistic by 30 to 150%. We lacked a dependable way to work out, from a design that did not
yet exist, all of the work it would have to do.

## 3. What a description of the work cannot tell us

How much could even a perfect description of the work explain? The best evidence comes from another of our projects, [polars-genson](https://github.com/lmmx/polars-genson), which infers a schema from JSON. The
measurements in this section are of that library, on virtual machines, and say nothing directly about mibz2.

Its performance interface was tested on
[14 workloads it had not seen](https://github.com/lmmx/polars-genson/blob/ae35c7a083bca502cd70203b94f80daa5fc5581a/docs/journal/2026-12-28-cfar-v2-2-projector-calibration-and-validation.md).
The target was a median error in time of at most 15%. With four threads the error was 14.5%, and with one thread 22.5%.  On a further workload a later version predicted the number of instructions to within 5%, but
less than half of the measured time.

[The follow-up investigation](https://github.com/lmmx/polars-genson/blob/08aa0f11e1df53f5db6feb0da997b92d85c37910/research/v2_4/README.md) traced much of the gap to
how the work was divided. It consisted of 148 short tasks in 27 groups, and each group had to finish before the next could start, so threads
spent time waking and waiting. In a
[controlled version](https://github.com/lmmx/polars-genson/blob/08aa0f11e1df53f5db6feb0da997b92d85c37910/research/v2_4/schedule/README.md), the same rows, bytes and tasks were only
grouped differently. With one thread the median time changed by 0.2%, and with four threads one grouping was 20% faster.

When two byte-identical input files were each run in their own process, the times [differed by more than 5% in 42 of 76 comparisons](https://github.com/lmmx/polars-genson/blob/08aa0f11e1df53f5db6feb0da997b92d85c37910/research/v2_4/results/paired_pool/README.md).
When their calls alternated within one process, that fell to 13 of 76. Nothing computed from the input could have predicted those differences.

The investigation therefore came to describe the work separately from
[the state of the threads, the allocator and the host](https://github.com/lmmx/polars-genson/blob/08aa0f11e1df53f5db6feb0da997b92d85c37910/research/v2_4/results/mechanisms/README.md).
That separation is the point we take from it. What a program must
read, write and keep follows from its design, whereas nothing in the design says whether a thread is awake to do it. The rest of this
post concerns the first kind of fact, which can supply only part of a prediction of time.

## 4. How other systems decide when storage can be reused

If the work follows from the design, we should be able to calculate with the design's storage choices. Several existing systems do so, and each answers
a different part of the question in section 1.

[Halide](https://halide-lang.org/docs/tutorial/lesson_08_scheduling_2.html), a language for image processing, works out how much of an intermediate result has to exist at
once. In its tutorial, one stage produces a grid of 5 by 5 numbers, and each row of the next stage reads two adjacent rows of it. Computed in full, the grid takes 25
numbers. If the stages take turns, a row is finished with as soon as the consumer has moved past it. Halide then keeps only two rows, 10 numbers, and
reuses them in rotation. The storage follows from the order in which values are produced and consumed.

[MLIR](https://mlir.llvm.org/docs/Bufferization/), a toolkit for building compilers, chooses between overwriting and copying directly. Programs are first written in
terms of values that never change, and a later pass assigns those values to memory. The pass prefers to overwrite, and looks for the pattern that
would make it wrong: a value is defined, its memory is overwritten, and the value is then read. Where it finds that, it inserts a copy. One rule therefore decides whether a copy is
needed and creates its cost. It can only take account of the reads it is shown, however, and the restart in our example was in the caller.

[Exo](https://www.cs.cornell.edu/~yuka/pdf/exo_pldi2022_full.pdf) lets a programmer transform a kernel by small rewrites. For each
statement it computes an *effect*, a description of the locations the statement may read or write. Two statements may be
exchanged, for example, if neither writes what the other uses. Because every step is checked, a long sequence of them can be trusted, and [its successor](https://arxiv.org/abs/2411.07211) lets users build new transformations from the trusted ones.

[Weft](https://arxiv.org/abs/2612.40002), a recent language for numerical kernels, puts several decisions into one description. They include which computations
share prepared data and how long state is kept, and in its authors' words "a scope fixes what each computation
observes, never where a value resides". The description also provides a price. If preparing some data costs $P$ and each of $u$ uses then costs $W$, the total
is $P+uW$, and $u$ is known because the program says who shares the data. 

In all of these the argument for correctness and the calculation of cost are largely separate. Robert Atkey's
[resource analysis](https://arxiv.org/abs/1104.1998) joins them in one logic. A statement about a linked list can say both that the list is in memory and that each
of its elements comes with an allowance of some resource. A proof that the program handles the list correctly then also shows that it
stays within the allowance. For us it is a precedent for expecting one account of memory to support both arguments.

## 5. The read that only a failure would make

The example in section 1 is a simplified version of something that happened in mibz2. [An earlier post](2026-12-22-unwritten-output-as-scratch-space.md) describes how Open
undoes bzip2's sort. It follows a table of links, records the order of the text's words as a list of two-byte codes, and then spells the text from the
codes. The codes are kept in the part of the output buffer that has not been written yet. When the text gets close to codes that have not been read, they have to move, and the table of
links is a convenient place for them, since the decoder has finished following the links.

The first research version did exactly that, and was wrong. In a valid but unusual stream, the links can return to their start before enough
text has been spelled, in which case the text repeats. That version responded by reporting failure, and its caller
[started an older method from the same table](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md), which by then
held codes. None of our Wikidata blocks does this. The mistake was found in review, reproduced on a crafted stream, and corrected before release.

<figure class="bf-fig">
<p class="bf-title">When the links stop being needed</p>
<svg viewBox="0 0 720 214" role="img" aria-label="Two timelines of the link table. In both, the decoder follows the last link and later overwrites them with codes. In the research version a restart then reads the links and finds codes. In the released version the decoder finishes from the text already written and never needs the links."><text class="bf-ts" x="20" y="20" text-anchor="start" style="font-size:14px">Research version</text><rect x="20" y="34" width="380" height="30" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="30" y="54" text-anchor="start" style="font-size:13px">original links</text><rect x="400" y="34" width="290" height="30" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="410" y="54" text-anchor="start" style="font-size:13px">codes in their place</text><line x1="200" y1="64" x2="200" y2="80" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="200" y="95" text-anchor="middle" style="font-size:13px">last link followed</text><line x1="400" y1="64" x2="400" y2="80" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="400" y="95" text-anchor="middle" style="font-size:13px">overwritten</text><line x1="600" y1="64" x2="600" y2="80" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="600" y="95" text-anchor="middle" style="font-size:13px">restart reads the links</text><line x1="592" y1="42" x2="608" y2="56" style="stroke:var(--bf-ink);stroke-width:2.2"/><line x1="608" y1="42" x2="592" y2="56" style="stroke:var(--bf-ink);stroke-width:2.2"/><text class="bf-ts" x="20" y="130" text-anchor="start" style="font-size:14px">Released version</text><rect x="20" y="144" width="380" height="30" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="30" y="164" text-anchor="start" style="font-size:13px">original links</text><rect x="400" y="144" width="290" height="30" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="410" y="164" text-anchor="start" style="font-size:13px">codes in their place</text><line x1="200" y1="174" x2="200" y2="190" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="200" y="205" text-anchor="middle" style="font-size:13px">last link followed</text><line x1="400" y1="174" x2="400" y2="190" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="400" y="205" text-anchor="middle" style="font-size:13px">overwritten</text><line x1="600" y1="174" x2="600" y2="190" style="stroke:var(--bf-ink);stroke-width:1.4"/><text class="bf-t" x="600" y="205" text-anchor="middle" style="font-size:13px">finishes from the text so far</text></svg>
<figcaption>Conceptual, for the unusual short cycle. Both versions overwrite the same memory at the same moment. The research version is wrong because of a read that comes later.</figcaption>
</figure>

The [released version](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs) still overwrites the links. What changed is that it no longer needs
them: once spelling has begun, a short cycle is completed by repeating the text already written. The overwrite became safe because a later read was removed.

The order is what matters. Reading the links and then overwriting them is fine, and the same two operations the other way round are an error. In a **sequential effect system**, the description of a piece of code
respects order. Colin Gordon's [effect quantales](https://arxiv.org/abs/1808.02010) set out the rules such descriptions should obey. There must be a way to put one after
another, and a way to say that either of two may happen. The two must fit together as multiplication and addition do: if either of two things may happen and a third follows, it
must not matter whether we combine the alternatives before or after adding the third.

For our question the descriptions can be [very small](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/effect-quantales.md). We follow one
original value, and ask only whether some possible path reads it after it has been overwritten.

<figure class="bf-fig bf-formal" id="five-effects" markdown>
<p class="bf-title">The five effects, read on the link table</p>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**1. States.** The original value is <span class="bf-fterm bf-c-steel">live</span> ($L$), <span class="bf-fterm bf-c-steel">destroyed</span> ($D$), or has been demanded after it was destroyed, a <span class="bf-fterm bf-c-steel">fault</span> ($X$). They are ordered $L\lt D\lt X$.
</div>
<div class="bf-fnote bf-c-steel" markdown>
<span class="bf-fnote-h">Why three</span>
In the released version the links are destroyed and nothing is wrong. In the research version they are destroyed and then read.
</div>
</div>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**2. Effects.** An <span class="bf-fterm bf-c-amber">effect</span> gives the state after a piece of code for each state before it, written $(L,D,X)\mapsto$:

$$\begin{aligned}I&=(L,D,X)\\K&=(D,D,X)\\R&=(L,X,X)\\A&=(D,X,X)\\F&=(X,X,X)\end{aligned}$$
</div>
<div class="bf-fnote bf-c-amber" markdown>
<span class="bf-fnote-h">In words</span>
$I$ leaves the value alone. $K$ overwrites it. $R$ reads it. $A$ reads it and then overwrites it. $F$ overwrites it and then reads it.
</div>
</div>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**3. Combining them.** <span class="bf-fterm bf-c-green">One after the other</span>, $(f\triangleright g)(s)=g(f(s))$. <span class="bf-fterm bf-c-green">Either may happen</span>, $(f\sqcup g)(s)=\max(f(s),g(s))$.
</div>
<div class="bf-fnote bf-c-green" markdown>
<span class="bf-fnote-h">On the two versions</span>
Reuse, then a possible restart: $K\triangleright(I\sqcup R)=K\triangleright R=F$, which is rejected. Reuse, then finish locally: $K\triangleright I=K$, which is allowed.
</div>
</div>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**4. What may follow.** The <span class="bf-fterm bf-c-ultra">residual</span> $p\backslash t$ is the largest effect that can follow $p$ and stay within a limit $t$:

$$p\triangleright x\sqsubseteq t\iff x\sqsubseteq p\backslash t$$
</div>
<div class="bf-fnote bf-c-ultra" markdown>
<span class="bf-fnote-h">After the overwrite</span>
The limit "no fault, starting from live" is $A$, and $K\backslash A=K$. Only code with effect $I$ or $K$ may follow, so nothing that might read the links.
</div>
</div>

<figcaption>The laws are those of Gordon's Definition 3.1, and residuals for effects are from <a href="https://arxiv.org/abs/2307.15777">Gordon and Yun</a>. One effect is within another if it is no worse from any starting state. We have <a href="https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/quantale_check.py">checked the laws exhaustively</a> for these five.</figcaption>
</figure>

Five is the smallest number that works for this question. Any two of the effects can be told apart by looking at them alone, after an overwrite, before a read, or
both. 

The residual changes when the question can be asked. Once a design has committed to
overwriting the links, we already know what its ending must not do, without having written the ending. 

The five effects forget a great deal. A million reads of the links have the same effect as one, so they cannot supply a
price. They also have no way to say "restored", because that requires evidence that the right copy was kept. 

## 6. Which values does a write destroy?

The algebra starts from knowing whether a write touches the value we care about. In real code that has to be worked out too, because a write
often covers more memory than the program appears to use.

In the earlier post, writing the word `mat` stored four bytes, because copying a fixed width is faster, and the fourth would have destroyed the first unread code. The same happens in [upigz](https://github.com/lmmx/upigz), our gzip decoder. gzip compresses text by copying from the last 32,768
symbols, so any of those symbols may still be read by a later copy. One of upigz's fast paths can
[advance by three symbols and store sixteen](https://github.com/lmmx/upigz/blob/26037ed293bb9c84c1ea2fa1aee9c2a3946448f3/docs/journal/2026-12-29-storage-effects/README.md). In the present
decoder this is harmless, since the surplus falls on output that has not been written. Suppose, though, that we kept the history in a circular buffer of exactly
32,768 slots to save memory. The thirteen surplus symbols would then fall on the oldest history, which the next copy is entitled to read.

If a copy advances by $\ell$ symbols and stores $p$, a buffer of $W+(p-\ell)$ slots is enough to keep its surplus off a history of $W$. The safety condition is
therefore also a statement of how much memory the fast copy needs. 

Working out such overlaps before the sizes are known is a problem we had met elsewhere. [Wend](https://lmmx.github.io/wend/concepts/interference/) is our library
for describing the files that a data pipeline uses. In its guide, one job cleans a raw file, a second makes a report from the clean file, and a third deletes the raw file. The paths contain a day that has not been filled in, yet Wend can say whether two of them are the same file always, never or sometimes, or that its rules cannot
tell. From this it derives an order. The report depends on the first job's output, so it must wait. The deletion is a hazard to the first job, which must read the raw file before it disappears.

These are the relations of section 5 at the scale of a filesystem, where a deletion ends the lifetime of a value someone may still want. Wend also records *why* a requirement holds. It marks each one as
[discharged by an earlier step, refuted, at risk, or external](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/docs/SEMANTICS.md#156-what-a-requirement-relies-on), the last meaning
that something outside the pipeline must provide it. Our restart was a requirement from outside, and should have been written down where the two pieces of code met. We have compared the ideas, and have not applied Wend's code to memory.

## 7. What did one description of the copies tell us?

We hoped that the residual would make the search for new designs cheaper. If an early choice rules out some endings, we need
never design the implementations that use them. [We tried this](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/residual-search.md) on seven existing ways of spelling the text, combined with five
ways of storing the codes and ending the pass, which gives 35 hypothetical implementations.

The residual removed 14 of them and left 21. So did checking each of the five storage designs once, as a complete plan, and applying the answer to
all seven spelling loops. The loops differ in how they spell and have the same obligations towards the links, so grouping
them had already removed the repetition. On this problem the residual saved nothing further. It could still help where completing a plan is itself expensive.

Another part of the same experiment was more useful. The five effects could not describe the third design of section 1, which saves the links and restores them. We
therefore described each design by its copies, saying for each where it reads, where it writes, how many elements it moves and how wide they are. Saving, moving the codes and
restoring are all copies. One short program reads the list and follows where each value came from, and rejects the design if a restart would find anything but the
original links. Another reads the same list and adds up the bytes.

The first accepts a complete backup and rejects an incomplete one. When 257 codes overwrite 514 bytes of the table, a restore that is one byte short is refused, and the missing byte is named.
The second gives the table below. If $m$ codes are moved and $k$ of them later read, with $w$ bytes for each stored code, $b$ bytes saved and $r$ restored, the traffic
is $2m+w(m+k)+2b+2r$ bytes.

What each design needs for 256 codes, all of them read. The bytes moved include reading the codes from where they were first recorded:

| Where the codes go | Extra memory (bytes) | Bytes moved | Bytes moved if it restarts | Restart possible |
|---|---:|---:|---:|---|
| Separate space, 2 bytes a code | 512 | 1,536 | 1,536 | yes |
| Over the links, 4 bytes a code | 0 | 2,560 | | no |
| Over the links, 2 bytes a code | 0 | 1,536 | | no |
| Over the links, 2 bytes a code, with a backup | 512 | 2,560 | 3,584 | yes |

The last row is the poor bargain of section 1 again. The purpose of writing over the links was to avoid 512 bytes of separate space, and the backup takes
512 bytes. Unless memory for the backup is already free, separate space needs the same memory, moves less, and also allows a restart. The released decoder's
solution, removing the need to restart, is the one that keeps the saving.

The second and third rows show that where the codes go determines the extra memory, and how wide they are determines the traffic. These are counts of the bytes that the source code asks for, not predictions of time.

Here the correctness argument and the account of the work do come from one description. Adding the backup to the list of copies made the
restart legal and raised the cost, and neither had to be worked out separately.

## 8. How little do we need to know to price a change?

In that experiment we wrote the descriptions ourselves, and a separate description is one more thing to keep in step with the code. [The next investigation](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/investigation.md) therefore started
from the Rust.

The codes of section 5 are stored in pages of 256, linked into 96 chains. At every page the decoder makes two small lookups. One asks which page is the
last of the chain, since only that one may be partly full, and the other asks which page comes next. Both are partly redundant. The last page is the same
throughout a chain, and nothing follows it. A [proposed edit](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/carry-tail.patch) looks
up the last page once for each chain, and does not ask what comes after it.

<figure class="bf-fig">
<p class="bf-title">Lookups along a chain of five pages</p>
<svg viewBox="0 0 720 272" role="img" aria-label="A chain of five pages shown twice. As written, every page looks up which page is last and which is next, ten lookups. As proposed, the last page is looked up once and the next page four times, five lookups."><text class="bf-ts" x="20" y="20" text-anchor="start" style="font-size:14px">As written: ten lookups</text><rect x="20" y="34" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="68" y="56" text-anchor="middle" style="font-size:14px">page 1</text><line x1="118" y1="51" x2="158" y2="51" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 153 47 L 158 51 L 153 55" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="20" y="78" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="68" y="93" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="20" y="104" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="68" y="119" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="160" y="34" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="208" y="56" text-anchor="middle" style="font-size:14px">page 2</text><line x1="258" y1="51" x2="298" y2="51" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 293 47 L 298 51 L 293 55" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="160" y="78" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="208" y="93" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="160" y="104" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="208" y="119" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="300" y="34" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="348" y="56" text-anchor="middle" style="font-size:14px">page 3</text><line x1="398" y1="51" x2="438" y2="51" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 433 47 L 438 51 L 433 55" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="300" y="78" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="348" y="93" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="300" y="104" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="348" y="119" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="440" y="34" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="488" y="56" text-anchor="middle" style="font-size:14px">page 4</text><line x1="538" y1="51" x2="578" y2="51" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 573 47 L 578 51 L 573 55" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="440" y="78" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="488" y="93" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="440" y="104" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="488" y="119" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="580" y="34" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="628" y="56" text-anchor="middle" style="font-size:14px">page 5</text><rect x="580" y="78" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="628" y="93" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="580" y="104" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="628" y="119" text-anchor="middle" style="font-size:12px">which is next?</text><text class="bf-ts" x="20" y="156" text-anchor="start" style="font-size:14px">As proposed: five lookups</text><rect x="20" y="170" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="68" y="192" text-anchor="middle" style="font-size:14px">page 1</text><line x1="118" y1="187" x2="158" y2="187" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 153 183 L 158 187 L 153 191" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="20" y="214" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="68" y="229" text-anchor="middle" style="font-size:12px">which is last?</text><rect x="20" y="240" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="68" y="255" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="160" y="170" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="208" y="192" text-anchor="middle" style="font-size:14px">page 2</text><line x1="258" y1="187" x2="298" y2="187" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 293 183 L 298 187 L 293 191" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="160" y="214" width="96" height="22" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-tm" x="208" y="229" text-anchor="middle" style="font-size:12px">remembered</text><rect x="160" y="240" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="208" y="255" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="300" y="170" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="348" y="192" text-anchor="middle" style="font-size:14px">page 3</text><line x1="398" y1="187" x2="438" y2="187" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 433 183 L 438 187 L 433 191" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="300" y="214" width="96" height="22" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-tm" x="348" y="229" text-anchor="middle" style="font-size:12px">remembered</text><rect x="300" y="240" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="348" y="255" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="440" y="170" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="488" y="192" text-anchor="middle" style="font-size:14px">page 4</text><line x1="538" y1="187" x2="578" y2="187" style="stroke:var(--bf-ink);stroke-width:1.4"/><path d="M 573 183 L 578 187 L 573 191" style="fill:none;stroke:var(--bf-ink);stroke-width:1.4"/><rect x="440" y="214" width="96" height="22" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-tm" x="488" y="229" text-anchor="middle" style="font-size:12px">remembered</text><rect x="440" y="240" width="96" height="22" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="488" y="255" text-anchor="middle" style="font-size:12px">which is next?</text><rect x="580" y="170" width="96" height="34" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="628" y="192" text-anchor="middle" style="font-size:14px">page 5</text><rect x="580" y="214" width="96" height="22" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-tm" x="628" y="229" text-anchor="middle" style="font-size:12px">remembered</text><rect x="580" y="240" width="96" height="22" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-tm" x="628" y="255" text-anchor="middle" style="font-size:12px">known: end</text></svg>
<figcaption>Conceptual, drawn from the current source and the proposed edit. Amber boxes are lookups in memory.</figcaption>
</figure>

The edit is correct if the remembered page stays valid and the second lookup is skipped only at the end, and what it saves depends on the same two details. A script reads
them from the original and the edited source. It uses them to check that both visit the same pages in the same order, and to count the lookups. We then altered the edit to see whether the two answers were
connected. When the second lookup was made on every page after all, the route was still correct and the saving shrank. When the condition for skipping it was
reversed, the route failed. 

The decoder can also stop in the middle of a chain and move the remaining codes, as section 5 described, and a different loop then finishes the chain. The point at which it switches varies from block to block, but the price turns out not to need it. Let a run visit $V$ pages in $H$ chains, and reach the end of $T$ of them. The original makes $2V$ lookups, and the edit
makes $H+(V-T)$. When every chain is followed to its end, $H=T$, and the difference is exactly $V$: **one lookup saved for each page**, wherever the
switch between loops occurred. The edit passes the remembered page across the switch, which is why the switch disappears from the sum. The number of pages in each
block had already been recorded.

Over the 233 blocks this comes to 115,382 lookups of two bytes each. That is half of the lookups of these two kinds, but only 0.098% of all the loads in the recording. The edit is
therefore a low priority, and has not been applied. What interests us is that the page count was enough to find that out, and the history of each block could be ignored.

<aside class="il-gloss" markdown>**A sufficient statistic** is a summary that keeps everything the data can say about one particular question. For a coin of unknown bias, the number of heads is
enough and the order of the tosses adds nothing. The page count stands in the same relation to the total saving. To ask how the saving divides between the two loops, we would need the history back.</aside>

## 9. When does the decoder have to switch?

Other questions do depend on the switch. The number of codes still unread at that moment is the number that must be moved, and so it is also
the amount of the link table that is overwritten. It decides both the cost of the move and the size of any backup.

We had two records of it, and combining them gave impossible answers for five of the 233 blocks. [Replaying every block](https://github.com/lmmx/mibz2/blob/73525af9a8ec7082de7051c49ee2e077d49b554d/docs/journal/2026-12-29-evacuation-census/README.md)
showed that both were right, but had been made under different rules. The decoder looks for a collision when it starts a page, and again after each word of more than 16 bytes.
One record came from a decoder that writes the text out plainly. The other came from a version that also expands bzip2's shortened runs of repeated bytes as it goes. Its text therefore reaches the unread codes at a slightly different point. A third, published earlier, matches a count made only at the starts of pages. The totals agree to within 0.05%, and 208 of the blocks are identical under all three.

Such a small disagreement can still decide whether a design is correct. Suppose the expanding version were given a backup sized from the plain count. Over all the blocks the backups would have 1,064 bytes to spare. Yet [on one block](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/README.md) the backup would be 506 bytes short, and a restart there would read overwritten links. The decoder makes no such backup, but the example shows what the five effects leave out. They say that the links are overwritten, and not how many.

What exactly determines the switch? When it starts a page, the decoder sets aside 16 bytes for each of the page's words. What is left before the unread codes is its **spare
room**. A short word uses less than its 16 bytes, and a longer one uses more. If we add up each word's length minus 16, the switch comes the first time
this running excess is greater than the spare room.

<figure class="bf-fig">
<p class="bf-title">The first forty words of a page, and the room they use</p>
<svg viewBox="0 0 720 290" role="img" aria-label="Running excess over the 16 byte allowance for the first 40 words of one page. It falls to minus 310 after 24 short words, then rises to 65 at word 25, 205 at word 26 and 352 at word 27. The spare room is 65, so the switch comes at word 26."><line x1="70" y1="150.0" x2="690" y2="150.0" style="stroke:var(--bf-muted);stroke-width:1"/><text class="bf-t" x="62" y="155.0" text-anchor="end" style="font-size:13px">0</text><text class="bf-t" x="62" y="56.0" text-anchor="end" style="font-size:13px">300</text><text class="bf-t" x="62" y="254.0" text-anchor="end" style="font-size:13px">−300</text><line x1="66" y1="51.0" x2="70" y2="51.0" style="stroke:var(--bf-ink);stroke-width:1"/><line x1="66" y1="249.0" x2="70" y2="249.0" style="stroke:var(--bf-ink);stroke-width:1"/><line x1="70" y1="31.2" x2="70" y2="258.9" style="stroke:var(--bf-ink);stroke-width:1"/><path d="M 70 150.0 H 85 V 154.0 H 100 V 158.9 H 115 V 163.9 H 130 V 168.8 H 145 V 172.1 H 160 V 175.4 H 175 V 179.0 H 190 V 184.0 H 205 V 187.3 H 220 V 190.6 H 235 V 193.9 H 250 V 198.8 H 265 V 203.5 H 280 V 208.4 H 295 V 213.4 H 310 V 218.3 H 325 V 223.3 H 340 V 226.9 H 355 V 231.8 H 370 V 235.5 H 385 V 240.4 H 400 V 244.1 H 415 V 249.0 H 430 V 252.3 H 445 V 128.6 H 460 V 82.3 H 475 V 33.8 H 490 V 37.5 H 505 V 42.4 H 520 V 47.4 H 535 V 52.3 H 550 V 57.3 H 565 V 60.9 H 580 V 65.8 H 595 V 69.8 H 610 V 74.8 H 625 V 79.7 H 640 V 84.7 H 655 V 88.0 H 670 V 91.3 H 690" style="fill:none;stroke:var(--bf-steel);stroke-width:2.2"/><line x1="70" y1="128.6" x2="690" y2="128.6" style="stroke:var(--bf-amber);stroke-width:1.6;stroke-dasharray:5 4"/><text class="bf-ts" x="84" y="121.6" text-anchor="start" style="font-size:14px">spare room: 65 bytes</text><circle cx="445" cy="128.6" r="4.5" style="fill:var(--bf-amber)"/><circle cx="460" cy="82.3" r="4.5" style="fill:var(--bf-amber)"/><circle cx="475" cy="33.8" r="4.5" style="fill:var(--bf-amber)"/><text class="bf-ts" x="435" y="87.3" text-anchor="end" style="font-size:14px">word 26: 205, over the limit</text><text class="bf-ts" x="465" y="38.8" text-anchor="end" style="font-size:14px">word 27: 352</text><text class="bf-ts" x="457" y="172.0" text-anchor="start" style="font-size:14px">word 25: 65, exactly fits</text><text class="bf-t" x="85" y="280.9" text-anchor="start" style="font-size:13px">word 1</text><text class="bf-t" x="370" y="280.9" text-anchor="middle" style="font-size:13px">word 20</text><text class="bf-t" x="670" y="280.9" text-anchor="middle" style="font-size:13px">word 40</text></svg>
<figcaption>Computed from one page of the Wikidata file. The line is the running total of each word's length minus 16, in bytes. Reaching the limit is allowed, and passing it is not, so this page switches at word 26.</figcaption>
</figure>

Only a new record high can be the first to pass the limit, whatever the limit is. This page has three, at words 25, 26 and 27. Their positions and heights answer the question for every possible amount of spare room. Dropping any of them would make some answer wrong. Keeping just the highest puts the switch at word 27, and [gave the wrong count on 18 blocks](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-evacuation-contract/investigation.md).

A summary is more useful if it can be built from the summaries of the parts. To join two stretches of a page we also need the number of words in each and the final value of its running excess. The
second stretch then starts from where the first left off: its highs are shifted by those two amounts, and we keep the ones that rise above everything in the first. The result is the same as if we had
summarised the whole. For the question "where would this switch?", this is the smallest description that can be combined in this way. Given where the text stands at the start of each page, it reproduces all three counts on every block.

## 10. What had been done by the time it switched?

We now have three descriptions of a stretch of text. The five effects say what it does to the links, the page summary says where it would switch, and the total says how much work it needs. Each can be combined with its neighbours, so it is natural to calculate them separately.

[Two stretches of real text](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/investigation.md) show what that would lose. Each has six words. We give both the same spare room, anything from 0 to 19 bytes. In both, the running excess has a single high of 20 at the third
word, so both switch there, and both end at the same value. Neither touches the links before the switch. Words of more than 16 bytes are copied by a separate routine. It reads 8 bytes to find where the word is stored, and then copies the word in fixed-size pieces. For all six words that routine moves 208 bytes in both.

<figure class="bf-fig">
<p class="bf-title">Equal in every summary, different at the switch</p>
<svg viewBox="0 0 720 214" role="img" aria-label="Two stretches of six words. Block 19 has lengths 7, 13, 48, 1, 21, 3 and moves 8 bytes of long word traffic before the switch and 200 after. Block 56 has lengths 1, 19, 48, 1, 15, 9 and moves 80 before and 128 after. Both switch at the third word."><text class="bf-t" x="252" y="16" text-anchor="middle" style="font-size:13px">switch</text><text class="bf-ts" x="20" y="34" text-anchor="start" style="font-size:14px">Block 19: word lengths in bytes</text><rect x="20" y="46" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="55" y="70" text-anchor="middle" style="font-size:15px">7</text><rect x="96" y="46" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="131" y="70" text-anchor="middle" style="font-size:15px">13</text><rect x="172" y="46" width="70" height="38" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="207" y="70" text-anchor="middle" style="font-size:15px">48</text><text class="bf-t" x="207" y="100" text-anchor="middle" style="font-size:10.5px">look up | copy</text><rect x="258" y="46" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="293" y="70" text-anchor="middle" style="font-size:15px">1</text><rect x="334" y="46" width="70" height="38" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="369" y="70" text-anchor="middle" style="font-size:15px">21</text><text class="bf-t" x="369" y="100" text-anchor="middle" style="font-size:10.5px">look up, copy</text><rect x="410" y="46" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="445" y="70" text-anchor="middle" style="font-size:15px">3</text><line x1="252" y1="38" x2="252" y2="108" style="stroke:var(--bf-ink);stroke-width:2;stroke-dasharray:5 3"/><text class="bf-ts" x="500" y="62" text-anchor="start" style="font-size:14px">before the switch: 8 bytes</text><text class="bf-ts" x="500" y="84" text-anchor="start" style="font-size:14px">after the switch: 200 bytes</text><text class="bf-ts" x="20" y="136" text-anchor="start" style="font-size:14px">Block 56: word lengths in bytes</text><rect x="20" y="148" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="55" y="172" text-anchor="middle" style="font-size:15px">1</text><rect x="96" y="148" width="70" height="38" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="131" y="172" text-anchor="middle" style="font-size:15px">19</text><text class="bf-t" x="131" y="202" text-anchor="middle" style="font-size:10.5px">look up, copy</text><rect x="172" y="148" width="70" height="38" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="207" y="172" text-anchor="middle" style="font-size:15px">48</text><text class="bf-t" x="207" y="202" text-anchor="middle" style="font-size:10.5px">look up | copy</text><rect x="258" y="148" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="293" y="172" text-anchor="middle" style="font-size:15px">1</text><rect x="334" y="148" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="369" y="172" text-anchor="middle" style="font-size:15px">15</text><rect x="410" y="148" width="70" height="38" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:3 3"/><text class="bf-ts" x="445" y="172" text-anchor="middle" style="font-size:15px">9</text><line x1="252" y1="140" x2="252" y2="210" style="stroke:var(--bf-ink);stroke-width:2;stroke-dasharray:5 3"/><text class="bf-ts" x="500" y="164" text-anchor="start" style="font-size:14px">before the switch: 80 bytes</text><text class="bf-ts" x="500" y="186" text-anchor="start" style="font-size:14px">after the switch: 128 bytes</text></svg>
<figcaption>Words of more than 16 bytes are amber. The lengths are from two blocks of the Wikidata file, and the traffic is calculated from them and the source code. The equal spare room is our choice, made to compare the two. The switch falls after the third word has been looked up and before it is copied.</figcaption>
</figure>

At the switch, the first stretch has only looked up the 48-byte word, and has moved 8 bytes. The second has already copied a 19-byte word as well, and has moved 80. The first therefore leaves 200 bytes of this work for later, and the second leaves 128.

This matters as soon as there is a choice about what comes next. After the switch we might keep the present loop, or try one that copies long words differently, and its price depends on how many are left. No calculation from the effect on storage, the position of the switch and the total can supply that number, since the two stretches agree on all three. The descriptions have to be made together.

For this question the repair is small. Next to each record high we also note the effect and the work so far. When two stretches are joined, everything done in the first is added to the notes of the second. That is again the least that will do.

### When either of two things may happen

It remains to say what the description of a choice should be. Suppose one path switches and another does not. Neither has done any work so far, and one further unit of work follows if there was no switch. If we follow each path to its end, the worst case is one unit. Now summarise the choice first, by its earliest switch and its largest amount of work. The summary reads "switches, no work", the further unit is skipped, and the worst case comes out as zero.

This breaks the rule from section 5 that it must not matter whether alternatives are combined before or after the next step. There the rule could be taken for a formality. Here, breaking it
gives a price that is too low. The same loss can hide an error. Take one design that either finishes normally having overwritten the links, or gives up with them intact, and
another that finishes with them intact, or gives up having overwritten them. Both have the same two endings and the same worst effect on the links. If giving up means a restart, the first is safe, and the second is the mistake of section 5.

In both examples we forgot which outcome went with which history. Gordon's theory also allows a larger description that keeps them together. We had [written it down earlier](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/effect-quantales.md#6-can-the-same-algebra-price-a-plan) as a
reference, without a case that needed it. It describes a piece of code as a **relation**, a set of possible outcomes.

<figure class="bf-fig bf-formal" id="outcomes-with-work" markdown>
<p class="bf-title">Outcomes together with the work that led to them</p>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**1. Outcomes.** A piece of code is a set of triples $(s,w,t)$: from <span class="bf-fterm bf-c-steel">state</span> $s$, doing <span class="bf-fterm bf-c-steel">work</span> $w$, it can reach state $t$.
</div>
<div class="bf-fnote bf-c-steel" markdown>
<span class="bf-fnote-h">For the two stretches</span>
The state includes the spare room, whether the links survive, and whether we have switched. From the same $s$, one contains $(s,8,\text{switched})$ and the other $(s,80,\text{switched})$.
</div>
</div>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**2. One after the other.** The outcomes of the first are matched with the starts of the second, and the <span class="bf-fterm bf-c-amber">work is added</span>:

$$\begin{aligned}AB=\{(s,u+v,t)\mid{}&(s,u,r)\in A,\\&(r,v,t)\in B\}\end{aligned}$$
</div>
<div class="bf-fnote bf-c-amber" markdown>
<span class="bf-fnote-h">Why the match matters</span>
A continuation is charged only to paths that arrive in a state it can start from. Work that needs "not switched" is never added to a path that switched.
</div>
</div>

<div class="bf-fstep" markdown>
<div class="bf-fbody" markdown>
**3. Either may happen.** <span class="bf-fterm bf-c-green">Union</span>, $A\cup B$. Then $(A\cup B)C=AC\cup BC$ and $C(A\cup B)=CA\cup CB$.
</div>
<div class="bf-fnote bf-c-green" markdown>
<span class="bf-fnote-h">On the failed example</span>
Both paths are kept until the end, giving "switched, 0" and "not switched, 1". The worst case is 1 in either order.
</div>
</div>

<figcaption>Relations with union and composition are an example of Gordon's effect quantales, and the <a href="https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/investigation.md">journal</a> gives the argument for this version with work attached. A stale read must lead to a fault state that nothing leaves, so that an error is never mistaken for a path that cannot happen.</figcaption>
</figure>

The earlier descriptions are what we may keep of this one when the rest is not needed. If only a stale read of the links matters, the work can be forgotten, and five effects are enough. If only the total over a completed run matters, the states can be forgotten, and for the page lookups one count was enough. The two stretches pose a question for which we may forget neither.

We do not propose to list every outcome of a decoder, which could be enormous. The relation is a definition to check smaller summaries against: a summary is good enough for a question if forgetting the rest can never change the answer.

These amounts of work are derived from the word lengths and the source, and are exact for the operations they count. They are not predictions of time, and correcting
them need not improve the predictions that use them. The same replay showed that our cost map had missed 341 of 1.7 million long words, in a loop it did not observe. We
[corrected the count and fitted the prices again](https://github.com/lmmx/mibz2/blob/69e1a9877bab130f36712c875b0ee7257a2b11b3/docs/journal/2026-12-29-count-calibration/README.md), then compared both versions with recorded timings of blocks left out of the fit. On the i9, the root-mean-square error was
8.84 microseconds a block with either version on one thread, and 13.38 with either on ten.

The description and the prices are therefore accepted on different grounds. A description of the work is right if it agrees with what the program does, so the count should be corrected. A
price is good if it predicts times that were not used to fit it, and by that test we had no reason to change ours. A price must also be kept with the count it was fitted to. If we
priced one design from the old count and another from the corrected one, two identical designs would appear to differ.

## 11. What has been established, and what has not

Counts of work could not tell apart implementations that kept the same values in different ways, or foresee the work of a new one. How long each value is needed supplies part of what was missing, and the same facts decide whether memory may be reused. That decision depends on order, and on
reads that occur only after a failure, which is why a small algebra of ordered effects was useful. A price needs the copies and their sizes as well. For a total, one recorded number may then be enough. For a choice made part-way
through, the outcome and the work that led to it have to stay together, and the larger algebra is what lets us combine them without error.

The evidence is narrow. The script in section 8 recognises a few forms of expression in one version of one file, and does not understand Rust in general.
The argument that the edit is correct was made by hand, and the edited decoder has not been compiled or timed. The replays in sections 9 and 10 reconstruct the decoder's route on one file and agree with its recorded counts, but they are not a second decoder. The relation is a
piece of mathematics, with no tool built on it, and we have not yet used it to choose between two real continuations. The script is longer than the change it analyses, and we have not measured whether
the method saves any effort. Nor do counts become times without prices that have been measured and tested separately and, with several threads, the kind of information described in section 3.

The next step is a second case, before any larger tool. A natural candidate is the change in
[an earlier post](2026-12-26-using-what-the-last-stage-already-knew.md), where one stage wrote a list only for the next to read it once. The list's lifetime, its
copies and its readers are all known, and so is the time saved by removing it. The test is whether the same few rules recover the work removed, and show where a fallback would still need the
list.

The questions can be asked of any proposed change without a tool. Which values does it stop keeping, and what could still ask for them,
including after a failure? How much does each write really cover? Which copies make the design safe, and what do they cost? If the program can change course, what has been done by then, and what is left? And which number, perhaps one already recorded,
would settle whether the change is worth building?

---

**Sources:**

- Earlier posts: [performance described by a program](2026-12-17-performance-described-by-a-program.md), [the performance interface and idea generation](2026-12-18-performance-interface-and-ideation.md), [from cache traces to compiled loops](2026-12-19-from-cache-traces-to-compiled-loops.md), [costs defined by the proof](2026-12-19-costs-defined-by-the-proof.md), [unwritten output as scratch space](2026-12-22-unwritten-output-as-scratch-space.md) and [using what the last stage already knew](2026-12-26-using-what-the-last-stage-already-knew.md).
- Counting work: [the batching experiment](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-18-instruction-count-ideation-round3.md) and [its results](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/research/explorations/instruction-count-ideation/results/elim-screen.tsv), [the cost map](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-19-cost-map.md) and [the forecasting record](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/research/cost-map/calibration-record-2026-12-20.md).
- Which distinctions a cost model should keep: [performance interfaces](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-performance-interfaces/README.md), [gaps in the theory](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-performance-theory-gaps/README.md), and Exo and Weft for [mibz2](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-exo-and-weft/README.md) and [upigz](https://github.com/lmmx/upigz/blob/26037ed293bb9c84c1ea2fa1aee9c2a3946448f3/docs/journal/2026-12-29-exo-and-weft/README.md).
- polars-genson: [the validation on unseen workloads](https://github.com/lmmx/polars-genson/blob/ae35c7a083bca502cd70203b94f80daa5fc5581a/docs/journal/2026-12-28-cfar-v2-2-projector-calibration-and-validation.md) and, on a research branch, [the thread and host investigation](https://github.com/lmmx/polars-genson/blob/08aa0f11e1df53f5db6feb0da997b92d85c37910/research/v2_4/README.md).
- Storage effects: [the starting question](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/README.md), [the five effects](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/effect-quantales.md), [the search experiment](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/residual-search.md) with [its program](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/residual_search.py) and [output](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-storage-effects/residual-results.txt), and [upigz's circular history](https://github.com/lmmx/upigz/blob/26037ed293bb9c84c1ea2fa1aee9c2a3946448f3/docs/journal/2026-12-29-storage-effects/README.md).
- The page chains: [summary](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/README.md), [technical account](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/investigation.md), [script](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/page_evidence.py) and [output](https://github.com/lmmx/mibz2/blob/b859ecf365b591de409bae952431dfe3477b04b1/docs/journal/2026-12-29-tour-page-tail/results.txt).
- The switch: [three counts reconciled](https://github.com/lmmx/mibz2/blob/73525af9a8ec7082de7051c49ee2e077d49b554d/docs/journal/2026-12-29-evacuation-census/README.md), the page summary in [outline](https://github.com/lmmx/mibz2/blob/ec40a27782fa9d818aacc018c9508707994148d0/docs/journal/2026-12-29-evacuation-contract/README.md) and [in full](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-evacuation-contract/investigation.md) with [its program](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-evacuation-contract/contract.py), and storage, switching and work together in [outline](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/README.md) and [in full](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/investigation.md), with [the checks of the laws](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/laws.py) and [the replay](https://github.com/lmmx/mibz2/blob/37a2eab79a9c0d0b455efd75ecc2af248cf847b7/docs/journal/2026-12-29-tour-observations/evidence.py).
- Work and prices: [the corrected count and the timing test](https://github.com/lmmx/mibz2/blob/69e1a9877bab130f36712c875b0ee7257a2b11b3/docs/journal/2026-12-29-count-calibration/README.md), [in full](https://github.com/lmmx/mibz2/blob/69e1a9877bab130f36712c875b0ee7257a2b11b3/docs/journal/2026-12-29-count-calibration/investigation.md), with [its program](https://github.com/lmmx/mibz2/blob/69e1a9877bab130f36712c875b0ee7257a2b11b3/docs/journal/2026-12-29-count-calibration/calibration.py) and [output](https://github.com/lmmx/mibz2/blob/69e1a9877bab130f36712c875b0ee7257a2b11b3/docs/journal/2026-12-29-count-calibration/results.txt).
- Wend: [what steps do to each other](https://lmmx.github.io/wend/concepts/interference/), [what must be true on the disk](https://lmmx.github.io/wend/concepts/effects/) and [the semantics](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/docs/SEMANTICS.md).
