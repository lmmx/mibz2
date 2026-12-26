# Multicore scaling of public Rust `decode_parallel` on i9-10900K (baseline `v0.5.38`, `29ce1ebc`)

Research branch: `research/decode-parallel-multicore-scaling`.
Objective: **838,800,784 fresh contiguous Wikidata ×4 bytes in 83.88 ms (10.00 GB/s)** on Intel Core i9-10900K (10C/20T, 256 KiB private L2, 20 MiB shared L3, dual-channel DDR4 ~33 GB/s R / ~16.1 GB/s cached W / ~37.6 GB/s NT W), vs **`v0.5.38` = 125.77 ms (6.67 GB/s)**. Gap: **−41.89 ms (−33.3%)**.

No production merges, no i9 dispatch, no heavy CI, no release changes. Fresh-output semantics (`decode_parallel(&[u8], usize) -> Result<Vec<u8>, Error>`) and all malformed-input/safety guards preserved.

## 1. Reconciliation of archived physical i9 worker-count sweeps

All figures below are read directly from archived raw rows on `origin/evidence` or committed release receipts (never guessed or cross-API spliced).

### 1.1 Released `decode_parallel` history (Wikidata ×4, 10T unpinned, direct route, fresh output)

Source: `bench/release-decode-parallel-x4/*/evidence.tar.gz` (`runs.jsonl`, median of 12 rounds).

| Release | `api_ms` (call-only) | `wall_ms` (process) | `cpu_ms` (process) | `cpu/api` | `rss_MB` |
|---|---:|---:|---:|---:|---:|
| `0.5.31` (`13192fb6`) | 170.77 | 278.60 | 1,742.70 | 10.20× | 905.2 |
| `0.5.32` (`8815e1c8`) | 160.62 | 270.95 | 1,648.55 | 10.26× | 904.8 |
| `0.5.33` (`1c8aa9ff`) | 145.18 | 254.25 | 1,495.50 | 10.30× | 900.5 |
| `0.5.34` (`61f81730`) | 142.40 | 252.60 | 1,485.35 | 10.43× | 901.0 |
| `0.5.35` (`6fc11bc3`) | 137.84 | 248.90 | 1,432.75 | 10.39× | 900.9 |
| `0.5.36` (`610c1839`) | 137.38 | 252.40 | 1,437.55 | 10.46× | 901.0 |
| `0.5.37` (`72dc6885`) | 135.69 | 238.25 | 1,411.00 | 10.40× | 900.5 |
| **`0.5.38` (`004d9c30`)** | **125.77** | **231.70** | **1,314.25** | **10.45×** | **904.2** |

`v0.5.38` call range across 12 rounds: `[124.52, 130.94]` ms at 10T, `126.02 [124.91, 130.45]` ms at 20T (`direct` caps at `MAX_WORKERS = 10`). Note: `process cpu_ms` includes `read_s`, `verify_s`, and `munmap` drop outside `api_s`, so `cpu/api = 10.45×` does **not** mean superlinear scaling; true in-call concurrency is measured in §1.3 (`9.64–9.66×`).

### 1.2 `v0.5.38` `decode_parallel` thread sweep (Wikidata ×1, 209.7 MB, pinned ≤10T)

Source: `origin/evidence:release-scaling/decode-parallel-20261225T225923Z.tar.gz`.

| T | Placement | Actual route | `api_ms` | `wall_ms` | `cpu_ms` | `cpu/api` | `rss_MB` | `runq_ms` |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | `1` | `seq` (`StreamDecoder`) | 394.48 | 421.50 | 421.90 | 1.07× | 243.1 | 137.50 |
| 2 | `0,1` | `stream` | 151.77 | 180.20 | 316.25 | 2.08× | 236.7 | 249.65 |
| 4 | `0..3` | `stream` | 87.44 | 118.60 | 335.30 | 3.83× | 238.6 | 104.80 |
| 8 | `0..7` | `stream` | 52.16 | 84.00 | 351.90 | 6.75× | 243.8 | 39.80 |
| 10 | `0..9` | `stream` | 47.80 | 90.60 | 370.65 | 7.75× | 243.2 | 0.35 |
| 12 | `all` | **`direct`** | **36.93** | **72.90** | **360.85** | **9.77×** | 260.9 | 0.20 |
| 16 | `all` | **`direct`** | **36.78** | **72.10** | **358.00** | **9.73×** | 260.9 | 0.10 |
| 20 | `all` | **`direct`** | **36.68** | **72.50** | **358.85** | **9.78×** | 260.8 | 0.20 |

