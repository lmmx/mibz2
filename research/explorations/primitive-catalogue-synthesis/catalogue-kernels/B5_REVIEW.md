# Adversarial B5 Memory-Safety Review — `catalogue-kernels`

*Date: 2026-12-21 | Crate: `research/explorations/primitive-catalogue-synthesis/catalogue-kernels/`*
*Scope: `src/lib.rs`, `src/simd.rs`, `src/reference.rs`, `B5.md`, `tests/exhaustive.rs`, `Cargo.toml`, `Cargo.lock`*
*Dynamic verification: `cargo test --release` — **20/20 passed**, 0 warnings (`cargo +nightly miri` unavailable in this environment).*

## 1. Summary Verdict

**FAIL — FIXES REQUIRED**

No memory-safety bug was found for typical (< 2 GiB) inputs with valid LUTs, and every `unsafe` block in `src/lib.rs` matches the `#[target_feature]` attribute of its callee with zero CPU model-name checks. However, **two `HIGH` issues** are reachable through safe public wrappers in `src/lib.rs`:

1. A signed `i32` gather-index sign-extension soundness hole (`OUT-OF-BOUNDS READ` / UB) in `chase_vpgatherdd_k8` when `edges.len() > i32::MAX` (8 GiB+).
2. A release-mode infinite loop (DoS) in `periodic_repeat_fill_ssse3` because `table[0][p]` is only guarded by `debug_assert!`.

In addition, there are **three `MEDIUM` findings** (`wildcopy_32_avx2` missing non-aliasing contract + undocumented slack overwrite; `run_lanes_scatter_sse2` `u32` truncation silently corrupting bucket 0 when `sum(counts) > u32::MAX`; unguarded shift-overflow / infinite-loop paths in `src/reference.rs` decoders and `fib_chain_marks`), plus **three `LOW` findings** (`u32` counter/index truncation on large slices, unresolved draft note/stale safety docs in `B5.md` and `src/simd.rs`, and test coverage gaps).

---

## 2. Findings

### HIGH-1: Signed `i32` gather index sign-extension enables OOB read (UB / segfault) in `chase_vpgatherdd_k8`
- **Location:** `src/simd.rs:770-781` (reachable via safe wrapper `src/lib.rs:294-316`)
- **Details:** The guards assert `(mask as usize) < edges.len()` and `starts.iter().all(|&s| (s as usize) < edges.len())`. However, `_mm256_i32gather_epi32(base, j, 4)` interprets each 32-bit lane of `j` as a **signed `i32`**, sign-extended to 64 bits and multiplied by 4.
- **Failure scenario:** On 64-bit targets where a `&[u32]` may legally exceed `2^31` elements (> 8 GiB), passing `edges.len() = 0x8000_0001` and `starts[0] = 0x8000_0000` satisfies both assertions, yet iteration 0 executes a gather at `base.offset(-2_147_483_648)` (`base - 8 GiB`) — immediate out-of-bounds read / UB. Subsequent iterations are safe because `_mm256_srli_epi32(e, 10)` is a logical shift yielding indices `<= 0x003f_ffff < 2^22`.
- **Fix:** Strengthen the assertions in `src/simd.rs:770-774` to reject indices above `i32::MAX`:
  ```rust
  assert!((mask as usize) < edges.len() && mask <= i32::MAX as u32, "gather mask exceeds edges.len() or i32::MAX");
  assert!(
      starts.iter().all(|&s| (s as usize) < edges.len() && s <= i32::MAX as u32),
      "gather start index exceeds edges.len() or i32::MAX"
  );
  ```

