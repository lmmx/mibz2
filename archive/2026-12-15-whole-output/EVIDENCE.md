# What reaches a caller of decode_parallel

The primary measurement starts with compressed bytes in memory, calls the public default-feature Rust `decode_parallel` and stops when the complete owned `Vec<u8>` returns. It includes allocation, scanning, all decoding, ordering, CRC checks, delivery, growth, final shrink and joins. Record file I/O, verification, process CPU, RSS and any warm-up separately. Throughput is output bytes divided by elapsed seconds in decimal GB/s.

Wikidata ×4 comprises four repetitions of the same 11,854,933-byte member set. The 47,419,732 compressed bytes expand to 838,800,784 bytes in 1,724 blocks. The compressed SHA-256 is `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`. The independently registered decoded SHA-256 is `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`. The ab hash is `0bb184f44d120804`.

| Whole-output goal | Maximum API time |
|---|---:|
| 6.00 GB/s | 139.800 ms |
| 7.50 GB/s | 111.840 ms |
| 10.00 GB/s | 83.880 ms |

## Dispatch in release 0.5.28

On Linux x86-64 i9-10900K, 20 logical CPUs on 10 physical cores, 20 MiB L3, AVX2 and CLMUL, all CPUs online and no cgroup quota, with no forced plan, the same public function runs at every count. The stream worker count, kernel, window and copier count vary. Each cell lists kernel, decoder workers and admission slots. E denotes eager Cells. O denotes OpenCells with fallback. The worker count excludes the scanner, feeder, caller and copier threads.

| Threads requested | All 20 CPUs allowed | Release harness using `--spread` |
|---:|---|---|
| 0 or 1 | E 1/4 | E 1/4 for 1 |
| 2 | E 2/8 | E 2/8 |
| 3 | E 3/12 | E 3/12 |
| 4 | O 4/16 | O 3/12 |
| 5 | O 5/20 | E 5/20 |
| 6 | O 6/24 | O 5/20 |
| 7 | O 7/28 | O 6/24 |
| 8 | O 8/32 | O 6/24 |
| 9 | O 9/36 | O 7/28 |
| 10 | O 8/32 | O 7/28 |
| 11–20 | O 8/32 | O 8/32 with unrestricted affinity |

`--spread` uses one logical CPU per core up to 10, then allows all CPUs. Other affinity restrictions, CPU quotas, disabled features or explicit overrides can change dispatch. The 9/36 stream row above still has a serial scanner. It does not call the 9-worker whole-block pool.

