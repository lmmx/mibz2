//! Clean-room x86-64 AVX2 / BMI1 / BMI2 / SSSE3 / PCLMULQDQ kernels for the
//! primitive catalogue. Every `unsafe` block carries an explicit SAFETY comment
//! and is audited in `B5.md` and `B5_REVIEW.md`.
//!
//! Runtime ISA detection uses `is_x86_feature_detected!` only — NEVER CPU
//! model-name checks.

#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

/// 64-bit carryless prefix-XOR using 128-bit PCLMULQDQ
/// (cf. simdjson haswell/bitmask.h, Apache-2.0, 3964a5a2).
///
/// # Safety
/// Caller must ensure the `pclmulqdq` and `sse2` CPU features are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse2")]
pub unsafe fn prefix_xor_clmul_batch(masks: &[u64], out: &mut [u64]) {
    let n = masks.len().min(out.len());
    let all_ones = _mm_set1_epi8(-1i8);
    for i in 0..n {
        // SAFETY: i < n <= masks.len() and out.len().
        let m = *masks.get_unchecked(i);
        let v = _mm_set_epi64x(0, m as i64);
        let r = _mm_clmulepi64_si128(v, all_ones, 0);
        *out.get_unchecked_mut(i) = _mm_cvtsi128_si64(r) as u64;
    }
}

/// Unrolled bitmask-to-index extraction using TZCNT + BLSR
/// (cf. simdjson haswell/bitmanipulation.h, Apache-2.0, 3964a5a2).
///
/// # Safety
/// Caller must ensure `bmi1` is enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi1")]
pub unsafe fn bitmask_to_indices_bmi1(masks: &[u64], out: &mut Vec<u32>) -> usize {
    let start = out.len();
    for (wi, &m0) in masks.iter().enumerate() {
        let base = (wi as u32) * 64;
        let mut m = m0;
        let pop = m.count_ones() as usize;
        out.reserve(pop);
        let mut dst = out.as_mut_ptr().add(out.len());
        while m != 0 {
            let tz = _tzcnt_u64(m) as u32;
            // SAFETY: reserved exactly `pop` slots for the `pop` set bits in `m0`.
            dst.write(base + tz);
            dst = dst.add(1);
            m = _blsr_u64(m);
        }
        out.set_len(out.len() + pop);
    }
    out.len() - start
}

/// Two-nibble AVX2 vpshufb parallel byte-class classifier
/// (Langdale & Lemire, VLDB 2019; simdjson, Apache-2.0, 3964a5a2).
///
/// # Safety
/// Caller must ensure `avx2` is enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn nibble_classify_avx2(
    bytes: &[u8],
    lo_lut: &[u8; 16],
    hi_lut: &[u8; 16],
    out: &mut [u8],
) {
    let n = bytes.len().min(out.len());
    let lo_v = _mm256_broadcastsi128_si256(_mm_loadu_si128(lo_lut.as_ptr() as *const __m128i));
    let hi_v = _mm256_broadcastsi128_si256(_mm_loadu_si128(hi_lut.as_ptr() as *const __m128i));
    let nib_mask = _mm256_set1_epi8(0x0f);
    let mut i = 0usize;
    while i + 32 <= n {
        // SAFETY: i + 32 <= n <= bytes.len() and out.len().
        let v = _mm256_loadu_si256(bytes.as_ptr().add(i) as *const __m256i);
        let lo = _mm256_and_si256(v, nib_mask);
        let hi = _mm256_and_si256(_mm256_srli_epi16(v, 4), nib_mask);
        let cls = _mm256_and_si256(_mm256_shuffle_epi8(lo_v, lo), _mm256_shuffle_epi8(hi_v, hi));
        _mm256_storeu_si256(out.as_mut_ptr().add(i) as *mut __m256i, cls);
        i += 32;
    }
    while i < n {
        let b = bytes[i];
        out[i] = lo_lut[(b & 0x0f) as usize] & hi_lut[(b >> 4) as usize];
        i += 1;
    }
}

/// AVX2 byte-predicate match counter (vpcmpeqb + vpmovmskb + popcnt).
///
/// # Safety
/// Caller must ensure `avx2` and `popcnt` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,popcnt")]
pub unsafe fn count_eq_u8_avx2(bytes: &[u8], target: u8) -> u32 {
    let n = bytes.len();
    let tv = _mm256_set1_epi8(target as i8);
    let mut i = 0usize;
    let mut total = 0u32;
    while i + 64 <= n {
        // SAFETY: i + 64 <= n <= bytes.len().
        let v0 = _mm256_loadu_si256(bytes.as_ptr().add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(bytes.as_ptr().add(i + 32) as *const __m256i);
        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, tv)) as u32;
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v1, tv)) as u32;
        total += m0.count_ones() + m1.count_ones();
        i += 64;
    }
    while i + 32 <= n {
        let v0 = _mm256_loadu_si256(bytes.as_ptr().add(i) as *const __m256i);
        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, tv)) as u32;
        total += m0.count_ones();
        i += 32;
    }
    while i < n {
        total += (bytes[i] == target) as u32;
        i += 1;
    }
    total
}

