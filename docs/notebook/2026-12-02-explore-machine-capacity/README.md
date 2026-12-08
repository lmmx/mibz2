# 10 GB/s is a work problem: the reference cell already uses 87% of the machine

*Explore, 2 December 2026. Cold readback of primary i9 rows plus a deterministic instruction profile on a VM. No `src/` edits.*

## Question

The destination is 10 GB/s on Wikidata x4 (about 839 MB in 83.9 ms). `frontier/DECODER.md` prices it per station: the scanner and worker terms would need about 40% and 43% cuts "with unchanged station definitions and resource allocation". This note asks a different question, one that holds for **any** reorganisation of the pipeline. How much CPU does the decoder spend in total, how much of the machine does the reference cell already use, and what does that leave for scheduling levers such as pooled or hybrid scanning, more workers or SMT, as opposed to removing work?

## Primary evidence

- `origin/evidence` `9b1d9dc2d2`, `recalibrate-0523-r3/run-20261130T232347Z.tar.gz`. SHA-256 `9aab8b80…b5f1` matches its sidecar. It holds 648 pinned and 1,152 unpinned `ab` rows at v0.5.23 on the i9-10900K, 12 rounds per cell.
- `origin/evidence` `395151e930`, `release-scaling/run-20261201T101756Z.tar.gz`. SHA-256 `2205be53…4509` matches its sidecar. It holds Wikidata x1 at 1–20 threads.
- `cpu` in an `ab` row is the child's kernel-exact process CPU (`RUSAGE_SELF`), covering the timed decode and the in-contract hashing consumer (`examples/ab.rs:152-179, 1597-1599`). `thread_cpu` is sampled every 10 ms. Workers that exit between samples and tick truncation leave about 85–190 ms per run unattributed, so the per-thread split is used only for shape.
- `capacity.py` derives `r3_capacity.tsv`, every corpus × placement × thread count × arm, from those rows. It reproduces byte for byte.

## Finding 1: the binding resource is total CPU-seconds

Pinned 10 threads (cores 0–9, no SMT siblings), Wikidata x4, medians of 12:

| arm | wall ms | process CPU ms | CPU / 10 cores | machine utilisation | W/k ms | scan ms |
|---|---:|---:|---:|---:|---:|---:|
| `occ-6-24` | 214.6 | 1465 | 146.5 | 0.683 | 190.0 | 140 |
| `occ-7-28` | 188.2 | 1483 | 148.3 | 0.788 | 170.0 | 140 |
| **`occ-8-32` (reference, 4.80 GB/s)** | **174.9** | **1525** | **152.5** | **0.871** | 146.9 | 140 |
| `occ-9-27` | 192.1 | 1546 | 154.7 | 0.805 | 135.6 | 140 |
| `occ-9-36` | 195.2 | 1617 | 161.7 | 0.829 | 138.9 | 150 |
| `occ-10-40` | 203.3 | 1618 | 161.8 | 0.796 | 127.0 | 150 |

- **The station bound does not predict the 9th and 10th workers.** With 9 or 10 workers, W/k falls below S (135.6 and 127.0 ms against 140 ms), yet the wall *rises* by 17 and 28 ms. With 8 workers the process already runs 11 threads on 10 cores: 8 workers, the scanner, `main` (the reader and consumer, 60 ms) and the feeder. One more worker oversubscribes the cores the scanner shares.
- **Work conservation bounds every reorganisation.** Any schedule's wall is at least process CPU divided by usable cores. For the reference cell that is 152.5 ms, and it runs at 174.9 ms, which is 87.1% utilisation. Perfect scheduling of today's work on 10 cores therefore reaches at best about **152 ms (5.5 GB/s, −13%)**. Pooled, hybrid or jump-ahead scanning, admission and slot tuning, and worker-count plans all live inside that 13%.
- **SMT adds no usable capacity to the shipped decoder.** Unpinned on all 20 hardware threads, the best Wikidata wall is 181.5 ms (`occ-8-32` at 10T), worse than pinned 174.9 ms. Extra workers raise process CPU: 1,869–1,990 ms with 10 workers at 20T, utilisation above 1.0 measured against 10 cores. The wall does not move. The added thread-time is per-thread slowdown, not throughput.
- **Wikidata x1 needs the same work at every count.** In the release-scaling rows, process CPU is 365 ms at 1T, 386 ms at 10T and 417–430 ms at 12–20T. Four times 381 ms is the x4 reference's 1,525 ms. The CPU per decoded byte is a property of the computation, not of the plan.

**Consequence for 10 GB/s.** 83.9 ms on 10 cores is 839 core-ms. At 100% utilisation the process may spend at most **839 ms CPU on Wikidata x4, −45% from 1,525 ms**. At today's 87% utilisation the limit is 730 ms (−52%). The scanner (140 ms) and `main` (60 ms) are about 13% of the CPU. Even with both untouched and the rest of the overhead held, the **workers must lose about 52–60% of their CPU**, from 1,175 ms to about 470–560 ms. An idealised pipeline cannot supply that; only removing work per byte can, unless the computation is reshaped to gain throughput from SMT.

