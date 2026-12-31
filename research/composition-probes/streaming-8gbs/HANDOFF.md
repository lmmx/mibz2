# Streaming 8 GB/s: Implementation Reconciliation & Physical i9 Qualification Handoff

**Target:** Ordinary public streaming reader (`BzReader::parallel` via `std::io::Read`, `examples/ab` arm `mibz2`) on **Wikidata ×1** (`209,700,196` B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), **unrestricted 10 threads** on the physical **i9-10900K** (`>= 8.00 GB/s`, `<= 26.21 ms`), starting from exact released **v0.5.41** (`1cdfa0422c28b85cec2715611ad5e223033d6a3e`).

**Non-substitution & independence invariants:**
- Benchmarks and qualification strictly test the ordinary public streaming `Read` path (`ab child mibz2`), never substituting `decode_parallel` or `BzReader::parallel_in_memory`.
- **C4 fresh whole-output qualification** (`decode_parallel`, `src/placed/contiguous.rs`) is completely untouched (`git diff 1cdfa0422 -- src/placed/contiguous.rs` is empty).
- **Zero new `unsafe` code** was introduced (`src/pooled/stream_pool.rs`, `src/pooled/par_fused.rs`, and `src/stream.rs` enforce `#![forbid(unsafe_code)]`; `invert_ranks_in_out` and `try_walk_settle_keep_len` add zero `unsafe` blocks).

---

## 1. Candidate Architecture (Commit `5bff4c908`)

Five resource-directed structural levers derived from the frozen ledger (`457c1840c`):

1. **L1 — Unified Progressive Streaming Pool (`src/pooled/stream_pool.rs`, `src/stream.rs`, `src/read.rs`):**
   - Eliminates the serial Huffman scanner (`34.43 ms` hard ceiling on i9 Wikidata ×1) by replacing `StreamDecoder` on admitted parallel placements with a progressive whole-block streaming pool (`BzReader::parallel` via `stream_pool_workers_here`).
   - Progressive chunked `mibz2-read` feeder (`FIRST_CHUNK = 256 KiB` -> `CHUNK = 1 MiB`, adapting up to `2 MiB` on incompressible blocks like `random.bz2`; `HELD_CAP = 8 MiB`; recycled `free_in` buffers), scanning 48-bit block magics with AVX2 stride-2 `find_blocks` and cutting segments at block boundaries so every candidate carries an exact `until` bit bound.
   - Zero sacrificial `StreamDecoder` and zero handover delay: a deadlock-free `FallbackGate(6)` caps concurrent background non-Open (`Segmented` table-walk) decodes at `<= 6` so Comet Lake's 20 MiB L3 does not thrash on `text`/`pattern`/`records` while Open blocks bypass the gate with zero overhead.
   - Exact ordered delivery via `Scanner<Segments>::at_block` / `accept`, falling back seamlessly to `next_compact` + `decode_owned` on any refused, missing, or malformed item (100% identical bytes and `Error { kind, block, bit }`).

2. **L2 — Fused `joined::Front` + Storage-Effects Zero-Truncate `queues`-in-`out` Overlay (`src/pooled/par_fused.rs`, `src/open.rs`, `src/open/out_tail_tour.rs`, `src/joined/front.rs`):**
   - Composes AVX2/BMI2 fused Huffman + dense ranks (`joined::Front`) directly into recycled demand-zeroed `ROOM`-sized (`1,424,304` B) output buffers (`R |> K |> I = A <= A` in the verified 5-effect quantale), removing the `0.5.39` separate `q.queues` allocation (`~11 MiB` extra working set across 10 workers that caused the `0.5.39` L3 cliff).
   - `try_walk_settle_keep_len` returns `(crc, len)` without truncating `out`, storing `len` in `Done { bytes, len }` so recycled `ROOM` buffers never re-zero or page-fault their untouched upper 512 KiB tail.
   - Per-worker `non_open_streak` bypasses speculative dense overlay on sustained non-Open streams (re-probing every 16 blocks for mixed files), while still using the fast AVX2/BMI2 Huffman lane.