/// AVX2 zero-run scanner (vpcmpeqb + vpmovmskb + tzcnt).
///
/// # Safety
/// Caller must ensure `avx2` and `bmi1` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
pub unsafe fn zero_run_scan_avx2(data: &[u8], out_lens: &mut Vec<u32>) -> usize {
    let start = out_lens.len();
    let n = data.len();
    let zero = _mm256_setzero_si256();
    let mut i = 0usize;
    let mut run = 0u32;
    while i + 32 <= n {
        // SAFETY: i + 32 <= n <= data.len().
        let v = _mm256_loadu_si256(data.as_ptr().add(i) as *const __m256i);
        let zm = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, zero)) as u32;
        if zm == u32::MAX {
            run += 32;
            i += 32;
            continue;
        }
        if zm == 0 {
            if run != 0 {
                out_lens.push(run);
                run = 0;
            }
            i += 32;
            continue;
        }
        // Mixed 32-byte chunk: exact byte transition walk inside this chunk
        let mut off = 0usize;
        if run != 0 {
            let lead = (!zm).trailing_zeros() as usize;
            run += lead as u32;
            out_lens.push(run);
            run = 0;
            off = lead;
        }
        let mut rem_z = zm >> off;
        while off < 32 {
            if rem_z == 0 {
                break;
            }
            let skip = rem_z.trailing_zeros() as usize;
            off += skip;
            if off >= 32 {
                break;
            }
            rem_z >>= skip;
            let len = (!rem_z).trailing_zeros() as usize;
            let len = len.min(32 - off);
            if off + len == 32 {
                run = len as u32;
                break;
            }
            out_lens.push(len as u32);
            off += len;
            rem_z >>= len;
        }
        i += 32;
    }
    while i < n {
        if data[i] == 0 {
            run += 1;
        } else if run != 0 {
            out_lens.push(run);
            run = 0;
        }
        i += 1;
    }
    if run != 0 {
        out_lens.push(run);
    }
    out_lens.len() - start
}

/// 256-entry 8-byte pshufb byte-compaction LUT builder (compile/init once).
pub fn build_compact_u8_lut() -> [[u8; 8]; 256] {
    let mut lut = [[0xffu8; 8]; 256];
    for m in 0..256usize {
        let mut k = 0usize;
        for b in 0..8usize {
            if (m >> b) & 1 != 0 {
                lut[m][k] = b as u8;
                k += 1;
            }
        }
    }
    lut
}

/// AVX2/SSSE3 byte stream compaction (filter_pack u8 via 256-entry pshufb LUT).
///
/// # Safety
/// Caller must ensure `ssse3` and `popcnt` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,popcnt")]
pub unsafe fn compact_u8_pshufb(
    vals: &[u8],
    mask_bits: &[u64],
    lut: &[[u8; 8]; 256],
    out: &mut Vec<u8>,
) -> usize {
    let start = out.len();
    let n = vals.len();
    let mut total_keep = 0usize;
    let n_words = (n + 63) / 64;
    for wi in 0..n_words {
        let valid = (n - wi * 64).min(64);
        let valid_mask = if valid == 64 { u64::MAX } else { (1u64 << valid) - 1 };
        total_keep += (mask_bits.get(wi).copied().unwrap_or(0) & valid_mask).count_ones() as usize;
    }
    out.reserve(total_keep + 8);
    let base_ptr = out.as_mut_ptr().add(out.len());
    let mut wp = 0usize;
    let mut i = 0usize;
    while i + 8 <= n {
        let wi = i >> 6;
        let shift = i & 63;
        let m8 = ((mask_bits.get(wi).copied().unwrap_or(0) >> shift) & 0xff) as usize;
        // SAFETY: i + 8 <= n; we write 8 bytes into reserved `total_keep + 8` capacity.
        let v = _mm_loadl_epi64(vals.as_ptr().add(i) as *const __m128i);
        let sh = _mm_loadl_epi64(lut.get_unchecked(m8).as_ptr() as *const __m128i);
        let compacted = _mm_shuffle_epi8(v, sh);
        _mm_storel_epi64(base_ptr.add(wp) as *mut __m128i, compacted);
        wp += m8.count_ones() as usize;
        i += 8;
    }
    while i < n {
        let wi = i >> 6;
        let bit = i & 63;
        if (mask_bits.get(wi).copied().unwrap_or(0) >> bit) & 1 != 0 {
            base_ptr.add(wp).write(vals[i]);
            wp += 1;
        }
        i += 1;
    }
    out.set_len(out.len() + wp);
    out.len() - start
}

/// 256-entry 8-lane u32 vpermd compaction LUT builder.
pub fn build_compact_u32_lut() -> [[u32; 8]; 256] {
    let mut lut = [[0u32; 8]; 256];
    for m in 0..256usize {
        let mut k = 0usize;
        for b in 0..8usize {
            if (m >> b) & 1 != 0 {
                lut[m][k] = b as u32;
                k += 1;
            }
        }
    }
    lut
}

