//! CRC-32/BZIP2 (polynomial 0x04C11DB7, MSB first, initial value and final xor all ones),
//! the block CRC bzip2 stores: sliced by 16 (portable), or by carry-less multiplication
//! (PCLMULQDQ with SSE4.1 on x86_64, PMULL on aarch64, dispatched at run time, see
//! `Kernels`).

use super::Kernels;

pub const POLY: u32 = 0x04C1_1DB7;

const fn tables() -> [[u32; 256]; 16] {
    let mut t = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ POLY
            } else {
                c << 1
            };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut j = 1;
    while j < 16 {
        let mut i = 0;
        while i < 256 {
            let p = t[j - 1][i];
            t[j][i] = (p << 8) ^ t[0][(p >> 24) as usize];
            i += 1;
        }
        j += 1;
    }
    t
}

static TABLES: [[u32; 256]; 16] = tables();

/// The CRC of `data`, by the kernels given
pub fn crc32(data: &[u8], k: Kernels) -> u32 {
    !update_with(!0, data, k)
}

/// The CRC register after `data`, from `s` (no initial or final xor), by the kernels given:
/// `update`'s register, so a CRC taken in pieces, each from the register the one before
/// left, is the CRC of the whole (`!update_with(update_with(!0, a, k), b, k)` is the CRC of
/// `a` then `b`)
pub fn update_with(s: u32, data: &[u8], k: Kernels) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if k.clmul && data.len() >= 128 {
            // SAFETY: `k.clmul` is set only when PCLMULQDQ, SSE4.1 and SSSE3 were detected
            // (a `Kernels` invariant)
            return unsafe { clmul_update(s, data) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if k.pmull && data.len() >= 128 {
            // SAFETY: `k.pmull` is set only when ARMv8 PMULL and NEON were detected
            // (a `Kernels` invariant)
            return unsafe { pmull_update(s, data) };
        }
    }
    let _ = k;
    update(s, data)
}

/// The CRC register after `data`, from `s` (no initial or final xor): a byte at a time
/// as bzip2 takes it, 16 at a time where it can (then 8 once, then bytes, for the rest).
/// The 16 lookups of a slice are combined as a balanced tree of XORs, 4 deep, not as one
/// chain of 15
pub fn update(mut s: u32, data: &[u8]) -> u32 {
    let t = &TABLES;
    let mut chunks = data.chunks_exact(16);
    for c in &mut chunks {
        let hi = s ^ u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        let a = (t[15][(hi >> 24) as usize] ^ t[14][((hi >> 16) & 0xff) as usize])
            ^ (t[13][((hi >> 8) & 0xff) as usize] ^ t[12][(hi & 0xff) as usize]);
        let b = (t[11][c[4] as usize] ^ t[10][c[5] as usize])
            ^ (t[9][c[6] as usize] ^ t[8][c[7] as usize]);
        let d = (t[7][c[8] as usize] ^ t[6][c[9] as usize])
            ^ (t[5][c[10] as usize] ^ t[4][c[11] as usize]);
        let e = (t[3][c[12] as usize] ^ t[2][c[13] as usize])
            ^ (t[1][c[14] as usize] ^ t[0][c[15] as usize]);
        s = (a ^ b) ^ (d ^ e);
    }
    let rem = chunks.remainder();
    let tail = if rem.len() >= 8 {
        let c = &rem[..8];
        let hi = s ^ u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        s = (t[7][(hi >> 24) as usize] ^ t[6][((hi >> 16) & 0xff) as usize])
            ^ (t[5][((hi >> 8) & 0xff) as usize] ^ t[4][(hi & 0xff) as usize])
            ^ (t[3][c[4] as usize] ^ t[2][c[5] as usize])
            ^ (t[1][c[6] as usize] ^ t[0][c[7] as usize]);
        &rem[8..]
    } else {
        rem
    };
    for &b in tail {
        s = (s << 8) ^ t[0][((s >> 24) as u8 ^ b) as usize];
    }
    s
}

/// A byte at a time, by the one table: the reference the others are tested against
pub fn update_bytewise(mut s: u32, data: &[u8]) -> u32 {
    for &b in data {
        s = (s << 8) ^ TABLES[0][((s >> 24) as u8 ^ b) as usize];
    }
    s
}

/// x^n mod P (non-reflected, P = x^32 + POLY), as a 32-bit remainder
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
const fn xpow_mod(n: u32) -> u64 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1 << 32) != 0 {
            r ^= (1 << 32) | POLY as u64;
        }
        i += 1;
    }
    r
}

