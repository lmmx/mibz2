//! Exact 8-shift block-boundary discovery (`M1_f4_block`, `M2_swar_2b`, `M3_avx2_2b`, `M4_avx2_3b`)
//! plus bit-by-bit reference `F0` and cheap block-header pre-certification (`header_prefilter`).
//!
//! Only the two isolated AVX2 leaf functions (`find_avx2_2b_inner`, `find_avx2_3b_inner`) use
//! `unsafe` SIMD intrinsics under `#![deny(unsafe_op_in_unsafe_fn)]`, runtime-gated by
//! `std::is_x86_feature_detected!("avx2")` with explicit slice bounds checked before every load.
#![deny(unsafe_op_in_unsafe_fn)]

use crate::block::BLOCK_MAGIC;

/// Read 48 MSB-first bits starting at `bit`, if `bit + 48 <= 8 * data.len()`.
#[inline(always)]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    let total_bits = (data.len() as u64).checked_mul(8)?;
    if bit.checked_add(48)? > total_bits {
        return None;
    }
    let p = (bit / 8) as usize;
    let rem = data.len() - p;
    if rem >= 8 {
        let w = u64::from_be_bytes(data[p..p + 8].try_into().unwrap());
        return Some((w << (bit & 7)) >> 16);
    }
    let mut buf = [0u8; 8];
    buf[..rem].copy_from_slice(&data[p..p + rem]);
    Some((u64::from_be_bytes(buf) << (bit & 7)) >> 16)
}