/// AVX2 u32 stream compaction via 256-entry vpermd LUT + popcnt advance.
///
/// # Safety
/// Caller must ensure `avx2` and `popcnt` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,popcnt")]
pub unsafe fn compact_u32_vpermd(
    vals: &[u32],
    mask_bits: &[u64],
    lut: &[[u32; 8]; 256],
    out: &mut Vec<u32>,
) -> usize {
    let start = out.len();
    let n = vals.len();
    let mut total_keep = 0usize;
    let n_words = (n + 63) / 64;
    for wi in 0..n_words {
        let valid = (n - wi * 64).min(64);
        let valid_mask = if valid == 64 { u64::MAX } else { (1u64 << valid) - 1 };
        total_keep += (mask_bits.get(wi).copied().unwrap_or(0) & valid_mask).count_ones() as usize;
    }
    out.reserve(total_keep + 8);
    let base_ptr = out.as_mut_ptr().add(out.len());
    let mut wp = 0usize;
    let mut i = 0usize;
    while i + 8 <= n {
        let wi = i >> 6;
        let shift = i & 63;
        let m8 = ((mask_bits.get(wi).copied().unwrap_or(0) >> shift) & 0xff) as usize;
        // SAFETY: i + 8 <= n; capacity reserved for `total_keep + 8` u32 elements.
        let v = _mm256_loadu_si256(vals.as_ptr().add(i) as *const __m256i);
        let idx = _mm256_loadu_si256(lut.get_unchecked(m8).as_ptr() as *const __m256i);
        let compacted = _mm256_permutevar8x32_epi32(v, idx);
        _mm256_storeu_si256(base_ptr.add(wp) as *mut __m256i, compacted);
        wp += m8.count_ones() as usize;
        i += 8;
    }
    while i < n {
        let wi = i >> 6;
        let bit = i & 63;
        if (mask_bits.get(wi).copied().unwrap_or(0) >> bit) & 1 != 0 {
            base_ptr.add(wp).write(vals[i]);
            wp += 1;
        }
        i += 1;
    }
    out.set_len(out.len() + wp);
    out.len() - start
}

/// AVX2 8-wide lane-doubling exclusive prefix sum (cf. FastPFor, Apache-2.0, f6afa889).
///
/// # Safety
/// Caller must ensure `avx2` is enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn exclusive_prefix_sum_u32_avx2(vals: &[u32], out: &mut [u32]) -> u32 {
    let n = vals.len().min(out.len());
    let mut carry = _mm256_setzero_si256();
    let mut i = 0usize;
    while i + 8 <= n {
        // SAFETY: i + 8 <= n <= vals.len() and out.len().
        let x = _mm256_loadu_si256(vals.as_ptr().add(i) as *const __m256i);
        // Intra-128-bit lane inclusive scan
        let s1 = _mm256_add_epi32(x, _mm256_slli_si256(x, 4));
        let s2 = _mm256_add_epi32(s1, _mm256_slli_si256(s1, 8));
        // Add lower lane's final sum (elem 3) to upper lane (elems 4..7)
        let lo_sum = _mm256_permute2x128_si256(s2, s2, 0x00);
        let lo_bcast = _mm256_shuffle_epi32(lo_sum, 0xff);
        let hi_add = _mm256_permute2x128_si256(_mm256_setzero_si256(), lo_bcast, 0x20);
        let inc = _mm256_add_epi32(_mm256_add_epi32(s2, hi_add), carry);
        let exc = _mm256_sub_epi32(inc, x);
        _mm256_storeu_si256(out.as_mut_ptr().add(i) as *mut __m256i, exc);
        // Broadcast element 7 of `inc` into all lanes of `carry`
        let hi_lane = _mm256_permute2x128_si256(inc, inc, 0x11);
        carry = _mm256_shuffle_epi32(hi_lane, 0xff);
        i += 8;
    }
    let mut acc = _mm256_cvtsi256_si32(carry) as u32;
    while i < n {
        out[i] = acc;
        acc = acc.wrapping_add(vals[i]);
        i += 1;
    }
    acc
}

