# Prospective Protocol: `decoder-composition--maxruns-fused-segmented`

- **Investigation ID:** `decoder-composition--maxruns-fused-segmented`
- **Programme:** `decoder-composition` (non-exclusive research entry point)
- **Session:** `3ddddf41239f` (`antigravity`, acquired `2026-12-02T19:52:25Z`)
- **Base `origin/master`:** `21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
- **Owned path:** `research/composition-probes/maxruns-fused-segmented/` (zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`)
- **Mechanisms:** `maxruns-avx2-lf-fill`, `colocated-singlebase-u24-walk`
- **Provenance (`--draws-on`):**
  - `research/composition-probes/parallel-fused-open-pipeline/INVESTIGATION.md@21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
  - `research/compact-lf-capability/README.md@21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
  - `research/fused-scan-mtf/src/l2_fused.rs@21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
- **Finite budget:** `<= 75` active minutes in this session, local VM compute only, `0` workstation runs, `0` new spend.

## 1. Frozen Question & Motivation

Two established capabilities on `master` each hit a concrete, diagnosed boundary on dense/non-Open corpora (`text`, `docs_md`, `src_rs`, `records`, `random`, and the non-Open blocks of `wikidata`):

1. **`parallel-fused-open-pipeline` (#2316)** broke the serial scan ceiling (`SafeF4`/`Avx2` magic discovery) and cut Open-regime 1T CPU `-9.2%..-19.3%` via zero-`Vec<u16>`, zero-`CAP=127` fused `Huffman -> MTF`, **but regressed `+15.9%..+21.0%` on `text`** because non-Open run blocks had no zero-`CAP=127` `MaxRuns -> AVX2 LF-Fill -> 32-lane prefetched Segmented` backend (falling back to `expand_maxruns_to_ll` + scalar `build_lf`).
2. **`compact-lf-capability`** cut `Segmented` LF table footprint by `-22.6%` (`3.43 -> 2.66 MiB/worker`, shifting Comet Lake's 20 MiB L3 cliff by `~2` workers to relieve `fallback-walk-footprint` on 8W `text` and pinned-10T 8W `wikidata`), **but left `1.123x–1.154x` 1W overhead on `text` `Runs`** due to three concrete bottlenecks visible in its disassembly and harness:
   - `f_lut_ptr` spilled to `[rsp+0x10]` on every unrolled walk step (separate pointer register alongside `tt_ptr`), adding `+1` L1d load/step;
   - `TILE = 64` + 512 separate `Vec<u8>` segment buffers flushed `4x` more frequently and used more scratch than post-`#2341` `TILE = 256` + `512 B` flat chunk arena;
   - `build_u24_page_runs_v8_1store` executed a full 32-byte AVX2 `vpshufb + vpermd + vmovdqu` store even on 1-row and 2-row runs (`~70%` of `text` runs), saturating the store buffer and causing store-forwarding overlap.

**Core Mechanism Innovation (`colocated-singlebase-u24-walk`):**
Place `f_lut` (`3072 B`, 3 pages of `B = 1024` bytes, 64B-aligned) at the front of the exact same contiguous byte allocation as `tt_u24`, starting `tt_u24` at byte offset `BASE_OFF = 3072` (`page 3`):
- Exactness bound for every valid bzip2 block (`n <= 900,000`):
  `total_bytes <= 3072 + 3 * 900,000 + 256 * 1023 = 2,964,960 < 2^22 = 4,194,304`,
  and maximum page index `2,964,960 >> 10 = 2,895 < 3,072`, so `f_lut` (`[0..2896)`) and `tt_u24` (`[3072..total_bytes)`) are strictly disjoint and every live byte offset fits in 22 bits (`U24_OFF_MASK = (1 << 22) - 1`, bit 23 free for `U24_START_BIT`).
- Inside the 32-lane `_mm_prefetch` walk, **one single base register `base`** addresses BOTH `tt_u24[cur]` (`*(base + cur)`) AND `f_lut[cur >> 10]` (`*(base + (cur >> 10))`) with **zero subtraction, zero extra GPR, and zero `f_lut_ptr` stack spill**.

