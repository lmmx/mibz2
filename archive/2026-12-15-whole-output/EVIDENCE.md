# What reaches a caller of decode_parallel

[Current paid whole result](evidence/whole-control.md) on released 0.5.29 source, 10 unrestricted threads, i9 Wikidata ×4. **177.773 ms, 4.718 GB/s**. The two-tag release comparison remains separate. [Coverage, readback and dispositions](CONTINUATION.md).

The primary measurement starts with compressed bytes in memory, calls the public default-feature Rust `decode_parallel` and stops when the complete owned `Vec<u8>` returns. It includes allocation, scanning, all decoding, ordering, CRC checks, delivery, growth, final shrink and joins. Record file I/O, verification, process CPU, RSS and any warm-up separately. Throughput is output bytes divided by elapsed seconds in decimal GB/s.

Wikidata ×4 comprises four repetitions of the same 11,854,933-byte member set. The 47,419,732 compressed bytes expand to 838,800,784 bytes in 1,724 blocks. The compressed SHA-256 is `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`. The independently registered decoded SHA-256 is `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`. The ab hash is `0bb184f44d120804`.

| Whole-output goal | Maximum API time |
|---|---:|
| 6.00 GB/s | 139.800 ms |
| 7.50 GB/s | 111.840 ms |
| 10.00 GB/s | 83.880 ms |

## Dispatch in releases 0.5.28 and 0.5.29