/// SSE2 16-lane prefix sum with all-zero fast skip & non-zero mask
/// (cf. libsais v2.12.3 libsais_unbwt_prefix_bigrams, Apache-2.0 WITH LLVM-exception).
///
/// # Safety
/// Caller must ensure `sse2` is enabled.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "sse2")]
pub unsafe fn prefix_bigrams_16_sse2(vals: &[u32; 16], sum: &mut u32, out: &mut [u32; 16]) -> u16 {
    let p = vals.as_ptr() as *const __m128i;
    let c0 = _mm_loadu_si128(p);
    let c1 = _mm_loadu_si128(p.add(1));
    let c2 = _mm_loadu_si128(p.add(2));
    let c3 = _mm_loadu_si128(p.add(3));
    let s = _mm_set1_epi32(*sum as i32);
    let z = _mm_setzero_si128();
    let op = out.as_mut_ptr() as *mut __m128i;
    if _mm_movemask_epi8(_mm_cmpeq_epi32(_mm_or_si128(_mm_or_si128(c0, c1), _mm_or_si128(c2, c3)), z)) == 0xffff {
        _mm_storeu_si128(op, s);
        _mm_storeu_si128(op.add(1), s);
        _mm_storeu_si128(op.add(2), s);
        _mm_storeu_si128(op.add(3), s);
        return 0;
    }
    let e0 = _mm_add_epi32(c0, _mm_slli_si128(c0, 4));
    let e0 = _mm_add_epi32(_mm_add_epi32(e0, _mm_slli_si128(e0, 8)), s);
    let e1 = _mm_add_epi32(c1, _mm_slli_si128(c1, 4));
    let e1 = _mm_add_epi32(_mm_add_epi32(e1, _mm_slli_si128(e1, 8)), _mm_shuffle_epi32(e0, 0xff));
    let e2 = _mm_add_epi32(c2, _mm_slli_si128(c2, 4));
    let e2 = _mm_add_epi32(_mm_add_epi32(e2, _mm_slli_si128(e2, 8)), _mm_shuffle_epi32(e1, 0xff));
    let e3 = _mm_add_epi32(c3, _mm_slli_si128(c3, 4));
    let e3 = _mm_add_epi32(_mm_add_epi32(e3, _mm_slli_si128(e3, 8)), _mm_shuffle_epi32(e2, 0xff));
    _mm_storeu_si128(op, _mm_sub_epi32(e0, c0));
    _mm_storeu_si128(op.add(1), _mm_sub_epi32(e1, c1));
    _mm_storeu_si128(op.add(2), _mm_sub_epi32(e2, c2));
    _mm_storeu_si128(op.add(3), _mm_sub_epi32(e3, c3));
    *sum = _mm_cvtsi128_si32(_mm_shuffle_epi32(e3, 0xff)) as u32;
    let m0 = _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(c0, z))) as u16;
    let m1 = _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(c1, z))) as u16;
    let m2 = _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(c2, z))) as u16;
    let m3 = _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(c3, z))) as u16;
    0xffff & !(m0 | (m1 << 4) | (m2 << 8) | (m3 << 12))
}

/// BMI2 in-word select64(word, k) via PDEP + TZCNT
/// (clean-room from Pandey et al. SIGMOD 2017; NOT sdsl-lite).
///
/// # Safety
/// Caller must ensure `bmi2` and `bmi1` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2,bmi1")]
pub unsafe fn select64_bmi2(word: u64, k: u32) -> u32 {
    if k >= 64 {
        return 64;
    }
    let deposited = _pdep_u64(1u64 << k, word);
    if deposited == 0 {
        64
    } else {
        _tzcnt_u64(deposited) as u32
    }
}

/// BMI2 64-bit PDEP batch wrapper.
///
/// # Safety
/// Caller must ensure `bmi2` is enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
pub unsafe fn pdep64_bmi2_batch(src: &[u64], mask: &[u64], out: &mut [u64]) {
    let n = src.len().min(mask.len()).min(out.len());
    for i in 0..n {
        *out.get_unchecked_mut(i) = _pdep_u64(*src.get_unchecked(i), *mask.get_unchecked(i));
    }
}

/// BMI2 64-bit PEXT batch wrapper.
///
/// # Safety
/// Caller must ensure `bmi2` is enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
pub unsafe fn pext64_bmi2_batch(src: &[u64], mask: &[u64], out: &mut [u64]) {
    let n = src.len().min(mask.len()).min(out.len());
    for i in 0..n {
        *out.get_unchecked_mut(i) = _pext_u64(*src.get_unchecked(i), *mask.get_unchecked(i));
    }
}

/// Build 256-entry StreamVByte decode shuffle table (16 bytes per control byte).
pub fn build_svb_decode_lut() -> ([[u8; 16]; 256], [u8; 256]) {
    let mut shuf = [[0x80u8; 16]; 256];
    let mut lens = [0u8; 256];
    for key in 0..256usize {
        let mut off = 0u8;
        for j in 0..4usize {
            let nb = ((key >> (2 * j)) & 3) as u8 + 1;
            for b in 0..nb {
                shuf[key][j * 4 + b as usize] = off + b;
            }
            off += nb;
        }
        lens[key] = off;
    }
    (shuf, lens)
}

