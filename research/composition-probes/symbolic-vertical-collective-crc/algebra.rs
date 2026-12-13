//! Exact CRC-32/BZIP2 polynomial algebra, zero-table PCLMULQDQ collective verification,
//! L1-compact stride-512 2-tier unreduced factorized suffix powers (63 + 62 = 125 < 128 bits,
//! zero per-piece Barrett reductions), 4-piece vertical SIMD evaluation with <=8B 2-clmul
//! fast path and 2/4-lane medium-piece tree collapse, closed-form O(1) RLE1 run actions,
//! and Persistent III's 32x32 GF(2) Shifter reference.
//!
//! Polynomial convention (matching `src/crc.rs`):
//!   P(x) = x^32 + 0x04C1_1DB7 (MSB-first, non-reflected).
//!   For byte slice B = [b_0, ..., b_{n-1}],
//!     M_B(x)   = sum_{k=0}^{n-1} b_k(x) * x^{8*(n-1-k)},
//!     crc0(B)  = M_B(x) * x^32 mod P(x) == mibz2::crc::update(0, B),
//!     crc32(B) = !(crc0(B) ^ (0xFFFF_FFFF * x^{8*n} mod P(x))).

pub const POLY: u32 = 0x04C1_1DB7;
const P_FULL: u64 = (1u64 << 32) | (POLY as u64);

/// x^n mod P(x) as a 32-bit polynomial remainder (degree <= 31).
pub const fn xpow_bits(n: u32) -> u32 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1u64 << 32) != 0 {
            r ^= P_FULL;
        }
        i += 1;
    }
    r as u32
}

/// GF(2)[x] carry-less multiply of two <=32-bit polynomials, then mod P(x).
pub const fn gf_mul_mod(a: u32, b: u32) -> u32 {
    let mut prod: u64 = 0;
    let mut i = 0;
    while i < 32 {
        if (b >> i) & 1 != 0 {
            prod ^= (a as u64) << i;
        }
        i += 1;
    }
    let mut bit = 63;
    while bit >= 32 {
        if (prod >> bit) & 1 != 0 {
            prod ^= P_FULL << (bit - 32);
        }
        bit -= 1;
    }
    prod as u32
}

/// Exact Barrett reciprocal mu = floor(x^64 / P(x)) in GF(2)[x] (degree 32, 33-bit value).
const fn barrett_mu() -> u64 {
    let mut rem: u64 = (POLY as u64) << 32;
    let mut q: u64 = 1u64 << 32;
    let mut bit: i32 = 63;
    while bit >= 32 {
        if (rem >> bit) & 1 != 0 {
            let shift = (bit - 32) as u32;
            q |= 1u64 << shift;
            rem ^= P_FULL << shift;
        }
        bit -= 1;
    }
    q
}

pub const MU: u64 = barrett_mu();

/// x^(8*d) mod P(x) for arbitrary byte distance d using binary exponentiation.
pub const fn xpow_bytes_const(mut d: usize) -> u32 {
    let mut res: u32 = 1;
    let mut base: u32 = xpow_bits(8);
    while d > 0 {
        if d & 1 != 0 {
            res = gf_mul_mod(res, base);
        }
        base = gf_mul_mod(base, base);
        d >>= 1;
    }
    res
}

/// Single-byte CRC table T0[b] = b(x) * x^32 mod P(x).
const fn make_t0() -> [u32; 256] {
    let mut t = [0u32; 256];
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
        t[i] = c;
        i += 1;
    }
    t
}

pub static T0: [u32; 256] = make_t0();

/// Closed-form RLE1 run polynomial table (1 KiB):
///   RUN_POLY[c] = sum_{k=0}^{c-1} x^{8*k + 32} mod P(x) == update(0, &[1u8; c]).
const fn make_run_poly() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut s: u32 = 0;
    let mut c = 1;
    while c < 256 {
        let idx = ((s >> 24) ^ 1) as usize;
        let mut v = (idx as u32) << 24;
        let mut k = 0;
        while k < 8 {
            v = if v & 0x8000_0000 != 0 {
                (v << 1) ^ POLY
            } else {
                v << 1
            };
            k += 1;
        }
        s = (s << 8) ^ v;
        t[c] = s;
        c += 1;
    }
    t
}

pub static RUN_POLY: [u32; 256] = make_run_poly();

/// Stride-512 factorized power tables (L1d-optimal: 4 KiB POW_LO_PAIR + 4 KiB active POW_HI
/// for a 500 KiB block = 8 KiB total active table footprint, < 25% of 32 KiB L1d!).
pub const POW_STRIDE_BITS: usize = 9;
pub const POW_STRIDE: usize = 1 << POW_STRIDE_BITS; // 512
pub const POW_STRIDE_MASK: usize = POW_STRIDE - 1; // 511
pub const POW_HI_LEN: usize = 4096; // 4096 * 512 = 2 MiB (16 KiB total static table)

/// 4 KiB compact `[u32; 2]` table:
///   POW_LO_PAIR[d0] = [x^(8*d0 + 32) mod P, x^(8*(d0+8) + 32) mod P] for d0 in 0..512.
#[repr(align(16))]
pub struct PowLoPair(pub [[u32; 2]; POW_STRIDE]);

const fn make_pow_lo_pair() -> PowLoPair {
    let mut t = [[0u32; 2]; POW_STRIDE];
    let step = xpow_bits(8);
    let mut lo = xpow_bits(32);
    let mut hi = xpow_bits(32 + 64);
    let mut i = 0;
    while i < POW_STRIDE {
        t[i] = [lo, hi];
        lo = gf_mul_mod(lo, step);
        hi = gf_mul_mod(hi, step);
        i += 1;
    }
    PowLoPair(t)
}

pub static POW_LO_PAIR: PowLoPair = make_pow_lo_pair();

/// 2 KiB compact `[u32; 512]` table (without extra x^32, for piece-digest & grammar ops):
///   POW_LO_PURE[d0] = x^(8*d0) mod P(x) for d0 in 0..512.
const fn make_pow_lo_pure() -> [u32; POW_STRIDE] {
    let mut t = [0u32; POW_STRIDE];
    let step = xpow_bits(8);
    let mut v = 1u32;
    let mut i = 0;
    while i < POW_STRIDE {
        t[i] = v;
        v = gf_mul_mod(v, step);
        i += 1;
    }
    t
}

