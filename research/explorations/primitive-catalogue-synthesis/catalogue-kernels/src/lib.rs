//! Clean-room implementations of the external/literature primitive catalogue.
//!
//! Every public wrapper dispatches at runtime via `is_x86_feature_detected!`
//! (never CPU model-name checks) and falls back to the `#![forbid(unsafe_code)]`
//! implementation in [`reference`]. Zero third-party code is vendored; every
//! primitive credits its source specification or paper.

pub mod reference;
pub mod simd;

pub use reference::{
    build_bipsi_symbol_rows, build_first_symbols_coarse, chase_k4, fib_chain_marks,
    fse_decode_stream, huff_dtable_x2_decode, huff_two_level_decode, lookup_first_symbol_coarse,
    merge_path_diagonal, merge_sorted_u32, mtf_shift_byte, multisplit_256,
    pass1_classify_thick, pass1_gap_profile, pass1_thin_hist, pass1_thin_order,
    pointer_jump_step, streamvbyte_pack, tiled_histogram_u8, transpose_256_u32,
    wavelet_step, FseEntry, HuffEntry, HuffX2Entry, Rank512Dir,
};
pub use simd::{
    build_compact_u32_lut, build_compact_u8_lut, build_mtf_shuf_lut, build_repeat_table,
    build_svb_decode_lut,
};

/// Carryless 64-bit prefix-XOR over a slice of bitmasks.
pub fn prefix_xor_batch(masks: &[u64], out: &mut [u64]) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("sse2")
        {
            // SAFETY: pclmulqdq and sse2 were just verified via runtime detection.
            unsafe {
                simd::prefix_xor_clmul_batch(masks, out);
            }
            return;
        }
    }
    reference::prefix_xor_batch(masks, out);
}

/// Extract indices of all set bits from `masks` into `out`.
pub fn bitmask_to_indices(masks: &[u64], out: &mut Vec<u32>) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("bmi1") {
            // SAFETY: bmi1 was just verified via runtime detection.
            return unsafe { simd::bitmask_to_indices_bmi1(masks, out) };
        }
    }
    reference::bitmask_to_indices(masks, out)
}

/// Two-nibble byte-class classifier (`lo_lut[b & 0xf] & hi_lut[b >> 4]`).
pub fn nibble_classify(bytes: &[u8], lo_lut: &[u8; 16], hi_lut: &[u8; 16], out: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: avx2 was just verified via runtime detection.
            unsafe {
                simd::nibble_classify_avx2(bytes, lo_lut, hi_lut, out);
            }
            return;
        }
    }
    reference::nibble_classify(bytes, lo_lut, hi_lut, out);
}

/// Count occurrences of `target` byte in `bytes`.
pub fn count_eq_u8(bytes: &[u8], target: u8) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("popcnt")
        {
            // SAFETY: avx2 and popcnt were just verified via runtime detection.
            return unsafe { simd::count_eq_u8_avx2(bytes, target) };
        }
    }
    reference::count_eq_u8(bytes, target)
}

/// Scan maximal zero-byte runs in `data`, appending run lengths to `out_lens`.
pub fn zero_run_scan(data: &[u8], out_lens: &mut Vec<u32>) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("bmi1")
        {
            // SAFETY: avx2 and bmi1 were just verified via runtime detection.
            return unsafe { simd::zero_run_scan_avx2(data, out_lens) };
        }
    }
    reference::zero_run_scan(data, out_lens)
}

/// Stable byte stream compaction using `mask_bits` (1 bit per byte) and precomputed LUT.
pub fn compact_u8(
    vals: &[u8],
    mask_bits: &[u64],
    lut: &[[u8; 8]; 256],
    out: &mut Vec<u8>,
) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("ssse3")
            && std::arch::is_x86_feature_detected!("popcnt")
        {
            // SAFETY: ssse3 and popcnt were just verified via runtime detection.
            return unsafe { simd::compact_u8_pshufb(vals, mask_bits, lut, out) };
        }
    }
    let _ = lut;
    reference::compact_u8(vals, mask_bits, out)
}