/// StreamVByte SSSE3 pshufb 4x-u32 unpack (cf. lemire/streamvbyte, Apache-2.0, 08954999).
///
/// # Safety
/// Caller must ensure `ssse3` is enabled. Buffer bounds (`out.len() >= count`,
/// `keys.len() >= count.div_ceil(4)`, and tail `pos + nb <= data.len()`) are checked at runtime.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
pub unsafe fn streamvbyte_unpack_ssse3(
    keys: &[u8],
    data: &[u8],
    count: usize,
    shuf_lut: &[[u8; 16]; 256],
    len_lut: &[u8; 256],
    out: &mut [u32],
) {
    assert!(out.len() >= count, "out buffer too short for count");
    assert!(keys.len() >= count.div_ceil(4), "keys buffer too short for count");
    let mut pos = 0usize;
    let mut i = 0usize;
    let mut ki = 0usize;
    while i + 4 <= count && pos + 16 <= data.len() {
        let key = keys[ki] as usize;
        // SAFETY: pos + 16 <= data.len(), i + 4 <= count <= out.len().
        let src = _mm_loadu_si128(data.as_ptr().add(pos) as *const __m128i);
        let sh = _mm_loadu_si128(shuf_lut.get_unchecked(key).as_ptr() as *const __m128i);
        let decoded = _mm_shuffle_epi8(src, sh);
        _mm_storeu_si128(out.as_mut_ptr().add(i) as *mut __m128i, decoded);
        pos += *len_lut.get_unchecked(key) as usize;
        i += 4;
        ki += 1;
    }
    while i < count {
        let code = (keys[i >> 2] >> (2 * (i & 3))) & 3;
        let nb = (code + 1) as usize;
        assert!(pos + nb <= data.len(), "truncated streamvbyte data");
        let mut buf = [0u8; 4];
        buf[..nb].copy_from_slice(&data[pos..pos + nb]);
        out[i] = u32::from_le_bytes(buf);
        pos += nb;
        i += 1;
    }
}

/// AVX2 2-load equal-quartet RLE1 detector (128B unrolled; dead-end row 50).
///
/// # Safety
/// Caller must ensure `avx2` and `bmi1` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
pub unsafe fn rle1_quartet_scan_avx2(bytes: &[u8], out: &mut Vec<u32>) -> usize {
    let start = out.len();
    let n = bytes.len();
    if n < 4 {
        return 0;
    }
    let mut i = 0usize;
    while i + 35 <= n {
        // SAFETY: i + 35 <= n => loads at i..i+32 and i+1..i+33, i+2..i+34, i+3..i+35 all in bounds.
        let ptr = bytes.as_ptr().add(i);
        let a = _mm256_loadu_si256(ptr as *const __m256i);
        let b = _mm256_loadu_si256(ptr.add(1) as *const __m256i);
        let c = _mm256_loadu_si256(ptr.add(2) as *const __m256i);
        let d = _mm256_loadu_si256(ptr.add(3) as *const __m256i);
        let eq01 = _mm256_cmpeq_epi8(a, b);
        let eq23 = _mm256_cmpeq_epi8(c, d);
        let eq12 = _mm256_cmpeq_epi8(b, c);
        let all = _mm256_and_si256(_mm256_and_si256(eq01, eq23), eq12);
        let mut m = _mm256_movemask_epi8(all) as u32;
        while m != 0 {
            out.push((i as u32) + _tzcnt_u32(m));
            m = _blsr_u32(m);
        }
        i += 32;
    }
    while i + 4 <= n {
        if bytes[i] == bytes[i + 1] && bytes[i] == bytes[i + 2] && bytes[i] == bytes[i + 3] {
            out.push(i as u32);
        }
        i += 1;
    }
    out.len() - start
}

