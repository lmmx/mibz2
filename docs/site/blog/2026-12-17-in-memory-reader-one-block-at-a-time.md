---
title: "Decoding a compressed file held in memory one block at a time"
image: assets/social/blog-2026-12-17-in-memory-reader-one-block-at-a-time.png
description: "With the compressed file already in memory, nine workers decode its blocks in any order while the application streams them at over 6 GB/s on ten cores."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Decoding a compressed file held in memory one block at a time

With the compressed file already in memory, nine workers decode its blocks in any order while the application streams them at over 6 GB/s on ten cores.
{: .post-dek }

17 December 2026 · 13 min read · [Research result](#6-what-we-do-not-know-yet)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

A program that processes a large compressed dump (a Wikidata export, a year of logs, a genome
archive) usually wants one of two things from the decompressor. It may want the whole output as
one array, to index or search at random. More often it only needs to see every byte once, in
order, as a parser does. mibz2 has served the first need with a call that returns one vector
holding the entire output, and the second with an ordinary streaming reader, one that implements
Rust's standard [`Read`](https://doc.rust-lang.org/std/io/trait.Read.html) and
[`BufRead`](https://doc.rust-lang.org/std/io/trait.BufRead.html) interfaces.

Since release 0.5.27 there is a third route, for the common case where the compressed file is
already in memory (read into a vector, or memory-mapped).
[`BzReader::parallel_in_memory`](https://docs.rs/mibz2/0.5.32/mibz2/struct.BzReader.html#method.parallel_in_memory)
is still a streaming reader: the application sees an ordinary stream of bytes in order. Inside,
because it can look anywhere in the compressed input, it does away with the single thread that
feeds every worker in the ordinary reader. Workers find block boundaries for themselves and decode
whole blocks, and the application's thread follows the chain of blocks and *lends* each finished
block to the caller in turn. On our ten-core test machine, streaming 838.8 MB of Wikidata with
every CPU available to it, it reached 6.6 GB/s in the 0.5.32 release, about 18% more throughput than the ordinary reader given
the same input in memory, and it never holds the whole output.

Three qualifications belong with that figure, and this post keeps them with it. In that release the
new decoder runs only on the machine it was tuned for, from ten requested threads, and only when the
process may use every CPU (0.5.34 and 0.5.36 have since widened this, as the updates in
[section 4](#4-when-does-the-new-decoder-run) describe); everywhere else the reader is exactly the ordinary one, and in one of those
places it is measurably a little slower. Its speed is compared only with the other streaming
reader, never with the whole-output call, because the two do different jobs. And its memory story
is a comparison of jobs, not of speeds.

[Section 1](#1-what-feeds-the-workers-in-the-ordinary-reader) describes what the ordinary reader
does and where it stalls, and [section 2](#2-decoding-whole-blocks-found-anywhere-in-the-input)
how the in-memory reader decodes and lends blocks instead.
[Section 3](#3-how-fast-is-it-against-the-ordinary-reader) gives the measured speed, and
[section 4](#4-when-does-the-new-decoder-run) says when the new decoder actually runs and what it
costs where it does not. [Section 5](#5-what-lending-blocks-does-to-memory) covers memory, and
[section 6](#6-what-we-do-not-know-yet) what is still unknown.

## 1. What feeds the workers in the ordinary reader?

A bzip2 file is a sequence of independent **blocks**. Each block holds up to 900 kB of input,
transformed and compressed on its own, so in principle every block can be decoded on its own
thread. The difficulty is finding them. Block boundaries are marked by a 48-bit pattern, but the
pattern is not aligned to bytes, and nothing in the file says where the next block starts except
the end of the one before it. Reading a block's compressed bits also means decoding its Huffman
codes, the variable-length codes that make up most of the compressed data.

mibz2's ordinary parallel reader, `BzReader::parallel`, solves this with a **scanner**: one thread
reads the compressed stream in order, decodes each block's Huffman codes into symbols, and hands
the symbols to a worker that does the rest (undoing the Burrows–Wheeler transform and the
run-length coding, and checking the block's checksum). The reader then returns the workers'
output in order. This design works on any source, including a pipe or a socket whose bytes have
not all arrived, which is why it is the default. The
[pooled-scan post](2026-11-26-true-floor-and-pooled-scan.md) explains how that serial scanner,
and the handing of its symbols to other threads, came to bound the reader's speed once the
workers became fast.

When the whole compressed file is already in memory, that constraint is gone. Nothing forces
anyone to read the compressed bits in order.

## 2. Decoding whole blocks found anywhere in the input

The in-memory reader replaces the scanner with three kinds of work, shown in the figure below.

<figure class="bf-fig">
<p class="bf-title">Who does what: the ordinary reader and the in-memory reader</p>
<svg viewBox="0 0 720 430" role="img" aria-label="Two diagrams. Top: the ordinary reader, where one scanner thread reads the compressed stream in order and hands Huffman symbols to eight workers, whose blocks are returned in order. Bottom: the in-memory reader, where a finder lists every candidate block start in the compressed data held in memory, nine workers each take a candidate and decode the whole block, and the calling thread follows the chain of blocks, lends each finished block to the application and returns its buffer to a free list that the workers reuse."><text class="bf-t-strong" x="20" y="28">Ordinary parallel reader (any source)</text><rect class="bf-card" x="20" y="44" width="150" height="60" rx="6"/><text class="bf-ts" x="95" y="70" text-anchor="middle">compressed stream</text><text class="bf-tm" x="95" y="90" text-anchor="middle">read in order</text><rect class="bf-card-hi" x="200" y="44" width="120" height="60" rx="6"/><text class="bf-ts" x="260" y="70" text-anchor="middle">1 scanner</text><text class="bf-tm" x="260" y="90" text-anchor="middle">Huffman symbols</text><rect class="bf-card" x="350" y="44" width="150" height="60" rx="6"/><text class="bf-ts" x="425" y="70" text-anchor="middle">8 workers</text><text class="bf-tm" x="425" y="90" text-anchor="middle">rest of each block</text><rect class="bf-card" x="530" y="44" width="170" height="60" rx="6"/><text class="bf-ts" x="615" y="70" text-anchor="middle">reader, in order</text><text class="bf-tm" x="615" y="90" text-anchor="middle">to the application</text><path class="bf-arrow" d="M170 74 H196 M320 74 H346 M500 74 H526"/><text class="bf-tm" x="20" y="130">Every block's symbols pass through the one scanner thread first.</text><line class="bf-rule" x1="20" y1="150" x2="700" y2="150"/><text class="bf-t-strong" x="20" y="180">In-memory reader (input already in memory)</text><rect class="bf-card" x="20" y="196" width="150" height="60" rx="6"/><text class="bf-ts" x="95" y="222" text-anchor="middle">compressed data</text><text class="bf-tm" x="95" y="242" text-anchor="middle">in memory</text><rect class="bf-card" x="200" y="196" width="120" height="60" rx="6"/><text class="bf-ts" x="260" y="222" text-anchor="middle">finder</text><text class="bf-tm" x="260" y="242" text-anchor="middle">candidate starts</text><rect class="bf-card-hi" x="350" y="196" width="150" height="60" rx="6"/><text class="bf-ts" x="425" y="222" text-anchor="middle">9 workers</text><text class="bf-tm" x="425" y="242" text-anchor="middle">whole blocks, any order</text><rect class="bf-card" x="530" y="196" width="170" height="60" rx="6"/><text class="bf-ts" x="615" y="222" text-anchor="middle">calling thread</text><text class="bf-tm" x="615" y="242" text-anchor="middle">follows the chain</text><path class="bf-arrow" d="M170 226 H196 M320 226 H346 M500 226 H526"/><rect class="bf-slot" x="530" y="296" width="170" height="44" rx="6"/><text class="bf-ts" x="615" y="323" text-anchor="middle">block lent via fill_buf</text><path class="bf-arrow" d="M615 256 V292"/><rect class="bf-slot" x="350" y="296" width="150" height="44" rx="6"/><text class="bf-ts" x="425" y="323" text-anchor="middle">free buffers (≤ 36)</text><path class="bf-arrow" d="M530 318 H504"/><path class="bf-arrow" d="M425 296 V260"/><text class="bf-tm" x="20" y="372">The next request returns the lent block's buffer to the free list; a worker decodes a later block into it.</text><text class="bf-tm" x="20" y="394">Workers may run at most 36 blocks (four each) ahead of the block the chain waits for.</text><text class="bf-tm" x="20" y="416">A candidate inside another block's data is decoded and thrown away: wasted work, never wrong output.</text></svg>
<figcaption>Conceptual diagram of the two decoders as of release 0.5.32, drawn from the source. Worker counts are those the readers use on the measured machine from ten requested threads, unpinned; the calling thread is the application's own.</figcaption>
</figure>

**A finder** first scans the whole compressed input for every place the 48-bit block marker
occurs, at any bit offset. bzip2 also ends each stream with a second 48-bit pattern, the end-of-stream marker,
and the finder looks for both. Because a marker can start at any of 32 bit positions relative to a
four-byte boundary, each marker leaves one of 32 possible sixteen-bit pieces on the aligned pair of
bytes it is sure to cover: 64 pieces for the two markers. The finder probes every fourth byte
against those 64 pieces and confirms each hit on all 48 bits, which finds every occurrence exactly
once. Some hits are not block starts at all: the same 48 bits can occur by chance inside a block's
compressed data. The finder cannot tell which, so it lists them all as **candidates**.

**Nine workers**, which together with the finder we call the *whole-block pool*, then take candidates in order from a shared counter. Each one reads the block
that would start at its candidate, including the Huffman decoding the scanner used to do, and
decodes it completely into a buffer of decoded bytes. No symbols pass between threads.

**The calling thread** (the application's own) follows the true chain. It starts at the first
block, and each block's end tells it where the next real block begins. It waits for that
candidate's result, checks it, and moves on; a candidate the chain skips over was one of the chance
occurrences, and its decoded result is discarded. Along the way it checks each stream's combined
checksum, as any bzip2 decoder must. If anything does not fit as it stands (a malformed or
truncated file, trailing bytes, a block whose maximum size differs from the one its worker assumed, since each stream's header
sets its own block size and a worker takes it from the last header before its candidate), it
hands the rest of the input to the ordinary reader at exactly the byte it reached. So every byte
of output, and every error and the place it occurs, is the ordinary reader's.

### Lending a block, and reusing its buffer

The reader then gives the decoded bytes to the application through `BufRead`. Its
[`fill_buf`](https://doc.rust-lang.org/std/io/trait.BufRead.html#tymethod.fill_buf) method
returns a borrowed slice of the decoder's own buffer for the current block, and `consume` tells
the reader how much of it the application has used. This is what *lending* means: the
application reads the block where the decoder wrote it, without the bytes being copied into a
buffer of its own. A program that prefers `Read::read` still works; it gets the same bytes copied
into its buffer.

When the application asks for more after finishing a block, the reader takes that block's buffer
back and puts it on a free list, and the next worker to start a block decodes into a buffer from
that list rather than allocating a new one. Workers may not start a candidate more than 36 places ahead of the block the
chain is waiting for. That look-ahead, the *window*, is four blocks per worker, the same allowance
per thread as the ordinary reader's, and the free list keeps at most one buffer for each place in
it. Discarded candidates return their buffers to the
same list. So in steady state the decoder neither allocates nor holds output beyond a bounded set
of block-sized buffers, however large the file.

The cost of this design is speculative work: decoding candidates that turn out not to be blocks.
That work only wastes processor time; it can never produce wrong output, because only blocks on
the true chain are delivered.

## 3. How fast is it against the ordinary reader?

Every release from 0.5.27 to 0.5.32 has been measured on the same workstation: an Intel
i9-10900K with ten physical cores and twenty logical CPUs. The corpus, **Wikidata ×4**, is four
copies of an extract of real Wikidata blocks that is 11.9 MB compressed and 210 MB decoded:
1,724 bzip2 blocks decoding to 838,800,784 bytes in all ([the benchmark page](../benchmarks/history.md#the-in-memory-reader)
describes it). The compressed file is read into memory before the clock starts. The clock runs
from building the reader to delivering the last byte, and every byte is hashed as it is delivered,
so each figure includes a little real work on the output. The comparison is always against the
ordinary reader, `BzReader::parallel`, given the same bytes from memory in the same build. Each
figure is the median of ten rounds.

This is how the two readers compare in the 0.5.32 release, with each block lent:

| Requested threads | Affinity | Ordinary reader (GB/s) | In-memory reader (GB/s) |
| ---: | --- | ---: | ---: |
| 1 | one CPU (CPU 1) | 0.629 | 0.632 |
| 2 | one CPU per core | 1.079 | 1.075 |
| 4 | one CPU per core | 2.877 | 2.867 |
| 8 | one CPU per core | 5.407 | 5.411 |
| 10 | one CPU per core | 5.621 | 5.609 |
| 12 | every CPU | 5.601 | 6.609 |
| 16 | every CPU | 5.603 | 6.571 |
| 20 | every CPU | 5.587 | 6.577 |

<figure class="bf-fig">
<p class="bf-title">Lent throughput by requested threads, Wikidata ×4, release 0.5.32</p>
<svg viewBox="0 0 720 360" role="img" aria-label="Line chart of throughput in GB/s against requested threads from 1 to 20. Up to ten threads, pinned one CPU per core, the ordinary and in-memory readers lie on top of each other, rising to about 5.6 GB/s. From twelve threads, with every CPU available, the in-memory reader runs the whole-block pool and reaches about 6.6 GB/s while the ordinary reader stays near 5.6 GB/s."><rect class="bf-track" x="90" y="40" width="290" height="260"/><text class="bf-tm" x="235" y="58" text-anchor="middle">pinned: one CPU per core</text><text class="bf-tm" x="535" y="58" text-anchor="middle">unpinned: every CPU</text><path class="bf-grid" d="M90 264.3 H680 M90 228.6 H680 M90 192.9 H680 M90 157.1 H680 M90 121.4 H680 M90 85.7 H680"/><path class="bf-axis" d="M90 40 V300 H680"/><text class="bf-tm" x="82" y="304" text-anchor="end">0</text><text class="bf-tm" x="82" y="232.6" text-anchor="end">2</text><text class="bf-tm" x="82" y="161.1" text-anchor="end">4</text><text class="bf-tm" x="82" y="89.7" text-anchor="end">6</text><text class="bf-tm" x="30" y="170" transform="rotate(-90 30 170)" text-anchor="middle">GB/s of output</text><text class="bf-tm" x="90" y="320" text-anchor="middle">1</text><text class="bf-tm" x="120.5" y="320" text-anchor="middle">2</text><text class="bf-tm" x="181.6" y="320" text-anchor="middle">4</text><text class="bf-tm" x="303.7" y="320" text-anchor="middle">8</text><text class="bf-tm" x="364.7" y="320" text-anchor="middle">10</text><text class="bf-tm" x="425.8" y="320" text-anchor="middle">12</text><text class="bf-tm" x="547.9" y="320" text-anchor="middle">16</text><text class="bf-tm" x="670" y="320" text-anchor="middle">20</text><text class="bf-tm" x="385" y="345" text-anchor="middle">requested threads</text><polyline class="bf-arrow" points="90.0,277.5 120.5,261.5 181.6,197.2 303.7,106.9 364.7,99.2 425.8,100.0 547.9,99.9 670.0,100.5"/><polyline class="bf-cut" points="90.0,277.4 120.5,261.6 181.6,197.6 303.7,106.8 364.7,99.7 425.8,64.0 547.9,65.3 670.0,65.1"/><circle class="bf-dot" cx="364.7" cy="99.2" r="4"/><circle class="bf-dot-hi" cx="425.8" cy="64" r="4"/><circle class="bf-dot-hi" cx="547.9" cy="65.3" r="4"/><circle class="bf-dot-hi" cx="670" cy="65.1" r="4"/><text class="bf-t-green" x="560" y="52">in-memory reader, 6.6</text><text class="bf-tm" x="560" y="122">ordinary reader, 5.6</text><text class="bf-tm" x="250" y="135" text-anchor="middle">identical decoder up to 10</text></svg>
<figcaption>Measured: median of ten rounds per point, one release build, both readers given the same input from memory, each block lent. Up to ten requested threads the harness pins the run: one thread to a single CPU, and two to ten threads to one CPU per physical core. From twelve it allows every CPU. The jump at twelve is a change of decoder, not more parallelism: section 4 explains why.</figcaption>
</figure>

From one to ten threads the two curves lie on top of each other, because there the in-memory
reader *is* the ordinary reader (section 4). From twelve threads they separate. At twelve, the
lent in-memory reader's 6.609 GB/s against the ordinary reader's 5.601 GB/s is 18.0% more
throughput, computed from those two reported medians; at sixteen and twenty the figures are 6.571
against 5.603 and 6.577 against 5.587, again about 18% more. Throughput and time are reciprocal,
so 18% more throughput corresponds to about 15% less time for the same output. The release record
also keeps a paired, round-by-round time ratio, 0.82 (0.79 to 0.85) at twelve threads, which
agrees on the direction; it averages the rounds differently from the medians, so the two
summaries are not interchangeable, and we quote the throughput read from the medians.

Reading through `Read`, which copies every byte out, costs little. At twenty threads the
in-memory reader delivered 6.499 GB/s through `Read` against 6.577 lent, so most of the gain comes
from how blocks are found and decoded, not from avoiding the final copy. At twelve, sixteen and
twenty threads in 0.5.32 the in-memory reader used about 5% more processor time than the ordinary
reader (ratios of the medians from 1.046 to 1.053), the price of the speculative candidates.

The speed is not a single lucky run. At twenty threads on Wikidata ×4 the lent in-memory reader
measured 6.004, 6.002, 6.293, 6.081, 6.143 and 6.577 GB/s in releases 0.5.27 to 0.5.32. These are
independent runs, and this record does not explain the differences between releases. On the single copy (Wikidata
×1, 210 MB) it peaks at 5.651 GB/s, at sixteen and twenty threads in 0.5.32.

The research screen that qualified the reader for 0.5.27 measured it differently: unpinned at ten
threads, twelve rounds, hashing outside the clock. There it took 133.2 ms against the ordinary
reader's 153.8 ms on Wikidata ×4, or 6.30 against 5.45 GB/s. The paired time ratio across the
rounds was 0.865 (0.862 to 0.868). Through `Read` the figures were 6.23 against 5.43 GB/s. The
same screen measured 6.27 GB/s at twenty threads, and 5.68 GB/s on the single copy at ten. That screen also included a small plain-text file (7.9 MB
decoded), on which the lent in-memory reader took 7.4% less time than the ordinary reader (2.4% to
12.2% less) for about 12% more processor time; through `Read` the difference was not
distinguishable from none.

## 4. When does the new decoder run?

The whole-block decoder is not a general replacement. It was adopted on evidence from one
machine, in one configuration, and it runs only there. `parallel_in_memory` uses it when all of
these hold:

1. The machine is the measured one: an Intel i9-10900K identified by vendor, family, model and
   name, with ten physical cores and twenty CPUs online, a 20 MiB last-level cache, AVX2 and
   carry-less multiplication, and no CPU quota on the process.
2. At least ten threads are requested.
3. The process may run on every CPU of the machine. Its CPU affinity must be the whole machine.

Then it always uses nine workers beside the calling thread, whatever the request above ten. Those
nine are the eight workers the ordinary reader runs in that configuration plus the thread its
scanner would have used. Anywhere else, including another CPU of the same shape, the reader
[falls through](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/src/read.rs#L181-L196) to
`BzReader::parallel` on the same bytes, with nothing else changed.

The third condition explains the shape of the chart. The release benchmark pins thread counts up
to ten to one CPU on each of the first physical cores, so that a ten-thread run has exactly one
CPU on every core. That is ten of the machine's twenty CPUs, so the affinity is not the whole
machine and the [check](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/src/parallel.rs#L3786-L3791)
declines. Above ten threads the harness has no one-per-core placement to offer and leaves the
process unrestricted, and the pool engages. The step at twelve threads is therefore a change of
decoder and of affinity at once. It is not evidence that the second logical CPU on each core
(simultaneous multithreading) suddenly helps, since the pool runs nine workers at twelve, sixteen
and twenty alike. The research screen's 6.30 GB/s at ten threads was measured unpinned, which is
why that ten-thread figure exceeds the release run's.

*Update (21 December 2026).* [mibz2 0.5.34](https://github.com/lmmx/mibz2/releases/tag/v0.5.34) no longer identifies the processor. The whole-block decoder is now chosen from the AVX2 and carry-less-multiply instruction sets, the physical cores and simultaneous-multithreading siblings in the process's CPU affinity, and the CPU quota. It runs on six or more cores pinned one CPU per core, or on eight or more cores with both of each core's CPUs available at eight or more threads; anywhere else the reader still falls through as described above. The release benchmark's pinned ten-thread runs now take the pool, so the step at twelve threads is gone. In [0.5.34's release record](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory/2026-12-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.34) on the same machine, Wikidata ×4 lent at ten pinned threads went from 5.61 GB/s in 0.5.33 to 7.10 GB/s. That is 20% less time than the ordinary reader in the same run (19.97% to 20.79%), and 7.06 to 7.11 GB/s from twelve to twenty threads. Where 0.5.33 already used the pool, with ten unrestricted threads, the paired per-API release gate found Wikidata ×4 unchanged (148.4 to 148.1 ms) and the single copy 8.5% faster. That gate also found one cost, accepted for the release: lent text 2.5% slower at ten threads. These cross-release throughputs are each release's median in its own run, not paired ratios.

*Update (24 December 2026).* [mibz2 0.5.36](https://github.com/lmmx/mibz2/releases/tag/v0.5.36) extends the whole-block decoder to low thread counts, where the reader had until then been the ordinary one. It now also runs at one to five threads when the process has exactly that many CPUs, one per core, and at two or three threads when it may use eight or more cores with both of each core's CPUs. In [0.5.36's release record](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory/2026-12-24-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.36), on the same machine, Wikidata ×4 lent took 38% less time than the ordinary reader in the same run at one pinned thread (37% to 39%), 44% less at two (44% to 45%) and 11% less at four (11% to 12%), where in 0.5.35's record the two readers were level. The gain at one and two threads is not extra parallelism, because processor time fell with it, to 0.63 and 0.57 of the ordinary reader's. Text gains less and can pay for it: an earlier comparison of the two decoders on that machine, on 0.5.35's kernels, found text finishing 11% sooner at three unrestricted threads for 57% more processor time, and 13% sooner at four pinned threads for 37% more. Five pinned threads were not measured but interpolated, and beyond this machine only a virtual machine has been timed.

*Update (25 December 2026).* The lead at two threads has since shrunk, because the ordinary reader caught up. [mibz2 0.5.37](https://github.com/lmmx/mibz2/releases/tag/v0.5.37) gives it the [Open kernel](2026-11-19-open-returns.md#open-at-low-thread-counts) at two and three threads, and in that release's record Wikidata ×4 lent takes 9% less time than the ordinary reader at two pinned threads (8% to 9%), where 0.5.36's took 44% less. The in-memory reader's own speed is unchanged, and so is its lead at one thread (38%) and four (12%).

*Update (26 December 2026).* The lead has narrowed again at higher thread counts, for the same reason. In [mibz2 0.5.38](https://github.com/lmmx/mibz2/releases/tag/v0.5.38) the ordinary reader no longer copies its compressed input before decoding it. In [that release's record](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory/2026-12-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.38), Wikidata ×4 lent takes 22% less time than the ordinary reader at ten pinned threads (21.8% to 22.5%), where 0.5.37's took 27% less. The in-memory reader itself runs at the same speed as before, 7.76 GB/s there.

*Update (2 January 2027).* [mibz2 0.5.43](https://github.com/lmmx/mibz2/releases/tag/v0.5.43) makes the whole-block decoder faster where it has few workers, at two and three threads unrestricted and at three and four pinned one to a core. In [that release's record](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory/2027-01-02-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.43), Wikidata ×4 lent takes 23% less time than the ordinary reader at four pinned threads (22% to 24%), where 0.5.42's took 8% less. The ordinary reader runs at the same speed in both records. With so few workers, each block's Huffman codes are now read by a loop first built for the whole-output call, which prepares what the next stage needs as it reads instead of in a later pass. That takes about a seventh of the processor time off Wikidata. At ten threads the same change saved processor time but no elapsed time, so there the reader works as before. At one, two and ten pinned threads the lead is unchanged beyond a point or two.

Falling through is not quite free. At ten pinned threads, where both readers run the same decoder,
the in-memory reader was measurably slower on the single copy in every release. In 0.5.32 it took
1.3% more time lent (0.7% to 1.9%) and 1.8% more through `Read` (0.9% to 2.6%). Releases 0.5.27
to 0.5.30 show the same lent penalty, between 1.2% and 1.8%, with each interval above zero.
In 0.5.31 the interval is wide and includes zero. On Wikidata ×4 the 0.5.32 difference at ten pinned threads was
not distinguishable from none (0.02%, −0.6% to 0.6%), though some earlier releases recorded up to
0.7% more time. At ten pinned threads the in-memory reader's only extra work is deciding whether to run the pool,
which reads the machine's description before building the same decoder; we have not measured
whether that check accounts for the half-millisecond (of about 42 ms) on the single copy. Anyone who pins a process
to one CPU per core should expect the ordinary reader's speed, or a little less, from this API.

## 5. What lending blocks does to memory

Two different comparisons answer two different questions here, and they should not be merged.

**Against the ordinary reader, the same job.** Both readers stream the output; neither holds it
whole. The release records give each reader's median peak resident memory, and their ratio:

| Corpus | Threads | Peak memory, in-memory ÷ ordinary (lent), 0.5.27 to 0.5.32 |
| --- | ---: | ---: |
| Wikidata ×4 | 10 (pinned) | 0.99 to 1.00 |
| Wikidata ×4 | 12 to 20 (unpinned) | 0.95 to 0.97 |
| Wikidata ×1 | 10 (pinned) | 1.00 to 1.01 |
| Wikidata ×1 | 12 to 20 (unpinned) | 1.41 to 1.52 |

The ratios come from each release's summary, but the raw per-round records archived with it keep
the absolute peaks: every reader and round runs in a fresh process, and its peak resident memory is
recorded. On Wikidata ×4 at twelve threads and
above, the in-memory reader peaked 3% to 5% lower: about 96 to 98 MiB against about 99 to 103 MiB
for the ordinary reader, a few MiB less. On the single copy at twelve threads and above it peaked
41% to 52% higher in every release: about 59 to 62 MiB against about 40 to 44 MiB. That is 17 to
21 MiB more on a base of about 41 MiB. The pool runs on both corpora at these thread counts. We do not yet
know why the single copy costs more.

The research screen that qualified the reader cannot settle it. In that screen every reader's
median peak on the single copy, and on the small text file, sat at about 96 MiB, above both
readers' peaks on the single copy in the release runs, so its ratios close to one there cannot
resolve a difference of about 20 MiB. On Wikidata ×4 the screen measured the in-memory reader up
to 4.5% higher than the ordinary reader, but in a different harness whose peaks sit about 30 MiB
higher (about 126 to 132 MiB), so that figure is not directly comparable with the release records.

**Against returning the whole output, a different job.** The whole-output call,
[`decode_parallel`](https://docs.rs/mibz2/0.5.32/mibz2/fn.decode_parallel.html), must return one
owned, contiguous vector holding all 838.8 MB, so its peak memory includes the output. A
development run on the code released as 0.5.31 (Wikidata ×4, ten unpinned threads, the same
workstation, twelve rounds) recorded both in one harness:

| What the caller gets | Median peak resident memory |
| --- | ---: |
| Blocks lent one at a time (`parallel_in_memory`) | 107.5 MiB |
| One vector of the whole output (`decode_parallel`) | 922.0 MiB |

About 45 MiB of the reader's peak is the compressed input itself (four copies of an 11.9 MB file);
the rest is bounded by the 36-block window and each worker's working tables. The whole-output
call's peak is dominated by the output it must return, 838.8 MB or 800 MiB. That is the memory a consumer
avoids when it only needs to see each byte once. This was one development run, not a release
measurement, and it compares two calls that do different work, so its timings are not a speed
comparison and are not quoted here; the whole-output call's own speed is the subject of
[When returning the output becomes the bottleneck](2026-12-22-when-returning-the-output-becomes-the-bottleneck.md).

## 6. What we do not know yet

The in-memory reader is in every release from 0.5.27 and is Rust only; the Python bindings still
use the ordinary streaming reader and the whole-output call. Several questions remain open.

- **Whether the pool finds more parallelism or only uses the ten cores better.** It runs nine
  workers whatever is requested above ten, and no unrestricted sweep from one to twenty threads, or
  run with a forced pool width, has been measured. Our reading of the design favours the second.
- **Whether nine workers is still the right width.** It was fixed on 14 December evidence, before
  later releases made the decoding stages faster.
- **How much survives a real consumer.** The benchmark hashes every byte, which is real but cheap.
  A parser building columns competes with the decoder for cores and memory bandwidth, and its time
  to the first record has not been measured.
- **Why the single copy costs more memory.** With the pool running, the in-memory reader's peak
  on Wikidata ×1 is about 20 MiB above the ordinary reader's in every release (section 5), and no
  measurement yet explains it.
- **Anything off the measured machine,** where the reader is, by design, the ordinary one.

The general point is a familiar one in parallel systems: a pipeline built to accept data as it
arrives pays for that generality with a serial stage at its head, and when the whole input is
already present, the work can be divided by a different rule.

---

**Sources:**

- The reader's source at release 0.5.32: [`src/read.rs`](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/src/read.rs) (the public API and its fall-through), [`src/pooled.rs`](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/src/pooled.rs) (finder, workers, chain, lending and the free list), [`src/parallel.rs`](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/src/parallel.rs#L3530-L3567) (when the pool runs, and with how many workers).
- The change that added it: [#3364](https://github.com/lmmx/mibz2/pull/3364), released in 0.5.27.
- Release records, one directory per release, with `cells.json` holding every figure above: [`bench/release-in-memory/`](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory) ([0.5.32](https://github.com/lmmx/mibz2/blob/master/bench/release-in-memory/2026-12-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.32/cells.json), [0.5.27 screen](https://github.com/lmmx/mibz2/blob/master/bench/release-in-memory/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27-screen/cells.json)), and how they are computed, [`bench/in_memory.py`](https://github.com/lmmx/mibz2/blob/master/bench/in_memory.py). The raw per-round records behind them, including each run's peak resident memory, are archived one per release: [`release-scaling/`](https://github.com/lmmx/mibz2/tree/e982b605eebea4260374e94f253b318c39756700/release-scaling) (the `in-memory-*` archives, each with its SHA-256).
- The benchmark harness's placement rule (one CPU per core up to the core count): [`examples/ab.rs` at 0.5.32](https://github.com/lmmx/mibz2/blob/5d90372e61ac18445aeae3bed08ead16aebf898e/examples/ab.rs#L2606-L2616).
- The research behind the reader: [`research/composition-probes/pool-lent-bzreader/`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/pool-lent-bzreader/README.md), and its [readback](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-14-pool-lent-bzreader-readback-adopted.md).
- The memory comparison with the whole-output call: [the development run's readback](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-17-interval-rle1-tilecrc-production-readback.md).
- The research journal's account of the reader: [17 December 2026](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-17-in-memory-reader.md).