pub static POW_LO_PURE: [u32; POW_STRIDE] = make_pow_lo_pure();

/// 16 KiB table covering up to 2 MiB blocks: POW_HI[d1] = x^(8*512*d1) mod P(x).
const fn make_pow_hi() -> [u32; POW_HI_LEN] {
    let mut t = [0u32; POW_HI_LEN];
    let step = xpow_bytes_const(POW_STRIDE);
    let mut v = 1u32;
    let mut i = 0;
    while i < POW_HI_LEN {
        t[i] = v;
        v = gf_mul_mod(v, step);
        i += 1;
    }
    t
}

pub static POW_HI: [u32; POW_HI_LEN] = make_pow_hi();

/// 256-byte table for folding a 128-bit state across a 1..15 byte tail:
///   FOLD16_K[r] = [x^(8*r) mod P, x^(8*(r+8)) mod P].
#[repr(align(16))]
pub struct Fold16K(pub [[u64; 2]; 16]);

const fn make_fold16_k() -> Fold16K {
    let mut t = [[0u64; 2]; 16];
    let mut r = 0;
    while r < 16 {
        t[r] = [
            xpow_bits((r * 8) as u32) as u64,
            xpow_bits(((r + 8) * 8) as u32) as u64,
        ];
        r += 1;
    }
    Fold16K(t)
}

pub static FOLD16_K: Fold16K = make_fold16_k();

/// 272-byte pshufb table: SHUF_LEN[len] maps bytes `0..len` (MSB-first in memory)
/// into a little-endian polynomial in a 128-bit register with lanes `len..16` zeroed (0x80).
#[repr(align(16))]
pub struct ShufLen(pub [[u8; 16]; 17]);

const fn make_shuf_len() -> ShufLen {
    let mut t = [[0x80u8; 16]; 17];
    let mut len = 1;
    while len <= 16 {
        let mut lane = 0;
        while lane < len {
            t[len][lane] = (len - 1 - lane) as u8;
            lane += 1;
        }
        len += 1;
    }
    ShufLen(t)
}

pub static SHUF_LEN: ShufLen = make_shuf_len();

/// Fast O(1) x^(8*d) mod P(x) using stride-512 POW_LO_PURE + POW_HI.
#[inline]
pub fn xpow_bytes_fast(d: usize) -> u32 {
    let d1 = d >> POW_STRIDE_BITS;
    if d1 < POW_HI_LEN {
        let lo = POW_LO_PURE[d & POW_STRIDE_MASK];
        if d1 == 0 {
            lo
        } else {
            gf_mul_mod(lo, POW_HI[d1])
        }
    } else {
        xpow_bytes_const(d)
    }
}

/// Exact closed-form RLE1 run CRC-32/BZIP2 (zero-initialized) for `count` copies of `byte`.
#[inline]
pub fn rle1_run_crc0_scalar(byte: u8, count: u8) -> u32 {
    if count == 0 || byte == 0 {
        return 0;
    }
    let r = RUN_POLY[count as usize] as u64;
    let a = byte as u64;
    let mut prod = 0u64;
    for bit in 0..8 {
        if (a >> bit) & 1 != 0 {
            prod ^= r << bit;
        }
    }
    (prod as u32) ^ T0[(prod >> 32) as usize]
}

/// Exact CRC-32/BZIP2 finalization from zero-initialized whole-block CRC `crc0` and length `n`.
#[inline]
pub fn finalize_crc0(crc0: u32, total_len: usize) -> u32 {
    let init = gf_mul_mod(!0u32, xpow_bytes_fast(total_len));
    !(crc0 ^ init)
}

/// Persistent III's 32x32 GF(2) matrix `Shifter` (exact port of `weighted.hpp` for Control C3).
pub struct WeightedShifter {
    powers: [[u32; 32]; 32],
}

impl WeightedShifter {
    pub fn new() -> Self {
        let mut powers = [[0u32; 32]; 32];
        for j in 0..32 {
            let x = 1u32 << j;
            powers[0][j] = (x << 8) ^ T0[(x >> 24) as usize];
        }
        for k in 1..32 {
            for j in 0..32 {
                let prev = powers[k - 1][j];
                powers[k][j] = Self::apply(&powers[k - 1], prev);
            }
        }
        Self { powers }
    }

    #[inline]
    fn apply(m: &[u32; 32], mut x: u32) -> u32 {
        let mut y = 0u32;
        while x != 0 {
            y ^= m[x.trailing_zeros() as usize];
            x &= x - 1;
        }
        y
    }

    #[inline]
    pub fn shift(&self, mut x: u32, mut n: usize) -> u32 {
        while n != 0 {
            x = Self::apply(&self.powers[n.trailing_zeros() as usize], x);
            n &= n - 1;
        }
        x
    }

    pub fn combine_logical(&self, pieces: &[(u32, u32)]) -> u32 {
        let mut crc = 0u32;
        let mut total = 0usize;
        for &(c, len) in pieces {
            crc = self.shift(crc, len as usize) ^ c;
            total += len as usize;
        }
        !(crc ^ self.shift(!0u32, total))
    }
}

// ============================================================================
// Hardware PCLMULQDQ / SSE4.1 / SSSE3 zero-table kernels (x86_64)
// ============================================================================

#[cfg(target_arch = "x86_64")]
pub mod simd {
    use super::*;
    use std::arch::x86_64::*;

    const K_64: u64 = xpow_bits(64) as u64;
    const K_128: u64 = xpow_bits(128) as u64;
    const K_192: u64 = xpow_bits(128 + 64) as u64;
    const K_256: u64 = xpow_bits(256) as u64;
    const K_320: u64 = xpow_bits(256 + 64) as u64;
    const K_512: u64 = xpow_bits(512) as u64;
    const K_576: u64 = xpow_bits(512 + 64) as u64;

    #[inline]
    pub fn has_clmul() -> bool {
        std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("sse4.1")
            && std::arch::is_x86_feature_detected!("ssse3")
    }