**Core Composition Innovation (`maxruns-avx2-lf-fill`):**
Feed `V4L2Scratch` (`64 KiB` L2-tiled zero-`Vec<u16>`, zero-`CAP=127` `Huffman -> AVX2 MTF -> packed u32 MaxRuns ((c << 24) | w)`) directly into:
- `fill_from_maxruns_u32_avx2` (8-wide AVX2 monotonic LF fill over arbitrary run widths, zero `CAP=127` splitting) + post-`#2341` `TILE = 256` / `512 B` flat-arena 32-lane `_mm_prefetch` `SegArena`, and
- `fill_from_maxruns_u24_hybrid` (scalar 4B/8B stores for `len == 1, 2` + AVX2 `v8_1store` for `len >= 3` directly into `[f_lut | tt_u24]`) + single-base co-located `u24` `TILE = 256` `SegArena`.

## 2. Frozen Variants & Controls (All Paid, Zero Free Transcripts)

### Stage 1: Isolated Inverse-BWT (`layout + f_lut + build + walk + assemble`, `Segmented` route)
- **`C0_ship_seg`**: shipped `mibz2::bwt::Segmented::invert_runs` (`Runs`) / `invert_in_place` (`Column`) on post-`#2341` `master`.
- **`C1_ref_u24_2ptr`**: matched 2-pointer `u24_p1024` reference (`TILE = 64`, separate `f_lut_ptr`, `Vec<Vec<u8>>`, pure `v8_1store`) reproducing `compact-lf-capability` in the exact same binary.
- **`V1_u32_maxruns`**: `fill_from_maxruns_u32_avx2` + 32-lane `_mm_prefetch` `TILE = 256` `512 B` flat-arena `SegArena` (also checking `Column` `build_u32_col`).
- **`V2a_u24_coloc_v8`**: Single-base co-located `[f_lut: 3072 | tt_u24]` + `v8_1store` MaxRuns fill + 32-lane `_mm_prefetch` `TILE = 256` `SegArena` (unroll-4 vs unroll-8 ablation).
- **`V2b_u24_coloc_hyb`**: Same single-base co-located `u24` walk + hybrid short-run (`len == 1` `u32`, `len == 2` `u64`, `len >= 3` AVX2 `v8_1store`) MaxRuns fill.
- **`V2c_u24_coloc_col`**: Single-base co-located `u24` `Column` builder + `TILE = 256` `SegArena` walk (`random`, `records`).
- **`V2d_u24_coloc_safe`**: Portable `#![forbid(unsafe_code)]` safe twin of `V2a` for exactness cross-checking.

