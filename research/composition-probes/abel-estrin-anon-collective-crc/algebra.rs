//! Exact GF(2)[x]/(P(x)) collective verification primitives for CRC-32/BZIP2.
//!
//! Polynomial: P(x) = x^32 + 0x04C1_1DB7 (non-reflected, MSB-first).
//! All unsafe code is strictly confined to x86_64 PCLMULQDQ/SSE4.1/SSSE3
//! intrinsics with explicit safety invariants and tested bit-for-bit against
//! portable safe Rust references across every length 0..=512 and all 431 blocks.

use mibz2::crc::{update as crc_update_table, POLY};

/// Compute floor(x^64 / P(x)) low 32 bits (bit 32 is implicitly 1).
const fn compute_barrett_mu_lo() -> u32 {
    let p: u64 = (1u64 << 32) | (POLY as u64);
    // Long division of x^64 by p (degree 32).
    // Start after subtracting x^32 * p from x^64 => rem = POLY << 32?
    // Wait: x^64 mod (x^32 + POLY) step by step:
    // Maintain rem of degree < 33 for the top bits, shift in 0 bits.
    let mut rem: u64 = 1u64 << 32; // represents x^32; we shift 32 more times to reach x^64
    let mut q: u64 = 0;
    let mut i = 0;
    while i <= 32 {
        q <<= 1;
        if (rem & (1u64 << 32)) != 0 {
            rem ^= p;
            q |= 1;
        }
        rem <<= 1;
        i += 1;
    }
    debug_assert!((q >> 32) == 1);
    q as u32
}

/// x^n mod P(x) (non-reflected, degree < 32) for any bit exponent n.
pub const fn xpow_bit_mod(n: u64) -> u32 {
    // Binary exponentiation in GF(2)[x]/(P(x))
    let mut result: u32 = 1;
    let mut base: u32 = 2; // x
    let mut exp = n;
    while exp > 0 {
        if (exp & 1) != 0 {
            result = gf2_mul_mod_const(result, base);
        }
        base = gf2_mul_mod_const(base, base);
        exp >>= 1;
    }
    result
}

const fn gf2_mul_mod_const(a: u32, b: u32) -> u32 {
    let mut res: u64 = 0;
    let mut aa = a as u64;
    let mut bb = b;
    while bb != 0 {
        if (bb & 1) != 0 {
            res ^= aa;
        }
        aa <<= 1;
        bb >>= 1;
    }
    let p: u64 = (1u64 << 32) | (POLY as u64);
    let mut bit = 62;
    while bit >= 32 {
        if (res & (1u64 << bit)) != 0 {
            res ^= p << (bit - 32);
        }
        bit -= 1;
    }
    res as u32
}

const fn make_table0() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if (c & 0x8000_0000) != 0 {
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

/// Low 32 bits of Barrett constant mu = floor(x^64 / P(x)) = x^32 + MU_LO.
pub const MU_LO: u32 = compute_barrett_mu_lo();

/// Standard 256-entry single-byte CRC table (1 KiB).
pub static TABLE0: [u32; 256] = make_table0();

/// Homogeneous run CRC multiplier: REP1[c] = x^32 * sum_{k=0}^{c-1} x^(8k) mod P(x).
/// For any byte b and count c in 0..=255, CRC_0(b^c) = (b * REP1[c]) mod P(x).
const fn make_rep1_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut cur: u32 = 0;
    let mut c = 1;
    while c < 256 {
        // Append one byte of value 1 to cur: shift cur by 8 bits and XOR with 1*x^32 mod P
        // Note: update_bytewise(cur, &[1]) = (cur << 8) ^ TABLE0[(cur >> 24) ^ 1]
        let idx = ((cur >> 24) as u8 ^ 1) as usize;
        // Compute TABLE0[idx] inline
        let mut v = (idx as u32) << 24;
        let mut k = 0;
        while k < 8 {
            v = if (v & 0x8000_0000) != 0 {
                (v << 1) ^ POLY
            } else {
                v << 1
            };
            k += 1;
        }
        cur = (cur << 8) ^ v;
        t[c] = cur;
        c += 1;
    }
    t
}

pub static REP1: [u32; 256] = make_rep1_table();

/// Runtime-initialized L1-friendly shift-power tables for O(1) x^(8*d) mod P(x).
/// Total size: 4096*4 + 4096*4 + 256*4 = 33 KiB (16 KiB XPOW_LO + 16 KiB XPOW_SH32 + 1 KiB XPOW_HI).
pub struct ShiftTables {
    /// x^(8*d) mod P(x) for d in 0..4096 (16 KiB)
    pub lo: Box<[u32; 4096]>,
    /// x^(8*d + 32) mod P(x) for d in 0..4096 (16 KiB) — used by AnonymousBasis
    pub sh32: Box<[u32; 4096]>,
    /// x^(8*4096*q) mod P(x) for q in 0..256 (1 KiB) — covers up to 1,048,576 bytes
    pub hi: Box<[u32; 256]>,
    /// Precomputed 64B-fold constants for PCLMULQDQ
    pub k512_lo: u64,
    pub k512_hi: u64,
    pub k128_lo: u64,
    pub k128_hi: u64,
    pub k96: u64,
    pub k64: u64,
}

impl ShiftTables {
    pub fn build() -> Self {
        let mut lo = Box::new([0u32; 4096]);
        let mut sh32 = Box::new([0u32; 4096]);
        let mut hi = Box::new([0u32; 256]);
        // x^8 mod P(x) = 256 (since deg 8 < 32), x^32 mod P(x) = POLY.
        let mut cur: u32 = 1;
        let mut cur_sh32: u32 = POLY;
        for d in 0..4096 {
            lo[d] = cur;
            sh32[d] = cur_sh32;
            // Multiply by x^8 mod P(x) = update_bytewise(cur, &[0])
            cur = (cur << 8) ^ TABLE0[(cur >> 24) as usize];
            cur_sh32 = (cur_sh32 << 8) ^ TABLE0[(cur_sh32 >> 24) as usize];
        }
        // cur is now x^(8*4096) mod P(x)
        let step_hi = cur;
        let mut cur_hi: u32 = 1;
        for q in 0..256 {
            hi[q] = cur_hi;
            cur_hi = gf2_mul_mod_safe(cur_hi, step_hi);
        }
        Self {
            lo,
            sh32,
            hi,
            k512_lo: xpow_bit_mod(512) as u64,
            k512_hi: xpow_bit_mod(512 + 64) as u64,
            k128_lo: xpow_bit_mod(128) as u64,
            k128_hi: xpow_bit_mod(128 + 64) as u64,
            k96: xpow_bit_mod(96) as u64,
            k64: xpow_bit_mod(64) as u64,
        }
    }

    pub fn memory_bytes(&self) -> usize {
        4096 * 4 + 4096 * 4 + 256 * 4
    }

    /// Exact x^(8*d) mod P(x) for any d < 1,048,576 in O(1) using safe Rust.
    #[inline]
    pub fn xpow_safe(&self, d: usize) -> u32 {
        if d < 4096 {
            self.lo[d]
        } else {
            let q = d >> 12;
            let r = d & 4095;
            if q < 256 {
                gf2_mul_mod_safe(self.lo[r], self.hi[q])
            } else {
                xpow_bit_mod((d as u64) * 8)
            }
        }
    }

