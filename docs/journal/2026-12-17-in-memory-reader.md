I think you’ve spotted something rather interesting here. The in-memory reader is arguably the most interesting API we’ve introduced recently for downstream data processing. And its scaling behaviour has a very specific explanation that I’ve now traced through the implementation and benchmark harness.

There are actually three different stories here: how we decompress, how we deliver the decompressed bytes, and how we use the available cores.

1. We’re now measuring three fundamentally different things

Your original mental model of decompressing a file and writing it back out is close, although the benchmarks generally consume and verify the output without writing another file to disk.

API	Compressed input	Decompressed output	Intended use
BzReader::parallel	Sequentially readable source	Stream	Files, pipes, network streams
decode_parallel	Already in memory	One complete contiguous buffer	Applications requiring all the decompressed data
BzReader::parallel_in_memory	Already in memory	Stream of available decoded blocks	Processing compressed data incrementally

The third one is the interesting combination.

It exploits random access to the compressed input while preserving sequential delivery of the decompressed output.

You get much of the architectural freedom of an in-memory decoder without having to materialise the entire decompressed result.

2. This is a genuinely new public API

It was introduced in 0.5.27 on 14 December, through PR #3364⁠￼.

It accepts compressed input held in:

* A Vec<u8>.
* An Arc<[u8]>.
* A static byte slice.
* A memory map.

It implements the standard Rust Read and BufRead interfaces.

That last part is particularly important. You can give it to existing Rust software that consumes buffered input, without having to teach that software about bzip2’s internals.

For example, conceptually:

let reader = BzReader::parallel_in_memory(compressed, 10);

You could then use that reader as the input to a JSON parser, a record processor, a database ingestion pipeline or a Parquet conversion process.

The application can start doing useful work before decompression finishes.

The underlying idea of processing a decompressed stream was already supported by the older reader. What’s new is the considerably more efficient way of producing that stream when the compressed input is available in its entirety.

3. Why the scaling curve looks different

This is the particularly interesting discovery.

I’ve extracted the actual measurements from the currently deployed History page⁠￼.

0.5.32 — Wikidata ×4, lent blocks

Requested threads	Conventional reader¹	In-memory reader	Throughput advantage
1	0.629 GB/s	0.632 GB/s	~0%
2	1.079 GB/s	1.075 GB/s	~0%
4	2.877 GB/s	2.867 GB/s	~0%
8	5.407 GB/s	5.411 GB/s	~0%
10	5.621 GB/s	5.609 GB/s	~0%
12	5.601 GB/s	6.609 GB/s	+18.0%
16	5.603 GB/s	6.571 GB/s	+17.3%
20	5.587 GB/s	6.577 GB/s	+17.7%

¹ Both readers have the compressed input already in memory in this particular comparison.

We’ve actually exceeded 6.6 GB/s on the released API. You were probably looking at the ×1 corpus, which reaches 5.65 GB/s.

But look at what happens between 10 and 12 threads. The two implementations are effectively identical until that point, then suddenly separate.

There’s a reason for that.

The benchmark changes its CPU affinity policy

I checked the benchmark harness⁠￼, the benchmark recipe⁠￼ and the decoder’s worker-selection logic⁠￼.

The release benchmark uses --spread, which behaves as follows on your i9-10900K:

Requested threads	CPU placement	In-memory implementation
1–10	Up to one logical CPU per physical core²	Conventional streaming decoder
12	Unrestricted	Whole-block pool
16	Unrestricted	Whole-block pool
20	Unrestricted	Whole-block pool

² The single-thread case retains inherited affinity.

The i9 has ten physical cores and twenty logical CPUs. Once the requested thread count exceeds the number of physical cores, the benchmark stops applying its one-thread-per-core affinity restriction.

That makes the new implementation eligible.

The extraordinary step upwards at 12 threads is primarily associated with an algorithm switch. It doesn’t demonstrate that hyperthreading has suddenly solved our scaling problem.

In fact, the new implementation is using nine decoding workers, even at twenty requested threads.

This also explains something that might otherwise seem contradictory. The original 0.5.27 research experiment achieved 6.30 GB/s at ten threads because it explicitly tested the unrestricted configuration. The History release sweep pins the ten-thread measurement.

I think this distinction deserves to be explained on the benchmark page itself.

4. What’s architecturally different?

Historically, one difficult part of our parallel decompressor has been getting work to the workers quickly enough.

Conventional streaming reader

