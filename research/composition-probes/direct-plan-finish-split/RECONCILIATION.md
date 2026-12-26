# Worker-Count Sweep & Stage-Scaling Reconciliation (`decode_parallel`, Wikidata x4)

All figures below come from archived i9-10900K (10C/20T, 256 KiB L2/core, 20 MiB shared L3, ~5.33 GHz 1T turbo / ~4.94 GHz 10T all-core turbo) runs in `bench/` and `origin/evidence`, plus our `29ce1ebc` (v0.5.38+) per-block telemetry (`results/wd-x4-blocks.csv`).

## 1. Historical Release Progression (`wikidata-x4.bz2`, 838,800,784 B, 10T/20T unrestricted)

Source: `bench/release-decode-parallel-x4/*/evidence.tar.gz` (`runs.jsonl`).

| Release | T=10 API (ms) | T=10 in-API core-ms | Busy cores | T=20 API (ms) | T=20 busy cores | RSS (MiB) | Key change |
|---|---:|---:|---:|---:|---:|---:|---|
| v0.5.31 | 170.77 | 1,635.8 | 9.58 | 170.70 | 9.60 | 905 | direct contiguous placement (`#3528`) |
| v0.5.32 | 160.62 | 1,538.8 | 9.58 | 160.48 | 9.56 | 905 | direct-page spell + settle (`#3577`) |
| v0.5.33 | 145.18 | 1,387.0 | 9.55 | 145.56 | 9.56 | 901 | deferred interval tour / Qbase (`#3612`) |
| v0.5.34 | 142.40 | 1,373.6 | 9.65 | 142.49 | 9.66 | 901 | V6b Narrow elimination (`#3781`) |
| v0.5.35 | 137.84 | 1,322.1 | 9.59 | 137.98 | 9.60 | 901 | S* worker kernel stack (`#3858`) |
| v0.5.36 | 137.38 | 1,322.5 | 9.63 | 139.58 | 9.62 | 901 | — |
| v0.5.37 | 135.69 | 1,307.5 | 9.64 | 135.50 | 9.63 | 901 | — |
| **v0.5.38** | **125.77** | **1,209.2** | **9.61** | **126.02** | **9.59** | **904** | **front-ranks (`#3940`)** |
| **Target (10 GB/s)** | **83.88** | **~806** | **9.61** | **83.88** | — | — | **gap: -41.89 ms (-33.3%)** |

**Slope across v0.5.31 → v0.5.38:** `-426.6 core-ms` produced `-45.00 ms` API wall (**9.48 busy cores**). Occupancy stayed pinned at **9.55–9.65**, leaving a roughly constant **~4.85 ms** serial/idle residual (`125.77 - 1209.2/10`). At 83.88 ms, that fixed residual rises from **3.9%** to **5.8%** of the call.

**Why T=12/16/20 equal T=10 on `x4` and `x1`:** `src/placed/contiguous.rs:24` hard-caps `MAX_WORKERS = 10`, leaving all 10 SMT siblings idle on the 10C/20T i9-10900K. Prior 20T pooled run (`#3296`) regressed badly (`192.89 ms` vs `131.79 ms`, RSS `1.709×`) because it ran **19 full `OpenCells` decoders** simultaneously.

## 2. Worker-Count Sweep Reconciliation (`v0.5.38` x1, `v0.5.31` x4, `pool-concurrency-sweep`)

### 2a. Public `decode_parallel` on `wikidata.bz2` (x1, v0.5.38, `origin/evidence 561f8823`)

| T | Affinity | Route (from `observed_threads`) | API (ms) | in-API core-ms | Busy cores | RSS (MiB) |
|---:|---|---|---:|---:|---:|---:|
| 1 | `1` | `mibz2-0` + `mibz2-scan` (stream, 1W) | 394.48 | 394.9 | 1.00 | 243.1 |
| 2 | `0,1` | `mibz2-0..1` + `mibz2-scan` (stream, 2W) | 151.77 | 287.1 | 1.89 | 236.7 |
| 4 | `0..3` | `mibz2-0..2` + `mibz2-scan` (stream, 3W) | 87.44 | 305.8 | 3.50 | 238.6 |
| 8 | `0..7` | `mibz2-0..5` + `mibz2-scan` (stream, 6W) | 52.16 | 320.3 | 6.14 | 243.8 |
| 10 | `0..9` | `mibz2-0..5` + `mibz2-scan` (stream, 6W, retuned `#4052`) | 47.80 | 328.3 | 6.87 | 243.2 |
| 12 | `all` | direct contiguous (10 unnamed workers) | 36.93 | 324.7 | 8.79 | 260.9 |
| 16 | `all` | direct contiguous (10 unnamed workers) | 36.78 | 323.0 | 8.78 | 260.9 |
| 20 | `all` | direct contiguous (10 unnamed workers) | 36.68 | 322.8 | 8.80 | 260.8 |