### HIGH-2: `debug_assert!` on untrusted `table[0][p]` causes release-mode infinite loop (DoS) in `periodic_repeat_fill_ssse3`
- **Location:** `src/simd.rs:725-735` (reachable via safe wrapper `src/lib.rs:258-276`)
- **Details:** `ck::periodic_repeat_fill` forwards caller-supplied `table: &[[u8; 16]; 16]` directly into `simd::periodic_repeat_fill_ssse3`, which reads `let step = table[0][p] as usize;` and only checks `debug_assert!((1..=16).contains(&step));`.
- **Failure scenario:** In release builds, `debug_assert!` is compiled out. If a caller passes a zeroed or malformed `table` with `table[0][p] == 0` and `len >= 16`, `while i + 16 <= len { ... i += 0; }` loops forever. If `table[0][p]` is in `1..=16` but not `(16 / p) * p`, no UB occurs (because `i + 16 <= len <= out.len()` is checked), but output silently diverges from `reference::periodic_repeat_fill`.
- **Fix:** Replace `debug_assert!` with an unconditional check (or compute `step` directly from `p` instead of trusting `table[0][p]`):
  ```rust
  let expected = (16 / p) * p;
  let step = table[0][p] as usize;
  assert!(step == expected, "invalid repeat table step");
  ```

### MEDIUM-1: `wildcopy_32_avx2` omits non-aliasing `# Safety` contract; `wildcopy_bytes` silently clobbers `dst[len..len+31]`
- **Location:** `src/simd.rs:743-757`, `src/lib.rs:318-337`, `B5.md:35`
- **Details:**
  1. `pub unsafe fn wildcopy_32_avx2(src: *const u8, dst: *mut u8, len: usize)` documents `len + 32` readable/writable bytes when `len > 0`, but **does not** state in `# Safety` that `src` and `dst` must not overlap (nor that each must be valid for a single allocated object of `len + 32` bytes). Line 743 also describes it as an "overlapping wildcopy", which is ambiguous (`B5.md:35` inaccurately states the non-aliasing invariant is already documented in `src/simd.rs`).
  2. In the safe wrapper `lib.rs::wildcopy_bytes`, when `src.len() >= len + 32 && dst.len() >= len + 32` on AVX2 hosts, `wildcopy_32_avx2` writes up to `len + 31` bytes (clobbering up to 31 bytes in `dst[len..len+31]` whenever `len % 32 != 0`), whereas the portable fallback `reference::wildcopy_bytes` (`dst[..len].copy_from_slice(&src[..len])`) leaves `dst[len..]` untouched.
- **Failure scenario:** A direct `unsafe` caller passing overlapping regions (e.g. `dst = src + 16`) silently gets corrupted bytes. A caller of the safe wrapper relying on `dst[len..]` being preserved sees different behavior between AVX2 and non-AVX2 builds (or depending on whether `src.len()`/`dst.len()` has 32 bytes of slack). Note `len + 32` in `src/lib.rs:324-325` cannot overflow `usize` because line 320 already asserted `src.len() >= len` and Rust slices are capped at `isize::MAX`.
- **Fix:** Document the non-aliasing and single-object preconditions explicitly in `wildcopy_32_avx2`'s `# Safety` section; in `lib.rs::wildcopy_bytes`, explicitly document that up to 31 slack bytes past `len` in `dst` may be overwritten when the AVX2 fast path executes (and update `tests/exhaustive.rs:381-392` accordingly).

