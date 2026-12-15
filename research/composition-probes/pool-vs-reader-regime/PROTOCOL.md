# Protocol: Resolving the Archived Pool vs Public BzReader Discrepancy under Flat Spelling and Absorbing-Sentinel Ordering

Investigation: `decoder-composition--pool-vs-reader-regime`
Mechanism: `pool-vs-bzreader-spelling-ordering-regime`
Base commit: `1f7a547d533a` (`origin/master`)
Draws on:
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1013-independent-tour.md`
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1029-inverse-real-reader.md`
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1037-independent-spelling.md`

## 1. Question

Two Persistent discoveries—absorbing-sentinel batched ordering (`Tour`, 96 anchors × 8 lanes) and immediate flat spelling (`Flat`, 512 KiB append-only tape eliminating Open's expression store and dictionary hashing)—yield consistent 7–14% fully paid wall speedups across 1, 3, and 9 workers in the archived `pooled-division` decoder (`src/pooled.rs`). Yet in PR #3061 (`sentinel-tour-paid`), the same `Tour` mechanism dropped from `0.9126` wall (`0.9115` CPU) on calling-thread `Seq` to `0.9939` wall (`1.0078` CPU, bimodal 630–823 ms even on Stock) at `BzReader` 3 lazy workers (`W3`) and `0.9761` wall (`0.9382` CPU, `1.1079` RSS) at `BzReader` 8 workers (`D8`).

This investigation discriminates **why** the `pooled-division` vs public `BzReader` discrepancy occurs and whether immediate flat spelling (`Flat`) and absorbing-sentinel ordering (`Tour`) alter worker contention, cache residency, or the preferred concurrency regime.

## 2. Frozen Hypotheses and Falsifiers

- **H1 (Serial scanner / pipeline-balance saturation):** In `BzReader`, one serial scanner thread parses Huffman + MTF/RLE2 for all blocks while `W` workers decode in parallel. When `W` reaches the point where workers finish blocks faster than the scanner supplies them (or where `W+3` threads oversubscribe physical cores), worker-side Open speedups reduce worker CPU but convert into worker idle/wait time rather than wall time. In `pooled.rs`, all `W` workers scan and decode in parallel, so worker-side speedups pass directly to wall time.
  - *Falsifier / Confirmation:* Confirmed if `F`/`T`/`FT` cut summed worker CPU (`worker_exec_ms`) by `>= 5%` in `BzReader` while wall gain is `< 50%` of the `Seq`/`Pooled` percentage gain, with scanner occupancy or worker wait absorbing the saved CPU.
- **H2 (Per-worker working-set / in-flight window cache residency):** `Tour` retains up to 2.2 MB/worker across 96 segment vectors, whereas `Flat` retains 512 KiB/worker (eliminating Open's expression store & dedup caches) and `Stock` retains 80 KiB/worker (`lanes.rs`) plus expression store. `BzReader` also holds up to `4 * W` in-flight `syms` + `out` buffers (`slots = 4*W`), whereas `pooled.rs` holds only `W` thread-local `syms` buffers.
  - *Falsifier / Confirmation:* Confirmed if (a) `F` (512 KiB, no 96-Vec heap) preserves a strictly better wall/CPU ratio and lower peak RSS (`<= 1.02x C`) on `BzReader` than `T`, or (b) shrinking `BzReader` `slots` from `4*W` to `1*W`/`2*W` improves `C`/`T` wall or CPU by `>= 3%` and cuts peak RSS by `>= 15%`.
- **H3 (Thread oversubscription, handover & synchronization contention):** `BzReader` runs `W + 3` threads (`mibz2-read` feeder + serial `scanner` + `W` workers + caller) vs `pooled.rs`'s `W + 1` threads (`W` workers + caller), transferring ~900 KiB `syms` and ~900 KiB `out` buffers across mutex+condvars per block.
  - *Falsifier / Confirmation:* Confirmed if `BzReader` total CPU (`user+sys` and `/proc/self/schedstat` `exec_ns`) exceeds `Seq` and `Pooled` by `>= 15%`, accompanied by elevated `run_delay_ns` (OS runqueue contention), `ru_stime`, `minflt`, or `nvcsw`/`nivcsw`, and explains the bimodal `W3` swings.
- **H4 (Regime / crossover shift):** Measure whether `F`, `T`, or `FT` changes the preferred concurrency regime (`W`) or the wall/CPU/RSS crossover between `BzReader` and `pooled.rs`.

## 3. Exactness, Build, and Input Contract

- **Production tree untouched:** No files under `src/` are modified in the repository. All overlays are applied to a private build directory under `target/pool-vs-reader-regime/`.
- **Compiler & flags:** `rustc` from `rust-toolchain.toml`, `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat`, generic x86-64 target with runtime SIMD detection, `--cfg 'feature="pooled-division"'`, `#![forbid(unsafe_code)]` in all overlay and driver code.
- **Five matched arms across three binaries:**
  - `S`: Unmodified `origin/master` (`stock` binary).
  - `C`: Unmodified `endpoint.rs` (`ExprStore`) + stock 4-lane `lanes.rs` (`expr` binary, Tour off).
  - `T`: Unmodified `endpoint.rs` (`ExprStore`) + 96-anchor 8-lane `sentinel.rs` (`expr` binary, Tour on).
  - `F`: Immediate flat spelling (`512 KiB + 32 B` tape, no `ExprStore`/hashing/stack; `slot[8]` terminal byte on `LONG`; exact `Segmented` fallback on tape overrun) + stock 4-lane `lanes.rs` (`flat` binary, Tour off).
  - `FT`: Immediate flat spelling + 96-anchor 8-lane `sentinel.rs` (`flat` binary, Tour on).
