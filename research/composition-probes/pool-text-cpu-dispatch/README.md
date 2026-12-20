# Investigation C: Whole-Block Pool Extra CPU on Text & Runtime Data-Driven Routing

- **Claim:** `decoder-composition--pool-text-cpu-dispatch`
- **Branch:** `research/pool-text-cpu-dispatch` (based on `origin/master` `f49c30fab`)
- **Status:** Development/VM validation complete (Phase 1 diagnosis, Phase 2 zero-CPU-gate runtime fix + 17-corpus held-out validation, Phase 3 Python lent-block reader `py-blocks` revisit). **No `src/` merge until v0.5.33 is tagged; i9 physical confirmation remains a separate queued screen.**

---

## 1. Phase 1: Root Cause of Extra CPU on Text in the Whole-Block Pool

Prior physical i9-10900K readbacks established an apparent paradox:
- In `pool-adaptive-dispatch` (#3340), an 8 MiB compressed-size gate failed: `text-x8` (9.53 MB, 64 blocks, above the gate) still lost **1.1271x** (10T) and **1.1411x** (20T) wall time at **1.239–1.244x CPU** against 8-worker `StreamDecoder`.
- In `python-lent-reader` (#3432), `py-blocks` (`BzReader::parallel_in_memory`) won **9.0–10.0%** on Wikidata (`4.983–5.039 GB/s`) with lower RSS, blocked solely by `text` (1.19 MB, 8 blocks) at **1.0987x / 1.1311x** wall and **1.3094x / 1.3244x CPU**.

Combining our census/stage dissection (`probe` `census` + `dissect`), local VM scaling sweeps (`bench_phase1.py`), and physical i9 PMU evidence (`text-walk-l3`, `text-walk-snoop`, `#1864`, `prefix-budget-placement`) proves **four mechanisms** (one primary, three short-file amplifiers):

### 1.1 Primary mechanism (explains `text-x8`'s +24% CPU and the bulk of `text`'s +31–32% CPU)
1. **100% `Segmented` vs 100% `OpenCells` workload split:**
   - `wikidata.bz2` (`bits/row = 0.452`, `syms/row = 0.119`, `avg r/n = 0.0779`, 431 blocks, 0 false magics): all 233 full blocks decode via `OpenCells` (small working set, no 3.6 MiB `tt` table, no 32-lane `prefetcht0` flood).
   - `text.bz2` (8 blocks) and `text-x8.bz2` (64 blocks) (`bits/row = 1.437`, `syms/row = 0.397`, `avg r/n = 0.2224`, 0 false magics): **100% of blocks (8/8 and 64/64) fall back to `Segmented`** (`4/8` exceed `r/n >= 0.21` directly; `4/8` in `[0.1637, 0.2027]` fail `OpenCells::within_cap`). `Segmented` inversion (`runs::fill` + 32-lane `prefetcht0` random walk over a **3.6 MiB `tt` table** per worker) accounts for **69.5%** of single-thread `text` CPU (`66.54 / 95.66 ms` on VM).
2. **Unthrottled 9-walker `Segmented` concurrency cliff:**
   - Physical i9 PMU runs (`text-walk-l3`, `text-walk-snoop`, `#1864`) proved that concurrent large `Segmented` walks peak at **6 concurrent walkers** (`93.7 GB/s` aggregate L2 fill rate, `54.55 ms`, `0.1912` L3 misses/step) and collapse at **8+ walkers** (`72.4 GB/s`, `68.60 ms`, `0.4406` L3 misses/step — a **2.30x** walk L3-miss jump under 128 B spatial prefetching + shared L3/ring/fill-buffer queueing, burning **+29–34% CPU** for **0.996x instructions**).
   - On `text-x8` (`prefix-budget-placement`), even `StreamDecoder` climbs from `353 ms` CPU / `62.6 ms` API (4W) to `671 ms` CPU / `73.7 ms` API (8W). `Pool` (`POOL_WORKERS_FROM_TEN = 9`) removes the serial scanner and puts **all 9 workers** simultaneously into `Segmented` (`9 × 3.6 = 32.4 MiB` random-access `tt` + 288 `prefetcht0` streams in 20 MiB L3), driving `text-x8` to `101.5 ms` wall and **1.24x CPU** vs 8W stream.
   - On 8-block `text.bz2`, `StreamDecoder`'s serial scanner staggers block launches (~5–6 concurrent walks), whereas `Pool` scans Huffman in parallel and drops all 8 blocks into `Segmented` simultaneously.
3. **Control confirmation on 4-vCPU / 45 MiB L3 VM (`bench_phase1.py`):**
   - Where at most 4 workers execute concurrently (`4 × 3.6 = 14.4 MiB << 45 MiB` L3), `9W_pool` vs `8W_stream` on `text-x8` has **0.980x CPU and 0.930x wall** (and `1W_pool` vs `1W_stream` has **0.971x CPU**), cleanly ruling out single-worker instruction overhead, `Bits::at`, or false magics (`false = 0`).

### 1.2 Secondary mechanisms (amplifying 8-block `text.bz2` from +24% to +31–32% CPU)
1. **Double thread-pool spawn/join (`src/pooled.rs`):** `Pool::new` called `block_magics(bytes, 9)` unconditionally (spawning and joining 9 threads to scan 1.19 MiB: `2.63 ms` wall on VM vs `1.33 ms` inline), before `Lent::new` spawned 9 more worker threads (18 OS threads for 8 blocks).
2. **Over-spawning past `cands.len()` + eager `ScanScratch`:** workers beyond `cands.len()` allocated `ScanScratch::default()` (~250 KiB boxed arrays) before seeing `i >= cands.len()` and exiting.
3. **Condvar broadcast (`moved.notify_all()`):** every block completion broadcast to all waiters, causing wakeups on fast OpenCells streams (e.g. `json_struct_x4`: `73.5 -> 39.8 ms` once split!).
4. **Fresh buffer sizing (`v.reserve(n)`):** all 8/8 `text.bz2` blocks expand +104–243 KiB in RLE1, forcing reallocation inside `rle::unrle_in_place` on every fresh buffer (matched `StreamDecoder`'s `n + n/16 + 64`).

---

## 2. Phase 2: Zero-CPU-Gate Runtime Fix & Held-Out Validation

Implemented in `src/pooled.rs`, `src/bwt.rs`, `src/open.rs`, and `src/lib.rs` with **zero new `unsafe`** (`src/pooled.rs` stays `#![forbid(unsafe_code)]`) and **zero CPU-specific gates** (no CPUID/vendor/family/model/brand checks):

1. **Scaled/inline finder (`block_magics`):** `scan_threads = (data.len() / (2 << 20)).clamp(1, threads.max(1))`; scans inline on the calling thread for `< 2 MiB` and uses the calling thread for stripe 0 when parallel.
2. **Candidate-bounded workers + lazy `ScanScratch`:** spawns `0` workers when `cands.is_empty()`, never exceeds `cands.len()`, and allocates `ScanScratch` only after claiming a candidate.
3. **Split condvars (`chain_cv` / `window_cv`):** workers notify `chain_cv.notify_one()` only when `i == st.base`; `take()` wakes `window_cv` only when `window_waiters > 0`.
4. **Runtime stream-property worker sizing (`plan_pool_workers`):**
   - Uses `(cands, levels)` already found by `block_magics`. A candidate is classified as a heavy `Segmented`-regime block when `level >= 4` (`tt >= 1.6 MiB`) AND `span_bits > est_rows` (`est_rows = (level * 100_000).min(span_bytes * 24)`, i.e., `> 1.0 bit/row`).
   - When heavy blocks dominate (`heavy * 4 >= cands.len() * 3`), wave-balances workers under `MAX_HEAVY_WORKERS = 6`: `waves = n.div_ceil(cap); effective = n.div_ceil(waves).clamp(1, requested)` -> `4W` on 8-block `text`/`src_rs`, `6W` on 64-block `text-x8` / 32-block `src_rs_x4` / 17-block `docs_md`, `5W` on 9-block `random`.
   - OpenCells streams (`wikidata`, `heldout_json_struct`, `heldout_json_struct_x4`), level-1 streams (`heldout_level1_rs`), and mixed streams (`heldout_mixed`) retain full `requested.min(cands.len())` workers.
5. **Per-pool runtime `WalkGate(6)` on `bwt::Segmented` (`n >= 250_000`):**
   - RAII `WalkPermit` (`Drop`-safe across unwinds) guarding `runs::fill`/`build_lf` + `walk_back_room`/`walk_segments_room` whenever `effective_workers > MAX_HEAVY_WORKERS`.
   - `None` outside `Pool` and never touched by `OpenCells` blocks or small/level-1 blocks (`gate_calls = 0` on `wikidata`, `heldout_json_struct*`, `heldout_level1_rs`; dynamically caps `heldout_mixed`'s 33 heavy blocks to `gate_peak = 6`).

### 2.1 Exactness & Runtime Classification Across All 17 Corpora (3 Diagnostic + 14 Held-Out)

From `validate_17corpora.txt` (every corpus verified byte-exact vs `libbzip2`/`StreamDecoder`, plus truncation error/prefix parity; `req_w = 9`):

| Set | Corpus | Comp B | Decoded B | Cands | Heavy | Eff W | Gate Calls | Gate Peak | Parity |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| diag | `text.bz2` | 1,191,795 | 7,937,675 | 8 | 7 | **4** | 0 | 0 | OK |
| diag | `text-x8.bz2` | 9,534,360 | 63,501,400 | 64 | 56 | **6** | 0 | 0 | OK |
| diag | `wikidata.bz2` | 11,854,933 | 209,700,196 | 431 | 0 | **9** | 0 | 0 | OK |
| held | `heldout_src_rs.bz2` | 1,247,349 | 8,247,482 | 8 | 8 | **4** | 0 | 0 | OK |
| held | `heldout_src_rs_x4.bz2` | 4,989,396 | 32,989,928 | 32 | 32 | **6** | 0 | 0 | OK |
| held | `heldout_docs_md.bz2` | 4,056,249 | 15,000,000 | 17 | 17 | **6** | 0 | 0 | OK |
| held | `heldout_py_toml.bz2` | 1,112,102 | 5,097,351 | 6 | 5 | **6** | 0 | 0 | OK |
| held | `heldout_random.bz2` | 7,231,387 | 7,200,000 | 9 | 8 | **5** | 0 | 0 | OK |
| held | `heldout_json_struct.bz2` | 326,813 | 20,687,350 | 23 | 0 | **9** | 0 | 0 | OK |
| held | `heldout_json_struct_x4.bz2` | 1,307,252 | 82,749,400 | 92 | 0 | **9** | 0 | 0 | OK |
| held | `heldout_level1_rs.bz2` | 1,570,411 | 8,247,482 | 69 | 0 | **9** | 0 | 0 | OK |
| held | `heldout_mixed.bz2` | 12,861,798 | 51,134,832 | 57 | 33 | **9** | **33** | **6** | OK |
| held | `heldout_runs.bz2` | 8,126 | 5,380,000 | 1 | 0 | **1** | 0 | 0 | OK |
| held | `heldout_onebyte.bz2` | 49 | 5,000,000 | 1 | 0 | **1** | 0 | 0 | OK |
| held | `heldout_small_1/2/4blk` | 112–468 KB | 0.85–3.55 MB | 1/2/4 | 0/1/3 | **1/2/4** | 0 | 0 | OK |

### 2.2 Paired Fresh-Process A/B Validation (`bench_phase2.py`, 5 rounds, 4-vCPU Xeon VM)

Baseline (`base9`): stock `origin/master` `BzReader::parallel_in_memory_as(..., Some(9))`. Candidate (`cand9`): Phase 2 pool at `Some(9)`. Reference (`strm8`): 8W `StreamDecoder` (`BzReader::parallel_workers(..., 8, 32, k, true)`).

| Set | Corpus | Base9 ms | Cand9 ms | Cand/Base Wall | Strm8 ms | Cand/Strm Wall | Cand/Base CPU | Faults (B→C) | RSS MiB (B→C) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| diag | `text` | 48.72 | 33.99 | **0.705** | 47.49 | **0.703** | **0.718** | 16,781 → 10,508 | 55.7 → 39.4 (**-16.3**) |
| diag | `text-x8` | 181.46 | 165.72 | **0.903** | 178.24 | **0.933** | **0.895** | 30,392 → 22,352 | 126.9 → 96.2 (**-30.7**) |
| diag | `wikidata` | 174.99 | 166.55 | **0.972** | 187.58 | **0.896** | **0.957** | 14,833 → 14,860 | 69.7 → 70.0 (+0.3) |
| held | `src_rs` | 50.10 | 31.53 | **0.633** | 49.72 | **0.628** | **0.663** | 17,418 → 10,396 | 56.0 → 40.1 (**-15.9**) |
| held | `src_rs_x4` | 107.94 | 95.78 | **0.887** | 104.39 | **0.927** | **0.893** | 26,658 → 17,663 | 108.9 → 73.2 (**-35.6**) |
| held | `docs_md` | 71.71 | 62.03 | **0.860** | 72.25 | **0.899** | **0.864** | 22,518 → 16,194 | 90.0 → 65.8 (**-24.2**) |
| held | `py_toml` | 37.67 | 36.32 | **0.989** | 34.94 | 1.080 | 1.000 | 12,425 → 11,807 | 41.7 → 38.8 (-2.8) |
| held | `random` | 72.15 | 59.26 | **0.840** | 84.22 | **0.704** | **0.857** | 19,203 → 11,789 | 76.5 → 54.5 (**-22.0**) |
| held | `json_struct_x4` | 73.49 | 39.75 | **0.552** | 40.48 | 1.024 | **0.549** | 13,239 → 10,131 | 41.7 → 42.2 (+0.5) |
| held | `level1_rs` | 27.25 | 26.06 | 0.997 | 29.10 | **0.908** | **0.915** | 4,682 → 4,514 | 20.8 → 20.1 (-0.7) |
| held | `small_1/2/4blk` | 15.7–23.4 | 14.3–21.7 | **0.809–0.864** | 14.2–24.7 | **0.864–0.955** | 0.723–0.907 | lower | -0.6 |
| held | `mixed` | 164.33 | 157.81 | **0.979** | 182.49 | **0.888** | 0.990 | 30,542 → 30,666 | 129.5 → 129.7 (+0.2) |

---

## 3. Phase 3: Python Lent-Block Reader (`py-blocks`) Revisit

Built `research/composition-probes/python-lent-reader` (`_lent.abi3.so`) and `mibz2` (`_mibz2.abi3.so`, abi3-py310) against the Phase 2 pool:
- **Exactness & safety tests:** `71/71` `python-lent-reader/test_delivery.py` tests pass (exact chunks, malformed prefixes, late stream CRC, mutation, early close, GIL release, forced pool). All 9 streaming benchmark corpora verified byte-exact and chunk-boundary-exact against `libbzip2` and `mibz2.BZ2Reader`.
- **Full Rust test suite & lint:** `cargo fmt --check`, `cargo clippy --lib --tests -- -D warnings`, and `cargo test --release --lib` (**299 passed, 0 failed**).
- **Paired fresh-process Python streaming (`bench_phase3_python.py`, 5 rounds, streaming `_lent.Digest()` consumer, `VmHWM` peak RSS):**

| Set | Corpus | `py-file` 8W ms | `py-blocks` 9W ms | Wall ratio | CPU ratio | Peak RSS MiB (`py-file` → `py-blocks`) |
|---|---|---:|---:|---:|---:|---:|
| diag | `text` | 51.14 | 42.49 | **0.769** | **0.842** | 77.6 → 52.9 (**-24.8**) |
| diag | `text-x8` | 219.52 | 188.85 | **0.858** | **0.866** | 146.1 → 95.7 (**-50.5**) |
| held | `src_rs` | 57.69 | 42.03 | **0.728** | **0.794** | 85.2 → 52.6 (**-32.6**) |
| held | `src_rs_x4` | 135.31 | 108.31 | **0.799** | **0.803** | 112.6 → 89.8 (**-22.9**) |
| held | `docs_md` | 83.58 | 76.86 | **0.913** | **0.894** | 91.7 → 76.5 (**-15.2**) |
| held | `random` | 85.67 | 73.85 | **0.884** | 1.034 | 79.6 → 64.4 (**-15.3**) |
| held | `mixed` | 213.50 | 187.69 | **0.896** | **0.926** | 149.2 → 136.6 (**-12.6**) |
| diag | `wikidata` | 222.15 | 233.18 | 1.069* | 1.085* | 87.0 → 76.1 (**-10.9**) |
| held | `json_struct_x4` | 54.19 | 78.17 | 1.521* | 1.263* | 45.3 → 58.5 (+13.2) |

*\*VM caveat:* On this 4-vCPU VM, forcing `Some(9)` on `wikidata` / `json_struct_x4` oversubscribes 10 threads (9 pool workers + 1 Python consumer) onto 4 vCPUs; on the 10-core i9 where `parallel_in_memory` actually dispatches `Some(9)`, `wikidata` keeps `eff_w = 9`, `gate_calls = 0`, and already won `-9.0%` to `-10.0%` (`4.983–5.039 GB/s`) in `#3432`.

---

## 4. Next Action (Post-v0.5.33)

Do **not** merge `src/` changes until `v0.5.33` is tagged. After `v0.5.33`, qualify this change on the physical i9-10900K via a paired cooperative screen covering both `BzReader::parallel_in_memory` (Rust lent) and `py-blocks` (Python streaming) on `wikidata` (×1 / ×4), `text` (1.19 MiB), `text-x8` (9.53 MiB), `random`, and held-out `src_rs_x4` / `mixed`.
