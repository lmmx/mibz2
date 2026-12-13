//! Exact collective CRC-32/BZIP2 verification kernels:
//! - B0: whole-block shipped `mibz2::crc::crc32`
//! - B1: per-piece shipped `mibz2::crc::update_with` (#3103 baseline)
//! - B2: serial per-piece `clmul + Barrett` combine (dead-end #120 baseline)
//! - M1 (`closed-96bit-striped-horner-monoid`):
//!   * Degree-<96 closed Barrett-free monoid action + 8-way striped parallel Horner
//!   * 4 KiB L1-hot step-power table (`STEP_LO[0..256]` + `STEP_HI[0..256]`)
//!   * Zero memory table lookups for data bytes, zero per-piece Barrett reductions,
//!     zero suffix-distance scatter array, zero bucket RMW traffic
//!   * Includes both M1a (2-stage physical sequential -> logical 8-way striped Horner,
//!     with 1-pshufb branchless partial loads and 4-piece interleaved short-piece folding)
//!     and M1b (1-stage fused natural-order 8-way striped Horner)
//! - M2 (`avx2-32way-vpshufb-register-crc`):
//!   * Pure-AVX2 32-way byte-transposed register-resident `vpshufb` CRC evaluator
//!   * 8 YMM nibble LUTs pinned in registers: zero memory tables, zero PCLMULQDQ for
//!     short fragments, exact down to 1-byte pieces
//!   * Fully charged O(K) length counting sort + in-register transpose + M1 composition
//! - M3 (`register-spliced-zero-copy-4lane-crc`):
//!   * Zero-copy continuous 4-lane 64B PCLMULQDQ folding across misaligned cuts
//!   * Pure XMM-register 16-byte carry splice (zero stack store-forwarding stall,
//!     zero staging buffer, zero per-piece shifts, zero table lookups, 1 Barrett/block)
//!   * M3-Fused: fuses exact #3102 `Fold` (`u64`) directly into the 16-byte splice
//! - M4 (`weighted-vertex-run-poly-crc`):
//!   * Exact algebraic run-polynomial `ch * RUN_POLY[cnt] mod P` injection for
//!     Persistent III's untrimmed weighted-vertex raw pieces (zero expansion buffer)

use mibz2::crc::{self, POLY};

/// x^n mod P(x) for P(x) = x^32 + POLY (non-reflected MSB-first).
pub const fn xpow_mod(n: u32) -> u32 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1u64 << 32) != 0 {
            r ^= (1u64 << 32) | POLY as u64;
        }
        i += 1;
    }
    r as u32
}

/// GF(2) carry-less multiplication of two 32-bit polynomials, reduced mod P(x).
pub const fn gf_mul_mod_const(a: u32, b: u32) -> u32 {
    let mut prod: u64 = 0;
    let mut i = 0;
    while i < 32 {
        if (b >> i) & 1 != 0 {
            prod ^= (a as u64) << i;
        }
        i += 1;
    }
    let p_full: u64 = (1u64 << 32) | POLY as u64;
    let mut bit = 63;
    while bit >= 32 {
        if (prod >> bit) & 1 != 0 {
            prod ^= p_full << (bit - 32);
        }
        bit -= 1;
    }
    prod as u32
}

/// x^n mod P(x) for arbitrary runtime n (binary exponentiation, used only at block ends).
#[inline]
pub fn xpow_mod_runtime(mut n: u64) -> u32 {
    let mut res: u32 = 1;
    let mut base: u32 = 2; // x
    while n > 0 {
        if n & 1 != 0 {
            res = gf_mul_mod_const(res, base);
        }
        base = gf_mul_mod_const(base, base);
        n >>= 1;
    }
    res
}

/// Barrett constant mu = floor(x^64 / P(x)) as a 64-bit integer (degree 32, bit 32 = 1).
const fn barrett_mu() -> u64 {
    let p_full: u64 = (1u64 << 32) | POLY as u64;
    let mut q: u64 = 1u64 << 32;
    let mut rem: u64 = (POLY as u64) << 32;
    let mut bit = 63;
    while bit >= 32 {
        if (rem >> bit) & 1 != 0 {
            let shift = bit - 32;
            q |= 1u64 << shift;
            rem ^= p_full << shift;
        }
        bit -= 1;
    }
    q
}

pub const P_FULL: u64 = (1u64 << 32) | POLY as u64;
pub const BARRETT_MU: u64 = barrett_mu();

/// Packed shift-power entry: low u32 = x^(8*k) mod P, high u32 = x^(8*k + 64) mod P.
const fn build_step_lo() -> [u64; 256] {
    let mut tbl = [0u64; 256];
    let x8 = xpow_mod(8);
    let x64 = xpow_mod(64);
    let mut cur = 1u32;
    let mut i = 0;
    while i < 256 {
        let hi = gf_mul_mod_const(cur, x64);
        tbl[i] = (cur as u64) | ((hi as u64) << 32);
        cur = gf_mul_mod_const(cur, x8);
        i += 1;
    }
    tbl
}

/// Stride-256 shift-power table (2 KiB). Together with STEP_LO (2 KiB), 4 KiB total in L1d.
const fn build_step_hi() -> [u64; 256] {
    let mut tbl = [0u64; 256];
    let x2048 = xpow_mod(8 * 256);
    let x64 = xpow_mod(64);
    let mut cur = 1u32;
    let mut i = 0;
    while i < 256 {
        let hi = gf_mul_mod_const(cur, x64);
        tbl[i] = (cur as u64) | ((hi as u64) << 32);
        cur = gf_mul_mod_const(cur, x2048);
        i += 1;
    }
    tbl
}

/// Stride-65536 shift-power table (256 B) for pieces >= 65,536 B.
const fn build_step_super() -> [u64; 32] {
    let mut tbl = [0u64; 32];
    let x_step = {
        let mut cur = 1u32;
        let x2048 = xpow_mod(8 * 256);
        let mut i = 0;
        while i < 256 {
            cur = gf_mul_mod_const(cur, x2048);
            i += 1;
        }
        cur
    };
    let x64 = xpow_mod(64);
    let mut cur = 1u32;
    let mut i = 0;
    while i < 32 {
        let hi = gf_mul_mod_const(cur, x64);
        tbl[i] = (cur as u64) | ((hi as u64) << 32);
        cur = gf_mul_mod_const(cur, x_step);
        i += 1;
    }
    tbl
}

/// Static 1 KiB run-polynomial table for Persistent III weighted-vertex count edits:
/// RUN_POLY[c] = sum_{j=0}^{c-1} x^{8j} mod P(x).
const fn build_run_poly() -> [u32; 256] {
    let mut tbl = [0u32; 256];
    let x8 = xpow_mod(8);
    let mut acc = 0u32;
    let mut c = 0;
    while c < 256 {
        tbl[c] = acc;
        acc = gf_mul_mod_const(acc, x8) ^ 1;
        c += 1;
    }
    tbl
}

/// Static 256 B nibble LUTs for pure-AVX2 32-way `vpshufb` CRC-32/BZIP2.
const fn build_vpshufb_luts() -> ([[u8; 16]; 4], [[u8; 16]; 4]) {
    let mut t0 = [0u32; 256];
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
        t0[i] = c;
        i += 1;
    }
    let mut lo = [[0u8; 16]; 4];
    let mut hi = [[0u8; 16]; 4];
    let mut v = 0;
    while v < 16 {
        let val_lo = t0[v];
        let val_hi = t0[v << 4];
        let mut k = 0;
        while k < 4 {
            lo[k][v] = ((val_lo >> (8 * k)) & 0xff) as u8;
            hi[k][v] = ((val_hi >> (8 * k)) & 0xff) as u8;
            k += 1;
        }
        v += 1;
    }
    (lo, hi)
}

/// PSHUFB masks for right-aligned MSB-first reversal of `n` bytes (0..=16) loaded at byte 0:
/// output byte `j < n` picks input byte `n - 1 - j`; output byte `j >= n` is zeroed (`0x80`).
const fn build_rev_right_align() -> [[u8; 16]; 17] {
    let mut tbl = [[0x80u8; 16]; 17];
    let mut n = 0;
    while n <= 16 {
        let mut j = 0;
        while j < n {
            tbl[n][j] = (n - 1 - j) as u8;
            j += 1;
        }
        n += 1;
    }
    tbl
}

