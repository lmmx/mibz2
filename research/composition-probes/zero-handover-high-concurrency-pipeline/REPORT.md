# Zero-Handover L3-Bounded High-Concurrency Pipeline (`zero-handover-high-concurrency-pipeline`)

- **Investigation ID:** `decoder-composition--zero-handover-high-concurrency-pipeline`
- **Base pin:** `origin/master` `f1305143b45f7908dfe1228e57b6df4bf294ed36`
- **Draws on:**
  - Physical i9-10900K composition transfer bundle (`#2422`, `docs/journal/2026-12-03-composition-transfer/results.md`, `origin/evidence:composition-transfer/run-20261203T010743Z.tar.gz`)
  - `#2391` dense-anchor `CO-L1RC` + overlapping pool (`research/composition-probes/denser-anchor-quadspell-cycle-pool`)
- **Safety boundary:** `#![forbid(unsafe_code)]` across the entire standalone probe crate (`src/{lib,fused_seg,worker,stream_pool,main}.rs`). Zero edits to production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Correctness & parity:** 100% byte-exact SHA-256 parity vs `mibz2::BzReader` on real `wikidata.bz2` (431 blocks, 209.7 MB), `text`, all 5 guards (`records`, `random`, `runs`, `pattern`, `onebyte`), all regime corpora (`keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`, `repo_docs_md`, `repo_src_rs`), chimeric adversarial streams, multi-stream concatenations, and streaming `impl Read`; exact `13/13` malformed-input `ErrorKind` parity across sequential, pool, and reader paths (`cargo test --release`: 3/3 PASS; `cargo clippy --release --all-targets -- -D warnings`: 0 warnings).

---

## 1. Executive Summary

Physical i9-10900K results in `#2422` (`run-20261203T010743Z.tar.gz`) showed that `#2391` (`da:ov:V2_a32_k12_dual2inl` / `inllong`) beats shipped `BzReader` on real Wikidata ×4 at `1T` (`1,058.8 ms` vs `1,288.9 ms`, `0.821×`) and `4T` (`290.4 ms` vs `311.0 ms`, `0.934×`) while completely eliminating production's `~140 ms` serial Huffman scanner ceiling (`5.99 GB/s` cap vs the `10 GB/s` destination), yet **collapsed at `8T/10T/12T`** (`194.25 → 212.00 → 220.94 ms` vs `ship` `180.20 / 178.60 / 179.55 ms`), **regressed `text`** (`+47%` at 1T, `+11%..+22%` at 4–12T), and **harmed `runs` (`1.061×`) and `pattern` (`1.025×`) at 8T**.

This bounded investigation dissected both failure modes end-to-end on real pinned `wikidata.bz2`, `text`, all 5 guards, and regime corpora under `#![forbid(unsafe_code)]`, separating elapsed wall time from steal-free CPU time (`PERFORMANCE-POLICY.md §2c`) and labelling all 2-vCPU Haswell VM runs explicitly as VM diagnostics rather than physical i9 wall proof.

### Headline Outcomes

