# Pre-Data Registration: Direct AVX2-MTF -> Zero-OutQ16 OpenLF + OverlaidAos6 + Dense-Anchor Reverse-Read Cycle-Tape SIMD (`DMTF-OpenLF-COL1RC`)

- **Investigation ID:** `decoder-composition--direct-mtf-openlf-reverse-simd`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `direct-avx2-mtf-openlf-thin-runs`: chunk-streamed `Huffman -> AVX2 STEPS[32] MTF -> thin-only OpenLF Pass 1` eliminating `v2.maximal`, `pass1_fast`, `OutQ16` (`256-512 KiB` scattered queues), and `OutQ16` `memset`, writing a single sequential `thin_runs: Vec<u16>` stream (`1 <= w <= 16` only; thick strips go directly to `edges[3*ns..]`), with exact O(pos) linear-merge `ColumnDirect` bailout for chimeric dense blocks (`r/n >= 0.21`) and zero-thick-branch sequential `wire_lf_thin`.
  2. `reverse-tape-dense-anchor-openlf-simd`: zero-heap `OverlaidAos6` endpoints (standard left-aligned `inline16`, `0 B` extra heap) + dense-anchor (`S in {16, 32, 64}`, `K in {8, 12}`) pure pointer-chase on `edges_lf` **reusing the L2-hot `thin_runs: Vec<u16>` buffer as the Phase-A code tape** (0 extra tape allocation, 0 per-anchor slabs) + reverse-cycle / reverse-tape forward spelling into a single L1d-hot `8/16 KiB` slab flushed via the Exact Stateless RLE1 Cut Theorem (`AVX2 rle::unrle` + `PCLMULQDQ crc::update_with`), eliminating `900 KiB` `bwt_out`, `80 KiB` `lanes` arena, chunk permutation, and cold-L3 RLE1/CRC passes.
- **Draws on (provenance only):**
  - `research/composition-probes/openlf-decoupled-overlaid@72af68ae94417d182cde4923c724e90744208127`
  - `research/composition-probes/cycle-ordered-slab-simd-open@72af68ae94417d182cde4923c724e90744208127`
  - `research/composition-probes/wide-overlaid-pipelined-open@72af68ae94417d182cde4923c724e90744208127`
  - `research/composition-probes/parallel-fused-open-pipeline@72af68ae94417d182cde4923c724e90744208127`
  - `research/fused-scan-mtf@72af68ae94417d182cde4923c724e90744208127`
- **Base `origin/master`:** `bed8788dfcf4a598cba8d37fb10114876327a96e`
- **Date:** 2026-12-02

## Research Questions & Mechanistic Hypotheses

1. **Inverting the `OpenLF` vs Forward `Slot4` 1T CPU paradox:** In `openlf-decoupled-overlaid`, Backward `OpenLF` achieved the lowest total `Ir` (`-2.2%..-5.9%` vs Forward SOTA), `-28.8%..-34.6%` L2 `DLmw`, and `-91%` `memset_Ir`, yet lost `-5%..-14%` 1T CPU to Forward `Slot4` because `OpenLF` scanned `records` twice (`pass1_fast` + `wire_lf`) and still paid `900 KiB` `bwt_out` + stitch + cold-L3 `unrle`/`crc32`. Fusing Pass 1 directly into chunk-streamed AVX2 `STEPS[32]` MTF (writing only a sequential thin-only `u16` stream) and replacing `BackRa` + `bwt_out` with reverse-read `CO-L1RC-LF` eliminates BOTH `OutQ16` and `bwt_out` simultaneously, plus reuses the L2-hot `thin_runs` `Vec<u16>` as the Phase-A code tape. Does this invert the 1T balance against matched Forward `Direct-MTF -> Slot4 + CO-L1RC`?
2. **Zero-slab dense anchor scaling (`S in {16, 32, 64}` at `K in {8, 12}`):** Because `CO-L1RC-LF` carries zero per-anchor slabs (`~24 B` metadata/anchor vs `2-4 KiB` in `lanes::walk`), raising `S` from `16` to `32` or `64` costs `< 1.5 KiB` while lifting effective lane utilization `eff_K` above `S = 16`'s anchor-starvation ceiling (`4.22-4.59`). How do `eff_K`, `Ir`, L2/L3 misses, and paid CPU scale across `S in {16, 32, 64}` and `K in {8, 12}`?
3. **End-to-end composition with parallel `SafeF4` scanner-worker coupling and zero-replay non-Open bailout:** Combining `DMTF-OpenLF-COL1RC` with chunk-streamed Huffman, `SafeF4` magic-indexed parallel work-stealing, early `est_syms >= 0.32 * max_len` `ColumnDirect` routing, and O(pos) linear-merge chimeric bailout (`r/n >= 0.21`), what is the paid 1T/2T performance, cache traffic, heap footprint, and guard-corpus behaviour?

