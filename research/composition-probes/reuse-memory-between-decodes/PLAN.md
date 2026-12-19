# Frozen Experimental Plan: Reuse Memory Between Decodes

- **Claim ID:** `decoder-composition--reuse-memory-between-decodes`
- **Draws on:** `parallel-decoder-pool-and-sysfs-cache` (`f49c30fab1ecfbb9b30e69b96be99b070da2b29d`), `docs/journal/2026-11-27-explore/parallel-lifecycle-ramp-drain-teardown.md`, `origin/build/sysfs-cache-and-zero-copy-slice` (`d00cad45`)
- **Date frozen:** 2026-12-17
- **Branch:** `research/reuse-memory-between-decodes`
- **Host / environment (C5 disclosure):** 4-vCPU KVM VM (`Intel(R) Xeon(R) CPU @ 2.30GHz`, Haswell, AVX2 + PCLMULQDQ, 45 MiB shared L3, 15 GiB RAM, Ubuntu 24.04, `rustc 1.99.1`). All builds, tests, and timings serialized under `flock /tmp/mibz2-heavy.lock`. VM timings are diagnostic / comparative for mechanism attribution and API design; any production physical-machine claim on i9-10900K requires separate workstation confirmation.

---

## 1. Research Question

When decoding multiple bzip2 inputs in one process without any CPU-specific gates:
1. How much wall time, CPU time (`utime + stime`), kernel page faults (`ru_minflt`), and peak RSS (`ru_maxrss`) are saved by:
   - **(a) Caller-supplied output buffer reuse** (reusing `&mut [u8]`, `&mut Vec<u8>`, or a safe growable `OutputBuf`, cf. `placed::contiguous::try_decode_into`),
   - **(b) A reusable parallel decoder** that keeps its worker threads, per-worker scratch memory (`Scratch<OpenCells>`, `ScanScratch`, `SymBuf`), recycled block/program buffers (`Buffer`), and resolved topology alive across decodes,
   - **(c) Both combined** (reusable decoder + caller-supplied output buffer)?
2. How do these trade-offs differ between:
   - **First call (cold process)** — explicitly charging decoder construction + first decode — vs **Repeat calls (warm)**, and
   - **One large multi-block file** (`1x wikidata.bz2`: 11.85 MiB compressed -> 209.70 MB decoded, 431 blocks, 12 concatenated streams) vs **Many small files** (128 mixed small `.bz2` files across 1-block and 2–4-block text, Wikidata JSON slices, random, repetitive runs, multi-stream, and empty streams)?
3. What is the exact cost difference between a **100% `#![forbid(unsafe_code)]` persistent worker pool** (block-copy into caller output) and a **B5-audited scoped persistent worker pool** (direct contiguous `Program::finish` placement into caller output with zero intermediate block copy)?
4. What concrete, ergonomic, semver-safe public Rust API shape enforces the **strict error-safety invariant** — **never expose unverified bytes as valid after an error** — across both growable (`&mut Vec<u8>` / `OutputBuf`) and fixed-slice (`&mut [u8]`) destinations?

---

## 2. Exact Correctness & Safety Contract

Every prototype arm and public API method MUST satisfy:

1. **Byte-exactness & error parity:**
   - On every valid input (single-block, multi-block, multi-stream, empty stream, high-expansion RLE1 > 900 KiB/block, dense false block magics, > `MAX_BLOCKS`), output bytes MUST match `mibz2::decode` and `mibz2::decode_parallel` byte for byte.
   - On every invalid input (empty, non-bz2, bad magic, randomised block, bad orig_ptr, bad Huffman table/code, selector overrun, block too long, unfinished RLE1 run, bad block CRC, bad stream combined CRC, truncated stream, trailing data), the returned `Error` (`kind`, `block`, `bit`) MUST match `mibz2::decode` / `mibz2::decode_parallel` identically (except `BufferTooSmall` when a fixed `&mut [u8]` slice is smaller than the valid output).
