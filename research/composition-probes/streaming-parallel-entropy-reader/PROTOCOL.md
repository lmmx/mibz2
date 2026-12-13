# Protocol: Paid Streaming Parallel-Discovery Hybrid `BzReader` Architectures

- **Investigation:** `decoder-composition--streaming-parallel-entropy-reader`
- **Mechanisms:** `streaming-sliding-window-multiscan-reader`, `streaming-fused-phase-gated-hybrid-pool`
- **Base commit (`origin/master`):** `c3d012bb5`
- **Provenance (`--draws-on`):**
  - `research/composition-probes/tour-release` (PR #3097, `2026-12-12-1607-physical-issue.md`, i9-10900K)
  - `research/composition-probes/pool-vs-reader-regime` (PR #3070)
  - `research/composition-probes/flat-spelling-tour-factorial` (PR #3072)
  - `research/parallel-bitstream-scan`
- **Code & safety invariant:** `#![forbid(unsafe_code)]` across 100% of newly written modules (`stream_discovery.rs`, `multi_scan.rs`, `stream_fused.rs`, `flat_arena.rs`, `sentinel.rs`, `thread_stats.rs`). Zero edits to repository `src/`, root `Cargo.toml`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. All binaries compile into isolated scratch directory `target/streaming-parallel-entropy-reader/` using Rust `1.99.1` (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, generic x86-64 with production runtime SIMD detection).
- **Finite budget:** `<= 2.5` active hours on the local 2-vCPU Xeon VM; `0` workstation runs; `0` new spend.
- **Frozen:** before compiling or executing any timed measurement.

---

## 1. Research Problem & Context

PR #3097 (`2026-12-12-1607-physical-issue.md`) measured sentinel touring (`Tour`) inside 8-worker public `BzReader` (32 slots) on the physical i9-10900K (Wikidata ×4, 1,724 blocks, 838,800,784 decoded bytes):
- With **live serial scanning**, `Tour` saved **145 core-ms** of worker CPU (`1335 -> 1195 core-ms`), yet moved elapsed wall by only **1.27 ms** (`157.12 -> 155.65 ms`).
- With **supplied symbols** (no scanner work), `Tour` saved **115 core-ms** and **14.97 ms** elapsed (`143.65 -> 128.57 ms`) — an **11.8×** larger wall saving.
- Trace attribution located the cause: `BzReader`'s single serial `Scanner` thread burned **151.37 ms** CPU (97.3% of wall), causing worker empty-queue `JobRecv` wait to rise **+137.19 worker-ms** (`+103.16 worker-ms` with no issued job left to claim; `171–228 worker-ms` total empty overlap during live tour).
- PR #3070 and #3072 further proved that composing immediate flat spelling with sentinel touring (`Flat + Tour`, `FT`) delivers an even larger super-additive worker CPU reduction (`-7.4%..-10.1%` vs unmodified stock), pushing `BzReader`'s serial-scanner crossover $W^* = T_{\text{work}}/T_{\text{scan}}$ down to `~6.4` workers.
- Archived whole-slice `pooled.rs` (`decode_pooled_with`) removes the single serial scanner, **but is not a drop-in public `BzReader` replacement**: it requires the full compressed `&[u8]` slice up front (breaking streaming `impl Read`), executes a synchronous whole-file `block_magics` barrier before block 0 starts, holds `4*W` (`36`) unread decoded output buffers with no `READY_BYTES` cap (`1.50×` RSS at 10T on i9), and lets all `W` workers invert BWT simultaneously (`+29.7 core-ms/active-decoder` LLC contention + super-additive `+cap6+write` DRAM stalls).

**Question:** Without an oracle and without duplicating Persistent I's intra-selector bit-composition / pending-word seam work, how do **three paid streaming `impl Read` + `BufRead` parallel-discovery architectures** compare against shipped `BzReader` (`BZ`) and whole-slice `pooled.rs` (`P`) across `{Stock C, Tour T, Flat+Tour FT}` on:
1. Total paid discovery, header pre-filtering, tail-carry, and bit-chain reconciliation CPU tax;
2. Elimination of worker empty-queue starvation and conversion of `T` / `FT` worker CPU savings into pipeline throughput;
3. Elimination of cross-core `Vec<u16>` handover traffic, minor page faults (`minflt`), kernel CPU (`ru_stime`), and peak RSS (`VmHWM`);
4. 100% byte-exact output and malformed-input error parity (including prefix bytes delivered before error).

---

## 2. Architectures & Mechanisms Under Test

All streaming architectures (`BZ`, `MS`, `SF`, `SFG`) accept an arbitrary `R: std::io::Read + Send + 'static` and deliver ordered decoded bytes via zero-copy block lending (`BufRead`-compatible block slice callback), paying 100% of I/O chunk reading, boundary discovery, header pre-filtering, speculative scanning, bit-chain reconciliation, CRC verification, and ordered delivery.

### Shared Streaming Discovery Engine (`stream_discovery.rs`, `#![forbid(unsafe_code)]`)
- **`F4_block_only` stride-4 finder:** 32-pattern `BLOCK_MAGIC`-only 8 KiB L1d bitset (`[u64; 1024]`) over `as_chunks::<32>()` with outlined `#[cold] #[inline(never)]` 48-bit confirmation. Removing `END_MAGIC` from the bitset (since `END_MAGIC` is checked directly at `bit == prev_block.end` by the bit-chain reconciler, never needed as a speculative start!) halves the per-probe false-hit rate from `64/65536` (`0.0977%`) to `32/65536` (`0.0488%`) relative to `pooled.rs::find_blocks`.
- **Incremental sliding `Arc<Vec<u8>>` window (`CHUNK = 2 MiB` default; swept across `512 KiB / 1 MiB / 2 MiB / 4 MiB`):** reads compressed chunks incrementally from `impl Read` into a bounded recycled chunk buffer pool (`<= 4` buffers), runs `F4_block_only`, dispatches all candidates `b_0 .. b_{k-2}` immediately (zero whole-file pre-pass), and carries only the trailing suffix from `(b_{k-1} / 8).saturating_sub(4)` (`~14 KiB` avg = `< 0.7%` of Wikidata compressed bytes) into the next window so stream headers `BZh[1-9]` before `b_{k-1}` stay intact. If a non-EOF chunk contains `< 2` candidates, it grows up to `MAX_ITEM = 64 MiB` (falling back to exact serial `Scanner` if still `< 2`).
- **Cheap `< 30 ns` header pre-filter (`prefilter_block_header`):** validates 48-bit `BLOCK_MAGIC`, `randomized == 0`, `orig_ptr <= 10 + 900_000`, `sym_in_use_16 != 0`, `n_groups in 2..=6`, and `n_sel in 1..=18002` before touching `ScanScratch` or building `6 × 4 KiB` Huffman tables.
- **Exact streaming bit-chain reconciler + exact serial fallback:** tracks stream state (`Header | Stream { level, combined_crc } | Done`) in exact bit order; verifies `cand.bit == expected_bit`, `cand.level == active_level`, `orig_ptr <= 10 + 100_000 * active_level`, `END_MAGIC`, byte-aligned `BZh[1-9]`, and `combined_crc`; discards false positives strictly inside `(block.bit, block.end)`; and on ANY unexpected mismatch, non-EOF chunk overrun, wrong-level speculation, or malformed/corrupt stream seamlessly transitions to production `Scanner` over the exact remaining suffix + remaining `impl Read` (no seek required, zero dropped or duplicated bytes), preserving exact `Error { kind, block, bit }` and exact prefix bytes delivered before error.

### Five Matched Architectures
1. **`BZ` (Control — Shipped `BzReader::parallel_workers`):** `1` feeder + `1` serial `Scanner` + `W` BWT workers, `slots = 4*W` (plus `2*W` check), `READY_BYTES = 12 MiB`.
2. **`MS` (`MultiScanBz` — Decoupled Streaming Multi-Scanner `BzReader`):** `1` feeder+finder (`StreamChunkFinder`) + `S` parallel speculative scanner threads (`S = 2` default; `S = 3` sensitivity at `W = 8`) + ordered bit-chain reconciler + `W` BWT workers, `slots = 2*W` (and `4*W`), `READY_BYTES = 12 MiB`. Decouples entropy parallelism (`S`) from BWT-walk concurrency (`W`).
3. **`SF` (`StreamFused` — Streaming Sliding-Window Fused-Core Hybrid Pool):** `1` feeder+finder (`StreamChunkFinder`) + `W` unified workers (each runs `prefilter` -> `read_item_with_scratch` into a private L2-hot `Vec<u16>` -> immediately runs `decode_owned` on the same core -> recycles `Vec<u16>` locally -> deposits `Done` into ordered `Ready` ring) + `main` ordered bit-chain reconciler. Bounded by `slots = 2*W` (swept `1*W, 2*W, 4*W`) and `READY_BYTES = 12 MiB` (swept `4, 8, 12 MiB`), with bounded LIFO output recycling. Eliminates both the serial scanner wall AND cross-core `Vec<u16>` handover/queuing.
4. **`SFG` (`StreamFusedGated` — Phase-Separated BWT Concurrency Gate inside `SF`):** Same streaming fused-core architecture as `SF`, plus a lightweight `InvertGate` semaphore (`K_inv < W` permits, e.g., `K_inv = 2` at `W = 3`, `K_inv = 6` at `W = 8`) acquired ONLY around `s.inverse.invert_runs` / BWT walk (AFTER `runs::front` has already consumed and released `Vec<u16>`, and released BEFORE RLE1+CRC). Tests decoupling entropy+MTF concurrency (`W`) from L3-heavy BWT-walk concurrency (`K_inv`) without `#2812`'s read-ahead symbol eviction.
5. **`P` (Reference Anchor — Archived Whole-Slice `pooled.rs` `decode_pooled_with`):** Whole-file `&[u8]` slice, synchronous whole-file `block_magics`, uncapped `WINDOW_PER_WORKER = 4`.

### Three Kernel Arms (Zero Root `src/` Edits)
- **`C`**: Unmodified stock `OpenCells` (control).
- **`T`**: Absorbing-sentinel 96-anchor tour (`sentinel.rs`, `#![forbid(unsafe_code)]`, from PR #3070).
- **`FT`**: Immediate flat spelling + absorbing-sentinel tour (`flat_arena.rs` + `sentinel.rs`, `#![forbid(unsafe_code)]`, from PR #3070).

---

## 3. Corpora, Exactness Gate & Measurement Grids

### Corpora
- **Primary:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed -> 209,700,196 B decoded, 431 blocks, 12 streams), evaluated at **×4 resident** (`47,419,732 B` -> `838,800,784 B`, 1,724 blocks, 48 streams, ordered u64 fold `2207528678264994632`).
- **Secondary guards:** `text` (~18 MiB), `records` (~8 MiB), `random` (~8 MiB), `runs` (~25 MiB), `pattern` (~12 MiB), `onebyte` (~12 MiB) — verified byte-for-byte against independent Python `bz2.decompress`.

### Grids
- **Grid 0 (Mandatory Pre-Timing Exactness & Adversarial Gate):**
  - `test_exact`: empty, 1-byte, single-run, mixed-level `BZh1`..`BZh9` concatenated multi-stream with empty middle stream, **adversarial valid block containing literal 48-bit `BLOCK_MAGIC` and `END_MAGIC` in its compressed payload** (asserting `fp_rejected + fp_discarded >= 1`), **chunk-seam straddling at all 48 bit offsets `0..48`** across chunk sizes `64 KiB` and `2 MiB`, and **15+ malformed-input parity tests** (truncated at 10 offsets, bad block CRC, bad stream CRC, bad `orig_ptr`, trailing garbage, `NotBz2`, mid-stream corruption asserting identical prefix bytes delivered before error + identical `ErrorKind` against shipped `BzReader`).
  - Full Wikidata ×4 + all 6 secondary guards across all 5 architectures × `{C, T, FT}` verified byte-for-byte against independent Python `bz2`.
- **Grid 1 (Finder Micro-Benchmark, `n = 11` paired alternating rounds):** `F4_block_only` vs `pooled.rs::find_blocks` (64-pattern) across Wikidata ×4 and all 6 secondary corpora (throughput GB/s, cold confirm calls, exact hit count).
- **Grid 2 (Primary Factorial on Wikidata ×4, `n = 5` balanced alternating rounds, fresh subprocess per trial):**
  - `{BZ(4W), BZ(2W), MS(S=2,2W), SF(2W), SFG(2W), P}` × `W in {1, 2, 3, 8}` × `{C, T, FT}` (at `W = 1`: `{C, FT}` and `S=1`/`K_inv=1` omitted where redundant; at `W = 8`: `K_inv = 6`, plus `MS(S=3)` sensitivity).
  - Metrics per trial: wall ms, steal-immune `rusage` CPU ms (`utime`, `stime`), per-thread nanosecond `/proc/thread-self/schedstat` (`main`, `feeder/finder`, `scanners`, `workers` `run_ns` & `wait_ns`), internal stage/wait counters (`finder_ns`, `reconcile_ns`, `worker_empty_wait_ns`, `scan_slot_wait_ns`, `ready_cap_wait_ns`, `invert_gate_wait_ns`, `fp_prefiltered`, `fp_discarded`, `fallback_count`, `tail_carry_bytes`), `VmHWM` KiB, `minflt`, `nvcsw`, `nivcsw`.
- **Grid 3 (Guard Corpora Sweep, `n = 5` balanced rounds at `W = 2` and `W = 8` on `{C, FT}`):** `BZ`, `MS`, `SF`, `SFG`, `P` across `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
- **Grid 4 (Streaming Envelope Sweep on `SF(FT)` at `W = 8`, `n = 3` balanced rounds):** `CHUNK in {512 KiB, 1 MiB, 2 MiB, 4 MiB}`, `slots in {1W, 2W, 4W}`, `READY_BYTES in {4 MiB, 8 MiB, 12 MiB}` to map the exact RSS vs starvation curve.

---

## 4. Frozen Decision Rules

1. **Rule E0 (Exactness & Safety):** 100% pass across all Grid 0 unit, adversarial, seam-straddling, malformed-input, and full-corpus checks, with `#![forbid(unsafe_code)]` across all new modules and zero edits to root `src/`. Any single byte or `ErrorKind` mismatch is an immediate STOP/fix before timing.
2. **Rule R1 (Discovery & Reconciliation Tax):** `F4_block_only` achieves strictly higher throughput and `<= 0.55×` cold-hit rate vs `pooled.rs::find_blocks`, and total streaming discovery + tail-carry + reconciliation CPU stays `<= 1.5%` of total decode CPU (`<= 5%` of serial scan CPU) on Wikidata ×4 with `0` fallbacks on valid inputs.
3. **Rule R2 (Starvation Elimination & Paid Transfer of `T` / `FT`):** At `W = 8` on Wikidata ×4, `MS` and `SF` reduce worker empty-queue starvation by `>= 70%` relative to `BZ` under `T` and `FT`, and `SF` achieves strictly lower steal-immune process CPU (`rusage` + `schedstat`), lower `ru_stime`, and lower `minflt` than `BZ` across `W = 1, 2, 3, 8` without regressing guard corpora CPU beyond `1.03×`.
4. **Rule R3 (Memory Footprint Envelope):** At `W = 8` on Wikidata ×4, `SF` (`slots = 2*W`, `READY_BYTES = 12 MiB`) achieves `VmHWM <= 0.90× BZ(4W)` AND `VmHWM < P`, while `SF(FT)` stays `<= 1.08× BZ(C, 4W)`.
5. **Rule R4 (VM vs Target-Machine Boundary):** All VM timings are diagnostic screens (separating steal-immune CPU, starvation counters, and architecture-invariant RSS/`minflt` from 2-vCPU hypervisor wall jitter). Any projection to the 10-core i9-10900K is labelled explicitly as an analytical critical-path calculation anchored to PR #3097's physical i9 measurements, never as physical i9 evidence. No workstation run is queued under this investigation hold.
