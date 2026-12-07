# Independent B5 Adversarial Safety Review & Remediation (`PR #2490`)

- **Audited head:** `1f57c652cab85447ef6b6ce9b0f5f63f41395c25` (`research/avx2-rle2-collapsed-huff-mtf-open`)
- **Investigation:** `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`
- **Reviewer independence:** Independent fresh session (`96d9d25d90a1`, distinct from implementer `instance 341c993d2cfad13b` / `session 6997264df769`).
- **Frozen verdicts & data (RULES B4):** Unchanged. Stage 1–3 data, `PROTOCOL.md`, `REPORT.md`, `findings.tsv`, and `frontier/deltas/2026-12-04-avx2-rle2-collapsed-huff-mtf-open.md` remain untouched.

## 1. Scope Audited

Audited every `unsafe` block, `#[target_feature]` entry point, raw pointer operation, `MaybeUninit` lifetime, and FFI declaration across all 8 files in `research/composition-probes/avx2-rle2-collapsed-huff-mtf-open/src/`:
- `src/lib.rs`, `src/pipeline.rs`, `src/pool.rs`: 0 `unsafe` blocks (`#![deny(unsafe_op_in_unsafe_fn)]` only).
- `src/bmi2_rle2_huff.rs`, `src/compact_huff.rs`: runtime-gated `#[target_feature(enable = "bmi2")]` wrappers behind `std::is_x86_feature_detected!("bmi2")` calling 100% safe Rust inner functions (`#![deny(unsafe_op_in_unsafe_fn)]` enforced). **PASS.**
- `src/zvu_mtf.rs`, `src/avx2_rle2_mtf.rs`, `src/main.rs`: **4 safe-API Undefined Behavior defects** (all deterministically reproduced under Miri `+avx2,+bmi1,+bmi2,+lzcnt,+popcnt` on unmodified `1f57c652`) plus portability/documentation/coverage gaps documented below.

## 2. Adversarial B5 Findings at `1f57c652` (Miri-Confirmed UB)

1. **Defect 1 — Unaligned 256-bit SIMD load UB (`src/zvu_mtf.rs:133-134`):**
   `prescan_u8_avx2_isolated` executed aligned `_mm256_load_si256` (`vmovdqa`, requiring 32-byte alignment) on `chunk: &[u8; CHUNK_LEN]` (1-byte aligned), directly reachable from the safe public trait method `ZvuOpenSink::flush_chunk`.
   - *Miri witness on `1f57c652` (`b5_zvu_unaligned_chunk_is_sound`):* `Undefined Behavior` at `std::arch::x86_64::_mm256_load_si256` called from `src/zvu_mtf.rs:133`.
   - *Remediation:* Switched both loads to `_mm256_loadu_si256` (zero throughput penalty on aligned buffers on Haswell+/Comet Lake+, sound for all alignments) and enforced `assert!(len <= CHUNK_LEN - 64)` plus static `const _: () = assert!(CHUNK_LEN.is_multiple_of(64) && CHUNK_LEN >= 128)`.

2. **Defect 2 — Heap buffer overflow & integer underflow UB via unvalidated `patches` (`src/zvu_mtf.rs:162-168, 926, 1055, 832, 1070, 1294, 1560`):**
   Safe public `ZvuOpenSink::flush_chunk` accepted `patches: &[u16]` without checking `(p as usize) < len`. Passing `len = 1` with `patches = &[1..64]` set 63 bits in `lit[0]`, causing `flush_maximal_xmm` (which only calls `maximal.reserve(len + 2)`) to write past the end of `maximal`'s heap allocation and underflowing `len - 1 - last_pos`.
   - *Miri witness on `1f57c652` (`b5_zvu_oob_patches_panics_cleanly`):* `Undefined Behavior: memory access failed: attempting to access 4 bytes, but got alloc50048+0x10 which is at or beyond the end of the allocation of size 16 bytes` at `src/zvu_mtf.rs:1055`.
   - *Remediation:* Added `assert!(idx < len, ...)` in `prescan_u8_avx2_isolated`.

3. **Defect 3 — Out-of-bounds read UB via `runs.len() < lits.len()` (`src/avx2_rle2_mtf.rs:507, 645, 855, 1070`):**
   Safe public `Rle2Avx2OpenSink::flush_tokens` dispatched all four SIMD consumers with `has_runs = true` without verifying `runs.len() >= lits.len()`, reading `*rp.add(i)` out of bounds.
   - *Miri witness on `1f57c652` (`b5_m1_short_runs_slice_column_panics_cleanly`):* `Undefined Behavior` at `src/avx2_rle2_mtf.rs:645`.
   - *Remediation:* Added `assert!(runs.len() >= n, ...)` once per chunk before raw pointer loops in `flush_to_column_runs_xmm`, `flush_to_column_wide_avx2`, `flush_to_maximal_xmm`, and `flush_direct_open_xmm`.