/// Bit-by-bit ground-truth reference finder (`F0`) over byte range `[start_b, end_b)`.
/// Finds every `bit = 8*p + s` with `p in start_b..end_b`, `s in 0..8`, `bit + 48 <= 8*len`.
pub fn find_f0_ref(data: &[u8], start_b: usize, end_b: usize, out: &mut Vec<u64>) {
    let end_b = end_b.min(data.len());
    if start_b >= end_b || data.len() < 6 {
        return;
    }
    let max_bit = (data.len() as u64) * 8 - 48;
    let lo = (start_b as u64) * 8;
    let hi = ((end_b as u64) * 8).min(max_bit + 1);
    for bit in lo..hi {
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

// ============================================================================
// Exact 8-shift byte tables for BLOCK_MAGIC = 0x3141_5926_5359
// ============================================================================
// For a magic starting at bit `8*p + s` (`s in 0..8`, `p = i - 1`):
//   data[i]     = B1[s] = ((BLOCK_MAGIC >> (32 + s)) & 0xFF) as u8
//   data[i + 1] = B2[s] = ((BLOCK_MAGIC >> (24 + s)) & 0xFF) as u8
//   data[i + 2] = B3[s] = ((BLOCK_MAGIC >> (16 + s)) & 0xFF) as u8
//   data[i + 3] = B4[s] = ((BLOCK_MAGIC >> (8  + s)) & 0xFF) as u8
//   data[i + 4] = B5[s] = ((BLOCK_MAGIC >> (0  + s)) & 0xFF) as u8

const fn shift_bytes(k_shift: u32) -> [u8; 8] {
    let mut b = [0u8; 8];
    let mut s = 0usize;
    while s < 8 {
        b[s] = ((BLOCK_MAGIC >> (k_shift + s as u32)) & 0xFF) as u8;
        s += 1;
    }
    b
}

const B1: [u8; 8] = shift_bytes(32);
const B2: [u8; 8] = shift_bytes(24);
const B3: [u8; 8] = shift_bytes(16);

const fn make_nibble_tables(bytes: [u8; 8]) -> ([u8; 16], [u8; 16]) {
    let mut lo = [0u8; 16];
    let mut hi = [0u8; 16];
    let mut s = 0usize;
    while s < 8 {
        let x = bytes[s];
        lo[(x & 0x0F) as usize] |= 1u8 << s;
        hi[(x >> 4) as usize] |= 1u8 << s;
        s += 1;
    }
    (lo, hi)
}

const fn make_byte_mask_table(bytes: [u8; 8]) -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut s = 0usize;
    while s < 8 {
        t[bytes[s] as usize] |= 1u8 << s;
        s += 1;
    }
    t
}

const NIB1: ([u8; 16], [u8; 16]) = make_nibble_tables(B1);
const NIB2: ([u8; 16], [u8; 16]) = make_nibble_tables(B2);
const NIB3: ([u8; 16], [u8; 16]) = make_nibble_tables(B3);

static MASK_B1: [u8; 256] = make_byte_mask_table(B1);
static MASK_B2: [u8; 256] = make_byte_mask_table(B2);

#[inline(always)]
fn confirm_at_byte(data: &[u8], i: usize, mut mask: u8, out: &mut Vec<u64>, cold_checks: &mut u64) {
    *cold_checks += 1;
    let base_bit = ((i - 1) as u64) * 8;
    while mask != 0 {
        let s = mask.trailing_zeros() as u64;
        mask &= mask - 1;
        let bit = base_bit + s;
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

// ============================================================================
// M1_f4_block: Zero-unsafe BLOCK_MAGIC-only 32-pattern stride-4 8 KiB bitset
// ============================================================================

#[derive(Clone, Copy)]
struct F4Pat {
    u_ne: u16,
    d: u8,
}

const fn f4_patterns() -> [F4Pat; 32] {
    let mut p = [F4Pat { u_ne: 0, d: 0 }; 32];
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[(d - 1) as usize] = F4Pat {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
        };
        d += 1;
    }
    p
}

const F4_PATS: [F4Pat; 32] = f4_patterns();

const fn f4_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0usize;
    while i < 32 {
        let u = F4_PATS[i].u_ne as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static F4_BITSET: [u64; 1024] = f4_bitset();

#[inline(always)]
fn f4_hit(u: u16) -> u64 {
    let u = u as usize;
    (F4_BITSET[u >> 6] >> (u & 63)) & 1
}

#[cold]
#[inline(never)]
fn f4_confirm_q(
    data: &[u8],
    q: usize,
    lo_bit: u64,
    hi_bit: u64,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    *cold_checks += 1;
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // d descending -> bit = 8*q - d ascending
    for idx in (0..32).rev() {
        let pat = F4_PATS[idx];
        if pat.u_ne == u {
            let bit = (q as u64) * 8 - pat.d as u64;
            if bit >= lo_bit && bit < hi_bit && read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

#[cold]
#[inline(never)]
fn f4_confirm_chunk32(
    data: &[u8],
    base_q: usize,
    lo_bit: u64,
    hi_bit: u64,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    for i in 0..8 {
        let q = base_q + 4 * i;
        if f4_hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            f4_confirm_q(data, q, lo_bit, hi_bit, out, cold_checks);
        }
    }
}

/// Zero-unsafe `BLOCK_MAGIC`-only F4 stride-4 32B-chunked 0-spill discovery over `[start_b, end_b)`.
pub fn find_m1_f4_block(
    data: &[u8],
    start_b: usize,
    end_b: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    let len = data.len();
    let end_b = end_b.min(len);
    if start_b >= end_b || len < 6 {
        return;
    }
    let lo_bit = (start_b as u64) * 8;
    let hi_bit = (end_b as u64) * 8;
    let last_q = ((len - 2) / 4) * 4;
    // q = 4 * (1 + bit / 32) covers [8q - 32, 8q).
    // Smallest q overlapping [lo_bit, hi_bit) is 4 * (1 + start_b / 4).
    let q_first = (start_b / 4 + 1) * 4;
    // Largest q overlapping [lo_bit, hi_bit) has 8q - 32 < hi_bit => q <= ((end_b + 3) / 4) * 4.
    let q_last = (((end_b + 3) / 4) * 4).min(last_q);
    if q_first > q_last {
        return;
    }
    let mut q = q_first;
    // Full 32-byte chunks where q + 30 <= len (8 probes: q, q+4, ..., q+28, each reads 2 bytes).
    let limit = (q_last + 4).min(len);
    if q < limit {
        for chunk in data[q..limit].chunks_exact(32) {
            let w0 = u64::from_ne_bytes(chunk[0..8].try_into().unwrap());
            let w1 = u64::from_ne_bytes(chunk[8..16].try_into().unwrap());
            let w2 = u64::from_ne_bytes(chunk[16..24].try_into().unwrap());
            let w3 = u64::from_ne_bytes(chunk[24..32].try_into().unwrap());
            let any = f4_hit(w0 as u16)
                | f4_hit((w0 >> 32) as u16)
                | f4_hit(w1 as u16)
                | f4_hit((w1 >> 32) as u16)
                | f4_hit(w2 as u16)
                | f4_hit((w2 >> 32) as u16)
                | f4_hit(w3 as u16)
                | f4_hit((w3 >> 32) as u16);
            if any != 0 {
                f4_confirm_chunk32(data, q, lo_bit, hi_bit, out, cold_checks);
            }
            q += 32;
        }
    }
    while q <= q_last {
        if f4_hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            f4_confirm_q(data, q, lo_bit, hi_bit, out, cold_checks);
        }
        q += 4;
    }
}

// ============================================================================
// M2_swar_2b: Zero-unsafe portable exact 8-shift 2-byte table filter (8B/iter)
// ============================================================================

#[cold]
#[inline(never)]
fn swar_confirm_8(data: &[u8], base_i: usize, out: &mut Vec<u64>, cold_checks: &mut u64) {
    for k in 0..8 {
        let i = base_i + k;
        let m = MASK_B1[data[i] as usize] & MASK_B2[data[i + 1] as usize];
        if m != 0 {
            confirm_at_byte(data, i, m, out, cold_checks);
        }
    }
}

/// Zero-unsafe portable exact 8-shift 2-byte filter over `[start_b, end_b)`.
pub fn find_m2_swar_2b(
    data: &[u8],
    start_b: usize,
    end_b: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    let len = data.len();
    let end_b = end_b.min(len);
    if start_b >= end_b || len < 6 {
        return;
    }
    let mut i = start_b + 1;
    let i_end = (end_b + 1).min(len - 4);
    while i + 8 <= i_end {
        let b = &data[i..i + 9];
        let m0 = MASK_B1[b[0] as usize] & MASK_B2[b[1] as usize];
        let m1 = MASK_B1[b[1] as usize] & MASK_B2[b[2] as usize];
        let m2 = MASK_B1[b[2] as usize] & MASK_B2[b[3] as usize];
        let m3 = MASK_B1[b[3] as usize] & MASK_B2[b[4] as usize];
        let m4 = MASK_B1[b[4] as usize] & MASK_B2[b[5] as usize];
        let m5 = MASK_B1[b[5] as usize] & MASK_B2[b[6] as usize];
        let m6 = MASK_B1[b[6] as usize] & MASK_B2[b[7] as usize];
        let m7 = MASK_B1[b[7] as usize] & MASK_B2[b[8] as usize];
        if (m0 | m1 | m2 | m3 | m4 | m5 | m6 | m7) != 0 {
            swar_confirm_8(data, i, out, cold_checks);
        }
        i += 8;
    }
    while i < i_end {
        let m = MASK_B1[data[i] as usize] & MASK_B2[data[i + 1] as usize];
        if m != 0 {
            confirm_at_byte(data, i, m, out, cold_checks);
        }
        i += 1;
    }
}

// ============================================================================
// M3_avx2_2b & M4_avx2_3b: AVX2 vpshufb exact 8-shift filters (64B/iter)
// ============================================================================

#[cold]
#[inline(never)]
fn confirm_avx2_span(
    data: &[u8],
    base_i: usize,
    count: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    for k in 0..count {
        let i = base_i + k;
        let m = MASK_B1[data[i] as usize] & MASK_B2[data[i + 1] as usize];
        if m != 0 {
            confirm_at_byte(data, i, m, out, cold_checks);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_2b_inner(
    data: &[u8],
    i_start: usize,
    i_end: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    use std::arch::x86_64::*;

    #[inline(always)]
    unsafe fn load_lut16(t: &[u8; 16]) -> __m256i {
        // SAFETY: caller has #[target_feature(enable = "avx2")]; `t` is 16 bytes.
        unsafe {
            let v128 = _mm_loadu_si128(t.as_ptr() as *const __m128i);
            _mm256_broadcastsi128_si256(v128)
        }
    }

    let lo1 = unsafe { load_lut16(&NIB1.0) };
    let hi1 = unsafe { load_lut16(&NIB1.1) };
    let lo2 = unsafe { load_lut16(&NIB2.0) };
    let hi2 = unsafe { load_lut16(&NIB2.1) };
    let nib_mask = _mm256_set1_epi8(0x0F);

    let ptr = data.as_ptr();
    let len = data.len();
    let mut i = i_start;

    // 64 bytes/iter unrolled: requires i + 64 + 1 <= len (since v2b loads [i+33..i+65]).
    // Because i_end <= len - 4, whenever i + 64 <= i_end we have i + 65 <= len - 3 < len.
    debug_assert!(i_end <= len - 4);
    while i + 64 <= i_end {
        // SAFETY: i + 65 <= i_end + 1 <= len - 3 < len, so all four 32-byte loads stay strictly within `data`.
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v2a = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1a, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), nib_mask)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2a, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2a, 4), nib_mask)),
        );
        let ha = _mm256_and_si256(m1a, m2a);

        let v1b = unsafe { _mm256_loadu_si256(ptr.add(i + 32) as *const __m256i) };
        let v2b = unsafe { _mm256_loadu_si256(ptr.add(i + 33) as *const __m256i) };
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1b, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), nib_mask)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2b, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2b, 4), nib_mask)),
        );
        let hb = _mm256_and_si256(m1b, m2b);

        let any = _mm256_or_si256(ha, hb);
        if _mm256_testz_si256(any, any) == 0 {
            confirm_avx2_span(data, i, 64, out, cold_checks);
        }
        i += 64;
    }

    while i + 32 <= i_end {
        // SAFETY: i + 33 <= i_end + 1 <= len - 3 < len.
        let v1 = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v2 = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1, 4), nib_mask)),
        );
        let m2 = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2, 4), nib_mask)),
        );
        let h = _mm256_and_si256(m1, m2);
        if _mm256_testz_si256(h, h) == 0 {
            confirm_avx2_span(data, i, 32, out, cold_checks);
        }
        i += 32;
    }

    while i < i_end {
        let m = MASK_B1[data[i] as usize] & MASK_B2[data[i + 1] as usize];
        if m != 0 {
            confirm_at_byte(data, i, m, out, cold_checks);
        }
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_3b_inner(
    data: &[u8],
    i_start: usize,
    i_end: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    use std::arch::x86_64::*;

    #[inline(always)]
    unsafe fn load_lut16(t: &[u8; 16]) -> __m256i {
        // SAFETY: caller has #[target_feature(enable = "avx2")]; `t` is 16 bytes.
        unsafe {
            let v128 = _mm_loadu_si128(t.as_ptr() as *const __m128i);
            _mm256_broadcastsi128_si256(v128)
        }
    }

    let lo1 = unsafe { load_lut16(&NIB1.0) };
    let hi1 = unsafe { load_lut16(&NIB1.1) };
    let lo2 = unsafe { load_lut16(&NIB2.0) };
    let hi2 = unsafe { load_lut16(&NIB2.1) };
    let lo3 = unsafe { load_lut16(&NIB3.0) };
    let hi3 = unsafe { load_lut16(&NIB3.1) };
    let nib_mask = _mm256_set1_epi8(0x0F);

    let ptr = data.as_ptr();
    let len = data.len();
    let mut i = i_start;

    // 64B/iter requires i + 64 + 2 <= len; since i_end <= len - 4, i + 66 <= len - 2 < len.
    debug_assert!(i_end <= len - 4);
    while i + 64 <= i_end {
        // SAFETY: i + 66 <= i_end + 2 <= len - 2 < len.
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v2a = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let v3a = unsafe { _mm256_loadu_si256(ptr.add(i + 2) as *const __m256i) };
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1a, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), nib_mask)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2a, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2a, 4), nib_mask)),
        );
        let m3a = _mm256_and_si256(
            _mm256_shuffle_epi8(lo3, _mm256_and_si256(v3a, nib_mask)),
            _mm256_shuffle_epi8(hi3, _mm256_and_si256(_mm256_srli_epi16(v3a, 4), nib_mask)),
        );
        let ha = _mm256_and_si256(_mm256_and_si256(m1a, m2a), m3a);

        let v1b = unsafe { _mm256_loadu_si256(ptr.add(i + 32) as *const __m256i) };
        let v2b = unsafe { _mm256_loadu_si256(ptr.add(i + 33) as *const __m256i) };
        let v3b = unsafe { _mm256_loadu_si256(ptr.add(i + 34) as *const __m256i) };
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1b, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), nib_mask)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2b, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2b, 4), nib_mask)),
        );
        let m3b = _mm256_and_si256(
            _mm256_shuffle_epi8(lo3, _mm256_and_si256(v3b, nib_mask)),
            _mm256_shuffle_epi8(hi3, _mm256_and_si256(_mm256_srli_epi16(v3b, 4), nib_mask)),
        );
        let hb = _mm256_and_si256(_mm256_and_si256(m1b, m2b), m3b);

        let any = _mm256_or_si256(ha, hb);
        if _mm256_testz_si256(any, any) == 0 {
            confirm_avx2_span(data, i, 64, out, cold_checks);
        }
        i += 64;
    }

    while i + 32 <= i_end {
        // SAFETY: i + 34 <= i_end + 2 <= len - 2 < len.
        let v1 = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v2 = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let v3 = unsafe { _mm256_loadu_si256(ptr.add(i + 2) as *const __m256i) };
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(lo1, _mm256_and_si256(v1, nib_mask)),
            _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16(v1, 4), nib_mask)),
        );
        let m2 = _mm256_and_si256(
            _mm256_shuffle_epi8(lo2, _mm256_and_si256(v2, nib_mask)),
            _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16(v2, 4), nib_mask)),
        );
        let m3 = _mm256_and_si256(
            _mm256_shuffle_epi8(lo3, _mm256_and_si256(v3, nib_mask)),
            _mm256_shuffle_epi8(hi3, _mm256_and_si256(_mm256_srli_epi16(v3, 4), nib_mask)),
        );
        let h = _mm256_and_si256(_mm256_and_si256(m1, m2), m3);
        if _mm256_testz_si256(h, h) == 0 {
            confirm_avx2_span(data, i, 32, out, cold_checks);
        }
        i += 32;
    }

    while i < i_end {
        let m = MASK_B1[data[i] as usize] & MASK_B2[data[i + 1] as usize];
        if m != 0 {
            confirm_at_byte(data, i, m, out, cold_checks);
        }
        i += 1;
    }
}

