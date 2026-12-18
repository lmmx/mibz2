---
title: "What a performance interface has done for idea generation"
image: assets/social/blog-2026-12-18-performance-interface-and-ideation.png
description: "mibz2 now screens ideas against recorded traces of its own memory accesses before building them, which has made rejection far cheaper but has not yet improved the ideas."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# What a performance interface has done for idea generation

mibz2 now screens ideas against recorded traces of its own memory accesses before building them, which has made rejection far cheaper but has not yet improved the ideas.
{: .post-dek }

18 December 2026 · 12 min read · [Research synthesis](#conclusion)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

mibz2 is a bzip2 decoder written in Rust. Its aim is to decompress ordinary `.bz2` files as fast as the hardware allows. Release 0.5.33 decodes an 839 MB Wikidata JSON benchmark at [about 5.8 GB/s](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-carbon-moonshots.md) on a ten-core Intel Core i9-10900K, and the project's stated destination is 10 GB/s. Most recent progress has come from successive changes to the kernel that inverts the Burrows–Wheeler transform (BWT). Over the past month, new ideas for further speed have failed more and more often.

On 17 and 18 December the project built a piece of research tooling modelled on CFAR, a system for describing how code uses the CPU cache, which [the previous post](2026-12-17-performance-described-by-a-program.md) reviewed among seven papers on describing a program's cost. This note asks what that tooling has done to the way ideas are proposed and judged. It is written for a reader who has not followed the work. The short answer is that it has changed the economics of rejecting ideas a great deal, and their quality so far hardly at all. The rest of this note explains why, and what would change that.

## The problem the tool was meant to address

Decoding a bzip2 block takes several stages:

- Huffman decoding of the compressed bitstream.
- Undoing the move-to-front and run-length codes, which recovers the [last column](2026-12-08-taking-a-bwt-apart.md) of the BWT matrix.
- Inverting the transform. In mibz2 this is itself several passes. A construction phase (a first pass, an induction step that eliminates intervals, and a wiring step) builds a compact program describing the block. A walk, called the tour, follows that program's links. A spelling phase writes the output bytes.
- Undoing bzip2's initial run-length encoding, and checking each block's CRC-32.

A [profile taken on 17 December](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/README.md) found no stage above about 17% of CPU time: Huffman 12%, move-to-front 9%, construction's first pass 10%, induction 17%, wiring 5%, tour 8% and spelling 17%. A further 16% went to page faults on the first touch of freshly allocated output memory.

<aside class="il-gloss" markdown>**The Burrows–Wheeler transform** sorts every rotation of a block and keeps the last letter of each, which groups similar contexts together and makes the block easier to compress. Inverting it means following a permutation from row to row through a chain of dependent memory loads, which is why the walk's cache behaviour has drawn so much of the project's attention. [Taking a BWT apart](2026-12-08-taking-a-bwt-apart.md) sets out the structure in detail.</aside>

That flat profile has two consequences. The first follows from Amdahl's law: deleting any single stage outright would make decoding at most about 1.2 times faster. The second is a matter of evaluation cost. The measurements that decide production changes come from a single workstation with a shared queue. A typical idea therefore costs an implementation and a queued run before it is known to fail.

The cost of this arrangement became plain in mid-December. Three independent agent sessions proposed ambitious "moonshot" ideas, which were [ranked together](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/README.md), and a swarm of agents [built the leading candidates](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-17-moonshots/results.md). Almost none survived. Many had rested on claims about cache residency that nobody had checked before building: that a table would stay resident in the 256 KiB L2 cache, or that a worker's working set would fall below some size.

An earlier attempt to predict performance had not filled the gap. A [model reconstructed from the project's release history](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/research/performance-model/README.md) called 28 of 30 historical cases correctly (six releases, each at five thread counts). Its predicted sizes, however, correlated with the ten measured gains at a rank correlation of only 0.20. Its term for cache spill overstated the gain of release 0.5.10 roughly five- to eightfold, and predicted no change in CPU time for release 0.5.1, whose CPU time in fact rose by 10% at ten threads.

## What was built

[CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer) (Iyer, Argyraki and Candea, OSDI 2024) is an example of a *performance interface*: a description of a system's performance that is itself a program, and can be queried rather than merely read. CFAR splits the work in two. A *distillate* is a program that reproduces the sequence of memory accesses made by the original code, with addresses written as functions of the input and state. *Projectors* are separate programs that know nothing about the original code. Each takes any distillate and answers one question about it, such as how large its memory footprint is, how many cache misses it incurs, or whether its accesses depend on secret data. CFAR derives its distillates automatically by symbolic execution.

The mibz2 version, merged on 18 December as [PR #3659](https://github.com/lmmx/mibz2/pull/3659), takes a simpler and more concrete route. An instrumented copy of the inversion kernel's walk runs on real blocks. It records every load and store with its address, size and pipeline stage, and the earlier load on which the address depended. The result is a *recorded* distillate, not a symbolic one: a trace-driven instance of CFAR's architecture ([research/distillate](https://github.com/lmmx/mibz2/tree/10ad154a8970007c8805469679ef1410080c724f/research/distillate)).

The projectors live in a [separate crate](https://github.com/lmmx/mibz2/tree/10ad154a8970007c8805469679ef1410080c724f/research/projectors) with no dependency on mibz2, and read a plain, [documented log format](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/research/projectors/FORMAT.md). There are three:

- A **footprint** projector reports the working set and the LRU stack (reuse) distance of each stage.
- A **cache** projector replays the log through a set-associative model of the i9-10900K: a private 32 KiB L1 data cache and 256 KiB L2 per core, and a 20 MB L3 shared by several simulated workers.
- A **latency** projector reports the total memory traffic (the *work*) and the longest chain of dependent misses (the *span*). From these it estimates a time, given a stated number of misses that can be outstanding at once (*memory-level parallelism*).

The validation was careful:

- **Exactness.** The recorded walk reproduced the decoder's output and CRC exactly on all 233 blocks of the Wikidata benchmark handled by the main inversion kernel.
- **The cache simulator.** The development machine is a virtual machine without hardware performance counters, so the cache projector was checked against Valgrind's [Cachegrind](https://valgrind.org/docs/manual/cg-manual.html) simulator instead. It agreed within 0.014% on L1 data misses and 0.41% on last-level misses.
- **Timing.** A walk-time prediction was committed before the real walk was timed. It got the cost per retained row within 5%. It underestimated the total by 22%, almost all of it a fixed cost per output byte that the model did not include.
- **Release history.** For release 0.5.10 the projector overstated the gain by a factor of 1.8 to 2.8, against the old model's five to eight. For release 0.5.1 it predicted a 3% fall in CPU time where the measured change was a 10% rise.

The diagnosis was that two inputs are missing from the model. One is how many workers decode blocks at the same time, which the worker pool determines rather than the kernel. The other is that each L3 access slows as more cores become active. The tool is therefore accurate about a single kernel on a single block, and still imprecise about the effect of a whole release on the real machine.

## How it entered idea generation

The tool was used for ideation in two ways.

First, it re-examined the cache claims behind three of the leading moonshot ideas. Second, a [separate ideation session](https://github.com/lmmx/mibz2/blob/10ad154a8970007c8805469679ef1410080c724f/docs/journal/2026-12-18-neon-projected-ideas.md) on 18 December was asked to propose at least twenty ideas in three lanes: full decoding toward 10 GB/s; concurrency, meaning how workers share the L3 cache and how blocks are scheduled across cores; and changing the deliverable itself, for instance answering a query without producing every decompressed byte. Each idea was to be screened by one of three methods:

- run as a transformation of the recorded logs through the projectors;
- if the tools could not express it, killed or kept by the cheapest decisive scratch measurement;
- otherwise considered on paper, with the reason stated.

That session screened 25 ideas, kept nine and killed sixteen. Along the way it added a set of generic transformations to the projector crate: dropping a stage or a memory region, rescaling a region's element size, making stores bypass the cache, confining output to a small ring buffer, interleaving two blocks on one core, sharing regions between cores, and simulating simultaneous multithreading. It treated differences under 8.5% as noise, the size of the variation that branch-alignment effects alone can produce on these builds.

## What changed

### Ideas now fail before they are built

The most direct effect is on when ideas fail. The moonshot swarm spent a full cycle of implementation discovering that its candidates lost. The screening session reached sixteen rejections in one sitting, each with a number attached, and without using the workstation at all. For a project whose scarcest resource is that workstation's queue, this is a large change. An idea that the projectors can express, and that cannot clear the noise floor even under idealised assumptions, no longer needs to be built to be dismissed.

### Premises have become measurements

The second effect is that claims which had previously been argued over became quantities. The walk touches about 1,382 KiB per block. A whole worker decoding one block touches about 1,751 KiB, of which 879 KiB is the block's own output; no idea that leaves the output in place can bring a worker below that. The table of links followed during the walk costs 4.0 bytes per retained row and overflows the L2 cache on 232 of the 233 blocks.

Construction's cache misses are almost all first touches of memory not previously used. Shrinking a table so that it fits a cache therefore cannot help construction; only touching fewer lines can. One moonshot had assumed a per-worker budget of 350 KiB. The measured figure was five times larger.

The most consequential correction concerned the idea that had headed the combined moonshot ranking: writing each output byte once, with non-temporal (cache-bypassing) stores. Projected on the recorded walk, it made the walk 1.9 times *slower*, because the walk reads back regions of its own output during later steps. An idea ranked first by argument was ranked last by measurement, before anyone wrote it.

### The search has been redirected

The third effect may matter most in the long run: the screen showed where cost no longer lies. Nearly every idea that reshaped memory traffic within the existing pipeline fell below the noise floor. On a representative block the fixed cost per output byte came to about 131 µs, of which only about 31 µs was read-for-ownership misses on the output buffer. The remainder is computation. Memory behaviour was the lens through which most mibz2 work of the past month had been conceived, and it is no longer the main lever.

<aside class="il-gloss" markdown>**A read-for-ownership miss** occurs when a core writes to a cache line it does not hold: before the store can complete, the line must be fetched so that the bytes not being written are preserved. Herein lies the whole appeal of non-temporal stores, which skip that fetch, and the reason they fail when the code later reads its own output back.</aside>

The session also put bounds on ideas that change what the decoder delivers. The compact program from which the walk spells its output holds about 0.127 entries per output byte, so code that processed that program instead of the bytes would take about eight times fewer steps, not a hundred. Between 13% and 30% of occurrences of common JSON keys straddle two entries, and resolving them needs the walk's ordering. Stopping after Huffman decoding and the recovery of the BWT's last column took about a third of the time of a full decode. That is a ceiling of roughly threefold for any query that must examine a whole file this way.

These figures turn vague hopes of "orders of magnitude" into specific factors, and they show where such factors could and could not come from.

## What has not changed

### A filter, not a source of ideas

The performance interface is a filter, not a generator. Nothing in a distillate or a projector proposes a new mechanism. The nine ideas that survived the screen are modest: improvements to the walk of roughly 10–25% under assumptions not yet confirmed on real hardware, which is a few percent of a whole decode. A considerable share of the proposals were re-screens of approaches already recorded as dead ends, now given numbers. Making rejection cheap has not, by itself, made the proposals better.

### Proposals bend toward what the tool can measure

The tool also shapes what gets proposed. A session asked to screen its ideas with the projectors will propose ideas the projectors can price. In the first round those were overwhelmingly transformations of memory layout and memory traffic, because memory was the only thing the tools could see. This is the [streetlight effect](https://en.wikipedia.org/wiki/Streetlight_effect){ .il-ref }: the search concentrates where measurement is possible, not where the answer is most likely to be. Since the same round showed that memory is no longer the main cost, the effect worked directly against finding something useful.

### Survivors cluster in the tool's blind spots

A subtler problem lies in what survives the screen. The screen removes ideas whose failure it can detect. The ideas left over therefore over-represent those whose likely failure it cannot detect. Each of the three leading survivors depends on a property the projectors do not model:

- **Streaming output through a small ring buffer** depends on the walk emitting bytes in order, and the non-temporal-store result suggests it partly does not.
- **Running more independent chains in the walk at once** depends on register pressure. An earlier version of that idea died from register spilling, which a recorded memory log cannot see.
- **Searching the BWT directly, without inverting it,** depends on the answers being correct. bzip2 applies a run-length encoding *before* the BWT, so a pattern containing four or more repeated bytes does not appear in the transformed text in its original form. Matches can also wrap around the end of a block, or span two blocks. None of this had been checked against a reference decoder when the idea was ranked first.

Without explicit checks for these blind spots, "survived the screen" partly means "failed in a way the screen could not observe".

### Precise numbers, untested assumptions

The tool also produces precise-looking numbers from transformations that carry strong assumptions. The streaming-ring idea was reported as cutting the walk's DRAM fills and writebacks by 99.9%. That figure follows almost entirely from assuming that the consumer takes every byte out of cache as soon as it is written. The direct-search idea was reported in "gigabytes per second equivalent": output bytes the search never produces, counted as though it had produced them. A projection is exact *given its inputs*. When the inputs are idealised, the exactness is a property of the arithmetic, not of the prediction.

### Gains are not yet calibrated

Finally, gain sizes are not yet calibrated against the machine that matters. The validation so far shows that the projectors count misses correctly and estimate per-row costs well on a virtual machine. On the i9, the best release-level prediction still misses by a factor of about two, and the two missing inputs (concurrent workers and L3 latency under load) are exactly what most concurrency ideas depend on.

## Conclusion

So far the performance interface has made ideas far cheaper to evaluate and has aimed the search better, mainly by showing where cost no longer lies. It has not yet made the ideas themselves better, and in one respect it has made them worse: proposals bent toward what it could measure, at a time when what it could measure had ceased to be the main cost.

Three changes would alter that balance:

- **A projector for computation.** Per-stage instruction counts, which the existing traces already contain, combined with a simple model of instruction issue and validated against Cachegrind's instruction counts. This would let the screen see the costs that remain, so that ideas which reduce work, not misses, can be judged on equal terms.
- **Calibration on the target machine.** One run on the i9 that measures L3 latency against the number of active cores, last-level cache misses at six and seven concurrent workers before and after release 0.5.10, and the current walk's time per block. The projector's predictions for these are already committed, so the run is an out-of-sample test.
- **Explicit blind-spot checks.** Any idea that survives the screen should be required to state, and pass, a check for each property the tool cannot see: emission order, register pressure, and the exactness of any changed deliverable.

Until those are in place, the right way to read the tool's verdicts is asymmetric. A rejection is trustworthy when an idea fails to clear the noise floor even under assumptions that favour it. An acceptance is a hypothesis about a property the tool may not be able to see, and should be tested as one.
