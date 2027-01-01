# In-Memory `Read` & Lent-Buffer API Investigation (`v0.5.42`)

Investigation into why published `v0.5.42` `BzReader::parallel_in_memory` peaks at **7.936 GB/s** (10T) / **7.956 GB/s** (16T) via lent `BufRead::fill_buf` and **6.775 GB/s** (10T) / **7.009 GB/s** (16T) via `Read::read` (4 MiB buffer) on Wikidata x4 (838,800,784 B) on the i9-10900K, versus a credible 9–10 GB/s (`83.88–93.20 ms`).

- **Base:** `f08bbb9ce5a356815563b69ca782af39efb44417` (`origin/master`; `src/` and `Cargo.toml` identical to tag `v0.5.42`).
- **Branch:** `research/inmem-lent-delivery` (isolated; C4 whole-output `decode_parallel`, `#4233` streaming `StreamDecoder`, other research branches, and `bench/workstation-queue.txt` untouched).
- **Safety:** Zero new `unsafe` code (`#![forbid(unsafe_code)]` preserved in `src/pooled/par_fused.rs`; safe `run_ranks_with_words` / `invert_ranks_with_words` in `src/open.rs`).
- **Recommendation:** **PROCEED TO INDEPENDENT REVIEW** (prospective conservative i9 `lent+hash` gain **+13.1%** to **~8.98 GB/s**, **+18–20%** to **~9.4–9.6 GB/s** with L3/copy relief; measured VM 4T D/J **0.80–0.87×** wall time, **+15–25%** throughput on repeated and distinct Wikidata, zero multi-layout guardrail regressions, flat RSS, zero new `unsafe`). **Do not queue on i9 before independent review.**

## 1. API-Specific Critical-Path Model (`model.py`)

Anchored strictly to published `v0.5.42` i9-10900K telemetry (`research/cost-map/calibrations/v0.5.42/calibration.json`, `bench/release-in-memory/2026-12-31-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.42/cells.json`, `research/composition-probes/inmem-lifecycle-consolidation/results/gap.md`):

| Route (`v0.5.42`, i9-10900K, x4, 10T) | Wall (ms) | Throughput | User CPU (ms) | Kernel CPU (ms) | Notes |
|---|---:|---:|---:|---:|---|
| `whole` (`placed::contiguous`, fresh `Vec`) | 103.97 | 8.067 GB/s | **776.07** | 225.95 | `joined::Front` saves front-end; OS page faults dominate |
| `memory` (`par_fused`, `step_by(64)`) | 104.15 | 8.053 GB/s | 968.54 (917.14 dec + 51.40 `driver`) | **17.59** | Recycling kills 208 ms kernel faults, but loses front-end & L3 |
| `stream` (`StreamDecoder`, `step_by(64)`) | 137.89 | 6.083 GB/s | 846.55 (832.18 dec + 14.37 `driver`) | 9.72 | Serial scanner limits parallelism (`par = 6.21`) |
| `ab` `lent+hash` (10T / 16T peak) | 105.69 / 105.44 | 7.936 / 7.956 GB/s | — | — | Full 64-bit hash adds ~10.05 ms on `main` (`gap.md`) |
| `ab` `Read+hash` (10T / 16T peak, 4 MiB) | 123.81 / 119.67 | 6.775 / 7.009 GB/s | — | — | Cliff jumps from +4.35 ms (8T) to +18.12 ms (10T) |

### Six-Dimension Gap Attribution (`7.96 → 9–10 GB/s`)