/// 4 x 128-bit lanes folded 512 bits at a time (x^(512+64) and x^512 mod P), the 64 bytes
/// they come to and the remainder by the table. Needs `data.len() >= 128`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clmul_update(state: u32, data: &[u8]) -> u32 {
    use std::arch::x86_64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 128);
    // byte order: the first byte is the highest-degree coefficient
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    // SAFETY (every load): offsets below `blocks * 64 <= data.len()`
    let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
    let blocks = data.len() / 64;
    let mut x0 = ld(p);
    let mut x1 = ld(p.add(16));
    let mut x2 = ld(p.add(32));
    let mut x3 = ld(p.add(48));
    // the initial state goes into the top 32 bits of the first lane
    x0 = _mm_xor_si128(x0, _mm_set_epi32(state as i32, 0, 0, 0));
    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };
    for b in 1..blocks {
        let q = p.add(b * 64);
        x0 = fold(x0, ld(q));
        x1 = fold(x1, ld(q.add(16)));
        x2 = fold(x2, ld(q.add(32)));
        x3 = fold(x3, ld(q.add(48)));
    }
    // the four lanes are congruent (mod P) to the last 64 bytes' worth: through the table
    // from state 0, then the remainder
    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    let s = update(0, &tail);
    update(s, &data[blocks * 64..])
}

/// ARMv8 PMULL twin of `clmul_update`: 4 x 128-bit lanes folded 512 bits at a time
/// (`x^(512+64)` and `x^512 mod P`) via `pmull` / `pmull2`, the 64 bytes they come to and
/// the remainder by the table. Needs `data.len() >= 128`.
///
/// # Safety
///
/// ARMv8 NEON and PMULL must be available; `data.len() >= 128`.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,aes")]
unsafe fn pmull_update(state: u32, data: &[u8]) -> u32 {
    use std::arch::aarch64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 128);
    // Reverse all 16 bytes of a vector: first byte becomes highest-degree coefficient.
    let rev16 = |v: uint8x16_t| -> uint8x16_t {
        let r = vrev64q_u8(v);
        vextq_u8::<8>(r, r)
    };
    let p = data.as_ptr();
    // SAFETY (every load): `blocks = data.len() / 64 >= 2`, so `b * 64 + off + 16 <= data.len()`
    // for every `b in 0..blocks` and `off in {0, 16, 32, 48}`.
    let ld = |q: *const u8| -> uint8x16_t { rev16(vld1q_u8(q)) };
    let blocks = data.len() / 64;
    let mut x0 = ld(p);
    let mut x1 = ld(p.add(16));
    let mut x2 = ld(p.add(32));
    let mut x3 = ld(p.add(48));
    // Initial state goes into bits 96..127 (top 32 bits) of the first lane.
    let st = vreinterpretq_u8_u32(vsetq_lane_u32::<3>(state, vdupq_n_u32(0)));
    x0 = veorq_u8(x0, st);
    let k_u64 = vcombine_u64(vcreate_u64(K_LO), vcreate_u64(K_HI));
    let k_p64 = vreinterpretq_p64_u64(k_u64);
    let fold = |x: uint8x16_t, y: uint8x16_t| -> uint8x16_t {
        let xp = vreinterpretq_p64_u8(x);
        let h: u128 = vmull_high_p64(xp, k_p64);
        let l: u128 = vmull_p64(vgetq_lane_p64::<0>(xp), K_LO);
        // SAFETY: `u128` and `uint8x16_t` are both 16-byte little-endian bit patterns.
        let hv: uint8x16_t = std::mem::transmute(h);
        let lv: uint8x16_t = std::mem::transmute(l);
        veorq_u8(veorq_u8(hv, lv), y)
    };
    for b in 1..blocks {
        let q = p.add(b * 64);
        x0 = fold(x0, ld(q));
        x1 = fold(x1, ld(q.add(16)));
        x2 = fold(x2, ld(q.add(32)));
        x3 = fold(x3, ld(q.add(48)));
    }
    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        // SAFETY: `i * 16 + 16 <= 64 == tail.len()`.
        vst1q_u8(tail.as_mut_ptr().add(i * 16), rev16(x));
    }
    let s = update(0, &tail);
    update(s, &data[blocks * 64..])
}

/// Scalar exact check for any 4 consecutive equal bytes in `data`.
#[inline]
pub fn has_rle1_quartet(data: &[u8]) -> bool {
    let n = data.len();
    if n < 4 {
        return false;
    }
    let mut i = 0;
    while i + 3 < n {
        let b = data[i];
        if data[i + 1] == b && data[i + 2] == b && data[i + 3] == b {
            return true;
        }
        i += 1;
    }
    false
}

/// Computes `Some(next_crc)` in a single pass over `data` if `data` contains NO 4-equal-byte
/// RLE1 quartet (`data[i] == data[i+1] == data[i+2] == data[i+3]`), or `None` immediately upon
/// encountering a quartet (avoiding wasted CRC folding on chunks that require RLE1 expansion).
#[inline]
pub fn try_update_clean_rle1_with(s: u32, data: &[u8], k: Kernels) -> Option<u32> {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 && k.clmul && data.len() >= 129 {
            // SAFETY: `k.avx2 && k.clmul` guarantees AVX2, PCLMULQDQ, SSE4.1, SSSE3, SSE2.
            return unsafe { clmul_update_clean_rle1_avx2(s, data) };
        }
    }
    let _ = k;
    if has_rle1_quartet(data) {
        None
    } else {
        Some(update(s, data))
    }
}

