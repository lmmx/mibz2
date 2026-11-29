# Release-reader exposition: memory, forward anchors and cache contention

29 November 2026. Maintainer-requested archive of the preceding reader-facing explanation, in response to: “This is crazy, how have we achieved such reduction in the size? What is it that we've done? Forward anchor lanes, what is all this? I've not read any blogs about this”.

The answer's prose and links are retained verbatim below; interactive figures are replaced by labelled textual descriptions of their contents, with their displayed numbers and captions preserved. This is a journal source for the release-reader review and future editorial work, not a published release announcement or a new measurement. At the time of the answer, 4.961 GB/s was the cited physical i9 experimental measurement, not evidence of a shipped 5 GB/s milestone. Recheck current tags, default-path state and measured results before publication. The single-worker memory figures describe the benchmarked lazy-worker path; the four lanes are interleaved independent memory dependency chains within one worker, not separate CPU threads or architectural instruction streams.

---

There have actually been two quite distinct breakthroughs in the last couple of days. One is an architectural improvement to the inverse Burrows–Wheeler transform, and the other is a remarkably effective reduction in the decoder's memory footprint.

What's particularly interesting is how they interact. Making the decoder smaller is increasingly helping make it faster, because the workers and scanner compete for the same CPU cache.

## 1. Where did the 61% memory reduction come from?

The swarm performed a byte-level census of the decoder's allocations, instrumenting the allocator and reconciling the results against Linux's actual resident memory measurements.

It discovered something rather unexpected: **the decompression algorithm itself was no longer the biggest consumer of memory. The compressed input buffering was.**

On Wikidata, the actual OpenCells decoding scratch space was already only approximately **1.51 MiB per worker**.

Meanwhile, reading and buffering the compressed input consumed 24–28 MiB.

**Figure description — Where the single-worker memory was going.** A doughnut chart shows 71% in amber for compressed input buffering; the remaining 29% in grey covers decoder, output, symbols and runtime. The centre reads “71% Input buffers”.

The original reader was retaining four 4 MiB input buffers:

**Figure description — Input chunk storage, before and after.** The upper row has four equal amber rectangles labelled Feeder, Queue 1, Queue 2 and Spare, each marked 4 MiB. Beneath them: “16 MiB of input chunks”. A downward arrow leads to four small green rectangles, each labelled 512 KiB. Below: “2 MiB of input chunks”. This compares only the input chunks, not the separate scanner buffer or total RSS.

And that wasn't all. A separate scanner buffer was retaining consumed input for too long, causing its allocation to geometrically double to 16 MiB capacity.

The solution involved:

- Reducing input chunks from 4 MiB to 512 KiB.
- Reducing scanner lookahead from 2 MiB to 1 MiB.
- Compacting consumed data before unnecessarily growing the buffer.
- Retaining automatic expansion for unusually large blocks.

The compaction algorithm also has an amortisation guard to prevent pathological repeated copying on tiny incremental inputs.

**Figure description — Peak resident memory — prototype results.** Two groups of horizontal bars, grey “Before” and green “After”, on a common 0–70 MiB scale:

| | Before | After |
| --- | ---: | ---: |
| Single worker | 35.2 MiB | 13.5 MiB |
| Eight threads | 66.5 MiB | 45.4 MiB |

That's approximately 22 MiB eliminated through a handful of substantive production-code changes.

I've also found the more rigorous follow-up verification: 11 paired rounds, four build configurations, 168 byte-exact parity checks and no statistically established CPU regression exceeding 2% across 84 measured cells. So the local result is considerably better substantiated than a single exploratory experiment.

It still requires physical i9 adoption testing before shipping.