Why `T=10` pinned took `stream` while `T=12` unpinned took `direct`: `parallel::whole_output_workers` (`src/parallel.rs:3969`) requires `shared_cores(t) && threads >= t.phys && t.phys >= 8`. Pinned `0..9` is `pinned_one_a_core`, not `shared_cores`. And `T=1` on `stream` uses the slower sequential fallback (`421.9 ms` CPU vs `316.25 ms` at `T=2` where `OpenCells` runs).

### 1.3 `decode-parallel-low-thread` sweep (`origin/evidence:decode-parallel-low-thread/run-20261224T095858Z.tar.gz`)

Wikidata ×4, default build, `calls[0]` (fresh first call), `shipped` arm:

| Placement | T | Route | `call_ms` | `user_ms` | `sys_ms` | `tot_ms` | `tot/call` | `minflt` |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| `p4` | 4 | `stream` | 325.30 | 933.7 | 226.7 | 1,160.4 | 3.57× | 217,452 |
| `p5` | 5 | `stream` | 276.56 | 974.7 | 248.4 | 1,223.1 | 4.42× | 219,696 |
| `p6` | 6 | `stream` | 234.53 | 979.7 | 247.8 | 1,227.5 | 5.23× | 219,325 |
| `p10` | 10 | `stream` | 177.22 | 1,063.7 | 270.6 | 1,334.2 | 7.53× | 219,369 |
| `u4` | 4 | `stream` | 199.08 | 961.5 | 256.4 | 1,218.0 | 6.12× | 216,916 |
| `u5` | 5 | `stream` | 168.96 | 999.2 | 273.1 | 1,272.4 | 7.53× | 217,723 |
| `u6` | 6 | `stream` | 165.13 | 1,070.3 | 289.3 | 1,359.6 | 8.23× | 218,934 |
| `u7` | 7 | `stream` | 165.23 | 1,192.8 | 322.7 | 1,515.5 | 9.17× | 219,772 |
| `u8` | 8 | `stream` | 169.04 | 1,297.5 | 350.1 | 1,647.7 | 9.75× | 220,846 |
| **`u10`** | **10** | **`direct`** | **138.61** | **1,082.4** | **253.6** | **1,336.0** | **9.64×** | **218,266** |

Key reconciliation: the `u6→u8` regression (`165.13 → 169.04 ms`, CPU `+288 ms`) happens on `stream` (scanner + `T` workers + reader + main oversubscribed onto SMT), **not** on `direct`. `p4→p10` stays on `stream` because of `shared_cores`.

### 1.4 `contended-first-touch` (`insitu-8` vs `insitu-10` — **NOT** a clean 8-worker sweep)