2. **Strict error-safety invariant (never expose unverified bytes as valid after an error):**
   - **Fresh `Vec<u8>` (`decode`)**: returns `Err(e)`; any partially written buffer is dropped and never returned.
   - **Caller `&mut Vec<u8>` (`decode_into`)**: records `initial_len = out.len()` and installs a `Drop` guard that truncates `out.truncate(initial_len)` on ANY error return OR panic unwind. The guard is disarmed ONLY after every block CRC, every stream combined CRC, and exact EOF / trailing-data checks succeed. Pre-existing bytes `out[..initial_len]` are preserved untouched; safe callers can NEVER observe unverified bytes past `initial_len`.
   - **Caller `OutputBuf` (`decode_into_buf`)**: exposes `as_slice() -> &[u8]` strictly over `self.buf[..self.valid_len]`. Sets `valid_len = 0` at entry and via a `Drop` guard; scrubs written dirty prefix on error before returning `Err(e)`; sets `valid_len = n` ONLY after full stream + combined CRC + EOF verification succeeds.
   - **Caller `&mut [u8]` (`decode_into_slice`)**: returns `Result<usize, DecodeSliceError>` (distinguishing `BufferTooSmall` from `Decode(Error)` without breaking non-`#[non_exhaustive]` `ErrorKind`). Tracks the maximum written prefix `dirty_len` and installs a `Drop` guard that zeroes `dst[..dirty_len].fill(0)` on ANY error or panic unwind before returning `Err(...)`, so even defense-in-depth inspection of `dst` after an error finds ZERO unverified plaintext bytes.
3. **No CPU-specific gates:**
   - Zero checks on CPU vendor/family/model/name/L3/core-count to gate the fast path. Every CPU (x86-64, aarch64, VM, desktop, server) gets the same code path, using `Kernels::detect()` only for SIMD instruction dispatch.
4. **Memory safety (B5):**
   - Output buffer handling (`OutputBuf`, `decode_into`, `decode_into_slice`), speculative placement, and the safe persistent pool (`SafePool`) are `#![forbid(unsafe_code)]`.
   - The scoped persistent worker bridge (`ScopedPool` in `src/reusable.rs`) isolates its single lifetime-erasure `unsafe` block with an explicit B5 safety argument, unconditional join-before-return/unwind `Drop` guard, `catch_unwind` in every worker, and dedicated panic/unwind/stress tests.
5. **Topology caching (`StreamDecoder::new`):**
   - Measure `StreamDecoder::new` sysfs overhead before/after caching immutable per-CPU `(package_id, core_id)` in `MachineCache` while keeping `/proc/self/status` `Cpus_allowed_list` dynamic on every call (still reacting immediately to `sched_setaffinity`).

---

## 3. Corpora