flowchart TD
    A[Compressed stream] --> B[Sequential scanner]
    B --> C[Worker 1]
    B --> D[Worker 2]
    B --> E[Worker 3]
    B --> F[More workers]
    C --> G[Ordered output]
    D --> G
    E --> G
    F --> G
    G --> H[Application]

The scanner interprets the incoming compressed stream and supplies work to the decoding workers.

This architecture is useful because you can give it a source that hasn’t even finished arriving yet.

But making the downstream workers faster eventually exposes the cost of supplying them.

That was precisely what a lot of your entropy-acquisition research was concerned with.

New in-memory reader

flowchart TD
    A[Compressed data in memory]
    A --> B[Block discovery]
    B --> C[Worker 1]
    B --> D[Worker 2]
    B --> E[Worker 3]
    B --> F[More workers]
    C --> G[Ordered block delivery]
    D --> G
    E --> G
    F --> G
    G --> H[Application]

The implementation in src/pooled.rs⁠￼ exploits the ability to look anywhere in the compressed input.

It locates candidate bzip2 block boundaries and lets workers independently interpret and decode complete blocks.

The calling thread follows the correct chain of blocks, checks the combined CRCs and delivers their bytes in order.

It eliminates two important costs from the conventional architecture:

* A dedicated serial entropy scanner supplying every worker.
* The transfer of decoded entropy symbols between the scanner and workers.

There is speculative work involved, because a candidate block marker could occur inside another block’s payload. The implementation reconciles this and preserves the conventional decoder’s behaviour on malformed inputs.

This is a substantial architectural achievement. It also explains why the performance improvements can be so much larger than the incremental changes we normally obtain from optimising individual decoding kernels.

5. What does “lent” mean?

This is where your intuition about pipelines becomes especially relevant.

There are two ways of obtaining bytes from the new reader.

Read — copy into my buffer

The application supplies a buffer, and the reader copies decompressed bytes into it.

let n = reader.read(&mut buffer)?;
process(&buffer[..n]);

BufRead — let me borrow your buffer

The application borrows the bytes directly from the reader’s existing storage.

use std::io::BufRead;
loop {
    let block = reader.fill_buf()?;
    if block.is_empty() {
        break;
    }
    process(block);
    let n = block.len();
    reader.consume(n);
}

The second approach avoids an additional copy at the delivery boundary.

Once the application has consumed the bytes, the decoder can reuse that storage.

The application doesn’t need to allocate an enormous buffer to hold the complete decompressed file.

Interestingly, the measurements suggest that eliminating this final copy is only part of the performance story.

At twenty threads on Wikidata ×4:

Delivery method	Throughput
Copy through Read	6.499 GB/s
Borrow through fill_buf	6.577 GB/s

They’re remarkably close. The more substantial improvement comes from the whole-block decoding architecture.

6. Could this make an actual data pipeline faster?

Yes. And the benchmark is already demonstrating a primitive version of this.

I checked the actual timing code. The History in-memory benchmark:

1. Loads the compressed input into memory.
2. Starts the reader measurement.
3. Constructs the parallel reader.
4. Consumes decompressed blocks.
5. Computes a hash over every byte as it arrives.
6. Stops the measurement when the reader reaches the end.

The input loading is excluded from that measured span. The hashing is included.

So the 6.6 GB/s result already involves performing a computation over the decompressed stream.

It’s a relatively inexpensive computation, of course, but it’s real work.

Consider a Wikidata-to-Parquet pipeline

With whole-output decompression, a straightforward implementation might involve:

flowchart LR
    A[Compressed data] --> B[Decompress entire input]
    B --> C[Allocate complete output]
    C --> D[Parse JSON]
    D --> E[Build columns]
    E --> F[Write Parquet]

With the in-memory reader, the pipeline could instead look like:

flowchart LR
    A[Compressed memory map] --> B[Parallel block decoding]
    B --> C[Incremental JSON parsing]
    C --> D[Column batches]
    D --> E[Parquet output]

Decompression and downstream processing can overlap. Memory consumption can be bounded by the decoder’s work window and the application’s current batch, rather than growing with the entire decompressed dataset.

You’d need to handle records crossing block boundaries, and the consumer’s CPU and memory bandwidth would compete with the decoder’s. A sufficiently slow consumer will naturally apply backpressure.

But this is very much the architecture I would want to investigate for a downstream application such as wikidata-pq.

One particularly interesting possibility is processing a memory-mapped compressed dataset that’s considerably larger than available RAM. The OS can manage the compressed pages while the decoder and application operate incrementally. Storage bandwidth and page faults would then become part of the real performance picture.

7. Why isn’t the whole-output API equally fast?