    /// Closed-form O(1) RLE1 run CRC using 1 `pclmulqdq` + 1 `T0` lookup.
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn rle1_run_crc0_clmul(byte: u8, count: u8) -> u32 {
        if count == 0 || byte == 0 {
            return 0;
        }
        let a = _mm_cvtsi32_si128(byte as i32);
        let r = _mm_cvtsi32_si128(RUN_POLY[count as usize] as i32);
        let prod = _mm_cvtsi128_si64(_mm_clmulepi64_si128(a, r, 0x00)) as u64;
        (prod as u32) ^ T0[(prod >> 32) as usize]
    }

    /// Exact Barrett reduction of a 64-bit polynomial (degree <= 63) modulo P(x).
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn barrett_reduce_64(a: u64) -> u32 {
        let va = _mm_cvtsi64_si128(a as i64);
        let mu = _mm_cvtsi64_si128(MU as i64);
        let poly = _mm_cvtsi64_si128(POLY as i64);
        let hi = _mm_srli_epi64(va, 32);
        let q = _mm_srli_epi64(_mm_clmulepi64_si128(hi, mu, 0x00), 32);
        let qp = _mm_clmulepi64_si128(q, poly, 0x00);
        (a as u32) ^ (_mm_cvtsi128_si32(qp) as u32)
    }

    /// Exact Barrett reduction of an unreduced 128-bit polynomial (degree <= 127) modulo P(x).
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn barrett_reduce_128(v: __m128i) -> u32 {
        let k64 = _mm_cvtsi64_si128(K_64 as i64);
        let mask_lo = _mm_set_epi64x(0, -1);
        let t = _mm_xor_si128(_mm_clmulepi64_si128(v, k64, 0x01), _mm_and_si128(v, mask_lo));
        let w = _mm_xor_si128(_mm_clmulepi64_si128(t, k64, 0x01), _mm_and_si128(t, mask_lo));
        barrett_reduce_64(_mm_cvtsi128_si64(w) as u64)
    }

    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn gf_mul_mod_clmul(a: u32, b: u32) -> u32 {
        let va = _mm_cvtsi64_si128(a as i64);
        let vb = _mm_cvtsi64_si128(b as i64);
        let prod = _mm_cvtsi128_si64(_mm_clmulepi64_si128(va, vb, 0x00)) as u64;
        barrett_reduce_64(prod)
    }

    #[target_feature(enable = "pclmulqdq,sse2")]
    #[inline]
    unsafe fn fold16(x: __m128i, y: __m128i, k: __m128i) -> __m128i {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    }