/// Fused single-pass 256-bit AVX2 RLE1 quartet filter + 4x128-bit VEX PCLMULQDQ CRC-32/BZIP2 fold.
/// Breaks immediately on the first 64-byte block containing a quartet so chunks with RLE1 runs
/// pay zero wasted CRC work. Needs `data.len() >= 129`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clmul_update_clean_rle1_avx2(state: u32, data: &[u8]) -> Option<u32> {
    use std::arch::x86_64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 129);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    // Each 64-byte block reads bytes `b*64 .. b*64 + 65` (needs `blocks * 64 + 1 <= data.len()`).
    let blocks = (data.len() - 1) / 64;

    // Block 0
    let y0 = _mm256_loadu_si256(p as *const __m256i);
    let y0s = _mm256_loadu_si256(p.add(1) as *const __m256i);
    let y1 = _mm256_loadu_si256(p.add(32) as *const __m256i);
    let y1s = _mm256_loadu_si256(p.add(33) as *const __m256i);
    let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
    let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
    let m_init = m0 | (m1 << 32);
    if (m_init & (m_init >> 1) & (m_init >> 2)) != 0 {
        return None;
    }
    let mut prev_top2 = m_init >> 62;

    let mut x0 = _mm_xor_si128(
        _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev),
        _mm_set_epi32(state as i32, 0, 0, 0),
    );
    let mut x1 = _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev);
    let mut x2 = _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev);
    let mut x3 = _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev);

    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };

    for b in 1..blocks {
        let q = p.add(b * 64);
        let y0 = _mm256_loadu_si256(q as *const __m256i);
        let y0s = _mm256_loadu_si256(q.add(1) as *const __m256i);
        let y1 = _mm256_loadu_si256(q.add(32) as *const __m256i);
        let y1s = _mm256_loadu_si256(q.add(33) as *const __m256i);

        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
        let m = m0 | (m1 << 32);
        let cross = (m << 2) | prev_top2;
        if ((m & (m >> 1) & (m >> 2)) | ((cross & (cross >> 1) & (cross >> 2)) & 3)) != 0 {
            return None;
        }
        prev_top2 = m >> 62;

        x0 = fold(x0, _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev));
        x1 = fold(x1, _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev));
        x2 = fold(x2, _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev));
        x3 = fold(x3, _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev));
    }

    let done = blocks * 64;
    if has_rle1_quartet(&data[done - 2..]) {
        return None;
    }

    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    let s = update(0, &tail);
    Some(update(s, &data[done..]))
}

/// Outcome of the `H2` (`atlas-settle-v6`) fused RLE1+CRC scan.
#[cfg(feature = "atlas-settle-v6")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanRle1Result {
    /// No quartet found; holds the CRC updated across the full slice.
    Clean(u32),
    /// A quartet was hit at block `prefix_len / 64`; `prefix_crc` is the exact CRC of
    /// `data[..prefix_len]` (safe to reuse when `prefix_len <= first_quartet_pos`).
    Quartet { prefix_len: usize, prefix_crc: u32 },
}

/// Exact GF(2) quotient `floor(x^64 / P)` for CRC-32/BZIP2 (`P = (1 << 32) | POLY`).
#[cfg(all(feature = "atlas-settle-v6", target_arch = "x86_64"))]
const fn barrett_u() -> u64 {
    let p: u64 = (1u64 << 32) | POLY as u64;
    let mut rem: u64 = 1u64 << 32;
    let mut q: u64 = 0;
    let mut k = 0;
    while k <= 32 {
        if (rem >> 32) & 1 != 0 {
            q = (q << 1) | 1;
            rem ^= p;
        } else {
            q <<= 1;
        }
        rem <<= 1;
        k += 1;
    }
    q
}