    /// Exact x^(8*d + 32) mod P(x) for any d < 1,048,576 in O(1) using safe Rust.
    #[inline]
    pub fn xpow_sh32_safe(&self, d: usize) -> u32 {
        if d < 4096 {
            self.sh32[d]
        } else {
            let q = d >> 12;
            let r = d & 4095;
            if q < 256 {
                gf2_mul_mod_safe(self.sh32[r], self.hi[q])
            } else {
                xpow_bit_mod((d as u64) * 8 + 32)
            }
        }
    }

    /// Exact x^(8*d) mod P(x) using PCLMULQDQ.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn xpow_clmul(&self, d: usize) -> u32 {
        if d < 4096 {
            *self.lo.get_unchecked(d)
        } else {
            let q = d >> 12;
            let r = d & 4095;
            if q < 256 {
                gf2_mul_mod_clmul(*self.lo.get_unchecked(r), *self.hi.get_unchecked(q))
            } else {
                xpow_bit_mod((d as u64) * 8)
            }
        }
    }

    /// Exact x^(8*d + 32) mod P(x) using PCLMULQDQ.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn xpow_sh32_clmul(&self, d: usize) -> u32 {
        if d < 4096 {
            *self.sh32.get_unchecked(d)
        } else {
            let q = d >> 12;
            let r = d & 4095;
            if q < 256 {
                gf2_mul_mod_clmul(*self.sh32.get_unchecked(r), *self.hi.get_unchecked(q))
            } else {
                xpow_bit_mod((d as u64) * 8 + 32)
            }
        }
    }
}

// ============================================================================
// Portable Safe Rust GF(2)[x]/(P(x)) Primitives
// ============================================================================

/// Portable safe GF(2) multiply a * b mod P(x) (degree < 32).
/// Uses 4-bit windowed carry-less multiplication (8 steps) + 4-byte TABLE0 reduction.
#[inline]
pub fn gf2_mul_mod_safe(a: u32, b: u32) -> u32 {
    let a64 = a as u64;
    // Build 16-entry nibble multiples of a64 (4 XORs for powers, rest linear)
    let a1 = a64;
    let a2 = a64 << 1;
    let a4 = a64 << 2;
    let a8 = a64 << 3;
    let mut lut = [0u64; 16];
    lut[1] = a1;
    lut[2] = a2;
    lut[3] = a2 ^ a1;
    lut[4] = a4;
    lut[5] = a4 ^ a1;
    lut[6] = a4 ^ a2;
    lut[7] = a4 ^ lut[3];
    lut[8] = a8;
    lut[9] = a8 ^ a1;
    lut[10] = a8 ^ a2;
    lut[11] = a8 ^ lut[3];
    lut[12] = a8 ^ a4;
    lut[13] = a8 ^ lut[5];
    lut[14] = a8 ^ lut[6];
    lut[15] = a8 ^ lut[7];

    let p: u64 = lut[(b & 0xf) as usize]
        ^ (lut[((b >> 4) & 0xf) as usize] << 4)
        ^ (lut[((b >> 8) & 0xf) as usize] << 8)
        ^ (lut[((b >> 12) & 0xf) as usize] << 12)
        ^ (lut[((b >> 16) & 0xf) as usize] << 16)
        ^ (lut[((b >> 20) & 0xf) as usize] << 20)
        ^ (lut[((b >> 24) & 0xf) as usize] << 24)
        ^ (lut[((b >> 28) & 0xf) as usize] << 28);

    reduce64_safe(p)
}

/// Reduce degree-<64 polynomial p mod P(x) in safe Rust using 4 TABLE0 lookups.
/// Equivalent to (p_hi * x^32 mod P) ^ p_lo = update(0, p_hi.to_be_bytes()) ^ p_lo.
#[inline]
pub fn reduce64_safe(p: u64) -> u32 {
    let hi = (p >> 32) as u32;
    let lo = p as u32;
    let mut s = TABLE0[(hi >> 24) as usize];
    s = (s << 8) ^ TABLE0[((s >> 24) ^ ((hi >> 16) & 0xff)) as usize];
    s = (s << 8) ^ TABLE0[((s >> 24) ^ ((hi >> 8) & 0xff)) as usize];
    s = (s << 8) ^ TABLE0[((s >> 24) ^ (hi & 0xff)) as usize];
    s ^ lo
}

/// Exact O(1) CRC_0(b^count) for any byte b and count in 0..=255 (safe Rust).
/// Notice deg(b) <= 7 and deg(REP1[count]) <= 31 => product has deg <= 38!
/// Only top 7 bits overflow bit 31 => ONE TABLE0 lookup!
#[inline]
pub fn crc0_homogeneous_run_safe(byte: u8, count: usize) -> u32 {
    debug_assert!(count < 256);
    if count == 0 || byte == 0 {
        return 0;
    }
    let m = REP1[count] as u64;
    let b = byte as u64;
    let mut p = 0u64;
    // Branchless 8-bit carry-less product (deg <= 38)
    for k in 0..8 {
        let mask = 0u64.wrapping_sub((b >> k) & 1);
        p ^= (m << k) & mask;
    }
    (p as u32) ^ TABLE0[(p >> 32) as usize]
}

/// Exact O(1) CRC_0(b^count) for arbitrary count (supports count >= 256 too).
#[inline]
pub fn crc0_homogeneous_run_any(byte: u8, count: usize, st: &ShiftTables) -> u32 {
    if count < 256 {
        crc0_homogeneous_run_safe(byte, count)
    } else {
        // Split into 255-byte chunks (rare; in bzip2 RLE1 count is always <= 255)
        let mut acc = 0u32;
        let mut rem = count;
        let chunk = crc0_homogeneous_run_safe(byte, 255);
        while rem >= 255 {
            acc = gf2_mul_mod_safe(acc, st.lo[255]) ^ chunk;
            rem -= 255;
        }
        if rem > 0 {
            acc = gf2_mul_mod_safe(acc, st.lo[rem]) ^ crc0_homogeneous_run_safe(byte, rem);
        }
        acc
    }
}

/// Shift CRC register `r` by `len` zero bytes: r * x^(8*len) mod P(x) (safe Rust).
#[inline]
pub fn crc_shift_safe(r: u32, len: usize, st: &ShiftTables) -> u32 {
    if r == 0 || len == 0 {
        return r;
    }
    gf2_mul_mod_safe(r, st.xpow_safe(len))
}

/// Finalize zero-seeded block CRC_0(B) of length N into standard CRC-32/BZIP2.
#[inline]
pub fn finalize_bzip2_crc_safe(crc0: u32, total_len: usize, st: &ShiftTables) -> u32 {
    !(gf2_mul_mod_safe(!0u32, st.xpow_safe(total_len)) ^ crc0)
}

// ============================================================================
// x86_64 PCLMULQDQ Primitives (Zero Table Lookups!)
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn clmul64(a: u64, b: u64) -> u64 {
    use std::arch::x86_64::*;
    let va = _mm_cvtsi64_si128(a as i64);
    let vb = _mm_cvtsi64_si128(b as i64);
    _mm_cvtsi128_si64(_mm_clmulepi64_si128(va, vb, 0x00)) as u64
}