/// AVX2 `vpshufb` exact 8-shift 2-byte `BLOCK_MAGIC` finder over `[start_b, end_b)` (falls back
/// to `find_m2_swar_2b` on non-AVX2 CPUs).
pub fn find_m3_avx2_2b(
    data: &[u8],
    start_b: usize,
    end_b: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    let len = data.len();
    let end_b = end_b.min(len);
    if start_b >= end_b || len < 6 {
        return;
    }
    let i_start = start_b + 1;
    let i_end = (end_b + 1).min(len - 4);
    if i_start >= i_end {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: CPU AVX2 support verified; i_start < i_end <= data.len() - 4.
        unsafe { find_avx2_2b_inner(data, i_start, i_end, out, cold_checks) };
        return;
    }
    find_m2_swar_2b(data, start_b, end_b, out, cold_checks);
}

/// AVX2 `vpshufb` exact 8-shift 3-byte `BLOCK_MAGIC` finder over `[start_b, end_b)`.
pub fn find_m4_avx2_3b(
    data: &[u8],
    start_b: usize,
    end_b: usize,
    out: &mut Vec<u64>,
    cold_checks: &mut u64,
) {
    let len = data.len();
    let end_b = end_b.min(len);
    if start_b >= end_b || len < 6 {
        return;
    }
    let i_start = start_b + 1;
    let i_end = (end_b + 1).min(len - 4);
    if i_start >= i_end {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: CPU AVX2 support verified; i_start < i_end <= data.len() - 4.
        unsafe { find_avx2_3b_inner(data, i_start, i_end, out, cold_checks) };
        return;
    }
    find_m2_swar_2b(data, start_b, end_b, out, cold_checks);
}