Source: `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (`v0.5.35` sources):

| Cell | `call_ms` | `user_ms` | `sys_ms` | `tot/call` | `minflt` | `switches` | `cycles` | `IMC R/W` |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `insitu-8` (`taskset` 8 cores, **10 threads**) | 189.72 | 998.3 | 252.3 | 6.59× | 219,032 | **2,736** | 6,172 M | 1.81 / 1.87 GB |
| `insitu-10` (10 cores, 10 threads) | 135.88 | 1,063.1 | 248.3 | 9.65× | 218,127 | **104** | 6,413 M | 1.44 / 1.85 GB |

`insitu-8` was 10 threads forced onto 8 cores (2,736 context switches), explaining its 189.7 ms wall. Note however its lower total `cycles` (`6,172 M` vs `6,413 M`, `-241 M` = `-49 core-ms` at lower core concurrency).

### 1.5 `output-reuse` factorial (`origin/evidence:output-reuse/run-20261222T210833Z.tar.gz`, `v0.5.35`, W=10)

| Arm (kept between calls) | Lap | `call_ms` | `user_ms` | `sys_ms` | `tot/call` | `minflt` | `free_ms` |
|---|---|---:|---:|---:|---:|---:|---:|
| `0` (all fresh = shipped) | first | 136.50 | 1,067.9 | 250.3 | 9.66× | 218,450 | 44.79 |
| `0` (all fresh = shipped) | repeat | 137.92 | 1,082.8 | 254.2 | 9.69× | 219,516 | 46.27 |
| `S` (scratch kept) | repeat | **132.05** | 1,069.6 | **233.8** | **9.87×** | **205,140** | 44.77 |
| `W` (workers kept) | repeat | 137.43 | 1,088.0 | 253.9 | 9.76× | 218,812 | 44.95 |
| `B` (output buffer kept) | repeat | **123.35** | **1,168.8** | **23.8** | 9.67× | 15,248 | 0.00 |
| `BSW` (all three kept) | repeat | **116.34** | 1,151.6 | **1.9** | **9.92×** | 342 | 0.00 |

Critical facts for fresh `decode_parallel`:
1. **`minflt` split:** `218,450` total = **`204,785` output pages** (`838,800,784 / 4096`) + **`~13,665` non-output scratch minor faults**!
2. **Keeping scratch (`S`) removes ALL ~14,376 non-output faults**, cutting **`sys_ms` by −20.4 ms** and **call wall by −5.87 ms (−4.3%)**, raising `tot/call` from `9.69×` to **`9.87×`**.
3. **Keeping workers (`W`) alone saves only −0.49 ms** (spawn+join of 9 threads twice is small, ~0.5–1.0 ms on i9 — still worth confirming inside `candidates` + `epoch`).
4. **Populated output (`B`) pays RFO (+86 ms user CPU)** because plain stores read DRAM for ownership (`4.01 KiB R/page` vs `1.05 KiB R/page` on fresh `clear_page`), partially canceling `−230.4 ms` saved sys time.

### 1.6 `pool-concurrency-sweep` & `pool-admission-window` (construction-oracle pool, `src/pooled.rs`, i9)

| Probe / arm | Workers / window / limit | Wall ms | Active decoders | MB waiting | Decode core-ms | DRAM GB |
|---|---|---:|---:|---:|---:|---:|
| `pool-admission-window` `w9` | 9 / 9 / none | 153.08 | 3.72 | 0.32 | **563.8** | **0.950** |
| `pool-admission-window` `w18` | 9 / 18 / none | **98.32** | 6.35 | 0.94 | **627.1** | **1.934** |
| `pool-admission-window` `w36` (default) | 9 / 36 / none | 99.40 | 7.07 | 2.13 | **737.1** | **2.638** |
| `pool-admission-window` `w72` | 9 / 72 / none | 142.22 | 6.51 | 21.32 | **891.9** | **4.406** |
| `pool-concurrency-sweep` `PK4M10`..`PK8M10` | 4..8 / 72 / 1 MiB | 180.3..112.0 | 3.05..5.32 | 0.17..0.96 | **554.0..608.9** | 0.800..1.846 |
| `pool-concurrency-sweep` `PCa0nL` | 9 / 36 / none | 100.79 | 7.10 | 2.37 | **732.0** | 2.685 |

- Through held arms (`3.05 → 5.32` active), per-block decode cost rises **`+29.7 [+24.6, +34.8]` core-ms per active decoder**.
- `pool-thread-counters` proved L2 behavior is constant (offcore data reads `2.32 GB` vs `2.37 GB`, L2 non-silent evictions `2.77 GB` vs `2.77 GB`), while **demand L3 misses jump `6.8×` (`33.0 → 225.7 MB`)** and **invert DRAM stall jumps `+92.6 [+81.6, +103.5]` core-ms**.
- `pool-contention-combined` proved the mechanism is a **super-additive compound of L3 capacity eviction + write-allocate streaming pressure** at the **~26.5 GB/s DDR4 knee** (`cap6` +13.6, `write` +34.0, `cap6+write` **+80.5 core-ms** = 90.6% of `E`, reproducing `BOTH-SIGNATURES`).

### 1.7 `i9-bandwidth-budget` (`origin/evidence:i9-bandwidth-budget/run-20261207T025937Z.tar.gz`)

| Kernel | 1T | 4T | 6T | 8T | 10T | 10T floor for 838.8 MB |
|---|---:|---:|---:|---:|---:|---:|
| `read` | 21.07 | 35.78 | 35.33 | 33.95 | **32.95 GB/s** | 25.46 ms |
| `write` (cached) | 16.79 | 17.48 | 16.81 | 16.32 | **16.14 GB/s** | **51.96 ms** |
| `ntwrite` (`vmovntdq`) | 38.77 | 38.47 | 38.16 | 37.80 | **37.63 GB/s** | **22.29 ms** |
| `copy` (cached) | 21.55 | 22.99 | 22.21 | 21.77 | **21.49 GB/s** | 78.07 ms |
| `ntcopy` / `memcpy` | 31.55 | 36.03 | 34.55 | 33.39 | **32.58 GB/s** | 51.50 ms |
| `chase32` (random) | 7.73 | 22.53 | 23.21 | 22.98 | **22.79 GB/s** | — |

## 2. Same-run 10-worker stage decomposition: `10t_direct` vs `10t_par_fused` (`par-fused-i9`)

Source: `origin/evidence:par-fused-i9/run-20261219T211146Z.tar.gz` (`reps 1..6`, default build, Wikidata ×4, 10T). Both arms run 10 workers on the exact same machine and pin; only `10t_direct` writes a fresh 838.8 MB contiguous destination. (Note: `10t_direct`'s `other_overhead` includes `~215 M` cycles of `munmap` drop outside `api_s`.)

| Stage | `1t` CPI | `10t_stream` CPI | `10t_par_fused` (M cyc / CPI) | `10t_direct` (M cyc / CPI) | `direct − par_fused` (M cyc) | Mechanism |
|---|---:|---:|---:|---:|---:|---|
| `magic_scan` | — | — | 118.5 / 0.369 | 116.8 / 0.364 | −1.6 | Scales cleanly |
| `huffman_scan` | 0.500 | 0.520 | 682.0 / 0.508 | 697.0 / 0.519 | +14.9 | Scales cleanly (+2.2% CPI) |
| `mtf_rle2` | 0.342 | 0.355 | 631.9 / 0.371 | 669.4 / 0.391 | **+37.5** | +5.4% CPI stall |
| `pass1` | 0.377 | 0.353 | 655.4 / 0.378 | 679.2 / 0.395 | **+23.8** | +4.5% CPI stall |
| `induction` | 0.375 | 0.387 | 937.3 / 0.391 | 1,048.1 / 0.408 | **+110.8** | +171.2 M insns + 4.3% CPI stall |
| **`wiring`** | **0.606** | **0.643** | **270.4 / 0.741** | **401.0 / 0.986** | **+130.6** | **+41.7 M insns + 33.1% CPI stall (`BE` 29.7% → 47.1%)** |
| **`chase_or_walk`** | **0.828** | **0.786** | **745.6 / 0.813** | **833.3 / 0.889** | **+87.7** | **+20.3 M insns + 9.3% CPI stall (`BE` 57.3% → 59.9%)** |
| `spelling + rle1 + crc` vs `spell_settle` | 0.457 | — | 1,186.4 / 0.474 | **2,513.0 / 0.947** | **+1,326.6** | Fresh faults (~1,100–1,140 M cyc) + DRAM W/RFO + +394 M insns |
| `other_overhead` (excl. ~215 M drop) | 0.524 | 0.860 | 62.4 / 0.528 | ~121.6 | **+59.2** | ~13,665 scratch minor faults + mutex/join/`valid` |

**Classification of `v0.5.38`'s 125.77 ms (`decode_parallel`, 10T, fresh contiguous Wikidata ×4):**

1. **Costs that scale cleanly** (`1t → 10t` CPI within ~2–5%): `magic_scan`, `huffman_scan`, `crc` compute, `Program::spell` retired ALU work.
2. **Costs that grow with concurrency** (L3 20 MiB cliff + DDR4 ~26 GB/s knee + kernel co-running):
   - **L3 eviction of worker `Plan` buffers** by 838.8 MB streaming `dst` + 43 live `Buffer`s (`peak_pending_cap_bytes = 41.06 MB` = `2.05×` L3!): adds **`+390.4 M` cycles (`+79.8 core-ms` ≈ `+8.0 ms` wall)** across `mtf_rle2` (+37.5 M), `pass1` (+23.8 M), `induction` (+110.8 M), `wiring` (+130.6 M), `chase_or_walk` (+87.7 M), of which **`~276 M` cycles (`~5.6 ms` wall)** is pure CPI stall (consistent with #3936's 495 M cycles on `0.5.33`!).
   - **Co-running fresh-page kernel zeroing** (`contended-first-touch`): `κ` rises `3,685 → 4,214` cyc/page (**+14%**, `+2.4–3.2 ms` wall above 1-worker price; `17.3–18.5 ms` total fresh-output penalty incl. 13.7k non-output faults).
   - **Non-output minor faults from excess live `Buffer`s**: `~13,665` faults (`~72 M` kernel cyc, **`~2.0–5.9 ms` wall**; `output-reuse` `arm=S` removed them and gained **−5.87 ms** wall!).
3. **Costs that serialize / stall on critical path** (`output-reuse` `tot/call = 9.66×` → **`3.4% ≈ 4.6 ms`**, `arm=BSW` `9.92×` → **`0.8% ≈ 0.9 ms`**; PR #4100 `0.5.38` upper bound `6.72 ms`):
   - Double `std::thread::scope` spawn/join (`candidates` + `epoch`)
   - Single `Mutex<State<'a>>` + broadcast `notify_all()` + `Plan → drop lock → notify_all → relock` bubble on `i == st.front`
   - Serial `valid()` bitstream walk + `drop(carry)` (43 `Buffer`s + 10 `Decoder`s) + `dst.shrink_to_fit()`
   - Strict `front`-order `Finish` + tail drain under heterogeneous block sizes

