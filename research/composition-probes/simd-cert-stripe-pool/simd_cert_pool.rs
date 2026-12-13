//! Zero-barrier AVX2 8-shift `BLOCK_MAGIC` discovery, header-only Kraft-sum block
//! certification, stripe-on-demand bounded parallel decoding, and surgical local
//! bit-chain reconciliation (zero whole-file fallback).
//!
//! Safety (B5): all orchestration, certification, reconciliation, and safe finders
//! (`D0`, `D1`, scalar fallbacks) use zero `unsafe`. Only the two isolated AVX2
//! `vpshufb` inner loops (`find_range_avx2_2b`, `find_range_avx2_3b`) use `unsafe`
//! under `#[target_feature(enable = "avx2")]` with explicit slice-bound pre-checks
//! guaranteeing every 32-byte `loadu` stays strictly within `data[0..data.len()]`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::pooled::{block_magics as f4_bitset_magics, header_level, read48};
use crate::{bwt, decode_owned, Error, ErrorKind, Kernels, Scratch};

// ---------------------------------------------------------------------------
// 1. Exact BLOCK_MAGIC Discovery Finders: D0, D1 (safe 2 KiB), D2/D3 (AVX2)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinderKind {
    /// Shipped `pooled.rs` stride-4 8 KiB BITSET finder (`D0`)
    F4Bitset,
    /// Safe-Rust stride-4 2 KiB `M0[b0] & M1[b1]` exact-shift finder (`D1`)
    F4M0M1Safe,
    /// Exact 8-shift AVX2 `vpshufb` 2-byte `(B1, B2)` filter (`D2`, scalar fallback)
    Avx2TwoByte,
    /// Exact 8-shift AVX2 `vpshufb` 3-byte `(B1, B2, B3)` filter (`D3`, scalar fallback)
    Avx2ThreeByte,
}

// --- D1: Safe-Rust 2 KiB L1-compact stride-4 M0 & M1 tables ---

const fn build_m0_m1() -> ([u32; 256], [u32; 256]) {
    let mut m0 = [0u32; 256];
    let mut m1 = [0u32; 256];
    let mut d = 1u32;
    while d <= 32 {
        let w = ((BLOCK_MAGIC >> (32 - d)) & 0xFFFF) as u16;
        let b0 = (w >> 8) as usize;
        let b1 = (w & 0xFF) as usize;
        let bit = 1u32 << (d - 1);
        m0[b0] |= bit;
        m1[b1] |= bit;
        d += 1;
    }
    (m0, m1)
}

static M0_M1: ([u32; 256], [u32; 256]) = build_m0_m1();