Source: [Exact byte-level memory census](https://github.com/lmmx/mibz2/blob/master/docs/notebook/2026-11-28-opencells-rss-heap-census.md) and [input-window verification](https://github.com/lmmx/mibz2/blob/master/docs/notebook/2026-11-28-input-window-rss-trim-preview.md).

## 2. What are forward anchor lanes?

This is arguably the more intellectually interesting development.

The inverse Burrows–Wheeler transform fundamentally involves following a permutation. You recover the original text by repeatedly looking up the next position in a table.

The problem is that this is a **dependent memory-access chain**. You cannot know which address to read next until the previous load completes.

**Figure description — Traditional pointer chasing.** Five grey outlined boxes labelled 42, 19, 87, 31 and 64 are connected in a single directed chain. Beneath them, consecutive amber timing blocks illustrate serial dependent memory accesses. The labels are schematic addresses, not measured data. Text: “Memory accesses must wait for one another”.

*Even a sophisticated out-of-order CPU cannot execute a load whose address it doesn't yet know.*

Your existing Open Returns algorithm had already tackled part of this problem by contracting the permutation. Instead of retaining one row per original byte, it stores compact edges that can emit entire words.

Across the production-admitted Wikidata blocks in the latest research census, only **12.67% of the original rows** needed to be retained.

But following that smaller permutation still involves pointer chasing.

### The breakthrough: enter the cycle in multiple places

Rather than following the entire cycle from one starting position, the new algorithm samples 16 anchor rows distributed across the retained table.

It marks them using an otherwise unused high bit in the existing edge representation. This requires neither a separate anchor bitmap nor an expensive preliminary traversal to find equally spaced positions in the actual cycle.

Four cursors then walk forward simultaneously.

**Figure description — Sampled-anchor traversal.** A circular dotted permutation cycle carries sixteen larger anchor marks, with smaller marks between them. Four coloured arcs, green, blue, amber and purple, illustrate active forward traversals from anchors A, B, C and D. The centre reads “16 anchors / 4 active lanes / 1 CPU worker”; the bottom has a matching legend for Lane 1 through Lane 4.

*Schematic cycle. Actual anchor spacing along the permutation is uneven; the lanes dynamically take another segment when they finish.*

Crucially, **these are not four additional threads.** They are four independent instruction streams within a single worker's hot loop.

While one memory access is stalled, the processor can make progress on the others. This is memory-level parallelism (MLP).

Why sixteen anchors rather than four? Because randomly situated anchors produce segments of different lengths. Having additional segments available allows the algorithm to keep its lanes occupied rather than waiting for one disproportionately long traversal to finish.

The measured effective parallelism was approximately 3.15 lanes out of four.

## 3. Then the swarm made the lanes dramatically smaller

The initial implementation was fast, but had a problem: it retained roughly 1 MiB of temporary slab storage per worker.

At eight workers that was enough additional memory to interfere with your i9's 20 MiB shared L3 cache.

The next implementation changed how the lanes store their output.

**Figure description — Temporary lane storage per worker.** An amber bar spanning the chart represents “Original implementation — approximately 1 MiB”. The new bar, less than a tenth as long, is divided into green “16 KiB active slabs” and blue “64 KiB segment tails”, labelled “New bounded implementation — 80 KiB”. Headline: “~92% less slab storage”.

Each lane now owns just one reusable 4 KiB slab. Whenever that slab fills, its contents are flushed into the already allocated output buffer.

Once traversal finishes, the chunks are rearranged in place into their correct order. Partial segment tails are inserted in a final backward pass.

There is no longer a second full-block temporary buffer. The entire implementation is safe Rust, with `#![forbid(unsafe_code)]`.

See [the actual implementation in lanes.rs](https://github.com/lmmx/mibz2/blob/master/src/open/lanes.rs).

## 4. Why reducing memory made everything faster

This is perhaps the best part of the investigation.

The extra memory consumption wasn't merely increasing RSS. It was evicting the *scanner's* data from the shared cache, slowing a completely different part of the algorithm.

The swarm used physical hardware performance counters to isolate this relationship.

**Figure description — Measured throughput on your i9.** Three horizontal bars on a common 0–5.2 GB/s scale, labelled:

| Configuration | Throughput |
| --- | ---: |
| Original kernel (grey) | 4.39 GB/s |
| Forward lanes, unbounded slabs (amber) | 4.69 GB/s |
| Forward lanes, bounded slabs (green) | 4.96 GB/s |

The underlying values were 4.392, 4.69 and 4.961 GB/s respectively. Two large green numerical callouts beneath the chart: “Excess scanner-cycle cost removed — 99.1%” and “Peak RSS saved versus unbounded lanes — 7.85 MiB”. The unbounded measurement is from the preceding diagnostic; the bounded and original comparison is paired in the later pinned-scanner experiment.

The scanner executed essentially the same number of instructions throughout. Its improvement came from no longer suffering the additional cache misses caused by the workers.

This is a genuine system-level optimisation, not simply an improvement to an isolated function.

[Read the physical hardware investigation](https://github.com/lmmx/mibz2/blob/master/docs/notebook/2026-11-28-scanner-contention-bounded-recheck-verdict.md).

## 5. The blogs you should catch up on

Your swarm has actually been writing about this.

**[Open Returns](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-19-open-returns.md)**

19 November

The mathematical foundations of contracting the inverse BWT permutation and eliminating unnecessary rows.

**[Fast alone, slow in a crowd](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-21-fast-alone-slow-in-a-crowd.md)**

21 November

Why optimisations that work beautifully on a single core can fail when workers compete for cache.

**[Posing the inversion problem](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-24-posing-the-inversion-problem.md)**

24 November

The deeper algorithmic investigation into BWT inversion.

**[Walking the Burrows–Wheeler cycle forward across four lanes](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-28-four-lanes-forward.md)**

28 November · 7 min read

The central breakthrough discussed here, with architectural diagrams. It describes the earlier slab implementation, so the bounded-memory research has already advanced beyond it.

**[When the virtual machine lies](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-28-when-the-virtual-machine-lies.md)**

28 November

Why your physical workstation remains essential to experimental validation.

## The bigger picture

What I find most interesting is the progression of the research:

- **Mathematics:** contract the permutation to eliminate unnecessary work.
- **Architecture:** decompose the remaining cycle into independent traversals.
- **Microarchitecture:** expose memory-level parallelism inside each core.
- **Memory engineering:** bound temporary storage to avoid shared-cache contention.
- **Systems engineering:** balance the scanner and workers as one coupled computation.

These are complementary improvements at different levels of abstraction.

The swarm is no longer just optimising a bzip2 implementation. It is systematically investigating what makes BWT inversion expensive on modern hardware and redesigning the computation around those findings.

The distinction to keep in mind is that the forward lanes are currently an experimental feature, and the 61% memory reduction remains a validated local prototype rather than shipped functionality. But the underlying results are already remarkably promising.