    #[target_feature(enable = "pclmulqdq,ssse3,sse2")]
    #[inline]
    unsafe fn fold_tail_1_15(x: __m128i, tail_ptr: *const u8, rem: usize) -> __m128i {
        debug_assert!((1..=15).contains(&rem));
        let raw = _mm_loadu_si128(tail_ptr as *const __m128i);
        let shuf = _mm_load_si128(SHUF_LEN.0.as_ptr().add(rem) as *const __m128i);
        let tail = _mm_shuffle_epi8(raw, shuf);
        let kr = _mm_load_si128(FOLD16_K.0.as_ptr().add(rem) as *const __m128i);
        let h = _mm_clmulepi64_si128(x, kr, 0x11);
        let l = _mm_clmulepi64_si128(x, kr, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), tail)
    }

    /// Compute an unreduced 128-bit polynomial congruent to M_piece(x) mod P(x)
    /// (WITHOUT the x^32 factor) with ZERO table lookups and ZERO Barrett reductions.
    ///
    /// Uses parallel 2-lane fold for 32..63B and parallel 4-lane load + depth-2 tree collapse
    /// for >= 64B, eliminating serial `pclmulqdq` latency chains on W1's early pieces (>= 32B)!
    ///
    /// # Safety
    /// - Caller guarantees `pclmulqdq,sse4.1,ssse3,sse2`.
    /// - Backing buffer has >= 16 trailing red-zone bytes beyond `ptr + len`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn piece_poly_128(ptr: *const u8, len: usize) -> __m128i {
        if len == 0 {
            return _mm_setzero_si128();
        }
        if len <= 16 {
            let raw = _mm_loadu_si128(ptr as *const __m128i);
            let shuf = _mm_load_si128(SHUF_LEN.0.as_ptr().add(len) as *const __m128i);
            return _mm_shuffle_epi8(raw, shuf);
        }
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
        let k16 = _mm_set_epi64x(K_192 as i64, K_128 as i64);

        if len < 32 {
            // 17..31 bytes: 1 full 16B load + 1 tail fold.
            let x = ld(ptr);
            return fold_tail_1_15(x, ptr.add(16), len - 16);
        }

        if len < 64 {
            // 32..63 bytes: 2-lane parallel fold!
            let k32 = _mm_set_epi64x(K_320 as i64, K_256 as i64);
            let mut x0 = ld(ptr);
            let mut x1 = ld(ptr.add(16));
            let mut off = 32usize;
            if len >= 48 {
                x0 = fold16(x0, ld(ptr.add(32)), k32);
                // Now x0 is at position 32..48, x1 is at position 16..32 -> swap order: x1*x^128 ^ x0!
                let mut x = fold16(x1, x0, k16);
                let rem = len - 48;
                if rem > 0 {
                    x = fold_tail_1_15(x, ptr.add(48), rem);
                }
                return x;
            }
            // 32..47 bytes: collapse x0*x^128 ^ x1, then tail.
            let mut x = fold16(x0, x1, k16);
            let rem = len - off;
            if rem > 0 {
                x = fold_tail_1_15(x, ptr.add(off), rem);
            }
            let _ = &mut off;
            return x;
        }

        // >= 64 bytes: 4-lane 64B fold + parallel depth-2 tree collapse (0 table lookups!).
        let k64 = _mm_set_epi64x(K_576 as i64, K_512 as i64);
        let mut x0 = ld(ptr);
        let mut x1 = ld(ptr.add(16));
        let mut x2 = ld(ptr.add(32));
        let mut x3 = ld(ptr.add(48));
        let blocks = len / 64;
        for b in 1..blocks {
            let q = ptr.add(b * 64);
            x0 = fold16(x0, ld(q), k64);
            x1 = fold16(x1, ld(q.add(16)), k64);
            x2 = fold16(x2, ld(q.add(32)), k64);
            x3 = fold16(x3, ld(q.add(48)), k64);
        }
        // Depth-2 parallel tree collapse:
        //   t0 = x0*x^256 ^ x2  (in parallel with)
        //   t1 = x1*x^256 ^ x3
        //   x  = t0*x^128 ^ t1
        let k32 = _mm_set_epi64x(K_320 as i64, K_256 as i64);
        let t0 = fold16(x0, x2, k32);
        let t1 = fold16(x1, x3, k32);
        let mut x = fold16(t0, t1, k16);

        let mut off = blocks * 64;
        if off + 32 <= len {
            let y0 = ld(ptr.add(off));
            let y1 = ld(ptr.add(off + 16));
            // x*x^256 ^ y0*x^128 ^ y1 == (x*x^128 ^ y0)*x^128 ^ y1, or parallel:
            let z0 = fold16(x, y1, k32);
            x = fold16(y0, z0, k16);
            off += 32;
        }
        if off + 16 <= len {
            x = fold16(x, ld(ptr.add(off)), k16);
            off += 16;
        }
        let rem = len - off;
        if rem > 0 {
            x = fold_tail_1_15(x, ptr.add(off), rem);
        }
        x
    }

    /// Fast <=8B weighting when `v_hi == 0`: ONLY 2 `pclmulqdq` instructions (vs 4 for full 128B)!
    /// Degree <= 63 + 62 = 125 < 128 (zero overflow, zero Barrett reduction).
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn weight_poly_lo64(v_lo: __m128i, suffix_dist: usize) -> __m128i {
        let d0 = suffix_dist & POW_STRIDE_MASK;
        let d1 = suffix_dist >> POW_STRIDE_BITS;
        let lo = _mm_cvtsi64_si128(POW_LO_PAIR.0[d0][0] as i64);
        if d1 == 0 {
            return _mm_clmulepi64_si128(v_lo, lo, 0x00);
        }
        let hi_val = if d1 < POW_HI_LEN {
            POW_HI[d1] as i64
        } else {
            xpow_bytes_const(d1 << POW_STRIDE_BITS) as i64
        };
        let w_lo = _mm_clmulepi64_si128(lo, _mm_cvtsi64_si128(hi_val), 0x00);
        _mm_clmulepi64_si128(v_lo, w_lo, 0x00)
    }

    /// Full 128-bit weighting by stride-512 unreduced factorized power (4 `pclmulqdq`s, 0 Barrett).
    /// Uses compact 8-byte `[u32; 2]` `POW_LO_PAIR` widened via 1-cycle `_mm_cvtepu32_epi64`.
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    #[inline]
    pub unsafe fn weight_poly_128(v: __m128i, suffix_dist: usize) -> __m128i {
        let d0 = suffix_dist & POW_STRIDE_MASK;
        let d1 = suffix_dist >> POW_STRIDE_BITS;
        let lo_u32x2 = _mm_loadl_epi64(POW_LO_PAIR.0.as_ptr().add(d0) as *const __m128i);
        let lo_pair = _mm_cvtepu32_epi64(lo_u32x2);
        if d1 == 0 {
            let p_lo = _mm_clmulepi64_si128(v, lo_pair, 0x00);
            let p_hi = _mm_clmulepi64_si128(v, lo_pair, 0x11);
            return _mm_xor_si128(p_lo, p_hi);
        }
        let hi_val = if d1 < POW_HI_LEN {
            POW_HI[d1] as i64
        } else {
            xpow_bytes_const(d1 << POW_STRIDE_BITS) as i64
        };
        let hi_vec = _mm_cvtsi64_si128(hi_val);
        let w_lo = _mm_clmulepi64_si128(lo_pair, hi_vec, 0x00);
        let w_hi = _mm_clmulepi64_si128(lo_pair, hi_vec, 0x01);
        let p_lo = _mm_clmulepi64_si128(v, w_lo, 0x00);
        let p_hi = _mm_clmulepi64_si128(v, w_hi, 0x01);
        _mm_xor_si128(p_lo, p_hi)
    }

    /// Weight one piece `(ptr, len, suffix_dist)` picking the 2-clmul fast path when `len <= 8`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    unsafe fn eval_one_weighted(ptr: *const u8, len: usize, suffix_dist: usize) -> __m128i {
        if len == 0 {
            return _mm_setzero_si128();
        }
        if len <= 8 {
            let raw = _mm_loadl_epi64(ptr as *const __m128i);
            let shuf = _mm_load_si128(SHUF_LEN.0.as_ptr().add(len) as *const __m128i);
            let v = _mm_shuffle_epi8(raw, shuf);
            return weight_poly_lo64(v, suffix_dist);
        }
        let v = piece_poly_128(ptr, len);
        weight_poly_128(v, suffix_dist)
    }

    /// Compute exact 32-bit zero-initialised `crc0(piece)` with ZERO table lookups.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn piece_crc0_clmul(ptr: *const u8, len: usize) -> u32 {
        if len == 0 {
            return 0;
        }
        if len <= 8 {
            let raw = _mm_loadl_epi64(ptr as *const __m128i);
            let shuf = _mm_load_si128(SHUF_LEN.0.as_ptr().add(len) as *const __m128i);
            let v = _mm_shuffle_epi8(raw, shuf);
            return barrett_reduce_128(weight_poly_lo64(v, 0));
        }
        let v = piece_poly_128(ptr, len);
        barrett_reduce_128(weight_poly_128(v, 0))
    }

    /// Compute exact 32-bit `crc0(slice)` safely for any slice (no red zone needed).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn slice_crc0_clmul_safe(data: &[u8]) -> u32 {
        let len = data.len();
        if len == 0 {
            return 0;
        }
        if len < 16 {
            let mut tmp = [0u8; 16];
            tmp[..len].copy_from_slice(data);
            return piece_crc0_clmul(tmp.as_ptr(), len);
        }
        let full_end = len & !15;
        let mut x = piece_poly_128(data.as_ptr(), full_end);
        let rem = len - full_end;
        if rem > 0 {
            let mut tmp = [0u8; 16];
            tmp[..rem].copy_from_slice(&data[full_end..]);
            x = fold_tail_1_15(x, tmp.as_ptr(), rem);
        }
        barrett_reduce_128(weight_poly_128(x, 0))
    }

    /// Physical-order 4-piece vertical unreduced collective CRC-32/BZIP2!
    ///
    /// Upgrades:
    /// - L1d-optimal stride-512 compact power tables (~8 KiB active).
    /// - Specialized <=8B 4-piece batch using 2-clmul `weight_poly_lo64` (cuts clmuls 2x on W3!).
    /// - Specialized 16..127B lockstep 4-piece vertical fold + 2/4-lane parallel fallback.
    /// - **0 table lookups**, **1 Barrett reduction for the entire block**.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn vertical_collective_crc_physical(
        buf: &[u8],
        offsets: &[u32],
        suffix_dists: &[u32],
        total_len: usize,
    ) -> u32 {
        let m = suffix_dists.len();
        debug_assert_eq!(offsets.len(), m + 1);
        let base = buf.as_ptr();
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k16 = _mm_set_epi64x(K_192 as i64, K_128 as i64);

        let mut acc0 = _mm_setzero_si128();
        let mut acc1 = _mm_setzero_si128();
        let mut acc2 = _mm_setzero_si128();
        let mut acc3 = _mm_setzero_si128();

        let mut i = 0usize;
        while i + 4 <= m {
            let o0 = offsets[i] as usize;
            let o1 = offsets[i + 1] as usize;
            let o2 = offsets[i + 2] as usize;
            let o3 = offsets[i + 3] as usize;
            let o4 = offsets[i + 4] as usize;
            let (l0, l1, l2, l3) = (o1 - o0, o2 - o1, o3 - o2, o4 - o3);
            let d0 = suffix_dists[i] as usize;
            let d1 = suffix_dists[i + 1] as usize;
            let d2 = suffix_dists[i + 2] as usize;
            let d3 = suffix_dists[i + 3] as usize;
            let max_l = l0.max(l1).max(l2).max(l3);
            let p0 = base.add(o0);
            let p1 = base.add(o1);
            let p2 = base.add(o2);
            let p3 = base.add(o3);

            if max_l <= 8 {
                // Ultra-fast <=8B vertical batch: 4 × 64-bit loads + pshufb + 2-clmul weight!
                let v0 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p0 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l0) as *const __m128i),
                );
                let v1 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p1 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l1) as *const __m128i),
                );
                let v2 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p2 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l2) as *const __m128i),
                );
                let v3 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p3 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l3) as *const __m128i),
                );
                acc0 = _mm_xor_si128(acc0, weight_poly_lo64(v0, d0));
                acc1 = _mm_xor_si128(acc1, weight_poly_lo64(v1, d1));
                acc2 = _mm_xor_si128(acc2, weight_poly_lo64(v2, d2));
                acc3 = _mm_xor_si128(acc3, weight_poly_lo64(v3, d3));
            } else if max_l <= 16 {
                acc0 = _mm_xor_si128(acc0, eval_one_weighted(p0, l0, d0));
                acc1 = _mm_xor_si128(acc1, eval_one_weighted(p1, l1, d1));
                acc2 = _mm_xor_si128(acc2, eval_one_weighted(p2, l2, d2));
                acc3 = _mm_xor_si128(acc3, eval_one_weighted(p3, l3, d3));
            } else if max_l < 128 && l0.min(l1).min(l2).min(l3) >= 16 {
                let mut x0 = _mm_shuffle_epi8(_mm_loadu_si128(p0 as *const __m128i), rev);
                let mut x1 = _mm_shuffle_epi8(_mm_loadu_si128(p1 as *const __m128i), rev);
                let mut x2 = _mm_shuffle_epi8(_mm_loadu_si128(p2 as *const __m128i), rev);
                let mut x3 = _mm_shuffle_epi8(_mm_loadu_si128(p3 as *const __m128i), rev);
                let common = l0.min(l1).min(l2).min(l3) & !15;
                let mut off = 16usize;
                while off < common {
                    let y0 = _mm_shuffle_epi8(_mm_loadu_si128(p0.add(off) as *const __m128i), rev);
                    let y1 = _mm_shuffle_epi8(_mm_loadu_si128(p1.add(off) as *const __m128i), rev);
                    let y2 = _mm_shuffle_epi8(_mm_loadu_si128(p2.add(off) as *const __m128i), rev);
                    let y3 = _mm_shuffle_epi8(_mm_loadu_si128(p3.add(off) as *const __m128i), rev);
                    x0 = fold16(x0, y0, k16);
                    x1 = fold16(x1, y1, k16);
                    x2 = fold16(x2, y2, k16);
                    x3 = fold16(x3, y3, k16);
                    off += 16;
                }
                let finish = |mut x: __m128i, p: *const u8, l: usize| -> __m128i {
                    let mut o = common;
                    while o + 16 <= l {
                        let y = _mm_shuffle_epi8(_mm_loadu_si128(p.add(o) as *const __m128i), rev);
                        x = fold16(x, y, k16);
                        o += 16;
                    }
                    let rem = l - o;
                    if rem > 0 {
                        x = fold_tail_1_15(x, p.add(o), rem);
                    }
                    x
                };
                x0 = finish(x0, p0, l0);
                x1 = finish(x1, p1, l1);
                x2 = finish(x2, p2, l2);
                x3 = finish(x3, p3, l3);
                acc0 = _mm_xor_si128(acc0, weight_poly_128(x0, d0));
                acc1 = _mm_xor_si128(acc1, weight_poly_128(x1, d1));
                acc2 = _mm_xor_si128(acc2, weight_poly_128(x2, d2));
                acc3 = _mm_xor_si128(acc3, weight_poly_128(x3, d3));
            } else {
                acc0 = _mm_xor_si128(acc0, eval_one_weighted(p0, l0, d0));
                acc1 = _mm_xor_si128(acc1, eval_one_weighted(p1, l1, d1));
                acc2 = _mm_xor_si128(acc2, eval_one_weighted(p2, l2, d2));
                acc3 = _mm_xor_si128(acc3, eval_one_weighted(p3, l3, d3));
            }
            i += 4;
        }
        while i < m {
            let o = offsets[i] as usize;
            let l = offsets[i + 1] as usize - o;
            let d = suffix_dists[i] as usize;
            acc0 = _mm_xor_si128(acc0, eval_one_weighted(base.add(o), l, d));
            i += 1;
        }
        let total = _mm_xor_si128(_mm_xor_si128(acc0, acc1), _mm_xor_si128(acc2, acc3));
        let crc0 = barrett_reduce_128(total);
        let init = gf_mul_mod_clmul(!0u32, xpow_bytes_fast(total_len));
        !(crc0 ^ init)
    }

    /// Logical-order 4-piece vertical unreduced collective CRC-32/BZIP2 (no `suffix_dists` array).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn vertical_collective_crc_logical(
        buf: &[u8],
        offsets: &[u32],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        let m = order.len();
        let base = buf.as_ptr();
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k16 = _mm_set_epi64x(K_192 as i64, K_128 as i64);

        let mut acc0 = _mm_setzero_si128();
        let mut acc1 = _mm_setzero_si128();
        let mut acc2 = _mm_setzero_si128();
        let mut acc3 = _mm_setzero_si128();

        let mut rem_bytes = total_len;
        let mut i = 0usize;
        while i + 4 <= m {
            let idx0 = order[i] as usize;
            let idx1 = order[i + 1] as usize;
            let idx2 = order[i + 2] as usize;
            let idx3 = order[i + 3] as usize;
            let o0 = offsets[idx0] as usize;
            let o1 = offsets[idx1] as usize;
            let o2 = offsets[idx2] as usize;
            let o3 = offsets[idx3] as usize;
            let l0 = offsets[idx0 + 1] as usize - o0;
            let l1 = offsets[idx1 + 1] as usize - o1;
            let l2 = offsets[idx2 + 1] as usize - o2;
            let l3 = offsets[idx3 + 1] as usize - o3;
            let d0 = rem_bytes - l0;
            let d1 = d0 - l1;
            let d2 = d1 - l2;
            let d3 = d2 - l3;
            rem_bytes = d3;

            let max_l = l0.max(l1).max(l2).max(l3);
            let p0 = base.add(o0);
            let p1 = base.add(o1);
            let p2 = base.add(o2);
            let p3 = base.add(o3);

            if max_l <= 8 {
                let v0 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p0 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l0) as *const __m128i),
                );
                let v1 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p1 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l1) as *const __m128i),
                );
                let v2 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p2 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l2) as *const __m128i),
                );
                let v3 = _mm_shuffle_epi8(
                    _mm_loadl_epi64(p3 as *const __m128i),
                    _mm_load_si128(SHUF_LEN.0.as_ptr().add(l3) as *const __m128i),
                );
                acc0 = _mm_xor_si128(acc0, weight_poly_lo64(v0, d0));
                acc1 = _mm_xor_si128(acc1, weight_poly_lo64(v1, d1));
                acc2 = _mm_xor_si128(acc2, weight_poly_lo64(v2, d2));
                acc3 = _mm_xor_si128(acc3, weight_poly_lo64(v3, d3));
            } else if max_l < 128 && l0.min(l1).min(l2).min(l3) >= 16 {
                let mut x0 = _mm_shuffle_epi8(_mm_loadu_si128(p0 as *const __m128i), rev);
                let mut x1 = _mm_shuffle_epi8(_mm_loadu_si128(p1 as *const __m128i), rev);
                let mut x2 = _mm_shuffle_epi8(_mm_loadu_si128(p2 as *const __m128i), rev);
                let mut x3 = _mm_shuffle_epi8(_mm_loadu_si128(p3 as *const __m128i), rev);
                let common = l0.min(l1).min(l2).min(l3) & !15;
                let mut off = 16usize;
                while off < common {
                    let y0 = _mm_shuffle_epi8(_mm_loadu_si128(p0.add(off) as *const __m128i), rev);
                    let y1 = _mm_shuffle_epi8(_mm_loadu_si128(p1.add(off) as *const __m128i), rev);
                    let y2 = _mm_shuffle_epi8(_mm_loadu_si128(p2.add(off) as *const __m128i), rev);
                    let y3 = _mm_shuffle_epi8(_mm_loadu_si128(p3.add(off) as *const __m128i), rev);
                    x0 = fold16(x0, y0, k16);
                    x1 = fold16(x1, y1, k16);
                    x2 = fold16(x2, y2, k16);
                    x3 = fold16(x3, y3, k16);
                    off += 16;
                }
                let finish = |mut x: __m128i, p: *const u8, l: usize| -> __m128i {
                    let mut o = common;
                    while o + 16 <= l {
                        let y = _mm_shuffle_epi8(_mm_loadu_si128(p.add(o) as *const __m128i), rev);
                        x = fold16(x, y, k16);
                        o += 16;
                    }
                    let rem = l - o;
                    if rem > 0 {
                        x = fold_tail_1_15(x, p.add(o), rem);
                    }
                    x
                };
                x0 = finish(x0, p0, l0);
                x1 = finish(x1, p1, l1);
                x2 = finish(x2, p2, l2);
                x3 = finish(x3, p3, l3);
                acc0 = _mm_xor_si128(acc0, weight_poly_128(x0, d0));
                acc1 = _mm_xor_si128(acc1, weight_poly_128(x1, d1));
                acc2 = _mm_xor_si128(acc2, weight_poly_128(x2, d2));
                acc3 = _mm_xor_si128(acc3, weight_poly_128(x3, d3));
            } else {
                acc0 = _mm_xor_si128(acc0, eval_one_weighted(p0, l0, d0));
                acc1 = _mm_xor_si128(acc1, eval_one_weighted(p1, l1, d1));
                acc2 = _mm_xor_si128(acc2, eval_one_weighted(p2, l2, d2));
                acc3 = _mm_xor_si128(acc3, eval_one_weighted(p3, l3, d3));
            }
            i += 4;
        }
        while i < m {
            let idx = order[i] as usize;
            let o = offsets[idx] as usize;
            let l = offsets[idx + 1] as usize - o;
            rem_bytes -= l;
            acc0 = _mm_xor_si128(acc0, eval_one_weighted(base.add(o), l, rem_bytes));
            i += 1;
        }
        debug_assert_eq!(rem_bytes, 0);
        let total = _mm_xor_si128(_mm_xor_si128(acc0, acc1), _mm_xor_si128(acc2, acc3));
        let crc0 = barrett_reduce_128(total);
        let init = gf_mul_mod_clmul(!0u32, xpow_bytes_fast(total_len));
        !(crc0 ^ init)
    }

    /// Zero-output-read collective composition of pre-placement 32-bit piece digests `digests[i]`.
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    pub unsafe fn compose_digests_logical(
        digests: &[u32],
        lens: &[u32],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        let mut acc0 = _mm_setzero_si128();
        let mut acc1 = _mm_setzero_si128();
        let mut acc2 = _mm_setzero_si128();
        let mut acc3 = _mm_setzero_si128();
        let mut rem = total_len;

        let step = |c: u32, d: usize| -> __m128i {
            let d0 = d & POW_STRIDE_MASK;
            let d1 = d >> POW_STRIDE_BITS;
            let vc = _mm_cvtsi64_si128(c as i64);
            let lo = _mm_cvtsi64_si128(POW_LO_PURE[d0] as i64);
            if d1 == 0 {
                _mm_clmulepi64_si128(vc, lo, 0x00)
            } else {
                let hi_val = if d1 < POW_HI_LEN {
                    POW_HI[d1] as i64
                } else {
                    xpow_bytes_const(d1 << POW_STRIDE_BITS) as i64
                };
                let w = _mm_clmulepi64_si128(lo, _mm_cvtsi64_si128(hi_val), 0x00);
                _mm_clmulepi64_si128(vc, w, 0x00)
            }
        };

        let m = order.len();
        let mut i = 0;
        while i + 4 <= m {
            let k0 = order[i] as usize;
            let k1 = order[i + 1] as usize;
            let k2 = order[i + 2] as usize;
            let k3 = order[i + 3] as usize;
            let d0 = rem - lens[k0] as usize;
            let d1 = d0 - lens[k1] as usize;
            let d2 = d1 - lens[k2] as usize;
            let d3 = d2 - lens[k3] as usize;
            rem = d3;
            acc0 = _mm_xor_si128(acc0, step(digests[k0], d0));
            acc1 = _mm_xor_si128(acc1, step(digests[k1], d1));
            acc2 = _mm_xor_si128(acc2, step(digests[k2], d2));
            acc3 = _mm_xor_si128(acc3, step(digests[k3], d3));
            i += 4;
        }
        while i < m {
            let k = order[i] as usize;
            rem -= lens[k] as usize;
            acc0 = _mm_xor_si128(acc0, step(digests[k], rem));
            i += 1;
        }
        debug_assert_eq!(rem, 0);
        let total = _mm_xor_si128(_mm_xor_si128(acc0, acc1), _mm_xor_si128(acc2, acc3));
        let crc0 = barrett_reduce_128(total);
        let init = gf_mul_mod_clmul(!0u32, xpow_bytes_fast(total_len));
        !(crc0 ^ init)
    }

    /// Physical-order pre-placement piece digesting.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn digest_pieces_physical(
        buf: &[u8],
        offsets: &[u32],
        digests_out: &mut Vec<u32>,
        lens_out: &mut Vec<u32>,
    ) {
        let m = offsets.len() - 1;
        digests_out.clear();
        lens_out.clear();
        digests_out.reserve(m);
        lens_out.reserve(m);
        let base = buf.as_ptr();
        for i in 0..m {
            let o = offsets[i] as usize;
            let l = offsets[i + 1] as usize - o;
            let c = piece_crc0_clmul(base.add(o), l);
            digests_out.push(c);
            lens_out.push(l as u32);
        }
    }
}