#[cold]
#[inline(never)]
fn confirm_m0m1(data: &[u8], q: usize, mut mask: u32, out: &mut Vec<u64>) {
    // Emit ascending bit = 8*q - d => visit descending d (highest set bit first)
    while mask != 0 {
        let top = 31 - mask.leading_zeros();
        mask ^= 1u32 << top;
        let d = top + 1;
        let bit = (q as u64) * 8 - d as u64;
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

/// Safe-Rust stride-4 `2 KiB` `M0 & M1` finder for probe offsets `q` in `(from, to]`,
/// matching `pooled.rs`'s probe ownership `[8q - 32, 8q)`.
pub fn find_range_m0m1_safe(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    let (m0, m1) = (&M0_M1.0, &M0_M1.1);
    let mut q = from + 4;
    let end32 = to.saturating_sub(28);
    while q <= end32 {
        let h0 = m0[data[q] as usize] & m1[data[q + 1] as usize];
        let h1 = m0[data[q + 4] as usize] & m1[data[q + 5] as usize];
        let h2 = m0[data[q + 8] as usize] & m1[data[q + 9] as usize];
        let h3 = m0[data[q + 12] as usize] & m1[data[q + 13] as usize];
        let h4 = m0[data[q + 16] as usize] & m1[data[q + 17] as usize];
        let h5 = m0[data[q + 20] as usize] & m1[data[q + 21] as usize];
        let h6 = m0[data[q + 24] as usize] & m1[data[q + 25] as usize];
        let h7 = m0[data[q + 28] as usize] & m1[data[q + 29] as usize];
        if (h0 | h1 | h2 | h3 | h4 | h5 | h6 | h7) != 0 {
            let hs = [h0, h1, h2, h3, h4, h5, h6, h7];
            for (i, &h) in hs.iter().enumerate() {
                if h != 0 {
                    confirm_m0m1(data, q + 4 * i, h, out);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        let h = m0[data[q] as usize] & m1[data[q + 1] as usize];
        if h != 0 {
            confirm_m0m1(data, q, h, out);
        }
        q += 4;
    }
}

// --- D2 & D3: Exact 8-Shift `vpshufb` Nibble Tables ---
//
// For a 48-bit BLOCK_MAGIC starting at bit `b = 8*q + r` (`r in 0..8`), interior byte
// `p = q + 1` is `B1(r) = (BLOCK_MAGIC >> (32 + r)) & 0xFF`, `p + 1` is `B2(r)`,
// and `p + 2` is `B3(r)`. Each bit `r` of a byte mask encodes shift `r` with zero
// hash collisions.

const fn build_shift_nibble_luts(k: u32) -> ([u8; 16], [u8; 16]) {
    let mut lo = [0u8; 16];
    let mut hi = [0u8; 16];
    let mut r = 0u32;
    while r < 8 {
        let byte = ((BLOCK_MAGIC >> (40 - 8 * k + r)) & 0xFF) as usize;
        let bit = 1u8 << r;
        lo[byte & 0x0F] |= bit;
        hi[byte >> 4] |= bit;
        r += 1;
    }
    (lo, hi)
}

static LUT_B1: ([u8; 16], [u8; 16]) = build_shift_nibble_luts(1);
static LUT_B2: ([u8; 16], [u8; 16]) = build_shift_nibble_luts(2);
static LUT_B3: ([u8; 16], [u8; 16]) = build_shift_nibble_luts(3);

const fn build_shift_byte_table(k: u32) -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut r = 0u32;
    while r < 8 {
        let byte = ((BLOCK_MAGIC >> (40 - 8 * k + r)) & 0xFF) as usize;
        t[byte] |= 1u8 << r;
        r += 1;
    }
    t
}

static BYTE_B1: [u8; 256] = build_shift_byte_table(1);
static BYTE_B2: [u8; 256] = build_shift_byte_table(2);
static BYTE_B3: [u8; 256] = build_shift_byte_table(3);

#[inline(always)]
fn confirm_shift_mask(data: &[u8], p: usize, mut mask: u8, out: &mut Vec<u64>) {
    // Ascending r => ascending bit = (p - 1)*8 + r
    while mask != 0 {
        let r = mask.trailing_zeros();
        mask &= mask - 1;
        let bit = ((p - 1) as u64) * 8 + r as u64;
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

/// Scalar range finder owning all `BLOCK_MAGIC` start bits `b` with `b/8 in [start_byte, end_byte)`.
/// Equivalently probes `p = b/8 + 1` in `[start_byte + 1, end_byte]`, clamped to `<= data.len() - 5`.
pub fn find_range_8shift_scalar(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<u64>,
) {
    if data.len() < 6 {
        return;
    }
    let p_start = start_byte + 1;
    let p_end_incl = end_byte.min(data.len() - 5);
    if p_start > p_end_incl {
        return;
    }
    for p in p_start..=p_end_incl {
        let m = BYTE_B1[data[p] as usize]
            & BYTE_B2[data[p + 1] as usize]
            & BYTE_B3[data[p + 2] as usize];
        if m != 0 {
            confirm_shift_mask(data, p, m, out);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_range_avx2_2b_inner(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<u64>,
) {
    use core::arch::x86_64::*;

    if data.len() < 6 {
        return;
    }
    let p_start = start_byte + 1;
    let p_end_incl = end_byte.min(data.len() - 5);
    if p_start > p_end_incl {
        return;
    }

    let b1_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B1.0.as_ptr().cast()));
    let b1_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B1.1.as_ptr().cast()));
    let b2_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B2.0.as_ptr().cast()));
    let b2_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B2.1.as_ptr().cast()));
    let mask_lo = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    let ptr = data.as_ptr();
    let len = data.len();
    let mut p = p_start;

    // 64-byte unrolled loop: loads at p, p+1, p+32, p+33 (max byte p+64 < len)
    // Bounds proof: p + 65 <= len => p+33 + 32 = p+65 <= len, and p + 63 <= p_end_incl.
    let simd64_limit = (p_end_incl + 1)
        .min(len.saturating_sub(1))
        .saturating_sub(64);
    while p <= simd64_limit && p + 65 <= len {
        let v1a = _mm256_loadu_si256(ptr.add(p).cast());
        let v2a = _mm256_loadu_si256(ptr.add(p + 1).cast());
        let v1b = _mm256_loadu_si256(ptr.add(p + 32).cast());
        let v2b = _mm256_loadu_si256(ptr.add(p + 33).cast());

        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1a, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), mask_lo)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2a, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2a, 4), mask_lo)),
        );
        let ma = _mm256_and_si256(m1a, m2a);

        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1b, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), mask_lo)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2b, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2b, 4), mask_lo)),
        );
        let mb = _mm256_and_si256(m1b, m2b);

        let both = _mm256_or_si256(ma, mb);
        if _mm256_testz_si256(both, both) == 0 {
            let mut lanes_a = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(ma, zero))) as u32;
            if lanes_a != 0 {
                let mut tmp = [0u8; 32];
                _mm256_storeu_si256(tmp.as_mut_ptr().cast(), ma);
                while lanes_a != 0 {
                    let i = lanes_a.trailing_zeros() as usize;
                    lanes_a &= lanes_a - 1;
                    confirm_shift_mask(data, p + i, tmp[i], out);
                }
            }
            let mut lanes_b = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(mb, zero))) as u32;
            if lanes_b != 0 {
                let mut tmp = [0u8; 32];
                _mm256_storeu_si256(tmp.as_mut_ptr().cast(), mb);
                while lanes_b != 0 {
                    let i = lanes_b.trailing_zeros() as usize;
                    lanes_b &= lanes_b - 1;
                    confirm_shift_mask(data, p + 32 + i, tmp[i], out);
                }
            }
        }
        p += 64;
    }

    // 32-byte cleanup: loads at p, p+1 (max byte p+32 < len => p + 33 <= len)
    while p + 31 <= p_end_incl && p + 33 <= len {
        let v1 = _mm256_loadu_si256(ptr.add(p).cast());
        let v2 = _mm256_loadu_si256(ptr.add(p + 1).cast());
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1, 4), mask_lo)),
        );
        let m2 = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2, 4), mask_lo)),
        );
        let m = _mm256_and_si256(m1, m2);
        if _mm256_testz_si256(m, m) == 0 {
            let mut lanes = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(m, zero))) as u32;
            let mut tmp = [0u8; 32];
            _mm256_storeu_si256(tmp.as_mut_ptr().cast(), m);
            while lanes != 0 {
                let i = lanes.trailing_zeros() as usize;
                lanes &= lanes - 1;
                confirm_shift_mask(data, p + i, tmp[i], out);
            }
        }
        p += 32;
    }

    while p <= p_end_incl {
        let m = BYTE_B1[data[p] as usize] & BYTE_B2[data[p + 1] as usize];
        if m != 0 {
            confirm_shift_mask(data, p, m, out);
        }
        p += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_range_avx2_3b_inner(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<u64>,
) {
    use core::arch::x86_64::*;

    if data.len() < 6 {
        return;
    }
    let p_start = start_byte + 1;
    let p_end_incl = end_byte.min(data.len() - 5);
    if p_start > p_end_incl {
        return;
    }

    let b1_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B1.0.as_ptr().cast()));
    let b1_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B1.1.as_ptr().cast()));
    let b2_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B2.0.as_ptr().cast()));
    let b2_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B2.1.as_ptr().cast()));
    let b3_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B3.0.as_ptr().cast()));
    let b3_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(LUT_B3.1.as_ptr().cast()));
    let mask_lo = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    let ptr = data.as_ptr();
    let len = data.len();
    let mut p = p_start;

    // 64-byte unrolled 3-byte filter: loads at p, p+1, p+2, p+32, p+33, p+34 (max byte p+65 < len)
    // Bounds proof: p + 66 <= len => p+34 + 32 = p+66 <= len, and p + 63 <= p_end_incl.
    let simd64_limit = (p_end_incl + 1)
        .min(len.saturating_sub(2))
        .saturating_sub(64);
    while p <= simd64_limit && p + 66 <= len {
        let v1a = _mm256_loadu_si256(ptr.add(p).cast());
        let v2a = _mm256_loadu_si256(ptr.add(p + 1).cast());
        let v3a = _mm256_loadu_si256(ptr.add(p + 2).cast());

        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1a, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), mask_lo)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2a, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2a, 4), mask_lo)),
        );
        let m3a = _mm256_and_si256(
            _mm256_shuffle_epi8(b3_lo, _mm256_and_si256(v3a, mask_lo)),
            _mm256_shuffle_epi8(b3_hi, _mm256_and_si256(_mm256_srli_epi16(v3a, 4), mask_lo)),
        );
        let ma = _mm256_and_si256(_mm256_and_si256(m1a, m2a), m3a);

        let v1b = _mm256_loadu_si256(ptr.add(p + 32).cast());
        let v2b = _mm256_loadu_si256(ptr.add(p + 33).cast());
        let v3b = _mm256_loadu_si256(ptr.add(p + 34).cast());

        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1b, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), mask_lo)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2b, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2b, 4), mask_lo)),
        );
        let m3b = _mm256_and_si256(
            _mm256_shuffle_epi8(b3_lo, _mm256_and_si256(v3b, mask_lo)),
            _mm256_shuffle_epi8(b3_hi, _mm256_and_si256(_mm256_srli_epi16(v3b, 4), mask_lo)),
        );
        let mb = _mm256_and_si256(_mm256_and_si256(m1b, m2b), m3b);

        let both = _mm256_or_si256(ma, mb);
        if _mm256_testz_si256(both, both) == 0 {
            let mut lanes_a = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(ma, zero))) as u32;
            if lanes_a != 0 {
                let mut tmp = [0u8; 32];
                _mm256_storeu_si256(tmp.as_mut_ptr().cast(), ma);
                while lanes_a != 0 {
                    let i = lanes_a.trailing_zeros() as usize;
                    lanes_a &= lanes_a - 1;
                    confirm_shift_mask(data, p + i, tmp[i], out);
                }
            }
            let mut lanes_b = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(mb, zero))) as u32;
            if lanes_b != 0 {
                let mut tmp = [0u8; 32];
                _mm256_storeu_si256(tmp.as_mut_ptr().cast(), mb);
                while lanes_b != 0 {
                    let i = lanes_b.trailing_zeros() as usize;
                    lanes_b &= lanes_b - 1;
                    confirm_shift_mask(data, p + 32 + i, tmp[i], out);
                }
            }
        }
        p += 64;
    }

    // 32-byte cleanup: loads at p, p+1, p+2 (max byte p+33 < len => p + 34 <= len)
    while p + 31 <= p_end_incl && p + 34 <= len {
        let v1 = _mm256_loadu_si256(ptr.add(p).cast());
        let v2 = _mm256_loadu_si256(ptr.add(p + 1).cast());
        let v3 = _mm256_loadu_si256(ptr.add(p + 2).cast());
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v1, mask_lo)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1, 4), mask_lo)),
        );
        let m2 = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v2, mask_lo)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2, 4), mask_lo)),
        );
        let m3 = _mm256_and_si256(
            _mm256_shuffle_epi8(b3_lo, _mm256_and_si256(v3, mask_lo)),
            _mm256_shuffle_epi8(b3_hi, _mm256_and_si256(_mm256_srli_epi16(v3, 4), mask_lo)),
        );
        let m = _mm256_and_si256(_mm256_and_si256(m1, m2), m3);
        if _mm256_testz_si256(m, m) == 0 {
            let mut lanes = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(m, zero))) as u32;
            let mut tmp = [0u8; 32];
            _mm256_storeu_si256(tmp.as_mut_ptr().cast(), m);
            while lanes != 0 {
                let i = lanes.trailing_zeros() as usize;
                lanes &= lanes - 1;
                confirm_shift_mask(data, p + i, tmp[i], out);
            }
        }
        p += 32;
    }

    while p <= p_end_incl {
        let m = BYTE_B1[data[p] as usize]
            & BYTE_B2[data[p + 1] as usize]
            & BYTE_B3[data[p + 2] as usize];
        if m != 0 {
            confirm_shift_mask(data, p, m, out);
        }
        p += 1;
    }
}