### MEDIUM-2: `run_lanes_scatter_sse2` truncates `cur`/`end` to `u32`, silently corrupting earlier buckets when `sum(counts) > u32::MAX`
- **Location:** `src/simd.rs:799-805` (and `src/reference.rs:264-276` for parity)
- **Details:** `sum` is checked with `usize::checked_add`, so on 64-bit targets `sum > u32::MAX` succeeds, then `cur[i] = sum as u32` and `end[i] = sum as u32` silently wrap modulo `2^32`.
- **Failure scenario:** With `counts[0] = u32::MAX`, `counts[1] = 1`, `counts[2] = 100`, and `tt.len() >= 0x1_0000_0064`, `cur[2]` wraps to `0` and `end[2]` wraps to `100`. Every bounds assertion (`pos < end[c] && pos < tt.len()`, `pos + 16 <= end[c] && pos + 16 <= tt.len()`) passes, so no OOB UB occurs, but entries for symbol `2` silently overwrite bucket `0` (`tt[0..100]`). Separately, both `simd.rs:819,833,843` and `reference.rs:273` pack `(i as u32) << 8`, silently dropping upper bits if `ll.len() >= (1 << 24)`. Also, `reference::run_lanes_scatter` lacks per-symbol `end[c]` assertions (undercounting silently spills into the next bucket in `reference.rs`, whereas `simd.rs` panics).
- **Fix:** Add `assert!(sum <= u32::MAX as usize, "counts sum exceeds u32::MAX");` (or change `cur`/`end` to `[usize; 256]`). Document the `2^24` row-index ceiling or assert `ll.len() <= (1 << 24)`. Align `reference::run_lanes_scatter` with `checked_add` and `end[c]` checks if strict parity on malformed inputs is desired.

### MEDIUM-3: Shift-overflow, slice-panic, and infinite-loop paths on malformed inputs in `src/reference.rs`
- **Locations:** `src/reference.rs:279-288`, `577-599`, `609-642`, `652-676`
- **Details:** `src/reference.rs` enforces `#![forbid(unsafe_code)]`, so none of these cause memory UB, but malformed caller inputs trigger shift-overflow panics (debug) / mod-width shift wrapping (release), slice panics, or infinite loops:
  1. `fib_chain_marks` (`src/reference.rs:281-286`): `marks_shift >= 32` causes shift overflow on `n >> marks_shift`, `1u32 << marks_shift`, and `m << marks_shift`. `n == u32::MAX && marks_shift == 0` overflows `count = (n >> 0) + 1` (wraps to `0` returning empty `out` in release). `(m << marks_shift) + off` can overflow `u32`.
  2. `huff_dtable_x2_decode` (`src/reference.rs:662-674`): `e.len == 0` with `n_syms > 0` causes an **infinite loop**; `e.len > 2` panics slicing `&e.seq[..take]` (`seq: [u8; 2]`); `e.nb_bits >= 64` overflows `bitbuf >>= e.nb_bits`.
  3. `huff_two_level_decode` (`src/reference.rs:628,633,637`): `e.len >= 64` overflows `bitbuf >>= e.len` and `1u64 << sub_bits`; `se.len >= 54` overflows `bitbuf >>= (10 + se.len)`.
  4. `fse_decode_stream` (`src/reference.rs:588-595`): `e.nb_bits >= usize::BITS` (64 on 64-bit, 32 on 32-bit) overflows `<< b` at line 593.
- **Fix:** Add explicit preconditions (`assert!(marks_shift < 32)` + `u64` arithmetic for `fib_chain_marks`; `assert!((1..=2).contains(&e.len) && e.nb_bits < 64)` in `huff_dtable_x2_decode`; `assert!(e.len < 64)` and `assert!(total < 64)` in `huff_two_level_decode`; `assert!((e.nb_bits as u32) < usize::BITS)` in `fse_decode_stream`).

### LOW-1: `u32` counter and index overflows on very large slices (`>= 2^26` to `>= 2^32` elements)
- **Locations:**
  - `bitmask_to_indices_bmi1` (`src/simd.rs:40`) & `bitmask_to_indices` (`src/reference.rs:13`): `(wi as u32) * 64` overflows when `masks.len() > 2^26` (512 MiB of `u64`s).
  - `count_eq_u8_avx2` (`src/simd.rs:101,108,114,118`) & `count_eq_u8` (`src/reference.rs:51,53`): `u32` overflows at `> u32::MAX` matches (`bytes.len() > 4 GiB`).
  - `zero_run_scan_avx2` (`src/simd.rs:135,141,157,187`) & `zero_run_scan` (`src/reference.rs:68`): `run: u32` overflows / `(i - s) as u32` silently truncates on a single zero run `>= 4 GiB`.
  - `rle1_quartet_scan_avx2` (`src/simd.rs:542,549`) & `rle1_quartet_scan` (`src/reference.rs:700`): `i as u32` silently truncates when `bytes.len() > 4 GiB`.
  - `tiled_histogram_u8` (`src/reference.rs:149-158`), `bigram_histogram` (`src/reference.rs:175`), `build_bipsi_symbol_rows` (`src/reference.rs:237`), `multisplit_256` (`src/reference.rs:487`), `pass1_gap_profile` (`src/reference.rs:531`), `pass1_thin_hist` (`src/reference.rs:553`): unchecked `u32` sums/counts can overflow on `> 4 GiB` inputs or large `widths`.
