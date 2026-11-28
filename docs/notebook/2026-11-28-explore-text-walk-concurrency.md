# Text's worker CPU grows with concurrent walks, not with workers: the fallback route's footprint, not the lifecycle

In one line: on the i9, the same eight text workers spend 1.35x the CPU on the same blocks when they are given ten physical cores instead of eight. Random and Wikidata show no such effect. So text's slowdown from 4 to 10 workers is contention among Segmented fallback walks running at the same time, not a per-worker lifecycle cost. The fallback route's per-worker heap (about 13.7 MiB on text: census note below) fills the 20 MiB L3 at about three concurrent walks, which is where text's inflation begins.

- **Claim:** `explore` (recurring). The phenomenon is from `docs/notebook/2026-11-28-explore-shipped-knee-worker-bound.md`, which recorded text's worker CPU rising 132 -> 430 ms from 3 to 10 workers with a flat wall, and attributed it to lifecycle and waiting.
- **Evidence:** `origin/evidence` `f8b21e4`, recalibrate-0518/run-20261128T100510Z.tar.gz, SHA-256 `51fb951b...97f2` (matches its `.sha256`). Recipe commit b4d25f64 on top of 7be50513, default features. The frozen verdicts are VOID; the rows are intact (12 interleaved rounds a cell, 2 s settle). Arms `mibz2-occ-N-S` are `BzReader::parallel_workers(N, S, lazy = true)`: plain workers on a condvar queue (`src/parallel.rs` `Jobs::recv`), with no spinning anywhere in that path. Pinned cells use CPUs 0..N-1, which are distinct physical cores (lscpu-e), so there is no SMT.
- **Method:** W = the sum of the `mibz2-N` threads' CPU from `thread_cpu` (10 ms ticks, mean of 12 rounds). Paired ratios are per-round medians with a 4000-resample bootstrap 95% interval. "Active walks" = W / median wall, the mean number of workers on CPU.

## The discriminating cells: same workers, same blocks, more cores

| corpus | W ratio, k = 8: 10 cores / 8 cores | k = 6: 10 / 6 | k = 6: 8 / 6 |
|---|---:|---:|---:|
| text | **1.354 [1.253, 1.369]** | 1.258 [1.188, 1.312] | 1.194 [1.094, 1.299] |
| random | 0.958 [0.900, 0.960] | 1.000 [1.000, 1.042] | 1.000 [0.959, 1.022] |
| wikidata x4 | 1.007 [0.993, 1.023] | 0.978 [0.971, 0.985] | 0.996 [0.981, 1.015] |

A per-worker fixed cost (thread start, first faults, teardown) depends on k, not on how many cores the k workers have. On text, the cost depends on the cores: with fewer cores the eight workers time-share with the scanner and the reader, fewer walks run at once, and each walk costs less. That rules out lifecycle as the cause of text's worker inflation. What is left is contention between simultaneous walks.

## Active walks explain all three corpora

- **Text:** the scanner finishes all of text's blocks in about 20 ms (S = 20-36 ms), so all k workers walk at once. Active walks rise 2.0 (k = 3) -> 2.9 (5) -> 3.3 (6) -> 4.5 (8) -> 5.7 (10, unpinned). W stays flat at 128-135 ms up to about 2.2 active walks, then rises: 152-160 at about 2.9, 190-197 at about 3.3, 298-318 at about 4.6, 404-465 at about 5.5. Per block that is 3.3x at k = 10. The scanner (20 -> 32-36 ms, +60%) and the reader (`main` 0 -> 25 ms) inflate too, so the contention is shared, not confined to the workers.
- **Random:** it takes the same Segmented route with the same block size. But its scanner is slow (S = 63-70 ms, more than W/k), so it caps itself at 2.3-2.8 active walks at every k from 3 to 10. W is flat (229-265 ms) and no cell crosses text's onset.
- **Wikidata:** it runs 5-8 active walks, but on OpenCells. Its scratch is about 1.5 MiB resident a worker (census note below), so seven walks still fit in L3. W is flat to 8 workers and rises only 17-20% at 9-10.

The per-worker heap of the fallback route on text is about 13.72 MiB (`docs/notebook/2026-11-28-opencells-rss-heap-census.md`, table 2). `fallback.tt` is reserved twice over (7.0 MiB, through `runs::fill_avx2`'s `tt.reserve(n + 8)`). `fallback.seg.bufs` reaches 4.87 MiB at 18% fill. The hot part of one walk is roughly the T-vector (3.5 MiB, random access), the bytes written across 512 segment buffers (0.9 MiB), `out` (0.9 MiB) and the runs. That is about 6 MiB, so three walks fill the i9's 20 MiB L3, and text's onset sits between 2.2 and 2.9 active walks. This is the L3 footprint law that `#1053` showed for `A6b`, now on the route that 11 of 12 text blocks take (`RunsFallback`).

## Local mechanics (4-vCPU Xeon VM, 260 MiB L3; not the i9)

- **The route, confirmed in gdb:** `decode_owned::<OpenCellsOf<false>>` -> `invert_runs` -> `walk_back_room_with_kernels` -> `room_segments` (`src/bwt.rs:1531`, `b.reserve(cap)`, cap = 2n/ns + 64 = 3,579 B for ns of about 512).
- **Page-at-a-time heap growth:** each worker's first walk grows its glibc arena one page at a time, with no top pad on non-main arenas: about 540 `mprotect(4096, RW)` calls a worker (548 at k = 1, 1,083 at 2, 2,159 at 4). Of the heap-growing mallocs, 3,600 are 3,579-byte segment buffers and 810 are their doubling reallocs. This is a warm-up cost, not a per-block one.
- **TLB shootdowns:** text's shootdown IPIs grow with k (28, 159, 465, 631 at k = 1..4, medians of 5), while random's and records' stay at 50-110. They do not come from that `mprotect` growth: `MALLOC_ARENA_MAX=1` cuts the `mprotect`s to 20 and leaves 632 IPIs. Their source is not identified (no tracefs or perf here).
- **No user-time inflation on this VM:** text user CPU is 0.27 s at k = 1 and 0.30 s at k = 4 (+11%). That is expected if the cause is the 20 MiB L3, since the VM's 260 MiB L3 holds every walk. The VM can neither confirm nor refute the L3 attribution.

## What this means

- **Text's knee is set by the fallback route's footprint, not by plumbing.** The shipped unpinned 10-20T plan (8/32) runs text at 4.5-4.8 active walks, so W is 2.3x and the wall is 66-68 ms, against 58-60 ms at 4-5 workers. Cutting the fallback walk's hot footprint, or capping concurrent fallback walks at what L3 holds, is a text-at-high-threads lever. Derived, not measured: about -10..-13% text wall and about -40% text CPU at 8/32.
- **Surface correction:** the Seg row's 8-worker room said "scales linearly with worker count off wikidata". On the i9 it does not, past about three concurrent walks.
- **For scanner levers on text:** text's scanner also inflates (+60% at 10 workers), so scanner prices on text at high k inherit this contention.
- **Caveats:** one bundle, one machine. `thread_cpu` is CPU time, and on text that includes time stalled on memory; that is the point being measured, but it cannot separate L3 misses from DRAM bandwidth or kernel memory-management contention. The L3 attribution rests on the footprint arithmetic and the three-corpus pattern, not on PMU counters. A PMU cell (`cycle_activity.stalls_l3_miss` on text at pinned 8 vs 10 cores, k = 8) would settle it; idea `fallback-walk-footprint`.