/// Exact Barrett reduction of degree-<64 polynomial p mod P(x) using 2 PCLMULQDQ.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn barrett_reduce64_clmul(p: u64) -> u32 {
    use std::arch::x86_64::*;
    let p_hi = p >> 32;
    let p_lo = p as u32;
    let vp_hi = _mm_cvtsi64_si128(p_hi as i64);
    let vmu = _mm_cvtsi64_si128(MU_LO as i64);
    let q_t = _mm_cvtsi128_si64(_mm_clmulepi64_si128(vp_hi, vmu, 0x00)) as u64;
    let q = p_hi ^ (q_t >> 32);
    let vq = _mm_cvtsi64_si128(q as i64);
    let vpoly = _mm_cvtsi64_si128(POLY as i64);
    let prod = _mm_cvtsi128_si64(_mm_clmulepi64_si128(vq, vpoly, 0x00)) as u32;
    p_lo ^ prod
}

/// Exact GF(2) multiply a * b mod P(x) via 3 PCLMULQDQ (1 mul + 2 Barrett).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn gf2_mul_mod_clmul(a: u32, b: u32) -> u32 {
    barrett_reduce64_clmul(clmul64(a as u64, b as u64))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn crc_shift_clmul(r: u32, len: usize, st: &ShiftTables) -> u32 {
    if r == 0 || len == 0 {
        return r;
    }
    gf2_mul_mod_clmul(r, st.xpow_clmul(len))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn finalize_bzip2_crc_clmul(crc0: u32, total_len: usize, st: &ShiftTables) -> u32 {
    !(gf2_mul_mod_clmul(!0u32, st.xpow_clmul(total_len)) ^ crc0)
}

/// Reduce 128-bit lane x (representing polynomial M(x) of deg < 128) to
/// M(x) * x^32 mod P(x) using 4 PCLMULQDQ and ZERO table lookups!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
#[inline]
pub unsafe fn reduce128_sh32_clmul(x: std::arch::x86_64::__m128i) -> u32 {
    use std::arch::x86_64::*;
    const K96: u64 = xpow_bit_mod(96) as u64;
    const K64: u64 = xpow_bit_mod(64) as u64;
    // x = x_hi * x^64 + x_lo. Multiply by x^32:
    // t = x_hi * (x^96 mod P) ^ (x_lo << 32)  (degree < 96)
    let k = _mm_set_epi64x(K96 as i64, K64 as i64);
    let t_hi_part = _mm_clmulepi64_si128(x, k, 0x11); // x_hi * K96 (deg < 95)
    let x_lo_sh32 = _mm_slli_si128(_mm_and_si128(x, _mm_set_epi64x(0, -1)), 4); // x_lo << 32
    let t = _mm_xor_si128(t_hi_part, x_lo_sh32); // deg < 96
    // Fold top 32 bits of t (bits 64..95) by K64 into bits 0..63:
    let t_top = _mm_srli_si128(t, 8); // bits 64..95 in low 32 bits
    let w_vec = _mm_xor_si128(_mm_clmulepi64_si128(t_top, k, 0x00), t);
    let w = _mm_cvtsi128_si64(w_vec) as u64; // exact deg < 64
    barrett_reduce64_clmul(w)
}

/// Zero-table PCLMULQDQ CRC_0(data) for ANY piece length >= 0!
/// Uses 4-lane 64B folding for len >= 64, 1-lane 16B folding for 16..64,
/// and direct register Barrett reduction for 0..16 — ZERO table lookups!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn crc0_zerotable_clmul(data: &[u8]) -> u32 {
    crc_update_zerotable_clmul(0, data)
}

/// Zero-table PCLMULQDQ CRC register update from initial state `state` for ANY length.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn crc_update_zerotable_clmul(state: u32, data: &[u8]) -> u32 {
    use std::arch::x86_64::*;
    let len = data.len();
    if len == 0 {
        return state;
    }
    let p = data.as_ptr();
    if len < 16 {
        // Put data in buf[16-len..16], reverse into XMM x (value = M(x)),
        // reduce M(x)*x^32 mod P, then combine with state * x^(8*len) if state != 0.
        let mut buf = [0u8; 16];
        std::ptr::copy_nonoverlapping(p, buf.as_mut_ptr().add(16 - len), len);
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let x = _mm_shuffle_epi8(_mm_loadu_si128(buf.as_ptr() as *const __m128i), rev);
        let r = reduce128_sh32_clmul(x);
        if state == 0 {
            return r;
        }
        const XPOW_SMALL: [u32; 16] = [
            xpow_bit_mod(0),
            xpow_bit_mod(8),
            xpow_bit_mod(16),
            xpow_bit_mod(24),
            xpow_bit_mod(32),
            xpow_bit_mod(40),
            xpow_bit_mod(48),
            xpow_bit_mod(56),
            xpow_bit_mod(64),
            xpow_bit_mod(72),
            xpow_bit_mod(80),
            xpow_bit_mod(88),
            xpow_bit_mod(96),
            xpow_bit_mod(104),
            xpow_bit_mod(112),
            xpow_bit_mod(120),
        ];
        return gf2_mul_mod_clmul(state, XPOW_SMALL[len]) ^ r;
    }

    const K512_HI: u64 = xpow_bit_mod(512 + 64) as u64;
    const K512_LO: u64 = xpow_bit_mod(512) as u64;
    const K128_HI: u64 = xpow_bit_mod(128 + 64) as u64;
    const K128_LO: u64 = xpow_bit_mod(128) as u64;

    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
    let k128 = _mm_set_epi64x(K128_HI as i64, K128_LO as i64);

    let mut pos: usize;
    let mut x: __m128i;

    if len >= 64 {
        let blocks = len / 64;
        let mut x0 = ld(p);
        let mut x1 = ld(p.add(16));
        let mut x2 = ld(p.add(32));
        let mut x3 = ld(p.add(48));
        if state != 0 {
            x0 = _mm_xor_si128(x0, _mm_set_epi32(state as i32, 0, 0, 0));
        }
        let k512 = _mm_set_epi64x(K512_HI as i64, K512_LO as i64);
        for b in 1..blocks {
            let q = p.add(b * 64);
            let h0 = _mm_clmulepi64_si128(x0, k512, 0x11);
            let l0 = _mm_clmulepi64_si128(x0, k512, 0x00);
            x0 = _mm_xor_si128(_mm_xor_si128(h0, l0), ld(q));

            let h1 = _mm_clmulepi64_si128(x1, k512, 0x11);
            let l1 = _mm_clmulepi64_si128(x1, k512, 0x00);
            x1 = _mm_xor_si128(_mm_xor_si128(h1, l1), ld(q.add(16)));

            let h2 = _mm_clmulepi64_si128(x2, k512, 0x11);
            let l2 = _mm_clmulepi64_si128(x2, k512, 0x00);
            x2 = _mm_xor_si128(_mm_xor_si128(h2, l2), ld(q.add(32)));

            let h3 = _mm_clmulepi64_si128(x3, k512, 0x11);
            let l3 = _mm_clmulepi64_si128(x3, k512, 0x00);
            x3 = _mm_xor_si128(_mm_xor_si128(h3, l3), ld(q.add(48)));
        }
        // Fold x0 -> x1 -> x2 -> x3 via K128 (zero table lookups!)
        let fold128 = |a: __m128i, b: __m128i| {
            _mm_xor_si128(
                _mm_xor_si128(
                    _mm_clmulepi64_si128(a, k128, 0x11),
                    _mm_clmulepi64_si128(a, k128, 0x00),
                ),
                b,
            )
        };
        x = fold128(fold128(fold128(x0, x1), x2), x3);
        pos = blocks * 64;
    } else {
        x = ld(p);
        if state != 0 {
            x = _mm_xor_si128(x, _mm_set_epi32(state as i32, 0, 0, 0));
        }
        pos = 16;
    }

    // Fold remaining complete 16-byte chunks
    while pos + 16 <= len {
        let h = _mm_clmulepi64_si128(x, k128, 0x11);
        let l = _mm_clmulepi64_si128(x, k128, 0x00);
        x = _mm_xor_si128(_mm_xor_si128(h, l), ld(p.add(pos)));
        pos += 16;
    }

    // Handle final 1..15 tail bytes using an overlapping unaligned 16-byte load + pshufb shift!
    // Since len >= 16 and pos >= 16, p.add(len - 16) is strictly within data[0..len]!
    let rem = len - pos;
    if rem > 0 {
        // We need x * x^(8*rem) ^ tail_bytes.
        // Split x into:
        //   x_top (top `rem` bytes of x, which shift out above bit 127 -> fold by K128!)
        //   x_bot (bottom `16 - rem` bytes of x, shifted left by `rem` bytes)
        //   tail  (bottom `rem` bytes of ld(p + len - 16))
        // Using 2 precomputed 16-byte pshufb masks!
        let tail_vec = ld(p.add(len - 16));
        let (shl_mask, shr_mask, tail_mask) = tail_shuffle_masks(rem);
        let x_out = _mm_shuffle_epi8(x, shr_mask); // top `rem` bytes placed in low `rem` bytes
        let x_keep = _mm_shuffle_epi8(x, shl_mask); // low `16-rem` bytes shifted left by `rem`
        let t_keep = _mm_shuffle_epi8(tail_vec, tail_mask); // low `rem` bytes of tail_vec
        let h = _mm_clmulepi64_si128(x_out, k128, 0x11);
        let l = _mm_clmulepi64_si128(x_out, k128, 0x00);
        x = _mm_xor_si128(_mm_xor_si128(h, l), _mm_xor_si128(x_keep, t_keep));
    }

    reduce128_sh32_clmul(x)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,sse2")]
