# Independent B5 verification of #2398 at `cd35284c`

Investigation `decoder-composition--rolling-slab-b5-verification`. Reviewed candidate:
PR #2398, `research/direct-mtf-rolling-slab-open` at
`cd35284c10447962529bc4aebeb76960bb2606de`. That head is the capacity repair
(`research/rolling-slab-capacity-repair`, investigation
`decoder-composition--rolling-slab-capacity-repair`) plus a master merge. The reviewer is not
the probe's author, not the repair's implementer and not the flag's filer. This review changes no
probe source, frozen measurement, verdict, manifest or queue entry, and it requests no physical run.

## Disposition

- **Flag `2026-12-02-rolling-slab-column-reserve`: resolution condition met.** Each of its six
  parts is checked below at the exact head.
- **B5 for the crate's remaining `unsafe` sites: PASS**, with one non-blocking documentation
  correction (§2). Every raw read and write has a guard or a type-level bound that I
  re-derived from the code, not from `B5_SAFETY.md`.
- **Physical transfer: unchanged and unknown.** The headline `0.9667x` / `1007.6 MB/s` 1T result
  is `CLOCK_THREAD_CPUTIME_ID` CPU time on a 2-vCPU VM, not elapsed wall time. There is no i9 result
  for this candidate (review of `bb923006`, #2406). Merging the probe records the research and its
  safety review. It does not qualify any production change.

## 1. The flag's resolution condition

| part | what I checked | result |
|---|---|---|
| Length-relative allocation | `ensure_capacity` reserves `min_cap - len` when `capacity < min_cap`, then `assert!`s `capacity >= min_cap` (an always-on assert, not a debug assert). It is used at the AVX2 `ColumnDirect` site (`direct_mtf.rs:780`) and the safe bail site (`:481`). The other `reserve` calls are length-relative or start from empty. | met |
| Reused-scratch regression with a long in-chunk run | `rolling-slab-capacity-repair/tests/ll_reserve.rs` reruns 4/4 on stable 1.99.1 (`data/release_fixed.txt` covers this crate; the repair's own run is in `data/asan_fixed_repair_regression.txt`). | met |
| Killed restoration mutation | The repair's mutant put the old expression inside the helper, where the floor `assert!` kills it. I mutated the **call site** instead: the old `if capacity < max_len { reserve(max_len - capacity) }` replaced the `ensure_capacity` call in `flush_chunk_column_avx2`, which bypasses the assert. Under AddressSanitizer the repair's end-to-end test reports `heap-buffer-overflow`, `WRITE of size 6562` in `write_bytes` at `direct_mtf.rs:826`, inside `flush_chunk_column_avx2` (`data/asan_callsite_mutant_repair_regression.txt`). So the regression reaches the flagged write itself, not only the helper's assert. | met |
| Accurate Miri coverage | Rerun: `cargo +nightly miri test --test ll_reserve ensure_capacity` passes 3/3 (`data/miri_ensure_capacity_rerun.txt`). `REPAIR.md` and `B5_SAFETY.md` §2.6 state that Miri covers only the allocation contract and that ASan covers the AVX2 raw writes. That labelling is correct. | met |
| Corrected proof | `B5_SAFETY.md` §2.6 now derives `capacity >= max_len` from `reserve(max_len - len)` and records the earlier false claim. I re-derived the write bounds: the single-byte store checks `ll_len >= max_len` first, and the run store checks `total > max_len || ll_len + total > max_len` first. `ll_len <= max_len` holds throughout, so neither addition overflows. `set_len` runs on every exit, and `ll[..ll_len]` is initialised on each one. | met |
| Affected differential and fuzz checks | The probe's suite passes 13/13 under ASan (repair record). I also wrote an independent sweep (§3). | met |

## 2. Remaining `unsafe` sites in `src/direct_mtf.rs`

These are re-derived from the code at `cd35284c`.

1. **Feature gate.** Every `#[target_feature]` kernel is reached only from `flush_chunk` under
   `self.st.use_avx2 && len <= CHUNK_LEN - 64` (`:1556`, `:1564`, `:1572`, `:1581`). `use_avx2`
   comes from `detect_avx2_bmi2()` (AVX2, BMI1, BMI2, LZCNT, POPCNT).
2. **Bitmap prescan.** `len <= 4160` gives `n_words <= 65`, so `n_words * 64 <= 4160 < CHUNK_LEN = 4224`.
   Both 32-byte `loadu`s stay in `chunk`, which is a `&[u8; CHUNK_LEN]` and therefore wholly
   initialised. `n_words + 1 <= 66 < BM_WORDS = 68`, so the two zeroed tail words are in bounds.
   Bits at or beyond `len` are masked, and patches are filtered by `idx < len`.
3. **Symbol reads `*spw.add(tz)`.** `spw = chunk + wi * 64`, and `tz` is always a set bit of `lit[wi]`
   (from `trailing_zeros` of the current or next nonzero word). So `wi * 64 + tz < len`.
4. **MTF tables.** `STEPS.add(nn)` is used only for `nn < 32`, and `Step` is `align(64)`, so the
   16-byte aligned loads are valid. Otherwise `t = nn - 32 <= 223`, and `mtf_second_avx2` loads and
   stores the seven 32-byte rows of `tail`. `MtfState` is `#[repr(C, align(64))]` with `front: [u8; 32]`
   at offset 0, so `tail` is at offset 32 and is **32-byte** aligned. That is what `_mm256_load_si256`
   and `_mm256_store_si256` require. `front` (offset 0) satisfies the 16-byte `_mm_load_si128` and
   `_mm_store_si128`. *Documentation correction (non-blocking):* the `# Safety` comment on
   `mtf_second_avx2` and `B5_SAFETY.md` §2.3 call `tail` "64-byte aligned". It is 32-byte aligned,
   which suffices. A port should state the 32-byte requirement.
5. **Cross-word run-bit read.** `from = q + 1 <= 4160`, so the unaligned `u64` read covers bytes
   `from >> 3 .. (from >> 3) + 8 <= 528`. `one` is `[u64; 68]` (544 bytes, fully initialised), so the read is in bounds.
6. **Slot4 32-byte stores (`flush_chunk_direct_avx2`).** `slot4_raw_buffers` is reachable only for
   `StreamPass::Slot8Fold16`, which is `StreamPassOf<FOLD_CHUNK = 1008, FOLD_STRIDE = 1024>`. The kernel's
   guard uses the same constants (`FOLD_OFFSET_MASK = 2047`, `FOLD_C_BYTES = 2016`). In safe `outq.rs`,
   a slot with `OVF_BIT` clear is only ever `id * 2048 + 2 * fill`, with `id < in_out` (`take_chunk`) and `fill <= 1008`.
   `push_thin_slot8`, `push_slow_lazy` and the kernel's own `s + w2` never take `rem` past 2016.
   Overflow and initial slots carry `OVF_BIT`, which fails the guard. A passing guard therefore
   gives `at + 32 <= id * 2048 + 2016 + 32 <= in_out * 2048 <= out.len()`. This holds even for
   `w = 0`, so it does not rest on `total >= 1`. It mirrors the bounds-checked safe twin
   `push_thin_slot8`, which writes `out[at..at + 32]`. The bytes past the fill are scratch
   that later pushes overwrite. `id * 2048` cannot wrap `u32` for any buffer under 4 GiB. If a
   product reached bit 31, it would only send the push down the slow path.
7. **`set_len` and front stores at kernel exit** keep the invariants above.

Everything outside `src/direct_mtf.rs` is `#![forbid(unsafe_code)]`.

## 3. Independent mixed-level sweep (`tests/mixed_level_reuse.rs`)

I wrote this without reusing the repair's generators. It builds 10 seeded files of two to five
concatenated streams each. Levels rise and fall at random, with at least one small-to-large
transition per file. Block contents vary across periodic low-byte prefixes, high-entropy
alphabets of 2 to 256 symbols, run-heavy data, text-like words and single bytes. Each file is
decoded through all 15 registered `direct_mtf` arms with sequential AVX2, the scalar twin, and the
parallel decoder at 1, 2 and 3 threads, where worker scratch is reused across blocks. The output is
compared byte-exactly with the input and with `mibz2::decode`.

| run | result |
|---|---|
| stable release | 150/150 exact; malformed sweep 3,240 arm-cases, 0 panics, 0 divergences (`data/release_fixed.txt`) |
| AddressSanitizer (nightly, release) | same, no ASan report (`data/asan_fixed_mixed_level_and_malformed.txt`) |
| AddressSanitizer with the call-site mutant | **not killed**: 150/150 still exact (`data/asan_callsite_mutant_mixed_level.txt`) |

**What this shows and does not show.** The sweep is a broad no-regression check for scratch reuse,
and with ASan it is a check for memory errors. It does **not** reach the flagged window. Neither the call-site mutant nor any natural mixed-level file hits it. The window needs
`len == 0` on reused scratch, a `ColumnDirect` entry at the larger level, and a first chunk covering
more rows than the old capacity. That narrowness confirms the repair's analysis. It is also why
the targeted regression in `ll_reserve.rs`, not random sweeps, is the guard that matters. The malformed sweep (12
truncations and 24 single-bit flips on each of six files) shows no panics and agreement on
failure. Every variant was rejected by shipped decoding too, mostly by CRC, so it exercised no
success-parity case. The probe's own suite covers malformed `ErrorKind` parity on 13 crafted cases.

This crate builds against #2398's tree. Its path dependency `../direct-mtf-rolling-slab-open` exists
once #2398 is merged, or at `cd35284c`.

## Commands

Run from `research/composition-probes/rolling-slab-b5-verification` unless another directory is named.
The toolchains were stable `rustc 1.99.1` and nightly `rustc 1.102.0`.

```sh
cargo test --release -- --nocapture
RUSTFLAGS=-Zsanitizer=address cargo +nightly test --release --target x86_64-unknown-linux-gnu -- --nocapture
# call-site mutant (reverted afterwards): in ../direct-mtf-rolling-slab-open/src/direct_mtf.rs replace
#   ensure_capacity(&mut self.st.ll, max_len);   (flush_chunk_column_avx2)
# with
#   if self.st.ll.capacity() < max_len { let add = max_len - self.st.ll.capacity(); self.st.ll.reserve(add); }
(cd ../rolling-slab-capacity-repair && RUSTFLAGS=-Zsanitizer=address cargo +nightly test --release \
   --target x86_64-unknown-linux-gnu --test ll_reserve reused_scratch)
(cd ../rolling-slab-capacity-repair && cargo +nightly miri test --test ll_reserve ensure_capacity)
```