- **Fix:** Either assert upper bounds matching `u32` capacity before looping, or widen indices/counts to `usize`/`u64`.

### LOW-2: Unresolved draft audit comment in `B5.md` and minor stale docstrings in `src/simd.rs`
- **`B5.md:23`:** Contains an unfinished draft note: `(wait — audit rem_z >>= len when len == 32 in B5_REVIEW.md!)`.
  - **Verification of `zero_run_scan_avx2` (`src/simd.rs:136-184`):** Line 140 handles `zm == u32::MAX` and line 145 handles `zm == 0`, so at line 154 `1 <= zm <= u32::MAX - 1`. At line 156, `!zm != 0`, so `lead <= 31`; thus `off` at line 162 is in `0..=31` (`zm >> off` is safe). Inside `while off < 32`, line 164 breaks if `rem_z == 0`. Thus `skip = rem_z.trailing_zeros()` is in `0..=31` and `off + skip <= 31` (since bit `skip` of `rem_z` originates from bit `off + skip` of `zm`). Line 172 `rem_z >>= skip` is safe (`< 32`), leaving bit 0 set. Line 173 `len = (!rem_z).trailing_zeros()` is `>= 1`, and cannot be `32` because `rem_z == u32::MAX` would require `off == 0`, `skip == 0`, and `zm == u32::MAX` (already excluded at line 140). Moreover, line 175 breaks when `off + len == 32` *before* line 181 `rem_z >>= len;`, so at line 181 `1 <= len <= 31` strictly. **No shift overflow occurs.**
- **`src/simd.rs:476-477`:** `streamvbyte_unpack_ssse3` doc comment claims caller must ensure 16 bytes of readable slack past the last group; the implementation actually guards the loop with `pos + 16 <= data.len()` and falls back to scalar tail decoding safely.
- **`src/simd.rs:793`:** `run_lanes_scatter_sse2` doc comment lists invariants already enforced by type/assertions (`counts.len() == 256`, `sum(counts) <= tt.len()`) while omitting `sum(counts) <= u32::MAX`.
- **Fix:** Update `B5.md:23,35` and the doc comments above once fixes land.

### LOW-3: Test coverage gaps in `tests/exhaustive.rs`
- Only 1 of 19 `simd::*` direct entry points is tested directly (`exclusive_prefix_sum_u32_avx2` at `tests/exhaustive.rs:488`); the other 18 are exercised only via `lib.rs` wrappers on the host CPU's ISA, leaving portable fallbacks untested on AVX2 hosts.
- Zero tests exist for `fse_decode_stream`, `huff_two_level_decode`, `huff_dtable_x2_decode`, `fib_chain_marks`, `pointer_jump_step`, `pass1_*`, or `merge_sorted_u32`.
- Missing malformed-input tests for: `periodic_repeat_fill` (zeroed `table`), `wildcopy_bytes` (short `src`/`dst`, exact-length fallback, slack bytes), `chase_k8` (invalid `starts`/`mask`, empty `edges` with `steps > 0`), `streamvbyte_unpack` (short `keys`/`out`), `run_lanes_scatter` (`sum(counts) > tt.len()`), and mismatched-length slice pairs (`prefix_xor_batch`, `nibble_classify`, `exclusive_prefix_sum_u32`, `pdep64_batch`, `pext64_batch`).
- `cargo +nightly miri` is unavailable in this environment (`B5.md:9`), so dynamic UB checking of `unsafe` pointer ops was not performed.