Note on `T=1`: `StreamDecoder::new(1, ...)` takes a slower single-thread route (`394.9 core-ms`) than `T=2` (`287.1 core-ms` total). Comparing `T=2 → T=10 (pin)` on the **stream** route: total CPU inflates **`+41.2 core-ms (+14.4%)`**, partly from the turbo drop (~5%) and partly from cache/contention. Switching from **pinned 10T (stream)** to **unrestricted 10T–12T (direct)** removes the single-threaded scanner ceiling and raises busy cores from `6.87 → 8.79` (`47.80 → 36.93 ms`).

### 2b. `v0.5.31` `x4` (`bench/release-decode-parallel-x4/20261216T154338Z`)

| T | Affinity | Route | API (ms) | in-API core-ms | Busy cores | RSS (MiB) |
|---:|---|---|---:|---:|---:|---:|
| 4 | `0..3` | stream (3W + scan) | 367.59 | 1,349.8 | 3.67 | 879 |
| 10 | `0..9` | stream (7W + scan) | 212.60 | 1,548.0 | 7.28 | 885 |
| 20 | `all` | direct (10W) | 170.13 | 1,634.9 | 9.61 | 905 |

### 2c. Whole-block pool concurrency sweep (i9-10900K, `pool-concurrency-sweep/findings.tsv`)

| Arm | Workers | Active decoders | Waiting (MB) | Decode core-ms | DRAM (GB) |
|---|---:|---:|---:|---:|---:|
| PK4M10 | 4 | 3.05 | 0.17 | 554.0 | 0.800 |
| PK5M10 | 5 | 3.78 | 0.21 | 559.8 | 0.967 |
| PK6M10 | 6 | 4.44 | 0.35 | 569.3 | 1.214 |
| PK7M10 | 7 | 4.90 | 0.64 | 584.0 | 1.532 |
| PK8M10 | 8 | 5.32 | 0.96 | 608.9 | 1.846 |
| **PK9M05** | **9** | **4.93** | **1.36** | **680.0** | **2.047** |
| **PK9M10** | **9** | **5.56** | **1.42** | **673.1** | **2.163** |
| PCa0nL | 9 | 7.10 | 2.37 | 732.0 | 2.685 |

**Key cliff:** At matched active concurrency (`~4.9`), moving from **7 workers (`PK7M10`) to 9 workers (`PK9M05`)** jumps **`+96.0 core-ms`** and **`+0.515 GB` DRAM**! Going from 8 → 9 workers (`PK8M10 → PK9M10`) adds **`+64.2 core-ms`** and **`+0.317 GB` DRAM**.

## 3. What Scales, What Grows With Concurrency, and What Serializes

From `stage-counters-i9/readback/report-smt.md` (`v0.5.33`, `default` build, Wikidata x4 = 838.8 MB, `perf_event_open` per-thread groups):