/// 128-bit PCLMULQDQ CRC-32/BZIP2 (MSB-first, poly 0x04C11DB7) clean-room
/// fold (cf. Gopal et al., Intel CLMUL whitepaper 2009).
/// Uses a single 16B-at-a-time carryless fold + Barrett reduction via 128-bit
/// PCLMULQDQ (supported on Comet Lake i9-10900K; no VPCLMULQDQ ymm required).
#[inline(always)]
fn crc32_bzip2_scalar_tail(bytes: &[u8], mut crc: u32) -> u32 {
    for &b in bytes {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Compute CRC-32/BZIP2 over `bytes` with initial MSB-first `seed` using
/// 128-bit PCLMULQDQ byte-reflected fold (matches exact MSB-first CRC-32/BZIP2).
///
/// # Safety
/// Caller must ensure `pclmulqdq`, `ssse3`, and `sse4.1` are enabled.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,ssse3,sse4.1")]
pub unsafe fn crc32_bzip2_pclmul(bytes: &[u8], seed: u32) -> u32 {
    // Byte-swap constants for MSB-first CRC-32/BZIP2 (big-endian bit stream).
    if bytes.len() < 64 {
        return crc32_bzip2_scalar_tail(bytes, seed);
    }
    let bswap = _mm_set_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    // MSB-first big-endian fold matching src/crc.rs (x^(512+64), x^512 mod P).
    let mut x0 = _mm_shuffle_epi8(_mm_loadu_si128(bytes.as_ptr() as *const __m128i), bswap);
    let mut x1 = _mm_shuffle_epi8(_mm_loadu_si128(bytes.as_ptr().add(16) as *const __m128i), bswap);
    let mut x2 = _mm_shuffle_epi8(_mm_loadu_si128(bytes.as_ptr().add(32) as *const __m128i), bswap);
    let mut x3 = _mm_shuffle_epi8(_mm_loadu_si128(bytes.as_ptr().add(48) as *const __m128i), bswap);
    x0 = _mm_xor_si128(x0, _mm_set_epi32(seed as i32, 0, 0, 0));

    // Exact MSB-first fold factors k(d) = x^d mod P(x) for P(x) = x^32 + 0x04C11DB7,
    // multiplied by 1 in GF(2) aligned for _mm_clmulepi64_si128 high/low 64-bit halves:
    // For big-endian word [hi64 : lo64], folding 512 bits ahead uses (x^(512+64), x^512)
    // shifted left by 0/1 according to CLMUL bit alignment.
    let fold4 = _mm_set_epi64x(crc_mod_const(512 + 64) as i64, crc_mod_const(512) as i64);
    let mut i = 64usize;
    while i + 64 <= bytes.len() {
        let p = bytes.as_ptr().add(i);
        let t0 = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), bswap);
        let t1 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(16) as *const __m128i), bswap);
        let t2 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(32) as *const __m128i), bswap);
        let t3 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(48) as *const __m128i), bswap);
        x0 = _mm_xor_si128(
            _mm_xor_si128(
                _mm_clmulepi64_si128(x0, fold4, 0x11),
                _mm_clmulepi64_si128(x0, fold4, 0x00),
            ),
            t0,
        );
        x1 = _mm_xor_si128(
            _mm_xor_si128(
                _mm_clmulepi64_si128(x1, fold4, 0x11),
                _mm_clmulepi64_si128(x1, fold4, 0x00),
            ),
            t1,
        );
        x2 = _mm_xor_si128(
            _mm_xor_si128(
                _mm_clmulepi64_si128(x2, fold4, 0x11),
                _mm_clmulepi64_si128(x2, fold4, 0x00),
            ),
            t2,
        );
        x3 = _mm_xor_si128(
            _mm_xor_si128(
                _mm_clmulepi64_si128(x3, fold4, 0x11),
                _mm_clmulepi64_si128(x3, fold4, 0x00),
            ),
            t3,
        );
        i += 64;
    }
    // Fold 4x128 -> 1x128
    let fold1 = _mm_set_epi64x(crc_mod_const(128 + 64) as i64, crc_mod_const(128) as i64);
    let mut acc = _mm_xor_si128(
        _mm_xor_si128(
            _mm_clmulepi64_si128(x0, fold1, 0x11),
            _mm_clmulepi64_si128(x0, fold1, 0x00),
        ),
        x1,
    );
    acc = _mm_xor_si128(
        _mm_xor_si128(
            _mm_clmulepi64_si128(acc, fold1, 0x11),
            _mm_clmulepi64_si128(acc, fold1, 0x00),
        ),
        x2,
    );
    acc = _mm_xor_si128(
        _mm_xor_si128(
            _mm_clmulepi64_si128(acc, fold1, 0x11),
            _mm_clmulepi64_si128(acc, fold1, 0x00),
        ),
        x3,
    );
    while i + 16 <= bytes.len() {
        let t = _mm_shuffle_epi8(_mm_loadu_si128(bytes.as_ptr().add(i) as *const __m128i), bswap);
        acc = _mm_xor_si128(
            _mm_xor_si128(
                _mm_clmulepi64_si128(acc, fold1, 0x11),
                _mm_clmulepi64_si128(acc, fold1, 0x00),
            ),
            t,
        );
        i += 16;
    }
    // Convert final 128-bit accumulator back to big-endian 16 bytes and reduce with scalar tail
    let be = _mm_shuffle_epi8(acc, bswap);
    let mut buf = [0u8; 16];
    _mm_storeu_si128(buf.as_mut_ptr() as *mut __m128i, be);
    let mut crc = crc32_bzip2_scalar_tail(&buf, 0);
    crc = crc32_bzip2_scalar_tail(&bytes[i..], crc);
    crc
}

/// Exact compile-time GF(2)[x] constant x^d mod (x^32 + 0x04C11DB7) for MSB-first CRC-32/BZIP2.
const fn crc_mod_const(d: usize) -> u64 {
    let mut rem = 1u32;
    let mut k = 0;
    while k < d {
        rem = if rem & 0x8000_0000 != 0 {
            (rem << 1) ^ 0x04c1_1db7
        } else {
            rem << 1
        };
        k += 1;
    }
    rem as u64
}

/// SSSE3 pshufb periodic-offset repeat copy for offsets 1..=15
/// (cf. libdeflate x86/decompress_impl.h, MIT, 01c8a30f).
pub fn build_repeat_table() -> [[u8; 16]; 16] {
    let mut t = [[0u8; 16]; 16];
    for offset in 1..16usize {
        t[0][offset] = ((16 / offset) * offset) as u8;
        for j in 0..16usize {
            t[offset][j] = (j % offset) as u8;
        }
    }
    t
}