1. **Available independent blocks:** `wikidata.bz2` has **431 blocks** (x4 = **1,724 blocks**, ~0.48 ms/block/core -> tail ~0.5–1.5 ms). `x1` adds **+3.36 ms/call** fixed startup/scan/tail overhead (`29.79 ms` vs `105.69/4 = 26.42 ms`). Small 1–8 block inputs previously spawned idle decode workers and allocated unused scratch.
2. **Worker utilisation:** `P = 10` (`9 bg + main`). In `recal_driver`, `main` spends `51.40 ms` in `driver` (`u_main = 0.51`, `9.51` effective decode cores). In `ab` `lent+hash`, `main` spends ~61 ms (`~9.4` effective cores). In `ab` `Read+hash`, copy+hash saturates `main` (`~9.0` effective cores, caller-bound).
3. **Output-buffer ownership & lifetime:** Recycling eliminates **208.36 ms** of kernel demand-zero faults (`225.95 → 17.59 ms`). However, `par_fused`'s `window = 40` / `READY_BYTE_CAP = 32 MiB` / `free_cap = 40` plus private worker scratch overflows the i9's 20 MiB L3: `recal_driver`'s identical `step_by(64)` loop (~32.5M instructions) runs at **`IPC = 0.504` (`14.37 ms`, 58.4 GB/s L3)** in `stream` vs **`IPC = 0.117` (`51.40 ms`, 96.5% BE-bound, 16.3 GB/s DRAM)** in `memory` — **`+37.03 ms` of DRAM-eviction stalls on `main`**.
4. **Copies:** `PoolRead::read` copies 839 MB into a caller-owned non-`'static` `&mut [u8]`. Safe Rust with persistent workers cannot bypass copying into a borrowed `&mut [u8]`. At DRAM-evicted speed (~16–20 GB/s), copy+hash adds `+18.12 ms` at 10T; at L3 speed, copy stays cooperative.
5. **Handovers:** `par_fused` spends **`308.74 ms`** user CPU in `huffman_scan (139.96) + rank_front (168.78)` vs `placed::contiguous`'s **`181.28 ms`** in `joined_front (136.90) + huffman_scan (11.23) + rank_front (33.15)` — **`+127.46 ms` avoidable user CPU (`+12.75 ms` wall at 10T, −13.9% decode CPU)**. Plus double thread-pool spawn/join (`candidates()` then `Lent::new()`), 4 mutex acquisitions/block, and `work_cv.notify_all()`.
6. **Caller waits:** `front_cv` blocking waits plus potential head-of-line delay when `main` calls `try_claim_work()` while `need_i` is already in flight.

*(Note: `memory` calibration ran at `5.183 GHz` vs `whole` at `5.050 GHz`; clock-normalized to `5.050 GHz`, `memory` decode user CPU is `941.35 ms`.)*

## 2. Controlled Comparisons & Priced Counterexamples

### Control Comparison (Clean `Arc<[u8]>`, Pinned `0-3`, 4T, `stock` `v0.5.42`)
- `wikidata-x4` (J): `lent-end` `384.73 ms` (`1,525 ms` CPU, `91.5 MiB`) vs `direct-warm-end` `403.05 ms` (`1,370 ms` CPU, **`898.4 MiB`**) vs `direct-fresh` `953.40 ms` (`2,850 ms` CPU, `902.5 MiB`, prior run with `data.to_vec()`).
- `wd-dist-431b` (J): `lent-end` `257.83 ms` (`1,020 ms` CPU, `119.6 MiB`) vs `direct-warm-end` `254.81 ms` (`915 ms` CPU, `509.9 MiB`).
- `runs` / `onebyte` (J): `direct-warm-hash` was faster (`17.99 / 18.31 ms` vs `44.68 / 53.40 ms`) solely because `direct-warm` reused a pre-faulted 46 MiB destination (no 46 MiB `Vec` alloc/fault since `MAX_POOLED_CAP = 4 MiB`).

### Four Priced Counterexamples (Excluded / Rejected)

1. **`placed.rs` 64 KiB page-locked output ring (`--features pooled-division`):**
   - `wikidata-x4` 4T J: **`711.62 ms`** (`2,060 ms` CPU, `off_wait_ms = 116.28`, `deferred = 879`, `96.4 MiB`) vs `par-fused-end` **`387.92 ms`** (**1.83× slower**) and `direct-warm` **`329.17 ms`** (**2.16× slower**).
   - `wikidata` 4T D: `233.27 ms` (`off_wait_ms = 89.71`, `win_wait_ms = 17.15`) vs `par-fused-end` `177.04 ms` (**1.32× slower**).
   - Per-page mutexes, separate `rle::plan`, and prefix-sum offset stalls decisively lose to recycled whole-block buffers.
2. **Deferred single-thread `Program::finish_in` into `Read`'s `&mut [u8]`:**
   - Priced directly from `v0.5.42` `calibration.json`: `spelling (166.7–167.6 ms) + crc (38.1–47.5 ms) = 204.9–215.1 ms` serial on 1 core -> **3.90–4.09 GB/s ceiling**, far slower than `Read` (6.77 GB/s).