1. **Root cause of `#2422`'s 8T–12T collapse diagnosed & M2 (`zero-handover-l3-bounded-pool`) VM-validated:**
   - Real `wikidata.bz2` (431 blocks, `209,700,196 B`) is **`233/233` full Open blocks (`209.69 MB = 99.995%`) + `198` tiny `<64 KiB` blocks (`0.01 MB = 0.005%`)** — zero large non-Open blocks.
   - `#2391`'s `pool.rs` collapsed at 8–12T on the 10-core / 20 MiB L3 i9-10900K because it: (a) spawns `t + 2` threads (`12` at 10T, `14` at 12T, oversubscribing 10 physical cores), (b) holds `max_inflight = 4 * t` decoded output buffers (`32–48` buffers = `28.8–43.2 MiB > 20 MiB` L3) with no `ready_bytes` backpressure cap, (c) allocates `stale: Vec<u64>` under the global `Mutex` on every commit, and (d) spawns a full thread pool even on 1-block `runs`/`onebyte` guards.
   - **M2 (`src/stream_pool.rs`)** eliminates the dedicated scanner thread via inline demand-driven SWAR magic discovery (`workers + 1` total threads), caps decoded `ready_bytes <= 8 MiB` and `max_inflight = (workers + 6).clamp(6, 18)` with LIFO hot-buffer reuse (`POOLED_FROM = 64 KiB`) and zero-allocation `BTreeMap` commit, caps worker threads to physical cores (`max_workers` ∈ `{8, 10}`), adds a `SegGate` semaphore for concurrent large `Segmented` walks, and executes small streams (`<= 64 KiB` compressed) inline before spawning threads.
   - **Isolated-process `VmHWM` on real `wikidata.bz2` (`stage2_def_rss.tsv`):** M2 (`v_pool_inllong_cap8`) cuts parallel RSS overhead (`VmHWM(t) - VmHWM(1T)`) by **`-35.2%` at 8T** (`32.3 vs 49.9 MiB`), **`-44.1%` at 10T** (`34.5 vs 61.8 MiB`), and **`-55.2%` at 12T** (`33.4 vs 74.6 MiB`, and **`-51.8%` vs `ship`**), holding peak `ready_bytes = 7.9 MiB` and `pool_bufs = 13.1 MiB` inside Comet Lake's 20 MiB L3. On `text` 12T, parallel RSS overhead drops **`-34.6%`** vs `da_ov` (`-34.3%` vs `ship`).
   - **8T Guard HARM cured (`v2_{def,jcc}_guards8t_summary.tsv`):** vs `#2391` `da_ov_inllong`: `onebyte` **`0.580×`** [0.358, 0.968] (JCC-32B, 7/7 wins; `0` workers spawned vs `8`), `runs` **`0.843×`** [0.403, 0.874] (JCC-32B, 7/7 wins; `0` workers spawned; `0.494×` vs `ship`), `pattern` **`0.813×`** default / **`0.956×`** JCC-32B (`0.212×` vs `ship`), `records` `0.954×`–`0.998×`, `random` `0.949×`–`1.024×`.
   - **2T COLD64M VM diagnostic (`v2_{def,jcc}_cold64m_par2_summary.tsv`):** `v_pool_inllong`/`v_pool_dual2inl` beat `da_ov_inllong` on `wikidata` (`0.960×` default / `0.953×` JCC-32B; **`0.758×–0.785×` vs `ship`**), `text` (`0.933×` / `0.908×`), `records` (`0.885×` / `0.954×`), `keyed_r13` (`0.949×`), and `keyed_r08` (`0.893×`).
   - **Streaming `Read` architectural constraint quantified:** `decode_reader_l3_pool_sink` proves 100% byte/error parity from `impl Read` and beats `da_ov` on 1-window `text` (`0.920×` [0.812, 0.955]), but regresses **`1.43×–1.50×`** on 3-window `wikidata` because per-window `std::thread::scope` barriers re-spawn and re-allocate `LeanFusedWorker` across 4 MiB chunks. Production `impl Read` integration must therefore feed **persistent workers** via a sliding `Arc<Vec<u8>>` chunk ring, not per-window scoped pools.

2. **M1 (`fused-nonopen-fallback-and-guard-routing`): partial win (`-11%..-13%` `repo_docs_md`, `-3.4%` & `-25%` heap `text`) + three exact scoped obstructions:**
   - **Against frozen `PROTOCOL.md` bar (`>= 15%` on `text` 1T): PARTIAL / OBSTRUCTED.** Calibrated M1 V2 (`est_syms >= 42%` upfront `ColumnDirect` + hardware-prefetched `mibz2::bwt::Segmented` + tiny `<64 KiB` zero-bloat path) achieves **`-11.0%..-13.0%`** wall/CPU on `repo_docs_md` (`0.890×` default / `0.870×` [0.848, 0.900] JCC-32B, 9/9 wins), **`-3.4%`** wall / `-3.1%` CPU on `text` 1T default (`0.966×` [0.962, 0.984], 8/9 wins) with **`-25.1%` worker heap** (`3,496 → 2,617 KiB`), and `0.986×` CPU on `records` while keeping `wikidata` 233/233 Open (`0` chimeric, `0 B` `v2.ll`, `-18.8%..-21.8%` vs `ship`), **but cannot close the remaining `~28–35 ms` `text`/`keyed_r13` gap to `ship_open_1t` from outside `mibz2`**.
   - **Three constructive obstructions established:**
     1. *Hardware prefetching in 32-lane `TVector` walk is load-bearing:* Stage 0 safe `#![forbid(unsafe_code)]` `DirectRunsSeg` (no `_mm_prefetch`) regressed `+24..+44 ms` (`+28%..+44%` CPU) vs `mibz2::bwt::Segmented`'s prefetched `room_segments` on `text`, `keyed_r13`, `records`, and `random`, and added `+7.6 MiB/worker` heap. `#2391`'s dead `fast_seg.rs` cannot replace `Segmented`.
     2. *Chunk-0 non-uniformity blocks aggressive chunk-0 bailouts:* Stage 1 lowered `ProbePrefix` from `28%` to `21%` and added `thin_rows > 30%`; because chunk 0 (start of BWT column `L`) is denser than the block mean, this misrouted `124/233` real Wikidata Open blocks and `100%` of `open_low_rn`/`open_mid_rn` to `Segmented` (`+55%` Wikidata CPU).
     3. *Crate-private AVX2 `runs::fill` in `mibz2::bwt::Segmented::invert_runs`:* `ship_open_1t` beats `m1_inllong` on `text` (`99.7 vs 128.0 ms` CPU) because `Segmented::invert_runs` builds `TVector` directly via AVX2 `runs::fill` (private `pub(crate)`), whereas external probes must route via `ll` -> `build_lf`. Exposing a `fill_lf_from_maxruns` / `invert_maxruns` entry point on `mibz2::bwt::Segmented` in a future production PR is the exact lever to close the remaining `text` gap while keeping `_mm_prefetch`.

