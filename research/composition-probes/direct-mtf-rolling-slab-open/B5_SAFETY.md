# B5 Safety Argument: `src/direct_mtf.rs` (`direct-mtf-rolling-slab-open`)

## 1. Scope of `unsafe`

All decoder library modules outside `src/direct_mtf.rs` (`src/open_core/{mod,outq,endpoint,lanes,cycle_tape,rolling_tape}.rs`, `src/stream_open.rs`, `src/pipeline.rs`, `src/fast_seg.rs`) enforce `#![forbid(unsafe_code)]`.

`src/direct_mtf.rs` enforces `#![deny(unsafe_op_in_unsafe_fn)]` and isolates `unsafe` exclusively to x86-64 AVX2/BMI2 intrinsics and two bounded slice writes inside `#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]` kernels, gated at runtime by `detect_avx2_bmi2()` (`avx2 && bmi1 && bmi2 && lzcnt && popcnt`) and `len <= CHUNK_LEN - 64`. A 100% safe portable scalar twin (`flush_chunk_direct_scalar`, `flush_chunk_column_scalar`, `flush_chunk_maximal_scalar`) exercises the exact same semantics on non-AVX2 platforms and under differential testing.

## 2. Site-by-Site Invariant Proofs

1. **CPU feature precondition (`detect_avx2_bmi2()`):**
   - `DirectMtfScratch::use_avx2` is set only when `is_x86_feature_detected!("avx2") && bmi1 && bmi2 && lzcnt && popcnt` all return `true` (and `force_scalar == false`).
   - Every `#[target_feature(...)]` function is invoked strictly inside `if self.st.use_avx2 && len <= CHUNK_LEN - 64`.

2. **Chunk bitmap prescan (`prescan_u8_avx2`):**
   - `chunk: &[u8; CHUNK_LEN]` (`CHUNK_LEN == 4224`), caller checks `len <= CHUNK_LEN - 64 == 4160`.
   - `n_words = len.div_ceil(64) <= 65`, so for every `wi < n_words`, `wi * 64 + 64 <= 4160 <= CHUNK_LEN`.
   - Both `_mm256_loadu_si256(ptr.add(wi * 64))` and `_mm256_loadu_si256(ptr.add(wi * 64 + 32))` read strictly inside `chunk[0..CHUNK_LEN]`, with no alignment requirement (`loadu`).
   - `BM_WORDS == 68`, so `n_words + 1 <= 66 < BM_WORDS`; trailing zero words `lit[n_words]`, `lit[n_words + 1]`, `one[n_words]`, `one[n_words + 1]` are strictly in bounds.

3. **MTF front/tail (`STEPS[32]`, `MtfState::front`, `MtfState::tail`, `mtf_second_avx2`):**
   - `MtfState` is `#[repr(C, align(64))]`, `front: [u8; 32]` at offset 0 (32B aligned), `tail: [u8; 224]` at offset 32 (32B aligned, `7 * 32 = 224` bytes).
   - `STEPS: [Step; 32]` has `Step` `#[repr(C, align(64))]`, with four 16-byte arrays `a, b, c, d` at offsets `0, 16, 32, 48` (all 16B aligned).
   - `nn = (*spw.add(tz)).wrapping_sub(1) as usize`:
     - `wi * 64 + tz < len <= CHUNK_LEN`, because `lit` bits at `>= len` are masked to zero in `prescan_u8_avx2` and `patches` are filtered by `idx < len`.
     - If `nn < 32`, `steps.add(nn)` is in bounds of `STEPS[0..32]` and 16B-aligned.
     - Otherwise `32 <= nn <= 255` (`u8::MAX`), so `t = nn - 32 <= 223 < 224`, valid for `mtf_second_avx2(tail_ptr, t, ...)`, which accesses `tail.add(t)` and `7` 32B-aligned rows `tail.add(32 * j)` (`0 <= j < 7`, `224` bytes).

4. **Cross-word run-bit read (`((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()`):**
   - `q = wi_prev * 64 + tz < len <= 4160`, so `from = q + 1 <= 4160`, `from >> 3 <= 520`.
   - `one: [u64; 68]` has `544` initialized bytes (`68 * 8 = 544 >= 520 + 8 = 528`), including two trailing zero `u64` words at `n_words` and `n_words + 1`. Unaligned `u64` read is strictly in bounds and cannot read uninitialized memory.