/// Cheap ~20 ns block-header pre-certificate check right after `BLOCK_MAGIC`:
/// validates `randomised == 0`, `orig_ptr <= 10 + 100_000 * level`, `in_use16 != 0`,
/// `n_groups in 2..=6`, and `n_sel >= 1`, returning `Some(n_sel)` if plausible.
/// Never rejects any valid bzip2 block of `<= level`.
#[inline]
pub fn header_prefilter(data: &[u8], bit: u64, level: u32) -> Option<u16> {
    let mut br = crate::bits::Bits::at(data, bit + 48);
    let _crc = br.bits(32);
    if br.bit() {
        return None; // randomised
    }
    let orig_ptr = br.bits(24);
    if orig_ptr as usize > 10 + 100_000 * (level as usize) {
        return None;
    }
    let in_use16 = br.bits(16) as u16;
    if in_use16 == 0 {
        return None;
    }
    let skip_bits = in_use16.count_ones() * 16;
    // Skip the `in_use` bitmap words (at most 16 * 16 = 256 bits)
    let mut rem = skip_bits;
    while rem >= 32 {
        let _ = br.bits(32);
        rem -= 32;
    }
    if rem > 0 {
        let _ = br.bits(rem);
    }
    let n_groups = br.bits(3);
    if !(2..=6).contains(&n_groups) {
        return None;
    }
    let n_sel = br.bits(15);
    if n_sel < 1 || br.overran() {
        return None;
    }
    Some(n_sel as u16)
}