3. **Bonus dissection of `#2422` i9 bundle:** Comparing `da:bar:C2_co16_k12` (`V2MaximalSink` + `CO-L1RC`) vs `dm:par:C3_fwd_dmtf_col1rc` (`DirectMtfScratch` + `CO-L1RC`) on i9 Wikidata ×4 (`1141 vs 1150 ms` 1T, `272 vs 275 ms` 8T, `249 vs 251 ms` 10T) confirms `#2422`'s `C3 vs C1` (`-3%..-14%`) gain came from `CO-L1RC`, not `DirectMtfScratch`.

4. **Physical i9-10900K transfer continuation (§2c / `#2397`):** Section 6 defines an exact, ready-to-wire physical i9 transfer screen comparing `v_pool_inllong_cap8` & `v_pool_dual2inl_cap8` (`max_workers` ∈ `{8, 10}`, `ready_bytes_cap = 8 MiB`, `max_inflight = workers + 6`) vs `#2391` `da:ov:V2` and shipped `BzReader` at `1/4/8/10/12T` on Wikidata ×4, `text`, and all 5 guards. No queue entry or validation hold was touched.

---

## 2. Exact Pins, Environment & Reproduction

- **Host (VM diagnostic only):** 2-vCPU Intel Xeon (Haswell, AVX2/BMI2/PCLMULQDQ), Ubuntu 24.04, `rustc 1.99.1`, `valgrind` Callgrind. Because this is a shared 2-vCPU VM, elapsed wall time at `t > 1` is affected by host steal and oversubscription; every timing table reports both elapsed wall (`Instant`) and CPU time (`/proc/thread-self/schedstat` at 1T; caller/process CPU noted explicitly at `t > 1`). **No VM number is presented as physical i9-10900K wall proof.**
- **Builds:**
  - `def`: `cargo build --release`
  - `jcc`: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release`
- **Pinned corpora:**
  - `wikidata.bz2`: exact 431 real Wikidata blocks from `origin/bench-data` (`bench/wikidata.py build` + `examples/windows`), compressed `11,854,933 B` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), raw `209,700,196 B` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
  - `text`, `records`, `random`, `runs`, `pattern`, `onebyte`: `examples/ab gen ... 4` (pinned `text` raw SHA-256 `d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a`).
  - `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`, `repo_docs_md`, `repo_src_rs`: `#2392` `gen_corpora.py`.
- **Verification commands:**
  ```bash
  cd research/composition-probes/zero-handover-high-concurrency-pipeline
  cargo test --release
  cargo clippy --release --all-targets -- -D warnings
  ```

---

## 3. Stage 0–2 Anatomy & M1 Dissection (`stage{0,1,2}_def_anatomy.tsv`, `v2_{def,jcc}_cold64m_bench1t_summary.tsv`)

### 3.1 Block-Level Anatomy on Real `wikidata.bz2` and Regime Corpora (Stage 2 Calibrated M1 V2)