### NOTE-1: Untrusted LUT parameters in `compact_u8`, `compact_u32`, `streamvbyte_unpack`
- In `compact_u8_pshufb` (`src/simd.rs:246-248`) and `compact_u32_vpermd` (`src/simd.rs:311-313`), arbitrary caller-supplied LUT contents cannot cause OOB reads/writes, uninitialized reads, or UB (`_mm_shuffle_epi8` and `_mm256_permutevar8x32_epi32` operate solely within registers; `_mm_storel_epi64` / `_mm256_storeu_si256` fully initialize written slots).
- In `streamvbyte_unpack_ssse3` (`src/simd.rs:497-500`), `*len_lut.get_unchecked(key) as usize <= 255` cannot overflow `pos` on valid slices (`pos + 16 <= data.len() <= isize::MAX`), and jumping past `data.len()` safely triggers the tail truncation assertion if `i < count`.

### NOTE-2: Other audited functions clean for memory safety
- `prefix_xor_clmul_batch`, `bitmask_to_indices_bmi1` (aside from LOW-1), `nibble_classify_avx2`, `count_eq_u8_avx2` (aside from LOW-1), `zero_run_scan_avx2` (aside from LOW-1), `exclusive_prefix_sum_u32_avx2`, `prefix_bigrams_16_sse2`, `select64_bmi2`, `pdep64_bmi2_batch`, `pext64_bmi2_batch`, `rle1_quartet_scan_avx2` (aside from LOW-1), `crc32_bzip2_pclmul`, and `reference::{pdep64, pext64, Rank512Dir, mtf_shift_byte, merge_path_diagonal, merge_sorted_u32, compact_u8, compact_u32, streamvbyte_pack, streamvbyte_unpack, prefix_xor_64, nibble_classify, prefix_bigrams_16, segmented_scan_add, transpose_256_u32, crc32_bzip2}` were all audited line-by-line and confirmed free of memory-safety / shift-overflow defects.
- Specifically verified `reference::{pdep64, pext64}` line 374/390: `bb <<= 1` shifts by `1 < 64` (never `>= 64`), cleanly becoming `0` on bit 63 before loop exit.
- Specifically verified `Rank512Dir` shift offsets `63 - 9 * bi` for `bi in 1..=7` lie in `{0, 9, 18, 27, 36, 45, 54}` (`< 64`), and max 7-word sum `7 * 64 = 448 <= 511 = 0x1ff` fits in 9 bits without overlap.

### NOTE-3: Dynamic test run & non-x86_64 fallback
- `cargo test --release` executed cleanly: **20/20 passed**, 0 warnings (`0.08s`).
- On non-`x86_64` targets, every `#[cfg(target_arch = "x86_64")]` dispatch block is compiled out and all public wrappers delegate cleanly to `src/reference.rs` (`#![forbid(unsafe_code)]`).

---

## 3. `#[target_feature]` vs `is_x86_feature_detected!` & CPU Model-Name Check Verification

Every single `unsafe fn` in `src/simd.rs` (19/19) was matched against its `std::arch::is_x86_feature_detected!` guard in `src/lib.rs`:

