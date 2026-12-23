//! Variant kernels. Each keeps the verbatim algorithm (4 x 128-bit lanes folded 512 bits at a
//! time, the same RLE1 quartet test and early break) and changes only what the audit named.
//!
//! - `shuf256`: the byte reversal done by one 256-bit `vpshufb` per 32 bytes (per-128-bit-lane
//!   reverse) before the lane split, instead of one 128-bit `pshufb` per lane after it:
//!   port-5 shuffles per 64 B fall 4 -> 2 (clmul 8 and `vextracti128` 2 unchanged).
//! - `finish`: the lane reduction by carry-less multiplication instead of the table: the four
//!   lanes folded into one (x^384, x^256, x^128 in parallel), whole 16-byte remainder pieces
//!   folded in, then one 16-byte table step and the < 16-byte tail by table (A: a 64-byte
//!   table pass from state 0, then up to 64 remainder bytes by table).
//! - `prefix`: on a quartet hit at 64-byte block b >= 1, the lanes already hold the CRC of
//!   bytes [0, 64 b), which the RLE1 expansion never moves (the first run starts at >= 64 b - 2
//!   and its first 4 bytes keep their values); hand it back so the fallback CRCs only the rest.
//! - `ymm`: VPCLMULQDQ (256-bit carry-less multiply, run-time detected) on two ymm
//!   accumulators: per 64 B, 4 clmul + 2 shuffles + 0 extracts on port 5 (A: 8 + 4 + 2).
#![allow(clippy::all)]

use crate::verbatim::{has_rle1_quartet, update, xpow_mod};
use std::arch::x86_64::*;

const K_HI: u64 = xpow_mod(512 + 64);
const K_LO: u64 = xpow_mod(512);

#[inline(always)]
unsafe fn fold_k(x: __m128i, k: __m128i) -> __m128i {
    _mm_xor_si128(
        _mm_clmulepi64_si128(x, k, 0x11),
        _mm_clmulepi64_si128(x, k, 0x00),
    )
}

/// The CRC register of the bytes the four (byte-reversed) lanes stand for, followed by `rem`
/// (any length): lanes folded by clmul, whole 16-byte pieces of `rem` folded in, one 16-byte
/// table step, then the rest of `rem` by table.
#[inline(always)]
pub unsafe fn finish(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i, rem: &[u8]) -> u32 {
    const K384H: u64 = xpow_mod(384 + 64);
    const K384L: u64 = xpow_mod(384);
    const K256H: u64 = xpow_mod(256 + 64);
    const K256L: u64 = xpow_mod(256);
    const K128H: u64 = xpow_mod(128 + 64);
    const K128L: u64 = xpow_mod(128);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let k384 = _mm_set_epi64x(K384H as i64, K384L as i64);
    let k256 = _mm_set_epi64x(K256H as i64, K256L as i64);
    let k128 = _mm_set_epi64x(K128H as i64, K128L as i64);
    let a = _mm_xor_si128(fold_k(x0, k384), fold_k(x1, k256));
    let b = _mm_xor_si128(fold_k(x2, k128), x3);
    let mut acc = _mm_xor_si128(a, b);
    let mut r = rem;
    while r.len() >= 16 {
        let y = _mm_shuffle_epi8(_mm_loadu_si128(r.as_ptr() as *const __m128i), rev);
        acc = _mm_xor_si128(fold_k(acc, k128), y);
        r = &r[16..];
    }
    let mut t = [0u8; 16];
    _mm_storeu_si128(t.as_mut_ptr() as *mut __m128i, _mm_shuffle_epi8(acc, rev));
    update(update(0, &t), r)
}

#[inline(always)]
unsafe fn table_finish(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i, rem: &[u8]) -> u32 {
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    let s = update(0, &tail);
    update(s, rem)
}

/// The fused kernel, parameterised: `SHUF256` (256-bit reversal), `FIN` (clmul finish),
/// `PREFIX` (hand back the prefix register on a hit). `Err(None)`: hit, nothing reusable.
#[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn fused<const SHUF256: bool, const FIN: bool, const PREFIX: bool>(
    state: u32,
    data: &[u8],
) -> Result<u32, Option<(u32, usize)>> {
    debug_assert!(data.len() >= 129);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let rev2 = _mm256_broadcastsi128_si256(rev);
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
        return Err(None);
    }
    let mut prev_top2 = m_init >> 62;

    let split = |y0: __m256i, y1: __m256i| -> [__m128i; 4] {
        if SHUF256 {
            let r0 = _mm256_shuffle_epi8(y0, rev2);
            let r1 = _mm256_shuffle_epi8(y1, rev2);
            [
                _mm256_castsi256_si128(r0),
                _mm256_extracti128_si256(r0, 1),
                _mm256_castsi256_si128(r1),
                _mm256_extracti128_si256(r1, 1),
            ]
        } else {
            [
                _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev),
                _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev),
                _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev),
                _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev),
            ]
        }
    };
    let [a0, mut x1, mut x2, mut x3] = split(y0, y1);
    let mut x0 = _mm_xor_si128(a0, _mm_set_epi32(state as i32, 0, 0, 0));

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
            if PREFIX {
                return Err(Some((prefix_out(x0, x1, x2, x3), b * 64)));
            }
            return Err(None);
        }
        prev_top2 = m >> 62;

        let [z0, z1, z2, z3] = split(y0, y1);
        x0 = fold(x0, z0);
        x1 = fold(x1, z1);
        x2 = fold(x2, z2);
        x3 = fold(x3, z3);
    }

    let done = blocks * 64;
    if has_rle1_quartet(&data[done - 2..]) {
        if PREFIX {
            return Err(Some((prefix_out(x0, x1, x2, x3), done)));
        }
        return Err(None);
    }
    if FIN {
        Ok(finish(x0, x1, x2, x3, &data[done..]))
    } else {
        Ok(table_finish(x0, x1, x2, x3, &data[done..]))
    }
}