/// Helper: compute `suffix_dists[phys_idx]` from logical `order` and physical `offsets`,
/// using software prefetching 24 steps ahead to overlap L2/L3 random misses (MLP).
/// Charged in full inside every physical-order collective verification arm.
pub fn compute_suffix_dists(offsets: &[u32], order: &[u32], out: &mut Vec<u32>) -> usize {
    let m = order.len();
    out.resize(m, 0);
    let mut acc = 0u32;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
        const PF: usize = 24;
        let off_ptr = offsets.as_ptr();
        let out_ptr = out.as_mut_ptr();
        let mut k = m;
        while k > PF {
            k -= 1;
            let pf_p = order[k - PF] as usize;
            // SAFETY: `pf_p < m`, so `pf_p` is in-bounds of `offsets` (len m+1) and `out` (len m).
            unsafe {
                _mm_prefetch(off_ptr.add(pf_p) as *const i8, _MM_HINT_T0);
                _mm_prefetch(out_ptr.add(pf_p) as *const i8, _MM_HINT_T0);
            }
            let p = order[k] as usize;
            out[p] = acc;
            acc += offsets[p + 1] - offsets[p];
        }
        while k > 0 {
            k -= 1;
            let p = order[k] as usize;
            out[p] = acc;
            acc += offsets[p + 1] - offsets[p];
        }
        return acc as usize;
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        for &idx in order.iter().rev() {
            let p = idx as usize;
            out[p] = acc;
            acc += offsets[p + 1] - offsets[p];
        }
        acc as usize
    }
}