1. **Large file (`wikidata.bz2`):**
   - Built deterministically from `/tmp/mibz2-bench-data/windows/wikidata-20261019/w00.bin..w11.bin` matching `bench/wikidata.json` (`11,854,933` bytes compressed, `209,700,196` bytes decoded, `431` blocks, `12` concatenated streams, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
2. **Many small files (`small-corpus`, 128 files):**
   - Deterministically generated (fixed seed + real slices from decoded `wikidata.bz2`, compressed with `bzip2 -1` / `-5` / `-9`):
     - 32 tiny 1-block files (1 KiB – 32 KiB decoded: prose, Wikidata JSON, random)
     - 48 medium 1-block files (64 KiB – 450 KiB decoded: Wikidata JSON, structured records, prose, RLE runs, incompressible random)
     - 32 small multi-block files (2–4 blocks, 220 KiB – 1.8 MiB decoded: `-1` and `-9` levels)
     - 8 multi-stream small files (2–3 concatenated small streams)
     - 8 empty valid bzip2 streams (`BZh1`..`BZh9`, 0 decoded bytes)
   - Total: 128 files spanning ~22–28 MB decoded (~5–7 MB compressed), exercising single-block fast paths, multi-block parallelism, multi-stream verification, and empty-stream edge cases.

---

## 4. Arms & Measurement Protocol

### Arms (all at `t = 4` workers on 4-vCPU VM; plus `t = 1` sequential baseline on small files)

| Arm | Output Buffer | Decoder (Threads + Scratch) | Placement / Safety |
|---|---|---|---|
| `B0_baseline_par` | Fresh `Vec<u8>` each call | Fresh `StreamDecoder::new` + feeder + `whole::assemble` | Shipped `decode_parallel(data, 4)` |
| `B0_baseline_seq` | Fresh `Vec<u8>` each call | Fresh `Scratch<SeqRouted>` (1 thread) | Shipped `decode(data)` (small-files reference) |
| `B1_fresh_direct` | Fresh `Vec<u8>` (`try_zeroed`) | Fresh scoped threads + fresh `Decoder`/`Buffer` | Ungated `placed::contiguous` direct placement |
| `O_caller_slice` | **Reused `&mut [u8]`** | Fresh scoped threads + fresh `Decoder`/`Buffer` | Caller buffer only (`try_decode_into` style, 0-unsafe) |
| `D_reusable_vec` | Fresh `Vec<u8>` each call | **Reused `ParallelDecoder`** (persistent threads + warm `Decoder`/`Buffer`) | Reusable decoder only (B5 scoped pool) |
| `DO_slice` | **Reused `&mut [u8]`** | **Reused `ParallelDecoder`** | Both reused, direct placement, 0 `memset` |
| `DO_buf` | **Reused `OutputBuf`** | **Reused `ParallelDecoder`** | Both reused, direct placement, 0 `memset`, auto-grow, 0-unsafe buf |
| `DO_vec_resize` | **Reused `&mut Vec<u8>`** (`clear()` + `resize`) | **Reused `ParallelDecoder`** | Both reused, direct placement with `resize(budget, 0)` |
| `DO_vec_copy` | **Reused `&mut Vec<u8>`** (`clear()` + block copy) | **Reused `SafePool`** (0-unsafe persistent pool) | Both reused, 100% `#![forbid(unsafe_code)]`, 0 `memset` |
| `DO_slice_safe` | **Reused `&mut [u8]`** (block copy) | **Reused `SafePool`** (0-unsafe persistent pool) | Both reused, 100% `#![forbid(unsafe_code)]`, 0 `memset` |

### First-Call vs Repeat-Call Separation & Pairing
- **Fresh OS subprocess per (arm, round)** so OS page tables, glibc arenas, thread stacks, and `ru_maxrss` start identically cold for every arm.
- **5 paired alternating rounds** (rounds 0, 2, 4 forward arm order; rounds 1, 3 reverse arm order), serialized via `flock /tmp/mibz2-heavy.lock`.
- **Large file (`wikidata.bz2`):**
  - Record `construct_us` (decoder + buffer setup), `first_decode_us` (call 0), `first_total_us = construct_us + first_decode_us`, and `repeat_us` (median of calls 1..=5 in the same process).
  - Record `delta_utime_us`, `delta_stime_us`, `delta_minflt` separately for **first call** (incl. construct) and **repeat calls** (per-call mean over calls 1..=5), plus overall process `ru_maxrss_kb`.
- **Many small files (128 files):**
  - **Pass 0 (First pass from cold):** record `construct_us`, `file0_us` (very first file), `pass0_total_us` (construct + all 128 files), `pass0_utime_us`, `pass0_stime_us`, `pass0_minflt`.
  - **Passes 1..=3 (Repeat passes, warm):** record per-pass `wall_us`, `utime_us`, `stime_us`, `minflt` (128 files per pass), plus overall process `ru_maxrss_kb`.
- **Sysfs cache microbenchmark:**
  - 20 cold/warm `StreamDecoder::new(4, 16, Kernels::detect())` timings before vs after per-CPU `(package, core)` caching in `MachineCache`, plus `sched_setaffinity` / `FakeFs` reactivity test.

### Finite Budget & Stop Criteria
- **Budget:** <= 15 minutes total wall time for all builds, tests, and paired benchmark runs.
- **Stop / verdict criteria:**
  - All arms must produce 100% identical SHA-256 / FNV-64 output hashes on both corpora and pass all unit + adversarial error-injection + panic/unwind tests (`cargo test` green).
  - Report exact median and IQR [Q1, Q3] ratios across all arms without cherry-picking; recommend the public API shape grounded directly in measured first-call, repeat-call, RSS, and safety trade-offs.