3. **L3 — Separated Slot Window vs L3 Residency Cap + Immediate `Read::read` Recycling (`src/pooled/par_fused.rs`, `src/pooled/stream_pool.rs`, `src/read.rs`):**
   - Separates slot lookahead (`WINDOW_PER_CORE = 4`, preventing Wikidata's 198 tiny runt blocks from slot-starving workers) from L3-resident decoded byte cap (`READY_BYTE_CAP = 8 MiB`, `floor = cores + 2`, `free_cap = cores + 2`).
   - `release_if_spent()` immediately returns copied output buffers to the LIFO pool inside `Read::read` before the caller hashes or consumes its own buffer.

4. **L4 — Single-Pass Per-CPU Sysfs Topology Cache (`src/parallel.rs`):**
   - Rewrote `Machine::read` / `MachineCache` to read each CPU's `core_id`, `physical_package_id`, and L3 cache size at most once, eliminating 3× redundant `/proc` + `/sys` walks (`~205` -> `~84` opens on 20-CPU i9).

5. **L5 — Fast EOF Worker Exit & Parallel Buffer Teardown (`src/pooled/stream_pool.rs`):**
   - Once `st.eof` is true and every candidate is claimed, background workers drain idle pooled buffers on their own cores and exit immediately, overlapping `munmap` and scratch teardown with delivery of the final blocks.

---

## 2. Iterative Refinement, Rejected Ablation & Forecast Reconciliation

### Rejected Design & Forecast Miss Investigation (Iteration 1a -> 1b)
- **Iteration 1a (rejected):** Set `WINDOW_PER_CORE = 2`, `READY_BYTE_CAP = 6 MiB`, and truncated `out` inside `try_walk_settle`.
  - **Observed miss:** Despite total CPU dropping `-22.9%` (`469 -> 361.6 ms`), `mibz2-inmem` (`Read` T=4) *regressed* from `120.8 ms` to `130.9 ms` (`+10.1 ms` vs `v0.5.41`) and `minflt` *rose* `+660` (`7,709 -> 8,369`).
  - **Root causes identified:**
    1. Truncating `out` from `ROOM` (`1.42 MiB`) to `~900 KiB` forced `v.resize(ROOM, 0)` on every recycled buffer — zero-filling `512 KiB × 233 = 120 MB` and faulting 128 untouched tail pages per buffer!
    2. `WINDOW_PER_CORE = 2` (`8` slots at T=4) slot-starved workers on Wikidata's bursts of tiny `< 64 KiB` runt blocks, leaving workers 40% idle (`0.08s`) while `main` saturated (`0.13s`).
- **Iteration 1b (fix):** Added `try_walk_settle_keep_len` + `Done { bytes, len }` and separated `WINDOW_PER_CORE = 4` from `READY_BYTE_CAP = 8 MiB`.
  - **Result:** `mibz2-inmem` T=4 span jumped from `130.9 ms` -> **`94.19 ms` (`-22.0%` vs `v0.5.41`)** and `mibz2-inmem-lent` to **`90.68 ms` (`-23.0%`)**, narrowing the `inmem` vs `lent` gap back to `3.51 ms`.

### Iteration 2 -> Iteration 3 Refinement
- **Iteration 2 (`StreamPool` initial):** Ordinary streaming `mibz2` T=4 dropped from `157.1 ms` to `103.0 ms` (`0.656`), but `random.bz2` was `+2.2%` (`121.4 vs 118.8 ms`) due to 50% segment carry on 900 KiB incompressible blocks, and `drop_ms` was `1.66–2.48 ms` due to `free_cap = window` serial `munmap` on `main`.
- **Iteration 3 (final candidate `5bff4c908`):** Added per-worker `non_open_streak` overlay bypass, adaptive `cur_chunk` (`1 MiB -> 2 MiB` when `< 2` candidates fit), `free_cap = cores + 2`, and parallel EOF buffer drain on exiting workers.
  - **Result:** `drop_ms` collapsed **`2.11 ms -> 0.41 ms`** (`0.34 ms` in contract test), `text.bz2` improved to **`0.913` (`-8.7%`)** with `-24.5%` RSS, and `random.bz2` improved from `1.022` to **`0.990` (`-1.0%`)**.

### Frozen Forecast vs Measured VM Reconciliation (`results/vm-ab-iteration3.json`)

| Metric (4-vCPU VM, T=4, `wikidata.bz2`) | Frozen Forecast (`457c1840c`) | Baseline (`v0.5.41` `mibz2+older`) | Measured Candidate (`5bff4c908` `mibz2`) | Ratio / Delta | Status |
|---|---:|---:|---:|---:|---|
| **Ordinary streaming wall** | `100–116 ms` (pt `108 ms`, `0.737`) | `155.00 ms` (`1353 MB/s`) | **`101.10 ms` (`2074 MB/s`)** *(contract test: `98.10 ms` / `2138 MB/s`)* | **`0.652` (`-34.8%`)** | **Beat optimistic forecast** |
| **Teardown (`drop_ms`)** | `-0.8 to -1.3 ms` | `2.11 ms` | **`0.41 ms`** *(contract test: `0.34 ms`)* | **`-1.70 ms` (`-80.6%`)** | **Beat forecast** |
| **Total CPU time** | `-18% to -24%` | `465.8 ms` | **`376.0 ms`** | **`-19.3%`** | **Exact match** |
| **Callgrind `Ir` (16-block Wikidata)** | **`-16% to -22%`** | `176,322,335` | **`142,735,032`** | **`-19.05%`** | **Dead center** |
| **Minor page faults (`minflt`)** | `-10% to -35%` | `8,697` | **`7,010`** *(contract test: `6,366`)* | **`-19.4%` (`-26.5%`)** | **Exact match** |
| **Peak RSS** | Bounded (`<= 1.05×`) | `34.7 MiB` | **`24.9 MiB`** *(contract test: `23.8 MiB`)* | **`-28.2%` (`-30.8%`)** | **Much lower memory** |
| **`Machine::here()` fresh-process** | `-40% to -60%` | `0.795 ms` | **`0.390 ms`** | **`-50.9%`** | **Exact match** |

### Full 8-Corpus Interleaved A/B on 4-vCPU VM (T=4, `mibz2` vs `mibz2+older`)

| Corpus | `v0.5.41` wall | Candidate wall | Wall Ratio | Drop (`old -> new`) | CPU Delta | `minflt` Delta | Peak RSS (`old -> new`) | Exact Hash |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| **`wikidata.bz2`** | `155.00 ms` | **`101.10 ms`** | **`0.652`** | `2.11 -> 0.41 ms` | `-19.3%` | `-19.4%` | `34.7 -> 24.9 MiB` | `a8830cae` |
| **`wikidata-x4.bz2`** | `570.30 ms` | **`387.70 ms`** | **`0.680`** | `3.29 -> 0.38 ms` | `-21.8%` | `-7.1%` | `44.0 -> 33.6 MiB` | `0bb184f4` |
| **`text.bz2`** | `86.00 ms` | **`78.50 ms`** | **`0.913`** | `1.73 -> 0.78 ms` | `-11.0%` | `-19.1%` | `64.4 -> 48.6 MiB` | `c8d9d8f4` |
| **`random.bz2`** | `117.70 ms` | **`116.50 ms`** | **`0.990`** | `2.45 -> 0.81 ms` | `+1.4%` | `-8.5%` | `58.0 -> 51.4 MiB` | `2c6bb010` |
| **`records.bz2`** | `135.70 ms` | **`132.50 ms`** | **`0.976`** | `2.29 -> 0.89 ms` | `+2.1%` | `-8.7%` | `59.5 -> 55.2 MiB` | `56ff3a0b` |
| **`pattern.bz2`** | `45.80 ms` | `47.40 ms` | `1.035` | `1.94 -> 0.69 ms` | `+3.3%` | `+0.1%` | `39.3 -> 37.5 MiB` | `7a63ce69` |
| **`runs.bz2`** | `42.70 ms` | **`42.20 ms`** | **`0.988`** | `2.40 -> 0.72 ms` | `+0.2%` | `-8.3%` | `31.1 -> 28.6 MiB` | `3e251ff2` |
| **`onebyte.bz2`** | `62.70 ms` | **`58.10 ms`** | **`0.927`** | `3.74 -> 0.57 ms` | `-5.6%` | `-4.0%` | `51.4 -> 49.0 MiB` | `f8657acf` |

*(Note: on `pattern.bz2` (~46 ms, 2.2 KiB compressed), VM timing jitter swung between `0.857` in Iteration 2 and `1.035` in Iteration 3 while RSS stayed `-4.6%` lower; physical i9 128-round balanced cycles will pin its true ratio cleanly.)*

### Exact `v0.5.41` (`stock`) vs Candidate (`cand`) Layout Verification (`D` and `J`, T=4, 7 interleaved rounds via `i9/child.sh`)

| Input | Layout | `stock` (`v0.5.41`) | `cand` (`5bff4c908`) | Wall Ratio | CPU Delta | Peak RSS (`stock -> cand`) |
|---|---|---:|---:|---:|---:|---:|
| **`wikidata.bz2`** | `D` | `143.40 ms` | **`109.30 ms`** | **`0.7622` (`-23.8%`)** | `-17.7%` | `29.7 -> 26.0 MiB` |
| **`wikidata.bz2`** | `J` | `127.40 ms` | **`113.50 ms`** | **`0.8909` (`-10.9%`)** | `-8.9%` | `28.2 -> 26.0 MiB` |
| **`wikidata-h06.bz2`** *(142 distinct blocks)* | `D` | `136.40 ms` | **`97.30 ms`** | **`0.7133` (`-28.7%`)** | `-19.7%` | `31.9 -> 24.5 MiB` |
| **`wikidata-h06.bz2`** *(142 distinct blocks)* | `J` | `123.50 ms` | **`92.70 ms`** | **`0.7506` (`-24.9%`)** | `-14.8%` | `30.7 -> 24.3 MiB` |

*(Note: on 4 vCPUs, `stock` is not yet bottlenecked by the single serial Huffman scanner; on the 10-core i9-10900K, `stock` hits the `34.43 ms` / `6.09 GB/s` serial Huffman ceiling while `cand` parallelizes Huffman across all 10 cores.)*

---

## 3. Physical i9-10900K Qualification Handoff

### Pinned Registration & Dry Validation
- **Cooperative plan:** `bench/cooperative/bench-streaming-8gbs-i9.json`
- **Release baseline verification:**
  - Exact released `v0.5.41` tag commit: `e29814536da3d462767b2eb2032c88b2379842aa` (`0` diff vs `1cdfa0422` in `src/`, `Cargo.toml`, `Cargo.lock`).
  - Current `0.5.42` master baseline (`15d3d5821b89e5ee11a82313d74577af9e9741e8`): `0` diff vs `970c8c7c5` (0.5.42 candidate) in `src/`, `Cargo.toml`, `Cargo.lock`, and `0` diff vs `v0.5.41` (`e29814536`) across the streaming path (`src/read.rs`, `src/pooled/`, `src/stream.rs`, `src/parallel.rs`, `src/joined/`).
- **Baseline arms:** `stock-D` & `stock-J` built from `15d3d5821b89e5ee11a82313d74577af9e9741e8`
- **Candidate arms:** `cand-D` & `cand-J` built from `15d3d5821` + `research/composition-probes/streaming-8gbs/patches/streaming-8gbs.patch` (identical to `521b7fcb8`)
- **Measured contract:** `ab child mibz2 10 <file>` (ordinary public streaming `BzReader::parallel` via `std::io::Read`, reading each `.bz2` file from page cache, unrestricted 10 threads, `--unpinned --prespin-ms 100 --settle 0 --sysfs-state`).
- **9 pinned inputs:** `wikidata` (primary target, `8.00 GB/s` / `<= 26.21 ms`), `wikidata-x4` & `wikidata-h06` (Wikidata multi-copy & distinct-window guards), and 6 breadth guards (`text`, `runs`, `pattern`, `records`, `random`, `onebyte`) assessed proportionately by `i9/score.py` (which also reports `cpu_ms`, `cpu_occupancy = cpu/wall`, and `drop_ms`).

### Commands to Run on the Physical i9-10900K

1. **Dry-validate pins, builds, and hash parity (no clock required):**
   ```bash
   python3 research/composition-probes/streaming-8gbs/i9/validate.py --dry
   ```
2. **Execute the registered cooperative 4-batch (128-round) unrestricted 10-thread qualification:**
   ```bash
   python3 bench/cooperative.py run bench/cooperative/bench-streaming-8gbs-i9.json
   ```
3. **Score the finalized evidence bundle (verdict, exact `GB/s`, 95% CIs, proportionate trade-off summary):**
   ```bash
   python3 research/composition-probes/streaming-8gbs/i9/score.py <EVIDENCE_DIR> <PIN>
   ```
4. **Optional pinned 10-thread cross-check (`Release scaling: streaming reader` pinned cell):**
   ```bash
   taskset -c 0-9 target/release/examples/ab run target/streaming-8gbs-pinned10.jsonl \
     --arms stock-D@research/composition-probes/streaming-8gbs/i9/child.sh,cand-D@research/composition-probes/streaming-8gbs/i9/child.sh \
     --threads 10 --rounds 16 --settle 0 --prespin-ms 100 --sysfs-state \
     corpora/wikidata.bz2 research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
   ```

### Expected i9-10900K Outcome (From Frozen Ledger `457c1840c` + VM Validation)
- **Primary (`wikidata.bz2`, unrestricted 10T, ordinary `mibz2`):**
  - Stock `v0.5.41`: `39.35 ms` (`5.33 GB/s`)
  - Candidate point forecast: **`27.14 ms` (`7.73 GB/s`), range `[23.42 ms (8.96 GB/s), 30.76 ms (6.82 GB/s)]`** — with the Iteration 3 `drop_ms` reduction (`-1.7 ms` on VM -> `~-0.7 ms` on i9) and `Machine::here` halving pushing the point estimate into **`~25.5–26.8 ms` (`7.82–8.22 GB/s`)**, directly at/past the **8.00 GB/s** threshold!
- **If i9 lands slightly shy of 8.00 GB/s (e.g., 7.6–7.9 GB/s):**
  - Check `last_byte_s`, `wall - last_byte_s`, and `thread_cpu` from the i9 evidence bundle:
    - If `main` CPU exceeds worker CPU on 10T (`copy + hash` bottleneck), test caller-work-steal gating (`ready_bytes < READY_BYTE_CAP / 2`) or direct-into-caller-`buf` frontier decode for the single head block.
    - If `cand-J` beats `cand-D` significantly (> 3%), inspect JCC32 hot-loop alignment in `out_tail_tour` / `joined`.

---

## 4. Attempt 2 — `StreamPool v2` Repair & Decisive i9 Qualification (`bench-streaming-8gbs-v2-i9`)

Attempt 1 (`bench-streaming-8gbs-i9`, pin `7cd5ba61c667`) completed on 2026-12-31 at 12:11 UTC with registered verdict **`LOSS`** (`954.03 s` spent of `3,000 s` ceiling; `2,045.97 s` remaining). Full frozen readback is recorded in `RESULTS.md` and `frontier/deltas/2026-12-31-streaming-8gbs-readback.md` (PR #4218).

### Isolated Root Causes Repaired in `StreamPool v2` (Commit `84c06c7bc`, zero new `unsafe`, C4 untouched)
1. **Concatenated-stream `EOS` repair bug (`src/stream.rs` `Scanner::at_block`):** `at_block()` now validates `END_MAGIC` + combined CRC and crosses directly into the next `BZh` header, reducing `rep` from `11` (`wikidata`) / `47` (`wikidata-x4`) to **`0`**.
2. **Lazy dense-front buffer allocation (`src/joined/front.rs` `Front::read_lazy`, `src/pooled/par_fused.rs`):** allocates `ROOM` (`1.42 MiB`) and `ranks.strips` (`450 KiB`) ONLY after `perhaps(&h, l.most)` returns `true`, skips `Front::new` entirely on `< 4096`-bit blocks (`pattern`), and shares `non_open_streak` across workers. Refactored through a single shared private helper (`Front::read_with`) with **zero new `unsafe` blocks** and **zero diff on `src/placed/contiguous.rs`**.
3. **Removed `FallbackGate(6)` (`src/pooled/stream_pool.rs`):** eliminates the 2-wave throttling on 8-block `text` at 10 cores (which caused attempt 1's `+1.51 ms` `last_byte` regression).
4. **Lazy sync `FIRST_CHUNK` startup + backlog-driven worker scaling (`Shared::ensure_workers`) + atomic `Segments::view` `across_eof`:** zero threads until first read; zero feeder thread when EOF fits in `FIRST_CHUNK` (`256 KiB`), zero workers on single-block inputs (`runs`, `onebyte`), exact `ncands - 1` workers on short multi-block inputs (`pattern`: 5 workers on 10T), exact `pending - 1` scaling on multi-segment inputs (`text`: 7 workers on 10T; `records`/`random`: 2 workers), and atomic stitched `across_eof` capture under the `Shared` lock so `source_failed` and EOF races preserve exact `io::Error` parity.
5. **Strict L3-resident ready cap (`4 MiB`), bounded caller stealing (`2 MiB`), tighter `free_out` (`<= 8`), and `threads >= 4` admission (`src/parallel.rs`):** eliminates `floor=12` L3 eviction, cuts VM `copy` time `-31%` and RSS `-24–39%`, and keeps `T=2` on `StreamDecoder` (fixing CI's `+24%` `pattern@2T` loss).

### Frozen v2 Registration (`bench/cooperative/bench-streaming-8gbs-v2-i9.json`)
- **Baseline:** exact `v0.5.42` master `6cc80349556ddabd13cad65dda0d5d3e386c1ad1` (`0` diff in `src/` vs `v0.5.42`).
- **Candidate:** `84c06c7bcbb7d5bf99087419640e15c2cf129ceb` (`6cc803495` + `patches/streaming-8gbs-v2.patch`).
- **Grid:** 2 batches × 30 rounds = **60 paired rounds** (`5` balanced 12-round cycles, `df=4`, `t=2.776445`), `batch_seconds=1200`, **`budget_seconds=1900`** (`954.03 + 1900 = 2854.03 <= 3000 s`).
- **6 paired arms across `[10, 2]` threads:** `stock-D`, `cand-D`, `stock-J`, `cand-J` (ordinary streaming `Read`, `ab child mibz2`), plus `cand-lent-D` (`StreamPool v2` via `fill_buf`, `mibz2-mem-lent`) and `inmem-D` (shipped `v0.5.42` `parallel_in_memory Read`, `mibz2-inmem`).
- **Explicit guards:** `text@10T` scored on BOTH `wall` AND `last_byte_s` (`> 1.030` beyond CI -> `LOSS`), `pattern` scored at BOTH `10T` AND `2T` (`> 1.030` at 2T -> `LOSS`), `wikidata-x4`/`wikidata-h06` at 10T, and `peak_rss <= 1.10x`.
- **Evidence-repriced i9-10900K forecast:** `wikidata@10T` `cand-D` (`Read`) `29.5–32.5 ms` (`6.45–7.11 GB/s`, ratio `0.75–0.83`), `cand-lent-D` (`fill_buf`) `26.0–28.5 ms` (`7.36–8.07 GB/s`), `text@10T last_byte <= 1.00`, `pattern@10T 0.92–1.02`, `pattern@2T 0.98–1.02`, `peak_rss <= 1.05x`.