// ============================================================================
// Exhaustive unit tests
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    fn ref_crc0(data: &[u8]) -> u32 {
        let mut s = 0u32;
        for &b in data {
            s = (s << 8) ^ T0[((s >> 24) as u8 ^ b) as usize];
        }
        s
    }

    fn ref_crc32(data: &[u8]) -> u32 {
        let mut s = !0u32;
        for &b in data {
            s = (s << 8) ^ T0[((s >> 24) as u8 ^ b) as usize];
        }
        !s
    }

    #[test]
    fn exhaustive_rle1_run_poly_all_65536() {
        let mut buf = [0u8; 255];
        for byte in 0..=255u8 {
            buf.fill(byte);
            let mut running = 0u32;
            for count in 0..=255u8 {
                if count > 0 {
                    running = (running << 8) ^ T0[((running >> 24) as u8 ^ byte) as usize];
                }
                assert_eq!(rle1_run_crc0_scalar(byte, count), running);
                #[cfg(target_arch = "x86_64")]
                if simd::has_clmul() {
                    let got = unsafe { simd::rle1_run_crc0_clmul(byte, count) };
                    assert_eq!(got, running);
                }
            }
        }
    }

    #[test]
    fn barrett_and_piece_crc0_lengths_0_to_512() {
        assert_eq!(ref_crc32(b"123456789"), 0xFC89_1918);
        assert_eq!(finalize_crc0(ref_crc0(b"123456789"), 9), 0xFC89_1918);

        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut data = vec![0u8; 600];
        for b in &mut data[..550] {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        #[cfg(target_arch = "x86_64")]
        if simd::has_clmul() {
            for off in 0..16 {
                for len in 0..=512 {
                    let slice = &data[off..off + len];
                    let want = ref_crc0(slice);
                    let got = unsafe { simd::piece_crc0_clmul(slice.as_ptr(), len) };
                    assert_eq!(got, want, "piece_crc0 off={off} len={len}");
                    let got_safe = unsafe { simd::slice_crc0_clmul_safe(slice) };
                    assert_eq!(got_safe, want, "slice_crc0_safe off={off} len={len}");
                }
            }
        }
    }

    #[test]
    fn vertical_collective_and_corruption_fidelity() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut draw = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let shifter = WeightedShifter::new();

        for trial in 0..250 {
            let num_pieces = (draw() % 70) as usize + 1;
            let mut logical_pieces: Vec<Vec<u8>> = Vec::with_capacity(num_pieces);
            for _ in 0..num_pieces {
                let mode = draw() % 6;
                let len = match mode {
                    0 => 0,
                    1 => (draw() % 8) as usize + 1,
                    2 => (draw() % 16) as usize + 1,
                    3 => (draw() % 48) as usize + 16,
                    4 => (draw() % 96) as usize + 64,
                    _ => (draw() % 512) as usize + 128,
                };
                let mut p = vec![0u8; len];
                for b in &mut p {
                    *b = draw() as u8;
                }
                logical_pieces.push(p);
            }
            let flat: Vec<u8> = logical_pieces.iter().flatten().copied().collect();
            let want = ref_crc32(&flat);

            let mut phys_of_log: Vec<usize> = (0..num_pieces).collect();
            for k in (1..num_pieces).rev() {
                let j = (draw() as usize) % (k + 1);
                phys_of_log.swap(k, j);
            }
            let mut log_of_phys = vec![0usize; num_pieces];
            for (l, &p) in phys_of_log.iter().enumerate() {
                log_of_phys[p] = l;
            }
            let mut phys_buf = Vec::with_capacity(flat.len() + 32);
            let mut offsets = Vec::with_capacity(num_pieces + 1);
            offsets.push(0u32);
            for &l in &log_of_phys {
                phys_buf.extend_from_slice(&logical_pieces[l]);
                offsets.push(phys_buf.len() as u32);
            }
            phys_buf.resize(phys_buf.len() + 32, 0xAA);
            let order: Vec<u32> = phys_of_log.iter().map(|&p| p as u32).collect();
            let mut suffix_dists = Vec::new();
            let total_len = compute_suffix_dists(&offsets, &order, &mut suffix_dists);
            assert_eq!(total_len, flat.len());

            let log_digests: Vec<(u32, u32)> = logical_pieces
                .iter()
                .map(|p| (ref_crc0(p), p.len() as u32))
                .collect();
            assert_eq!(shifter.combine_logical(&log_digests), want);

            #[cfg(target_arch = "x86_64")]
            if simd::has_clmul() {
                let got_phys = unsafe {
                    simd::vertical_collective_crc_physical(&phys_buf, &offsets, &suffix_dists, total_len)
                };
                assert_eq!(got_phys, want, "vertical physical trial={trial}");
                let got_log = unsafe {
                    simd::vertical_collective_crc_logical(&phys_buf, &offsets, &order, total_len)
                };
                assert_eq!(got_log, want, "vertical logical trial={trial}");

                let mut digests = Vec::new();
                let mut lens = Vec::new();
                unsafe {
                    simd::digest_pieces_physical(&phys_buf, &offsets, &mut digests, &mut lens);
                }
                let got_comp =
                    unsafe { simd::compose_digests_logical(&digests, &lens, &order, total_len) };
                assert_eq!(got_comp, want, "compose digests trial={trial}");

                if total_len > 0 {
                    let flip_pos = (draw() as usize) % total_len;
                    phys_buf[flip_pos] ^= 1u8 << ((draw() % 8) as u8);
                    let bad_phys = unsafe {
                        simd::vertical_collective_crc_physical(
                            &phys_buf,
                            &offsets,
                            &suffix_dists,
                            total_len,
                        )
                    };
                    let bad_log = unsafe {
                        simd::vertical_collective_crc_logical(&phys_buf, &offsets, &order, total_len)
                    };
                    assert_ne!(bad_phys, want);
                    assert_eq!(bad_phys, bad_log);
                }
            }
        }
    }

    #[test]
    fn large_distance_over_2mib_fallback() {
        let n = 2_200_000usize;
        let mut buf = vec![0u8; n + 32];
        for (i, b) in buf[..n].iter_mut().enumerate() {
            *b = ((i.wrapping_mul(37) ^ (i >> 5)) & 0xff) as u8;
        }
        let want = ref_crc32(&buf[..n]);
        let offsets = vec![0u32, 5, 13, 1000, 1_100_000, n as u32];
        let order = vec![0u32, 1, 2, 3, 4];
        let mut suffix_dists = Vec::new();
        let total = compute_suffix_dists(&offsets, &order, &mut suffix_dists);
        assert_eq!(total, n);
        assert!(suffix_dists[0] as usize >= POW_HI_LEN * POW_STRIDE);
        #[cfg(target_arch = "x86_64")]
        if simd::has_clmul() {
            let got_p = unsafe {
                simd::vertical_collective_crc_physical(&buf, &offsets, &suffix_dists, total)
            };
            let got_l =
                unsafe { simd::vertical_collective_crc_logical(&buf, &offsets, &order, total) };
            assert_eq!(got_p, want);
            assert_eq!(got_l, want);
        }
    }
}