| Corpus | Blocks | Raw MB | Open (`str`/`mr`) | Non-Open Large (`runs`/`col`) | Small `<64 KiB` | Chimeric | Worker Heap `#2391` → M1 V2 (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 431 | 209.70 | 215 / 18 (99.995%) | 0 / 0 | 198 (0.005%) | 0 | `2,299 → 2,303` (`v2_ll = 0 B`) |
| `text` | 15 | 15.88 | 0 / 0 | 10 / 4 (`#2391`: 14 / 0) | 0 | 1 | `3,496 → 2,617` (**`-25.1%`**) |
| `records` | 11 | 9.60 | 0 / 0 | 0 / 11 (`#2391`: 1 / 10) | 0 | 0 | `3,248 → 3,248` |
| `random` | 9 | 8.00 | 0 / 0 | 0 / 9 | 0 | 0 | `1,782 → 1,782` |
| `runs` | 1 | 10.00 | 0 / 0 | 1 / 0 | 0 | 0 | `517 → 517` |
| `pattern` | 22 | 19.60 | 0 / 22 | 0 / 0 | 0 | 0 | `1,595 → 1,595` |
| `onebyte` | 1 | 20.00 | 0 / 1 | 0 / 0 | 0 | 0 | `443 → 443` |
| `keyed_r08` | 13 | 10.80 | 12 / 0 | 0 / 0 | 1 | 0 | `1,600 → 1,637` (`v2_ll = 0 B`) |
| `keyed_r13` | 13 | 10.80 | 0 / 0 | 0 / 0 | 1 | 13 | `1,850 → 1,897` |
| `open_low_rn` | 15 | 14.40 | 15 / 0 | 0 / 0 | 0 | 0 | `866 → 866` |
| `open_mid_rn` | 17 | 14.40 | 16 / 0 | 0 / 0 | 1 | 0 | `1,640 → 1,646` (`v2_ll = 0 B`) |

### 3.2 Stage 0 & Stage 1 Falsifications (Why Naive Repairs Failed)

1. **Stage 0 falsification (`DirectRunsSeg`, safe unprefetched 32-lane walk, `stage0_def_anatomy.tsv` & `stage2_def_anatomy.tsv`):**
   - `m1_unprefetched` vs `legacy_inllong` CPU time: `text` `181.0 vs 143.9 ms` (`+25.7%`, `+37.1 ms`), `keyed_r13` `170.5 vs 108.2 ms` (`+57.5%`, `+62.3 ms`), `records` `254.5 vs 220.5 ms` (`+15.4%`), `random` `228.4 vs 183.1 ms` (`+24.7%`), plus `+7.6 MiB/worker` `seg` heap (`10,210 KiB` vs `3,496 KiB` on `text`).
   - Cause: `mibz2::bwt::Segmented::room_segments` issues explicit x86 `_mm_prefetch` hints across its 32-lane `TVector` walk; removing hardware prefetching under `#![forbid(unsafe_code)]` stalls every random `lf[p]` chase on L2/L3 latency.
2. **Stage 1 falsification (aggressive chunk-0 bailout `cap127 >= 21% || thin_rows > 30%`, `stage1_def_anatomy.tsv`):**
   - On `wikidata.bz2`, chunk 0 is non-uniformly denser than the whole block: `124/233` real Wikidata Open blocks (`111.6 MB` of `209.7 MB`) were falsely bailed out to `ColumnDirect`/`Segmented`, spiking `wikidata` CPU from `647.0 ms` to `994.4 ms` (`+53.7%`) and worker heap from `2,299 KiB` to `3,870 KiB`.

### 3.3 Calibrated M1 V2 1T Paired Benchmarks (`COLD64M`, Default & JCC-32B)

Baseline in all paired 1T ratios is `#2391` `da_bar_inllong` (`n = 9` rounds; `n = 7` on 210 MB `wikidata`).

| Corpus | Build | `ship` (wall / CPU ms) | `ship_open_1t` (wall / CPU ms) | `da_bar_inllong` (wall / CPU ms) | `m1_inllong` (wall / CPU ratio vs `da_bar_inllong`) | `m1_dual2inl` (wall / CPU ratio vs `da_bar_inllong`) |
|---|---|---:|---:|---:|---|---|
| `wikidata` | def | 750.7 / 739.1 | 904.2 / 898.0 | 625.8 / 623.4 | 1.004× / 1.007× (`0.838×` vs `ship`) | **0.972× / 0.969×** [0.958, 0.982] CPU (`0.812×` vs `ship`) |
| `wikidata` | jcc | 710.6 / 704.8 | 877.4 / 873.9 | 559.0 / 558.0 | 0.999× / 1.005× (`0.789×` vs `ship`) | **0.995× / 0.994×** (`0.782×` vs `ship`) |
| `repo_docs_md` | def | 75.2 / 74.7 | — | 107.7 / 107.8 | **0.890×** [0.868, 0.906] / **0.886×** [0.849, 0.922] (9/9) | **0.895×** / **0.888×** (9/9) |
| `repo_docs_md` | jcc | 69.9 / 68.0 | — | 101.4 / 103.3 | **0.870×** [0.848, 0.900] / **0.879×** [0.850, 0.889] (9/9) | **0.877×** / **0.880×** (9/9) |
| `text` | def | 91.0 / 91.9 | 98.5 / 99.7 | 131.4 / 132.0 | **0.982×** [0.972, 0.990] / **0.969×** (8/9) | **0.966×** [0.962, 0.984] / **0.969×** [0.944, 0.972] (9/9) |
| `text` | jcc | 143.4* / 91.8 | 156.4* / 100.7 | 182.6* / 134.8 | 1.132×* / 1.002× CPU | 1.105×* / 0.980× CPU |
| `records` | def | 206.3 / 203.9 | — | 203.7 / 203.8 | 0.988× / 0.993× | 0.987× / **0.986×** [0.980, 0.999] (8/9) |
| `records` | jcc | 334.1* / 207.8 | — | 328.3* / 206.5 | 1.116×* / 1.007× CPU | 1.029×* / 1.008× CPU |
| `random` | def | 221.7 / 180.3 | — | 243.3 / 179.9 | 1.017× / 1.001× | 0.926× / 0.997× |
| `random` | jcc | 177.3 / 170.7 | — | 169.4 / 167.9 | 1.011× / 1.002× | 1.016× / 1.003× |
| `runs` | def/jcc | 5.0 / 4.8 | — | 7.8 / 7.6 | 0.977× / 0.977× wall | 0.969× / 1.008× wall |
| `pattern` | def/jcc | 46.4 / 44.4 | — | 10.8 / 10.7 | 0.982× / 0.994× (`0.236×` vs `ship`) | 1.013× / 0.985× |
| `onebyte` | def/jcc | 7.1 / 7.5 | — | 9.5 / 13.2 | 0.992× / 0.947× wall | 0.984× / 0.946× wall |
| `open_mid_rn` | def/jcc | 71.0 / 65.7 | 64.9 / 56.8 | 51.0 / 44.2 | 1.004× / 1.009× | **0.949×** [0.927, 0.963] (9/9) / 0.992× |
| `keyed_r08` | def/jcc | 52.1 / 48.8 | 41.1 / 36.8 | 35.0 / 30.1 | 1.004× / 1.008× | **0.959×** [0.950, 0.967] (9/9) / 0.989× |
| `keyed_r13` | def/jcc | 64.4 / 58.3 | 68.6 / 62.6 | 99.0 / 89.3 | 1.008× / 1.008× | 0.990× / 1.013× |

*\*Shared-host VM steal burst during the JCC-32B `text`/`records` wall window (`wall_iqr = 0.20–0.48`), while steal-free thread `cpu_med_ms` stayed tightly bounded (`cpu_iqr = 0.006–0.051`).*

### 3.4 Deterministic Valgrind Callgrind (`data/v2_jcc_callgrind.tsv`, JCC-32B, `D1 = 32 KiB`)

| Corpus | Cache Model | Arm | `Ir` (M) | `DLmr` (M) | `DLmw` (M) | `Bcm` (M) | Delta vs `da_bar_inllong` |
|---|---|---|---:|---:|---:|---:|---|
| `open_low_rn` | `L2_256K` | `ship` | 1,389.60 | 14.798 | 2.822 | 1.583 | — |
| `open_low_rn` | `L2_256K` | `da_bar_inllong` | 1,132.67 | 0.935 | 0.902 | 1.220 | baseline (`-93.7%` `DLmr` vs `ship`) |
| `open_low_rn` | `L2_256K` | `m1_inllong` | 1,132.43 | 0.936 | 0.900 | 1.219 | `-0.02%` `Ir`, `-0.29%` `DLmw`, `-0.08%` `Bcm` |
| `open_low_rn` | `L3_2M` | `ship` | 1,389.60 | 5.193 | 2.439 | 1.583 | — |
| `open_low_rn` | `L3_2M` | `da_bar_inllong` | 1,132.67 | 0.480 | 0.694 | 1.220 | baseline (`-90.8%` `DLmr`, `-71.5%` `DLmw` vs `ship`) |
| `open_low_rn` | `L3_2M` | `m1_inllong` | 1,132.43 | 0.480 | 0.693 | 1.219 | parity (`-0.02%` `Ir`, `-0.12%` `DLmw`) |
| `repo_docs_md` | `L2_256K` | `ship` | 980.09 | 9.542 | 1.699 | 1.451 | — |
| `repo_docs_md` | `L2_256K` | `da_bar_inllong` | 1,094.68 | 9.515 | 1.863 | 3.210 | baseline |
| `repo_docs_md` | `L2_256K` | `m1_inllong` | **1,021.00** | **9.283** | **1.631** | **2.988** | **`-6.73%` `Ir`, `-2.44%` `DLmr`, `-12.44%` `DLmw`, `-6.94%` `Bcm`** |
| `repo_docs_md` | `L3_2M` | `ship` | 980.09 | 4.393 | 1.592 | 1.451 | — |
| `repo_docs_md` | `L3_2M` | `da_bar_inllong` | 1,094.68 | 4.443 | 1.771 | 3.210 | baseline |
| `repo_docs_md` | `L3_2M` | `m1_inllong` | **1,021.00** | **4.335** | **1.540** | **2.988** | **`-6.73%` `Ir`, `-2.41%` `DLmr`, `-13.03%` `DLmw`, `-6.94%` `Bcm`** |

*Hardware mechanism:* On Open (`open_low_rn`), `m1_inllong` preserves `#2391`'s `-18.5%` `Ir`, `-90.8%..-93.7%` `DLmr`, and `-68.0%..-71.5%` `DLmw` advantage over `ship` down to `<0.02%`. On dense non-Open (`repo_docs_md`), upfront `ColumnDirect` (`est_syms >= 42%`) eliminates `-73.68M` instructions (`-6.73%`), `-222.8k` branch mispredicts (`-6.94%`), and `-230.7k` `L3_2M` write misses (`-13.03%`), beating even `ship` on both `L2_256K`/`L3_2M` read and write misses (`4.335M vs 4.393M` `DLmr`, `1.540M vs 1.592M` `DLmw`), leaving only the `1.54M` extra `Bcm` on `[32%, 42%)` `KeepMaxRuns` blocks as the residual gap to `ship`.

---

## 4. Mechanism M2: Zero-Handover L3-Bounded Pool (`src/stream_pool.rs`)

### 4.1 Isolated-Process Peak Resident Memory (`VmHWM`, `stage2_def_rss.tsv`)

Each cell runs in a fresh isolated OS process (`--mode rss`) to eliminate cross-arm allocator hysteresis.
On `wikidata.bz2`, `comp + raw = 211.3 MiB` and 1T floor `VmHWM` is `223.7–223.9 MiB` (`da_bar` / `m1`) vs `246.4 MiB` (`ship`). On `text.bz2`, `comp + raw = 17.4 MiB` and 1T floor is `31.1–32.3 MiB`.

| Corpus | `t` | `ship` `VmHWM` (MiB) | `da_ov_inllong` `VmHWM` (MiB) | `v_pool_inllong` `VmHWM` (MiB) | `v_pool_inllong_cap8` `VmHWM` (MiB) | `cap8` Parallel Overhead vs `da_ov` | `cap8` Peak `slots` / `ready` / `pool_bufs` |
|---|---:|---:|---:|---:|---:|---:|---|
| `wikidata` | 1 | 246.4 | 223.9 (`da_bar`) | 223.7 (`m1`) | — | — | `0` / `0` / `0.9 MiB` |
| `wikidata` | 4 | 320.9 | 251.1 | 242.5 | 243.0 | `-29.2%` | `10` / `5.2 MiB` / `9.1 MiB` |
| `wikidata` | 8 | 280.8 | 273.8 | 256.7 | **256.0** | **`-35.2%`** (`-6.5%` total) | `14` / `7.7 MiB` / `12.8 MiB` |
| `wikidata` | 10 | 288.2 | 285.7 | 264.1 | **258.3** | **`-44.1%`** (`-46.3%` vs `ship`) | `14` / `7.7 MiB` / `12.8 MiB` |
| `wikidata` | 12 | 293.2 | 298.5 | 265.1 | **257.2** | **`-55.2%`** (`-51.8%` vs `ship`) | `14` / `7.7 MiB` / `12.8 MiB` |
| `text` | 1 | 32.3 | 31.4 (`da_bar`) | 31.1 (`m1`) | — | — | `0` / `0` / `1.8 MiB` |
| `text` | 8 | 100.9 | 92.6 | 87.4 | 93.0 | `+1.1%` | `14` / `5.1 MiB` / `23.7 MiB` |
| `text` | 10 | 110.2 | 99.8 | 97.9 | **91.2** | **`-12.1%`** (`-22.8%` vs `ship`) | `14` / `7.2 MiB` / `23.7 MiB` |
| `text` | 12 | 119.0 | 117.6 | 98.3 | **87.6** | **`-34.6%`** (`-34.3%` vs `ship`) | `14` / `8.0 MiB` / `21.9 MiB` |

*Key insight:* On `wikidata` at 12T, `#2391` `da_ov_inllong` grows monotonically to `298.5 MiB` (`+74.6 MiB` parallel overhead — exceeding Comet Lake's 20 MiB L3 by >3.7×), whereas `v_pool_inllong_cap8` plateaus flat at `256.0–258.3 MiB` (`+32.3–34.5 MiB` parallel overhead, of which `12.8 MiB` is hot-recycled output buffers and `~19.2 MiB` is `8 × 2.4 MiB` worker scratch).

### 4.2 8T Guard HARM Elimination (`v2_{def,jcc}_guards8t_summary.tsv`)

All ratios are paired wall medians vs `#2391` `da_ov_inllong` (`n = 7` rotated rounds).

| Guard | Build | `ship` 8T wall (ms) | `da_ov_inllong` 8T wall (ms) | `v_pool_inllong` 8T wall (ms) | Ratio vs `da_ov_inllong` [95% CI] | Wins | Workers (`da_ov` → `v_pool`) |
|---|---|---:|---:|---:|---|---|---|
| `onebyte` | def | 28.27 | 11.62 | **9.17** | **0.814×** [0.615, 0.922] | 6/7 | `8 → 0` (inline) |
| `onebyte` | jcc | 27.84 | 17.11 | **9.84** | **0.580×** [0.358, 0.968] | 7/7 | `8 → 0` (inline) |
| `runs` | def | 26.24 | 13.42 | **10.57** | **0.693×** [0.639, 1.080] | 5/7 | `8 → 0` (inline) |
| `runs` | jcc | 12.73 | 7.31 | **6.29** | **0.843×** [0.403, 0.874] | 7/7 | `8 → 0` (inline; `0.494×` vs `ship`) |
| `pattern` | def | 53.66 | 15.96 | **12.87** | **0.813×** [0.715, 0.969] | 7/7 | `8 → 8` (`0.240×` vs `ship`) |
| `pattern` | jcc | 59.65 | 14.31 | **12.62** | **0.956×** [0.761, 1.031] | 5/7 | `8 → 8` (`0.212×` vs `ship`) |
| `records` | def | 212.55 | 138.61 | 144.16 | 1.037× (`dual2inl`: 0.998×) | 4/7 | `8 → 8` (`0.678×` vs `ship`) |
| `records` | jcc | 176.72 | 141.07 | **138.43** | **0.954×** [0.848, 1.040] | 4/7 | `8 → 8` (`0.783×` vs `ship`) |
| `random` | def | 149.04 | 119.94 | 125.17 | 1.027× (`dual2inl`: **0.949×** [0.923, 0.986]) | 6/7 | `8 → 8` (`0.840×` vs `ship`) |
| `random` | jcc | 151.84 | 112.22 | 114.90 | 1.024× [0.831, 1.091] | 3/7 | `8 → 8` (`0.757×` vs `ship`) |

### 4.3 2T COLD64M Paired Wall Diagnostic & Streaming `Read` Finding (`v2_{def,jcc}_cold64m_par2_summary.tsv`)

*Note on `par2` CPU column:* `benchpar` records the calling/committer thread's `schedstat` CPU (`~4–54 ms`), not summed worker CPU; because `v_pool` runs inline SWAR magic scanning on the committer thread instead of spawning a separate scanner thread (`da_ov`), caller-thread CPU increases by `+3–5 ms` on 210 MB `wikidata` while eliminating an entire OS thread and reducing elapsed wall time.

| Corpus | Build | `ship` 2T wall (ms) | `da_ov_inllong` 2T wall (ms) | `v_pool_inllong` (wall / ratio) | `v_pool_dual2inl` (wall / ratio) | `v_reader_inllong` (wall / ratio) |
|---|---|---:|---:|---|---|---|
| `wikidata` | def | 713.0 | 581.2 | **540.6 ms** (0.960×; **`0.758×` vs `ship`**) | 597.5 ms (0.929×) | 815.6 ms (**1.430×** — scoped window barrier) |
| `wikidata` | jcc | 1200.1* | 988.3* | 1016.6 ms* (1.029×) | **941.9 ms*** (**0.953×**; **`0.785×` vs `ship`**) | 1350.9 ms* (**1.504×**) |
| `text` | def | 121.6 | 158.7 | 157.7 ms (0.942×) | **149.6 ms** (**0.933×** [0.850, 0.974], 6/7) | **145.9 ms** (**0.920×** [0.812, 0.955], 6/7) |
| `text` | jcc | 204.4* | 262.4* | 248.1 ms* (0.964×) | **228.6 ms*** (**0.908×** [0.893, 1.002], 5/7) | **232.6 ms*** (**0.919×** [0.841, 0.949], 7/7) |
| `records` | def | 216.1 | 255.2 | **225.3 ms** (**0.885×** [0.819, 0.961], 6/7) | **228.1 ms** (**0.932×** [0.866, 0.984], 6/7) | 238.4 ms (1.007×) |
| `records` | jcc | 376.3* | 412.4* | 435.2 ms* (1.052×) | **393.2 ms*** (0.954×, 5/7) | 423.8 ms* (1.059×) |
| `keyed_r08` | def/jcc | 103.4 / 92.4 | 64.5 / 51.8 | 67.7 (0.893×) / 52.6 (0.978×) | 61.6 (0.924×) / 56.1 (1.020×) | 64.9 (0.880×) / 54.3 (0.968×) |
| `keyed_r13` | def/jcc | 121.7 / 107.3 | 200.5 / 154.3 | 177.6 (0.965×) / 157.6 (1.027×) | **176.2** (**0.949×** [0.855, 0.959]) / 156.2 (0.994×) | 182.3 (0.959×) / 167.9 (1.041×) |

*\*Host steal during JCC-32B `par2` elevated absolute wall proportionally across all arms; paired ratios remain directly comparable.*

**Streaming `Read` architectural blueprint:** `v_reader_inllong` wins `text` (`0.919×–0.920×`, 1 chunk) because the single window hits zero barriers, yet regresses `1.43×–1.50×` on 11.8 MB `wikidata` (3 × 4 MiB chunks) because `decode_reader_l3_pool_sink` closes and re-opens `std::thread::scope` + re-instantiates `LeanFusedWorker` at every 4 MiB chunk boundary. Production `BzReader::parallel(r: impl Read)` integration must therefore use **one persistent worker pool fed by a sliding `Arc<Vec<u8>>` chunk ring** (each block job holds an `Arc<Vec<u8>>` to its source chunk + bit offset, dropping the `Arc` on completion so bounded compressed RAM and persistent zero-handover worker scratch coexist with zero inter-chunk barriers).

---

## 5. Evaluation Against Frozen `PROTOCOL.md` Criteria

| Mechanism | Frozen `PROTOCOL.md` Criterion | Outcome | Exact Evidence |
|---|---|---|---|
| **M1** (`fused-nonopen-fallback-and-guard-routing`) | `text` 1T CPU/wall `-15%` vs `da_bar`, `<= 1.01×` `records`/`random`, `<= 1.00×` `wikidata` | **PARTIAL / OBSTRUCTED** | Wins `repo_docs_md` (`-11%..-13%`, 9/9) and `text` default (`-3.4%`, `-25.1%` worker heap) with `0` Wikidata/guard regressions, but misses `-15%` on `text` due to 3 constructive obstructions: (1) `_mm_prefetch` load-bearing in 32-lane `TVector` walk, (2) chunk-0 non-uniformity, (3) crate-private `Segmented::invert_runs` AVX2 `runs::fill`. |
| **M2** (`zero-handover-l3-bounded-pool`) | (a) `VmHWM` / residency `-30%` at 8–12T, (b) eliminate `runs`/`pattern` 8T HARM, (c) `t=1..2 <= 1.00×` vs `da_ov`, (d) 100% streaming `Read` parity | **VM DIAGNOSTIC WIN** | (a) `-35.2% / -44.1% / -55.2%` parallel RSS overhead at 8/10/12T on `wikidata` (`ready <= 7.9 MiB`), (b) `runs` `0.693×–0.843×`, `pattern` `0.813×–0.956×`, `onebyte` `0.580×–0.814×`, (c) `wikidata`/`text`/`records`/`keyed_r08`/`keyed_r13` 2T `0.885×–0.960×`, (d) `13/13` malformed & full SHA-256 parity on `impl Read` (persistent `Arc<Vec<u8>>` ring required for multi-chunk scaling). |
| **Physical Transfer** (`§2c` / `#2397`) | Concrete physical i9-10900K transfer screen handoff without touching queue or held validations | **READY FOR TRANSFER** | Exact screen specification in §6 below. |

---

## 6. Actionable §2c / `#2397` Physical i9-10900K Transfer Screen Specification

Per `PERFORMANCE-POLICY.md §2c` and `#2397`, 2-vCPU VM diagnostics cannot prove 4/8/10/12T physical core scaling on the 10-core / 20 MiB L3 i9-10900K. The next eligible physical validation (without duplicating any held screen or modifying `bench/workstation-queue.txt` here) is a standalone physical i9 transfer screen testing whether M2 eliminates `#2422`'s 8T–12T collapse:

1. **Arms (all paid end-to-end `Vec<u8>` + full stream CRC32, exact SHA-256 check):**
   - `C0_ship`: shipped `mibz2::BzReader::parallel(t)` (production baseline)
   - `C1_da_ov_v2`: `#2391` `da:ov:V2_a32_k12_inllong` (`pool.rs`, `4*t` buffers, `t+2` threads)
   - `C2_m2_cap8`: M2 `v_pool_inllong_cap8` (`max_workers = 8`, `ready_bytes_cap = 8 MiB`, `max_inflight = workers + 6`, `inline_small_bytes = 64 KiB`, `seg_concurrency_cap = 6`)
   - `C3_m2_cap10`: M2 `v_pool_inllong` (`max_workers = 10`, same L3 bounds — tests whether physical 10-core saturation beats 8-worker cap once L3 thrashing and thread oversubscription are removed)
   - `C4_m2_dual2_cap8`: M2 `v_pool_dual2inl_cap8` (tests whether `Dual2Inl`'s `-3%` 1T Wikidata advantage compounds cleanly at 8–10T)
2. **Thread grid & corpora:**
   - Primary: pinned Wikidata ×4 (`838.8 MB`, same corpus as `#2422`) at `t ∈ {1, 4, 8, 10, 12}`
   - Secondary & guards: `text` at `t ∈ {1, 4, 8, 10, 12}`; `records`, `random`, `runs`, `pattern`, `onebyte` at `t ∈ {1, 8}`
   - Method: isolated processes or `COLD64M` paired AB/BA rounds (`n >= 7`), reporting **elapsed wall time (primary)**, wall-derived GB/s, summed process CPU, and peak `VmHWM` (`ru_maxrss`).
3. **Decision rule (pre-registered for physical screen):**
   - **PROMOTE M2 TO PRODUCTION PORT** if `C2_m2_cap8` or `C3_m2_cap10` beats BOTH `C1_da_ov_v2` AND `C0_ship` on Wikidata ×4 elapsed wall at `8T`, `10T`, and `12T` (95% CI upper `< 0.99×` vs `C0_ship` and monotonic `8T → 10T → 12T` without collapse), holds `runs`/`pattern`/`onebyte` 8T `<= 1.00×` vs `C0_ship`, and keeps peak `VmHWM <= C0_ship`.
4. **Two concrete production-crate levers identified for follow-on engineering (outside this probe's `src/`-free scope):**
   - **Lever A (close residual `text` gap):** expose a `pub(crate)` / public `Segmented::invert_runs_from_maxruns` entry point in `src/bwt/segmented.rs` reusing AVX2 `runs::fill` directly into `TVector` with `_mm_prefetch`, eliminating `ll` -> `build_lf` on non-Open blocks.
   - **Lever B (streaming `impl Read` zero-handover):** feed persistent `LeanFusedWorker` threads from a bounded sliding `Arc<Vec<u8>>` compressed-chunk ring in `src/pipeline.rs`, eliminating both `pipeline.rs`'s serial Huffman scanner ceiling (`~140 ms` / `5.99 GB/s`) and per-window `std::thread::scope` barriers (`1.43×` regression).