/// Reduces four 128-bit MSB-first CRC-32/BZIP2 lanes `(x0, x1, x2, x3)` directly to the
/// 32-bit CRC (`M(x) * x^32 mod P`) using CLMUL folds + Barrett reduction (zero 64-byte
/// slice-by-16 tail pass).
///
/// # Safety (B5)
///
/// Caller guarantees PCLMULQDQ, SSE4.1, SSSE3, and SSE2 are available.
#[cfg(all(feature = "atlas-settle-v6", target_arch = "x86_64"))]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clmul_finish_4lanes(
    x0: std::arch::x86_64::__m128i,
    x1: std::arch::x86_64::__m128i,
    x2: std::arch::x86_64::__m128i,
    x3: std::arch::x86_64::__m128i,
) -> u32 {
    use std::arch::x86_64::*;
    const K128_HI: u64 = xpow_mod(128 + 64);
    const K128_LO: u64 = xpow_mod(128);
    const K256_HI: u64 = xpow_mod(256 + 64);
    const K256_LO: u64 = xpow_mod(256);
    const K96: u64 = xpow_mod(96);
    const K64: u64 = xpow_mod(64);
    const P_MOD: u64 = (1u64 << 32) | POLY as u64;
    const U_BAR: u64 = barrett_u();

    let k128 = _mm_set_epi64x(K128_HI as i64, K128_LO as i64);
    let k256 = _mm_set_epi64x(K256_HI as i64, K256_LO as i64);
    let fold = |a: __m128i, b: __m128i, k: __m128i| {
        let h = _mm_clmulepi64_si128(a, k, 0x11);
        let l = _mm_clmulepi64_si128(a, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), b)
    };
    // Tree reduction: x01 = x0*x^128 + x1, x23 = x2*x^128 + x3, t = x01*x^256 + x23
    let x01 = fold(x0, x1, k128);
    let x23 = fold(x2, x3, k128);
    let t = fold(x01, x23, k256);

    // Multiply T(x) = t_hi*x^64 + t_lo by x^32 mod P:
    // v = t_hi * K96 + (t_lo << 32), degree < 96.
    let v_lo_part = _mm_slli_si128(t, 4);
    let v_hi_part = _mm_clmulepi64_si128(t, _mm_set_epi64x(0, K96 as i64), 0x01);
    let v = _mm_xor_si128(v_hi_part, v_lo_part);
    let v_lo = _mm_cvtsi128_si64(v) as u64;
    let v_hi = _mm_extract_epi32(v, 2) as u32 as u64;
    // Wait: v_lo_part kept bits 32..63 of t_hi shifted into bits 96..127 -> ignored because
    // we only read bits 0..95 (`v_lo` = 0..63, `v_hi` = 64..95).
    // Fold bits 64..95 by K64 into 0..63 -> w has degree < 64.
    let w_fold = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
        _mm_cvtsi64_si128(v_hi as i64),
        _mm_cvtsi64_si128(K64 as i64),
        0x00,
    )) as u64;
    let w = v_lo ^ w_fold;

    // 64 -> 32-bit Barrett reduction: q = floor((w >> 32) * U_BAR / 2^32), r = (q * P) ^ w
    let w_hi = _mm_cvtsi64_si128((w >> 32) as i64);
    let q = _mm_clmulepi64_si128(w_hi, _mm_cvtsi64_si128(U_BAR as i64), 0x00);
    let q_hi = _mm_srli_si128(q, 4);
    let qp = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
        q_hi,
        _mm_cvtsi64_si128(P_MOD as i64),
        0x00,
    )) as u64;
    (w ^ qp) as u32
}

/// `H2` (`atlas-settle-v6`): fused single-pass RLE1 quartet filter + CRC-32/BZIP2 fold with
/// V2 CLMUL lane finish and exact prefix-CRC hand-back on quartet hits.
#[cfg(feature = "atlas-settle-v6")]
#[inline]
pub fn try_update_clean_rle1_v6_with(s: u32, data: &[u8], k: Kernels) -> CleanRle1Result {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 && k.clmul && data.len() >= 129 {
            kernel_hit!(SettleV6Avx2);
            // SAFETY: `k.avx2 && k.clmul` guarantees AVX2, PCLMULQDQ, SSE4.1, SSSE3, SSE2.
            return unsafe { clmul_update_clean_rle1_v6_avx2(s, data) };
        }
    }
    kernel_hit!(SettleV6Scalar);
    let _ = k;
    if has_rle1_quartet(data) {
        CleanRle1Result::Quartet {
            prefix_len: 0,
            prefix_crc: s,
        }
    } else {
        CleanRle1Result::Clean(update(s, data))
    }
}