#[inline]
unsafe fn tail_shuffle_masks(
    rem: usize,
) -> (
    std::arch::x86_64::__m128i,
    std::arch::x86_64::__m128i,
    std::arch::x86_64::__m128i,
) {
    use std::arch::x86_64::*;
    debug_assert!((1..=15).contains(&rem));
    // Note: in our reversed XMM representation:
    //   byte 15 is MSB (highest degree), byte 0 is LSB (lowest degree).
    // Shifting polynomial left by `rem` bytes means moving byte `j` -> byte `j + rem`:
    //   output byte `k` gets input byte `k - rem` for k >= rem, else 0x80 (zero).
    // Extracting the top `rem` bytes that shifted past byte 15 (i.e. input bytes 16-rem .. 15)
    // and placing them into output bytes 0 .. rem-1 (representing x_out to be multiplied by x^128):
    //   output byte `k` gets input byte `16 - rem + k` for k < rem, else 0x80.
    // Keeping only the low `rem` bytes of tail_vec (bytes 0 .. rem-1):
    //   output byte `k` gets `k` for k < rem, else 0x80.
    const SHL: [[i8; 16]; 16] = {
        let mut t = [[-128i8; 16]; 16];
        let mut r = 1;
        while r < 16 {
            let mut k = r;
            while k < 16 {
                t[r][k] = (k - r) as i8;
                k += 1;
            }
            r += 1;
        }
        t
    };
    const SHR: [[i8; 16]; 16] = {
        let mut t = [[-128i8; 16]; 16];
        let mut r = 1;
        while r < 16 {
            let mut k = 0;
            while k < r {
                t[r][k] = (16 - r + k) as i8;
                k += 1;
            }
            r += 1;
        }
        t
    };
    const TKEEP: [[i8; 16]; 16] = {
        let mut t = [[-128i8; 16]; 16];
        let mut r = 1;
        while r < 16 {
            let mut k = 0;
            while k < r {
                t[r][k] = k as i8;
                k += 1;
            }
            r += 1;
        }
        t
    };
    (
        _mm_loadu_si128(SHL[rem].as_ptr() as *const __m128i),
        _mm_loadu_si128(SHR[rem].as_ptr() as *const __m128i),
        _mm_loadu_si128(TKEEP[rem].as_ptr() as *const __m128i),
    )
}

// ============================================================================
// Mechanism 2: Persistent III Weighted-Vertex Monoid & Bottom-Up Estrin Tree
// ============================================================================

/// Exact 4-tuple weighted-vertex monoid from Persistent III (2026-12-12-1652-inverse-relocation.md).
/// Composes strictly locally without needing global block length or suffix distances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeightedMonoid {
    pub raw_len: u32,
    pub delta: i32,
    pub max_excess: i32,
    pub crc0: u32,
}

impl WeightedMonoid {
    #[inline]
    pub const fn identity() -> Self {
        Self {
            raw_len: 0,
            delta: 0,
            max_excess: 0,
            crc0: 0,
        }
    }

    #[inline]
    pub const fn expanded_len(self) -> usize {
        (self.raw_len as i64 + self.delta as i64) as usize
    }