The [published 0.5.29 tag](https://github.com/lmmx/mibz2/releases/tag/v0.5.29) peels to `13b237d20a709695efcf6a3af989b752d162aa4a`. The table gives the same routing at both releases. The compact handover between scanner and workers ships in 0.5.29. Source links below are pinned to that version.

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

`--spread` uses one logical CPU per core up to 10, then allows all CPUs. Other affinity restrictions, CPU quotas, disabled features or explicit overrides can change dispatch. The 9/36 stream row above retains its serial scanner. The nine-worker pool instead has each worker scan its own block.

* [Public entry and feeder](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/lib.rs#L1077-L1111) select `StreamDecoder::new` and feed owned copies of compressed data in 4 MiB chunks. The serial scanner reads the Huffman information and schedules block jobs. [The worker kernel](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L664-L670) inverts, expands and checks each block into private storage.
* [Dispatch](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L563-L595) applies [the measured affinity rules](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L3651-L3710) to [the worker plan](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L3815-L3839). The 10-core machine stays on block workers even for SMT thread counts. [The window](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L3506-L3512) scales to four slots per actual worker here.
* [Output assembly](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/whole.rs#L54-L78) uses scoped copiers, two for spread masks through 10 and four with 20 CPUs available. In general the number is the ceiling of available parallelism divided by five, clamped to two through four, independent of the thread request. The caller assigns disjoint ordered pieces of up to 1 MiB. The copier backlog threshold is 16 MiB, with one block allowed past it. [Growth and initialization](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/whole.rs#L122-L266) start with four times compressed length or 1 MiB, grow geometrically, join writers before extending length, and shrink the finished vector. For ×4 this means a first request of 189,678,928 bytes, then nominal capacities of 379,357,856, 758,715,712 and 1,517,431,424. Reserved capacity does not measure resident memory.
* [The in-memory reader](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/read.rs#L192-L210) calls `pool_workers_here`. For unrestricted requests of at least 10 it replaces the scanner with a ninth block worker. The comment above [the pool selector](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L3531-L3568) incorrectly names `decode_parallel` as that consumer. Its call sites and the public whole-output body establish the distinction.
* The sequential `decode` and `decode_blocks` use `SeqRouted`. A 1-thread call of `decode_parallel` still selects eager stream workers and the parallel assembler. A delegation to the sequential slice API must preserve the bounded stream scanner's item limit and exact error coordinates.

### What the worker actually sees

I reconstructed the original windows, verified the compressed digests, decoded the block metadata, verified the block and stream CRCs, and checked all 1,724 block lengths and symbol counts against [the Rust census](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv). The source rules give 932 Open-eligible blocks covering 838,765,216 bytes, or 99.9958% of output. The remaining 600 small run blocks and 192 column blocks cover 35,568 bytes combined. This was a deterministic replay of the decision conditions. The instrumented pool in #3437 independently counted 932 flat tours. Neither observation traces the release binary's workers. The main transfer opportunity is moving the complete block scan and output path, since the high-thread stream already selects OpenCells.


## What the tagged 0.5.29 run established

[The exact-tag whole-output job](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-decode-parallel/20261215T151952Z-13b237d20a70) started at 15:19:52 UTC with just `v0.5.29 v0.5.28`. It ended with exit 1 at 15:20:34 UTC. There is no published evidence bundle in that attempt. It supplies **no paired rate for either size**. The [stream scaling job](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-scaling/20261215T151807Z-13b237d20a70) also exited 1. The [in-memory reader](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-in-memory/20261215T144317Z-13b237d20a70) succeeded under its own delivery contract. See [the three attempt records](evidence/release-attempts.json). These receipts contain no failure explanation. The pinned diagnostic's public whole call remains the comparable ×4 observation.

Leave recovery with the existing release owner. Inspect the workstation logs for those attempts and confirm whether any timed rows were recorded before disposition. Retain failures and any partial results. Check for an approved successor including the extra ×4 file and a matching receipt. Avoid duplicate requests, manual repeats or changes to benchmark configuration under this handoff.

## Release measurements and earlier results

[0.5.28 whole-output receipt](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-release-decode-parallel/20261215T100957Z-233673b9a921) and [archive](https://github.com/lmmx/mibz2/blob/adf4663e7c25b24d78d46862ae16513422001927/release-scaling/decode-parallel-20261215T101003Z.tar.gz). SHA-256 `036dbfb6e2c29def30822a1c7db755fd8212c126b779e7ba68b218f9b99aa971`. Recomputed from the [ten recorded rounds per count](evidence/whole-0.5.28.csv). Every 0.5.28 result has 209,700,196 bytes, hash `a8830caee5c511a6`. This is **×1**. No ×4 throughput follows from multiplying its time or bytes by four.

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
| [#3399](https://github.com/lmmx/mibz2/pull/3399) | Compact handover, Wikidata 10-thread stream wall ratio 0.962 [0.940, 0.985]. | Shipped in 0.5.29 and exercised by the compact worker path. No independent whole-output gain follows from that stream ratio. |
| [10.58 and 8.50 GB/s](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/research/composition-probes/fully-paid-pool-x4/findings.tsv) | ×4, lent. Both received construction, codes and order. The first also received scanner output. | Experimental limits on an earlier decoder. The pool paying for its own work managed 5.25 GB/s lending in that study. |
| [#3246](https://github.com/lmmx/mibz2/pull/3246) and [#3253](https://github.com/lmmx/mibz2/pull/3253) | Pool lending ×4 at 130.69 ms, around 6.42 GB/s. Separate adoption test of the fast tour in production. | The fast tour ships and is available on admitted Open blocks. Its lending rate belongs to the other contract. |
| Isolated bandwidth, lookup, walk, RLE, CRC or VM timings | A particular operation, grant or host | They can suggest a change. Only a complete paid run can establish a production gain. |

The [#3366 batches](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-whole-output-placement-i9/20261214T203609Z-1a9770b6e231) cover 576 successful observations over two arms, three inputs, six thread settings and 16 rounds. The [#3364 reader wrapper](https://github.com/lmmx/mibz2/blob/c1e36815d5429760389a7a2f28b4679474e6da32/research/composition-probes/pool-lent-bzreader/real/src/main.rs#L355-L446) prints the untimed reference plan in the numeric thread and window fields even for pool arms. Its timed path, layout, actual reader and 1,724 candidates distinguish the pool. Across its 12 paired rounds, reading into recycled storage versus borrowing cost 1.0130 [1.0044, 1.0216]. That is a different memory workload from retaining an 839 MB allocation.


## Pool scanning and parallel copying on the i9

[Experiment #3429](https://github.com/lmmx/mibz2/pull/3429) **NOT-ESTABLISHED**. The focal input is Wikidata ×1 at ten unrestricted threads. The reference took 52.367 ms (4.004 GB/s) and the candidate 51.804 ms (4.048 GB/s). Across the 16 matched rounds the API ratio was 0.9962 [0.9802, 1.0125]. The CPU ratio was 1.1114 [1.0931, 1.1301]. Median process peak RSS was 249.19 and 260.20 MiB.

Keep this version out of production. The full wall ratio was 0.9985 [0.9849, 1.0123]. At 20, the API ratio was 0.9945 [0.9804, 1.0089] with 12.6% more CPU. At 10 and 20 the staged arm checks that the measured pool route actually ran on Wikidata. Its small-input and text controls check ordinary fallback. None of the text cells tripped the primary loss rule. The additional work and RSS bought no established improvement.

This answers a specific dispatch question. Borrowed input, nine whole-block workers and the existing four parallel copiers together did not preserve the reader's lending advantage on ×1. Paying for block discovery, more simultaneous work, retained buffers and final copying all remain plausible costs. This screen cannot attribute the loss to one of those operations alone. The next paid implementation should avoid at least one of them. Preserve the negative screen and do not repeat the unchanged arms.

| Input | Threads | API reference ms | API candidate ms | API ratio [95% interval] | Wall ratio [95% interval] | RSS Δ MiB |
|---|---:|---:|---:|---|---|---:|
| wikidata | 4 | 65.54 | 65.31 | 1.0041 [0.9907, 1.0177] | 1.0054 [0.9954, 1.0155] | -0.32 |
| wikidata | 10 | 52.37 | 51.80 | 0.9962 [0.9802, 1.0125] | 0.9985 [0.9849, 1.0123] | 11.00 |
| wikidata | 20 | 52.07 | 51.66 | 0.9945 [0.9804, 1.0089] | 0.9941 [0.9821, 1.0062] | 10.62 |
| text-x8 | 4 | 62.83 | 63.14 | 1.0035 [0.9877, 1.0196] | 1.0049 [0.9906, 1.0195] | 0.08 |
| text-x8 | 10 | 73.32 | 73.70 | 0.9843 [0.9628, 1.0062] | 0.9842 [0.9649, 1.0038] | -0.52 |
| text-x8 | 20 | 73.10 | 73.87 | 1.0094 [0.9865, 1.0328] | 1.0085 [0.9885, 1.0290] | 1.36 |
| text | 4 | 15.87 | 15.73 | 0.9983 [0.9749, 1.0222] | 0.9937 [0.9698, 1.0181] | -0.14 |
| text | 10 | 16.50 | 16.32 | 0.9844 [0.9554, 1.0143] | 0.9858 [0.9578, 1.0147] | 0.33 |
| text | 20 | 16.29 | 16.34 | 0.9899 [0.9606, 1.0201] | 0.9895 [0.9631, 1.0166] | 0.08 |
| random | 4 | 17.50 | 17.49 | 0.9966 [0.9854, 1.0080] | 0.9970 [0.9855, 1.0086] | -0.08 |
| random | 10 | 17.83 | 17.85 | 0.9992 [0.9835, 1.0151] | 0.9976 [0.9832, 1.0123] | 0.07 |
| random | 20 | 17.71 | 17.43 | 0.9870 [0.9753, 0.9989] | 0.9897 [0.9784, 1.0011] | -0.07 |

[Receipt](https://github.com/lmmx/mibz2/tree/2bcc57e7d1c4f2d605e2aeba0b3ae449adc5bc60/receipts/bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f) and [complete two-batch archive](https://github.com/lmmx/mibz2/blob/3c590ec41414cc42d78f1253080bf5b59c663f00/bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f-batch-0001.tar.gz), SHA-256 `eebef7e13f8a1772c5dc0ba9524db56dd39bc1d6fb39918106e4093f7761d2dc`. The [full paired data](evidence/pool.csv) include all 384 successful observations summarized by arm pair, file and thread count. These experiments used the full vector contract on ×1. Their throughputs do not measure ×4.

[The independent #3474 readback](https://github.com/lmmx/mibz2/pull/3474) ran the frozen tests and scorer. It confirmed NOT-ESTABLISHED, with no primary whole-API or wall win.

## Contiguous direct placement on the i9

[Experiment #3430](https://github.com/lmmx/mibz2/pull/3430) **REDESIGN**. The focal input is Wikidata ×1 at ten unrestricted threads. The reference took 51.755 ms (4.052 GB/s) and the candidate 46.728 ms (4.488 GB/s). Across the 16 matched rounds the API ratio was 0.9100 [0.8930, 0.9273]. The CPU ratio was 0.9135 [0.8953, 0.9321]. Median process peak RSS was 249.46 and 265.70 MiB.

The run confirms a whole-vector gain on ×1 for this experimental architecture. Median return latency fell by 5.027 ms. File-to-hash wall ratio was 0.9565 [0.9426, 0.9706]. At 20 requested threads the API ratio was 0.9128 [0.8965, 0.9293]. The pool changes worker count, scan, scheduling and delivery together. This evidence cannot assign the saving to any one component.

Both API and wall fall outside the registered guard on text ×8. At 10 its API ratio was 1.0619 [1.0210, 1.1044], its CPU ratio 1.1936 and its wall ratio 1.0542 [1.0181, 1.0916]. At 20 the API ratio was 1.0570 [1.0331, 1.0814]. At 8 the same architecture improved text ×8 to 0.8979 [0.8713, 0.9254] while reducing CPU to 0.8109. Plain text and random improved at every count. The memory and random guards did not decide this screen. Neither the positive Wikidata cell nor the runner's successful exit overrides REDESIGN.

The [pinned allocation](https://github.com/lmmx/mibz2/blob/5e4d34e5bf4b5f16e83fb92dccff4c0501b208c0/frontier/deltas/2026-12-15-pool-contiguous-output-pressure.md) can abort on valid inputs. Keep this arm out of production. Test [bounded placement with a lower worker count on sparse blocks](spare/TRANSFER.md) under a new registration. The archived writer was not the candidate measured here.

| Input | Threads | API reference ms | API candidate ms | API ratio [95% interval] | Wall ratio [95% interval] | RSS Δ MiB |
|---|---:|---:|---:|---|---|---:|
| wikidata | 8 | 51.20 | 50.05 | 0.9774 [0.9641, 0.9909] | 0.9986 [0.9881, 1.0093] | 6.53 |
| wikidata | 10 | 51.76 | 46.73 | 0.9100 [0.8930, 0.9273] | 0.9565 [0.9426, 0.9706] | 16.25 |
| wikidata | 20 | 50.84 | 46.89 | 0.9128 [0.8965, 0.9293] | 0.9551 [0.9436, 0.9667] | 15.87 |
| text-x8 | 8 | 73.82 | 65.61 | 0.8979 [0.8713, 0.9254] | 0.9117 [0.8885, 0.9355] | -6.68 |
| text-x8 | 10 | 73.87 | 78.48 | 1.0619 [1.0210, 1.1044] | 1.0542 [1.0181, 1.0916] | 12.40 |
| text-x8 | 20 | 73.71 | 78.15 | 1.0570 [1.0331, 1.0814] | 1.0500 [1.0301, 1.0702] | 14.50 |
| text | 8 | 16.40 | 13.04 | 0.7887 [0.7763, 0.8013] | 0.7989 [0.7859, 0.8121] | 13.78 |
| text | 10 | 16.39 | 13.20 | 0.8016 [0.7819, 0.8219] | 0.8107 [0.7928, 0.8290] | 14.05 |
| text | 20 | 16.46 | 13.10 | 0.8017 [0.7808, 0.8233] | 0.8069 [0.7853, 0.8292] | 14.36 |
| random | 8 | 17.59 | 12.86 | 0.7302 [0.7196, 0.7408] | 0.7421 [0.7322, 0.7521] | 1.35 |
| random | 10 | 17.84 | 12.92 | 0.7270 [0.7151, 0.7391] | 0.7388 [0.7274, 0.7504] | 1.58 |
| random | 20 | 17.61 | 12.89 | 0.7373 [0.7237, 0.7511] | 0.7481 [0.7369, 0.7595] | 1.60 |

[Receipt](https://github.com/lmmx/mibz2/tree/3818103126dd116a92355b892cd8ba032951d7d0/receipts/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9) and [complete two-batch archive](https://github.com/lmmx/mibz2/blob/590989db976d89b2470e87a8b4cdf2722bc1f73f/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9-batch-0001.tar.gz), SHA-256 `d70c1ad2ad8ca14dcd61c977442deb5bfaf9b9c48414436daad7771f83f7163d`. The [paired statistics](evidence/placement.csv) summarize [all 384 rows](evidence/placement-raw.csv) by arm pair, file and thread count. These experiments used the full vector contract on ×1. Their throughputs do not measure ×4.

[The separate #3480 readback](https://github.com/lmmx/mibz2/blob/3c3584936dd121d5eddbead1f0c753f586415781/frontier/deltas/2026-12-15-pool-contiguous-output-readback.md) reports nine passing scorer tests at the exact dispatch pin and the same REDESIGN verdict from the registered scorer. Direct placement won all 16 focal API pairs. Leave the measured benchmark on its research branch.

# What to change first

The current stream path is already using the fast OpenCells implementation for almost every output byte at high thread counts. Its serial scanner and the cost of retaining the complete result remain separate problems. The [0.5.29 recalibration](https://github.com/lmmx/mibz2/blob/b30763d685843f482e20ef76a1c5b068bb67697a/recalibrate-0529/run-20261215T124412Z.tar.gz) selected no worker or window changes. On unrestricted Wikidata ×4 at a 10-thread request, 8/32 achieved 158.5 ms of stream wall time and 9/36 took 162.1 ms. The pool's ninth worker helps only if the work is divided differently.

## Where output handling moves bytes

For the shipped [run path](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/lib.rs#L760-L835), the inverse BWT writes the pre-RLE1 bytes into a block vector. [In-place expansion](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/rle.rs#L247-L314) may first move data up, then compacts literals forward. Once verified, the assembler copies the block to its final address. Replaying the original run offsets, counts and prefix growth gives the following logical lengths for ×4.

| Operation | Bytes | Scope |
|---|---:|---|
| Upward tail shifts | 199,590,236 | 236 blocks with positive peak growth |
| Forward literal copies | 745,981,612 | Only ranges whose source and destination differ |
| Run fills | 215,136 | 48,116 edits on the run path |
| Final assembly copy | 838,800,784 | Every output byte |

These lengths are source-level operations. They cannot be added to measured DRAM traffic or converted directly to wall savings. [A prior single-core test](https://github.com/lmmx/mibz2/blob/233673b9a921fdf589c1304f24b2674f936a2fc5/research/composition-probes/rle1-inplace-shift/findings.tsv) found the moves cheap and another spare buffer slower. Direct placement has a different opportunity. It can plan expansion from the inverted bytes and write once to the caller's final addresses, removing both in-place movement and a completed intermediate block. It still has to discover lengths, enforce exact order, place real output, validate all CRCs, manage capacity and discard failed speculation.

The nine-worker alternative in [#3429](https://github.com/lmmx/mibz2/pull/3429) preserves the existing parallel assembly and uses borrowed compressed input. Its density test searches 16 slices of 32 KiB on inputs at least 8 MiB, and requires at least nine candidate block markers. Replaying those sample offsets on ×4 yields 24 hits. The gate therefore admits this file on the unrestricted i9. Discovery, chain verification and fallback are still required. The gate establishes neither valid input nor a timing result.

The proposed vector in [#3430](https://github.com/lmmx/mibz2/pull/3430) has a [production blocker](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/research/composition-probes/pool-contiguous-output/diagnostics/epochs.md). Its speculative allocation aborted twice under a 680 MiB virtual-memory limit on inputs that returned 80 MiB correctly in the public decoder. The [fallible bounded implementation](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/src/placed/contiguous.rs) handles pressure and cancellation at epoch boundaries. Its current caller requested 866,055,216 bytes of zero initialization over 26 epochs in a ×4 schedule replay. The proposed writer uses disjoint spare slices with checked completion before extending the vector. It requires compilation, differential and adversarial tests, Miri, independent safety review, and a new end-to-end comparison before adoption.


## A paid change that can reach the current whole decoder

[The new #3473 readback](https://github.com/lmmx/mibz2/pull/3473) found that correcting RLE1 output addresses between groups of spelling pages beat both controls on the i9. The arm that found all edits itself took 134.425 ms versus 138.225 ms for stock and 137.221 ms for the same instrumentation without the change. Over 20 unrestricted 10-thread pairs on Wikidata ×4 the elapsed ratios were 0.97424 [0.96671, 0.98183] and 0.97657 [0.96180, 0.99156]. CPU relative to stock was 0.97948 [0.97089, 0.98816] and RSS 0.99886 [0.99275, 1.00502]. **All three arms lent blocks.** The experiment supports a transfer test. It does not establish any time saving for the returned vector. [Frozen source and rules](https://github.com/lmmx/mibz2/blob/d896303846e3cad3d8af8f03af878770754d31c9/research/composition-probes/osf-page-settlement/README.md).

The [pool](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/pooled.rs#L343) and [stream worker](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/parallel.rs#L1391) both call [decode_owned](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/lib.rs#L773-L835). This is the shortest path to testing the result on the shipped whole decoder. Keep the shipping scanner, worker count, assembly and API intact. Check current ownership for an existing implementation before starting one.

1. Extract only the earned calculation from [cursor.rs](https://github.com/lmmx/mibz2/blob/d896303846e3cad3d8af8f03af878770754d31c9/research/composition-probes/osf-page-settlement/cursor.rs) and [live.rs](https://github.com/lmmx/mibz2/blob/d896303846e3cad3d8af8f03af878770754d31c9/research/composition-probes/osf-page-settlement/live.rs). Remove the global mode, training, lookup, supplied-position code and public instrumentation from [the diagnostic patch](https://github.com/lmmx/mibz2/blob/d896303846e3cad3d8af8f03af878770754d31c9/research/composition-probes/osf-page-settlement/instrument.patch). Limit this path to owned run records and a verified tour. Make successful expansion and its computed CRC explicit to the caller. Perform the stored CRC comparison exactly once. A plain inverse still returns the original pre-RLE1 block.
2. At ordinary page boundaries with at least 8 KiB and at end of block, advance CRC through the settled prefix only. Preserve up to four trailing raw bytes when waiting for a token count. If moving bytes risks the unread tape, postpone the entire group and its CRC. A postponed group can exceed four pending bytes. Test split quartets and counts, positive excursions, evacuation and terminal truncation.
3. If coverage, growth or parsing fails after mutating the tape, disable the specialization and repeat inversion from retained run records. The old links are no longer a valid fallback. Exercise the forced off-cycle retry and verify the exact published error, first failing bit and block. Confirm the public vector on ×4 plus the normal controls before any adoption.
4. Keep this distinct from the [direct placement planner](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/src/placed/contiguous.rs#L132-L160). It requires exactly n **pre-expansion** bytes and scans them for RLE1. Returning expanded bytes there can reject valid lengths or expand them twice even if the lengths happen to agree. The spare writer already removes the completed intermediate block. Test the two changes as separate routes first.

## The missing five-thread dispatch

[The #3431 receipt](https://github.com/lmmx/mibz2/tree/evidence/receipts/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f) and [archive](https://github.com/lmmx/mibz2/blob/d5fd561f16aed0fe054218d392a944867cd008c5/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f-batch-0002.tar.gz) contain 1,512 successful measurements. These are 18 paired rounds on seven files with one CPU per core. Each timed stream performs input, consumption and hashing. The Open arm directly constructs workers. The control pays default dispatch. Neither arm returns a vector.

| Requested | Default kernel and workers | Default ×1 wall ms | Full-count Open ms | Paired ratio and 95% interval |
|---:|---|---:|---:|---|
| 4 | Open 3 | 84.10 | 85.35 | 1.0076 [0.9957, 1.0196] |
| 5 | Eager 5 | 111.05 | 72.25 | 0.6490 [0.6384, 0.6598] |
| 6 | Open 5 | 62.10 | 62.40 | 1.0132 [0.9921, 1.0347] |
| 7 | Open 6 | 57.05 | 55.80 | 0.9754 [0.9508, 1.0006] |

At five, the matched explicit eager comparison gave 0.6441 [0.6313, 0.6572] on Wikidata. Median RSS fell from 97.11 to 39.84 MiB versus default. All seven file comparisons favored Open against default, including text at 0.9116 [0.8812, 0.9430]. Against explicit eager, runs slowed from 2.70 to 2.85 ms, a paired 1.0578 [1.0152, 1.1021]. Records at six also slowed against explicit eager. Keep the small files in the transfer test.

The [broader PR #3468](https://github.com/lmmx/mibz2/pull/3468) merged as [master at `93229941`](https://github.com/lmmx/mibz2/commit/932299414300129270dc412b9320aa1b31fc213a) with the trace repair. On the target i9, **pinned five changes to O 5/20 on this commit**. The 0.5.29 table above remains accurate for that tag. The [new selector](https://github.com/lmmx/mibz2/blob/932299414300129270dc412b9320aa1b31fc213a/src/parallel.rs#L586-L597) runs after the measured trims. Unrestricted ten and spread ten are unchanged. Preserve [the pinned-five implementation](https://github.com/lmmx/mibz2/blob/9118cb2f1aef1323d42899c35cc9088c7651c170/research/composition-probes/middle-workers-open/pinned-five.patch) as a fallback. One entry in `trim_cell` changes the worker kernel under the exact measured profile while retaining 5 workers and 20 default slots. The peer's original narrow variant passed [25 targeted tests](https://github.com/lmmx/mibz2/blob/9118cb2f1aef1323d42899c35cc9088c7651c170/research/composition-probes/middle-workers-open/PINNED-FIVE.md). Additional public API error tests are drafted. The existing unrestricted five-thread call already uses OpenCells. This should improve a hole in the curve and has no direct impact on the main ten-thread case.

## Python delivery

[Experiment #3432](https://github.com/lmmx/mibz2/pull/3432) finished on the i9. The [final archive](https://github.com/lmmx/mibz2/blob/6dcd187b26a71f1bbbae3f5a9d08e6df40232a7c/bench-python-lent-i9/20261215T135101Z-b526d66b75b4-batch-0001.tar.gz) contains 576 successful observations, 12 paired rounds and no hash mismatch. The unrestricted Rust whole-output control used the compact decoder. The Python control already included parallel handover from Rust to CPython. At one thread Python uses the sequential decoder.

| Requested | Rust whole API ms | Python whole API ms | Python given the exact length ms |
|---:|---:|---:|---:|
| 1 | 313.560 | 359.666 | 307.538 |
| 4 | 64.689 | 98.756 | 115.201 |
| 10 | 51.665 | 82.439 | 97.140 |
| 20 | 51.675 | 82.240 | 96.861 |

These are Wikidata ×1 medians. At 10 threads the Rust control returned 4.059 GB/s. The length-assisted implementation allocated and zeroed a Python result and copied blocks into it serially. Relative to the existing Python function, it took 1.1801 [1.1625, 1.1979] of the API time despite lower median process CPU (483 vs 558 ms) and RSS (285 vs 306 MiB). It also lost at 4 and 20 threads on Wikidata. The separate block reader lowered Wikidata time through EOF by 9.0% at 10 threads and 10.0% at 20. Text regressed by 9.9% and 13.1%. The [frozen rule](https://github.com/lmmx/mibz2/blob/b526d66b75b45dac080792408825599f2682da1a/research/composition-probes/python-lent-reader/PHYSICAL.md#L68-L76) points to repair or deferral for both routes. Neither establishes a whole-output ×4 gain.

## Reading the experiment tables

The cooperative tables retain all registered input and thread combinations. Medians, differences of medians and paired geometric ratios serve different purposes. Intervals are two-sided 95% t intervals on paired log ratios. Milliseconds and MiB use separate rows. The unrounded archive data and frozen scorer govern each formal disposition. The cooperative tables use an independent calculation. The contributors to #3468, #3474 and #3480 report running the frozen scorers for #3431, #3429 and #3430. The atomic #3437 run produced its own verified scorer report. For the other readbacks check for an existing official result first and use the pinned commands in CONTINUATION.md as needed.

* [Five-thread stream and controls](five/paired.csv)
* [Python and Rust controls](evidence/python.csv)
* [Pool with parallel copy](evidence/pool.csv)
* [Direct placement](evidence/placement.csv)
* [Twelve paid ×4 rounds](evidence/whole-x4.csv)