| `src/simd.rs` Function | Line | `#[target_feature(enable = ...)]` | `src/lib.rs` Guard Line | Runtime `is_x86_feature_detected!` | Status |
| --- | ---: | --- | ---: | --- | --- |
| `prefix_xor_clmul_batch` | 17 | `pclmulqdq,sse2` | 25–26 | `pclmulqdq && sse2` | EXACT MATCH |
| `bitmask_to_indices_bmi1` | 36 | `bmi1` | 42 | `bmi1` | EXACT MATCH |
| `nibble_classify_avx2` | 63 | `avx2` | 54 | `avx2` | EXACT MATCH |
| `count_eq_u8_avx2` | 96 | `avx2,popcnt` | 69–70 | `avx2 && popcnt` | EXACT MATCH |
| `zero_run_scan_avx2` | 129 | `avx2,bmi1` | 83–84 | `avx2 && bmi1` | EXACT MATCH |
| `compact_u8_pshufb` | 220 | `ssse3,popcnt` | 102–103 | `ssse3 && popcnt` | EXACT MATCH |
| `compact_u32_vpermd` | 285 | `avx2,popcnt` | 122–123 | `avx2 && popcnt` | EXACT MATCH |
| `exclusive_prefix_sum_u32_avx2` | 335 | `avx2` | 137 | `avx2` | EXACT MATCH |
| `prefix_bigrams_16_sse2` | 373 | `sse2` | 149 | `sse2` | EXACT MATCH |
| `select64_bmi2` | 416 | `bmi2,bmi1` | 161–162 | `bmi2 && bmi1` | EXACT MATCH |
| `pdep64_bmi2_batch` | 434 | `bmi2` | 175 | `bmi2` | EXACT MATCH |
| `pext64_bmi2_batch` | 447 | `bmi2` | 192 | `bmi2` | EXACT MATCH |
| `streamvbyte_unpack_ssse3` | 479 | `ssse3` | 216 | `ssse3` | EXACT MATCH |
| `rle1_quartet_scan_avx2` | 521 | `avx2,bmi1` | 232–233 | `avx2 && bmi1` | EXACT MATCH |
| `crc32_bzip2_pclmul` | 581 | `pclmulqdq,ssse3,sse4.1` | 246–248 | `pclmulqdq && ssse3 && sse4.1` | EXACT MATCH (note: `sse4.1` is over-guarded; safe) |
| `periodic_repeat_fill_ssse3` | 711 | `ssse3` | 266 | `ssse3` | EXACT MATCH |
| `wildcopy_32_avx2` | 749 | `avx2` | 323 | `avx2` | EXACT MATCH |
| `chase_vpgatherdd_k8` | 765 | `avx2` | 297 | `avx2` | EXACT MATCH |
| `run_lanes_scatter_sse2` | 795 | `sse2` | 282 | `sse2` | EXACT MATCH |

- All intrinsic instructions used inside each function are covered by its `#[target_feature]` set (including x86-64 baseline `sse2` and `avx` implied by `avx2`).
- **CPU model-name checks:** **ZERO** runtime checks for CPU vendor, brand string, family, model, stepping, or microarchitecture name exist anywhere in `src/` or `tests/`. (Only comments reference architecture names: `src/simd.rs:12,31,559` and `src/reference.rs:24`.)

---

## 4. Third-Party Code & GPL-3.0 `sdsl-lite` Provenance Verification

- `Cargo.toml` and `Cargo.lock` declare **zero** external dependencies (`catalogue-kernels` only).
- No third-party source files are vendored under `catalogue-kernels/`.
- No code appears derived from GPL-3.0 `sdsl-lite`:
  - `Rank512Dir` (`src/reference.rs:290-346`) is a minimal 56-line clean-room textbook implementation of Vigna's (WEA 2008) 512-bit superblock / 9-bit-packed subblock POPCNT rank directory, with no `sdsl-lite` lookup tables, templates, or `select` structures.
  - `select64_bmi2` (`src/simd.rs:410-427`) is the canonical 4-line `_pdep_u64(1u64 << k, word)` + `_tzcnt_u64` idiom (Pandey et al. SIGMOD 2017 / Intel BMI2 specification).
  - The only occurrences of `sdsl-lite` / `GPL` in the crate are explicit negative provenance comments (`src/reference.rs:5,290`, `src/simd.rs:411`).