## Experimental Matrix (Frozen Controls & Challengers)

### Controls
- `C0_ship`: shipped `mibz2::BzReader` (1T / 2T)
- `C0_unfused`: unfused `mibz2` (`ScanScratch` + `Vec<u16>` + `OpenCells`)
- `C1_fwd_v2b`: chunk-streamed `V2MaximalSink -> Slot4 OutQ16` + `OverlaidAos6` + 4-lane stitched `Walk::run::<4>` (`#2360` baseline)
- `C2_fwd_col1rc`: chunk-streamed `V2MaximalSink -> Slot4 OutQ16` + `OverlaidAos6` + Forward `CO-L1RC` (`K=12, S=16, SLAB=16 KiB`; `#2378` SOTA)
- `C3_fwd_dmtf_col1rc`: **matched Forward challenger** — Direct AVX2-MTF -> `Slot4 OutQ16` + `OverlaidAos6` + Forward `CO-L1RC` (`K=12, S=32, SLAB=16 KiB`), isolating Zero-OutQ16 Backward `OpenLF` vs Forward `Slot4` on an identical MTF and `CO-L1RC` footing.

### Challengers (Backward `OpenLF` Family)
- `V0_lf_v2_backra`: `V2MaximalSink -> OpenLF` + `OverlaidAos6` + `BackRa` decoupled stitch (`K=8, S=32, SLAB=2 KiB`)
- `V1_lf_dmtf_backra`: **M1 only** — Direct AVX2-MTF -> thin-only `OpenLF` + `OverlaidAos6` + `wire_lf_thin` + `BackRa` decoupled stitch (`K=8, S=32, SLAB=2 KiB`)
- `V2_lf_dmtf_co_k8_s16`: **M1 + M2** (`K=8, S=16, SLAB=16 KiB`, `u16_buf` reuse)
- `V3_lf_dmtf_co_k8_s32`: **M1 + M2** (`K=8, S=32, SLAB=16 KiB`, `u16_buf` reuse)
- `V4_lf_dmtf_co_k12_s32`: **M1 + M2** (`K=12, S=32, SLAB=16 KiB`, `u16_buf` reuse)
- `V5_lf_dmtf_co_k12_s64`: **M1 + M2** (`K=12, S=64, SLAB=16 KiB`, `u16_buf` reuse)
- `V6_lf_dmtf_co_k12_s32_s8`: **M1 + M2** (`K=12, S=32, SLAB=8 KiB`, `u16_buf` reuse)

## Corpus Panel (11 Deterministic Corpora + Exhaustive Correctness Suite)

- **Primary Open (4):** `keyed_r08` (12.0 MiB), `keyed_r13` (12.0 MiB), `open_low_rn` (13.7 MiB, `r/n ~ 0.066`), `open_mid_rn` (13.7 MiB, `r/n ~ 0.149`).
- **Guards (7):** `text`, `runs`, `records`, `random`, `onebyte`, `pattern`, `open_low_rn_runts`.
- **Exhaustive / adversarial unit & differential tests:** binary BWT `n = 1..=8`, ternary BWT `n = 1..=5`, periodic strings `1..=32769`, adversarial homogeneous `c == count` RLE1 slabs, chimeric low-prefix/dense-tail blocks exercising O(pos) linear-merge bailout, non-injective `seq_to_unseq`, corrupt `orig_ptr`/self-loop edges, AVX2 vs safe-scalar MTF bit-exact differential tests, and `13/13` malformed `ErrorKind` parity vs `mibz2::decode`.

## Measurement Protocol & Controls

