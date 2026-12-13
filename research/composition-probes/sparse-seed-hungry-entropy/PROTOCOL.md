# Frozen Experimental Protocol: Sparse Stripe-Seeded Bit-Chaining, Demand-Driven Hungry-Worker Entropy Stealing, and Targeted-Wake SeedPool

- **Investigation:** `decoder-composition--sparse-seed-hungry-entropy`
- **Mechanisms:**
  1. `sparse-seed-chain-boundary-discovery`
  2. `hungry-worker-speculative-entropy-stealing`
  3. `bounded-seed-pool-targeted-wake`
- **Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
- **Safety & isolation:** `#![forbid(unsafe_code)]` across all new research modules; zero edits to repository `src/`, public APIs, or defaults; zero workstation queue submissions or spend. All overlays compile into `target/sparse-seed-hungry-entropy/` using `rustc --edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="pooled-division"`.
- **Host boundary:** Measurements run on this 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2`, `BMI2`, `PCLMULQDQ`). VM wall times under concurrency reflect 2-vCPU scheduling/hypervisor contention and are **never** extrapolated as i9-10900K target-machine wall claims. We pair wall times with host-invariant metrics: process CPU (`ru_utime + ru_stime`), per-thread nanosecond `/proc/thread-self/schedstat` (`run_ns`, `wait_ns`), scanner/worker condvar sleep counts, minor page faults (`ru_minflt`), peak RSS (`ru_maxrss`), bytes magic-scanned, speculative hit/miss/waste counts, and exact `SpecMap` reconciliation counts.

## 1. Research Question

The physical i9-10900K sentinel-tour experiment (`2026-12-12-1607-physical-issue.md`, PR #3097) proved that absorbing-sentinel touring (`Tour`) saves 145 core-ms of worker CPU but only 1.27 ms of wall time under live serial scanning (vs 14.97 ms with supplied symbols), because the single serial `BzReader` scanner burns 151.37 ms CPU and leaves workers idle in `JobRecv` for 171–228 worker-ms with no issued job to claim. Meanwhile, the archived whole-block pool (`src/pooled.rs`, `pooled-division-equal-cores-i9`) removes the serial scanner but scans 100% of compressed bytes in an unoverlapped `block_magics` pre-pass, broadcasts `notify_all()` on a global mutex every block, holds `4*W` in-flight decoded blocks, and suffered +29% CPU / 1.50x RSS / +13.8% wall regression at 10T on the i9.

We ask three coupled questions, charging boundary discovery, header pre-validation, speculative waste, reconciliation, memory traffic, and final ordered consumption:

1. **Q1 (Sparse Discovery Economics):** Does **Sparse Stripe-Seeded Bit-Chaining (`SeedChain`)** — probing only the first plausible `BLOCK_MAGIC` in each coarse stripe using a `BLOCK_MAGIC`-only 32-pattern stride-4 filter + cheap ~30 ns header pre-validator, then following exact `end_bit` chains (including `END_MAGIC` + byte-align + `BZh[1-9]` stream transitions) without further magic scanning — cut boundary-discovery bytes and CPU by >10x vs `src/pooled.rs::block_magics` while remaining 100% exact across single-stream, mixed-level multi-stream, giant-block (`random`), adversarial planted false-magic, and malformed inputs?
2. **Q2 (Demand-Driven `HungryScan` vs Shipped `BzReader`):** When idle workers in an ordered `BzReader`-style pipeline steal forward compressed stripes on demand (only when the job queue is empty, bounded by a tight speculative window) via `SeedChain` — either fusing Huffman+MTF+OpenCells on the idle worker with early `(end_bit, orig_ptr, crc)` certificate publication (`HS-Whole`) or publishing entropy-only `Symbols` (`HS-Entropy`) — how much does this reduce primary-scanner CPU, worker starvation (`JobRecv` empty wait), and total CPU/wall/RSS relative to shipped `BzReader` across `W ∈ {1, 2, 3, 4, 8}` and across both Stock (`C`) and `Flat+Tour` (`FT`) worker kernels?
3. **Q3 (Targeted-Wake Bounded `SeedPool` vs `src/pooled.rs` and `HungryScan`):** Removing `src/pooled.rs`'s unoverlapped pre-pass, global `notify_all()` thundering herd, and `4*W` window bloat (`SeedPool`, bounded `2*W` slots, targeted reader/window condvars, level-agnostic `level=9` speculation checked at reconciliation) — does `SeedPool` eliminate `pooled.rs`'s pre-pass latency, excess CPU, condvar wakeups, and RSS bloat while matching or beating both `BzReader` and `pooled.rs` under both `C` and `FT`?

## 2. Exact Semantics & Verification Contract (Mandatory Pre-Timing Gate)

Every arm must pass 100% before any timed run:

1. **Finder exactness:** Unit tests verify `find_first_block_magic` and `F4_blk` against a bit-by-bit reference over all 8 bit shifts × 4 byte alignments × 4 fill patterns × lengths `0..96`, and disjoint stripe boundaries at every 4-byte cut.
2. **Real corpus byte-for-byte parity:**
   - Primary corpus: pinned `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed -> 209,700,196 B raw, 431 blocks, 12 streams), evaluated at `x1` and `x4` (47,419,732 B -> 838,800,784 B, 1,724 blocks, ordered little-endian `u64` fold `2207528678264994632`).
   - Guard corpora (deterministic, built locally and SHA-256 pinned in `results/corpora.json`):
     - `single_stream` (~20 MB structured JSON/text in a **single** bzip2 stream, proving zero reliance on `BZh` headers)
     - `text` (~18 MB English-like structured prose)
     - `random` (~8 MB incompressible random bytes, testing giant ~840 KiB blocks larger than stripe size `S`)
     - `runs` (~26 MB high-expansion run-heavy stream, testing output-buffer RSS bounds)
     - `multistream_mixed` (concatenated mixed-level `BZh1`..`BZh9` streams including empty 0-block streams, testing level-agnostic `level=9` reconciliation with 0 fallbacks)