/// PSHUFB masks for left-shifting a raw 16-byte register by `s` bytes (0..=16):
/// output byte `j >= s` picks input byte `j - s`; output byte `j < s` is zeroed (`0x80`).
const fn build_shl_bytes() -> [[u8; 16]; 17] {
    let mut tbl = [[0x80u8; 16]; 17];
    let mut s = 0;
    while s <= 16 {
        let mut j = s;
        while j < 16 {
            tbl[s][j] = (j - s) as u8;
            j += 1;
        }
        s += 1;
    }
    tbl
}

/// PSHUFB masks for keeping only the first `n` raw bytes (0..=16) and zeroing bytes `n..16`.
const fn build_keep_prefix() -> [[u8; 16]; 17] {
    let mut tbl = [[0x80u8; 16]; 17];
    let mut n = 0;
    while n <= 16 {
        let mut j = 0;
        while j < n {
            tbl[n][j] = j as u8;
            j += 1;
        }
        n += 1;
    }
    tbl
}

pub static STEP_LO: [u64; 256] = build_step_lo();
pub static STEP_HI: [u64; 256] = build_step_hi();
pub static STEP_SUPER: [u64; 32] = build_step_super();
pub static RUN_POLY: [u32; 256] = build_run_poly();
static VPSHUFB_LUTS: ([[u8; 16]; 4], [[u8; 16]; 4]) = build_vpshufb_luts();
#[repr(align(16))]
struct Align16<T>(T);
static REV_RIGHT_ALIGN: Align16<[[u8; 16]; 17]> = Align16(build_rev_right_align());
static SHL_BYTES: Align16<[[u8; 16]; 17]> = Align16(build_shl_bytes());
static KEEP_PREFIX: Align16<[[u8; 16]; 17]> = Align16(build_keep_prefix());

/// 16-byte aligned piece digest for M1 (`closed-96bit-striped-horner-monoid`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, Debug)]
pub struct PieceDigest96 {
    pub lo: u64,
    pub hi: u32,
    pub len: u32,
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;

    const K_128_HI: u64 = xpow_mod(128 + 64) as u64;
    const K_128_LO: u64 = xpow_mod(128) as u64;
    const K_256_HI: u64 = xpow_mod(256 + 64) as u64;
    const K_256_LO: u64 = xpow_mod(256) as u64;
    const K_384_HI: u64 = xpow_mod(384 + 64) as u64;
    const K_384_LO: u64 = xpow_mod(384) as u64;
    const K_512_HI: u64 = xpow_mod(512 + 64) as u64;
    const K_512_LO: u64 = xpow_mod(512) as u64;
    const K_96: u64 = xpow_mod(96) as u64;
    const K_64: u64 = xpow_mod(64) as u64;

    #[inline]
    unsafe fn rev_mask() -> __m128i {
        _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    unsafe fn fold128(x: __m128i, k: __m128i, y: __m128i) -> __m128i {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    }

    /// Shift a degree-<96 (or degree-<128) polynomial `h` by `x^(8*len) mod P`, returning a
    /// degree-<96 polynomial (closed under deg < 96!).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn shift_96_by_bytes(mut h: __m128i, mut len: usize) -> __m128i {
        if len == 0 {
            return h;
        }
        let lo = len & 0xff;
        if lo != 0 {
            let packed = *STEP_LO.get_unchecked(lo);
            let k = _mm_cvtepu32_epi64(_mm_cvtsi64_si128(packed as i64));
            h = _mm_xor_si128(
                _mm_clmulepi64_si128(h, k, 0x11),
                _mm_clmulepi64_si128(h, k, 0x00),
            );
        }
        len >>= 8;
        if len != 0 {
            let hi = len & 0xff;
            if hi != 0 {
                let packed = *STEP_HI.get_unchecked(hi);
                let k = _mm_cvtepu32_epi64(_mm_cvtsi64_si128(packed as i64));
                h = _mm_xor_si128(
                    _mm_clmulepi64_si128(h, k, 0x11),
                    _mm_clmulepi64_si128(h, k, 0x00),
                );
            }
            len >>= 8;
            while len != 0 {
                let step = len.min(31);
                let packed = *STEP_SUPER.get_unchecked(step);
                let k = _mm_cvtepu32_epi64(_mm_cvtsi64_si128(packed as i64));
                h = _mm_xor_si128(
                    _mm_clmulepi64_si128(h, k, 0x11),
                    _mm_clmulepi64_si128(h, k, 0x00),
                );
                len -= step;
            }
        }
        h
    }