* [Public entry and feeder](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/lib.rs#L1011-L1044) select `StreamDecoder::new` and feed owned copies of compressed data in 4 MiB chunks. The serial scanner reads the Huffman information and schedules block jobs. [The worker kernel](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L664-L670) inverts, expands and checks each block into private storage.
* [Dispatch](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L562-L595) applies [the measured affinity rules](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L3649-L3709) to [the worker plan](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L3813-L3837). The 10-core machine stays on block workers even for SMT thread counts. [The window](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L3506-L3512) scales to four slots per actual worker here.
* [Output assembly](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/whole.rs#L54-L78) uses scoped copiers, two for the spread masks through 10 and four with 20 CPUs available. The caller assigns disjoint ordered pieces of up to 1 MiB. The copier backlog threshold is 16 MiB, with one block allowed past it. [Growth and initialization](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/whole.rs#L122-L266) start with four times compressed length or 1 MiB, grow geometrically, join writers before extending length, and shrink the finished vector. For ×4 this means a first request of 189,678,928 bytes, then nominal capacities of 379,357,856, 758,715,712 and 1,517,431,424. Reserved capacity does not measure resident memory.
* [The in-memory reader](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/read.rs#L192-L210) calls `pool_workers_here`. For unrestricted requests of at least 10 it replaces the scanner with a ninth block worker. The comment above [the pool selector](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/parallel.rs#L3531-L3568) incorrectly names `decode_parallel` as that consumer. Its call sites and the public whole-output body establish the distinction.
* The sequential `decode` and `decode_blocks` use `SeqRouted`. A 1-thread call of `decode_parallel` still selects eager stream workers and the parallel assembler. A delegation to the sequential slice API must preserve the bounded stream scanner's item limit and exact error coordinates.

### What the worker actually sees

I reconstructed the original windows, verified the compressed digests, decoded the block metadata, verified the block and stream CRCs, and checked all 1,724 block lengths and symbol counts against [the Rust census](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv). The source rules give 932 Open-eligible blocks covering 838,765,216 bytes, or 99.9958% of output. The remaining 600 small run blocks and 192 column blocks cover 35,568 bytes combined. This was a deterministic replay of the decision conditions. A special instrumented predecessor also recorded 932 successful flat tours. Neither is a fresh runtime trace of the release. The main transfer opportunity is moving the complete block scan and output path, since the high-thread stream already selects OpenCells.


## Release measurements and earlier results

[0.5.28 whole-output receipt](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-release-decode-parallel/20261215T100957Z-233673b9a921) and [archive](https://github.com/lmmx/mibz2/blob/adf4663e7c25b24d78d46862ae16513422001927/release-scaling/decode-parallel-20261215T101003Z.tar.gz). SHA-256 `036dbfb6e2c29def30822a1c7db755fd8212c126b779e7ba68b218f9b99aa971`. Recomputed from the ten recorded rounds per count. Every 0.5.28 result has 209,700,196 bytes, hash `a8830caee5c511a6`. This is **×1**. No ×4 throughput follows from multiplying its time or bytes by four.

| Requested | Observed block workers | Median API ms | API GB/s | Wall GB/s with input and hash |
|---:|---:|---:|---:|---:|
| 1 | 1 | 396.832 | 0.528 | 0.494 |
| 2 | 2 | 233.716 | 0.897 | 0.798 |
| 4 | 3 | 101.167 | 2.073 | 1.586 |
| 8 | 6 | 59.909 | 3.500 | 2.324 |
| 10 | 7 | 60.808 | 3.449 | 2.279 |
| 12 | 8 | 53.021 | 3.955 | 2.365 |
| 16 | 8 | 53.042 | 3.953 | 2.374 |
| 20 | 8 | 53.340 | 3.931 | 2.367 |

The release recipe [pins through ten threads](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/.just/bench.just#L335-L345). At 10, CPU 19 was held busy on the other hardware thread of decoder CPU 9. The prior release's own run also took 59.955 ms there. At 12, 16 and 20, all CPUs were available, the stream worker count was eight and the held spinner was absent. These are three requests for the same effective configuration.

| Reported result | What it measured | Relevance to the target |
|---|---|---|
| 4.05 GB/s, [#3366](https://github.com/lmmx/mibz2/pull/3366) | ×1, candidate parallel assembly, 10 spread CPUs, 100 ms prespin without the held sibling | Already shipped. Median 51.841 ms against 56.714 ms with the one-helper version. Paired ratio 0.9153 [0.8979, 0.9331]. The 4-thread ratio was 1.0211 [1.0059, 1.0365]. |
| 6.30 GB/s, [#3364](https://github.com/lmmx/mibz2/pull/3364) | ×4, public in-memory reader lending output, unrestricted request for 10. A 133.173 ms median versus 153.784 ms stream lending. | Shipped reader. Whole-output dispatch bypasses the pool. Reading via a reused 256 KiB buffer took 134.548 ms. Neither retains a full vector. |
| 6.36 GB/s, [#3296](https://github.com/lmmx/mibz2/pull/3296) | ×4, nine-worker pool pushing borrowed blocks, 131.787 ms | Demonstrates scan and worker partitioning potential. Still owes final materialization. |
| [#3317](https://github.com/lmmx/mibz2/pull/3317) | Whole-output pool with older serial delivery. Wikidata ×1 ratio 0.9416 [0.9201, 0.9637] at 10. Text 1.1583 [1.1383, 1.1788]. | Blocked by text. |
| [#3340](https://github.com/lmmx/mibz2/pull/3340) | Whole-output pool with first-touch and an 8 MiB gate. Wikidata ×1 ratio 1.0104 [0.9997, 1.0213]. Text ×8 ratio 1.1271 [1.1083, 1.1462]. | Blocked. Larger input alone did not identify a profitable pool route. |
| [#3399](https://github.com/lmmx/mibz2/pull/3399) | Compact handover, Wikidata 10-thread stream wall ratio 0.962 [0.940, 0.985]. | Accepted in the 0.5.29 source. No independent whole-output gain follows from that stream ratio. |
| [10.58 and 8.50 GB/s](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/research/composition-probes/fully-paid-pool-x4/findings.tsv) | ×4, lent. Both received construction, codes and order. The first also received scanner output. | Experimental limits on an earlier decoder. The pool paying for its own work managed 5.25 GB/s lending in that study. |
| Isolated bandwidth, lookup, walk, RLE, CRC or VM timings | A particular operation, grant or host | They can suggest a change. Only a complete paid run can establish a production gain. |

The [#3366 batches](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-whole-output-placement-i9/20261214T203609Z-1a9770b6e231) cover 576 successful observations over two arms, three inputs, six thread settings and 16 rounds. The [#3364 reader wrapper](https://github.com/lmmx/mibz2/blob/c1e36815d5429760389a7a2f28b4679474e6da32/research/composition-probes/pool-lent-bzreader/real/src/main.rs#L355-L446) prints the untimed reference plan in the numeric thread and window fields even for pool arms. Its timed path, layout, actual reader and 1,724 candidates distinguish the pool. Across its 12 paired rounds, reading into recycled storage versus borrowing cost 1.0130 [1.0044, 1.0216]. That is a different memory workload from retaining an 839 MB allocation.


# What to change first

The current stream path is already using the fast OpenCells implementation for almost every output byte at high thread counts. Its serial scanner and the cost of retaining the complete result remain separate problems. The [0.5.29 recalibration](https://github.com/lmmx/mibz2/blob/b30763d685843f482e20ef76a1c5b068bb67697a/recalibrate-0529/run-20261215T124412Z.tar.gz) selected no worker or window changes. On unrestricted Wikidata ×4 at a 10-thread request, 8/32 achieved 158.5 ms of stream wall time and 9/36 took 162.1 ms. The pool's ninth worker helps only if the work is divided differently.

## Where output handling moves bytes

For the shipped [run path](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/lib.rs#L720-L782), the inverse BWT writes the pre-RLE1 bytes into a block vector. [In-place expansion](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/src/rle.rs#L247-L314) may first move data up, then compacts literals forward. Once verified, the assembler copies the block to its final address. Replaying the original run offsets, counts and prefix growth gives the following logical lengths for ×4.

| Operation | Bytes | Scope |
|---|---:|---|
| Upward tail shifts | 199,590,236 | 236 blocks with positive peak growth |
| Forward literal copies | 745,981,612 | Only ranges whose source and destination differ |
| Run fills | 215,136 | 48,116 edits on the run path |
| Final assembly copy | 838,800,784 | Every output byte |

These lengths are source-level operations. They cannot be added to measured DRAM traffic or converted directly to wall savings. [A prior single-core test](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/research/composition-probes/rle1-inplace-shift/findings.tsv) found the moves cheap and another spare buffer slower. Direct placement has a different opportunity. It can plan expansion from the inverted bytes and write once to the caller's final addresses, removing both in-place movement and a completed intermediate block. It still has to discover lengths, enforce exact order, place real output, validate all CRCs, manage capacity and discard failed speculation.

The nine-worker alternative in [#3429](https://github.com/lmmx/mibz2/pull/3429) preserves the existing parallel assembly and uses borrowed compressed input. Its density test searches 16 slices of 32 KiB on inputs at least 8 MiB, and requires at least nine candidate block markers. Replaying those sample offsets on ×4 yields 24 hits. The gate therefore admits this file on the unrestricted i9. Discovery, chain verification and fallback are still required. The gate establishes neither valid input nor a timing result.

The proposed vector in [#3430](https://github.com/lmmx/mibz2/pull/3430) has a [production blocker](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/research/composition-probes/pool-contiguous-output/diagnostics/epochs.md). Its speculative allocation aborted twice under a 680 MiB virtual-memory limit on inputs that returned 80 MiB correctly in the public decoder. The [fallible bounded implementation](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/src/placed/contiguous.rs) handles pressure and cancellation at epoch boundaries. Its current caller requested 866,055,216 bytes of zero initialization over 26 epochs in a ×4 schedule replay. The proposed writer uses disjoint spare slices with checked completion before extending the vector. It requires compilation, differential and adversarial tests, Miri, independent safety review, and a new end-to-end comparison before adoption.


## The missing five-thread dispatch

[The #3431 receipt](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f) and [archive](https://github.com/lmmx/mibz2/blob/d5fd561f16aed0fe054218d392a944867cd008c5/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f-batch-0002.tar.gz) contain 1,512 successful measurements. These are 18 paired rounds on seven files with one CPU per core. Each timed stream performs input, consumption and hashing. The Open arm directly constructs workers. The control pays default dispatch. Neither arm returns a vector.

| Requested | Default kernel and workers | Default ×1 wall ms | Full-count Open ms | Paired ratio and 95% interval |
|---:|---|---:|---:|---|
| 4 | Open 3 | 84.10 | 85.35 | 1.0076 [0.9957, 1.0196] |
| 5 | Eager 5 | 111.05 | 72.25 | 0.6490 [0.6384, 0.6598] |
| 6 | Open 5 | 62.10 | 62.40 | 1.0132 [0.9921, 1.0347] |
| 7 | Open 6 | 57.05 | 55.80 | 0.9754 [0.9508, 1.0006] |

At five, the matched explicit eager comparison gave 0.6441 [0.6313, 0.6572] on Wikidata. Median RSS fell from 97.11 to 39.84 MiB versus default. All seven file comparisons favored Open against default, including text at 0.9116 [0.8812, 0.9430]. Against explicit eager, runs slowed from 2.70 to 2.85 ms, a paired 1.0578 [1.0152, 1.1021]. Records at six also slowed against explicit eager. Keep the small files in the transfer test.

Use [the pinned-five implementation](https://github.com/lmmx/mibz2/blob/9118cb2f1aef1323d42899c35cc9088c7651c170/research/composition-probes/middle-workers-open/pinned-five.patch). One entry in `trim_cell` changes the worker kernel under the exact measured profile while retaining 5 workers and 20 default slots. The peer's original narrow variant passed [25 targeted tests](https://github.com/lmmx/mibz2/blob/9118cb2f1aef1323d42899c35cc9088c7651c170/research/composition-probes/middle-workers-open/PINNED-FIVE.md). Additional public API error tests are drafted. The existing unrestricted five-thread call already uses OpenCells. This should improve a hole in the curve and has no direct impact on the main ten-thread case.

## Python delivery

[Experiment #3432](https://github.com/lmmx/mibz2/pull/3432) finished on the i9. The [final archive](https://github.com/lmmx/mibz2/blob/6dcd187b26a71f1bbbae3f5a9d08e6df40232a7c/bench-python-lent-i9/20261215T135101Z-b526d66b75b4-batch-0001.tar.gz) contains 576 successful observations, 12 paired rounds and no hash mismatch. The unrestricted Rust whole-output control used the compact decoder. The Python control already included parallel handover from Rust to CPython. At one thread Python uses the sequential decoder.

| Requested | Rust whole API ms | Python whole API ms | Python given the exact length ms |
|---:|---:|---:|---:|
| 1 | 313.560 | 359.666 | 307.538 |
| 4 | 64.689 | 98.756 | 115.201 |
| 10 | 51.665 | 82.439 | 97.140 |
| 20 | 51.675 | 82.240 | 96.861 |

These are Wikidata ×1 medians. At 10 threads the Rust control returned 4.059 GB/s. The length-assisted implementation allocated and zeroed a Python result and copied blocks into it serially. Relative to the existing Python function, it took 1.1801 [1.1625, 1.1979] of the API time despite lower median process CPU (483 vs 558 ms) and RSS (285 vs 306 MiB). It also lost at 4 and 20 threads on Wikidata. The separate block reader lowered Wikidata time through EOF by 9.0% at 10 threads and 10.0% at 20. Text regressed by 9.9% and 13.1%. The [frozen rule](https://github.com/lmmx/mibz2/blob/b526d66b75b45dac080792408825599f2682da1a/research/composition-probes/python-lent-reader/PHYSICAL.md#L68-L76) points to repair or deferral for both routes. Neither establishes a whole-output ×4 gain.