4. **Defect 4 — Heap buffer overflow / dangling pointer arithmetic UB via `pub scratch` / `pub mode` (`src/avx2_rle2_mtf.rs:489, 590, 679` & `src/zvu_mtf.rs:1166, 1391-1392`):**
   `Rle2Avx2OpenSink` and `ZvuOpenSink` expose `pub scratch` (`pub ll: Vec<u8>`, `pub total_rows: usize`) and `pub mode`, while their four `ColumnDirect` SIMD consumers lacked release-mode checks that `total_rows <= max_len && ll.len() >= max_len + 16`.
   - *Miri witnesses on `1f57c652`:*
     - M1 (`b5_m1_shrunk_ll_panics_cleanly`): `Undefined Behavior: memory access failed: attempting to access 1 byte, but got 0x1[noalloc]` at `src/avx2_rle2_mtf.rs:679`.
     - M2 (`b5_zvu_shrunk_ll_wide_panics_cleanly`): `Undefined Behavior: in-bounds pointer arithmetic failed: attempting to offset pointer by 4096 bytes, but got 0x1[noalloc]` at `src/zvu_mtf.rs:1392`.
   - *Remediation:* Added release-mode `assert!(pos <= max_len && self.scratch.ll.len() >= max_len.saturating_add(16), ...)` once per chunk before pointer derivation in all four `ColumnDirect` SIMD loops.

5. **Defect 5 — Portability, `#[target_feature]`, saturating arithmetic, and safety comment accuracy:**
   - `src/main.rs:20-55`: Gated `clock_gettime` `Timespec` FFI on `#[cfg(all(target_os = "linux", target_pointer_width = "64"))]` using `std::ffi::{c_int, c_long}` (avoiding 32-bit Linux `c_long` ABI mismatch).
   - `src/avx2_rle2_mtf.rs` & `src/zvu_mtf.rs`: Added explicit `#[target_feature(enable = "avx2")]` + `#[inline]` to `mtf_tail_ge32_ymm`; corrected `// SAFETY:` comments for `tail_ptr` from `64B-aligned` to `32B-aligned (offset 32 of align(64))`; replaced unchecked `pos + n`, `cur + total`, and `est_syms * 100` with saturating arithmetic.

6. **Defect 6 — Missing B5 Miri, adversarial fuzz, and mutation evidence:**
   Added `tests/b5_safety.rs` (11 integration tests) covering all 4 repaired safe-API invariants, exhaustive `nn in 0..=255` repeated-index XMM+YMM parity, `[MaybeUninit<u32>; 512]` batch boundaries, cross-word unaligned `onep` bit extraction + `RunTooLong`/`BlockTooLong` edges, and a deterministic multi-chunk fuzz sweep.

## 3. Post-Repair Verification

- **Native release (`rustc 1.99.1`):** `cargo fmt --check` clean; `cargo clippy --release --all-targets -- -D warnings` clean; `cargo test --release` **17/17 PASS** (6 original unit/differential/malformed tests + 11 `tests/b5_safety.rs` tests).
- **Miri (`miri 0.1.0 (5989b83b12 2026-12-03)` with `RUSTFLAGS="-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt"`):**
  - `tests/b5_safety.rs`: **11/11 PASS** with zero UB and zero timeout (full suite run completed in 348.45s; strengthened double-repeat YMM exhaustive test 41.36s + fuzz test 31.28s re-verified after final test edit).
  - *Honest Miri scope (RULES B7):* Under `#[cfg(miri)]`, `b5_direct_open_maybeuninit_batch_boundaries_parity` tests `count = 513` (exercising both full-512 and tail flush), `b5_zvu_cross_word_bit_extraction_and_error_edges` tests 6 cross-word start offsets (`50, 56, 61, 63, 64, 65`) × `run_len in [1, 7, 21]`, and `b5_bounded_fuzz_simd_vs_scalar_parity` runs 8 multi-chunk cases; native release runs the full grids (`counts = [511, 512, 513, 1024, 1025]`, all 18 start offsets `50..68` × 4 run lengths, 32 fuzz cases). External-process `bzip2_compress` tests in `src/lib.rs` and POSIX `clock_gettime` in `src/main.rs` are not executed under Miri.
- **Mutation testing (8/8 KILLED):**
  - 4 safety-guard mutations (`_mm256_load_si256`, missing `idx < len`, missing `runs.len() >= n`, missing `ll.len() >= max_len + 16`): all 4 killed as deterministic Miri UB before repair.
  - 4 SIMD blend-mask mutations (`(t as i8) + 1 -> t as i8` in `zvu_mtf::{mtf_tail_ge32_xmm, mtf_tail_ge32_ymm}` and `avx2_rle2_mtf::{mtf_tail_ge32_xmm, mtf_tail_ge32_ymm}`): all 4 KILLED by `b5_exhaustive_mtf_0_to_255_xmm_and_ymm_parity` (`exit=101`), then restored cleanly. (Mutation testing directly caught and fixed two initial test coverage gaps: repeating each `nn` twice to read back shifted `tail[t]` and raising `n_sel` to `150` so `wide_column` actually routes to YMM.)
- **Disassembly invariant (`objdump -d -C`):** Confirmed **0 `vzeroupper` instructions** across all 8 hot XMM consumer symbols (`zvu_mtf::{flush_open_direct_xmm, flush_maximal_xmm, flush_col_runs_xmm, mtf_tail_ge32_xmm}` and `avx2_rle2_mtf::{flush_direct_open_xmm, flush_to_maximal_xmm, flush_to_column_runs_xmm, mtf_tail_ge32_xmm}`).

## 4. Merge Disposition (RULES B5 / O2)

Because this remediation modifies two `unsafe` sites (`_mm256_load_si256` -> `_mm256_loadu_si256` and `#[target_feature(enable = "avx2")]` on `mtf_tail_ge32_ymm`, plus safe boundary assertions), PR `#2490` is **not self-merged** by the remediation author. It is handed off with green verification for a quick independent B5 review of the remediation commit and exact-head squash merge.