/// Stable u32 stream compaction using `mask_bits` (1 bit per element) and precomputed LUT.
pub fn compact_u32(
    vals: &[u32],
    mask_bits: &[u64],
    lut: &[[u32; 8]; 256],
    out: &mut Vec<u32>,
) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("popcnt")
        {
            // SAFETY: avx2 and popcnt were just verified via runtime detection.
            return unsafe { simd::compact_u32_vpermd(vals, mask_bits, lut, out) };
        }
    }
    let _ = lut;
    reference::compact_u32(vals, mask_bits, out)
}

/// Exclusive wrapping prefix sum over `u32` slice; returns total sum.
pub fn exclusive_prefix_sum_u32(vals: &[u32], out: &mut [u32]) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: avx2 was just verified via runtime detection.
            return unsafe { simd::exclusive_prefix_sum_u32_avx2(vals, out) };
        }
    }
    reference::exclusive_prefix_sum_u32(vals, out)
}

/// 16-lane exclusive prefix sum returning non-zero bitmask.
pub fn prefix_bigrams_16(vals: &[u32; 16], sum: &mut u32, out: &mut [u32; 16]) -> u16 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("sse2") {
            // SAFETY: sse2 was just verified via runtime detection.
            return unsafe { simd::prefix_bigrams_16_sse2(vals, sum, out) };
        }
    }
    reference::prefix_bigrams_16(vals, sum, out)
}

/// In-word `select64(word, k)` (0-indexed; returns 64 if fewer than `k + 1` set bits).
pub fn select64(word: u64, k: u32) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("bmi2")
            && std::arch::is_x86_feature_detected!("bmi1")
        {
            // SAFETY: bmi2 and bmi1 were just verified via runtime detection.
            return unsafe { simd::select64_bmi2(word, k) };
        }
    }
    reference::select64(word, k)
}

/// 64-bit PDEP batch operation.
pub fn pdep64_batch(src: &[u64], mask: &[u64], out: &mut [u64]) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("bmi2") {
            // SAFETY: bmi2 was just verified via runtime detection.
            unsafe {
                simd::pdep64_bmi2_batch(src, mask, out);
            }
            return;
        }
    }
    for ((d, &s), &m) in out.iter_mut().zip(src.iter()).zip(mask.iter()) {
        *d = reference::pdep64(s, m);
    }
}

/// 64-bit PEXT batch operation.
pub fn pext64_batch(src: &[u64], mask: &[u64], out: &mut [u64]) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("bmi2") {
            // SAFETY: bmi2 was just verified via runtime detection.
            unsafe {
                simd::pext64_bmi2_batch(src, mask, out);
            }
            return;
        }
    }
    for ((d, &s), &m) in out.iter_mut().zip(src.iter()).zip(mask.iter()) {
        *d = reference::pext64(s, m);
    }
}

/// StreamVByte unpack of `count` integers using precomputed shuffle and length LUTs.
pub fn streamvbyte_unpack(
    keys: &[u8],
    data: &[u8],
    count: usize,
    shuf_lut: &[[u8; 16]; 256],
    len_lut: &[u8; 256],
    out: &mut [u32],
) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("ssse3") {
            // SAFETY: ssse3 was just verified via runtime detection.
            unsafe {
                simd::streamvbyte_unpack_ssse3(keys, data, count, shuf_lut, len_lut, out);
            }
            return;
        }
    }
    let _ = (shuf_lut, len_lut);
    reference::streamvbyte_unpack(keys, data, count, out);
}

/// RLE1 equal-quartet detector returning starting indices of 4 equal consecutive bytes.
pub fn rle1_quartet_scan(bytes: &[u8], out: &mut Vec<u32>) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("bmi1")
        {
            // SAFETY: avx2 and bmi1 were just verified via runtime detection.
            return unsafe { simd::rle1_quartet_scan_avx2(bytes, out) };
        }
    }
    reference::rle1_quartet_scan(bytes, out)
}