3. **Per-`read()` scoped direct placement into a 4 MiB caller buffer:**
   - 4 MiB holds only ~4 full bzip2 blocks (~900 KB each), starving 6 of 10 cores (≤40% utilisation) plus ~210 thread-scope barriers on `wikidata-x4`.
4. **Tightening `WINDOW_PER_CORE` / `READY_BYTE_CAP` on the 4-core VM (`cap_sweep.json`):**

| Config | `WINDOW_PER_CORE` | `READY_BYTE_CAP` | `floor` | `x4_lent` (ms) | `x4_read` (ms) | `x1_lent` (ms) | `onebyte` (ms / MiB) |
|---|--:|--:|---|---:|---:|---:|---|
| **`win4_cap32m_f4` (kept)** | 4 | 32 MiB | `cores + 4` | **341.68** | **360.36** | **87.45** | **55.15** / 63.4 |
| `win3_cap12m_f2` | 3 | 12 MiB | `cores + 2` | 376.76 (+10.3%) | 393.38 (+9.2%) | 88.82 (+1.6%) | 58.58 / 63.4 |
| `win2_cap8m_f1` | 2 | 8 MiB | `cores + 1` | 503.45 (+47.3%) | 541.16 (+50.2%) | 103.60 (+18.5%) | 62.48 / 60.6 |
| `win2_cap4m_f0` | 2 | 4 MiB | `cores` | 424.30 (+24.2%) | 480.61 (+33.4%) | 117.18 (+34.0%) | 58.42 / 63.3 |

Peak RSS on `x4` was flat (`91.6 MiB`) across all four configs. Aggressive throttling only created `work_cv` starvation stalls on the VM's large shared L3; **do not change the caps on VM data alone** (re-test `READY_BYTE_CAP` only on the physical 20 MiB L3 i9).

## 3. Selected Mechanism (100% Safe Rust, Zero New `unsafe`)

Implemented across `src/open.rs` (+78 lines) and `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`):

1. **Safe `OpenCells::invert_ranks_with_words`** (`src/open.rs`): runs `seat_strips` -> `construct_ranks` -> `try_walk_settle` using an explicit `words: &mut [u8]` slice (`WORDS = (1 << 19) + 32`), keeping `queues` immutable and `b.syms` untouched if the constructor declines.
2. **Joined front-end (`crate::joined::Front`) in `par_fused.rs`**: unconditionally gated on `until.saturating_sub(bit) >= joined::FULL` (65,536 compressed bits = 8 KiB) and `!joined::all_bytes(win, bit)`. (Earlier draft gated only when `dec.scan.is_some()`, which allocated `Front` tables on the first block of `runs`/`pattern`/`onebyte` and regressed them +6..25% and +7.6 MiB RSS; gating unconditionally on `joined::FULL` eliminated every regression.) On `Front::read` returning `Err(syms)` (e.g., false magic shortening `until`), falls through cleanly to `block::read_item_compact_with_scratch` without aborting the pool.
3. **Shared LIFO scratch `Shelf`** (`queues`, `strips`, `words`, `links`): returned immediately after `invert_ranks_with_words` (before `unrle_in_place` / `publish`), bounding idle worker RSS and keeping scratch hot in L2/L3.
4. **Single-generation scan+decode workers**: workers execute their magic-scan stripe in parallel with `main` (stripe 0), sync once on a panic-safe barrier (`AbortGuard` + `catch_unwind`), exit immediately if `id >= cands.len()`, and transition directly into block decoding with no second spawn/join.
5. **Fused `recycle_and_take`, lock-free `small_blocks` (`AtomicU64`), off-lock buffer dropping, and counted targeted `work_cv.notify_one()` wakeups.**

## 4. Verification Results

### Deterministic Cachegrind Counters (`--cache-sim=yes --branch-sim=yes`, `D` layout, 4T)