/// # Safety
/// Caller must ensure `ssse3` is enabled and `1 <= pattern.len() <= 15`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
pub unsafe fn periodic_repeat_fill_ssse3(
    pattern: &[u8],
    len: usize,
    table: &[[u8; 16]; 16],
    out: &mut [u8],
) {
    let p = pattern.len();
    assert!((1..=15).contains(&p));
    assert!(out.len() >= len, "out buffer too short for len");
    let mut seed = [0u8; 16];
    seed[..p].copy_from_slice(pattern);
    let src_v = _mm_loadu_si128(seed.as_ptr() as *const __m128i);
    let shuf = _mm_loadu_si128(table[p].as_ptr() as *const __m128i);
    let step = (16 / p) * p;
    assert_eq!(table[0][p] as usize, step, "corrupt repeat table step");
    let first = _mm_shuffle_epi8(src_v, shuf);
    let mut i = 0usize;
    while i + 16 <= len {
        // SAFETY: i + 16 <= len <= out.len(); `first` repeats `pattern` cyclically
        // across bytes 0..step (a whole multiple of `p`), so advancing by `step`
        // preserves exact alignment mod `p` for every period in 1..=15.
        _mm_storeu_si128(out.as_mut_ptr().add(i) as *mut __m128i, first);
        i += step;
    }
    if i < len {
        for k in i..len {
            out[k] = pattern[k % p];
        }
    }
}

/// Branchless AVX2/SSE2 overlapping wildcopy (cf. zstd ZSTD_wildcopy, BSD-3-Clause, 6b69fd7c).
///
/// # Safety
/// Caller must ensure:
/// - `avx2` is enabled;
/// - `src` is valid for reads of `len.next_multiple_of(32)` bytes (bounded by `len + 32`)
///   within a single allocated object;
/// - `dst` is valid for writes of `len.next_multiple_of(32)` bytes (bounded by `len + 32`)
///   within a single allocated object;
/// - `[src, src + len.next_multiple_of(32))` and `[dst, dst + len.next_multiple_of(32))` do not overlap.
/// Up to 31 slack bytes past `dst + len` may be overwritten.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn wildcopy_32_avx2(src: *const u8, dst: *mut u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        let v = _mm256_loadu_si256(src.add(i) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v);
        i += 32;
    }
}

/// AVX2 8-lane vpgatherdd chase step (explicitly priced vs scalar K=4; dead-end rows 44,126).
///
/// # Safety
/// Caller must ensure `avx2` is enabled. Runtime assertions enforce `mask <= i32::MAX`,
/// `mask < edges.len()`, and every `starts[k] <= i32::MAX` and `< edges.len()`, preventing
/// signed 32-bit index sign-extension inside `_mm256_i32gather_epi32`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn chase_vpgatherdd_k8(edges: &[u32], starts: [u32; 8], steps: usize, mask: u32) -> u32 {
    if steps == 0 {
        return 0;
    }
    assert!(
        mask <= i32::MAX as u32 && (mask as usize) < edges.len(),
        "gather mask exceeds i32::MAX or edges.len()"
    );
    assert!(
        starts.iter().all(|&s| s <= i32::MAX as u32 && (s as usize) < edges.len()),
        "gather start index exceeds i32::MAX or edges.len()"
    );
    let base = edges.as_ptr() as *const i32;
    let mut j = _mm256_loadu_si256(starts.as_ptr() as *const __m256i);
    let m_v = _mm256_set1_epi32(mask as i32);
    let mut acc = _mm256_setzero_si256();
    for _ in 0..steps {
        // SAFETY: initial starts and all masked indices (e >> 10) & mask are in 0..=i32::MAX
        // and strictly < edges.len().
        let e = _mm256_i32gather_epi32(base, j, 4);
        acc = _mm256_xor_si256(acc, e);
        j = _mm256_and_si256(_mm256_srli_epi32(e, 10), m_v);
    }
    let mut tmp = [0u32; 8];
    _mm256_storeu_si256(tmp.as_mut_ptr() as *mut __m256i, acc);
    tmp.into_iter().fold(0u32, |a, b| a ^ b)
}

