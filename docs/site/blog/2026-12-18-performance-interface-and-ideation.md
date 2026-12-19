---
title: "What a performance interface has done for idea generation"
image: assets/social/blog-2026-12-18-performance-interface-and-ideation.png
description: "Recorded traces killed about thirty ideas without building them, caught the top one as a slowdown and showed memory is no longer the main cost."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# What a performance interface has done for idea generation

Recorded traces killed about thirty ideas without building them, caught the top one as a slowdown and showed memory is no longer the main cost.
{: .post-dek }

18 December 2026 · 12 min read · [Research synthesis](#conclusion)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

mibz2 is a bzip2 decoder written in Rust. Its aim is to decompress ordinary `.bz2` files as fast as the hardware allows. On a ten-core Intel Core i9-10900K, release 0.5.33 decodes an 839 MB Wikidata JSON benchmark at [about 5.8 GB/s](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-carbon-moonshots.md), against a stated destination of 10 GB/s. Most recent progress came from successive changes to the kernel that inverts the [Burrows–Wheeler transform](2026-12-08-taking-a-bwt-apart.md) (BWT). Over the past month, however, new proposals for further speed failed more and more often once built.

On 17 and 18 December the project built a piece of research tooling modelled on [CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer), a system for describing how code uses the CPU cache that [the previous post](2026-12-17-performance-described-by-a-program.md) reviewed among seven papers on executable cost models. In its first day of use, that tooling changed how mibz2 searches for speed in three concrete ways. Across two screening sessions it killed roughly thirty ideas with numbers before anyone wrote a line of decoder code. It caught the top-ranked proposal from an earlier round as a slowdown before anyone built it. And it showed that memory traffic is no longer mibz2's main cost, redirecting the search toward computation. The tool also exposed specific gaps that the next instruments have to close. Together, its strengths and blind spots yield a working method: trust its rejections, and test its acceptances.

## The problem the tool was meant to address

Decoding a bzip2 block takes several stages:

- Huffman decoding of the compressed bitstream.
- Undoing the move-to-front and run-length codes, which recovers the [last column](2026-12-08-taking-a-bwt-apart.md) of the BWT matrix.
- Inverting the transform. In mibz2 this is itself several passes. A construction phase (a first pass, an induction step that eliminates intervals, and a wiring step) builds a compact program describing the block. A walk, called the tour, follows that program's links. A spelling phase writes the output bytes.
- Undoing bzip2's initial run-length encoding, and checking each block's CRC-32.

<aside class="il-gloss" markdown>**The Burrows–Wheeler transform** sorts every rotation of a block and keeps the last letter of each, grouping similar contexts together so the block compresses better. Inverting it means following a permutation from row to row through a chain of dependent memory loads, which is why the walk's cache behaviour drew so much of the project's attention. [Taking a BWT apart](2026-12-08-taking-a-bwt-apart.md) sets out the structure in detail.</aside>

A [profile taken on 17 December](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/README.md) found no stage above about 17% of CPU time. Induction and spelling took 17% each, while Huffman took 12% and construction's first pass took 10%. Move-to-front took 9%, the tour 8% and wiring 5%, with a further 16% spent on page faults on the first touch of fresh output memory.

That flat profile has two consequences. The first follows from Amdahl's law: deleting any single stage outright would make decoding at most about 1.2 times faster. The second is evaluation cost. The measurements that decide production changes come from a single workstation with a [shared queue](2026-12-03-physical-experimentation-and-research-autonomy.md), so a typical idea costs an implementation and a queued run before it is known to fail.

The cost of that arrangement became plain in mid-December. Three independent agent sessions proposed ambitious "moonshot" ideas, which were [ranked together](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/README.md), and a swarm of agents [built the leading candidates](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/results.md). Almost none survived. Many had rested on unchecked claims about cache residency: that a table would fit in the 256 KiB L2 cache, or that a worker's working set would stay below a given size.

An earlier attempt to predict performance had not filled the gap. A [model reconstructed from the project's release history](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/research/performance-model/README.md) called 28 of 30 historical cases correctly across six releases and five thread counts. Its predicted sizes, however, correlated with the ten measured gains at a rank correlation of only 0.20. Its cache-spill term overstated release 0.5.10's gain roughly five- to eightfold. For release 0.5.1 it predicted no change in CPU time, whereas measured CPU time rose by 10% at ten threads.

## What was built

[CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer) (Iyer, Argyraki and Candea, OSDI 2024) is an example of a *performance interface*: a description of a system's performance that is itself a program and can be queried. CFAR splits the work in two. A *distillate* reproduces the original code's memory accesses as functions of the input and state. *Projectors* are separate programs that know nothing about the original code. Each takes any distillate and answers one question about it, such as working-set size, cache misses or whether accesses depend on secret data. CFAR derives its distillates automatically by [symbolic execution](2026-12-17-performance-described-by-a-program.md).

The mibz2 version, merged on 18 December as [PR #3659](https://github.com/lmmx/mibz2/pull/3659), takes a simpler, more concrete route. An instrumented copy of the inversion kernel's walk runs on real blocks. It records every load and store with its address, size, pipeline stage and the earlier load on which the address depended. The result is a *recorded* distillate rather than a symbolic one: a trace-driven instance of CFAR's architecture ([research/distillate](https://github.com/lmmx/mibz2/tree/10ad154a8970007c8805469679ef1410080c724f/research/distillate)).

The projectors live in a [separate crate](https://github.com/lmmx/mibz2/tree/10ad154a8970007c8805469679ef1410080c724f/research/projectors) with no dependency on mibz2, and read a plain, [documented log format](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/research/projectors/FORMAT.md). There are three:

- A **footprint** projector reports the working set and the LRU stack (reuse) distance of each stage.
- A **cache** projector replays the log through a set-associative model of the i9-10900K. Each core gets a private 32 KiB L1 data cache and 256 KiB L2, and simulated workers share a 20 MB L3.
- A **latency** projector reports the total memory traffic (the *work*) and the longest chain of dependent misses (the *span*). From these it estimates a time, given a stated number of misses that can be outstanding at once (*memory-level parallelism*).

The validation was careful:

- **Exactness.** The recorded walk reproduced the decoder's output and CRC exactly on all 233 blocks of the Wikidata benchmark handled by the main inversion kernel.
- **The cache simulator.** Because the development machine is a virtual machine without hardware performance counters, the cache projector was checked against Valgrind's [Cachegrind](https://valgrind.org/docs/manual/cg-manual.html) simulator instead. It agreed within 0.014% on L1 data misses and 0.41% on last-level misses.
- **Timing.** A walk-time prediction was committed before the real walk was timed. It got the cost per retained row within 5%, while underestimating the total by 22% because of a fixed cost per output byte omitted from the model.
- **Historical releases.** For release 0.5.10 the projector overstated the gain by a factor of 1.8 to 2.8, down from the old model's five to eight. For release 0.5.1 it predicted a 3% fall in CPU time against a measured 10% rise.

The diagnosis identified two missing inputs. One is how many workers decode blocks at the same time, which the worker pool determines rather than the kernel. The other is that each L3 access slows as more cores become active. The tool is therefore accurate about a single kernel on a single block, while remaining imprecise about a whole release on the physical machine.

## How it entered idea generation

The tool entered ideation in two ways. First, it re-examined the cache claims behind three of the leading moonshot proposals. Second, two independent agent sessions on 18 December used the recorded traces to propose and screen new ideas across three lanes. Those lanes covered full decoding toward 10 GB/s, concurrency across cores sharing L3, and changing the deliverable itself, such as answering a query without producing every decompressed byte. Each proposal had to be screened in one of three ways:

- run as a transformation of the recorded logs through the projectors;
- if the tools could not express it, killed or kept by the cheapest decisive scratch measurement;
- otherwise settled by counting and arithmetic, with the reason stated.

The [first screening session](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-18-neon-projected-ideas.md) screened 25 ideas, kept nine and killed sixteen. It also added generic transformations to the projector crate, covering dropped stages or regions, rescaled elements, cache-bypassing stores, ring-buffered output, interleaved blocks, shared regions and simultaneous multithreading. A [parallel screening session](https://github.com/lmmx/mibz2/blob/e13c5664e97c0c3766c96df12e90f02551753b5a/docs/journal/2026-12-18-projected-ideas/README.md) on the same day screened 21 ideas, kept three and killed eighteen. Both sessions treated differences under 8.5% as noise, matching the swing that branch-alignment effects alone produce on these builds.

## What changed

### About thirty ideas failed before anyone built them

The most direct effect is on when ideas fail. The moonshot swarm spent a full cycle of implementation discovering that its candidates lost. On 18 December, the two screening sessions reached 34 rejections across 46 proposals — roughly thirty distinct ideas once overlaps between the two lists are set aside. Every rejection carried a number, and none touched the workstation. For a project whose scarcest resource is that workstation's queue, that changes the economics of search. An idea that the projectors can express, and that cannot clear the 8.5% noise floor even under idealised assumptions, is dismissed before anyone writes production code.

### Premises became measurements, and the top proposal reversed

The second effect is that claims which had previously been argued over became quantities. The walk touches about 1,382 KiB per block. A whole worker decoding one block touches about 1,751 KiB, of which 879 KiB is the block's own output. No idea that leaves the output in place can bring a worker below that floor. The table of links followed during the walk costs 4.0 bytes per retained row and overflows the 256 KiB L2 cache on 232 of the 233 blocks.

Construction's cache misses are almost all first touches of memory not previously used. Shrinking a table so that it fits a cache therefore cannot help construction; only touching fewer lines can. One moonshot had assumed a per-worker budget of 350 KiB, whereas the measured figure was five times larger.

The sharpest correction overturned the idea that had headed the combined moonshot ranking: writing each output byte once with non-temporal (cache-bypassing) stores. Projected on the recorded walk, bypassing the cache made the walk 1.9 times *slower*, because the walk reads back regions of its own output during later steps. An idea ranked first by argument was caught as a slowdown and ranked last by measurement, before anyone wrote it.

### The search moved off memory traffic

The third effect redirects the search itself: the screen showed where cost no longer lies. Nearly every idea that reshaped memory traffic within the existing pipeline fell below the 8.5% noise floor. On a representative block the fixed cost per output byte came to about 131 µs, of which only about 31 µs was read-for-ownership misses on the output buffer. The remaining 100 µs is computation. Memory behaviour had been the lens through which most mibz2 work of the past month was conceived, and the screen proved it is no longer the main cost.

<aside class="il-gloss" markdown>**A read-for-ownership miss** occurs when a core writes to a cache line it does not hold: before the store can complete, the line must be fetched so that the bytes not being written are preserved. Herein lies the whole appeal of non-temporal stores, which skip that fetch, and the reason they fail when the code later reads its own output back.</aside>

The screens also put hard bounds on ideas that change what the decoder delivers. The compact program from which the walk spells its output holds about 0.127 entries per output byte. Code that processes that program instead of decoded bytes therefore takes about eight times fewer steps, not a hundred. Between 13% and 30% of occurrences of common JSON keys straddle two entries, and resolving them needs the walk's ordering. Stopping after Huffman decoding and recovering the BWT's last column took about a third of a full decode. That sets a ceiling of roughly threefold for any query that examines a whole file this way.

Those figures turn vague hopes of "orders of magnitude" into measured factors, and show where gains can and cannot come from.

## The gaps the next tools have to close

The memory interface did its job cleanly, and its failures are equally specific. Each limitation marks a concrete gap that the next layer of tooling has to close.

### A filter, not a generator

A performance interface filters ideas; it does not generate them. Nothing in a distillate or a projector invents a new algorithm. In the first session, the nine surviving ideas were modest improvements to the walk of roughly 10–25% under assumptions still unconfirmed on the i9, worth a few percent of a whole decode. Many screened proposals were re-tests of recorded dead ends now given numbers. Clearing bad ideas cheaply frees time for better proposals, but the proposals still have to come from somewhere else.

### The streetlight effect

Because the tool only measures memory traffic, sessions asked to screen with it naturally proposed transformations of memory layout and cache traffic. That is the [streetlight effect](https://en.wikipedia.org/wiki/Streetlight_effect){ .il-ref }: the search concentrates where measurement is cheap, not where the bottleneck sits. Once the memory screen itself proved that memory traffic no longer leads mibz2's costs, a memory-only streetlight pointed away from the remaining work. Closing that gap means extending the interface to measure computation.

### Survivors cluster in the tool's blind spots

A screen removes every idea whose failure it can detect. By selection, the ideas that pass over-represent those whose likely failure the tool cannot observe. Each of the three leading survivors from the first session depended on a property absent from the memory projectors:

- **Streaming output through a small ring buffer** depends on the walk emitting bytes in order, and the non-temporal-store result showed it partly does not.
- **Running more independent chains in the walk at once** depends on register pressure. An earlier version of that idea died from register spilling, which a recorded memory log cannot see.
- **Searching the BWT directly, without inverting it,** depends on exactness. bzip2 applies run-length encoding *before* the BWT, so a pattern with four or more repeated bytes does not appear in the transformed text in its original form. Matches can also wrap around a block or span two blocks, and none of those cases had been checked against a reference decoder when the idea was ranked first.

Each blind spot defines a mandatory check: emission order, register pressure and deliverable exactness must be tested directly whenever an idea clears the memory screen.

### Precise arithmetic on idealised inputs

Projectors return exact numbers for the transformations they are handed, even when those transformations carry strong assumptions. The streaming-ring idea cut the walk's modelled DRAM fills and writebacks by 99.9%. That figure follows almost entirely from assuming the consumer drains every byte out of cache the moment it is written. Direct BWT search was reported in "gigabytes per second equivalent", counting output bytes the search never produces as though it had produced them. A projection is exact given its inputs; checking the assumptions behind those inputs has to stay part of the screen.

### Uncalibrated sizing on the target machine

Finally, effect sizes still need calibration on the physical i9. Validation on the virtual machine showed that the projectors count misses accurately and estimate per-row costs within 5%. At release scale on the i9, however, the best prediction still missed by a factor of about two. The two inputs absent from the model — concurrent active workers and L3 latency under load — are exactly what multi-core concurrency ideas depend on.

## Conclusion

In its first day, the performance interface delivered three concrete results. It killed roughly thirty ideas with numbers without building them. It caught the top-ranked moonshot proposal as a 1.9× slowdown before anyone wrote a line of it. And it established that memory traffic is no longer mibz2's main cost, redirecting the search toward computation.

It also identified the exact gaps the next tools have to close:

- **A projector for computation.** Per-stage instruction counts, already present in the traces, paired with a model of instruction issue and validated against Cachegrind. That lets ideas which cut compute work be priced beside memory ones.
- **Calibration on the target machine.** One i9 run measuring L3 latency against active cores, last-level cache misses at six and seven concurrent workers before and after release 0.5.10, and current walk time per block. Because the projector's predictions are already committed, that run is an out-of-sample test.
- **Explicit blind-spot checks.** Every survivor must state and pass direct checks for the properties the memory model cannot observe: emission order, register pressure and the exactness of any changed deliverable.

Those strengths and limits define an asymmetric working method: **trust the tool's rejections, and test its acceptances.** When an idea fails to clear the 8.5% noise floor even under assumptions that favour it, the rejection stands without building code. When an idea survives, treat that survival as a hypothesis about what the screen cannot see, and test that property directly.

Update, 19 December 2026: what happened next is in [From cache traces to compiled loops](2026-12-19-from-cache-traces-to-compiled-loops.md).