- **Builds:** Both `default` (`opt-level=3`, `codegen-units=1`, `debug="line-tables-only"`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`), SHA-256 pinned before confirmation runs.
- **Timing:** Pinned `taskset -c 0`, steal-free `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` in `main.rs`, `n = 11` interleaved rotating rounds (`n = 7` on guards), `WARM` and `COLD64M` (64 MiB L3 eviction scrub between runs), median paired ratios with 95% bootstrap CIs (`2,000` resamples), `VALID` requires both arms `IQR/med <= 0.08`.
- **Cache & Instruction Dissection:** Valgrind Callgrind `--cache-sim=yes --D1=32768,8,64` under both `L2_256K` (`262144,4,64`) and `L3_2M` (`2097152,16,64`, 8W i9-slice) on `--callgrind-file` pure single-file runs (zero corpus-gen noise), plus `objdump` hot-loop instruction/spill audit.
- **Memory Accounting:** Exact per-worker heap breakdown (`edges`, `u16_buf`/`thin_runs`/`tape`, `outq`, `inline/lens/spelling`, `lanes_arena`, `bwt_out`, `total_open_kib`) plus process `VmHWM`.
- **Scope caveat:** Local 2-vCPU Xeon Haswell VM diagnostic — NOT physical i9-10900K C6 adoption evidence.

## Frozen Decision Rules

- **Rule 0 (Exactness, Safety & Zero-Buffer Invariant — HARD GATE):**
  - `0` byte/CRC mismatches across all 11 corpora x all arms on both `default` and `JCC-32B` builds.
  - `100%` pass on all unit, exhaustive, differential AVX2-vs-scalar, and `13/13` malformed `ErrorKind` parity tests.
  - `#![forbid(unsafe_code)]` on `src/lib.rs`, `src/open_core/*`, `src/pipeline.rs`, `src/stream_open.rs`, `src/fast_seg.rs`; `#![deny(unsafe_op_in_unsafe_fn)]` with explicit `// SAFETY:` invariants on `src/direct_mtf.rs`; `cargo clippy --release --all-targets -- -D warnings` clean (`0` warnings).
  - `0 B` `OutQ16`, `0 B` `bwt_out`, `0 B` `lanes` arena on Open-only streams for `V2..V6`.
- **Rule 1 (Cache Traffic, `Ir` & Worker Heap — Callgrind):**
  - PASS vs `C1_fwd_v2b` if best `DMTF-OpenLF-COL1RC` achieves `L2_256K DLmw <= 0.65x`, `L3_2M DLmw <= 0.35x`, and total worker Open heap `<= 0.50x` on 4/4 primary corpora while reducing total `Ir` (`<= 0.95x` on >= 3/4).
  - Direct showdown vs matched Forward `C3_fwd_dmtf_col1rc`: report exact ratios for `Ir`, `L2_256K DLmw`, `L3_2M DLmr`, `L3_2M DLmw`, and peak Open heap.
- **Rule 2 (Paid End-to-End 1T CPU):**
  - PASS vs `C1_fwd_v2b` if best `DMTF-OpenLF-COL1RC` achieves disjoint `CI_hi <= 0.90x` on `>= 3/4` primary corpora in `JCC-32B COLD64M` and `<= 0.93x` in `default COLD64M`.
  - Direct showdown vs `C2_fwd_col1rc` and `C3_fwd_dmtf_col1rc`: classify each cell honestly as `OPENLF_WIN` (`CI_hi < 0.99`), `TIE` (`1.0` inside CI), or `FWD_WIN` (`CI_lo > 1.01`).
- **Rule 3 (Guards & 2T Parallel Coupling):**
  - Zero `VALID` regressions with `CI_lo > 1.03x` vs `C1_fwd_v2b` across all 7 guard corpora on both builds (`COLD64M`).
  - Parallel `2T` sink (`SafeF4` & `Avx2`) verified bit-exact and compared honestly against `C0_ship (2T)`, `C1_fwd_v2b (2T)`, and `C3_fwd_dmtf_col1rc (2T)`.

## Effort & Resource Budget

- Active budget: `<= 1.5` hours (depart well ahead of `23:48:19Z` run custody deadline and `00:01:58Z` lease expiry).
- Zero workstation queue submissions, zero root `src/` / `Cargo.*` / `frontier/atlas/catalog.json` edits.
- If V1 profiling (`objdump` + Callgrind) exposes a clear codegen bottleneck (e.g. stack spills, bounds checks, `wire_lf_thin` overhead), one surgical V2 refinement is permitted within this investigation before running the frozen confirmation matrix, keeping both V1 and V2 evidence in the append-only record.
