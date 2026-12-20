//! AVX2 stride-2 16-pattern 3-byte bloom magic scanner (`I1b` / `atlas-magic-avx2`).
//!
//! Kept in its own module so `src/pooled.rs` retains `#![forbid(unsafe_code)]`.

use crate::block::BLOCK_MAGIC;
use crate::pooled::{last_probe, read48};

const fn patterns_stride2() -> [(u8, u8, u8, u8); 16] {
    // Every 48-bit BLOCK_MAGIC at bit 8*k+s (s in 0..8) has a unique even byte offset
    // q2 in {k+1, k+2} with d = q2*8 - bit in 8..=23 (`HillClimbCounts.i1b_q2_covers_and_q4_matches`).
    let mut out = [(0u8, 0u8, 0u8, 0u8); 16];
    let mut d = 8usize;
    while d <= 23 {
        let v = (BLOCK_MAGIC >> (24 - d)) & 0x00ff_ffff;
        out[d - 8] = (
            d as u8,
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            (v & 0xff) as u8,
        );
        d += 1;
    }
    out
}

const PAT16: [(u8, u8, u8, u8); 16] = patterns_stride2();

#[cold]
#[inline(never)]
fn confirm16_stripe(data: &[u8], q2: usize, from: usize, to: usize, out: &mut Vec<u64>) {
    let b0 = data[q2];
    let b1 = data[q2 + 1];
    let b2 = data[q2 + 2];
    for &(d, p0, p1, p2) in PAT16.iter().rev() {
        if b0 == p0 && b1 == p1 && b2 == p2 {
            let bit_q = (q2 as u64) * 8;
            if bit_q < d as u64 {
                continue;
            }
            let bit = bit_q - d as u64;
            let q4 = (((bit + 32) / 32) * 4) as usize;
            if q4 > from && q4 <= to && read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// Safe entry point for `src/pooled.rs`: caller must ensure AVX2 is detected.
#[inline]
pub(crate) fn find_blocks_stride2(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    debug_assert!(std::arch::is_x86_feature_detected!("avx2"));
    // SAFETY: Caller verified AVX2 availability (and `from`, `to` are multiples of 4).
    // `find_blocks_avx2_stride2` reads only strictly in-bounds slices of `data` and emits
    // the exact canonical `q4` stripe set.
    unsafe { find_blocks_avx2_stride2(data, from, to, out) };
}

/// AVX2 stride-2 16-pattern 3-byte bloom magic scanner (`I1b`, ~0.47% 32B FP rate).
///
/// # Safety (B5)
///
/// - Caller guarantees AVX2 is available on the executing CPU.
/// - Every vector load reads `ptr.add(q)..ptr.add(q + 34)` only while `q + 32 <= limit` where
///   `limit = (to2 + 2).min(len - 2)`, so `q + 34 <= len`.
/// - Every scalar tail probe reads `data[q..q + 3]` only while `q <= to2 <= len - 3`.
/// - Canonical `q4 = ((bit + 32) / 32) * 4` filtering matches `find_blocks_scalar` exactly
///   on every stripe `(from, to]` (proved in `LeanBwt.HillClimbCounts.i1b_stripe_filter_iff`).
#[target_feature(enable = "avx2")]
unsafe fn find_blocks_avx2_stride2(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    debug_assert_eq!(from % 4, 0);
    debug_assert_eq!(to % 4, 0);
    let len = data.len();
    if len < 6 {
        return;
    }
    let to_clamped = to.min(last_probe(len));
    if from + 4 > to_clamped {
        return;
    }
    let to2 = ((len - 3) / 2) * 2;
    let scan_end = (to_clamped + 2).min(to2);
    let mut q = from.max(2);
    if q > scan_end {
        return;
    }

    let mut b0_lo = [0u8; 16];
    let mut b0_hi = [0u8; 16];
    let mut b1_lo = [0u8; 16];
    let mut b1_hi = [0u8; 16];
    let mut b2_lo = [0u8; 16];
    for (i, &(_d, b0, b1, b2)) in PAT16.iter().enumerate() {
        let bit = 1u8 << (i & 7);
        b0_lo[(b0 & 15) as usize] |= bit;
        b0_hi[(b0 >> 4) as usize] |= bit;
        b1_lo[(b1 & 15) as usize] |= bit;
        b1_hi[(b1 >> 4) as usize] |= bit;
        b2_lo[(b2 & 15) as usize] |= bit;
    }
    let vb0l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_lo.as_ptr() as *const __m128i));
    let vb0h = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_hi.as_ptr() as *const __m128i));
    let vb1l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_lo.as_ptr() as *const __m128i));
    let vb1h = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_hi.as_ptr() as *const __m128i));
    let vb2l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b2_lo.as_ptr() as *const __m128i));
    let v_0f = _mm256_set1_epi8(0x0f);
    let v_even = _mm256_set1_epi16(0x00ff);
    let v_zero = _mm256_setzero_si256();

    let limit = (scan_end + 2).min(len - 2);
    let ptr = data.as_ptr();
    while q + 32 <= limit {
        // SAFETY: `q + 32 <= limit <= len - 2` => `q + 34 <= len`.
        let x0 = _mm256_loadu_si256(ptr.add(q) as *const __m256i);
        let x1 = _mm256_srli_epi16(x0, 8);
        let x2 = _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i);
        let m0 = _mm256_and_si256(
            _mm256_shuffle_epi8(vb0l, _mm256_and_si256(x0, v_0f)),
            _mm256_shuffle_epi8(vb0h, _mm256_and_si256(_mm256_srli_epi16(x0, 4), v_0f)),
        );
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(vb1l, _mm256_and_si256(x1, v_0f)),
            _mm256_shuffle_epi8(vb1h, _mm256_and_si256(_mm256_srli_epi16(x1, 4), v_0f)),
        );
        let m2 = _mm256_shuffle_epi8(vb2l, _mm256_and_si256(x2, v_0f));
        let hit = _mm256_and_si256(_mm256_and_si256(m0, m1), m2);
        if _mm256_testz_si256(hit, v_even) == 0 {
            let mut mask =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(hit, v_even), v_zero))
                    as u32;
            mask = (!mask) & 0x5555_5555;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                confirm16_stripe(data, q + lane, from, to_clamped, out);
            }
        }
        q += 32;
    }
    while q <= scan_end {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m0 = b0_lo[(b0 & 15) as usize] & b0_hi[(b0 >> 4) as usize];
        let m1 = b1_lo[(b1 & 15) as usize] & b1_hi[(b1 >> 4) as usize];
        let m2 = b2_lo[(b2 & 15) as usize];
        if (m0 & m1 & m2) != 0 {
            confirm16_stripe(data, q, from, to_clamped, out);
        }
        q += 2;
    }
}