### Stage 2: Full Paid End-to-End Pipeline (`.bz2 -> decoded + CRC32`)
Charges 100% of magic finding (where used), header/Huff table build, Huffman decode, MTF/run emission, LF build, 32-lane walk, segment reverse-assemble, `mibz2::rle::unrle_in_place`, `mibz2::crc::crc32`, and block/stream CRC verification:
- **`E0_ship_1t`** / **`E0_ship_par2`**: `mibz2::decode` (`t = 1`), `mibz2::decode_parallel(&bz2, 2)` (`t = 2`).
- **`E0_bailout_2316`**: `#2316`-style `V2MaximalSink -> expand_maxruns_to_ll -> scalar build_lf -> Segmented` (directly reproducing `#2316`'s `text` penalty).
- **`E1_l2_u32`**: `V4L2Scratch` (64 KiB L2-tiled `Huffman -> AVX2 MTF -> MaxRuns / Column`) -> `V1_u32_maxruns` / `build_u32_col` -> `unrle + crc32`.
- **`E2_l2_u24`**: `V4L2Scratch` -> `V2b_u24_coloc_hyb` / `V2c_u24_coloc_col` -> `unrle + crc32` (`-22.6%` LF table footprint!).
- **`E3_par2_u32`** & **`E3_par2_u24`**: `t = 2` parallel 48-bit magic-indexed block discovery (`Avx2` & safe scalar/stride finder) + dynamic `AtomicUsize` 1-block work stealing + exact bit-chain verification running `E1` / `E2`.

## 3. Frozen Exactness, Safety, and Measurement Contract

### Rule 0: Exactness & Safety (Mandatory 0 Failures Before Timing)
1. **Synthetic boundary suite (`cargo test --release` & debug):**
   - `n ∈ {1, 2, 3, 4, 7, 15, 16, 31, 32, 33, 63, 64, 127, 128, 340, 341, 342, 511, 512, 513, 1023, 1024, 1025, 1500, 4096}`, `sigma ∈ {1, 2, 256}`, exact page-boundary multiples (`3 * count[c] % 1024 == 0`), exact `SEG_CHUNK = 512` multiples, `orig_ptr` at first/last row of every bucket, plus `100` seeded random multicycle/periodic BWT columns.
2. **Real-corpus & adversarial parity (`0` byte/SHA-256/`ErrorKind` mismatches vs `mibz2::decode`):**
   - Pinned `fused-scan-mtf` corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`, `keyed_r08`, `keyed_r13`), real repo-text corpora (`docs_md`, `src_rs` compressed via `/usr/bin/bzip2 -9`), and real `wikidata.bz2` (built from `origin/bench-data` `windows/wikidata-20261019`, SHA-256 verified against `bench/wikidata.json`).
   - Adversarial streams (`alpha258_patch`, `cross_chunk_run`, `multistream_4x`, `false_magic_8x`) and all `13` malformed/corrupt streams (`ErrorKind` parity).
3. **Safety (B5):** Every `unsafe` block carries an explicit `SAFETY:` invariant; `cargo clippy --release --all-targets -- -D warnings` clean; portable `#![forbid(unsafe_code)]` reference module included.

### Measurement Protocol
- **Builds:** Both `default` (`RUSTFLAGS=""`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).
- **Cache regimes:** Both `WARM` and `COLD64M` (`64 MiB` eviction buffer touched at 64B stride before each arm).
- **Repeats & Clocks:** `n = 11` paired rotating rounds (2 warmup rounds discarded) pinned to CPU 0 (`taskset -c 0`) using steal-free `CLOCK_THREAD_CPUTIME_ID` for 1T, and unpinned `Instant` + `/proc/self/status` `VmHWM` for 2T parallel. Report medians, 95% bootstrap/order-statistic CIs on paired `cand / ctrl` ratios, round win counts, and spread-validity (`max/min <= 1.25` -> `VALID`, else `VOID`).
- **Deterministic Profiling & Disassembly:** Valgrind Callgrind (`--cache-sim=yes --L2=262144,8,64` and `--LL=2097152,16,64` simulating 1/10th i9 L3 slice) on `text` and `records`, plus `objdump -d -M intel` audit of the `u24` walk hot loop verifying `0` `f_lut_ptr` stack reloads and `0` `vzeroupper`.

## 4. Frozen Decision Rules (No Post-Hoc Relaxation)

- **Rule 1 (Single-Base Co-Located `u24` Isolated Stage vs `C1_ref_u24_2ptr` and `C0_ship_seg`):**
  - **PASS:** `0` `f_lut_ptr` stack reloads in `objdump`; `V2b_u24_coloc_hyb` achieves isolated 1W `text` inverse-BWT ratio `<= 1.06x` vs `C0_ship_seg` across both `default` and `JCC-32B` (`WARM` & `COLD64M`), beating `C1_ref_u24_2ptr` disjointly while keeping `-22%` LF footprint and `<= 1.00x` flat-arena scratch.
  - **PARTIAL PASS:** `V2b_u24_coloc_hyb` beats `C1_ref_u24_2ptr` disjointly (`95% CI upper < 0.98`) and lands in `(1.06x, 1.10x]` vs `C0_ship_seg`.
  - **SCOPED OBSTRUCTION:** Fails to break `1.10x` vs `C0_ship_seg` on `text` despite eliminating the `f_lut_ptr` spill, `TILE = 64`, and short-run SIMD build overhead (pinpointing remaining irreducible cost in Callgrind + `objdump`).
- **Rule 2 (Full Paid End-to-End Composition — `E1_l2_u32` & `E2_l2_u24` vs `E0_ship_1t` and `E0_bailout_2316`):**
  - **PASS:** On `text`, `docs_md`, `src_rs` (`t = 1`, `default` & `JCC-32B`, `WARM` & `COLD64M`), `E1_l2_u32` beats `E0_ship_1t` (`95% CI upper <= 0.98`, eliminating `#2316`'s `+16%..+21%` obstruction) with zero `> 2%` guard regressions (`records`, `random`, `runs`, `pattern`, `onebyte`), AND `E2_l2_u24` achieves `<= 1.02x` on `text`/`docs_md`/`src_rs` and `<= 1.00x` on `records`/`random` at `-20%..-23%` LF footprint.
  - **PARTIAL PASS:** `E1_l2_u32` passes (`<= 0.98x` on `text`/`docs_md`/`src_rs`, zero `> 2%` guard regressions), while `E2_l2_u24` stays above `1.02x` on `text` (retaining `u24` only as concurrency-gated `W >= 7` or `Column`-only).
  - **SCOPED OBSTRUCTION:** `E1_l2_u32` fails `<= 0.98x` on `text` or regresses a guard `> 2%`.

*Note: All VM timings are local 2-vCPU Haswell Xeon diagnostics, not physical i9-10900K C6 adoption claims.*