    /// Reduce a degree-<128 polynomial X(x) to `(X(x) * x^32) mod P(x)` using 4 PCLMULQDQ.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn reduce_128_with_x32(x: __m128i) -> u32 {
        let y_hi = _mm_clmulepi64_si128(x, _mm_set_epi64x(K_96 as i64, 0), 0x11);
        let y_lo = _mm_slli_si128(_mm_and_si128(x, _mm_set_epi64x(0, -1i64)), 4);
        let y = _mm_xor_si128(y_hi, y_lo);
        reduce_96_no_x32(y)
    }

    /// Reduce a degree-<96 polynomial Y(x) directly to `Y(x) mod P(x)` (no extra x^32 factor).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn reduce_96_no_x32(y: __m128i) -> u32 {
        let k64 = _mm_set_epi64x(K_64 as i64, 0);
        let z_top = _mm_clmulepi64_si128(y, k64, 0x11);
        let z = _mm_xor_si128(z_top, y);
        let z_u64 = _mm_cvtsi128_si64(z) as u64;
        let z_hi32 = _mm_cvtsi64_si128((z_u64 >> 32) as i64);
        let q_prod = _mm_clmulepi64_si128(z_hi32, _mm_cvtsi64_si128(BARRETT_MU as i64), 0x00);
        let q = _mm_srli_epi64(q_prod, 32);
        let qp = _mm_clmulepi64_si128(q, _mm_cvtsi64_si128(P_FULL as i64), 0x00);
        (z_u64 ^ (_mm_cvtsi128_si64(qp) as u64)) as u32
    }

    /// Fold a 128-bit polynomial X(x) down to degree < 96: `X_hi * (x^64 mod P) ^ X_lo`.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    unsafe fn fold_128_to_96(x: __m128i) -> __m128i {
        let k64 = _mm_set_epi64x(K_64 as i64, 0);
        let hi = _mm_clmulepi64_si128(x, k64, 0x11);
        let lo = _mm_and_si128(x, _mm_set_epi64x(0, -1i64));
        _mm_xor_si128(hi, lo)
    }

    /// Load `n` bytes (0 <= n <= 16) from `buf[off..off+n]` right-aligned in MSB-first reversed
    /// polynomial order. Uses a single 16B load + `pshufb` whenever `off + 16 <= buf.len()`
    /// (zero stack copy, zero OOB reads!), falling back to stack copy only in the final 15 B of `buf`.
    #[inline]
    #[target_feature(enable = "sse4.1,ssse3,sse2")]
    unsafe fn load_partial_right_aligned_in_buf(buf: &[u8], off: usize, n: usize) -> __m128i {
        debug_assert!(n <= 16 && off + n <= buf.len());
        if off + 16 <= buf.len() {
            // SAFETY: off + 16 <= buf.len() verified above
            let v = _mm_loadu_si128(buf.as_ptr().add(off) as *const __m128i);
            let mask = _mm_load_si128(REV_RIGHT_ALIGN.0.get_unchecked(n).as_ptr() as *const __m128i);
            return _mm_shuffle_epi8(v, mask);
        }
        let mut tmp = [0u8; 16];
        std::ptr::copy_nonoverlapping(buf.as_ptr().add(off), tmp.as_mut_ptr().add(16 - n), n);
        let v = _mm_loadu_si128(tmp.as_ptr() as *const __m128i);
        _mm_shuffle_epi8(v, rev_mask())
    }

    /// Safe fallback for standalone slice without enclosing buffer slack.
    #[inline]
    #[target_feature(enable = "sse4.1,ssse3,sse2")]
    unsafe fn load_partial_right_aligned(data: &[u8]) -> __m128i {
        load_partial_right_aligned_in_buf(data, 0, data.len())
    }

    /// Fold `buf[start..end]` into an unreduced degree-<96 polynomial A(x) ≡ M(x) (mod P)
    /// (NO x^32 factor yet, ZERO table lookups, ZERO Barrett reductions!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fold_piece_in_buf_96(buf: &[u8], start: usize, end: usize) -> __m128i {
        let n = end - start;
        if n == 0 {
            return _mm_setzero_si128();
        }
        if n <= 12 {
            return load_partial_right_aligned_in_buf(buf, start, n);
        }
        if n <= 16 {
            let v = load_partial_right_aligned_in_buf(buf, start, n);
            return fold_128_to_96(v);
        }
        let rev = rev_mask();
        let k128 = _mm_set_epi64x(K_128_HI as i64, K_128_LO as i64);
        let p = buf.as_ptr().add(start);
        if n < 64 {
            let r = ((n - 1) & 15) + 1;
            let mut acc = load_partial_right_aligned_in_buf(buf, start, r);
            let mut off = r;
            while off < n {
                // SAFETY: start + off + 16 <= end <= buf.len()
                let v = _mm_shuffle_epi8(_mm_loadu_si128(p.add(off) as *const __m128i), rev);
                acc = fold128(acc, k128, v);
                off += 16;
            }
            return fold_128_to_96(acc);
        }
        // n >= 64: 4-lane 64B PCLMULQDQ loop
        let blocks = n / 64;
        let mut x0 = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev);
        let mut x1 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(16) as *const __m128i), rev);
        let mut x2 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(32) as *const __m128i), rev);
        let mut x3 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(48) as *const __m128i), rev);
        let k512 = _mm_set_epi64x(K_512_HI as i64, K_512_LO as i64);
        for b in 1..blocks {
            let q = p.add(b * 64);
            x0 = fold128(x0, k512, _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev));
            x1 = fold128(x1, k512, _mm_shuffle_epi8(_mm_loadu_si128(q.add(16) as *const __m128i), rev));
            x2 = fold128(x2, k512, _mm_shuffle_epi8(_mm_loadu_si128(q.add(32) as *const __m128i), rev));
            x3 = fold128(x3, k512, _mm_shuffle_epi8(_mm_loadu_si128(q.add(48) as *const __m128i), rev));
        }
        let k384 = _mm_set_epi64x(K_384_HI as i64, K_384_LO as i64);
        let k256 = _mm_set_epi64x(K_256_HI as i64, K_256_LO as i64);
        let mut acc = fold128(x0, k384, x3);
        acc = fold128(x1, k256, acc);
        acc = fold128(x2, k128, acc);
        let mut off = blocks * 64;
        while off + 16 <= n {
            let v = _mm_shuffle_epi8(_mm_loadu_si128(p.add(off) as *const __m128i), rev);
            acc = fold128(acc, k128, v);
            off += 16;
        }
        let rem = n - off;
        if rem > 0 {
            let tail = load_partial_right_aligned_in_buf(buf, start + off, rem);
            let acc96 = fold_128_to_96(acc);
            let shifted = shift_96_by_bytes(acc96, rem);
            let combined = _mm_xor_si128(shifted, tail);
            return if rem <= 12 {
                combined
            } else {
                fold_128_to_96(combined)
            };
        }
        fold_128_to_96(acc)
    }

    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fold_piece_unreduced_96(data: &[u8]) -> __m128i {
        fold_piece_in_buf_96(data, 0, data.len())
    }

    /// Multiply two 32-bit polynomials modulo P(x) using PCLMULQDQ + Barrett.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn gf_mul_mod_clmul(a: u32, b: u32) -> u32 {
        let p = _mm_clmulepi64_si128(
            _mm_cvtsi64_si128(a as i64),
            _mm_cvtsi64_si128(b as i64),
            0x00,
        );
        let z_u64 = _mm_cvtsi128_si64(p) as u64;
        let z_hi32 = _mm_cvtsi64_si128((z_u64 >> 32) as i64);
        let q_prod = _mm_clmulepi64_si128(z_hi32, _mm_cvtsi64_si128(BARRETT_MU as i64), 0x00);
        let q = _mm_srli_epi64(q_prod, 32);
        let qp = _mm_clmulepi64_si128(q, _mm_cvtsi64_si128(P_FULL as i64), 0x00);
        (z_u64 ^ (_mm_cvtsi128_si64(qp) as u64)) as u32
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn finalize_from_zero_crc(crc0: u32, total_len: usize) -> u32 {
        let shift_init = gf_mul_mod_clmul(!0u32, xpow_mod_runtime((total_len as u64) * 8));
        !(crc0 ^ shift_init)
    }

    /// M1 Stage 1: Sequential physical-order extraction of unreduced 96-bit piece digests,
    /// using branchless 1-pshufb partial loads and 4-piece interleaved folding on consecutive
    /// short pieces (`17..64 B`) to hide PCLMULQDQ latency!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn m1_extract_physical_digests(
        buf: &[u8],
        offsets: &[usize],
        out: &mut Vec<PieceDigest96>,
    ) {
        let count = offsets.len() - 1;
        out.clear();
        out.reserve(count);
        let rev = rev_mask();
        let k128 = _mm_set_epi64x(K_128_HI as i64, K_128_LO as i64);
        let mut i = 0usize;
        while i + 4 <= count {
            let a0 = *offsets.get_unchecked(i);
            let a1 = *offsets.get_unchecked(i + 1);
            let a2 = *offsets.get_unchecked(i + 2);
            let a3 = *offsets.get_unchecked(i + 3);
            let a4 = *offsets.get_unchecked(i + 4);
            let l0 = a1 - a0;
            let l1 = a2 - a1;
            let l2 = a3 - a2;
            let l3 = a4 - a3;
            // Fast 4-piece interleaved path when all 4 pieces are short (1..63 B):
            // 4 independent PCLMULQDQ streams completely hide 6-cycle latency!
            if l0 > 0 && l0 < 64 && l1 > 0 && l1 < 64 && l2 > 0 && l2 < 64 && l3 > 0 && l3 < 64 {
                let r0 = ((l0 - 1) & 15) + 1;
                let r1 = ((l1 - 1) & 15) + 1;
                let r2 = ((l2 - 1) & 15) + 1;
                let r3 = ((l3 - 1) & 15) + 1;
                let mut v0 = load_partial_right_aligned_in_buf(buf, a0, r0);
                let mut v1 = load_partial_right_aligned_in_buf(buf, a1, r1);
                let mut v2 = load_partial_right_aligned_in_buf(buf, a2, r2);
                let mut v3 = load_partial_right_aligned_in_buf(buf, a3, r3);
                let mut o0 = a0 + r0;
                let mut o1 = a1 + r1;
                let mut o2 = a2 + r2;
                let mut o3 = a3 + r3;
                let bp = buf.as_ptr();
                // At most 3 rounds of 16B folds for l < 64
                for _ in 0..3 {
                    let any = (o0 < a1) | (o1 < a2) | (o2 < a3) | (o3 < a4);
                    if !any {
                        break;
                    }
                    if o0 < a1 {
                        let c = _mm_shuffle_epi8(_mm_loadu_si128(bp.add(o0) as *const __m128i), rev);
                        v0 = fold128(v0, k128, c);
                        o0 += 16;
                    }
                    if o1 < a2 {
                        let c = _mm_shuffle_epi8(_mm_loadu_si128(bp.add(o1) as *const __m128i), rev);
                        v1 = fold128(v1, k128, c);
                        o1 += 16;
                    }
                    if o2 < a3 {
                        let c = _mm_shuffle_epi8(_mm_loadu_si128(bp.add(o2) as *const __m128i), rev);
                        v2 = fold128(v2, k128, c);
                        o2 += 16;
                    }
                    if o3 < a4 {
                        let c = _mm_shuffle_epi8(_mm_loadu_si128(bp.add(o3) as *const __m128i), rev);
                        v3 = fold128(v3, k128, c);
                        o3 += 16;
                    }
                }
                v0 = fold_128_to_96(v0);
                v1 = fold_128_to_96(v1);
                v2 = fold_128_to_96(v2);
                v3 = fold_128_to_96(v3);
                out.push(PieceDigest96 {
                    lo: _mm_cvtsi128_si64(v0) as u64,
                    hi: _mm_extract_epi32(v0, 2) as u32,
                    len: l0 as u32,
                });
                out.push(PieceDigest96 {
                    lo: _mm_cvtsi128_si64(v1) as u64,
                    hi: _mm_extract_epi32(v1, 2) as u32,
                    len: l1 as u32,
                });
                out.push(PieceDigest96 {
                    lo: _mm_cvtsi128_si64(v2) as u64,
                    hi: _mm_extract_epi32(v2, 2) as u32,
                    len: l2 as u32,
                });
                out.push(PieceDigest96 {
                    lo: _mm_cvtsi128_si64(v3) as u64,
                    hi: _mm_extract_epi32(v3, 2) as u32,
                    len: l3 as u32,
                });
                i += 4;
                continue;
            }
            let p0 = fold_piece_in_buf_96(buf, a0, a1);
            out.push(PieceDigest96 {
                lo: _mm_cvtsi128_si64(p0) as u64,
                hi: _mm_extract_epi32(p0, 2) as u32,
                len: l0 as u32,
            });
            i += 1;
        }
        while i < count {
            let a = *offsets.get_unchecked(i);
            let b = *offsets.get_unchecked(i + 1);
            let poly = fold_piece_in_buf_96(buf, a, b);
            out.push(PieceDigest96 {
                lo: _mm_cvtsi128_si64(poly) as u64,
                hi: _mm_extract_epi32(poly, 2) as u32,
                len: (b - a) as u32,
            });
            i += 1;
        }
    }

    /// M1 Stage 2 (`closed-96bit-striped-horner-monoid`):
    /// Compose `digests` in logical `order` using 8 independent degree-<96 stripes in lockstep!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn m1_compose_striped_96(
        digests: &[PieceDigest96],
        order: &[u16],
        has_x32: bool,
    ) -> u32 {
        let k = order.len();
        if k == 0 {
            return 0;
        }
        let mut total_len = 0usize;
        if k < 16 {
            let mut h = _mm_setzero_si128();
            for &idx in order {
                let d = *digests.get_unchecked(idx as usize);
                let l = d.len as usize;
                total_len += l;
                h = shift_96_by_bytes(h, l);
                let a = _mm_set_epi32(0, d.hi as i32, (d.lo >> 32) as i32, d.lo as i32);
                h = _mm_xor_si128(h, a);
            }
            let crc0 = if has_x32 {
                reduce_96_no_x32(h)
            } else {
                reduce_128_with_x32(h)
            };
            return finalize_from_zero_crc(crc0, total_len);
        }

        const W: usize = 8;
        let base_sz = k / W;
        let rem = k % W;
        let mut starts = [0usize; W + 1];
        for w in 0..W {
            starts[w + 1] = starts[w] + base_sz + usize::from(w < rem);
        }
        let mut h = [_mm_setzero_si128(); W];
        let mut slen = [0usize; W];

        let mask96 = _mm_set_epi32(0, -1i32, -1i32, -1i32);
        for t in 0..base_sz {
            for w in 0..W {
                let idx = *order.get_unchecked(starts[w] + t) as usize;
                let dp = digests.as_ptr().add(idx);
                let raw = _mm_load_si128(dp as *const __m128i);
                let l = _mm_extract_epi32(raw, 3) as u32 as usize;
                let a = _mm_and_si128(raw, mask96);
                slen[w] += l;
                let shifted = if l < 256 {
                    let packed = *STEP_LO.get_unchecked(l);
                    let kv = _mm_cvtepu32_epi64(_mm_cvtsi64_si128(packed as i64));
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(h[w], kv, 0x11),
                        _mm_clmulepi64_si128(h[w], kv, 0x00),
                    )
                } else {
                    shift_96_by_bytes(h[w], l)
                };
                h[w] = _mm_xor_si128(shifted, a);
            }
        }
        for w in 0..rem {
            let idx = *order.get_unchecked(starts[w] + base_sz) as usize;
            let dp = digests.as_ptr().add(idx);
            let raw = _mm_load_si128(dp as *const __m128i);
            let l = _mm_extract_epi32(raw, 3) as u32 as usize;
            let a = _mm_and_si128(raw, mask96);
            slen[w] += l;
            h[w] = _mm_xor_si128(shift_96_by_bytes(h[w], l), a);
        }

        let mut acc = h[0];
        total_len = slen[0];
        for w in 1..W {
            acc = _mm_xor_si128(shift_96_by_bytes(acc, slen[w]), h[w]);
            total_len += slen[w];
        }
        let crc0 = if has_x32 {
            reduce_96_no_x32(acc)
        } else {
            reduce_128_with_x32(acc)
        };
        finalize_from_zero_crc(crc0, total_len)
    }

    /// M1b: 1-stage fused natural-order 8-way striped Horner (zero intermediate digest array!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn m1b_fused_natural_striped(buf: &[u8], offsets: &[usize]) -> u32 {
        let k = offsets.len() - 1;
        if k < 16 {
            let mut h = _mm_setzero_si128();
            let mut total_len = 0usize;
            for i in 0..k {
                let a = *offsets.get_unchecked(i);
                let b = *offsets.get_unchecked(i + 1);
                let l = b - a;
                total_len += l;
                h = _mm_xor_si128(shift_96_by_bytes(h, l), fold_piece_in_buf_96(buf, a, b));
            }
            return finalize_from_zero_crc(reduce_128_with_x32(h), total_len);
        }
        const W: usize = 8;
        let base_sz = k / W;
        let rem = k % W;
        let mut starts = [0usize; W + 1];
        for w in 0..W {
            starts[w + 1] = starts[w] + base_sz + usize::from(w < rem);
        }
        let mut h = [_mm_setzero_si128(); W];
        let mut slen = [0usize; W];
        for t in 0..base_sz {
            for w in 0..W {
                let i = starts[w] + t;
                let a = *offsets.get_unchecked(i);
                let b = *offsets.get_unchecked(i + 1);
                let l = b - a;
                let poly = fold_piece_in_buf_96(buf, a, b);
                slen[w] += l;
                h[w] = _mm_xor_si128(shift_96_by_bytes(h[w], l), poly);
            }
        }
        for w in 0..rem {
            let i = starts[w] + base_sz;
            let a = *offsets.get_unchecked(i);
            let b = *offsets.get_unchecked(i + 1);
            let l = b - a;
            let poly = fold_piece_in_buf_96(buf, a, b);
            slen[w] += l;
            h[w] = _mm_xor_si128(shift_96_by_bytes(h[w], l), poly);
        }
        let mut acc = h[0];
        let mut total_len = slen[0];
        for w in 1..W {
            acc = _mm_xor_si128(shift_96_by_bytes(acc, slen[w]), h[w]);
            total_len += slen[w];
        }
        finalize_from_zero_crc(reduce_128_with_x32(acc), total_len)
    }

    /// B2 baseline (dead-end #120 pattern): per-piece 32-bit CRC + serial left-to-right
    /// `s = mul_mod_P(s, x^(8*len)) ^ crc_i` with Barrett reduction on every piece.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn b2_serial_clmul_barrett_combine(
        buf: &[u8],
        offsets: &[usize],
        order: &[u16],
        digests_u32: &mut Vec<(u32, u32)>,
    ) -> u32 {
        let count = offsets.len() - 1;
        digests_u32.clear();
        digests_u32.reserve(count);
        for i in 0..count {
            let a = *offsets.get_unchecked(i);
            let b = *offsets.get_unchecked(i + 1);
            let poly = fold_piece_in_buf_96(buf, a, b);
            let c32 = reduce_128_with_x32(poly);
            digests_u32.push((c32, (b - a) as u32));
        }
        let mut s: u32 = !0;
        for &idx in order {
            let (c32, len) = *digests_u32.get_unchecked(idx as usize);
            let l = len as usize;
            let factor = if l < 256 {
                (*STEP_LO.get_unchecked(l)) as u32
            } else {
                let lo = (*STEP_LO.get_unchecked(l & 0xff)) as u32;
                let hi_idx = (l >> 8) & 0xff;
                let mut f = if hi_idx != 0 {
                    gf_mul_mod_clmul(lo, (*STEP_HI.get_unchecked(hi_idx)) as u32)
                } else {
                    lo
                };
                if l >= 65536 {
                    f = gf_mul_mod_clmul(f, xpow_mod_runtime(((l >> 16) as u64) * 65536 * 8));
                }
                f
            };
            s = gf_mul_mod_clmul(s, factor) ^ c32;
        }
        !s
    }

    /// M2 (`avx2-32way-vpshufb-register-crc`):
    /// Evaluate 32 pieces of IDENTICAL length `len` simultaneously in pure AVX2 YMM registers.
    #[target_feature(enable = "avx2")]
    pub unsafe fn avx2_32way_vpshufb_uniform(ptrs: &[*const u8; 32], len: usize, out: &mut [u32; 32]) {
        let lo0 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.0[0].as_ptr() as *const __m128i));
        let lo1 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.0[1].as_ptr() as *const __m128i));
        let lo2 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.0[2].as_ptr() as *const __m128i));
        let lo3 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.0[3].as_ptr() as *const __m128i));
        let hi0 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.1[0].as_ptr() as *const __m128i));
        let hi1 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.1[1].as_ptr() as *const __m128i));
        let hi2 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.1[2].as_ptr() as *const __m128i));
        let hi3 = _mm256_broadcastsi128_si256(_mm_loadu_si128(VPSHUFB_LUTS.1[3].as_ptr() as *const __m128i));
        let mask_lo = _mm256_set1_epi8(0x0f);
        let deint = _mm256_setr_epi8(
            0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15,
            0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15,
        );

        let mut s0 = _mm256_setzero_si256();
        let mut s1 = _mm256_setzero_si256();
        let mut s2 = _mm256_setzero_si256();
        let mut s3 = _mm256_setzero_si256();

        macro_rules! step_byte {
            ($bvec:expr) => {{
                let idx = _mm256_xor_si256(s3, $bvec);
                let nl = _mm256_and_si256(idx, mask_lo);
                let nh = _mm256_and_si256(_mm256_srli_epi16(idx, 4), mask_lo);
                let t0 = _mm256_xor_si256(_mm256_shuffle_epi8(lo0, nl), _mm256_shuffle_epi8(hi0, nh));
                let t1 = _mm256_xor_si256(_mm256_shuffle_epi8(lo1, nl), _mm256_shuffle_epi8(hi1, nh));
                let t2 = _mm256_xor_si256(_mm256_shuffle_epi8(lo2, nl), _mm256_shuffle_epi8(hi2, nh));
                let t3 = _mm256_xor_si256(_mm256_shuffle_epi8(lo3, nl), _mm256_shuffle_epi8(hi3, nh));
                s3 = _mm256_xor_si256(s2, t3);
                s2 = _mm256_xor_si256(s1, t2);
                s1 = _mm256_xor_si256(s0, t1);
                s0 = t0;
            }};
        }

        let mut pos = 0usize;
        let mut words = [0u32; 32];
        while pos + 4 <= len {
            for p in 0..32 {
                words[p] = std::ptr::read_unaligned(ptrs[p].add(pos) as *const u32);
            }
            let r0 = _mm256_loadu_si256(words.as_ptr() as *const __m256i);
            let r1 = _mm256_loadu_si256(words.as_ptr().add(8) as *const __m256i);
            let r2 = _mm256_loadu_si256(words.as_ptr().add(16) as *const __m256i);
            let r3 = _mm256_loadu_si256(words.as_ptr().add(24) as *const __m256i);
            let q0 = _mm256_shuffle_epi8(r0, deint);
            let q1 = _mm256_shuffle_epi8(r1, deint);
            let q2 = _mm256_shuffle_epi8(r2, deint);
            let q3 = _mm256_shuffle_epi8(r3, deint);
            let a01_lo = _mm256_unpacklo_epi32(q0, q1);
            let a01_hi = _mm256_unpackhi_epi32(q0, q1);
            let a23_lo = _mm256_unpacklo_epi32(q2, q3);
            let a23_hi = _mm256_unpackhi_epi32(q2, q3);
            let b0 = _mm256_unpacklo_epi64(a01_lo, a23_lo);
            let b1 = _mm256_unpackhi_epi64(a01_lo, a23_lo);
            let b2 = _mm256_unpacklo_epi64(a01_hi, a23_hi);
            let b3 = _mm256_unpackhi_epi64(a01_hi, a23_hi);
            step_byte!(b0);
            step_byte!(b1);
            step_byte!(b2);
            step_byte!(b3);
            pos += 4;
        }
        const LANE_MAP: [usize; 32] = [
            0, 1, 2, 3, 8, 9, 10, 11, 16, 17, 18, 19, 24, 25, 26, 27,
            4, 5, 6, 7, 12, 13, 14, 15, 20, 21, 22, 23, 28, 29, 30, 31,
        ];
        let mut tail_buf = [0u8; 32];
        while pos < len {
            for (lane, &p) in LANE_MAP.iter().enumerate() {
                tail_buf[lane] = *ptrs[p].add(pos);
            }
            let bv = _mm256_loadu_si256(tail_buf.as_ptr() as *const __m256i);
            step_byte!(bv);
            pos += 1;
        }

        let mut b0 = [0u8; 32];
        let mut b1 = [0u8; 32];
        let mut b2 = [0u8; 32];
        let mut b3 = [0u8; 32];
        _mm256_storeu_si256(b0.as_mut_ptr() as *mut __m256i, s0);
        _mm256_storeu_si256(b1.as_mut_ptr() as *mut __m256i, s1);
        _mm256_storeu_si256(b2.as_mut_ptr() as *mut __m256i, s2);
        _mm256_storeu_si256(b3.as_mut_ptr() as *mut __m256i, s3);
        for (lane, &p) in LANE_MAP.iter().enumerate() {
            out[p] = u32::from_le_bytes([b0[lane], b1[lane], b2[lane], b3[lane]]);
        }
    }

    /// M2 full block pipeline (fully charged counting sort + 32-way AVX2 `vpshufb` + M1 compose).
    #[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn m2_vpshufb_block_crc(
        buf: &[u8],
        offsets: &[usize],
        order: &[u16],
        vpshufb_cutoff: usize,
        digests: &mut Vec<PieceDigest96>,
        sorted_ids: &mut Vec<u16>,
    ) -> u32 {
        debug_assert!(vpshufb_cutoff <= 128);
        let count = offsets.len() - 1;
        digests.resize(count, PieceDigest96::default());

        let mut hist = [0u32; 128];
        let mut short_total = 0usize;
        for i in 0..count {
            let a = *offsets.get_unchecked(i);
            let b = *offsets.get_unchecked(i + 1);
            let l = b - a;
            if l > 0 && l < vpshufb_cutoff {
                hist[l] += 1;
                short_total += 1;
            } else {
                let c32 = if l == 0 {
                    0
                } else {
                    reduce_128_with_x32(fold_piece_in_buf_96(buf, a, b))
                };
                *digests.get_unchecked_mut(i) = PieceDigest96 {
                    lo: c32 as u64,
                    hi: 0,
                    len: l as u32,
                };
            }
        }
        let mut starts = [0u32; 129];
        let mut sum = 0u32;
        for l in 0..vpshufb_cutoff {
            starts[l] = sum;
            sum += hist[l];
        }
        starts[vpshufb_cutoff] = sum;
        sorted_ids.resize(short_total, 0);
        let mut write_pos = starts;
        for i in 0..count {
            let l = *offsets.get_unchecked(i + 1) - *offsets.get_unchecked(i);
            if l > 0 && l < vpshufb_cutoff {
                let p = write_pos[l] as usize;
                *sorted_ids.get_unchecked_mut(p) = i as u16;
                write_pos[l] += 1;
            }
        }

        let base_ptr = buf.as_ptr();
        let mut ptrs = [std::ptr::null::<u8>(); 32];
        let mut crcs = [0u32; 32];
        for l in 1..vpshufb_cutoff {
            let s = starts[l] as usize;
            let e = starts[l + 1] as usize;
            let mut pos = s;
            while pos + 32 <= e {
                for j in 0..32 {
                    let id = *sorted_ids.get_unchecked(pos + j) as usize;
                    ptrs[j] = base_ptr.add(*offsets.get_unchecked(id));
                }
                avx2_32way_vpshufb_uniform(&ptrs, l, &mut crcs);
                for j in 0..32 {
                    let id = *sorted_ids.get_unchecked(pos + j) as usize;
                    *digests.get_unchecked_mut(id) = PieceDigest96 {
                        lo: crcs[j] as u64,
                        hi: 0,
                        len: l as u32,
                    };
                }
                pos += 32;
            }
            let rem_n = e - pos;
            if rem_n >= 8 {
                let first_id = *sorted_ids.get_unchecked(pos) as usize;
                let first_ptr = base_ptr.add(*offsets.get_unchecked(first_id));
                for j in 0..rem_n {
                    let id = *sorted_ids.get_unchecked(pos + j) as usize;
                    ptrs[j] = base_ptr.add(*offsets.get_unchecked(id));
                }
                for j in rem_n..32 {
                    ptrs[j] = first_ptr;
                }
                avx2_32way_vpshufb_uniform(&ptrs, l, &mut crcs);
                for j in 0..rem_n {
                    let id = *sorted_ids.get_unchecked(pos + j) as usize;
                    *digests.get_unchecked_mut(id) = PieceDigest96 {
                        lo: crcs[j] as u64,
                        hi: 0,
                        len: l as u32,
                    };
                }
            } else {
                for j in pos..e {
                    let id = *sorted_ids.get_unchecked(j) as usize;
                    let a = *offsets.get_unchecked(id);
                    let b = *offsets.get_unchecked(id + 1);
                    let c32 = reduce_128_with_x32(fold_piece_in_buf_96(buf, a, b));
                    *digests.get_unchecked_mut(id) = PieceDigest96 {
                        lo: c32 as u64,
                        hi: 0,
                        len: l as u32,
                    };
                }
            }
        }

        m1_compose_striped_96(&digests[..count], order, true)
    }

    /// M3 (`register-spliced-zero-copy-4lane-crc`) & M3-Fused (with exact #3102 `Fold`):
    /// Pure XMM-register 16-byte carry splice (ZERO stack store-to-load stalls, ZERO staging
    /// buffer, ZERO per-piece shifts, ZERO table lookups, 1 Barrett per block!).
    pub struct Spliced4Lane<const FUSE_FOLD: bool> {
        x: [__m128i; 4],
        carry: __m128i, // raw byte order: bytes 0..carry_len populated, carry_len..16 strictly 0!
        carry_len: usize,
        primed: usize,
        lane: usize,
        fold_acc: __m128i,
    }

    impl<const FUSE_FOLD: bool> Spliced4Lane<FUSE_FOLD> {
        #[inline]
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        pub unsafe fn new() -> Self {
            let z = _mm_setzero_si128();
            Self {
                x: [z; 4],
                carry: z,
                carry_len: 0,
                primed: 0,
                lane: 0,
                fold_acc: z,
            }
        }

        #[inline]
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        unsafe fn push_lane(&mut self, raw_v: __m128i, rev: __m128i, k512: __m128i) {
            if FUSE_FOLD {
                self.fold_acc = _mm_add_epi64(self.fold_acc, raw_v);
            }
            let v = _mm_shuffle_epi8(raw_v, rev);
            if self.primed < 4 {
                let v = if self.primed == 0 {
                    _mm_xor_si128(v, _mm_set_epi32(!0u32 as i32, 0, 0, 0))
                } else {
                    v
                };
                self.x[self.primed] = v;
                self.primed += 1;
            } else {
                self.x[self.lane] = fold128(self.x[self.lane], k512, v);
                self.lane = (self.lane + 1) & 3;
            }
        }

        /// Feed `buf[start..end]` into the live 4-lane state using pure XMM register splicing
        /// whenever `start + 16 <= buf.len()` (strictly in-bounds, zero stack spills!).
        #[inline]
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        pub unsafe fn feed_in_buf(&mut self, buf: &[u8], mut off: usize, end: usize) {
            let mut rem = end - off;
            if rem == 0 {
                return;
            }
            let rev = rev_mask();
            let k512 = _mm_set_epi64x(K_512_HI as i64, K_512_LO as i64);
            let base = buf.as_ptr();
            let buf_len = buf.len();

            if self.carry_len != 0 {
                let need = 16 - self.carry_len;
                if rem < need {
                    // Append `rem` bytes into register `carry` at position `carry_len`
                    let chunk = if off + 16 <= buf_len {
                        let raw = _mm_loadu_si128(base.add(off) as *const __m128i);
                        let keep = _mm_load_si128(KEEP_PREFIX.0.get_unchecked(rem).as_ptr() as *const __m128i);
                        _mm_shuffle_epi8(raw, keep)
                    } else {
                        let mut tmp = [0u8; 16];
                        std::ptr::copy_nonoverlapping(base.add(off), tmp.as_mut_ptr(), rem);
                        _mm_loadu_si128(tmp.as_ptr() as *const __m128i)
                    };
                    let shl = _mm_load_si128(SHL_BYTES.0.get_unchecked(self.carry_len).as_ptr() as *const __m128i);
                    self.carry = _mm_or_si128(self.carry, _mm_shuffle_epi8(chunk, shl));
                    self.carry_len += rem;
                    return;
                }
                // Complete the 16-byte lane purely in XMM registers!
                let head = if off + 16 <= buf_len {
                    _mm_loadu_si128(base.add(off) as *const __m128i)
                } else {
                    let mut tmp = [0u8; 16];
                    std::ptr::copy_nonoverlapping(base.add(off), tmp.as_mut_ptr(), need);
                    _mm_loadu_si128(tmp.as_ptr() as *const __m128i)
                };
                let shl = _mm_load_si128(SHL_BYTES.0.get_unchecked(self.carry_len).as_ptr() as *const __m128i);
                let completed = _mm_or_si128(self.carry, _mm_shuffle_epi8(head, shl));
                self.carry = _mm_setzero_si128();
                self.carry_len = 0;
                self.push_lane(completed, rev, k512);
                off += need;
                rem -= need;
            }

            let mut p = base.add(off);
            while rem >= 16 && (self.primed < 4 || self.lane != 0) {
                let raw_v = _mm_loadu_si128(p as *const __m128i);
                self.push_lane(raw_v, rev, k512);
                p = p.add(16);
                off += 16;
                rem -= 16;
            }

            if rem >= 64 {
                debug_assert!(self.primed == 4 && self.lane == 0);
                let mut x0 = self.x[0];
                let mut x1 = self.x[1];
                let mut x2 = self.x[2];
                let mut x3 = self.x[3];
                let mut fa = self.fold_acc;
                while rem >= 64 {
                    let r0 = _mm_loadu_si128(p as *const __m128i);
                    let r1 = _mm_loadu_si128(p.add(16) as *const __m128i);
                    let r2 = _mm_loadu_si128(p.add(32) as *const __m128i);
                    let r3 = _mm_loadu_si128(p.add(48) as *const __m128i);
                    if FUSE_FOLD {
                        let s01 = _mm_add_epi64(r0, r1);
                        let s23 = _mm_add_epi64(r2, r3);
                        fa = _mm_add_epi64(fa, _mm_add_epi64(s01, s23));
                    }
                    x0 = fold128(x0, k512, _mm_shuffle_epi8(r0, rev));
                    x1 = fold128(x1, k512, _mm_shuffle_epi8(r1, rev));
                    x2 = fold128(x2, k512, _mm_shuffle_epi8(r2, rev));
                    x3 = fold128(x3, k512, _mm_shuffle_epi8(r3, rev));
                    p = p.add(64);
                    off += 64;
                    rem -= 64;
                }
                self.x = [x0, x1, x2, x3];
                self.fold_acc = fa;
            }

            while rem >= 16 {
                let raw_v = _mm_loadu_si128(p as *const __m128i);
                self.push_lane(raw_v, rev, k512);
                p = p.add(16);
                off += 16;
                rem -= 16;
            }

            if rem > 0 {
                self.carry = if off + 16 <= buf_len {
                    let raw = _mm_loadu_si128(p as *const __m128i);
                    let keep = _mm_load_si128(KEEP_PREFIX.0.get_unchecked(rem).as_ptr() as *const __m128i);
                    _mm_shuffle_epi8(raw, keep)
                } else {
                    let mut tmp = [0u8; 16];
                    std::ptr::copy_nonoverlapping(p, tmp.as_mut_ptr(), rem);
                    _mm_loadu_si128(tmp.as_ptr() as *const __m128i)
                };
                self.carry_len = rem;
            }
        }

        #[inline]
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        pub unsafe fn feed(&mut self, data: &[u8]) {
            self.feed_in_buf(data, 0, data.len());
        }

        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        pub unsafe fn finish(self) -> (u32, u64) {
            let mut carry_bytes = [0u8; 16];
            _mm_storeu_si128(carry_bytes.as_mut_ptr() as *mut __m128i, self.carry);

            let fold_val = if FUSE_FOLD {
                let lo = _mm_cvtsi128_si64(self.fold_acc) as u64;
                let hi = _mm_extract_epi64(self.fold_acc, 1) as u64;
                let mut sum = lo.wrapping_add(hi);
                let tail = if self.carry_len >= 8 {
                    let w = u64::from_le_bytes(carry_bytes[0..8].try_into().unwrap());
                    sum = sum.wrapping_add(w);
                    &carry_bytes[8..self.carry_len]
                } else {
                    &carry_bytes[0..self.carry_len]
                };
                for &b in tail {
                    sum = sum.wrapping_add(u64::from(b));
                }
                sum
            } else {
                0
            };

            let crc_val = if self.primed == 0 {
                let poly = fold_piece_unreduced_96(&carry_bytes[..self.carry_len]);
                finalize_from_zero_crc(reduce_128_with_x32(poly), self.carry_len)
            } else {
                let k128 = _mm_set_epi64x(K_128_HI as i64, K_128_LO as i64);
                let acc = if self.primed == 4 {
                    let a0 = self.x[self.lane];
                    let a1 = self.x[(self.lane + 1) & 3];
                    let a2 = self.x[(self.lane + 2) & 3];
                    let a3 = self.x[(self.lane + 3) & 3];
                    let k384 = _mm_set_epi64x(K_384_HI as i64, K_384_LO as i64);
                    let k256 = _mm_set_epi64x(K_256_HI as i64, K_256_LO as i64);
                    let t = fold128(a0, k384, a3);
                    let t = fold128(a1, k256, t);
                    fold128(a2, k128, t)
                } else {
                    let mut t = self.x[0];
                    for i in 1..self.primed {
                        t = fold128(t, k128, self.x[i]);
                    }
                    t
                };
                if self.carry_len == 0 {
                    !reduce_128_with_x32(acc)
                } else {
                    let acc96 = fold_128_to_96(acc);
                    let shifted = shift_96_by_bytes(acc96, self.carry_len);
                    let mask = _mm_load_si128(
                        REV_RIGHT_ALIGN.0.get_unchecked(self.carry_len).as_ptr() as *const __m128i,
                    );
                    let tail = _mm_shuffle_epi8(self.carry, mask);
                    !reduce_128_with_x32(_mm_xor_si128(shifted, tail))
                }
            };
            (crc_val, fold_val)
        }
    }

    /// M4 (`weighted-vertex-run-poly-crc`):
    /// Exact unreduced degree-<96 polynomial + expanded byte length directly from an untrimmed
    /// Persistent III raw piece + sparse accepted count-vertex indices (even when count starts piece!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fold_weighted_raw_piece_96(
        raw_block: &[u8],
        span_start: usize,
        span_end: usize,
        piece_counts: &[usize],
    ) -> PieceDigest96 {
        if piece_counts.is_empty() {
            let poly = fold_piece_in_buf_96(raw_block, span_start, span_end);
            return PieceDigest96 {
                lo: _mm_cvtsi128_si64(poly) as u64,
                hi: _mm_extract_epi32(poly, 2) as u32,
                len: (span_end - span_start) as u32,
            };
        }
        let mut h = _mm_setzero_si128();
        let mut cur = span_start;
        let mut expanded_len = 0usize;
        for &c in piece_counts {
            debug_assert!(c >= cur && c < span_end);
            if c > cur {
                let lit_len = c - cur;
                let lit_poly = fold_piece_in_buf_96(raw_block, cur, c);
                h = _mm_xor_si128(shift_96_by_bytes(h, lit_len), lit_poly);
                expanded_len += lit_len;
            }
            let cnt = *raw_block.get_unchecked(c) as usize;
            if cnt > 0 {
                let letter = *raw_block.get_unchecked(c - 1) as u64;
                let run_p = *RUN_POLY.get_unchecked(cnt) as u64;
                let run_vec = _mm_clmulepi64_si128(
                    _mm_cvtsi64_si128(letter as i64),
                    _mm_cvtsi64_si128(run_p as i64),
                    0x00,
                );
                h = _mm_xor_si128(shift_96_by_bytes(h, cnt), run_vec);
                expanded_len += cnt;
            }
            cur = c + 1;
        }
        if cur < span_end {
            let lit_len = span_end - cur;
            let lit_poly = fold_piece_in_buf_96(raw_block, cur, span_end);
            h = _mm_xor_si128(shift_96_by_bytes(h, lit_len), lit_poly);
            expanded_len += lit_len;
        }
        PieceDigest96 {
            lo: _mm_cvtsi128_si64(h) as u64,
            hi: _mm_extract_epi32(h, 2) as u32,
            len: expanded_len as u32,
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub use x86::*;

pub fn verify_m1_physical(
    buf: &[u8],
    offsets: &[usize],
    order: &[u16],
    scratch: &mut Vec<PieceDigest96>,
) -> u32 {
    assert!(is_x86_feature_detected!("pclmulqdq") && is_x86_feature_detected!("sse4.1"));
    unsafe {
        m1_extract_physical_digests(buf, offsets, scratch);
        m1_compose_striped_96(scratch, order, false)
    }
}

pub fn verify_m1b_natural(buf: &[u8], offsets: &[usize]) -> u32 {
    assert!(is_x86_feature_detected!("pclmulqdq") && is_x86_feature_detected!("sse4.1"));
    unsafe { m1b_fused_natural_striped(buf, offsets) }
}

pub fn verify_b2_serial(
    buf: &[u8],
    offsets: &[usize],
    order: &[u16],
    scratch: &mut Vec<(u32, u32)>,
) -> u32 {
    assert!(is_x86_feature_detected!("pclmulqdq") && is_x86_feature_detected!("sse4.1"));
    unsafe { b2_serial_clmul_barrett_combine(buf, offsets, order, scratch) }
}

pub fn verify_m2_vpshufb(
    buf: &[u8],
    offsets: &[usize],
    order: &[u16],
    cutoff: usize,
    digests: &mut Vec<PieceDigest96>,
    sorted_ids: &mut Vec<u16>,
) -> u32 {
    assert!(
        is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("pclmulqdq")
            && is_x86_feature_detected!("sse4.1")
    );
    unsafe { m2_vpshufb_block_crc(buf, offsets, order, cutoff, digests, sorted_ids) }
}

pub fn verify_m3_spliced<const FUSE_FOLD: bool>(
    buf: &[u8],
    offsets: &[usize],
    order: &[u16],
) -> (u32, u64) {
    assert!(is_x86_feature_detected!("pclmulqdq") && is_x86_feature_detected!("sse4.1"));
    unsafe {
        let mut st = Spliced4Lane::<FUSE_FOLD>::new();
        for &idx in order {
            let i = idx as usize;
            let a = *offsets.get_unchecked(i);
            let b = *offsets.get_unchecked(i + 1);
            st.feed_in_buf(buf, a, b);
        }
        st.finish()
    }
}

pub fn verify_b1_per_piece(buf: &[u8], offsets: &[usize], order: &[u16], k: mibz2::Kernels) -> u32 {
    let mut s = !0u32;
    for &idx in order {
        let i = idx as usize;
        s = crc::update_with(s, &buf[offsets[i]..offsets[i + 1]], k);
    }
    !s
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::Kernels;

    fn rng_bytes(n: usize, seed: u64) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect()
    }

    fn ref_fold(x: &[u8]) -> u64 {
        let mut sum = 0u64;
        for w in x.chunks(8) {
            let v = if w.len() == 8 {
                u64::from_le_bytes(w.try_into().unwrap())
            } else {
                w.iter().map(|&b| u64::from(b)).sum()
            };
            sum = sum.wrapping_add(v);
        }
        sum
    }

    #[test]
    fn exhaustive_single_piece_lengths_and_barrett() {
        let data = rng_bytes(600, 0x9e37_79b9_7f4a_7c15);
        for n in 0..=512 {
            let slice = &data[..n];
            let want = !crc::update_bytewise(!0, slice);
            let want_zero = crc::update_bytewise(0, slice);
            unsafe {
                let p96 = fold_piece_unreduced_96(slice);
                assert_eq!(reduce_128_with_x32(p96), want_zero, "zero crc n={n}");
                assert_eq!(finalize_from_zero_crc(want_zero, n), want, "final n={n}");
                let mut st = Spliced4Lane::<true>::new();
                st.feed(slice);
                let (c, f) = st.finish();
                assert_eq!(c, want, "m3 crc n={n}");
                assert_eq!(f, ref_fold(slice), "m3 fold n={n}");
            }
        }
        assert_eq!(crc::crc32(b"123456789", Kernels::detect()), 0xFC89_1918);
    }

    #[test]
    fn vpshufb_32way_exact_all_lengths() {
        let data = rng_bytes(4096, 0x1234_5678_9abc_def0);
        let mut ptrs = [std::ptr::null::<u8>(); 32];
        let mut out = [0u32; 32];
        for len in 0..=128 {
            for p in 0..32 {
                let off = p * 73;
                ptrs[p] = data[off..off + len].as_ptr();
            }
            unsafe {
                avx2_32way_vpshufb_uniform(&ptrs, len, &mut out);
            }
            for p in 0..32 {
                let off = p * 73;
                let want = crc::update_bytewise(0, &data[off..off + len]);
                assert_eq!(out[p], want, "vpshufb len={len} piece={p}");
            }
        }
    }

    #[test]
    fn all_mechanisms_agree_on_random_fragmented_permutations() {
        let mut seed = 0xfeed_face_cafe_beefu64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut d96 = Vec::new();
        let mut d32 = Vec::new();
        let mut sids = Vec::new();
        for trial in 0..100 {
            let n_pieces = match trial {
                0 => 1,
                1 => 2,
                2 => 7,
                3 => 8,
                4 => 15,
                5 => 16,
                6 => 32,
                7 => 33,
                _ => ((next() % 400) + 1) as usize,
            };
            let mut logical = Vec::new();
            let mut pieces_bytes: Vec<Vec<u8>> = Vec::with_capacity(n_pieces);
            for _ in 0..n_pieces {
                let l = match next() % 10 {
                    0 => 0,
                    1 => 1,
                    2..=4 => ((next() % 15) + 1) as usize,
                    5..=7 => ((next() % 112) + 16) as usize,
                    8 => ((next() % 300) + 128) as usize,
                    _ => ((next() % 1200) + 256) as usize,
                };
                let chunk = rng_bytes(l, next());
                logical.extend_from_slice(&chunk);
                pieces_bytes.push(chunk);
            }
            let mut phys_of_log: Vec<u16> = (0..n_pieces as u16).collect();
            for i in (1..n_pieces).rev() {
                let j = (next() as usize) % (i + 1);
                phys_of_log.swap(i, j);
            }
            let mut log_of_phys = vec![0usize; n_pieces];
            for (l_idx, &p_idx) in phys_of_log.iter().enumerate() {
                log_of_phys[p_idx as usize] = l_idx;
            }
            let mut phys_buf = Vec::new();
            let mut phys_off = vec![0usize];
            for p_idx in 0..n_pieces {
                phys_buf.extend_from_slice(&pieces_bytes[log_of_phys[p_idx]]);
                phys_off.push(phys_buf.len());
            }
            let mut nat_off = vec![0usize];
            for chunk in &pieces_bytes {
                nat_off.push(nat_off.last().unwrap() + chunk.len());
            }

            let want_crc = !crc::update_bytewise(!0, &logical);
            let want_fold = ref_fold(&logical);

            assert_eq!(
                verify_m1_physical(&phys_buf, &phys_off, &phys_of_log, &mut d96),
                want_crc,
                "M1a trial {trial}"
            );
            assert_eq!(
                verify_m1b_natural(&logical, &nat_off),
                want_crc,
                "M1b trial {trial}"
            );
            assert_eq!(
                verify_b2_serial(&phys_buf, &phys_off, &phys_of_log, &mut d32),
                want_crc,
                "B2 trial {trial}"
            );
            assert_eq!(
                verify_m2_vpshufb(&phys_buf, &phys_off, &phys_of_log, 128, &mut d96, &mut sids),
                want_crc,
                "M2 trial {trial}"
            );
            let (c3, _) = verify_m3_spliced::<false>(&phys_buf, &phys_off, &phys_of_log);
            assert_eq!(c3, want_crc, "M3 trial {trial}");
            let (c3f, f3f) = verify_m3_spliced::<true>(&phys_buf, &phys_off, &phys_of_log);
            assert_eq!(c3f, want_crc, "M3-Fused crc trial {trial}");
            assert_eq!(f3f, want_fold, "M3-Fused fold trial {trial}");
        }
    }

    #[test]
    fn weighted_vertex_run_poly_exact() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"ABCD");
        raw.extend_from_slice(&[b'X', b'X', b'X', b'X', 0]);
        raw.extend_from_slice(b"12345678901234567");
        raw.extend_from_slice(&[b'Z', b'Z', b'Z', b'Z', 255]);
        raw.extend_from_slice(b"hello");
        raw.extend_from_slice(&[b'Q', b'Q', b'Q', b'Q', 1]);
        raw.extend_from_slice(&[b'Q', b'Q', b'Q', b'Q', 17]);
        raw.extend_from_slice(b"tail");

        let mut counts = Vec::new();
        let mut expanded = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            if i >= 4
                && raw[i - 4] == raw[i - 3]
                && raw[i - 3] == raw[i - 2]
                && raw[i - 2] == raw[i - 1]
                && counts.last().map_or(true, |&prev| i - prev >= 5)
            {
                counts.push(i);
                for _ in 0..raw[i] {
                    expanded.push(raw[i - 1]);
                }
            } else {
                expanded.push(raw[i]);
            }
            i += 1;
        }
        let want_crc = !crc::update_bytewise(!0, &expanded);

        let mut cuts = vec![0usize];
        for &c in &counts {
            cuts.push(c);
        }
        cuts.push(raw.len());
        cuts.sort_unstable();
        cuts.dedup();

        let mut digests = Vec::new();
        let mut order = Vec::new();
        for (idx, w) in cuts.windows(2).enumerate() {
            let p_counts: Vec<usize> = counts
                .iter()
                .copied()
                .filter(|&c| c >= w[0] && c < w[1])
                .collect();
            let d = unsafe { fold_weighted_raw_piece_96(&raw, w[0], w[1], &p_counts) };
            digests.push(d);
            order.push(idx as u16);
        }
        let got_len: usize = digests.iter().map(|d| d.len as usize).sum();
        assert_eq!(got_len, expanded.len());
        let got_crc = unsafe { m1_compose_striped_96(&digests, &order, false) };
        assert_eq!(got_crc, want_crc);
    }
}