At the reference clock (about 4.9 GHz) this is a budget of **4.9 cycles per decoded byte, all-inclusive, at 100% utilisation**, against **8.9 cycles per byte** today (1,525 ms × 4.9 GHz / 838.8 MB).

## Finding 2: where the instructions are on the default path (VM, deterministic)

`block_costs.rs` (copy it into `examples/` to build) decodes `corpora/wikidata.bz2` (82f65ace…, 431 blocks, 209,700,196 B) block by block on one thread with the production `Scanner` and `decode_block::<OpenCells>`, as `station_balance` does. Under callgrind (valgrind 3.22, x86-64-v3 dispatch, release profile with fat LTO) one pass executes **3.93 G instructions, 18.75 per decoded byte**. Self cost is grouped by source file, which survives LTO inlining. Standard-library lines are attributed to the function they were inlined into (`callgrind_by_file.txt`, raw in `callgrind_self.txt`):

| stage (files) | Ir per byte | share |
|---|---:|---:|
| Open construction: `open.rs`, `open/endpoint.rs`, `open/outq.rs` (+ inlined std) | 7.64 | 40.7% |
| Four-lane walk: `open/lanes.rs` (+ inlined std) | 3.68 | 19.6% |
| MTF/RLE2 to runs: `runs.rs` `front_avx2` | 2.07 | 11.0% |
| Scanner: `huff.rs`, `bits.rs`, `block.rs`, `decode_runs_bmi2`, `Patches::flush` | 1.57 | 8.4% |
| std inlined into the driver's `main` (LTO; unattributed) | 1.02 | 5.4% |
| RLE1 + CRC: `rle.rs`, `crc::clmul_update` | 0.93 | 5.0% |
| libc `memset` (704 calls, about 3 per Open block; see below) | 0.88 | 4.7% |
| libc `memcpy` | 0.53 | 2.8% |

The same decoder runs on the i9 at about 8.9 cycles per byte. Its harness also hashes the output, which this driver does not, so the implied whole-process IPC is at most about 18.75 / 8.9 ≈ 2.1. At that IPC the 10 GB/s budget is about **10.3 instructions per byte**. **Open construction alone is 7.6.** Instruction share is not time share: the walk is latency-bound, so its time share exceeds its 19.6% instruction share. The table says where executed *work* lives, not the wall.

The `memset` is not the walk buffer's `out.resize(n + INLINE, 0)` in `construct_capped`. Keeping `out`'s length between blocks (`KEEP_LEN=1`) leaves it unchanged, at 185.24 M before and after. Its native caller was not identified (the native dispatch picks an EVEX `memset` without symbols). Under valgrind's per-iteration `rep stosb` counting, its size is about 0.76 MB zeroed per Open block, a few ms per 209.7 MB. That is small but nonzero, and **unattributed**.

## Smaller observations

- 197 of Wikidata's 431 blocks decode to under 1 kB (Wikimedia's dump flushes). On one thread they cost 0.6 ms scanner and 0.4 ms worker of 362 ms (`wikidata_blocks_vm.tsv`). They matter only to admission (the runt rules), not to work.
- On `random`, pinned 10T wall is 96–98 ms at every worker count, with utilisation 0.43. It is scanner-bound at a 70 ms scan, and its remaining wall is fixed per-run cost, not work. On `text`, utilisation rises with workers (0.58 → 0.82) while the wall worsens. That is the known concurrent-walk inflation (`fallback-walk-footprint`).

## What this changes, and what it does not

- It does not overturn the station picture or any frozen verdict. It adds an architecture-independent bound: **scheduling levers are capped at about −13% at 10 cores**, and the distance from 5.5 to 10 GB/s must come from **CPU removed per byte**, chiefly in the Open route's construction and walk. Alternatively, the computation can be reshaped to gain SMT throughput, which the shipped plan shows none of.
- For prioritisation: a lever that only moves work between threads (pooled or hybrid scan, worker counts) should be priced against the 152 ms work floor, not against the 140 ms scanner. A lever that removes work (construction avoidance, a compact or fused representation, cheaper MTF-to-runs) is priced against the 4.9 cycles per byte budget.
- Not established: per-stage *time* on the i9 for v0.5.23 (this note gives VM instruction shares), the native `memset`'s caller, and whether an SMT-aware worker (two blocks per core, latency hiding) could add capacity. The last is a distinct mechanism question. No measurement here supports or excludes it.

## Caveats

VM: 4-vCPU Xeon @ 2.1 GHz with AVX-512, no PMU. Valgrind dispatches glibc to its AVX2 variants. Instruction counts are deterministic but VM-side, and they cover the single-thread `decode_block` path, not the parallel worker's `decode_owned` path. The i9 numbers come from frozen bundles and are read, not re-judged. Per-thread CPU has 10 ms resolution. Process CPU is exact.