/// # Safety (B5)
///
/// - Caller guarantees AVX2, PCLMULQDQ, SSE4.1, SSSE3, and SSE2 are available.
/// - `data.len() >= 129`, so `blocks = (data.len() - 1) / 64 >= 2` and every 64-byte block
///   read (`q..q + 65`) stays strictly within `data.len()`.
#[cfg(all(feature = "atlas-settle-v6", target_arch = "x86_64"))]
#[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clmul_update_clean_rle1_v6_avx2(state: u32, data: &[u8]) -> CleanRle1Result {
    use std::arch::x86_64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 129);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    let blocks = (data.len() - 1) / 64;

    let y0 = _mm256_loadu_si256(p as *const __m256i);
    let y0s = _mm256_loadu_si256(p.add(1) as *const __m256i);
    let y1 = _mm256_loadu_si256(p.add(32) as *const __m256i);
    let y1s = _mm256_loadu_si256(p.add(33) as *const __m256i);
    let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
    let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
    let m_init = m0 | (m1 << 32);
    if (m_init & (m_init >> 1) & (m_init >> 2)) != 0 {
        return CleanRle1Result::Quartet {
            prefix_len: 0,
            prefix_crc: state,
        };
    }
    let mut prev_top2 = m_init >> 62;

    let mut x0 = _mm_xor_si128(
        _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev),
        _mm_set_epi32(state as i32, 0, 0, 0),
    );
    let mut x1 = _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev);
    let mut x2 = _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev);
    let mut x3 = _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev);

    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };

    for b in 1..blocks {
        let q = p.add(b * 64);
        let y0 = _mm256_loadu_si256(q as *const __m256i);
        let y0s = _mm256_loadu_si256(q.add(1) as *const __m256i);
        let y1 = _mm256_loadu_si256(q.add(32) as *const __m256i);
        let y1s = _mm256_loadu_si256(q.add(33) as *const __m256i);

        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
        let m = m0 | (m1 << 32);
        let cross = (m << 2) | prev_top2;
        if ((m & (m >> 1) & (m >> 2)) | ((cross & (cross >> 1) & (cross >> 2)) & 3)) != 0 {
            let prefix_len = b * 64;
            // Hand back exact CRC of `data[..prefix_len]`; note if a quartet started at
            // `prefix_len - 2` or `prefix_len - 1`, `out_tail_tour` checks `prefix_len <= first_rel`
            // and safely falls back to `self.crc` without reusing the prefix!
            let prefix_crc = clmul_finish_4lanes(x0, x1, x2, x3);
            return CleanRle1Result::Quartet {
                prefix_len,
                prefix_crc,
            };
        }
        prev_top2 = m >> 62;

        x0 = fold(x0, _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev));
        x1 = fold(x1, _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev));
        x2 = fold(x2, _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev));
        x3 = fold(x3, _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev));
    }

    let done = blocks * 64;
    let s = clmul_finish_4lanes(x0, x1, x2, x3);
    if has_rle1_quartet(&data[done - 2..]) {
        return CleanRle1Result::Quartet {
            prefix_len: done,
            prefix_crc: s,
        };
    }
    CleanRle1Result::Clean(update(s, &data[done..]))
}

/// Multiplies two degree-<32 polynomials in GF(2)[x] modulo `x^32 + POLY` (branchless, safe).
#[inline]
const fn gf2_mul_mod_p(mut a: u32, mut b: u32) -> u32 {
    let mut res = 0u32;
    let mut i = 0;
    while i < 32 {
        let mask = 0u32.wrapping_sub(b & 1);
        res ^= a & mask;
        let carry = 0u32.wrapping_sub(a >> 31);
        a = (a << 1) ^ (POLY & carry);
        b >>= 1;
        i += 1;
    }
    res
}

/// Precomputed GF(2) run-CRC tables (4.4 KiB total, L1-resident):
/// - `lo`: `(x^(8*L) mod P, sum_{j=0..L-1} x^(8*j) mod P)` for `L = 0..256`
/// - `hi`: same for `L = 256 * k`, `k = 0..256`
/// - `pow2`: same for `L = 2^(16 + bit)`, `bit = 0..48`
struct RunCrcTables {
    lo_p: [u32; 256],
    lo_u: [u32; 256],
    hi_p: [u32; 256],
    hi_u: [u32; 256],
    pow2_p: [u32; 48],
    pow2_u: [u32; 48],
}

const fn run_crc_tables() -> RunCrcTables {
    const X8: u32 = 1 << 8;
    let mut lo_p = [0u32; 256];
    let mut lo_u = [0u32; 256];
    let mut p = 1u32;
    let mut u = 0u32;
    let mut i = 0;
    while i < 256 {
        lo_p[i] = p;
        lo_u[i] = u;
        u = gf2_mul_mod_p(u, X8) ^ 1;
        p = gf2_mul_mod_p(p, X8);
        i += 1;
    }
    let step_p = p;
    let step_u = u;

    let mut hi_p = [0u32; 256];
    let mut hi_u = [0u32; 256];
    p = 1;
    u = 0;
    i = 0;
    while i < 256 {
        hi_p[i] = p;
        hi_u[i] = u;
        u = gf2_mul_mod_p(u, step_p) ^ step_u;
        p = gf2_mul_mod_p(p, step_p);
        i += 1;
    }

    let mut pow2_p = [0u32; 48];
    let mut pow2_u = [0u32; 48];
    i = 0;
    while i < 48 {
        pow2_p[i] = p;
        pow2_u[i] = u;
        u = gf2_mul_mod_p(u, p ^ 1);
        p = gf2_mul_mod_p(p, p);
        i += 1;
    }

    RunCrcTables {
        lo_p,
        lo_u,
        hi_p,
        hi_u,
        pow2_p,
        pow2_u,
    }
}