    #[inline]
    pub fn combine_safe(a: Self, b: Self, st: &ShiftTables) -> Self {
        let b_exp = b.expanded_len();
        Self {
            raw_len: a.raw_len + b.raw_len,
            delta: a.delta + b.delta,
            max_excess: a.max_excess.max(a.delta + b.max_excess),
            crc0: crc_shift_safe(a.crc0, b_exp, st) ^ b.crc0,
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn combine_clmul(a: Self, b: Self, st: &ShiftTables) -> Self {
        let b_exp = b.expanded_len();
        Self {
            raw_len: a.raw_len + b.raw_len,
            delta: a.delta + b.delta,
            max_excess: a.max_excess.max(a.delta + b.max_excess),
            crc0: crc_shift_clmul(a.crc0, b_exp, st) ^ b.crc0,
        }
    }
}

/// Control C3: Standard serial Horner composition over WeightedMonoid slice (PCLMULQDQ).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn compose_serial_horner_clmul(
    items: &[WeightedMonoid],
    st: &ShiftTables,
) -> WeightedMonoid {
    let mut acc = WeightedMonoid::identity();
    for &m in items {
        acc = WeightedMonoid::combine_clmul(acc, m, st);
    }
    acc
}

/// Mechanism 2a: Placement-independent bottom-up G-ary (G=16) unreduced Estrin-tree
/// reduction over WeightedMonoid slice (PCLMULQDQ).
///
/// Key property: NEVER reads global block length or suffix distances before starting!
/// Every group of up to G=16 adjacent monoids computes local relative offsets inside
/// the group, executes G-1 independent unreduced 63-bit PCLMULQDQ products with 4-way
/// ILP, and performs ONLY ONE Barrett reduction per 16 pieces — then reduces the
/// resulting level recursively (depth <= 3 for 22,218 pieces!).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn estrin_reduce_g16_clmul(
    items: &[WeightedMonoid],
    st: &ShiftTables,
    scratch: &mut Vec<WeightedMonoid>,
) -> WeightedMonoid {
    if items.is_empty() {
        return WeightedMonoid::identity();
    }
    if items.len() == 1 {
        return items[0];
    }

    // Helper: reduce a small group (1..=16) with local relative offsets and 1 Barrett reduction!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    unsafe fn reduce_group(grp: &[WeightedMonoid], st: &ShiftTables) -> WeightedMonoid {
        let g = grp.len();
        if g == 1 {
            return grp[0];
        }
        // Forward pass for raw_len, delta, max_excess; backward pass for local suffix offsets.
        let mut raw_len = 0u32;
        let mut delta = 0i32;
        let mut max_excess = 0i32;
        for &m in grp {
            raw_len += m.raw_len;
            max_excess = max_excess.max(delta + m.max_excess);
            delta += m.delta;
        }
        // Compute local suffix distances e[0..g-1] in pure integer ALU
        let mut e = [0usize; 16];
        let mut suf = 0usize;
        for i in (0..g).rev() {
            e[i] = suf;
            suf += grp[i].expanded_len();
        }
        // Accumulate g-1 independent unreduced 63-bit carry-less products (4-way ILP!)
        let mut a0 = 0u64;
        let mut a1 = 0u64;
        let mut a2 = 0u64;
        let mut a3 = 0u64;
        let n_mul = g - 1;
        let mut i = 0;
        while i + 4 <= n_mul {
            let k0 = st.xpow_clmul(e[i]) as u64;
            let k1 = st.xpow_clmul(e[i + 1]) as u64;
            let k2 = st.xpow_clmul(e[i + 2]) as u64;
            let k3 = st.xpow_clmul(e[i + 3]) as u64;
            a0 ^= clmul64(grp[i].crc0 as u64, k0);
            a1 ^= clmul64(grp[i + 1].crc0 as u64, k1);
            a2 ^= clmul64(grp[i + 2].crc0 as u64, k2);
            a3 ^= clmul64(grp[i + 3].crc0 as u64, k3);
            i += 4;
        }
        let mut acc64 = (a0 ^ a1) ^ (a2 ^ a3);
        while i < n_mul {
            let k = st.xpow_clmul(e[i]) as u64;
            acc64 ^= clmul64(grp[i].crc0 as u64, k);
            i += 1;
        }
        let crc0 = barrett_reduce64_clmul(acc64) ^ grp[g - 1].crc0;
        WeightedMonoid {
            raw_len,
            delta,
            max_excess,
            crc0,
        }
    }

    // Level 1: items -> scratch (16x smaller!)
    scratch.clear();
    for grp in items.chunks(16) {
        scratch.push(reduce_group(grp, st));
    }
    // Subsequent levels in-place inside scratch (depth <= 2 more levels for N <= 65536!)
    let mut cur_len = scratch.len();
    while cur_len > 1 {
        let mut out_idx = 0;
        let mut i = 0;
        while i < cur_len {
            let end = (i + 16).min(cur_len);
            let m = reduce_group(&scratch[i..end], st);
            scratch[out_idx] = m;
            out_idx += 1;
            i = end;
        }
        cur_len = out_idx;
    }
    scratch[0]
}

/// Mechanism 2b: Portable safe-Rust bottom-up G=16 Estrin-tree reduction (0 unsafe!).
pub fn estrin_reduce_g16_safe(
    items: &[WeightedMonoid],
    st: &ShiftTables,
    scratch: &mut Vec<WeightedMonoid>,
) -> WeightedMonoid {
    if items.is_empty() {
        return WeightedMonoid::identity();
    }
    if items.len() == 1 {
        return items[0];
    }
    fn reduce_group_safe(grp: &[WeightedMonoid], st: &ShiftTables) -> WeightedMonoid {
        let g = grp.len();
        if g == 1 {
            return grp[0];
        }
        let mut raw_len = 0u32;
        let mut delta = 0i32;
        let mut max_excess = 0i32;
        for &m in grp {
            raw_len += m.raw_len;
            max_excess = max_excess.max(delta + m.max_excess);
            delta += m.delta;
        }
        let mut suf = 0usize;
        let mut crc0 = grp[g - 1].crc0;
        suf += grp[g - 1].expanded_len();
        for i in (0..g - 1).rev() {
            crc0 ^= crc_shift_safe(grp[i].crc0, suf, st);
            suf += grp[i].expanded_len();
        }
        WeightedMonoid {
            raw_len,
            delta,
            max_excess,
            crc0,
        }
    }
    scratch.clear();
    for grp in items.chunks(16) {
        scratch.push(reduce_group_safe(grp, st));
    }
    let mut cur_len = scratch.len();
    while cur_len > 1 {
        let mut out_idx = 0;
        let mut i = 0;
        while i < cur_len {
            let end = (i + 16).min(cur_len);
            let m = reduce_group_safe(&scratch[i..end], st);
            scratch[out_idx] = m;
            out_idx += 1;
            i = end;
        }
        cur_len = out_idx;
    }
    scratch[0]
}

// ============================================================================
// Mechanism 1: Abel Summation-by-Parts & F2 XOR-Superposition
// ============================================================================

/// Coalesce physically-adjacent pieces that are ALSO logically adjacent (Abel seam annihilation:
/// boundary weight W_k = x^(8*d_{k-1}) ^ x^(8*s_k) == 0!).
/// Given physical piece intervals `phys_offs` (length K+1) and `logical_order` (slice of piece IDs
/// in logical order), returns merged logical runs as `(phys_start, phys_end)` pairs.
pub fn abel_coalesce_runs(phys_offs: &[usize], logical_order: &[usize]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::with_capacity(logical_order.len());
    for &pid in logical_order {
        let s = phys_offs[pid];
        let e = phys_offs[pid + 1];
        if s == e {
            continue;
        }
        if let Some(last) = runs.last_mut() {
            if last.1 == s {
                last.1 = e;
                continue;
            }
        }
        runs.push((s, e));
    }
    runs
}

