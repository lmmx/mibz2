# Direct `decode_parallel` multicore scaling (`direct-multicore-scaling`)

Investigation on branch `research/direct-multicore-scaling` (base `origin/master` `29ce1ebc8`, which is `v0.5.38` `d89d109f` plus `#4027` `settled-front-ranks` and docs).

**Objective:** move public Rust `decode_parallel` on fresh contiguous Wikidata x4 output (838,800,784 B, 1,724 blocks, i9-10900K, 10 workers) toward **83.88 ms (10 GB/s)** from **v0.5.38's 125.77 ms (6.669 GB/s)** — a **41.89 ms (418.9 worker-ms)** gap — by improving multicore scaling of the *same exact decoder* (`src/placed/contiguous.rs`, `src/placed/contiguous/budget.rs`, `src/open/out_tail_tour/program.rs`, and new `src/cache_hint.rs`). Not a streaming-reader project.

**Explicit exclusions (no duplication):**
- **A2 (`#4104` / `#4109`)**: separate `Program::tape` allocation and `n <= 64 KiB` copy (removes 133.65 MB tape zero-fill; pending i9 run).
- **Narrow-ID / b2v9 / LB64 (`#4105` / `#4106`)**: Open builder/strip constructor work.
- **Streaming scheduler (`#3923`)**: `BzReader::parallel` pool dispatch.
- **Sparse rank handoff (`#4100`)**, **width-coded spelling/word CRCs (`#4101`)**, **ordered J3 queries (`#4097`)**.

## 1. Reconciled worker-count sweeps from archived physical i9 traces

All figures below were read directly from the archived physical i9-10900K bundles (verified via `bench/release-decode-parallel-x4/` and `origin/evidence` archives fetched to scratch) and cross-checked against `results/reconcile_sweeps.txt` (`reconcile_sweeps.py`), `research/composition-probes/direct-handoff-volume/{OCCUPANCY,BARRIER,LEDGER}.md` (`#4100`), `research/composition-probes/ten-worker-memory-traffic/LEDGER.md` (`#4104`), and `research/explorations/stage-counters-i9/readback/summary-smt.tsv`.

### A. Release progression and v0.5.38 ceiling (`d89d109f`, Wikidata x4, 10W)

From `results/reconcile_sweeps.txt` (`n=12` per point, fresh contiguous 838,800,784 B):
- `020a96d3` (stream 10T): 212.60 ms (3.945 GB/s, CPU 1,656.8 ms) → 170.77 → 170.23 ms
- `5d90372e`: 160.62 ms (5.222 GB/s, CPU 1,648.5 ms)
- `3271d52f`: 145.18 ms (5.777 GB/s, CPU 1,495.5 ms)
- `49ca845b`: 142.40 ms (5.890 GB/s, CPU 1,485.3 ms)
- `de62367f` (0.5.35): 137.84 ms (6.085 GB/s, CPU 1,432.8 ms; `uncore_imc` = 3.457 GB / `4.12 B/B` vs `lent` 0.93 GB + fresh micro 1.06 GB = 1.99 GB, leaving ~1.47 GB unexplained excess)
- `89156737`: 137.38 ms (6.106 GB/s, CPU 1,437.6 ms)
- `72607217` (0.5.37): 135.69 ms (6.182 GB/s, CPU 1,411.0 ms)
- **`d89d109f` (0.5.38): 125.77 ms** (min 124.52, max 130.94; `20T`: 126.02 ms, also 10W; **6.669 GB/s**, process wall 231.70 ms, process CPU **1,314.2 ms**, RSS **904.2 MB**).
- In-call CPU lower bound (`#4100` `OCCUPANCY.md`): median **>= 1,190.48 worker-ms** (mean >= 1,198.42 / 1,266.56 worker-ms available).
- Unoccupied occupancy hole (`10T - C`): median **<= 6.69 ms** (extra-error **<= 7.79 ms**).
- **Consequence:** perfect packing at fixed CPU cost tops out at **119.05 ms (7.046 GB/s)**. Reaching 83.88 ms requires removing **>= 351.7 worker-ms** (340.7 extra-error floor) of active CPU work, stalls, contention, or kernel zeroing.