## 3. Existing STOPs and active PRs excluded (no duplication)

| Item | Status / PR | Why excluded here |
|---|---|---|
| `A2` (separate `Program::tape` + small `s.ll` copy) | Open PR #4104, #4109 | Already built and registered for i9 |
| `H81 + LB64` / `b2v9` cheap strip constructor | Open PR #4105, #4106 | Already built and registered for i9 |
| `stream-source-pool` (`BzReader::parallel`) | Open PR #3923 | Streaming reader, not `decode_parallel` |
| `direct-output-residency` (Arm R retained ranks, O1–O3 stage-overlay, `clflushopt` **STOP** 1.065×) | Open PR #3936 | Already built/stopped and registered |
| `call-scratch-acquisition` (runt small buf, demand-zero work area/tape) | Open PR #3987 (parked) | Already built; parked by owner |
| `direct-handoff-volume` (`S` sparse rank handoff for RLE1 editor) | Open PR #4100 | Already built and registered for i9 |
| `settled-word-quanta` (width-coded spelling + word CRCs) | Open PR #4101 | Already built and registered for i9 |
| `stable-strip-positions` (ordered J3 queries) | Open PR #4097 | Already built and registered for i9 |
| `pooled-buffer-affinity-i9` (per-worker recycled *output* buffer in `src/pooled.rs`) | **STOP** (+1.6/+3.1% wall, +0.61/+0.73 GB) | Recycled *output* drained by 1 thread, not `Program` metadata |
| `local-finish-schedule` (worker-owned teardown, early-length oracle) | **STOP** (teardown 1.004–1.012×; early-length 0.987 [0.958, 1.019]) | Already tested |
| `direct-prefault-128k` / `direct-prefault-r2` (`MADV_POPULATE_WRITE`) | **SLOWER** (0.991/1.010, 1.025/1.031) | Closed |
| `output-page-install` (`UFFDIO_COPY`) | **STOP** (0.953/1.007 VM) | Closed |
| `owned-huge-first-touch` (`MADV_HUGEPAGE` unguarded / guarded) | **STOP** (frag 1.159× / guard fell back 59/64) | Closed |
| `deferred-tour-writer-cost` (8 KiB tile + NT stores) | **STOP** (1.051×) | Closed |