static RUN_CRC: RunCrcTables = run_crc_tables();

#[inline]
fn apply_repeat_scalar(s: u32, t0: u32, p: u32, u: u32) -> u32 {
    gf2_mul_mod_p(s, p) ^ gf2_mul_mod_p(t0, u)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1")]
#[inline]
unsafe fn apply_repeat_clmul(s: u32, t0: u32, p: u32, u: u32) -> u32 {
    use std::arch::x86_64::*;
    let va = _mm_set_epi64x(t0 as i64, s as i64);
    let vb = _mm_set_epi64x(u as i64, p as i64);
    let p_lo = _mm_clmulepi64_si128(va, vb, 0x00);
    let p_hi = _mm_clmulepi64_si128(va, vb, 0x11);
    let prod = _mm_cvtsi128_si64(_mm_xor_si128(p_lo, p_hi)) as u64;
    let hi = (prod >> 32) as u32;
    (prod as u32)
        ^ TABLES[3][(hi >> 24) as usize]
        ^ TABLES[2][((hi >> 16) & 0xff) as usize]
        ^ TABLES[1][((hi >> 8) & 0xff) as usize]
        ^ TABLES[0][(hi & 0xff) as usize]
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1")]
unsafe fn update_repeat_clmul(mut s: u32, byte: u8, len: usize) -> u32 {
    let t0 = TABLES[0][byte as usize];
    let lo = len & 0xff;
    if lo != 0 {
        s = apply_repeat_clmul(s, t0, RUN_CRC.lo_p[lo], RUN_CRC.lo_u[lo]);
    }
    let hi = (len >> 8) & 0xff;
    if hi != 0 {
        s = apply_repeat_clmul(s, t0, RUN_CRC.hi_p[hi], RUN_CRC.hi_u[hi]);
    }
    let mut rem = (len as u64) >> 16;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        s = apply_repeat_clmul(s, t0, RUN_CRC.pow2_p[bit], RUN_CRC.pow2_u[bit]);
        rem &= rem - 1;
    }
    s
}

/// Advances the CRC-32/BZIP2 register `s` (without initial or final xor) by `len`
/// copies of `byte`, in O(1) for `len < 65536` and O(popcount(len >> 16)) above.
///
/// Algebraic identity in GF(2)[x] mod `(x^32 + POLY)`:
/// `s' = s * x^(8*len) + (byte * x^32) * sum_{j=0..len-1} x^(8*j)`.
#[inline]
pub(crate) fn update_repeat(mut s: u32, byte: u8, len: usize) -> u32 {
    let t0 = TABLES[0][byte as usize];
    let lo = len & 0xff;
    if lo != 0 {
        s = apply_repeat_scalar(s, t0, RUN_CRC.lo_p[lo], RUN_CRC.lo_u[lo]);
    }
    let hi = (len >> 8) & 0xff;
    if hi != 0 {
        s = apply_repeat_scalar(s, t0, RUN_CRC.hi_p[hi], RUN_CRC.hi_u[hi]);
    }
    let mut rem = (len as u64) >> 16;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        s = apply_repeat_scalar(s, t0, RUN_CRC.pow2_p[bit], RUN_CRC.pow2_u[bit]);
        rem &= rem - 1;
    }
    s
}