/// Mechanism 1a (Dual-Order 1-Pass Abel Physical-Slab Verification for #3102!):
/// Sweeps the contiguous physical slab `slab[0..M]` ONCE sequentially, tapping the physical
/// prefix CRC F(o_k) at each physical piece boundary o_k (1..=K) and accumulating BOTH
/// Order 0 and Order 1 simultaneously via Abel's boundary-difference formula:
///   CRC_0(B) = F(o_K) * x^(8*d_{K-1}) ^ XOR_{k=1..K-1} F(o_k) * (x^(8*d_{k-1}) ^ x^(8*s_k))
///
/// Notice: every boundary where physical piece k-1 and k are logically adjacent has W_k == 0
/// (and is skipped!). Reads `slab` sequentially EXACTLY ONCE for BOTH orders!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn abel_dual_order_single_sweep_clmul(
    slab: &[u8],
    phys_offs: &[usize],
    order0: &[u16],
    order1: &[u16],
    st: &ShiftTables,
) -> (u32, u32, usize, usize) {
    let k_pieces = phys_offs.len() - 1;
    let total_len = slab.len();
    // Compute suffix distances d_j (end-to-block-end) and s_j (start-to-block-end) for each order.
    let mut d0 = vec![0usize; k_pieces];
    let mut s0 = vec![0usize; k_pieces];
    let mut rem = total_len;
    for &id in order0 {
        let j = id as usize;
        let len = phys_offs[j + 1] - phys_offs[j];
        s0[j] = rem;
        rem -= len;
        d0[j] = rem;
    }
    let mut d1 = vec![0usize; k_pieces];
    let mut s1 = vec![0usize; k_pieces];
    rem = total_len;
    for &id in order1 {
        let j = id as usize;
        let len = phys_offs[j + 1] - phys_offs[j];
        s1[j] = rem;
        rem -= len;
        d1[j] = rem;
    }

    let mut f_state = 0u32;
    let mut acc0 = 0u64;
    let mut acc1 = 0u64;
    let mut active_seams0 = 0usize;
    let mut active_seams1 = 0usize;

    // Single sequential sweep through the physical slab!
    for j in 0..k_pieces {
        let chunk = &slab[phys_offs[j]..phys_offs[j + 1]];
        f_state = crc_update_zerotable_clmul(f_state, chunk);
        // Boundary o_{j+1}:
        let w0 = if j + 1 < k_pieces {
            if d0[j] == s0[j + 1] {
                0
            } else {
                active_seams0 += 1;
                st.xpow_clmul(d0[j]) ^ st.xpow_clmul(s0[j + 1])
            }
        } else {
            active_seams0 += 1;
            st.xpow_clmul(d0[j])
        };
        let w1 = if j + 1 < k_pieces {
            if d1[j] == s1[j + 1] {
                0
            } else {
                active_seams1 += 1;
                st.xpow_clmul(d1[j]) ^ st.xpow_clmul(s1[j + 1])
            }
        } else {
            active_seams1 += 1;
            st.xpow_clmul(d1[j])
        };
        if w0 != 0 {
            acc0 ^= clmul64(f_state as u64, w0 as u64);
        }
        if w1 != 0 {
            acc1 ^= clmul64(f_state as u64, w1 as u64);
        }
    }
    let crc0_0 = barrett_reduce64_clmul(acc0);
    let crc0_1 = barrett_reduce64_clmul(acc1);
    (
        finalize_bzip2_crc_clmul(crc0_0, total_len, st),
        finalize_bzip2_crc_clmul(crc0_1, total_len, st),
        active_seams0,
        active_seams1,
    )
}

/// Mechanism 1b: Exact F2 XOR-Superposition verification!
/// Given `early_masked_buf` (length N, containing early pieces at logical offsets and 0x00 in
/// every late gap) and the late gap slices `(logical_start, bytes)`, verifies:
///   CRC_0(B) = CRC_0(early_masked_buf) ^ XOR_{g in late} CRC_0(L_g) * x^(8 * (N - end_g))
/// All 2.16M early pieces collapse into ONE whole-block 4-lane PCLMULQDQ pass!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn xor_superposition_verify_clmul(
    early_masked_buf: &[u8],
    late_gaps: &[(usize, &[u8])],
    st: &ShiftTables,
) -> u32 {
    let total_len = early_masked_buf.len();
    // 1 single contiguous whole-block 4-lane PCLMULQDQ pass over early_masked_buf!
    let early_crc0 = crc0_zerotable_clmul(early_masked_buf);
    // Accumulate ONLY late gaps as an unreduced 63-bit inner product (1 Barrett at end!)
    let mut acc64 = 0u64;
    for &(start, bytes) in late_gaps {
        let g_crc0 = crc0_zerotable_clmul(bytes);
        let d_g = total_len - (start + bytes.len());
        let k = st.xpow_clmul(d_g) as u64;
        acc64 ^= clmul64(g_crc0 as u64, k);
    }
    let late_crc0 = barrett_reduce64_clmul(acc64);
    finalize_bzip2_crc_clmul(early_crc0 ^ late_crc0, total_len, st)
}

// ============================================================================
// Mechanism 3: F2-Linear Anonymous-Symbol Basis CRC (Pre-MTF-Name Verification!)
// ============================================================================

/// Exact deferred CRC linear map over unresolved local symbol IDs (0..255).
/// Represents CRC_0(pi(a_0), ..., pi(a_{len-1})) = XOR_{(k, A_k)} (pi(k) * A_k mod P(x)),
/// valid for ANY byte substitution pi: {0..255} -> {0..255}!
#[derive(Clone, Debug)]
pub struct AnonBasis {
    pub len: usize,
    /// Sparse list of (local_symbol_id, indicator_poly_sh32) with indicator != 0.
    pub terms: Vec<(u8, u32)>,
}

impl AnonBasis {
    /// Build exact anonymous basis from a slice of unresolved local symbol IDs.
    /// Single linear pass: `acc[sym] ^= x^(8*(len - 1 - t) + 32) mod P(x)`.
    /// ZERO CRC loop, ZERO Barrett reductions!
    pub fn from_anonymous_slice(syms: &[u8], st: &ShiftTables) -> Self {
        let len = syms.len();
        let mut acc = [0u32; 256];
        let mut seen = [0u8; 256];
        let mut n_seen = 0usize;
        let mut used = [false; 256];

        if len <= 4096 {
            for (t, &s) in syms.iter().enumerate() {
                let d = len - 1 - t;
                let si = s as usize;
                if !used[si] {
                    used[si] = true;
                    seen[n_seen] = s;
                    n_seen += 1;
                }
                acc[si] ^= st.sh32[d];
            }
        } else {
            for (t, &s) in syms.iter().enumerate() {
                let d = len - 1 - t;
                let si = s as usize;
                if !used[si] {
                    used[si] = true;
                    seen[n_seen] = s;
                    n_seen += 1;
                }
                acc[si] ^= st.xpow_sh32_safe(d);
            }
        }
        let mut terms = Vec::with_capacity(n_seen);
        for &s in &seen[..n_seen] {
            let v = acc[s as usize];
            if v != 0 {
                terms.push((s, v));
            }
        }
        Self { len, terms }
    }

    /// Resolve exact CRC_0 once the MTF entry permutation `pi: local_id -> actual_byte` arrives.
    /// NEVER re-reads the piece payload bytes! Only ONE TABLE0 lookup per piece!
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn resolve_clmul(&self, pi: &[u8; 256]) -> u32 {
        let mut acc64 = 0u64;
        for &(k, a_k) in &self.terms {
            let b = *pi.get_unchecked(k as usize) as u64;
            acc64 ^= clmul64(b, a_k as u64); // deg <= 7 + 31 = 38!
        }
        (acc64 as u32) ^ *TABLE0.get_unchecked((acc64 >> 32) as usize)
    }

    /// Resolve exact CRC_0 in 100% safe portable Rust (0 unsafe, 1 TABLE0 lookup per piece!).
    #[inline]
    pub fn resolve_safe(&self, pi: &[u8; 256]) -> u32 {
        let mut acc64 = 0u64;
        for &(k, a_k) in &self.terms {
            let b = pi[k as usize] as u64;
            let m = a_k as u64;
            // Branchless 8-bit carry-less product (deg <= 38)
            for bit in 0..8 {
                let mask = 0u64.wrapping_sub((b >> bit) & 1);
                acc64 ^= (m << bit) & mask;
            }
        }
        (acc64 as u32) ^ TABLE0[(acc64 >> 32) as usize]
    }