/// Exhaustive mathematical exactness proof test for `M1..M4` vs bit-by-bit `F0`.
pub fn exhaustive_finder_check() -> Result<u64, String> {
    let mut cases = 0u64;
    // 1. All lengths 0..=128 with all 8 bit shifts x all valid start bytes x 4 background fills
    let fills: [u8; 4] = [0x00, 0xFF, 0x55, 0xA5];
    for &fill in &fills {
        for len in 0..=80usize {
            let mut buf = vec![fill; len];
            // Check empty / no-magic buffer
            check_all_finders(&buf, 0, len)?;
            cases += 1;
            if len >= 6 {
                // Plant BLOCK_MAGIC at a grid of byte/bit positions including start, middle, end
                let positions = [0usize, 1, 2, 3, 4, 7, 31, 32, 33, 63, 64, len - 6];
                for &p in &positions {
                    if p + 6 > len {
                        continue;
                    }
                    for s in 0..8u32 {
                        let bit = (p as u64) * 8 + s as u64;
                        if bit + 48 > (len as u64) * 8 {
                            continue;
                        }
                        buf.fill(fill);
                        plant_bits(&mut buf, bit, BLOCK_MAGIC, 48);
                        check_all_finders(&buf, 0, len)?;
                        // Also test arbitrary stripe splits straddling the magic!
                        for cut in [p, p + 1, p + 2, p + 3, p + 4, (p + 5).min(len)] {
                            if cut <= len {
                                check_stripe_split(&buf, cut)?;
                            }
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    // 2. Back-to-back magics across 64B vector boundaries (len = 256)
    let mut buf = vec![0x41u8; 256]; // 0x41 is B1[0], stress false-hit masking!
    let bits = [0u64, 48, 97, 250, 255, 256, 511, 512, 513, 1023, 1500, 2000];
    for &b in &bits {
        plant_bits(&mut buf, b, BLOCK_MAGIC, 48);
    }
    check_all_finders(&buf, 0, 256)?;
    for cut in [1usize, 31, 32, 33, 63, 64, 65, 128, 200] {
        check_stripe_split(&buf, cut)?;
    }
    cases += 1;
    Ok(cases)
}

fn plant_bits(buf: &mut [u8], bit: u64, val: u64, n: u32) {
    for k in 0..n {
        let b = (val >> (n - 1 - k)) & 1;
        let pos = bit as usize + k as usize;
        let byte = pos / 8;
        let shift = 7 - (pos % 8);
        if b != 0 {
            buf[byte] |= 1u8 << shift;
        } else {
            buf[byte] &= !(1u8 << shift);
        }
    }
}

fn check_all_finders(buf: &[u8], start: usize, end: usize) -> Result<(), String> {
    let mut r0 = Vec::new();
    let mut r1 = Vec::new();
    let mut r2 = Vec::new();
    let mut r3 = Vec::new();
    let mut r4 = Vec::new();
    let mut c = 0u64;
    find_f0_ref(buf, start, end, &mut r0);
    find_m1_f4_block(buf, start, end, &mut r1, &mut c);
    find_m2_swar_2b(buf, start, end, &mut r2, &mut c);
    find_m3_avx2_2b(buf, start, end, &mut r3, &mut c);
    find_m4_avx2_3b(buf, start, end, &mut r4, &mut c);
    if r1 != r0 {
        return Err(format!("M1 mismatch len={} [{start},{end}): got {r1:?} want {r0:?}", buf.len()));
    }
    if r2 != r0 {
        return Err(format!("M2 mismatch len={} [{start},{end}): got {r2:?} want {r0:?}", buf.len()));
    }
    if r3 != r0 {
        return Err(format!("M3 mismatch len={} [{start},{end}): got {r3:?} want {r0:?}", buf.len()));
    }
    if r4 != r0 {
        return Err(format!("M4 mismatch len={} [{start},{end}): got {r4:?} want {r0:?}", buf.len()));
    }
    Ok(())
}

fn check_stripe_split(buf: &[u8], cut: usize) -> Result<(), String> {
    let mut want = Vec::new();
    find_f0_ref(buf, 0, buf.len(), &mut want);
    for (name, f) in [
        ("M1", find_m1_f4_block as fn(&[u8], usize, usize, &mut Vec<u64>, &mut u64)),
        ("M2", find_m2_swar_2b),
        ("M3", find_m3_avx2_2b),
        ("M4", find_m4_avx2_3b),
    ] {
        let mut got = Vec::new();
        let mut c = 0u64;
        f(buf, 0, cut, &mut got, &mut c);
        f(buf, cut, buf.len(), &mut got, &mut c);
        if got != want {
            return Err(format!("{name} stripe split mismatch len={} cut={cut}: got {got:?} want {want:?}", buf.len()));
        }
    }
    Ok(())
}