/// SSE2 vectorized 16-row uniform-run scatter (cf. libsais RUN_LANES, Apache-2.0).
///
/// # Safety
/// Caller must ensure `sse2` is enabled. Runtime assertions enforce `ll.len() <= (1 << 24)`
/// (so `(row << 8) | sym` never truncates), `sum(counts) <= tt.len()`, and per-symbol bucket bounds.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
pub unsafe fn run_lanes_scatter_sse2(ll: &[u8], counts: &[u32; 256], tt: &mut [u32]) {
    let n = ll.len();
    assert!(n <= (1usize << 24), "run_lanes_scatter_sse2 supports at most 2^24 rows");
    let mut cur = [0usize; 256];
    let mut end = [0usize; 256];
    let mut sum = 0usize;
    for i in 0..256 {
        cur[i] = sum;
        sum = sum.checked_add(counts[i] as usize).expect("counts overflow");
        end[i] = sum;
    }
    assert!(sum <= tt.len(), "tt buffer too short for sum(counts)");
    let iota0 = _mm_set_epi32(3 << 8, 2 << 8, 1 << 8, 0);
    let iota1 = _mm_set_epi32(7 << 8, 6 << 8, 5 << 8, 4 << 8);
    let iota2 = _mm_set_epi32(11 << 8, 10 << 8, 9 << 8, 8 << 8);
    let iota3 = _mm_set_epi32(15 << 8, 14 << 8, 13 << 8, 12 << 8);
    let mut i = 0usize;
    while i + 16 <= n {
        let v = _mm_loadu_si128(ll.as_ptr().add(i) as *const __m128i);
        let b0 = _mm_set1_epi8(ll[i] as i8);
        if _mm_movemask_epi8(_mm_cmpeq_epi8(v, b0)) == 0xffff {
            let c = ll[i] as usize;
            let pos = cur[c];
            assert!(pos + 16 <= end[c] && pos + 16 <= tt.len(), "counts underflow for symbol");
            let base = _mm_set1_epi32(((i as u32) << 8 | c as u32) as i32);
            // SAFETY: pos + 16 <= end[c] <= sum <= tt.len().
            let dst = tt.as_mut_ptr().add(pos) as *mut __m128i;
            _mm_storeu_si128(dst, _mm_add_epi32(base, iota0));
            _mm_storeu_si128(dst.add(1), _mm_add_epi32(base, iota1));
            _mm_storeu_si128(dst.add(2), _mm_add_epi32(base, iota2));
            _mm_storeu_si128(dst.add(3), _mm_add_epi32(base, iota3));
            cur[c] += 16;
            i += 16;
        } else {
            for k in 0..16 {
                let c = ll[i + k] as usize;
                let pos = cur[c];
                assert!(pos < end[c] && pos < tt.len(), "counts underflow for symbol");
                tt[pos] = (c as u32) | (((i + k) as u32) << 8);
                cur[c] += 1;
            }
            i += 16;
        }
    }
    while i < n {
        let c = ll[i] as usize;
        let pos = cur[c];
        assert!(pos < end[c] && pos < tt.len(), "counts underflow for symbol");
        tt[pos] = (c as u32) | ((i as u32) << 8);
        cur[c] += 1;
        i += 1;
    }
}

/// Build the 16-entry `pshufb` LUT for 3-shuffle branchless MTF near-move (indices 0..16).
pub fn build_mtf_shuf_lut() -> [[u8; 16]; 16] {
    let mut lut = [[0u8; 16]; 16];
    for idx in 0..16usize {
        lut[idx][0] = idx as u8;
        for j in 1..=idx {
            lut[idx][j] = (j - 1) as u8;
        }
        for j in (idx + 1)..16 {
            lut[idx][j] = j as u8;
        }
    }
    lut
}

/// SSSE3 3-shuffle branchless MTF front-shift for near indices `0..32`
/// (dead-end row 140 V3/V3b mechanism, unmeasured on i9-10900K).
///
/// # Safety
/// Caller must ensure `ssse3` is enabled. `state` has fixed length 256 so all
/// 16-byte loads/stores at offset 0 and 16 are unconditionally in bounds.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
pub unsafe fn mtf_front_shift_ssse3(
    state: &mut [u8; 256],
    idx: u8,
    shuf_lut: &[[u8; 16]; 16],
) -> u8 {
    let i = idx as usize;
    if i == 0 {
        return state[0];
    }
    let sym = state[i];
    if i < 16 {
        // SAFETY: state has length 256; i < 16 indexes shuf_lut[0..16].
        let lo = _mm_loadu_si128(state.as_ptr() as *const __m128i);
        let sh = _mm_loadu_si128(shuf_lut.get_unchecked(i).as_ptr() as *const __m128i);
        let new_lo = _mm_shuffle_epi8(lo, sh);
        _mm_storeu_si128(state.as_mut_ptr() as *mut __m128i, new_lo);
    } else if i < 32 {
        // SAFETY: state has length 256; (i - 16) < 16 indexes shuf_lut[0..16].
        let lo = _mm_loadu_si128(state.as_ptr() as *const __m128i);
        let hi = _mm_loadu_si128(state.as_ptr().add(16) as *const __m128i);
        let sh = _mm_loadu_si128(shuf_lut.get_unchecked(i - 16).as_ptr() as *const __m128i);
        let shifted_hi = _mm_shuffle_epi8(hi, sh);
        let spill = _mm_srli_si128(lo, 15);
        // Replace byte 0 of shifted_hi (which held old state[i]) with old state[15].
        let keep_hi_mask = _mm_set_epi8(-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0);
        let new_hi = _mm_or_si128(_mm_and_si128(shifted_hi, keep_hi_mask), spill);
        let new_lo = _mm_or_si128(_mm_slli_si128(lo, 1), _mm_cvtsi32_si128(sym as i32));
        _mm_storeu_si128(state.as_mut_ptr() as *mut __m128i, new_lo);
        _mm_storeu_si128(state.as_mut_ptr().add(16) as *mut __m128i, new_hi);
    } else {
        state.copy_within(0..i, 1);
        state[0] = sym;
    }
    sym
}