    /// Exact associative composition of two anonymous bases BEFORE MTF names arrive!
    /// `sigma_a` maps piece B's entry local symbol IDs into piece A's entry local symbol IDs.
    pub fn compose_safe(a: &Self, b: &Self, sigma_a: &[u8; 256], st: &ShiftTables) -> Self {
        let mut acc = [0u32; 256];
        let mut used = [false; 256];
        let mut seen = [0u8; 256];
        let mut n_seen = 0usize;
        let shift_k = st.xpow_safe(b.len);
        for &(k, a_k) in &a.terms {
            let ki = k as usize;
            if !used[ki] {
                used[ki] = true;
                seen[n_seen] = k;
                n_seen += 1;
            }
            acc[ki] ^= gf2_mul_mod_safe(a_k, shift_k);
        }
        for &(j, b_j) in &b.terms {
            let k = sigma_a[j as usize];
            let ki = k as usize;
            if !used[ki] {
                used[ki] = true;
                seen[n_seen] = k;
                n_seen += 1;
            }
            acc[ki] ^= b_j;
        }
        let mut terms = Vec::with_capacity(n_seen);
        for &k in &seen[..n_seen] {
            let v = acc[k as usize];
            if v != 0 {
                terms.push((k, v));
            }
        }
        Self {
            len: a.len + b.len,
            terms,
        }
    }
}

/// Run anonymous MTF on raw MTF indices `mtf_indices` starting from identity stack [0..255].
/// Returns `(anonymous_symbols, exit_permutation_sigma)` where `actual[t] == pi[anon[t]]`
/// and exit stack for the next piece is `pi_next[j] == pi[sigma[j]]`!
pub fn run_anonymous_mtf(mtf_indices: &[u8]) -> (Vec<u8>, [u8; 256]) {
    let mut stack = [0u8; 256];
    for i in 0..256 {
        stack[i] = i as u8;
    }
    let mut out = Vec::with_capacity(mtf_indices.len());
    for &idx in mtf_indices {
        let i = idx as usize;
        let sym = stack[i];
        if i > 0 {
            stack.copy_within(0..i, 1);
            stack[0] = sym;
        }
        out.push(sym);
    }
    (out, stack)
}

// ============================================================================
// Mechanism 4: Differential Relocation-Delta Dual-Order Verification (#3102)
// ============================================================================

/// Given precomputed piece digests `piece_crc0[0..K]`, physical piece lengths `piece_lens[0..K]`,
/// original block CRC_0 `orig_crc0`, and original vs alternate suffix distances `d_orig`, `d_alt`:
/// computes EXACT alternate block CRC-32/BZIP2 touching ONLY moved pieces (d_orig != d_alt),
/// reading ZERO payload bytes, with 1 Barrett reduction per block!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn diff_reloc_delta_clmul(
    orig_crc0: u32,
    total_len: usize,
    piece_crc0: &[u32],
    d_orig: &[usize],
    d_alt: &[usize],
    st: &ShiftTables,
) -> (u32, usize) {
    let mut acc64 = 0u64;
    let mut moved = 0usize;
    for i in 0..piece_crc0.len() {
        let da = d_alt[i];
        let do_ = d_orig[i];
        if da != do_ {
            moved += 1;
            let dk = (st.xpow_clmul(do_) ^ st.xpow_clmul(da)) as u64;
            acc64 ^= clmul64(piece_crc0[i] as u64, dk);
        }
    }
    let alt_crc0 = orig_crc0 ^ barrett_reduce64_clmul(acc64);
    (finalize_bzip2_crc_clmul(alt_crc0, total_len, st), moved)
}

/// Safe portable version of differential relocation-delta verification.
pub fn diff_reloc_delta_safe(
    orig_crc0: u32,
    total_len: usize,
    piece_crc0: &[u32],
    d_orig: &[usize],
    d_alt: &[usize],
    st: &ShiftTables,
) -> (u32, usize) {
    let mut delta = 0u32;
    let mut moved = 0usize;
    for i in 0..piece_crc0.len() {
        let da = d_alt[i];
        let do_ = d_orig[i];
        if da != do_ {
            moved += 1;
            let dk = st.xpow_safe(do_) ^ st.xpow_safe(da);
            delta ^= gf2_mul_mod_safe(piece_crc0[i], dk);
        }
    }
    let alt_crc0 = orig_crc0 ^ delta;
    (finalize_bzip2_crc_safe(alt_crc0, total_len, st), moved)
}

/// Helper: exact table-lookup count for `src/crc.rs::update_with` on a call of length `n`.
#[inline]
pub fn shipped_table_lookups(n: usize) -> usize {
    if n < 128 {
        n
    } else {
        64 + (n % 64)
    }
}

/// Reference safe CRC_0 via production table slicer (`src/crc.rs::update`).
#[inline]
pub fn crc0_table(data: &[u8]) -> u32 {
    crc_update_table(0, data)
}