#[cold]
#[inline(never)]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn prefix_out(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i) -> u32 {
    finish(x0, x1, x2, x3, &[])
}

/// `clmul_update` with the clmul finish (`FIN`) or the verbatim table one
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn clmul_update<const FIN: bool>(state: u32, data: &[u8]) -> u32 {
    debug_assert!(data.len() >= 128);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
    let blocks = data.len() / 64;
    let mut x0 = ld(p);
    let mut x1 = ld(p.add(16));
    let mut x2 = ld(p.add(32));
    let mut x3 = ld(p.add(48));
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
    if FIN {
        finish(x0, x1, x2, x3, &data[blocks * 64..])
    } else {
        table_finish(x0, x1, x2, x3, &data[blocks * 64..])
    }
}

/// VPCLMULQDQ: lanes (x0|x1) and (x2|x3) as two ymm accumulators
#[target_feature(enable = "avx2,vpclmulqdq,pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn fused_ymm<const PREFIX: bool>(
    state: u32,
    data: &[u8],
) -> Result<u32, Option<(u32, usize)>> {
    debug_assert!(data.len() >= 129);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let rev2 = _mm256_broadcastsi128_si256(rev);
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
        return Err(None);
    }
    let mut prev_top2 = m_init >> 62;
    let mut a = _mm256_xor_si256(
        _mm256_shuffle_epi8(y0, rev2),
        _mm256_set_epi32(0, 0, 0, 0, state as i32, 0, 0, 0),
    );
    let mut c = _mm256_shuffle_epi8(y1, rev2);
    let k = _mm256_set_epi64x(K_HI as i64, K_LO as i64, K_HI as i64, K_LO as i64);
    let fold = |x: __m256i, y: __m256i| {
        let h = _mm256_clmulepi64_epi128(x, k, 0x11);
        let l = _mm256_clmulepi64_epi128(x, k, 0x00);
        _mm256_xor_si256(_mm256_xor_si256(h, l), y)
    };
    let lanes = |a: __m256i, c: __m256i| {
        (
            _mm256_castsi256_si128(a),
            _mm256_extracti128_si256(a, 1),
            _mm256_castsi256_si128(c),
            _mm256_extracti128_si256(c, 1),
        )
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
            if PREFIX {
                let (x0, x1, x2, x3) = lanes(a, c);
                return Err(Some((prefix_out(x0, x1, x2, x3), b * 64)));
            }
            return Err(None);
        }
        prev_top2 = m >> 62;
        a = fold(a, _mm256_shuffle_epi8(y0, rev2));
        c = fold(c, _mm256_shuffle_epi8(y1, rev2));
    }
    let done = blocks * 64;
    let (x0, x1, x2, x3) = lanes(a, c);
    if has_rle1_quartet(&data[done - 2..]) {
        if PREFIX {
            return Err(Some((prefix_out(x0, x1, x2, x3), done)));
        }
        return Err(None);
    }
    Ok(finish(x0, x1, x2, x3, &data[done..]))
}

#[target_feature(enable = "avx2,vpclmulqdq,pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn ymm_update(state: u32, data: &[u8]) -> u32 {
    debug_assert!(data.len() >= 128);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let rev2 = _mm256_broadcastsi128_si256(rev);
    let p = data.as_ptr();
    let blocks = data.len() / 64;
    let ld = |q: *const u8| _mm256_shuffle_epi8(_mm256_loadu_si256(q as *const __m256i), rev2);
    let mut a = _mm256_xor_si256(ld(p), _mm256_set_epi32(0, 0, 0, 0, state as i32, 0, 0, 0));
    let mut c = ld(p.add(32));
    let k = _mm256_set_epi64x(K_HI as i64, K_LO as i64, K_HI as i64, K_LO as i64);
    let fold = |x: __m256i, y: __m256i| {
        let h = _mm256_clmulepi64_epi128(x, k, 0x11);
        let l = _mm256_clmulepi64_epi128(x, k, 0x00);
        _mm256_xor_si256(_mm256_xor_si256(h, l), y)
    };
    for b in 1..blocks {
        let q = p.add(b * 64);
        a = fold(a, ld(q));
        c = fold(c, ld(q.add(32)));
    }
    finish(
        _mm256_castsi256_si128(a),
        _mm256_extracti128_si256(a, 1),
        _mm256_castsi256_si128(c),
        _mm256_extracti128_si256(c, 1),
        &data[blocks * 64..],
    )
}