| Stage | 1t cycM (BE%) | 10t_stream cycM (BE%) | 10t_direct cycM (BE%) | Δ cyc (10d vs 1t) | Δ insns (10d vs 1t) | Category |
|---|---:|---:|---:|---:|---:|---|
| Effective clock | 5.326 GHz | 4.942 GHz | 4.943 GHz | **-7.2% clock** | — | **Grows with concurrency** (all-core turbo tax ≈ +7.8% wall at constant cycles) |
| `huffman_scan` | 672.2 (32.2%) | 707.9 (36.0%) | 697.9 (34.5%) | +3.8% | +0.0% | **Scales cleanly** |
| `mtf_rle2` | 581.6 (5.1%) | 605.8 (7.2%) | 639.6 (11.1%) | +10.0% | +0.9% | **Modest concurrency growth** (BE% 5.1→11.1%) |
| `pass1` | 637.0 (15.3%) | 607.9 (12.0%) | 677.7 (19.9%) | +6.4% | +1.8% | **Moderate concurrency growth** (BE% 12.0→19.9% vs stream) |
| `induction` | 898.9 (12.0%) | 926.9 (14.2%) | 1,042.1 (18.9%) | **+15.9%** | +7.2% | **Grows with concurrency** (BE% 12.0→18.9%, +7.2% tour insns) |
| `wiring` | 220.9 (12.7%) | 235.7 (18.3%) | **399.4 (48.2%)** | **+80.8%** | +11.5% | **Severe concurrency explosion** (IPC 1.65→1.02, BE% 12.7→48.2%) |
| `chase_or_walk` | 759.2 (55.1%) | 724.0 (56.2%) | **831.6 (60.2%)** | **+9.5%** (+14.9% vs stream) | +2.0% | **Grows with concurrency** (L3 contention, IPC 1.21→1.12) |
| `spelling+rle1+crc` | 2,032.2 | 1,138.7 (`spell_settle`) | **2,499.1** (40.5% BE%) | **+119% vs stream** | — | **Severe concurrency / fresh-output loss** (IPC 1.06, cold write-allocate RFO + faults + CRC) |
| `magic_scan` | 0 | 0 | 117.0 (10.9%) | +117.0 M cyc | +322 M | **Direct-only parallel prefix** (~2.4 ms wall + double thread spawn/join) |
| Serial / idle tail | — | scanner-bound (`6.87`–`7.28c`) | ~4.85 ms | — | — | **Serializes / bounded**: `cost-planner` proves FIFO tail is 0.65–0.82 ms (global LPT ceiling +0.39%); `epoch-edge-scratch-ownership` bounds reordering to 0.5–1.8%; `local-finish-schedule` bounds `drop` to 0.56–1.28 ms |

**Root mechanism (`pool-contention-combined`):** Resident L3 pressure (`+cap6`) and streaming write-allocate output (`+write`) interact **super-additively**: `+cap6+write` adds **`+66.9 [+62.9, +71.0] core-ms`** of DRAM stall on top of `+cap6` alone (nearly **2×** standalone `+write`'s `+34.0 core-ms`). In `10t_direct`, **10 `OpenCells` workers** collide directly with **838.8 MB of concurrent cold streaming output stores** in the 20 MiB L3!

## 4. `29ce1ebc` (v0.5.38+) Exact Per-Block Telemetry (`wikidata-x4.bz2`)

Measured locally with `split_driver blocks` (4 copies stripped by min-of-4-copies to eliminate CFS preemption spikes from shared VM load):

- Blocks: **1,724** total (**932** Open `Program` = 99.996% of bytes; **792** tiny/fallback = 35,568 B = 0.004%).
- Output: **838,800,784 B** (800.0 MiB); `budget_cap`: **962,315,200 B** (917.7 MiB, **+123.5 MiB / +14.7% virtual overestimate**).
- Pending memory per Open block: `prog_heap` mean **64.9 KiB** (total **59.09 MiB**), `tape` mean **277.8 KiB** (total **252.90 MiB**), total **342.8 KiB/block** (**311.99 MiB** for all 1,724 blocks, **0.372 B/B** of output).
- Clean min-of-4-copies x4 CPU: `plan` **1,520.9 ms** (**81.3%**, CV 0.562), `finish_warm` **328.3 ms** (CV 0.178), `finish_fresh` **350.7 ms** (**18.7%**).
- Cross-worker `Plan → Finish` handoff in shipped `base` at 4 workers: **1,063 / 1,724 (61.66%)**, `peak_pending = 15`.
- Note on i9-10900K `Plan:Finish` split: on v0.5.33 `stage-counters-i9`, fresh-output `Finish` took **505 core-ms** vs **888 core-ms** `Plan` (64:36). After v0.5.38 (`#3940` front-ranks cut ~100 core-ms from `Plan`), the i9 ratio is **~58:42 to ~66:34** — dramatically more Finish-heavy than this VM's single-thread warm/1-block-fresh ratio (81:19).