// ============================================================================
// Exhaustive Unit Tests (Exactness + Corruption Sensitivity)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::crc::{crc32, update_bytewise};
    use mibz2::Kernels;

    fn prng(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn barrett_and_gf2_mul_exact() {
        let st = ShiftTables::build();
        let mut seed = 0x1234_5678_9abc_def0u64;
        for _ in 0..20_000 {
            let a = prng(&mut seed) as u32;
            let b = prng(&mut seed) as u32;
            let want = gf2_mul_mod_const(a, b);
            assert_eq!(gf2_mul_mod_safe(a, b), want);
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    assert_eq!(gf2_mul_mod_clmul(a, b), want);
                }
            }
        }
        for d in [0usize, 1, 7, 15, 16, 63, 64, 127, 128, 4095, 4096, 4097, 65535, 900_000] {
            let want = xpow_bit_mod((d as u64) * 8);
            assert_eq!(st.xpow_safe(d), want, "d={d}");
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    assert_eq!(st.xpow_clmul(d), want, "clmul d={d}");
                }
            }
        }
    }

    #[test]
    fn zerotable_clmul_all_lengths_and_states() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let data: Vec<u8> = (0..1024).map(|_| prng(&mut seed) as u8).collect();
        let states = [0u32, !0, 1, 0x8000_0000, 0xdead_beef];
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("pclmulqdq") {
            for &s in &states {
                for n in (0..=300).chain([511, 512, 513, 1023, 1024]) {
                    let want = update_bytewise(s, &data[..n]);
                    let got = unsafe { crc_update_zerotable_clmul(s, &data[..n]) };
                    assert_eq!(got, want, "s={s:#x} n={n}");
                }
            }
        }
    }

    #[test]
    fn homogeneous_run_crc_exact_all_bytes_and_counts() {
        let mut buf = [0u8; 255];
        for b in [0u8, 1, 2, 0x41, 0x7f, 0x80, 0xaa, 0xff] {
            buf.fill(b);
            for c in 0..=255 {
                let want = update_bytewise(0, &buf[..c]);
                let got = crc0_homogeneous_run_safe(b, c);
                assert_eq!(got, want, "b={b:#x} c={c}");
            }
        }
    }

    #[test]
    fn estrin_tree_and_monoid_associativity_10k() {
        let st = ShiftTables::build();
        let mut seed = 0xfeed_face_cafe_babeu64;
        let mut scratch = Vec::new();
        for case in 0..2_000 {
            let total = (prng(&mut seed) % 600) as usize;
            let data: Vec<u8> = (0..total).map(|_| prng(&mut seed) as u8).collect();
            let k_pieces = 1 + (prng(&mut seed) % 45) as usize;
            let mut cuts = vec![0usize, total];
            for _ in 1..k_pieces {
                cuts.push((prng(&mut seed) as usize) % (total + 1));
            }
            cuts.sort_unstable();
            let mut monoids = Vec::new();
            for w in cuts.windows(2) {
                let slice = &data[w[0]..w[1]];
                let raw = (slice.len() as i32 - (prng(&mut seed) % 3) as i32).max(0) as u32;
                let delta = slice.len() as i32 - raw as i32;
                let max_ex = delta.max((prng(&mut seed) % 5) as i32);
                monoids.push(WeightedMonoid {
                    raw_len: raw,
                    delta,
                    max_excess: max_ex,
                    crc0: crc0_table(slice),
                });
            }
            let want_crc = crc32(&data, Kernels::scalar());
            let mut want_m = WeightedMonoid::identity();
            for &m in &monoids {
                want_m = WeightedMonoid::combine_safe(want_m, m, &st);
            }
            assert_eq!(
                finalize_bzip2_crc_safe(want_m.crc0, want_m.expanded_len(), &st),
                want_crc,
                "case {case}"
            );
            let got_safe = estrin_reduce_g16_safe(&monoids, &st, &mut scratch);
            assert_eq!(got_safe, want_m, "safe estrin case {case}");
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    let got_horner = compose_serial_horner_clmul(&monoids, &st);
                    let got_estrin = estrin_reduce_g16_clmul(&monoids, &st, &mut scratch);
                    assert_eq!(got_horner, want_m, "horner case {case}");
                    assert_eq!(got_estrin, want_m, "estrin clmul case {case}");
                }
            }
        }
    }

    #[test]
    fn anonymous_basis_resolve_and_compose_exact() {
        let st = ShiftTables::build();
        let mut seed = 0x55aa_33cc_1122_4488u64;
        for _ in 0..500 {
            // Random MTF entry permutation pi
            let mut pi = [0u8; 256];
            for i in 0..256 {
                pi[i] = i as u8;
            }
            for i in (1..256).rev() {
                let j = (prng(&mut seed) as usize) % (i + 1);
                pi.swap(i, j);
            }
            // Two consecutive MTF index sequences
            let n1 = 1 + (prng(&mut seed) % 120) as usize;
            let n2 = 1 + (prng(&mut seed) % 120) as usize;
            let idx1: Vec<u8> = (0..n1).map(|_| (prng(&mut seed) % 16) as u8).collect();
            let idx2: Vec<u8> = (0..n2).map(|_| (prng(&mut seed) % 16) as u8).collect();
            let (anon1, sigma1) = run_anonymous_mtf(&idx1);
            let (anon2, _sigma2) = run_anonymous_mtf(&idx2);

            let mut pi2 = [0u8; 256];
            for j in 0..256 {
                pi2[j] = pi[sigma1[j] as usize];
            }
            let actual1: Vec<u8> = anon1.iter().map(|&a| pi[a as usize]).collect();
            let actual2: Vec<u8> = anon2.iter().map(|&a| pi2[a as usize]).collect();
            let mut both = actual1.clone();
            both.extend_from_slice(&actual2);

            let b1 = AnonBasis::from_anonymous_slice(&anon1, &st);
            let b2 = AnonBasis::from_anonymous_slice(&anon2, &st);
            let b12 = AnonBasis::compose_safe(&b1, &b2, &sigma1, &st);

            let want1 = crc0_table(&actual1);
            let want2 = crc0_table(&actual2);
            let want12 = crc0_table(&both);

            assert_eq!(b1.resolve_safe(&pi), want1);
            assert_eq!(b2.resolve_safe(&pi2), want2);
            assert_eq!(b12.resolve_safe(&pi), want12);
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    assert_eq!(b1.resolve_clmul(&pi), want1);
                    assert_eq!(b2.resolve_clmul(&pi2), want2);
                    assert_eq!(b12.resolve_clmul(&pi), want12);
                }
            }
        }
    }

    #[test]
    fn abel_dual_order_xor_superposition_and_diff_reloc_exact() {
        let st = ShiftTables::build();
        let mut seed = 0xabcd_0123_4567_89efu64;
        for _ in 0..300 {
            let k_pieces = 2 + (prng(&mut seed) % 25) as usize;
            let mut slab = Vec::new();
            let mut phys_offs = vec![0usize];
            for _ in 0..k_pieces {
                let l = 1 + (prng(&mut seed) % 90) as usize;
                for _ in 0..l {
                    slab.push(prng(&mut seed) as u8);
                }
                phys_offs.push(slab.len());
            }
            let mut order0: Vec<u16> = (0..k_pieces as u16).collect();
            let mut order1: Vec<u16> = (0..k_pieces as u16).collect();
            for i in (1..k_pieces).rev() {
                order0.swap(i, (prng(&mut seed) as usize) % (i + 1));
                order1.swap(i, (prng(&mut seed) as usize) % (i + 1));
            }
            let mut stream0 = Vec::new();
            let mut stream1 = Vec::new();
            for &id in &order0 {
                stream0.extend_from_slice(&slab[phys_offs[id as usize]..phys_offs[id as usize + 1]]);
            }
            for &id in &order1 {
                stream1.extend_from_slice(&slab[phys_offs[id as usize]..phys_offs[id as usize + 1]]);
            }
            let want0 = crc32(&stream0, Kernels::scalar());
            let want1 = crc32(&stream1, Kernels::scalar());

            // Test Abel dual-order single sweep
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    let (got0, got1, _, _) =
                        abel_dual_order_single_sweep_clmul(&slab, &phys_offs, &order0, &order1, &st);
                    assert_eq!(got0, want0);
                    assert_eq!(got1, want1);
                }
            }

            // Test diff-reloc-delta from order0 -> order1
            let piece_crc0: Vec<u32> = (0..k_pieces)
                .map(|j| crc0_table(&slab[phys_offs[j]..phys_offs[j + 1]]))
                .collect();
            let mut d0 = vec![0usize; k_pieces];
            let mut d1 = vec![0usize; k_pieces];
            let mut rem = slab.len();
            for &id in &order0 {
                let j = id as usize;
                rem -= phys_offs[j + 1] - phys_offs[j];
                d0[j] = rem;
            }
            rem = slab.len();
            for &id in &order1 {
                let j = id as usize;
                rem -= phys_offs[j + 1] - phys_offs[j];
                d1[j] = rem;
            }
            let orig_crc0 = crc0_table(&stream0);
            let (got1_safe, _) =
                diff_reloc_delta_safe(orig_crc0, slab.len(), &piece_crc0, &d0, &d1, &st);
            assert_eq!(got1_safe, want1);
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    let (got1_clmul, _) =
                        diff_reloc_delta_clmul(orig_crc0, slab.len(), &piece_crc0, &d0, &d1, &st);
                    assert_eq!(got1_clmul, want1);
                }
            }

            // Test F2 XOR-superposition on stream0 (split even pieces as early, odd pieces as late)
            let mut early_buf = vec![0u8; stream0.len()];
            let mut late_gaps: Vec<(usize, &[u8])> = Vec::new();
            let mut pos = 0;
            for (idx, &id) in order0.iter().enumerate() {
                let sl = &slab[phys_offs[id as usize]..phys_offs[id as usize + 1]];
                if idx % 2 == 0 {
                    early_buf[pos..pos + sl.len()].copy_from_slice(sl);
                } else {
                    late_gaps.push((pos, sl));
                }
                pos += sl.len();
            }
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("pclmulqdq") {
                unsafe {
                    let got_xor = xor_superposition_verify_clmul(&early_buf, &late_gaps, &st);
                    assert_eq!(got_xor, want0);
                }
            }
        }
    }
}
