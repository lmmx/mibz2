# Investigation C: Whole-Block Pool Extra CPU on Text & Runtime Data-Driven Routing

- **Claim:** `decoder-composition--pool-text-cpu-dispatch`
- **Branch:** `research/pool-text-cpu-dispatch` (from `origin/master` `f49c30fab`)
- **Owner direction:** Find why text is slower in the whole-block pool (`pooled.rs` / `BzReader::parallel_in_memory`). Read `pool-adaptive-dispatch` and `python-lent-reader` readbacks first: an 8 MiB size gate did not fix text in `decode_parallel`. Explain the extra CPU, then fix it or choose the route from properties seen at run time (no CPU-specific gates). Validate on held-out data. If it works, revisit the Python lent-block reader (`py-blocks`). Do not merge `src/` changes until v0.5.33 is tagged.

## 1. Phase 1 Diagnosis (Proven Before Phase 2 Edits)

Comparing `pool-adaptive-dispatch` (#3340), `python-lent-reader` (#3432), `prefix-budget-placement` (#3528), `text-walk-l3` / `text-walk-snoop` / `#1864`, and our local VM census/dissection/benchmarks (`bench_phase1.py`):

1. **Primary mechanism (both `text` 1.19 MiB / 8 blocks and `text-x8` 9.53 MiB / 64 blocks):**
   - `wikidata.bz2` (`bits/row = 0.452`, `avg r/n = 0.078`) decodes 100% of full blocks via `OpenCells` (small working set, no 3.6 MiB `tt` table, no 32-lane `prefetcht0` flood).
   - `text.bz2` and `text-x8.bz2` (`bits/row = 1.437`, `avg r/n = 0.222`) decode **100% of blocks (8/8 and 64/64) via `Segmented`** (4/8 have `r/n >= 0.21`; 4/8 in `[0.1637, 0.2027]` fail `OpenCells::within_cap`). `Segmented` inversion is **69.5%** of single-thread `text` CPU (`66.54 / 95.66 ms`).
   - Physical i9 PMU evidence (`text-walk-l3`, `text-walk-snoop`, `#1864`) established that concurrent large `Segmented` walks (`3.6 MiB` random-access `tt` + 32-lane `prefetcht0` + 128 B spatial prefetcher) peak at **6 concurrent walkers** (`93.7 GB/s`, `54.55 ms`, `0.1912` L3 misses/step) and collapse at **8+ walkers** (`72.4 GB/s`, `68.60 ms`, `0.4406` L3 misses/step — 2.30x walk L3-miss jump, +29–34% CPU for 0.996x instructions).
   - On `text-x8`, `StreamDecoder` (8W) already jumps from `353 ms` CPU / `62.6 ms` API (4W) to `671 ms` CPU / `73.7 ms` API (8W). `Pool` (`POOL_WORKERS_FROM_TEN = 9`) removes the serial scanner and puts **all 9 workers** simultaneously into `Segmented`, pushing further down the cliff (`101.5 ms` wall, `1.24x` CPU vs 8W stream). On 8-block `text.bz2`, `StreamDecoder`'s serial scanner staggers block launches (~5–6 simultaneous walks), whereas `Pool` launches all 8 blocks into `Segmented` simultaneously (`1.31–1.32x` CPU).
   - On our 4-vCPU / 45 MiB L3 VM (max 4 concurrent walkers, `14.4 MiB << 45 MiB` L3), `9W_pool_vs_8W_stream` on `text-x8` has **0.980x CPU and 0.930x wall** (and `1W_pool_vs_1W_stream` has **0.971x CPU**), decisively ruling out single-worker algorithmic overhead or false candidates (`false = 0`) as the +24% CPU cause.

2. **Secondary mechanisms (amplifying short `text` from +24% to +31–32% CPU and hurting small files):**
   - **Double thread-pool spawn/join:** `Pool::new` calls `block_magics(bytes, workers)` spawning 9 threads to scan 1.19 MiB (2.63 ms wall on VM vs 1.33 ms single-threaded), then `Lent::new` spawns 9 more threads (18 OS threads for 8 blocks).
   - **Over-spawning past `cands.len()` + eager `ScanScratch` allocation:** workers beyond `cands.len()` allocate `ScanScratch::default()` (~250 KiB boxed arrays) before checking `i >= cands.len()` and exiting.
   - **Condvar broadcast (`notify_all`):** every finished block wakes all waiters on `moved`.
   - **Fresh output buffer sizing (`reserve(n)`):** all 8/8 blocks of `text.bz2` expand +104–243 KiB in RLE1, causing 100% realloc+memcpy on fresh buffers.

## 2. Frozen Phase 2 Hypothesis & Design (Zero CPU-Specific Gates)

Replace the unthrottled fixed-width pool launch in `src/pooled.rs` with a runtime data-driven pool architecture (no `unsafe`, no CPUID/model/vendor/brand gates):

1. **Scaled/inline finder (`block_magics`):** `scan_threads = (data.len() / (2 << 20)).clamp(1, threads.max(1))`; run inline on the calling thread when `scan_threads == 1`, and use the calling thread for stripe 0 when `scan_threads > 1`.
2. **Candidate-bounded workers + lazy `ScanScratch`:** spawn `0` workers when `cands.is_empty()` and never more than `cands.len()`. Only allocate `ScanScratch` once a worker claims a real candidate.
3. **Split condvars (`chain_cv` / `window_cv`):** wake only the chain thread (`notify_one`) when `i == st.base`; wake workers only when `window_waiters > 0`.
4. **Runtime stream-property worker sizing (`Pool::new`):**
   - From `(cands, levels)` already computed by `block_magics`, estimate each block's row weight `est_rows = (level * 100_000).min(span_bytes * 24)`.
   - Count heavy `Segmented`-regime blocks: `level >= 4` (`tt >= 1.6 MiB`) AND `span_bits > est_rows` (`> 1.0 bit/row`).
   - When predominantly heavy (`heavy * 4 >= cands.len() * 3`), apply wave-balanced worker sizing capped at `MAX_HEAVY_WORKERS = 6`:
     `cap = workers.min(MAX_HEAVY_WORKERS); waves = cands.len().div_ceil(cap); effective = cands.len().div_ceil(waves).min(workers);`
     (Yields 4W on 8-block `text`, 6W on 64-block `text-x8`, 5W on 9-block `random`, 6W on 17-block `docs_md`, while leaving `wikidata` and `heldout_json_struct` at full `workers = 9`!)
5. **Per-pool exact runtime `WalkGate(MAX_HEAVY_WORKERS = 6)` for large `Segmented` inversions (`n >= 250_000`):**
   - Attached via `Option<Arc<WalkGate>>` on `bwt::Segmented` (default `None` outside `Pool`, zero overhead on `OpenCells` blocks and zero overhead on `StreamDecoder`/`decode_parallel`).
   - RAII `Drop` guard around `runs::fill` + `walk_back_room` / `build_lf` + `walk_back_room` so at most 6 large `tt` tables (`>= 1 MiB`) are built/walked concurrently even on mixed streams (`heldout_mixed`) or mis-estimated streams, while non-walk stages (Huffman, `runs::front`, `unrle_in_place`, CRC) and `OpenCells` blocks run unrestricted.

## 3. Frozen Exactness, Validation, and Decision Rule

- **Exactness & safety contract:**
  - Zero new `unsafe` code (`src/pooled.rs` remains `#![forbid(unsafe_code)]`).
  - Full `cargo test --release` passes (including all `pooled::`, `read::`, `parallel::`, `open::`, `placed::` tests).
  - Byte-exact and error-exact parity against `libbzip2` (`bz2.decompress`) and `StreamDecoder` (`BzReader::parallel`) on all 3 diagnostic corpora (`wikidata`, `text`, `text-x8`), all 14 held-out corpora (`build_heldout.py`), and malformed/truncated/bit-flipped/multi-stream/empty inputs.
- **Held-out validation corpora (14 distinct corpora, never used to tune thresholds):**
  `heldout_src_rs`, `heldout_src_rs_x4`, `heldout_docs_md`, `heldout_py_toml`, `heldout_random`, `heldout_json_struct`, `heldout_json_struct_x4`, `heldout_runs`, `heldout_onebyte`, `heldout_level1_rs`, `heldout_small_1blk`, `heldout_small_2blk`, `heldout_small_4blk`, `heldout_mixed`.
- **Decision rule:**
  - **PASS & proceed to Phase 3 (`py-blocks` revisit)** if:
    1. 100% byte-exact and malformed-input parity across all tests and held-out corpora;
    2. Runtime classification cleanly separates OpenCells streams (`wikidata`, `heldout_json_struct`, `heldout_json_struct_x4`, `heldout_runs`: 0% worker reduction, 0% `WalkGate` blocks) from heavy `Segmented` streams (`text`, `text-x8`, `heldout_src_rs*`, `heldout_docs_md`, `heldout_py_toml`, `heldout_random`: wave-balanced `<= 6` workers, `WalkGate` active on `heldout_mixed` `Segmented` blocks) and level-1 (`heldout_level1_rs`: `n < 250_000`, `WalkGate` bypassed);
    3. On VM paired benchmarks (`9W` candidate pool vs `9W` baseline pool and vs `8W` `StreamDecoder`), `text` and `text-x8` and held-out heavy corpora show lower or equal wall/CPU/RSS/faults with **no regression** on `wikidata` or `heldout_json_struct_x4` (within VM noise `<= 1.02x`).
  - Note on VM vs i9: VM has 4 vCPUs / 45 MiB L3, so the i9's 20 MiB L3 / 9-core `Segmented` cliff is verified via (a) exact worker/concurrency telemetry (`effective_workers`, `peak_concurrent_segmented_walks`, `minflt`, `vmhwm_kib`) proving the pool now runs in the physically proven 4W–6W sweet spot on `text`/`text-x8`/held-out text and full 9W on `wikidata`/`heldout_json_struct`, plus (b) direct VM timing & RSS measurement across all 17 corpora, plus (c) a targeted 16 MiB L3 cachegrind check on `text.bz2`.

## 4. Phase 3: Python Lent-Block Reader Revisit

If Phase 2 passes, build and test `research/composition-probes/python-lent-reader` (`_lent.abi3.so` + `mibz2._mibz2.abi3.so`) against our updated `BzReader::parallel_in_memory` (including forced-pool `9W` cell simulating the i9's unpinned 10T/20T dispatch!), verifying all 71+ delivery/exactness/malformed/GIL/lifetime tests and benchmarking `py-blocks` vs `py-file` on `wikidata`, `text`, `text-x8`, and held-out corpora!