/// Like [`update_repeat`], dispatching to PCLMULQDQ on x86_64 when `k.clmul` is set.
#[inline]
pub(crate) fn update_repeat_with(s: u32, byte: u8, len: usize, k: Kernels) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if k.clmul {
            // SAFETY: `k.clmul` is set only when PCLMULQDQ and SSE4.1 were detected
            // (a `Kernels` invariant); `update_repeat_clmul` uses pure register intrinsics
            // and bounds-checked static table lookups.
            return unsafe { update_repeat_clmul(s, byte, len) };
        }
    }
    let _ = k;
    update_repeat(s, byte, len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernels_agree() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let data: Vec<u8> = (0..5000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        for k in [Kernels::scalar(), Kernels::detect()] {
            for n in (0..300).chain([511, 512, 513, 1023, 4096, 4999, 5000]) {
                let want = !update_bytewise(!0, &data[..n]);
                assert_eq!(crc32(&data[..n], k), want, "n {n} {k:?}");
            }
        }
        // the check value of CRC-32/BZIP2
        assert_eq!(crc32(b"123456789", Kernels::scalar()), 0xFC89_1918);
    }

    /// A CRC taken in pieces (`update_with` from the register the piece before left) is the
    /// whole's, at every split, by each kernel: pieces around 64 KiB multiples (the in-place
    /// RLE1's tiles, `rle::unrle_in_place`), and below the folding kernel's 128 bytes
    #[test]
    fn pieces_make_the_whole() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let data: Vec<u8> = (0..(3 << 16) + 300)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        let want = !update_bytewise(!0, &data);
        for k in [Kernels::scalar(), Kernels::detect()] {
            assert_eq!(crc32(&data, k), want, "{k:?}");
            for tile in [
                1usize,
                7,
                127,
                128,
                129,
                4096,
                (1 << 16) - 1,
                1 << 16,
                (1 << 16) + 1,
            ] {
                let mut s = !0u32;
                for c in data.chunks(tile) {
                    s = update_with(s, c, k);
                }
                assert_eq!(!s, want, "tile {tile} {k:?}");
            }
            for cut in [
                0,
                1,
                127,
                128,
                (1 << 16) - 1,
                1 << 16,
                (2 << 16) + 5,
                data.len(),
            ] {
                let s = update_with(update_with(!0, &data[..cut], k), &data[cut..], k);
                assert_eq!(!s, want, "cut {cut} {k:?}");
            }
        }
    }

    /// `update` (sliced by 16, its 8-byte tail and its bytes) against `update_bytewise`, from
    /// registers other than the initial one, at every length up to 300 (every remainder of
    /// 16 and 8 many times over), from every offset in a 16-byte window, and on bytes of all
    /// zeros and all ones
    #[test]
    fn sliced_by_16_against_bytewise() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let random: Vec<u8> = (0..400).map(|_| next() as u8).collect();
        let zeros = vec![0u8; 400];
        let ones = vec![0xffu8; 400];
        let states = [0u32, !0, 0x8000_0000, 1, next() as u32, next() as u32];
        for data in [&random, &zeros, &ones] {
            for &s in &states {
                for off in 0..16 {
                    for n in 0..=300 {
                        let d = &data[off..off + n];
                        assert_eq!(
                            update(s, d),
                            update_bytewise(s, d),
                            "s {s:#x} off {off} n {n}"
                        );
                    }
                }
            }
        }
    }

    /// The detected CRC kernel (PMULL on aarch64 with `+aes` under Miri, PCLMULQDQ on
    /// x86_64) against the table at every length across its 128-byte threshold, its 64-byte
    /// fold boundaries and every 16-byte alignment, sized for Miri (aarch64.yml's `miri` job)
    #[test]
    fn miri_detected_crc_lengths_and_alignments() {
        let data: Vec<u8> = (0..400u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let k = Kernels::detect();
        for off in 0..16 {
            for n in [
                0, 1, 63, 64, 127, 128, 129, 191, 192, 193, 255, 256, 257, 300, 384,
            ] {
                let d = &data[off..off + n];
                for s in [0u32, !0, 0x1234_5678] {
                    assert_eq!(
                        update_with(s, d, k),
                        update(s, d),
                        "s {s:#x} off {off} n {n}"
                    );
                }
            }
        }
    }

    #[test]
    fn detected_matches_scalar_lengths_seeds_and_alignments() {
        let mut x = 0xd1b5_4a32_d192_ed03u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let data: Vec<u8> = (0..65_552).map(|_| next() as u8).collect();
        let k = Kernels::detect();
        let seeds = [0u32, !0, 0x04C1_1DB7, 0x1234_5678, next() as u32];
        for &s in &seeds {
            for off in 0..16 {
                for n in (0..=512).chain([1024, 65_536]) {
                    if n <= 512 && off > 0 && s != !0 {
                        continue;
                    }
                    let d = &data[off..off + n];
                    assert_eq!(
                        update_with(s, d, k),
                        update(s, d),
                        "s {s:#x} off {off} n {n} {k:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn fused_clmul_detect_rle1_exhaustive() {
        let mut base = vec![0u8; 320];
        for (i, b) in base.iter_mut().enumerate() {
            *b = ((i * 73 + 19) % 251) as u8;
        }
        // Verify base has no 3+ equal bytes anywhere
        for i in 0..base.len() - 1 {
            if base[i] == base[i + 1] {
                base[i + 1] = base[i].wrapping_add(1);
            }
        }
        for k in [Kernels::scalar(), Kernels::detect()] {
            // Test lengths 0..=260 with no quartets, plus triples (3 equal bytes: must be Some(crc)!)
            for n in 0..=260 {
                let d = &base[..n];
                let want_crc = update_bytewise(!0, d);
                assert_eq!(
                    try_update_clean_rle1_with(!0, d, k),
                    Some(want_crc),
                    "clean n={n}"
                );
            }
            // Place a triple (3 equal bytes) at every position in a 200-byte buffer -> MUST return Some(crc)!
            for pos in 0..=197 {
                let mut buf = base[..200].to_vec();
                let v = 0xAA;
                if pos > 0 && buf[pos - 1] == v {
                    buf[pos - 1] = 0x55;
                }
                if pos + 3 < buf.len() && buf[pos + 3] == v {
                    buf[pos + 3] = 0x55;
                }
                buf[pos..pos + 3].fill(v);
                let want_crc = update_bytewise(0x1234_5678, &buf);
                assert_eq!(
                    try_update_clean_rle1_with(0x1234_5678, &buf, k),
                    Some(want_crc),
                    "triple pos={pos} k={k:?}"
                );
            }
            // Place a quartet (4 equal bytes) at EVERY single position across 16B, 64B, and tail boundaries!
            for n in [128, 129, 130, 131, 132, 191, 192, 193, 195, 255, 256, 260] {
                for pos in 0..=n - 4 {
                    let mut buf = base[..n].to_vec();
                    buf[pos..pos + 4].fill(0xCC);
                    assert_eq!(
                        try_update_clean_rle1_with(0xDEAD_BEEF, &buf, k),
                        None,
                        "quartet n={n} pos={pos} k={k:?}"
                    );
                }
            }
        }
    }

    #[cfg(feature = "atlas-settle-v6")]
    #[test]
    fn clean_rle1_v6_matches_bytewise_and_prefix() {
        let mut x = 0x5A3C_9E37_79B9_7F4Au64;
        let mut base: Vec<u8> = (0..520)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        for i in 0..base.len() - 1 {
            if base[i] == base[i + 1] {
                base[i + 1] = base[i].wrapping_add(1);
            }
        }
        for k in [Kernels::scalar(), Kernels::detect()] {
            for n in 0..=512 {
                let d = &base[..n];
                let want = update_bytewise(!0, d);
                assert_eq!(
                    try_update_clean_rle1_v6_with(!0, d, k),
                    CleanRle1Result::Clean(want),
                    "clean v6 n={n} k={k:?}"
                );
            }
            for n in [128, 129, 130, 191, 192, 193, 255, 256, 257, 320, 512] {
                for pos in 0..=n - 4 {
                    let mut buf = base[..n].to_vec();
                    buf[pos..pos + 4].fill(0xCC);
                    let init = 0xDEAD_BEEFu32;
                    match try_update_clean_rle1_v6_with(init, &buf, k) {
                        CleanRle1Result::Clean(_) => {
                            panic!("missed quartet n={n} pos={pos} k={k:?}")
                        }
                        CleanRle1Result::Quartet {
                            prefix_len,
                            prefix_crc,
                        } => {
                            assert_eq!(
                                prefix_len % 64,
                                0,
                                "unaligned prefix_len={prefix_len} n={n} pos={pos}"
                            );
                            let want_prefix = update_bytewise(init, &buf[..prefix_len]);
                            assert_eq!(
                                prefix_crc, want_prefix,
                                "prefix crc mismatch n={n} pos={pos} prefix_len={prefix_len} k={k:?}"
                            );
                            // If a quartet exists, prefix_len must never pass pos + 2
                            assert!(
                                prefix_len <= pos + 2,
                                "prefix overran quartet n={n} pos={pos} prefix_len={prefix_len}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn update_repeat_matches_bytewise() {
        let states = [0u32, !0u32, 0x1234_5678, 0xdead_beef, 0x8000_0001];
        let kernels = [Kernels::scalar(), Kernels::detect()];
        // Exhaustive check across all 256 byte values and lengths 0..=300 for initial state !0.
        for b in 0..=255u8 {
            let mut want = !0u32;
            for len in 0..=300usize {
                for &k in &kernels {
                    assert_eq!(
                        update_repeat_with(!0u32, b, len, k),
                        want,
                        "b={b} len={len} k={k:?}"
                    );
                }
                want = (want << 8) ^ TABLES[0][((want >> 24) as u8 ^ b) as usize];
            }
        }
        // Multiple initial states across radix-256, pow2, and coalesced run boundaries.
        let lens = [
            0usize, 1, 2, 3, 4, 5, 255, 256, 257, 258, 259, 260, 511, 512, 518, 1_000, 4_096,
            65_535, 65_536, 65_537, 100_000, 1_000_000,
        ];
        for &s in &states {
            for &b in &[0u8, 1, b'a', b'x', b'z', 0x7f, 0xff] {
                let mut want = s;
                let mut cur = 0usize;
                for &len in &lens {
                    let step = len - cur;
                    if step >= 1024 {
                        let chunk = vec![b; step];
                        want = update_with(want, &chunk, Kernels::detect());
                    } else {
                        for _ in 0..step {
                            want = (want << 8) ^ TABLES[0][((want >> 24) as u8 ^ b) as usize];
                        }
                    }
                    cur = len;
                    for &k in &kernels {
                        assert_eq!(
                            update_repeat_with(s, b, len, k),
                            want,
                            "s={s:#x} b={b} len={len} k={k:?}"
                        );
                    }
                    assert_eq!(
                        update_repeat(s, b, len),
                        want,
                        "scalar s={s:#x} b={b} len={len}"
                    );
                }
            }
        }
    }
}