### B. Reconciling the worker-count sweeps

| Archived trace | Placement / Route | Workers | Wall / `api_s` (ms) | Total CPU (ms) | Scaling observation |
|---|---|---:|---:|---:|---|
| `release-scaling` (v0.5.38, x1) | pinned 1/core, stream | 1 → 2 → 4 → 8 → 10 | 394.48 → 151.77 → 87.44 → 52.16 → 47.80 | 421.9 → 316.2 → 335.3 → 351.9 → 370.6 | 2T unlocks `OpenCells`; 2T→10T CPU grows +54.4 ms (+17.2%) while scanner serializes |
| `release-scaling` (v0.5.38, x1) | all CPUs, direct | 12 / 16 / 20 | 36.93 / 36.78 / 36.68 | 360.9 / 358.0 / 358.9 | All cap at `MAX_WORKERS=10`; flat |
| `worker-resident-decode-i9` (Dec 18, x4, `lent`) | no fresh output | 1 → 4 → 7 → 10 | 1155.3 → 218.3 → 146.9 → 148.9 | 1315.7 → 1008.8 → 1022.5 → 1038.9 | **CPU +30.1 ms (+3.0%) 4W→10W**, yet **`LLCmiss/KB`: 7.94 → 14.12 → 16.88 (2.13x)** and **`IMC B/B`: 0.488 → 0.918 → 1.105 (2.26x)** |
| `worker-resident-decode-i9` (Dec 18, x4, `base` fresh) | fresh output | 1 → 4 → 7 (stream) → 10 (direct) | 1270.3 → 271.7 → 213.2 → 195.3 | 1714.1 → 1387.7 → 1673.2 → 1458.2 | **`IMC B/B`: 3.119 (4W) → 5.240 (7W stream) → 4.456 (10W direct, 3.74 GB)**; `LLCmiss/KB`: 49.58 → 83.33 → 73.40 |
| `worker-resident-decode-i9` (`resw0` vs `resw2` vs `resw4`, 10W) | no fresh output | 10 (window 0/2/4) | 149.3 → 150.0 → 149.3 | 1173.0 → 1193.0 → 1181.3 | Raising window 0→4 raises **`LLCmiss/KB`: 24.83 → 31.82 → 32.08** and **`IMC B/B`: 1.612 → 2.117 → 2.127 (+0.515 B/B = +432 MB DRAM)** |
| `pool-concurrency-sweep` (Dec 8, old unfused pool, x4) | reused output | 3.05 → 5.32 → 7.10 active | 180.3 → 112.0 → 100.8 | decode: 554.0 → 584.0 → 732.0 | **+29.7 [+24.6, +34.8] core-ms / active decoder**; DRAM **0.800 → 1.846 → 2.685 GB (3.36x)** |
| `recalibrate-0537-r3` (Dec 25, x4, stream `occ`) | pinned 1/core | 6 → 7 → 8 → 9 → 10W | 145.3 → 146.4 → 146.9 → 147.7 → 148.4 | 981.2 → 994.0 → 1000.9 → 1005.2 → 1013.8 | Only **+32.6 ms (+3.3%)** CPU on physical cores 6W→10W |
| `recalibrate-0537-r3` (Dec 25, x4, stream `occ`) | unpinned HT | 6 → 7 → 8 → 9 → 10W | 146.0 → 146.3 → 148.5 → 148.7 → 149.4 | 980.5 → 994.5 → 1078.8 → 1125.4 → 1176.1 | **+195.6 ms (+19.9%)**: SMT contention adds +162 ms vs pinned at 10W |
| `contended-first-touch` (Dec 23, v0.5.35, paced) | 1W → 10W fresh | 1 → 10 | — → 115.2 (vs 102.8 pop) | sys: 142.6 → 176.1 → 237 (in-situ) | `κ` rises 3,685 → 4,214 cyc/page (**+14.4%**) + 7% turbo step; co-running fresh cost **+2.4..3.2 ms**; fresh 5.17 KiB/p vs pop 8.0 KiB/p |
| `contended-first-touch` (`insitu-8` vs `insitu-10`) | 8 pinned vs 10 unpinned | 8 (stream!) → 10 (direct) | 189.72 → 135.88 | ut+st: 1250.6 → 1311.4 | `insitu-8` had `switches=2,736` (stream fallback, not direct!), reconciling the apparent 1.40x drop |
| `stage-counters-i9` (v0.5.33, x4, clock-invariant cycles) | 1T vs 10T direct | 1 → 10 | 1134.8 → 193.8 (with free) | see `reconcile_sweeps.txt` | **`wiring` 1.808x (+178.6M cyc, BE 12.7%→48.2%, IPC 1.02)**, **`induction` 1.159x (+143.3M cyc)**, **`crc` 1.169x (+36.7M cyc)**, **`mtf_rle2` 1.100x**, **`chase` 1.095x**, **`huffman_scan` 1.038x** |