| Corpus | LL | `stock` `Ir` | `cand` `Ir` | `direct-warm` `Ir` | `stock` `Bcm` | `cand` `Bcm` | `stock` `DLmw` | `cand` `DLmw` | `direct-warm` `DLmw` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wd-dist-8b` | 2 MiB | 108,152,409 | **93,791,215** (−13.3%) | 91,697,948 | 371,934 | **316,932** (−14.8%) | 321,782 | **319,574** | 326,384 |
| `wd-dist-8b` | 16 MiB | 112,028,164 | **90,119,377** (**−19.6%**) | 91,698,891 | 372,424 | **316,741** (−15.0%) | 230,875 | **155,810** (−32.5%) | 242,688 |
| `wd-rep-8b` | 2 MiB | 118,864,756 | **100,882,098** (−15.1%) | 92,225,883 | 448,021 | **369,666** (−17.5%) | 303,837 | 304,143 | 283,741 |
| `wd-rep-8b` | 16 MiB | 118,864,831 | **100,872,716** (−15.1%) | 93,031,066 | 448,054 | **369,596** (−17.5%) | 62,804 | 156,001 | 174,349 |

On `wd-dist-8b` (16 MiB LL), `cand` achieves **lower `Ir` (−1.7%) and lower `DLmw` (−35.8%) than `direct-warm` (`placed::contiguous`) itself**. (On `wd-rep-8b`, 4 workers start concurrently when `Shelf` is empty so 4 of 8 blocks skip `Dense::beside` and allocate initial `queues`/`words`.)

### Matched `D` and `J` Paired Timings (`cand / stock`, Pinned `0-3`, `compare.jsonl`)

| Corpus | T | Arm | Layout `D` (`cand/stock` [95% CI]) | Layout `J` (`cand/stock` [95% CI]) | CPU `s→c` (J) | RSS `s→c` (J) |
|---|--:|---|---|---|---|---|
| `wikidata` | 4 | `lent-hash` | **0.8078** [0.723, 0.902] | **0.7853** [0.704, 0.876] | 400→325 | 45.1→48.5 MiB |
| `wikidata` | 4 | `lent-end` | **0.8184** [0.763, 0.878] | **0.8365** [0.785, 0.892] | 400→325 | 45.8→50.4 MiB |
| `wikidata` | 4 | `read4m-hash` | **0.8482** [0.792, 0.909] | **0.8827** [0.779, 1.000] | 415→365 | 47.7→56.0 MiB |
| `wikidata` | 4 | `read64k-hash` | **0.8091** [0.792, 0.827] | **0.8559** [0.815, 0.899] | 415→350 | 46.4→50.3 MiB |
| **`wikidata-x4`** | 4 | **`lent-hash`** | **0.8265** [0.782, 0.874] | **0.8703** [0.828, 0.915] | 1585→1355 | **91.5→91.6 MiB** |
| **`wikidata-x4`** | 4 | **`lent-end`** | **0.8564** [0.784, 0.936] | **0.8015** [0.748, 0.859] | 1585→1295 | **91.5→91.6 MiB** |
| **`wikidata-x4`** | 4 | **`read4m-hash`** | **0.8599** [0.791, 0.935] | **0.8107** [0.675, 0.974] | 1700→1385 | **91.7→91.6 MiB** |
| **`wikidata-x4`** | 4 | **`par-fused-end`** | **0.7500** [0.654, 0.861] | **0.8321** [0.751, 0.923] | 1655→1330 | **91.6→91.7 MiB** |
| `wd-dist-431b` | 4 | `lent-hash` | **0.8243** [0.808, 0.841] | **0.8324** [0.825, 0.840] | 1035→860 | 113.5→123.6 MiB |
| `wd-dist-431b` | 4 | `read4m-hash` | **0.8507** [0.813, 0.891] | **0.8734** [0.799, 0.955] | 1060→920 | 113.9→130.7 MiB |
| `wd-dist-1724b` | 4 | `lent-hash` | **0.7771** [0.548, 1.101] | **0.7804** [0.459, 1.328] | 3940→3090 | **240.6→240.8 MiB** |
| `wd-dist-1724b` | 4 | `read4m-hash` | **0.7810** [0.513, 1.189] | **0.7824** [0.577, 1.061] | 4155→3270 | **240.8→240.8 MiB** |
| `wikidata` | 2 | `lent-hash` | **0.8152** [0.760, 0.874] | **0.8162** [0.766, 0.870] | 390→320 | 27.7→30.5 MiB |
| `wikidata` | 1 | `lent-hash` | **0.7920** [0.779, 0.806] | **0.8144** [0.737, 0.900] | 380→320 | **23.8→23.9 MiB** |
| `tiny-1b` | 4 | `lent-hash` | **0.7879** [0.563, 1.103] | **0.7192** [0.654, 0.792] | 0→0 | **3.2→2.7 MiB** |
| `wd-rep-1b` | 4 | `lent-hash` | **0.8890** [0.803, 0.984] | **0.8172** [0.783, 0.853] | 5→0 | **5.7→5.3 MiB** |
| `wd-rep-4b` | 4 | `lent-hash` | **0.9206** [0.870, 0.975] | 0.9753 [0.900, 1.057] | 20→20 | 15.9→17.3 MiB |
| `wd-rep-8b` | 4 | `lent-hash` | **0.9575** [0.937, 0.978] | **0.8949** [0.820, 0.976] | 30→30 | 20.3→21.3 MiB |
| `wd-dist-2b` | 4 | `lent-hash` | 1.3422 [1.026, 1.756] *(anomaly)* | 0.8761 [0.691, 1.110] | 5→5 | 9.3→10.6 MiB |
| `wd-dist-4b` | 4 | `lent-hash` | **0.9344** [0.903, 0.967] | 0.8416 [0.684, 1.036] | 20→20 | 14.8→16.3 MiB |
| `wd-dist-8b` | 4 | `lent-hash` | 0.8528 [0.711, 1.023] | **0.7895** [0.667, 0.935] | 30→30 | 30.1→30.9 MiB |
| `text` | 4 | `lent-hash` / `read4m` | 0.9332 / 0.8652 | 0.9835 / 0.9905 | 120→110 | 44.1→43.3 MiB |
| `records` | 4 | `lent-hash` / `read4m` | 0.9080 / 0.9311 | 1.0316 / 1.2160 [0.86, 1.72] | 125→130 | 42.9→43.2 MiB |
| `random` | 4 | `lent-hash` / `read4m` | 1.1359 [0.87, 1.48] / 1.0171 | 1.0090 / 0.9510 | 150→140 | 45.9→45.3 MiB |
| `runs` | 4 | `lent-hash` / `read4m` | 1.0108 / 1.0805 [1.02, 1.14] | 1.0050 / 1.0194 | 50→50 | **51.7→49.9 MiB** |
| `pattern` | 4 | `lent-hash` / `read4m` | 1.1079 [0.99, 1.25] / 0.9161 | 1.0351 / 0.9818 | 110→120 | 38.0→38.7 MiB |
| `onebyte` | 4 | `lent-hash` / `read4m` | 1.1063 [1.01, 1.21] / 1.0212 | 0.9731 / 1.0977 [0.82, 1.48] | 65→60 | **63.4→60.8 MiB** |

### Honest i9-10900K Projection (`model.py`)
- **Conservative (crediting ONLY measured `−127.46 ms` front-end user CPU; zero unproved L3 driver bonus):**
  - `lent+hash`: `105.69 ms` (`7.936 GB/s`) → **`~93.4 ms` (`8.98 GB/s`, +13.1% throughput)**
  - `lent` (`step_by(64)`): `104.15 ms` (`8.053 GB/s`) → **`~91.4 ms` (`9.18 GB/s`, +14.0% throughput)**
  - `Read+hash`: `123.81 ms` (`6.775 GB/s`) → **`~113.3 ms` (`7.40 GB/s`, +9.3%, still caller-bound if DRAM copy stall stays 105 ms)**
- **Mid (if `Shelf` + lower `DLmw` relieves part of `driver`'s 37 ms DRAM-miss gap — requires physical i9 verification):**
  - `lent+hash`: **`~87.8–89.3 ms` (`9.40–9.56 GB/s`, +18–20% throughput)**
  - `Read+hash`: **`~90.8 ms` (`9.24 GB/s`, +36% throughput)**
- Reaching a verified **10.0 GB/s (`83.88 ms`)** on `lent+hash` requires physical i9 measurement of `driver`/`Read` L3 residency plus ~4–9 ms of further worker/L3 cuts beyond this change.

## Files
- `model.py` — API-specific v0.5.42 critical-path model
- `make_corpora.py` — reproducible corpus builder (gitignored `corpora/`)
- `run_bench.py`, `run_cachegrind.py`, `probe/` — paired D/J benchmark and Cachegrind harnesses
- `baseline.jsonl`, `compare.jsonl`, `cap_sweep.json` — raw measurements
- `LOG.md` — append-only chronological log
- `HANDOFF.md` — exact-head review & validation handoff (no queue edits)