3. **Adversarial & malformed-input parity:**
   - Crafted valid stream with literal 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) injected inside a block's compressed payload (must decode byte-identically with `false_positives_rejected >= 1` and `0` corruption).
   - 50+ malformed streams: empty file, non-bz2 magic, truncated at 12 cut offsets across headers/selectors/payload/end-magic/CRC, bit-flipped payload, corrupted block CRC, corrupted stream combined CRC, oversized `orig_ptr`, level-exceeded block (`BZh1` header with >100k block), trailing garbage bytes after valid stream. Every arm must return `Err` with exact `Error { kind, block, bit }` parity against `mibz2::decode_parallel` on every malformed stream.

## 3. Experimental Arms (Frozen Before Data)

### Grid A: Boundary Discovery Microbenchmark (Single-Thread & Parallel, 5 Corpora)
- `D_pooled`: `src/pooled.rs::block_magics` (64 patterns: `BLOCK_MAGIC + END_MAGIC`, 100% of bytes)
- `D_f4_blk`: `BLOCK_MAGIC`-only 32-pattern chunks32 8 KiB bitset (100% of bytes)
- `D_seed_256k`: Sparse `SeedChain` with 256 KiB stripes (first plausible `BLOCK_MAGIC` per stripe only; measures exact bytes probed, probe fraction, header rejections, and probe wall/CPU time)
- `D_seed_512k`: Sparse `SeedChain` with 512 KiB stripes

### Grid B: End-to-End Decoder Architecture × Worker Kernel Factorial
Worker kernels (reusing verified `#![forbid(unsafe_code)]` `Flat+Tour` overlay from `flat-spelling-tour-factorial`, zero edits to repository `src/`):
- `C`: Stock `OpenCells` worker kernel
- `FT`: Immediate Flat Spelling + 96-anchor Absorbing-Sentinel Tour

Decoder architectures (all feeding the exact same ordered little-endian `u64` fold consumer, charging discovery, validation, reconciliation, buffering, and final consumption):
- `BZ`: Shipped `BzReader::parallel_workers(r, W, 4*W, k, true)` (serial scanner + `W` workers)
- `BZ2`: `BzReader::parallel_workers(r, W, 2*W, k, true)` (tight-window control from #3070)
- `P`: Shipped `src/pooled.rs::decode_pooled_with` (unoverlapped `block_magics` + `4*W` window + `notify_all()`)
- `SP`: Targeted-wake zero-prepass `SeedPool` (`SeedChain` stripes, targeted reader/window condvars, bounded `2*W` window, level-agnostic reconciliation)
- `HSW`: Demand-driven `HungryScan-Whole` (1 primary scanner + `W` workers; when `Jobs` is empty, idle worker steals a forward stripe via `SeedChain`, publishes early `(end_bit, orig_ptr, crc)` certificate after Huffman, finishes MTF+OpenCells on the same core, writes directly to `Ready`)
- `HSE`: Demand-driven `HungryScan-Entropy` (same demand trigger, idle worker publishes `Symbols` into `SpecMap` so primary scanner skips Huffman in O(1))

Worker counts: `W ∈ {1, 2, 3, 4, 8}` (on `wikidata x4` primary; `W ∈ {2, 4, 8}` on guards).
Rounds: 5 balanced randomized rounds per grid cell (`2` warmup runs discarded per process or fresh-process paired per round for clean `VmHWM` / `ru_maxrss` / `ru_minflt` measurement), plus 3 quiet traced diagnostic rounds capturing per-thread `/proc/thread-self/schedstat`, primary scanner CPU, stolen block fraction, wasted speculative blocks, and condvar sleep counts.

## 4. Pre-Registered Decision Rules (Frozen Before Data)

- **G1 (Sparse Discovery):** PASS if `D_seed_512k` probes <= 10% of compressed bytes on `wikidata x4` (and <= 20% on `text`), achieves >= 8x discovery CPU reduction vs `D_pooled`, and has 0 missed blocks and 0 exactness failures across all 6 corpora + adversarial false-magic tests.
- **G2 (`HungryScan` Starvation & Paid `FT` Transfer):**
  - **PASS** if on `wikidata x4` at `W = 8` (above serial-scanner saturation), `HSW` or `HSE` cuts primary-scanner CPU by >= 30% (via stolen blocks), keeps wasted speculative blocks <= 2%, keeps peak RSS <= 1.05x `BZ`, and exposes a larger `FT/C` CPU/wall saving than `BZ` without adding below-knee (`W = 1, 2`) CPU overhead > +2%.
  - **DIAGNOSTIC/STOP** if speculative stealing wastes > 5% of blocks, fails to reduce primary scanner CPU by >= 15%, or raises total process CPU > +3% over `BZ`.
- **G3 (`SeedPool` vs `src/pooled.rs` and `BZ`):**
  - **PASS** if `SP` beats `P` on `wikidata x4` at `W = 8` on BOTH process CPU (`SP/P <= 0.97`) and peak RSS (`SP/P <= 0.92`, eliminating `P`'s window/pre-pass bloat), cuts total CPU under `FT` (`SP(FT)/BZ(C) <= 0.92`), and maintains 0 fallbacks on all valid corpora including mixed-level `multistream_mixed` and `single_stream`.
- **No i9 speed claim:** Any PASS on this 2-vCPU VM establishes a paid architectural candidate and exact accounting; target-machine i9-10900K qualification would be a separate C6-registered experiment (not queued here).