5. **Direct Slot4 32-byte XMM iota stores (`flush_chunk_direct_avx2`):**
   - `out_buf` and `slots` are obtained via safe `StreamPass::slot4_raw_buffers()` on `QueuesOf<FOLD_CHUNK=1008, FOLD_STRIDE=1024>`.
   - `QueuesOf::new` sets `in_out = (out.len() / 2048) as u32`, so `in_out * 2048 <= out.len()`.
   - Every slot `slots[a]` is initialized to `OVF_BIT` (`1 << 31`) and only cleared of `OVF_BIT` inside `QueuesOf::take_chunk` when `id < in_out`, setting `slots[a] = id * 2048` (`tail = id < in_out`, offset `rem = 0`).
   - The fast-path guard checks:
     1. `total <= 16` (on `u64`, before narrowing to `u32`, guaranteeing `1 <= wt <= 16` and `2 <= w2 <= 32`; note `total >= 1` because `_bzhi_u64` on a non-empty literal span has bit `span-1` or run weight `>= 1`);
     2. `(s & (OVF_BIT | FOLD_OFFSET_MASK)) + w2 <= FOLD_C_BYTES` where `FOLD_OFFSET_MASK = 2047` and `FOLD_C_BYTES = 2016`.
   - Because `OVF_BIT = 1 << 31 > FOLD_C_BYTES`, passing the guard proves BOTH `s & OVF_BIT == 0` (so `tail = s >> 11 < in_out`) AND `rem = s & 2047 <= 2016 - w2 <= 2014`.
   - Therefore `at = (tail as usize) * 2048 + (rem as usize)` satisfies:
     `at + 32 <= (in_out - 1) * 2048 + 2014 + 32 = in_out * 2048 - 2 < out_buf.len()`.
   - Thus the two 128-bit `_mm_storeu_si128` stores to `dst` and `dst.add(16)` (`dst = out_buf.as_mut_ptr().add(at)`) write 32 unaligned bytes strictly within `out_buf[0..out_buf.len()]` with zero dirty YMM state in the hot loop, verified also by `debug_assert!(at + 32 <= out_buf.len())`.

6. **ColumnDirect `ll` writes (`flush_chunk_column_avx2`):**
   - Before entering the loop, `ensure_capacity(&mut self.st.ll, max_len)` establishes `ll.capacity() >= max_len`: when `capacity < max_len` it calls `reserve(max_len - len)` (`len <= capacity < max_len`, so no underflow), and `Vec::reserve(n)` guarantees `capacity >= len + n = max_len`; it then `assert!`s the floor, so a violated invariant panics before any raw pointer is taken.
   - *Correction (2026-12-06, flag `2026-12-02-rolling-slab-column-reserve`):* the reviewed head `bb923006` used `reserve(max_len - capacity)` here and claimed the same guarantee. That claim was false: `reserve` is relative to `len`, and `reset_block` clears `ll` while keeping its capacity, so reused scratch with `len == 0` and `max_len / 2 <= capacity < max_len` (a level-1 block followed by a level-2 block) stayed below `max_len`, and a first chunk covering more rows than the old capacity wrote past the allocation. `tests/ll_reserve.rs` reaches exactly this state end to end. The safe bail path (`bail_chunk0_to_column_direct`) used the same expression; it only wrote through `resize`, so it was not unsound, but it now uses the same helper.
   - Single-byte write checks `ll_len >= max_len` (returning `Err(BlockTooLong)` after `ll.set_len(ll_len)`), so `*ll_base.add(ll_len) = c` writes strictly within `0..max_len <= ll.capacity()`.
   - Multi-byte run checks `total > max_len as u64 || ll_len + t_us > max_len`, so `write_bytes(ll_base.add(ll_len), c, t_us)` writes strictly within `0..max_len <= ll.capacity()`.
   - `ll.set_len(ll_len)` is called on every exit path with `ll[..ll_len]` fully initialized.

7. **Chunk-0 / `KeepMaxRuns` AVX2 MTF (`flush_chunk_maximal_avx2`):**
   - Uses the exact same proven `prescan_u8_avx2`, `STEPS[32]`, `mtf_second_avx2`, and cross-word `one` bitmap reads as items 2–4; all run emissions use safe `Vec::push` into `self.st.maximal`.

## 3. Verification & Independent Review Obligation

- **Differential testing (`cargo test --release`):** AVX2 path vs pure-safe scalar twin across all deterministic corpora (`keyed_r08`, `keyed_r13`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`), `open_low_rn`, `open_mid_rn`, `open_low_rn_runts`, adversarial fixtures (`alpha258`, `cross_chunk_run`, `multistream_4x`, `false_magic_8x`, chimeric, homogeneous `c==count`, periodic), 13/13 malformed `ErrorKind` cases, and 24 seeded fuzz streams across alphabet sizes `1..256` and levels `1..9`.
- **Mutation & sanitizer / Miri scope:** Safe scalar twin and `open_core` contain zero `unsafe`; AVX2 intrinsics are verified by differential parity against the safe scalar twin and `mibz2::decode` plus explicit boundary mutation tests (chunk boundary `1008`, epoch boundary `65536`, `mark` boundary, non-injective `seq_to_unseq`).
- **B5 merge gate:** Because `src/direct_mtf.rs` introduces new `unsafe` code, this PR is NOT self-merged and awaits independent B5 adversarial review before integration.