pub fn find_range_avx2_2b(data: &[u8], start_byte: usize, end_byte: usize, out: &mut Vec<u64>) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: `is_x86_feature_detected!("avx2")` verified; all loads inside
        // `find_range_avx2_2b_inner` are guarded by `p + 65 <= len` / `p + 33 <= len`.
        unsafe {
            find_range_avx2_2b_inner(data, start_byte, end_byte, out);
        }
        return;
    }
    find_range_8shift_scalar(data, start_byte, end_byte, out);
}

pub fn find_range_avx2_3b(data: &[u8], start_byte: usize, end_byte: usize, out: &mut Vec<u64>) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: `is_x86_feature_detected!("avx2")` verified; all loads inside
        // `find_range_avx2_3b_inner` are guarded by `p + 66 <= len` / `p + 34 <= len`.
        unsafe {
            find_range_avx2_3b_inner(data, start_byte, end_byte, out);
        }
        return;
    }
    find_range_8shift_scalar(data, start_byte, end_byte, out);
}

/// Whole-slice `BLOCK_MAGIC` finder dispatching across `D0..D3` on `threads` threads.
pub fn find_all_magics(data: &[u8], finder: FinderKind, threads: usize) -> Vec<u64> {
    let threads = threads.max(1);
    match finder {
        FinderKind::F4Bitset => f4_bitset_magics(data, threads),
        FinderKind::F4M0M1Safe => {
            if data.len() < 6 {
                return Vec::new();
            }
            let last = ((data.len() - 2) / 4) * 4;
            if threads == 1 {
                let mut v = Vec::new();
                find_range_m0m1_safe(data, 0, last, &mut v);
                return v;
            }
            let stripe = last.div_ceil(threads).div_ceil(4).max(1) * 4;
            let bounds: Vec<(usize, usize)> = (0..threads)
                .map(|t| ((t * stripe).min(last), ((t + 1) * stripe).min(last)))
                .collect();
            let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
                let hs: Vec<_> = bounds
                    .iter()
                    .map(|&(a, b)| {
                        s.spawn(move || {
                            let mut v = Vec::new();
                            find_range_m0m1_safe(data, a, b, &mut v);
                            v
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            parts.concat()
        }
        FinderKind::Avx2TwoByte | FinderKind::Avx2ThreeByte => {
            if data.len() < 6 {
                return Vec::new();
            }
            let end_byte = data.len() - 5;
            if threads == 1 {
                let mut v = Vec::new();
                if finder == FinderKind::Avx2TwoByte {
                    find_range_avx2_2b(data, 0, end_byte, &mut v);
                } else {
                    find_range_avx2_3b(data, 0, end_byte, &mut v);
                }
                return v;
            }
            let stripe = end_byte.div_ceil(threads).max(64);
            let bounds: Vec<(usize, usize)> = (0..threads)
                .map(|t| ((t * stripe).min(end_byte), ((t + 1) * stripe).min(end_byte)))
                .collect();
            let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
                let hs: Vec<_> = bounds
                    .iter()
                    .map(|&(a, b)| {
                        s.spawn(move || {
                            let mut v = Vec::new();
                            if finder == FinderKind::Avx2TwoByte {
                                find_range_avx2_2b(data, a, b, &mut v);
                            } else {
                                find_range_avx2_3b(data, a, b, &mut v);
                            }
                            v
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            parts.concat()
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Header-Only Pre-LUT / Kraft-Sum Block Certificate Validator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectReason {
    BadMagic,
    Truncated,
    Randomised,
    OrigPtrAboveMax,
    NoSymbols,
    BadGroups,
    BadSelectors,
    BadSelectorUnary,
    BadCodeLength,
    KraftOversubscribed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertVerdict {
    Valid {
        orig_ptr: u32,
        n_groups: u8,
        n_sel: u16,
    },
    Reject(RejectReason),
}

/// Zero-allocation header-only block certificate check at `bit`.
/// Rejects false `BLOCK_MAGIC` hits before allocating `syms`, filling `24 KiB` Huffman
/// LUTs, or touching BWT inversion. Uses level-agnostic `orig_ptr <= 900_010` so a
/// valid block of any bzip2 level (`1..=9`) is never rejected on an uncertain level hint.
/// Kraft feasibility (`sum 2^(20 - l_i) <= 2^20`) is checked on used groups only.
#[inline]
pub fn certify_block_header(data: &[u8], bit: u64) -> CertVerdict {
    if read48(data, bit) != Some(BLOCK_MAGIC) {
        return CertVerdict::Reject(RejectReason::BadMagic);
    }
    let mut br = Bits::at(data, bit + 48);
    let _crc = br.bits(32);
    if br.bit() {
        return CertVerdict::Reject(RejectReason::Randomised);
    }
    let orig_ptr = br.bits(24);
    if orig_ptr as usize > 900_010 {
        return CertVerdict::Reject(RejectReason::OrigPtrAboveMax);
    }
    let in_use16 = br.bits(16) as u16;
    if in_use16 == 0 {
        return CertVerdict::Reject(RejectReason::NoSymbols);
    }
    let mut n_in_use = 0usize;
    let mut mask16 = in_use16;
    while mask16 != 0 {
        // Count set bits in the next active 16-bit symbol map
        mask16 &= mask16 - 1;
        n_in_use += (br.bits(16) as u16).count_ones() as usize;
    }
    if br.overran() {
        return CertVerdict::Reject(RejectReason::Truncated);
    }
    if n_in_use == 0 {
        return CertVerdict::Reject(RejectReason::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = br.bits(3) as usize;
    if !(2..=6).contains(&n_groups) {
        return CertVerdict::Reject(RejectReason::BadGroups);
    }
    let n_sel = br.bits(15) as usize;
    if n_sel < 1 {
        return CertVerdict::Reject(RejectReason::BadSelectors);
    }
    if br.overran() {
        return CertVerdict::Reject(RejectReason::Truncated);
    }

    // Validate all `n_sel` selector unary codes and track which groups are actually used
    let mut mtf: u64 = 0x0504_0302_0100;
    let mut used_groups: u8 = 0;
    for s_idx in 0..n_sel {
        let mut j = 0usize;
        while br.bit() {
            j += 1;
            if j >= n_groups {
                return CertVerdict::Reject(RejectReason::BadSelectorUnary);
            }
        }
        if br.overran() {
            return CertVerdict::Reject(RejectReason::Truncated);
        }
        if s_idx < 18_002 {
            let sh = (j * 8) as u32;
            let g = ((mtf >> sh) & 0xff) as u8;
            let lo_mask = (1u64 << sh) - 1;
            mtf = ((mtf & lo_mask) << 8) | (mtf & !lo_mask & !(0xffu64 << sh)) | g as u64;
            used_groups |= 1u8 << g;
        }
    }

    // Validate delta-coded code lengths in 1..=20 and canonical Kraft sum <= 2^20
    const KRAFT_LIMIT: u32 = 1u32 << 20;
    for g in 0..n_groups {
        let mut curr = br.bits(5) as i32;
        if !(1..=20).contains(&curr) {
            return CertVerdict::Reject(RejectReason::BadCodeLength);
        }
        let mut kraft = 0u32;
        for _ in 0..alpha {
            loop {
                if !(1..=20).contains(&curr) {
                    return CertVerdict::Reject(RejectReason::BadCodeLength);
                }
                if !br.bit() {
                    break;
                }
                if br.bit() {
                    curr -= 1;
                } else {
                    curr += 1;
                }
                if br.overran() {
                    return CertVerdict::Reject(RejectReason::Truncated);
                }
            }
            kraft = kraft.saturating_add(1u32 << (20 - curr as u32));
        }
        if br.overran() {
            return CertVerdict::Reject(RejectReason::Truncated);
        }
        if ((used_groups >> g) & 1 != 0) && kraft > KRAFT_LIMIT {
            return CertVerdict::Reject(RejectReason::KraftOversubscribed);
        }
    }

    CertVerdict::Valid {
        orig_ptr,
        n_groups: n_groups as u8,
        n_sel: n_sel.min(u16::MAX as usize) as u16,
    }
}

// ---------------------------------------------------------------------------
// 3. Stats & Surgical Local Reconciliation Helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PoolStats {
    pub candidates_raw: u64,
    pub candidates_certified: u64,
    pub candidates_rejected: u64,
    pub blocks_fast_path: u64,
    pub blocks_reconciled_level: u64,
    pub blocks_reconciled_gap: u64,
    pub discovery_ns: u64,
    pub cert_ns: u64,
    pub first_block_us: u64,
    pub worker_exec_ns: u64,
    pub worker_run_delay_ns: u64,
    pub worker_wait_ns: u64,
    pub worker_scan_ns: u64,
    pub worker_decode_ns: u64,
    pub worker_nvcsw: u64,
    pub worker_nivcsw: u64,
    pub peak_in_flight: usize,
    pub stripes_discovered: u64,
}

#[inline]
fn read_thread_sched() -> (u64, u64, u64, u64) {
    let sched = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    let mut it = sched.split_whitespace();
    let exec_ns: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let delay_ns: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap_or_default();
    let mut nvcsw = 0u64;
    let mut nivcsw = 0u64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            nvcsw = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            nivcsw = rest.trim().parse().unwrap_or(0);
        }
    }
    (exec_ns, delay_ns, nvcsw, nivcsw)
}

struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
    worker: usize,
}

fn decode_candidate_block(
    data: &[u8],
    bit: u64,
    level: u32,
    k: Kernels,
    worker: usize,
    out: Option<Vec<u8>>,
    syms: &mut Vec<u16>,
    scan: &mut ScanScratch,
    scratch: &mut Scratch<bwt::OpenCells>,
    scan_ns_acc: &AtomicU64,
    decode_ns_acc: &AtomicU64,
) -> Option<Done> {
    let t0 = Instant::now();
    let mut br = Bits::at(data, bit);
    let item = block::read_item_with_scratch(&mut br, level, std::mem::take(syms), scan);
    scan_ns_acc.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    if br.overran() {
        match item {
            Ok(Item::Block(b)) => *syms = b.syms,
            Err((_, s)) => *syms = s,
            Ok(Item::End(_)) => {}
        }
        return None;
    }
    let end = br.bit_pos();
    let mut b = match item {
        Ok(Item::Block(b)) => b,
        Ok(Item::End(_)) => return None,
        Err((_, s)) => {
            *syms = s;
            return None;
        }
    };
    let crc = b.crc;
    let t1 = Instant::now();
    let mut given = out;
    let bytes = decode_owned(&mut b, k, scratch, |n, s| {
        *syms = s;
        let mut v = given.take().unwrap_or_default();
        v.reserve(n.saturating_sub(v.len()));
        v
    });
    decode_ns_acc.fetch_add(t1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    if syms.capacity() == 0 {
        *syms = std::mem::take(&mut b.syms);
    }
    bytes.ok().map(|bytes| Done {
        end,
        level,
        bytes,
        crc,
        worker,
    })
}

/// Surgical local single-block exact decode at `(bit, level)` matching `stream::Scanner`
/// and `decode_owned` error-for-error (never falls back to whole-file re-decode).
fn reconcile_single_block(
    data: &[u8],
    bit: u64,
    level: u32,
    block_index: u64,
    k: Kernels,
    syms: &mut Vec<u16>,
    scan: &mut ScanScratch,
    scratch: &mut Scratch<bwt::OpenCells>,
    out_buf: &mut Vec<u8>,
) -> Result<(u64, u32), Error> {
    let err = |kind| Error {
        kind,
        block: Some(block_index),
        bit: Some(bit),
    };
    let mut br = Bits::at(data, bit);
    let item = block::read_item_with_scratch(&mut br, level, std::mem::take(syms), scan);
    if br.overran() {
        match item {
            Ok(Item::Block(b)) => *syms = b.syms,
            Err((_, s)) => *syms = s,
            Ok(Item::End(_)) => {}
        }
        return Err(err(ErrorKind::Truncated));
    }
    let end = br.bit_pos();
    let mut b = match item {
        Ok(Item::Block(b)) => b,
        Ok(Item::End(_)) => return Err(err(ErrorKind::BadBlockMagic)),
        Err((kind, s)) => {
            *syms = s;
            return Err(err(kind));
        }
    };
    let crc = b.crc;
    let taken = std::mem::take(out_buf);
    let res = decode_owned(&mut b, k, scratch, |n, s| {
        *syms = s;
        let mut v = taken;
        v.clear();
        v.reserve(n.saturating_sub(v.len()));
        v
    });
    if syms.capacity() == 0 {
        *syms = std::mem::take(&mut b.syms);
    }
    match res {
        Ok(bytes) => {
            *out_buf = bytes;
            Ok((end, crc))
        }
        Err(kind) => Err(err(kind)),
    }
}

fn take_affinity_buf(free: &mut Vec<(usize, Vec<u8>)>, worker: usize) -> Option<Vec<u8>> {
    if let Some(pos) = free.iter().rposition(|&(owner, _)| owner == worker) {
        Some(free.remove(pos).1)
    } else {
        free.pop().map(|(_, v)| v)
    }
}

fn recycle_buf(free: &mut Vec<(usize, Vec<u8>)>, window: usize, worker: usize, mut v: Vec<u8>) {
    if free.len() < window {
        v.clear();
        free.push((worker, v));
    }
}

// ---------------------------------------------------------------------------
// 4. Architecture A: Upfront Parallel SIMD Discovery + Kraft Cert + Surgical Pool
// ---------------------------------------------------------------------------

struct SimdPoolState {
    results: Vec<Option<Option<Done>>>,
    base: usize,
    next: usize,
    in_flight: usize,
    peak_in_flight: usize,
    free: Vec<(usize, Vec<u8>)>,
}

pub fn decode_simd_pool(
    data: &[u8],
    workers: usize,
    slots_mult: usize,
    finder: FinderKind,
    use_cert: bool,
    mut sink: impl FnMut(&[u8]),
) -> Result<PoolStats, Error> {
    let t_start = Instant::now();
    let workers = workers.max(1);
    let window = (workers * slots_mult.max(1)).max(2);
    let k = Kernels::detect();
    let mut stats = PoolStats::default();

    // Upfront parallel SIMD discovery
    let t_disc = Instant::now();
    let raw_cands = find_all_magics(data, finder, workers);
    stats.discovery_ns = t_disc.elapsed().as_nanos() as u64;
    stats.candidates_raw = raw_cands.len() as u64;

    // Header-only Kraft certification + stream-level propagation
    let t_cert = Instant::now();
    let mut cands = Vec::with_capacity(raw_cands.len());
    let mut levels = Vec::with_capacity(raw_cands.len());
    let mut cur_level = header_level(data, 32).unwrap_or(9);
    for &bit in &raw_cands {
        if let Some(l) = header_level(data, bit) {
            cur_level = l;
        }
        if use_cert {
            match certify_block_header(data, bit) {
                CertVerdict::Valid { .. } => {
                    cands.push(bit);
                    levels.push(cur_level);
                    stats.candidates_certified += 1;
                }
                CertVerdict::Reject(_) => {
                    stats.candidates_rejected += 1;
                }
            }
        } else {
            cands.push(bit);
            levels.push(cur_level);
            stats.candidates_certified += 1;
        }
    }
    stats.cert_ns = t_cert.elapsed().as_nanos() as u64;

    let stop = AtomicBool::new(false);
    let first_block_us = AtomicU64::new(0);
    let w_exec = AtomicU64::new(0);
    let w_delay = AtomicU64::new(0);
    let w_wait = AtomicU64::new(0);
    let w_scan = AtomicU64::new(0);
    let w_decode = AtomicU64::new(0);
    let w_nvcsw = AtomicU64::new(0);
    let w_nivcsw = AtomicU64::new(0);

    let state = Mutex::new(SimdPoolState {
        results: (0..cands.len()).map(|_| None).collect(),
        base: 0,
        next: 0,
        in_flight: 0,
        peak_in_flight: 0,
        free: Vec::with_capacity(window),
    });
    let cv = Condvar::new();

    let res = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for wid in 0..workers {
            let cands_ref = &cands;
            let levels_ref = &levels;
            let state_ref = &state;
            let cv_ref = &cv;
            let stop_ref = &stop;
            let first_ref = &first_block_us;
            let w_exec_r = &w_exec;
            let w_delay_r = &w_delay;
            let w_wait_r = &w_wait;
            let w_scan_r = &w_scan;
            let w_decode_r = &w_decode;
            let w_nvcsw_r = &w_nvcsw;
            let w_nivcsw_r = &w_nivcsw;
            handles.push(scope.spawn(move || {
                let s0 = read_thread_sched();
                let mut scratch = Scratch::<bwt::OpenCells>::default();
                let mut scan = ScanScratch::default();
                let mut syms: Vec<u16> = Vec::new();
                loop {
                    let tw = Instant::now();
                    let (i, out) = {
                        let mut st = state_ref.lock().unwrap();
                        loop {
                            if stop_ref.load(Ordering::Acquire) {
                                drop(st);
                                let s1 = read_thread_sched();
                                w_exec_r.fetch_add(s1.0.saturating_sub(s0.0), Ordering::Relaxed);
                                w_delay_r.fetch_add(s1.1.saturating_sub(s0.1), Ordering::Relaxed);
                                w_nvcsw_r.fetch_add(s1.2.saturating_sub(s0.2), Ordering::Relaxed);
                                w_nivcsw_r.fetch_add(s1.3.saturating_sub(s0.3), Ordering::Relaxed);
                                return;
                            }
                            if st.next < st.base {
                                st.next = st.base;
                            }
                            if st.next >= cands_ref.len() {
                                drop(st);
                                let s1 = read_thread_sched();
                                w_exec_r.fetch_add(s1.0.saturating_sub(s0.0), Ordering::Relaxed);
                                w_delay_r.fetch_add(s1.1.saturating_sub(s0.1), Ordering::Relaxed);
                                w_nvcsw_r.fetch_add(s1.2.saturating_sub(s0.2), Ordering::Relaxed);
                                w_nivcsw_r.fetch_add(s1.3.saturating_sub(s0.3), Ordering::Relaxed);
                                return;
                            }
                            if st.next < st.base + window {
                                let idx = st.next;
                                st.next += 1;
                                st.in_flight += 1;
                                if st.in_flight > st.peak_in_flight {
                                    st.peak_in_flight = st.in_flight;
                                }
                                let buf = take_affinity_buf(&mut st.free, wid);
                                break (idx, buf);
                            }
                            st = cv_ref.wait(st).unwrap();
                        }
                    };
                    w_wait_r.fetch_add(tw.elapsed().as_nanos() as u64, Ordering::Relaxed);

                    let bit = cands_ref[i];
                    let lvl = levels_ref[i];
                    let done = catch_unwind(AssertUnwindSafe(|| {
                        decode_candidate_block(
                            data, bit, lvl, k, wid, out, &mut syms, &mut scan, &mut scratch,
                            w_scan_r, w_decode_r,
                        )
                    }))
                    .unwrap_or_else(|_| {
                        scratch = Scratch::default();
                        scan = ScanScratch::default();
                        None
                    });

                    if done.is_some() && first_ref.load(Ordering::Relaxed) == 0 {
                        let _ = first_ref.compare_exchange(
                            0,
                            t_start.elapsed().as_micros().max(1) as u64,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    }

                    let mut st = state_ref.lock().unwrap();
                    st.in_flight = st.in_flight.saturating_sub(1);
                    if i >= st.base {
                        st.results[i] = Some(done);
                    } else if let Some(d) = done {
                        recycle_buf(&mut st.free, window, d.worker, d.bytes);
                    }
                    drop(st);
                    cv_ref.notify_all();
                }
            }));
        }

        // Ordered chain consumer with surgical local reconciliation
        let mut local_syms: Vec<u16> = Vec::new();
        let mut local_scan = ScanScratch::default();
        let mut local_scratch = Scratch::<bwt::OpenCells>::default();
        let mut local_out: Vec<u8> = Vec::new();

        let len_bits = data.len() as u64 * 8;
        let mut bit = 0u64;
        let mut first_stream = true;
        let mut block_index = 0u64;

        let out_res: Result<(), Error> = loop {
            let at_byte = (bit / 8) as usize;
            if at_byte >= data.len() {
                if first_stream {
                    break Err(Error {
                        kind: ErrorKind::Empty,
                        block: None,
                        bit: Some(bit),
                    });
                }
                break Ok(());
            }
            let level = match data.get(at_byte..at_byte + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => {
                    break Err(Error {
                        kind: if first_stream {
                            ErrorKind::NotBz2
                        } else {
                            ErrorKind::TrailingData
                        },
                        block: None,
                        bit: Some(bit),
                    });
                }
            };
            first_stream = false;
            bit += 32;
            let mut combined = 0u32;

            let stream_res: Result<(), Error> = loop {
                match read48(data, bit) {
                    Some(END_MAGIC) => {
                        let mut br = Bits::at(data, bit);
                        let item = block::read_item(&mut br, level, Vec::new());
                        if br.overran() || br.bit_pos() > len_bits {
                            break Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_index),
                                bit: Some(bit),
                            });
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == combined => {
                                bit = br.bit_pos().div_ceil(8) * 8;
                                break Ok(());
                            }
                            Ok(Item::End(stored)) => {
                                break Err(Error {
                                    kind: ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    },
                                    block: Some(block_index),
                                    bit: Some(bit),
                                });
                            }
                            _ => {
                                break Err(Error {
                                    kind: ErrorKind::BadBlockMagic,
                                    block: Some(block_index),
                                    bit: Some(bit),
                                });
                            }
                        }
                    }
                    Some(BLOCK_MAGIC) => {
                        // Look up certified candidate
                        let fast_done = if let Ok(i) = cands.binary_search(&bit) {
                            let mut st = state.lock().unwrap();
                            if st.base < i {
                                for j in st.base..i {
                                    if let Some(Some(d)) = st.results[j].take() {
                                        recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                    }
                                }
                                st.base = i;
                                cv.notify_all();
                            }
                            let got = loop {
                                if let Some(r) = st.results[i].take() {
                                    break r;
                                }
                                st = cv.wait(st).unwrap();
                            };
                            st.base = i + 1;
                            cv.notify_all();
                            got
                        } else {
                            None
                        };

                        if let Some(d) = fast_done {
                            if d.level == level {
                                combined = combined.rotate_left(1) ^ d.crc;
                                sink(&d.bytes);
                                bit = d.end;
                                block_index += 1;
                                stats.blocks_fast_path += 1;
                                let mut st = state.lock().unwrap();
                                recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                continue;
                            } else {
                                // Recycle wrong-level output, reconcile ONLY this block!
                                {
                                    let mut st = state.lock().unwrap();
                                    recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                }
                                match reconcile_single_block(
                                    data,
                                    bit,
                                    level,
                                    block_index,
                                    k,
                                    &mut local_syms,
                                    &mut local_scan,
                                    &mut local_scratch,
                                    &mut local_out,
                                ) {
                                    Ok((end, crc)) => {
                                        combined = combined.rotate_left(1) ^ crc;
                                        sink(&local_out);
                                        bit = end;
                                        block_index += 1;
                                        stats.blocks_reconciled_level += 1;
                                        continue;
                                    }
                                    Err(e) => break Err(e),
                                }
                            }
                        } else {
                            // Surgical local reconciliation for gap / rejected / failed candidate
                            match reconcile_single_block(
                                data,
                                bit,
                                level,
                                block_index,
                                k,
                                &mut local_syms,
                                &mut local_scan,
                                &mut local_scratch,
                                &mut local_out,
                            ) {
                                Ok((end, crc)) => {
                                    combined = combined.rotate_left(1) ^ crc;
                                    sink(&local_out);
                                    bit = end;
                                    block_index += 1;
                                    stats.blocks_reconciled_gap += 1;
                                    continue;
                                }
                                Err(e) => break Err(e),
                            }
                        }
                    }
                    _ => {
                        // Exact production error (Truncated vs BadBlockMagic)
                        match reconcile_single_block(
                            data,
                            bit,
                            level,
                            block_index,
                            k,
                            &mut local_syms,
                            &mut local_scan,
                            &mut local_scratch,
                            &mut local_out,
                        ) {
                            Ok(_) => unreachable!(),
                            Err(e) => break Err(e),
                        }
                    }
                }
            };
            if let Err(e) = stream_res {
                break Err(e);
            }
        };

        stop.store(true, Ordering::Release);
        {
            let _st = state.lock().unwrap();
            cv.notify_all();
        }
        for h in handles {
            let _ = h.join();
        }
        out_res
    });

    let st = state.lock().unwrap();
    stats.peak_in_flight = st.peak_in_flight;
    stats.first_block_us = first_block_us.load(Ordering::Relaxed);
    stats.worker_exec_ns = w_exec.load(Ordering::Relaxed);
    stats.worker_run_delay_ns = w_delay.load(Ordering::Relaxed);
    stats.worker_wait_ns = w_wait.load(Ordering::Relaxed);
    stats.worker_scan_ns = w_scan.load(Ordering::Relaxed);
    stats.worker_decode_ns = w_decode.load(Ordering::Relaxed);
    stats.worker_nvcsw = w_nvcsw.load(Ordering::Relaxed);
    stats.worker_nivcsw = w_nivcsw.load(Ordering::Relaxed);

    res.map(|()| stats)
}

// ---------------------------------------------------------------------------
// 5. Architecture B: Zero-Barrier L2-Hot Stripe-on-Demand + Kraft Cert + Surgical Pool
// ---------------------------------------------------------------------------

struct StripeCand {
    bit: u64,
    level: u32,
    result: Option<Option<Done>>,
}

struct StripeState {
    cands: Vec<StripeCand>,
    next_decode: usize,
    base: usize,
    next_stripe: usize,
    discovered_byte: usize,
    discovering: bool,
    all_discovered: bool,
    last_level: u32,
    in_flight: usize,
    peak_in_flight: usize,
    free: Vec<(usize, Vec<u8>)>,
    cands_raw: u64,
    cands_cert: u64,
    cands_rej: u64,
    stripes_done: u64,
}

fn discover_one_stripe(
    data: &[u8],
    stripe_idx: usize,
    stripe_bytes: usize,
    end_byte: usize,
    finder: FinderKind,
    use_cert: bool,
    raw_buf: &mut Vec<u64>,
    disc_ns: &AtomicU64,
    cert_ns: &AtomicU64,
) -> (usize, Vec<u64>, u64, u64) {
    let a = (stripe_idx * stripe_bytes).min(end_byte);
    let b = ((stripe_idx + 1) * stripe_bytes).min(end_byte);
    raw_buf.clear();
    let t0 = Instant::now();
    match finder {
        FinderKind::Avx2TwoByte => find_range_avx2_2b(data, a, b, raw_buf),
        FinderKind::Avx2ThreeByte => find_range_avx2_3b(data, a, b, raw_buf),
        FinderKind::F4M0M1Safe | FinderKind::F4Bitset => {
            find_range_8shift_scalar(data, a, b, raw_buf)
        }
    }
    disc_ns.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    let raw_cnt = raw_buf.len() as u64;

    let t1 = Instant::now();
    let mut kept = Vec::with_capacity(raw_buf.len());
    let mut rej = 0u64;
    if use_cert {
        for &bit in raw_buf.iter() {
            match certify_block_header(data, bit) {
                CertVerdict::Valid { .. } => kept.push(bit),
                CertVerdict::Reject(_) => rej += 1,
            }
        }
    } else {
        kept.extend_from_slice(raw_buf);
    }
    cert_ns.fetch_add(t1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    (b, kept, raw_cnt, rej)
}

pub fn decode_stripe_cert(
    data: &[u8],
    workers: usize,
    slots_mult: usize,
    stripe_kb: usize,
    finder: FinderKind,
    use_cert: bool,
    mut sink: impl FnMut(&[u8]),
) -> Result<PoolStats, Error> {
    let t_start = Instant::now();
    let workers = workers.max(1);
    let window = (workers * slots_mult.max(1)).max(2);
    let stripe_bytes = (stripe_kb.max(16) * 1024).max(16_384);
    let end_byte = data.len().saturating_sub(5);
    let n_stripes = if data.len() < 6 {
        0
    } else {
        end_byte.div_ceil(stripe_bytes)
    };
    let k = Kernels::detect();

    let stop = AtomicBool::new(false);
    let first_block_us = AtomicU64::new(0);
    let disc_ns = AtomicU64::new(0);
    let cert_ns = AtomicU64::new(0);
    let w_exec = AtomicU64::new(0);
    let w_delay = AtomicU64::new(0);
    let w_wait = AtomicU64::new(0);
    let w_scan = AtomicU64::new(0);
    let w_decode = AtomicU64::new(0);
    let w_nvcsw = AtomicU64::new(0);
    let w_nivcsw = AtomicU64::new(0);

    let state = Mutex::new(StripeState {
        cands: Vec::with_capacity((data.len() / 24_000).max(16)),
        next_decode: 0,
        base: 0,
        next_stripe: 0,
        discovered_byte: 0,
        discovering: false,
        all_discovered: n_stripes == 0,
        last_level: header_level(data, 32).unwrap_or(9),
        in_flight: 0,
        peak_in_flight: 0,
        free: Vec::with_capacity(window),
        cands_raw: 0,
        cands_cert: 0,
        cands_rej: 0,
        stripes_done: 0,
    });
    let cv = Condvar::new();

    let mut blocks_fast_path = 0u64;
    let mut blocks_reconciled_level = 0u64;
    let mut blocks_reconciled_gap = 0u64;

    let res = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for wid in 0..workers {
            let state_ref = &state;
            let cv_ref = &cv;
            let stop_ref = &stop;
            let first_ref = &first_block_us;
            let disc_r = &disc_ns;
            let cert_r = &cert_ns;
            let w_exec_r = &w_exec;
            let w_delay_r = &w_delay;
            let w_wait_r = &w_wait;
            let w_scan_r = &w_scan;
            let w_decode_r = &w_decode;
            let w_nvcsw_r = &w_nvcsw;
            let w_nivcsw_r = &w_nivcsw;
            handles.push(scope.spawn(move || {
                let s0 = read_thread_sched();
                let mut scratch = Scratch::<bwt::OpenCells>::default();
                let mut scan = ScanScratch::default();
                let mut syms: Vec<u16> = Vec::new();
                let mut raw_buf: Vec<u64> = Vec::with_capacity(64);

                loop {
                    let tw = Instant::now();
                    let action: Option<(usize, u64, u32, Option<Vec<u8>>)> = {
                        let mut st = state_ref.lock().unwrap();
                        loop {
                            if stop_ref.load(Ordering::Acquire) {
                                break None;
                            }
                            if st.next_decode < st.base {
                                st.next_decode = st.base;
                            }
                            // 1) Ready candidate within bounded 2*W window -> claim immediately
                            if st.next_decode < st.cands.len() && st.next_decode < st.base + window {
                                let idx = st.next_decode;
                                st.next_decode += 1;
                                st.in_flight += 1;
                                if st.in_flight > st.peak_in_flight {
                                    st.peak_in_flight = st.in_flight;
                                }
                                let bit = st.cands[idx].bit;
                                let lvl = st.cands[idx].level;
                                let buf = take_affinity_buf(&mut st.free, wid);
                                break Some((idx, bit, lvl, buf));
                            }
                            // 2) Need more candidates inside window -> discover next stripe L2-hot!
                            if !st.all_discovered
                                && !st.discovering
                                && st.cands.len() < st.base + window
                            {
                                let s_idx = st.next_stripe;
                                st.next_stripe += 1;
                                st.discovering = true;
                                drop(st);

                                let (new_disc_byte, kept, raw_cnt, rej) = discover_one_stripe(
                                    data,
                                    s_idx,
                                    stripe_bytes,
                                    end_byte,
                                    finder,
                                    use_cert,
                                    &mut raw_buf,
                                    disc_r,
                                    cert_r,
                                );

                                st = state_ref.lock().unwrap();
                                st.cands_raw += raw_cnt;
                                st.cands_rej += rej;
                                st.cands_cert += kept.len() as u64;
                                st.stripes_done += 1;
                                for bit in kept {
                                    if let Some(l) = header_level(data, bit) {
                                        st.last_level = l;
                                    }
                                    let lvl = st.last_level;
                                    st.cands.push(StripeCand {
                                        bit,
                                        level: lvl,
                                        result: None,
                                    });
                                }
                                st.discovered_byte = new_disc_byte;
                                if st.next_stripe >= n_stripes {
                                    st.all_discovered = true;
                                }
                                st.discovering = false;
                                cv_ref.notify_all();
                                // Loop immediately so THIS worker claims the first L2-hot block!
                                continue;
                            }
                            // 3) All work finished
                            if st.all_discovered && st.next_decode >= st.cands.len() {
                                break None;
                            }
                            // 4) Window full or another worker discovering a 12us stripe
                            st = cv_ref.wait(st).unwrap();
                        }
                    };
                    w_wait_r.fetch_add(tw.elapsed().as_nanos() as u64, Ordering::Relaxed);

                    let Some((i, bit, lvl, out)) = action else {
                        let s1 = read_thread_sched();
                        w_exec_r.fetch_add(s1.0.saturating_sub(s0.0), Ordering::Relaxed);
                        w_delay_r.fetch_add(s1.1.saturating_sub(s0.1), Ordering::Relaxed);
                        w_nvcsw_r.fetch_add(s1.2.saturating_sub(s0.2), Ordering::Relaxed);
                        w_nivcsw_r.fetch_add(s1.3.saturating_sub(s0.3), Ordering::Relaxed);
                        return;
                    };

                    let done = catch_unwind(AssertUnwindSafe(|| {
                        decode_candidate_block(
                            data, bit, lvl, k, wid, out, &mut syms, &mut scan, &mut scratch,
                            w_scan_r, w_decode_r,
                        )
                    }))
                    .unwrap_or_else(|_| {
                        scratch = Scratch::default();
                        scan = ScanScratch::default();
                        None
                    });

                    if done.is_some() && first_ref.load(Ordering::Relaxed) == 0 {
                        let _ = first_ref.compare_exchange(
                            0,
                            t_start.elapsed().as_micros().max(1) as u64,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    }

                    let mut st = state_ref.lock().unwrap();
                    st.in_flight = st.in_flight.saturating_sub(1);
                    if i >= st.base {
                        st.cands[i].result = Some(done);
                    } else if let Some(d) = done {
                        recycle_buf(&mut st.free, window, d.worker, d.bytes);
                    }
                    drop(st);
                    cv_ref.notify_all();
                }
            }));
        }

        // Ordered chain consumer with surgical local reconciliation
        let mut local_syms: Vec<u16> = Vec::new();
        let mut local_scan = ScanScratch::default();
        let mut local_scratch = Scratch::<bwt::OpenCells>::default();
        let mut local_out: Vec<u8> = Vec::new();
        let mut local_raw: Vec<u64> = Vec::with_capacity(64);

        let len_bits = data.len() as u64 * 8;
        let mut bit = 0u64;
        let mut first_stream = true;
        let mut block_index = 0u64;

        let out_res: Result<(), Error> = loop {
            let at_byte = (bit / 8) as usize;
            if at_byte >= data.len() {
                if first_stream {
                    break Err(Error {
                        kind: ErrorKind::Empty,
                        block: None,
                        bit: Some(bit),
                    });
                }
                break Ok(());
            }
            let level = match data.get(at_byte..at_byte + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => {
                    break Err(Error {
                        kind: if first_stream {
                            ErrorKind::NotBz2
                        } else {
                            ErrorKind::TrailingData
                        },
                        block: None,
                        bit: Some(bit),
                    });
                }
            };
            first_stream = false;
            bit += 32;
            let mut combined = 0u32;

            // Hint the current stream's true level to future stripe discoveries
            {
                let mut st = state.lock().unwrap();
                st.last_level = level;
            }

            let stream_res: Result<(), Error> = loop {
                match read48(data, bit) {
                    Some(END_MAGIC) => {
                        let mut br = Bits::at(data, bit);
                        let item = block::read_item(&mut br, level, Vec::new());
                        if br.overran() || br.bit_pos() > len_bits {
                            break Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_index),
                                bit: Some(bit),
                            });
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == combined => {
                                bit = br.bit_pos().div_ceil(8) * 8;
                                break Ok(());
                            }
                            Ok(Item::End(stored)) => {
                                break Err(Error {
                                    kind: ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    },
                                    block: Some(block_index),
                                    bit: Some(bit),
                                });
                            }
                            _ => {
                                break Err(Error {
                                    kind: ErrorKind::BadBlockMagic,
                                    block: Some(block_index),
                                    bit: Some(bit),
                                });
                            }
                        }
                    }
                    Some(BLOCK_MAGIC) => {
                        // Ensure stripes covering `bit` have been discovered
                        let target_byte = (bit / 8) as usize;
                        let fast_done = {
                            let mut st = state.lock().unwrap();
                            while !st.all_discovered && st.discovered_byte <= target_byte {
                                if !st.discovering {
                                    let s_idx = st.next_stripe;
                                    st.next_stripe += 1;
                                    st.discovering = true;
                                    drop(st);
                                    let (new_disc_byte, kept, raw_cnt, rej) = discover_one_stripe(
                                        data,
                                        s_idx,
                                        stripe_bytes,
                                        end_byte,
                                        finder,
                                        use_cert,
                                        &mut local_raw,
                                        &disc_ns,
                                        &cert_ns,
                                    );
                                    st = state.lock().unwrap();
                                    st.cands_raw += raw_cnt;
                                    st.cands_rej += rej;
                                    st.cands_cert += kept.len() as u64;
                                    st.stripes_done += 1;
                                    for cbit in kept {
                                        if let Some(l) = header_level(data, cbit) {
                                            st.last_level = l;
                                        }
                                        let lvl = st.last_level;
                                        st.cands.push(StripeCand {
                                            bit: cbit,
                                            level: lvl,
                                            result: None,
                                        });
                                    }
                                    st.discovered_byte = new_disc_byte;
                                    if st.next_stripe >= n_stripes {
                                        st.all_discovered = true;
                                    }
                                    st.discovering = false;
                                    cv.notify_all();
                                } else {
                                    st = cv.wait(st).unwrap();
                                }
                            }

                            if let Ok(i) = st.cands.binary_search_by_key(&bit, |c| c.bit) {
                                if st.base < i {
                                    for j in st.base..i {
                                        if let Some(Some(d)) = st.cands[j].result.take() {
                                            recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                        }
                                    }
                                    st.base = i;
                                    cv.notify_all();
                                }
                                let got = loop {
                                    if let Some(r) = st.cands[i].result.take() {
                                        break r;
                                    }
                                    st = cv.wait(st).unwrap();
                                };
                                st.base = i + 1;
                                cv.notify_all();
                                got
                            } else {
                                None
                            }
                        };

                        if let Some(d) = fast_done {
                            if d.level == level {
                                combined = combined.rotate_left(1) ^ d.crc;
                                sink(&d.bytes);
                                bit = d.end;
                                block_index += 1;
                                blocks_fast_path += 1;
                                let mut st = state.lock().unwrap();
                                recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                continue;
                            } else {
                                {
                                    let mut st = state.lock().unwrap();
                                    recycle_buf(&mut st.free, window, d.worker, d.bytes);
                                    st.last_level = level;
                                }
                                match reconcile_single_block(
                                    data,
                                    bit,
                                    level,
                                    block_index,
                                    k,
                                    &mut local_syms,
                                    &mut local_scan,
                                    &mut local_scratch,
                                    &mut local_out,
                                ) {
                                    Ok((end, crc)) => {
                                        combined = combined.rotate_left(1) ^ crc;
                                        sink(&local_out);
                                        bit = end;
                                        block_index += 1;
                                        blocks_reconciled_level += 1;
                                        continue;
                                    }
                                    Err(e) => break Err(e),
                                }
                            }
                        } else {
                            match reconcile_single_block(
                                data,
                                bit,
                                level,
                                block_index,
                                k,
                                &mut local_syms,
                                &mut local_scan,
                                &mut local_scratch,
                                &mut local_out,
                            ) {
                                Ok((end, crc)) => {
                                    combined = combined.rotate_left(1) ^ crc;
                                    sink(&local_out);
                                    bit = end;
                                    block_index += 1;
                                    blocks_reconciled_gap += 1;
                                    continue;
                                }
                                Err(e) => break Err(e),
                            }
                        }
                    }
                    _ => match reconcile_single_block(
                        data,
                        bit,
                        level,
                        block_index,
                        k,
                        &mut local_syms,
                        &mut local_scan,
                        &mut local_scratch,
                        &mut local_out,
                    ) {
                        Ok(_) => unreachable!(),
                        Err(e) => break Err(e),
                    },
                }
            };
            if let Err(e) = stream_res {
                break Err(e);
            }
        };

        stop.store(true, Ordering::Release);
        {
            let _st = state.lock().unwrap();
            cv.notify_all();
        }
        for h in handles {
            let _ = h.join();
        }
        out_res
    });

    let st = state.lock().unwrap();
    let stats = PoolStats {
        candidates_raw: st.cands_raw,
        candidates_certified: st.cands_cert,
        candidates_rejected: st.cands_rej,
        blocks_fast_path,
        blocks_reconciled_level,
        blocks_reconciled_gap,
        discovery_ns: disc_ns.load(Ordering::Relaxed),
        cert_ns: cert_ns.load(Ordering::Relaxed),
        first_block_us: first_block_us.load(Ordering::Relaxed),
        worker_exec_ns: w_exec.load(Ordering::Relaxed),
        worker_run_delay_ns: w_delay.load(Ordering::Relaxed),
        worker_wait_ns: w_wait.load(Ordering::Relaxed),
        worker_scan_ns: w_scan.load(Ordering::Relaxed),
        worker_decode_ns: w_decode.load(Ordering::Relaxed),
        worker_nvcsw: w_nvcsw.load(Ordering::Relaxed),
        worker_nivcsw: w_nivcsw.load(Ordering::Relaxed),
        peak_in_flight: st.peak_in_flight,
        stripes_discovered: st.stripes_done,
    };

    res.map(|()| stats)
}