/// CRC-32/BZIP2 (MSB-first, poly 0x04C11DB7) from initial register `seed`.
pub fn crc32_bzip2(bytes: &[u8], seed: u32) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("ssse3")
            && std::arch::is_x86_feature_detected!("sse4.1")
        {
            // SAFETY: pclmulqdq, ssse3, and sse4.1 were just verified via runtime detection.
            return unsafe { simd::crc32_bzip2_pclmul(bytes, seed) };
        }
    }
    reference::crc32_bzip2(bytes, seed)
}

/// Periodic repeat fill for periods `1..=15` into `out[..len]`.
pub fn periodic_repeat_fill(
    pattern: &[u8],
    len: usize,
    table: &[[u8; 16]; 16],
    out: &mut [u8],
) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("ssse3") {
            // SAFETY: ssse3 was just verified via runtime detection.
            unsafe {
                simd::periodic_repeat_fill_ssse3(pattern, len, table, out);
            }
            return;
        }
    }
    let _ = table;
    reference::periodic_repeat_fill(pattern, len, out);
}

/// Run-lanes LF table scatter with 16-row uniform-run fast path.
pub fn run_lanes_scatter(ll: &[u8], counts: &[u32; 256], tt: &mut [u32]) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("sse2") {
            // SAFETY: sse2 was just verified via runtime detection.
            unsafe {
                simd::run_lanes_scatter_sse2(ll, counts, tt);
            }
            return;
        }
    }
    reference::run_lanes_scatter(ll, counts, tt);
}

/// 8-lane gather chase step (priced against scalar `chase_k4`).
pub fn chase_k8(edges: &[u32], starts: [u32; 8], steps: usize, mask: u32) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: avx2 was just verified via runtime detection.
            return unsafe { simd::chase_vpgatherdd_k8(edges, starts, steps, mask) };
        }
    }
    // Portable fallback: two 4-lane chases XORed together.
    let a = reference::chase_k4(
        edges,
        [starts[0], starts[1], starts[2], starts[3]],
        steps,
        mask,
    );
    let b = reference::chase_k4(
        edges,
        [starts[4], starts[5], starts[6], starts[7]],
        steps,
        mask,
    );
    a ^ b
}

/// Overlapping chunk wildcopy (requires `len + 32` slack on both `src` and `dst` for AVX2 fast path).
///
/// Note: when the AVX2 fast path runs, up to 31 slack bytes in `dst[len..len + 32]`
/// may be overwritten (same convention as `ZSTD_wildcopy`).
pub fn wildcopy_bytes(src: &[u8], dst: &mut [u8], len: usize) {
    assert!(src.len() >= len && dst.len() >= len, "wildcopy slice too short");
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && src.len() >= len + 32
            && dst.len() >= len + 32
        {
            // SAFETY: avx2 detected; both slices have at least `len + 32` bytes so every
            // 32-byte load/store at `i < len` stays strictly in bounds and non-overlapping
            // (borrow checker guarantees `src` and `dst` cannot alias).
            unsafe {
                simd::wildcopy_32_avx2(src.as_ptr(), dst.as_mut_ptr(), len);
            }
            return;
        }
    }
    reference::wildcopy_bytes(src, dst, len);
}

/// 3-shuffle branchless MTF near-move (`0..32`) with safe fallback for `idx >= 32`
/// (dead-end row 140 V3/V3b mechanism, unmeasured on i9-10900K).
pub fn mtf_front_shift(state: &mut [u8; 256], idx: u8, shuf_lut: &[[u8; 16]; 16]) -> u8 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("ssse3") {
            // SAFETY: ssse3 was just verified via runtime detection.
            return unsafe { simd::mtf_front_shift_ssse3(state, idx, shuf_lut) };
        }
    }
    let _ = shuf_lut;
    reference::mtf_shift_byte(state, idx)
}
