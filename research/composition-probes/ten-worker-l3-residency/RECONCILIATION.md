# Reconciliation of i9-10900K Worker-Count Sweeps & Scaling Costs (`decode_parallel`)

Investigation: `decoder-composition--ten-worker-l3-residency`
Base pin: `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, post-0.5.38)
Objective: `decode_parallel(data, 10)` fresh contiguous `wikidata-x4.bz2` (**838,800,784 B**, 1,724 blocks: 928 `rank_prog`, 4 `prog`, 600 `fallback`, 192 `small`) in **83.88 ms** (10 GB/s) vs **125.77 ms** in `v0.5.38` (6.67 GB/s). Gap: **-41.89 ms wall (-418.87 worker-ms, -33.31%)**.

## 1. Why `release-decode-parallel` jumps sharply at `T=10 -> T=12`

From `src/parallel.rs:3969` (`whole_output_workers`), public `decode_parallel` enters the direct 10-worker contiguous route (`placed::contiguous::budget::attempt_budget`, `MAX_WORKERS = 10`) **only** when `shared_cores(t) && threads >= t.phys && t.phys >= 8`.

In `bench/release-decode-parallel/*-0.5.38/runs.jsonl` (Wikidata x1, 209,700,196 B):
- **`T = 1..10` (`cpus = 0..T-1`, pinned 1 CPU/core):** `shared_cores` is `false`, so `decode_parallel` falls back to `decode_parallel_shaped` (`StreamDecoder`, capped at 6 decode workers + 1 scanner) and pays `runq_s` contention + extra copies (`T=10`: **47.80 ms**, `cpu = 370.6 ms`).
- **`T = 12, 16, 20` (`cpus = all`, SMT siblings present):** `shared_cores` is `true`, so `decode_parallel` enters `placed::contiguous` at `MAX_WORKERS = 10` (`T=20`: **36.68 ms**, `cpu = 358.9 ms`, **23.3% faster** than `T=10` pinned!).
- Same dispatch explains `contended-first-touch` (`2026-12-23-contended-first-touch.md:118`): `taskset` on 8 cores took **189.7 ms** vs **135.9 ms** at 10 unpinned cores (+39.6%, far beyond 10/8 = +25%).

## 2. Three-way cost taxonomy (reconciled from archived i9 physical traces)

### (A) Costs that **serialize or idle** (`10T - C`: **bounded at 3–6.7 ms**, NOT the 41.89 ms gap)
| Term | Evidence pin | Value (x4, 10W) | Share of 125.77 ms | Notes |
|---|---|---:|---:|---|
| Exact clock occupancy bound (`10T - C`) | PR #4100 `OCCUPANCY.md` on `0.5.38` (`004d9c30673c`) | **<= 6.72 ms** (mean 68.14 w-ms; proxy ~4.95 ms) | <= 5.3% | Perfect packing at fixed CPU leaves **>= 119.05 ms (7.05 GB/s)** |
| `candidates()` pre-scan + 9-thread spawn/join | `stage-counters-i9` (`3271d52f`) | ~2.77 ms eq (27.7 w-ms) | 2.2% | Spawns/joins 9 threads before epoch spawns 9 new threads |
| `other_overhead` (setup, lock, tail, frees) | `stage-counters-i9` (`3271d52f`) | ~2.76–6.8 ms eq | 2.2–5.4% | `local-finish-schedule`: 4.2 ms (3.1%) x4, 6.8 ms (2.9%) distinct |
| Whole-block reordering idle share | `epoch-edge-scratch-ownership` (#3912) | **0.7%** x4, **0.5%** distinct | 0.7% | Replayed on VM block times (no L3 contention) |

### (B) Costs that **grow super-linearly with concurrency** (the **2 MiB/worker L3 cliff** & DRAM knee)
| Observation | Evidence pin | Measured loss |
|---|---|---|
| `BzReader::parallel` `cpu` vs `1T` (x1) | `release-scaling` 0.5.38 | `1T` 226.6 ms -> `4T` 250.4 (+10.5%) -> `12T` 265.4 (+17.1%) -> `20T` 277.7 (+22.6%) |
| `inmem_lent` throughput/worker (x4, **0 fresh faults**) | `release-in-memory` 0.5.38 | `1T` 1,012.3 MB/s/w -> `4T` 917.5 (-9.4%) -> `8T` 843.8 (-16.6%) -> **`10T` 776.1 (-23.3%, -8.0% from `8T -> 10T` alone!)** |
| `pool-concurrency-sweep` slope | `9d445f31` (Dec 8) | **+29.7 [+24.6, +34.8] core-ms per active decoder** even at <1 MB waiting; +76 core-ms jump at 9W (>1.3 MB waiting) |
| `pool-thread-counters` DRAM stalls | `5ba9b1e5` (Dec 8) | Invert `STALLS_L3_MISS`: `19.1 -> 105.9 core-ms` (**+88.8 to +92.6 core-ms**) from 3.7 to 7.1 active decoders; demand L3 misses **x6.8** (`18.9 -> 127.8 KB/blk`) |
| `pool-contention-combined` super-additive knee | `298f8ee8` (Dec 9) | `+cap6` (13.6 c-ms) + `+write` (34.0 c-ms) = **+80.5 c-ms (90.6% of E)** at 27.8 GB/s IMC; prefetch ratio drops `x0.691` |
| `10t_direct` vs `10t_stream` non-`dst` stages (`mtf..chase`) | `stage-counters-i9/report-smt.md` (`3271d52f`) | **+101.7 core-ms (+490.2M cyc, ~10.2 ms wall!)**: `wiring` **18.3% -> 48.2% BE% (IPC 1.55 -> 1.02, +33.5 c-ms for only +41.8M insns!)**, `chase` **+22.7 c-ms**, `pass1` **+14.3 c-ms**, `induction` **+23.6 c-ms**, `mtf` **+7.6 c-ms** |
| Fresh-page kernel cost `1W -> 10W` | `contended-first-touch` (`4ec4a8a9`) | `3,725 -> 4,270 cyc/page` (+14.6% from contention; clock `5.29 -> 4.90 GHz` adds ~7%) |
| **Deterministic L3 cliff on `29ce1ebc8`** (this probe) | Valgrind Cachegrind, `wikidata.bz2` scaled x4 | `16M (1W)` **888.0 MB** -> `4M (5W)` **983.4 (+95.4)** -> `2.5M (8W)` **1,343.6 (+455.6)** -> **`2.0M (10W)` 1,851.1 (+963.1 MB, +507.5 MB from `8W -> 10W` alone!)** |

### (C) Costs that **scale roughly linearly with workers** (floor for fixed work)
| Term | Evidence pin | Value (x4, 10W) | Notes |
|---|---|---:|---|
| Fresh-output first touch (`clear_page` + fault) | `contended-first-touch` (`4ec4a8a9`) | **12.5 ms** crit path (+4.9 ms unnamed kernel residual + 1.2 ms non-output faults = **18.5 ms** total) | Matches `inmem_lent(10)` 108.1 ms vs `decode_parallel(10)` 125.8 ms (**17.7 ms gap**) |
| Core compute (`huff`, `mtf`, `pass1`, `induction`, `wiring`, `chase`, `spelling`, `crc`) | `stage-counters-i9` (`3271d52f`) | ~1,100–1,200 w-ms | Even at ideal 10x single-core clock-scaled rate (`9.37 GB/s`), `inmem_lent(10)` would be 89.5 ms (vs 108.1 ms measured -> **~18.6 ms scaling loss**!) |

## 3. Root cause of the `8W -> 10W` cliff in `0.5.38`

Measured directly by `wt-census` on `29ce1ebc8` (928 Open blocks of `wikidata-x4.bz2`):
- Mean per-worker active `Plan` footprint: **`1,476.4 KiB` (`1.44 MiB`)** (`syms` 104.3 + `OutQ16` 345.3 + `FlatSlice` 138.2 + `edges` 444.0 + `tape` 289.6 + `other` 155.1 KiB).
- Plus one fresh output block `dst`: **`+878.9 KiB` (`0.86 MiB`)**.
- **Combined active footprint = `2.30 MiB/worker`.**
- On the i9-10900K's **20 MiB 16-way shared L3**:
  - **8 workers** get **`2.50 MiB/worker`** (fits above `2.30 MiB`!)
  - **10 workers** get **`2.00 MiB/worker`** (**overflows by ~307 KiB/worker** -> **+507.5 MB `DLmw`** from `8W -> 10W` alone, **+963.1 MB `DLmw`** vs uncontended L3!).
- `spell_inline_long_avx2` (`dst`) itself moves **836.2 MB** at *every* L3 size (`d = 0.0 MB`); **100% of the `+963.1 MB` cliff is `dst` evicting the worker's own reusable scratch!**
- On top of per-worker eviction, `Pool`'s `window = 40` holds up to **39 pending blocks** (`6.90 MB` live / **`34.33 MB` cap = 1.7× the entire 20 MiB L3!**) while **79.7% (`1,374 / 1,724`)** of blocks finish on a different worker than planned (`p2f_diff` `tape_live = 197.7 MB`, `tape_cap = 1,038.3 MB`).