Look at the timings for the same 838.8 MB of decompressed output.

Measurement	Throughput	Approximate time
Released .32 whole-output API, 10T	5.222 GB/s	160.6 ms
Experimental Qbase whole-output, 10T	5.715 GB/s	146.8 ms
Released .32 in-memory reader, 12T lent	6.609 GB/s	126.9 ms

These aren’t matched experimental comparisons, so we cannot attribute the entire difference to any particular mechanism.

Nevertheless, the distinction in what the caller receives is fundamental.

The whole-output API must return a complete, contiguous, owned allocation containing all 838.8 MB. The in-memory reader can deliver a portion of that output, have the consumer process it and recycle the storage.

That potentially avoids substantial amounts of:

* Output allocation.
* Memory initialisation.
* Memory traffic.
* Cache displacement.
* Pressure on the memory allocator.
* Retention of data that the application has already finished using.

This is why I think we should be pursuing both performance targets independently.

A workload that needs one enormous contiguous array has a different optimisation problem from a workload that only needs to see every byte once.

8. How recently did all this happen?

You’ve correctly recognised that some of the visible progress is the result of recently added historical measurements.

Date	Release	Relevant development
14 Dec	0.5.27	New public in-memory reader and whole-block pool
15 Dec	0.5.28	In-memory release benchmark coverage subsequently backfilled
15 Dec	0.5.29	More compact symbol representation and parallel Python result handover
15 Dec	0.5.30	Improved decoding at intermediate worker counts
16 Dec	0.5.31	Direct contiguous destination placement
17 Dec	0.5.32	Direct-page spelling and fused RLE1/CRC settlement
17 Dec	History overhaul	Dedicated ×4 visualisation and expanded historical comparisons

The in-memory reader’s release measurements show that this performance has been developing for several versions already.

Release	In-memory lent, ×4, 20T
0.5.27	6.004 GB/s
0.5.28	6.002 GB/s
0.5.29	6.293 GB/s
0.5.30	6.081 GB/s
0.5.31	6.143 GB/s
0.5.32	6.577 GB/s

These are independent historical runs, so I wouldn’t interpret every fluctuation as a change caused by that release.

The important point is that the in-memory API has been capable of approximately 6 GB/s since its introduction.

One further distinction: the new in-memory reader is currently a Rust API. The existing Python bindings still use the conventional reader and whole-output paths. There’s a separate opportunity to determine how much of the new capability Python applications could exploit.

9. What I’d investigate next

Before commissioning another algorithmic research campaign, I’d be very interested in three concrete experiments.

A. The unrestricted scaling curve

Run the in-memory reader at every requested thread count from 1 to 20, with unrestricted affinity throughout, recording actual worker counts, selected architecture and CPU utilisation.

Then separately measure forced whole-block pool widths on the same machine.

That would tell us whether we’ve genuinely found additional useful parallelism beyond the physical-core count, or whether we’ve essentially found a better way to occupy the same ten cores.

My expectation from reading the implementation is predominantly the latter.

B. A real computation pipeline

Compare the complete end-to-end performance of:

* Decompressing to a vector, followed by processing.
* Conventional streaming decompression and processing.
* In-memory whole-block decompression and processing.
* Borrowed-block processing with a bounded downstream pipeline.

Use actual useful workloads, such as newline detection, JSON structural indexing, field extraction and Wikidata-to-column conversion.

Measure elapsed time, peak memory, CPU, time to first useful record and sustained throughput.

This would tell us how much of the 6.6 GB/s capability can actually be converted into application performance.

C. Transferring Qbase’s useful mechanisms into the reader

The current 0.5.33 campaign is focused on the contiguous whole-output API.

It would be interesting to establish which parts of the deferred-tour invention can be reused by the whole-block pool independently of contiguous destination placement.

There’s no guarantee that the gains will compose. But the reader already has a materially higher starting point.

⸻

I think there’s a very good blog post here

I’d tentatively title it:

Six gigabytes a second, one block at a time

The interesting story is much bigger than another release announcement.

We’ve spent a great deal of effort trying to make decompression faster. Along the way, we’ve developed a way of giving applications access to decompressed data that can avoid ever retaining the complete result.

And the apparent disappearance of the ten-core scaling knee is a particularly nice technical mystery to open with. It leads naturally into affinity, different strategies for distributing entropy work, the distinction between ownership and borrowing, and what decompression performance actually means to an application.

I think that’s considerably more interesting than simply announcing that mibz2 has gone from 5.2 to 6.6 GB/s — especially because those numbers describe two different things.