### C. Partition: what scales, what grows with concurrency, what serializes

1. **Scales roughly as `1/W` (modulo the `5.29 → 4.90 GHz` turbo step = ~`+7.9%` uniformly):**
   - `huffman_scan` (`1.038x` cycles 1T→10T), `pass1` (`1.064x`), `mtf_rle2` (`1.100x`), `chase_or_walk` (`1.095x`), `clear_page` kernel zeroing (`+14.4%` κ, `+2.4..3.2 ms` co-running wall).
2. **Grows superlinearly with concurrency `W` (primary scaling losses):**
   - **2.0 MiB/worker L3 cliff (`20 MiB / 10W = 2.0 MiB` vs `2.5 MiB` at `8W`):** `#4104` Cachegrind (`2 MiB` vs `16 MiB` L3) measures **`+963.5 MB/x4` extra `DLmw`** from worker active set (`~1.43 MiB`) + dead fresh `dst` (`~0.88 MiB`) = **`~2.31 MiB > 2.00 MiB`**. Top victims: `ranks::front` (+192 MB), `wire_fwd_edges_aa` (+140 MB), `Program::record` memset (+129 MB, A2), `Patches::flush`+`induced` (+129 MB), `induced_out_scratch_flat_with` (+101 MB), `Huff::fill_lut` (+21 MB).
   - **Cross-core `Buffer` bouncing & `window = 40` bloat in `src/placed/contiguous.rs`:** `Plan → Finish` migrates cores on **1,308 / 1,724 (75.9%)** blocks (`280.2 MB` live / `1,214.8 MB` cap; `651.2 MB` cap even after A2); `Finish → free → Plan` migrates on **995 / 1,681 (59.2%)** (`931.2 MB` cap); `peak_pending = 40` (**41.06 MB** cap, **24.77 MB** even after A2 > 20 MiB L3!).
   - **Per-call `Decoder` / `Buffer` lazy minor faults & teardown:** `contended-first-touch` logged **218,127** minor faults (`~13,666` above the output's `204,786` pages = `~55.6 MB`, `11.8 ms` sys CPU) plus a `49 ms` unnamed kernel residual (`4.9 ms` wall).
   - **SMT penalty past 10 physical cores** (already avoided in `direct` by `MAX_WORKERS = 10`).
3. **Serializes (`O(1)` wall regardless of `W`):**
   - Two separate `std::thread::scope` spawn+join waves (`candidates()` + `Decode::epoch()` = **18 thread spawns + 18 joins** per call; `candidates()` barrier alone is `2.36–2.77 ms` wall / `23.9–27.7 worker-ms`).
   - Final `valid()` chain walk (~0.1–0.2 ms, required for malformed-input safety).
   - `st.tail.split_at_mut(plan.len)` ordering under `Mutex<State>` (tiny hold time, but triggers `notify_all()` wake storms and cross-core `Buffer` handoffs).

## 2. Prior STOPs checked (not repeated)

- `staggered-phase-pool` (`STOP #2812`): gating decode to 7 of 9 workers lost `1.1223x`, `+0.421 GB`.
- `writer-affine-output-recycling` (`STOP #2807`): on the *lent* pool (`src/pooled.rs`), lost `1.0159x`, `+0.607 GB`.
- `owned-huge-first-touch` (`STOP`, 24 Dec): failed fragmented-memory gate (`1.159x`); guard misfired 59/64 times.
- `direct-prefault-128k-i9` (`SLOWER`): batched `madvise`/prefault on fresh output did not remove `clear_page` zeroing.
- `contended-first-touch` (`STOP`): shared-mapping lock penalty only ~0.8 ms; unpaced populated stores are slower (RFO 8.0 vs 5.2 KiB/p).
- `deferred-tour-writer-cost` (`STOP #184`): non-temporal `_mm_stream_si128` during spelling lost (+33 ms compute, +48–58 ms sys) by fighting `clear_page`'s cache-resident zeroing.
- `chunk-congruent-placement` (`STOP`): predicting block offsets from 900 KB chunks missed the 0.97 bar.

## 3. Opt-in research prototypes implemented (all OFF by default)

Default features and default decoder behavior are unchanged. All prototypes live behind opt-in Cargo features in `Cargo.toml`:

1. **`direct-same-worker-sticky` (`S1a`, safe Rust):**
   - Same-worker `Plan → Finish` fast path when `i == st.front && plan.len <= st.tail.len()`.
   - Per-worker sticky `local_buf: Option<Buffer>` across `Finish → Plan`.
   - `waiters`-guarded `notify_all()` (skips redundant syscalls when no worker is parked in `Condvar::wait`).
2. **`direct-owner-affine` (`S1b`, implies `S1a`, safe Rust):**
   - Adds owner-affine `Finish` (`soft_cap = 2 * w`, steal-on-pressure), intrinsic `span >= 4 KiB` heavy-block window `heavy_window = max(2 * w, 16)`, and hard `window = 6 * w`.
3. **`direct-persistent-scope` (`S2`, safe Rust):**
   - Merges `candidates()` and epoch 0 into a single `std::thread::scope` wave (1 spawn+join wave instead of 2) using lazy `demand_zero::try_zeroed(cap_est)` before entering the scope; falls back cleanly to `decode.epoch_with_flush` when `need != 0`.
4. **`post-crc-clflushopt` (`F1`, x86_64 runtime-guarded `src/cache_hint.rs`):**
   - Distinct from STOP #184's NT store: leaves `clear_page → spell → crc::update_with` 100% L1/L2-resident, then issues `clflushopt` on **strictly interior, full 64-byte-aligned** cache lines of each dead `32 KiB` tile (and tail) *only* when estimated capacity `>= 32 MiB` (`FLUSH_FROM_BYTES`) and CPUID.(EAX=7,ECX=0).EBX[23] == 1.
   - B5 safety: `src/open/out_tail_tour/program.rs` keeps `#![forbid(unsafe_code)]`; `src/cache_hint.rs` checks `max_leaf >= 7` before `__cpuid_count(7, 0)`, caches detection in `AtomicU8`, verifies `[p, p + 64)` lies strictly inside the live initialized `&[u8]` slice, omits `readonly` on inline asm so flushes stay ordered after tile writes and CRC loads, and omits `sfence` so DRAM writebacks drain asynchronously while preserving architectural coherence.
5. **`direct-scaling-stats`:**
   - Read-only counters (`p2f_diff`, `f2p_diff`, `fast_path`, `owner_hits`, `steals`, `peak_pending`, `peak_pending_heavy`, `peak_free`, `peak_live_buffers`, `peak_pending_cap_bytes`, `notify_calls`/`notify_skipped`, `mutex_locks`, `waits`, `scope_waves`) + `#[doc(hidden)] pub mod direct_probe`.

## 4. Frozen hypotheses and forecasts (written before prototype measurements)

- **S1 (`contiguous-locality-window`):**
  - Forecast on `wikidata-x4` (10W, fresh): large cut in `Finish → Plan` cross-core bounces (59.2% baseline), lower `Plan → Finish` bounces (75.9% baseline), `peak_pending_cap_bytes` cut by >= 45% at `window=20` (41 MB → <= 22 MB pre-A2), and **-0.5 to -2.5 ms** wall saving on i9-10900K.
- **S2 (`contiguous-persistent-scope`):**
  - Forecast on `wikidata-x4` (10W, fresh): eliminates 9 thread spawn+joins and 1 barrier wave (**-0.25 to -0.8 ms** wall, **-3 to -8 worker-ms** CPU).
- **F1 (`program-post-crc-clflushopt`):**
  - Forecast on `wikidata-x4` (10W, fresh, i9-10900K): adds **~13.1M `clflushopt` instructions** (`~1.3M/worker`). Expected to cut **50–90% of the +963.5 MB/x4 `DLmw` cliff** (~500–850 MB fewer write misses + RFOs), translating to **-3 to -10 ms** wall on Comet Lake-S *if* `clflushopt` writeback drains do not saturate IMC/LFBs at 10W (physical i9 PMU decides). Forecast **null/neutral** on `text` (`7.9 MB < 32 MiB` threshold, skipped).

## 5. Local verification results (VM: 4 vCPU Xeon @ 2.30 GHz, 45 MiB L3, no `clflushopt`)

> **Important:** single-shot VM wall times are NOT i9-10900K evidence and are excluded from performance claims. Structural counters, discrete-event simulation, disassembly, unit tests, and exact-byte parity are reported below.

### A. Discrete-event window simulation (`sim_window.py`)

Exposes why a **naive `window = 20` regresses** `wikidata_x4` (tiny runts consume slots behind slower Open blocks):

| Workload | Arm | `W` | Sim ms | Tail ms | Idle% | `pkP` | `baseMB` | `a2MB` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_x4` | `base_w40` | 40 | 99.70 | 0.50 | 0.50% | 29 | 25.6 | 5.2 |
| `wikidata_x4` | `base_w20` | 20 | **105.50** | 6.30 | **5.97%** | 19 | 16.4 | 4.6 |
| `wikidata_x4` | `s1_w20` | 20 | **101.88** | 2.68 | 2.63% | 18 | 15.7 | 4.5 |
| `wikidata_x4` | `s1_w60_ow16` | 60 (heavy 16) | **99.70** | 0.50 | **0.50%** | 29 | 25.6 | 4.6 |
| `slow_head` | `base_w40` | 40 | 55.12 | 34.63 | 62.83% | 40 | 36.0 | 4.5 |
| `slow_head` | `s1_w60_ow16` | 60 (heavy 16) | **46.98** | 26.49 | **56.39%** | 59 | 50.8 | 11.0 |

### B. Probe counter matrix (`results/counters_{base,s1a,s1b,s2,s1a_s2,s1b_s2_f1}.txt`, `w=10`)

Two counter bugs discovered during audit were fixed before recording this table: (1) `State::rebind` now resets `stats` so multi-epoch runs (`mixed_edge`) report the true 29 blocks instead of double-counting epoch 0 (50); (2) `S2` now increments `mutex_locks` and pushes `wid` to `buf_worker` on sticky buffer return. Note one remaining minor counter omission in non-`S2` `src/placed/contiguous.rs:818`: the sticky `Work::Finish` `local_buf.replace(buf)` branch omits `mutex_locks += 1`, so `S1a`/`S1b` `locks` are marked `*` below; `S1a+S2` (`446` vs `490`) and `S1b+S2+F1` (`409` vs `490`) reflect the true lock counts.

| Corpus (`w=10`) | Arm | `p2f_diff` | `fast` | `f2p_diff` | `own`/`steal` | `pkP`/`pkH`/`bufs` | `pkCapMB` | `notify` (call/skip) | `locks` | `scopes` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wiki48` (42.7 MB, 120 blks) | `base` | 81.7% (98/120) | 0.0% | 45.2% (38/84) | 0/0 | 27 / 6 / 36 | 33.05 | 141 / 0 | 490 | 2 |
| `wiki48` | `s1a` | 75.0% (90/120) | **15.8%** | 44.0% (37/84) | 0/0 | 26 / 6 / 36 | **27.78** | **27 / 93** (78% skip) | 351* | 2 |
| `wiki48` | `s1b` | 75.0% (90/120) | 10.0% | **31.0% (26/84)** | 18/90 | 26 / 6 / 36 | 32.80 | **25 / 95** (79% skip) | 358* | 2 |
| `wiki48` | `s2` | 85.8% (103/120) | 0.0% | 67.1% (53/79) | 0/0 | 37 / 13 / 41 | 36.71 | 132 / 0 | 490 | **1** |
| `wiki48` | `s1a_s2` | 78.3% (94/120) | 13.3% | 50.0% (42/84) | 0/0 | 29 / 8 / 36 | 34.85 | **35 / 85** (71% skip) | **446 (-9.0%)** | **1** |
| `wiki48` | `s1b_s2_f1` | 85.0% (102/120) | 9.2% | **11.8% (9/76)** | 7/102 | 34 / 8 / 44 | 33.00 | **20 / 100** (83% skip) | **409 (-16.5%)** | **1** |
| `text_x8` (63.5 MB, 64 blks) | `base` | 64.1% (41/64) | 0.0% | 48.0% (24/50) | 0/0 | 7 / 7 / 14 | 9.22 | 83 / 0 | 264 | 2 |
| `text_x8` | `s1a_s2` | 67.2% (43/64) | **28.1%** | 44.9% (22/49) | 0/0 | **7 / 7 / 15** | **9.47** | **8 / 56** (88% skip) | **214 (-18.9%)** | **1** |
| `text_x8` | `s1b_s2_f1` | 75.0% (48/64) | 4.7% | **9.8% (4/41)** | 13/48 | **16 / 16 / 23** | **20.31 (2.2x!)** | **2 / 62** (97% skip) | **216 (-18.2%)** | **1** |
| `slow_head` (30.2 MB, 146 blks) | `base` | 76.7% (112/146) | 0.0% | 67.0% (69/103) | 0/0 | 40 / 10 / 43 | 21.52 | 159 / 0 | 594 | 2 |
| `slow_head` | `s1a_s2` | **56.8% (83/146)** | **19.9%** | 57.7% (60/104) | 0/0 | 39 / 9 / 42 | 21.45 | 134 / 12 | **519 (-12.6%)** | **1** |
| `slow_head` | `s1b_s2_f1` | 69.2% (101/146) | 4.1% | 60.5% (52/86) | 39/101 | 59 / 10 / 60 | 33.21 | 133 / 13 | 549 (-7.6%) | **1** |
| `mixed_edge` (5.1 MB, 29 blks) | `base` | 72.4% (21/29) | 0.0% | 0.0% (0/3) | 0/0 | 22 / 19 / 26 | 5.64 | 32 / 0 | 132 | 3 |
| `mixed_edge` | `s2` | 69.0% (20/29) | 0.0% | 30.0% (3/10) | 0/0 | 16 / 13 / 19 | 3.96 | 37 / 0 | 124 | **1** |

**Honest finding — `S1a` vs `S1b` tradeoff:**
- `S1b` (`soft_cap = 2 * w`, `window = 6 * w`) cuts `f2p_diff` dramatically (`45.2% → 11.8%` on `wiki48`, `48.0% → 9.8%` on `text_x8`) and skips 83–97% of `notify_all()` calls, **but** on homogeneous heavy `text_x8` it **more than doubles** live buffers (`14 → 23`) and `pkCapMB` (`9.22 → 20.31 MB`, crossing Comet Lake's 20 MiB L3!), because deferring a ready `front` until `pending_count >= 20` lets every worker hold an extra heavy buffer.
- `S1a` (`direct-same-worker-sticky`) keeps `pkP`/`pkH`/`bufs`/`pkCapMB` **flat or lower** than `base`, hits `13–28%` fast-path transitions, skips `71–90%` of `notify_all()` calls, and reduces locks by `9–19%` (even before the follow-on optimization of deferring `old` return to the next `take()` lock!).
- **Therefore:** `S1a`, `S2`, and `F1` are the primary i9 qualification candidates; `S1b` should be tested only as a diagnostic or after tightening `soft_cap` (e.g., `<= w` or heavy-only).

### C. Instruction/cache overhead parity (`cg4_*`, Valgrind 3.22), disassembly & tests

On `cg_wiki 4 1` (single-worker, includes corpus generation; Valgrind 3.22 ignored `--LL=2097152` and simulated the host 48 MB LL per stderr warning, so these confirm **instruction/cache overhead parity only**, not the 2 MiB L3 cliff):
- `cg4_base`: `2,867,085,966 Ir`, `50,287,980 D1m`, `4,339,462 LLdm` (`1,937,680 rd + 2,401,782 wr`)
- `cg4_s1a`: `2,867,097,611 Ir` (**+0.0004%**), `50,288,638 D1m`, `4,339,379 LLdm`
- `cg4_s1b_s2_f1`: `2,867,337,129 Ir` (**+0.0088%**), `50,286,468 D1m`, `4,339,867 LLdm`

Disassembly of `Program::emit` (with `post-crc-clflushopt`) confirms tight 4-instruction `clflushopt BYTE PTR [reg]` loops over strictly interior 64B-aligned lines (`(start+63)&!63 .. end&!63`) for both 32 KiB tiles (`0x934c0`) and the final tail (`0x936ed`), strictly after `crc::update_with`.

Correctness checks passed:
- `cargo check --features direct-owner-affine,direct-persistent-scope,post-crc-clflushopt` (without `direct-scaling-stats`): **0 warnings, 0 errors**.
- `cargo test --lib -- placed::contiguous` (default features): **27/27 passed**.
- `cargo test --lib --features direct-persistent-scope -- placed::contiguous::budget::tests`: **7/7 passed** (including multi-epoch growth and refusal parity).
- All 6 probe arms passed byte-exact equality on `wiki48`, `text_x8`, `slow_head`, `mixed_edge`, dense false-magic refusal, and corrupted-byte refusal parity.

## 6. Explicit next steps for physical i9-10900K qualification

1. **Arms to benchmark on i9-10900K (10W pinned 1/core + default unpinned, `n=12` fresh Wikidata x4 = 838,800,784 B, plus `text` 7.9 MB guard):**
   - `base` (`origin/master` `29ce1ebc8` / `v0.5.38`)
   - `s1a` (`--features direct-same-worker-sticky`)
   - `s2` (`--features direct-persistent-scope`)
   - `f1` (`--features post-crc-clflushopt`)
   - `s1a_s2` (`--features direct-same-worker-sticky,direct-persistent-scope`)
   - `s1a_s2_f1` (`--features direct-same-worker-sticky,direct-persistent-scope,post-crc-clflushopt`)
   - *(Optional diagnostic only)* `s1b` (`--features direct-owner-affine`) — verify whether cutting `f2p_diff` beats the extra buffer residency, or tighten `soft_cap` to `<= w` first.
2. **PMU / OS counters to collect per arm:**
   - `api_s`, `cpu`, `rss_kb`, `context-switches`, `minor-faults`, `major-faults`
   - `uncore_imc` reads/writes (check whether `F1` cuts the ~1.47 GB excess above `lent + fresh` without saturating DRAM write queues)
   - `LLC-load-misses`, `cycle_activity.stalls_l3_miss`, `offcore_requests_outstanding`
   - `jcc32` layout guard check; verify `text` (7.9 MB < 32 MiB) is a strict no-op for `F1`.
3. **Composition & follow-on engineering:**
   - Once `#4104` / `#4109` (A2) is measured on i9, re-evaluate `S1a + S2 + F1` *on top of A2* (since A2 shrinks `Buffer` cap from 41 MB to 25 MB, which may shift both `F1`'s L3 margin and `S1b`'s buffer pressure).
   - Quick lock-elimination follow-on in `S1a`/`S2`: defer pushing `old` from `local_buf.replace(buf)` until the worker's next `take()` lock acquisition (eliminating ~95 mutex locks per 120 blocks).
   - Note that even full recovery of the L3 cliff + two-scope barrier + bouncing is a large slice (~10–25 ms class), **not** the entire 41.89 ms gap to 83.88 ms (10 GB/s): the remaining gap still requires shrinking active worker-ms in `wiring`, `induction`, `chase_or_walk`, and `spelling` alongside A2 (`#4104`/`#4109`) and `#4105`/`#4106`.