- **Pinned corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 bytes, 431 blocks, 209,700,196 raw bytes). Timed workload: 4 concatenated resident copies (`×4`, 1,724 blocks, 838,800,784 decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).
- **Exactness gate (before timing):**
  1. Full byte-for-byte comparison against Python `bz2` (`wikidata.raw`) on all 5 arms (`S, C, F, T, FT`) × `{seq, bz_w3, pool_w3}` on full ×4 Wikidata.
  2. Unit & adversarial parity suite: empty/short/long words, `LONG` boundary crossing in `lanes.rs` / `emit` / `sentinel.rs`, forced `Flat` 512 KiB tape overrun falling back cleanly to `Segmented`, truncated/corrupted CRC streams matching `S` error behaviour identically.
- **Measurement contract:**
  - Untimed warmup pass then timed pass inside a fresh process per trial, comparing the timed pass's byte count, block count, and ordered fold against the warmup pass.
  - Metrics per trial (zero hot-loop perturbation): `wall_ms` (`Instant`), process `utime`/`stime` ticks, `/proc/self/schedstat` `exec_ms` and `run_delay_ms`, `VmHWM` peak RSS (KiB), `minflt`, `nvcsw`, `nivcsw`, Open/Tour/Flat/fallback engagement counts, and peak retained tape bytes.
  - Balanced randomized paired rounds (`seed = 2026121203`), arm order rotated/shuffled per round per route; paired ratios reported with medians and empirical order-statistic intervals.
  - Separate diagnostic pass (never mixed with timed wall numbers): per-thread `/proc/self/task/*/schedstat` (`exec_ms`, `run_delay_ms`) + `mibz2 --features trace` (`SlotWait`, `JobRecv`, `DecodeStart..DecodeEnd`) for `bz_w1/w2/w3/w8` and `pool_w1/w2/w3/w8`.
- **Host & budget caveat:** Runs on a 2-vCPU Xeon VM (`nproc = 2`). VM wall timings serve as a mechanism screen and diagnostic; no i9 wall projection or production adoption is claimed without physical i9 confirmation. Finite budget: `<= 20 min` total VM compute across build, exactness checks, Grid 1 (concurrency regime × 5 arms), Grid 2 (window sweep), and per-thread attribution.