## 4. Orthogonal multicore-scaling hypotheses to test locally (Round 2–3)

1. **Admission-window sizing & runt-aware / byte-bounded admission in `src/placed/contiguous.rs`** (`window = 40` lets 40 `Buffer`s / `41.06 MB` cap / `9.89 MB` live accumulate in `pending` + `free`):
   - Test candidate caps (`W * 1, 1.5, 2, 3, 4`), **full-block-capped + runt-separate admission**, and **byte-bounded pending admission** against real `wikidata-x4` per-block cost heterogeneity + stress cases (`mixed`, alternating runt/full, late giant block, 100% runts, `text-x8`).
   - Distinct from `pool-admission-window` (`src/pooled.rs`), `small-block-window` (`src/parallel.rs` 4T), and PR #3987 (runt buffer allocation).
2. **Producer-local inline `Plan → Finish` + targeted `notify_one()` + `Buffer` recycling locality**:
   - Eliminate the lock-drop + broadcast `notify_all()` bubble when `i == st.front` AND when a block is pulled from `pending`.
   - Measure producer-sticky vs consumer-sticky vs global-LIFO `Buffer` reuse on `src/placed/contiguous.rs` (where `Buffer` is **not** output memory, unlike the `pooled-buffer-affinity-i9` STOP!).
3. **LPT / longest-compressed-span-first scheduling within the admission window** (zero-cost proxy `bits[i+1] - bits[i]`):
   - Measure correlation of `span_bits` with actual `(plan_ns, finish_ns)` on `wikidata-x4` and `text-x8`, and test whether scheduling heaviest blocks first reduces tail drain / makespan without hurting `front` latency or `peak_pending`.
4. **Fused single `std::thread::scope` (`candidates` + `Decode::epoch`) + outside-epoch timing breakdown** (`candidates`, `try_zeroed`, `epoch`, `valid`, `drop(carry)`, `shrink_to_fit`).
5. **`Program::emit` `TILE` size sweep (`8, 16, 32, 64 KiB`)** in L1d (32 KiB on i9-10900K) via Cachegrind `256 KiB` / `2 MiB` / `16 MiB` simulation.
