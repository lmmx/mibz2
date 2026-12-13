//! Collective algebraic CRC-32/BZIP2 verification kernels.
//!
//! Mechanisms implemented and verified bit-exact against `mibz2::crc::update_bytewise`:
//! 1. `unreduced-weight-clmul-inner-product` (WPIP): degree-bounded unreduced 63-bit
//!    suffix weights (`POW_HI * POW_LO`, 1 `pclmulqdq`, 0 Barrett reductions),
//!    left-zero-padded 16B chunks via `pshufb`, 4 degree-aligned unreduced 256-bit
//!    accumulator pairs, single reduction per block. Works in physical row order,
//!    logical order, or worker-parallel order.
//! 2. `raw-rle1-edit-algebra-verify`: pre-expansion verification directly from raw BWT
//!    pieces + Persistent III untrimmed weighted count vertices via geometric-series
//!    polynomial table `REP_POLY[256]`.
//! 3. `tiled-gather-fused-clmul-delivery`: continuous 4-lane 64B `StreamClmul` carrying
//!    `(x0..x3)` across L1d-hot gather tiles with single per-block reduction; plus
//!    order-independent zero-table piece-digest construction and zero-payload dual/multi-order
//!    algebraic re-verification.

use mibz2::{crc, Kernels};

pub const POLY: u32 = crc::POLY; // 0x04C1_1DB7
pub const POLY_FULL: u64 = (1u64 << 32) | (POLY as u64);

/// Number of bits for the low/high split of suffix byte offsets (`2^10 = 1024`,
/// covering blocks up to 1,048,576 bytes in two 4 KiB L1d tables = 8 KiB total;
/// larger offsets use the exact `POW_SUPER` fallback).
pub const SPLIT_BITS: u32 = 10;
pub const SPLIT_SIZE: usize = 1 << SPLIT_BITS;
pub const SPLIT_MASK: usize = SPLIT_SIZE - 1;
pub const FAST_MAX_OFFSET: usize = SPLIT_SIZE * SPLIT_SIZE; // 1 MiB

/// Compute `x^n mod P(x)` as a degree-<32 polynomial (`u32`).
pub const fn xpow_mod(n: u64) -> u32 {
    // Binary exponentiation in GF(2)[x]/(P)
    let mut base: u32 = 2; // x
    let mut res: u32 = 1; // 1
    let mut e = n;
    while e > 0 {
        if (e & 1) != 0 {
            res = mul_mod_const(res, base);
        }
        base = mul_mod_const(base, base);
        e >>= 1;
    }
    res
}

/// Portable exact polynomial multiplication modulo `P(x)` in GF(2)[x].
#[inline]
pub const fn mul_mod_const(a: u32, b: u32) -> u32 {
    let mut acc: u64 = 0;
    let aa = a as u64;
    let mut i = 0;
    while i < 32 {
        if ((b >> i) & 1) != 0 {
            acc ^= aa << i;
        }
        i += 1;
    }
    reduce_u64_const(acc)
}

/// Portable exact degree-<64 polynomial reduction modulo `P(x)`.
#[inline]
pub const fn reduce_u64_const(mut v: u64) -> u32 {
    let mut bit = 63;
    while bit >= 32 {
        if (v & (1u64 << bit)) != 0 {
            v ^= POLY_FULL << (bit - 32);
        }
        bit -= 1;
    }
    v as u32
}

/// Portable exact degree-<128 polynomial reduction modulo `P(x)`.
#[inline]
pub const fn reduce_u128_const(v: u128) -> u32 {
    let hi = (v >> 64) as u64;
    let lo = v as u64;
    // hi * x^64 + lo mod P
    let h_red = reduce_u64_const(hi);
    let l_red = reduce_u64_const(lo);
    mul_mod_const(h_red, X64) ^ l_red
}

/// Barrett constant `mu = floor(x^64 / P(x))` over GF(2)[x].
pub const fn barrett_mu() -> u64 {
    // Long division of x^64 by POLY_FULL (deg 32)
    let mut rem: u128 = 1u128 << 64;
    let mut q: u64 = 0;
    let mut shift = 32;
    loop {
        if (rem & (1u128 << (shift + 32))) != 0 {
            rem ^= (POLY_FULL as u128) << shift;
            q |= 1u64 << shift;
        }
        if shift == 0 {
            break;
        }
        shift -= 1;
    }
    q
}

pub const BARRETT_MU: u64 = barrett_mu();
pub const X32: u32 = xpow_mod(32);
pub const X64: u32 = xpow_mod(64);
pub const X96: u32 = xpow_mod(96);
pub const X128: u32 = xpow_mod(128);
pub const X256: u32 = xpow_mod(256);
pub const X384: u32 = xpow_mod(384);
pub const X512: u32 = xpow_mod(512);
pub const X576: u32 = xpow_mod(512 + 64);
/// Exact multiplicative inverse of `x^512 mod P(x)` in `GF(2^32)`.
pub const X_INV_512: u32 = xpow_mod(((1u64 << 32) - 1) - 512);
const _: () = assert!(mul_mod_const(X512, X_INV_512) == 1);

/// 128-byte branchless right-zero-padding mask: `[0xFF; 64] ++ [0x00; 64]`.
/// For any `len in 1..=64`, loading 16 bytes at `MASK_64[64 - len + 16*k]` yields
/// `0xFF` for valid byte indices `< len` and `0x00` for padding bytes `>= len`.
pub static MASK_64: [u8; 128] = {
    let mut m = [0u8; 128];
    let mut i = 0;
    while i < 64 {
        m[i] = 0xFF;
        i += 1;
    }
    m
};

/// `POW_LO[l] = x^(8*l) mod P` for `0 <= l < 1024` (4 KiB).
pub static POW_LO: [u32; SPLIT_SIZE] = {
    let mut t = [0u32; SPLIT_SIZE];
    let step = xpow_mod(8);
    let mut cur = 1u32;
    let mut i = 0;
    while i < SPLIT_SIZE {
        t[i] = cur;
        cur = mul_mod_const(cur, step);
        i += 1;
    }
    t
};

/// `POW_HI_X32[h] = x^(8 * 1024 * h + 32) mod P` for `0 <= h < 1024` (4 KiB).
/// Absorbs the `* x^32` CRC shift for free!
pub static POW_HI_X32: [u32; SPLIT_SIZE] = {
    let mut t = [0u32; SPLIT_SIZE];
    let step = xpow_mod(8 * SPLIT_SIZE as u64);
    let mut cur = X32;
    let mut i = 0;
    while i < SPLIT_SIZE {
        t[i] = cur;
        cur = mul_mod_const(cur, step);
        i += 1;
    }
    t
};

/// `POW_HI_PLAIN[h] = x^(8 * 1024 * h) mod P` for `0 <= h < 1024` (4 KiB).
/// Used when composing pre-computed 32-bit piece digests `C_p = P_p(x) * x^32 mod P`.
pub static POW_HI_PLAIN: [u32; SPLIT_SIZE] = {
    let mut t = [0u32; SPLIT_SIZE];
    let step = xpow_mod(8 * SPLIT_SIZE as u64);
    let mut cur = 1u32;
    let mut i = 0;
    while i < SPLIT_SIZE {
        t[i] = cur;
        cur = mul_mod_const(cur, step);
        i += 1;
    }
    t
};

/// `REP_POLY[c] = sum_{j=0}^{c-1} x^(8*j) mod P` for `0 <= c < 256` (1 KiB).
/// For any byte `a` repeated `c` times, `poly(a^c) = a * REP_POLY[c] mod P`,
/// with `deg(a * REP_POLY[c]) <= 7 + 31 = 38 < 64`!
pub static REP_POLY: [u32; 256] = {
    let mut t = [0u32; 256];
    let x8 = xpow_mod(8);
    let mut cur = 0u32;
    let mut c = 0;
    while c < 256 {
        t[c] = cur;
        cur = mul_mod_const(cur, x8) ^ 1;
        c += 1;
    }
    t
};

/// Exact byte-shift `x^(8*n) mod P` for arbitrary `n: usize` (fast O(1) for `n < 1 MiB`).
#[inline]
pub fn xpow_bytes_mod(n: usize) -> u32 {
    if n < FAST_MAX_OFFSET {
        mul_mod_const(POW_HI_PLAIN[n >> SPLIT_BITS], POW_LO[n & SPLIT_MASK])
    } else {
        xpow_mod(8 * n as u64)
    }
}

/// Initial state term `0xFFFF_FFFF * x^(8*total_len) mod P`.
#[inline]
pub fn init_term(total_len: usize) -> u32 {
    mul_mod_const(!0u32, xpow_bytes_mod(total_len))
}

/// Shuffle masks for left-zero-padding `r` bytes (`r in 0..=16`) loaded from `ptr[0..16]`
/// into the low `r` bytes of an XMM register in big-endian polynomial order:
/// byte `0` -> lane `r-1`, ..., byte `r-1` -> lane `0`, lanes `r..16` -> `0` (`0x80` mask).
#[repr(align(16))]
pub struct RevMasks(pub [[u8; 16]; 17]);

pub static RIGHT_REV: RevMasks = {
    let mut m = [[0x80u8; 16]; 17];
    let mut r = 1usize;
    while r <= 16 {
        let mut i = 0usize;
        while i < r {
            // lane (r - 1 - i) receives source byte i
            m[r][r - 1 - i] = i as u8;
            i += 1;
        }
        r += 1;
    }
    RevMasks(m)
};

/// Weighted count edit inside an untrimmed raw BWT piece (Persistent III's weighted vertex).
/// At raw index `pos_in_piece`, the count byte `count` is replaced by `count` copies of `byte`
/// (expanded length delta = `count as isize - 1`). Note `pos_in_piece == 0` is valid!
#[derive(Clone, Copy, Debug)]
pub struct RawEdit {
    pub pos_in_piece: u32,
    pub byte: u8,
    pub count: u8,
}

/// Safe portable reference implementation of WPIP (Mechanism 1 scalar control):
/// computes per-piece zero-init CRC via `mibz2::crc::update(0, slice)` in physical order
/// and combines with `POW_HI_PLAIN[h] * POW_LO[l] mod P`.
pub fn wpip_verify_physical_safe(
    phys: &[u8],
    phys_offs: &[u32],
    order: &[u32],
    total_len: usize,
    suf_buf: &mut Vec<u32>,
) -> u32 {
    let k = order.len();
    suf_buf.resize(k, 0);
    // O(K) suffix offset acquisition in reverse logical order
    let mut s = 0u32;
    for &id in order.iter().rev() {
        let p = id as usize;
        suf_buf[p] = s;
        s += phys_offs[p + 1] - phys_offs[p];
    }
    debug_assert_eq!(s as usize, total_len);
    let mut acc = 0u32;
    for p in 0..k {
        let a = phys_offs[p] as usize;
        let b = phys_offs[p + 1] as usize;
        let len = b - a;
        if len == 0 {
            continue;
        }
        let cp = crc::update(0, &phys[a..b]);
        let sp = suf_buf[p] as usize;
        let wp = xpow_bytes_mod(sp);
        acc ^= mul_mod_const(cp, wp);
    }
    !(init_term(total_len) ^ acc)
}

/// Safe portable reference for `raw-rle1-edit-algebra-verify` (Mechanism 2 scalar control).
pub fn raw_edit_verify_physical_safe(
    raw_phys: &[u8],
    raw_offs: &[u32],
    piece_exp_lens: &[u32],
    edit_ranges: &[u32],
    edits: &[RawEdit],
    order: &[u32],
    total_exp_len: usize,
    suf_buf: &mut Vec<u32>,
) -> u32 {
    let k = order.len();
    suf_buf.resize(k, 0);
    let mut s = 0u32;
    for &id in order.iter().rev() {
        let p = id as usize;
        suf_buf[p] = s;
        s += piece_exp_lens[p];
    }
    debug_assert_eq!(s as usize, total_exp_len);
    let mut acc = 0u32;
    for p in 0..k {
        let a = raw_offs[p] as usize;
        let b = raw_offs[p + 1] as usize;
        let e0 = edit_ranges[p] as usize;
        let e1 = edit_ranges[p + 1] as usize;
        let piece_suf = suf_buf[p] as usize;
        if e0 == e1 {
            if a < b {
                let cp = crc::update(0, &raw_phys[a..b]);
                acc ^= mul_mod_const(cp, xpow_bytes_mod(piece_suf));
            }
            continue;
        }
        // Walk edits from end to start so we maintain suffix offset with pure additions!
        let mut cur_suf = piece_suf;
        let mut raw_end = b - a;
        for ed in edits[e0..e1].iter().rev() {
            let epos = ed.pos_in_piece as usize;
            let tail_start = epos + 1;
            if tail_start < raw_end {
                let slice = &raw_phys[a + tail_start..a + raw_end];
                let cp = crc::update(0, slice);
                acc ^= mul_mod_const(cp, xpow_bytes_mod(cur_suf));
                cur_suf += raw_end - tail_start;
            }
            if ed.count > 0 {
                // poly(a^c) * x^32 * x^(8*cur_suf) mod P
                let rep = mul_mod_const(ed.byte as u32, REP_POLY[ed.count as usize]);
                let rep_x32 = mul_mod_const(rep, X32);
                acc ^= mul_mod_const(rep_x32, xpow_bytes_mod(cur_suf));
                cur_suf += ed.count as usize;
            }
            raw_end = epos;
        }
        if raw_end > 0 {
            let cp = crc::update(0, &raw_phys[a..a + raw_end]);
            acc ^= mul_mod_const(cp, xpow_bytes_mod(cur_suf));
        }
    }
    !(init_term(total_exp_len) ^ acc)
}

// ============================================================================
// x86_64 PCLMULQDQ / SSSE3 SIMD Implementations
// ============================================================================

#[cfg(target_arch = "x86_64")]
pub mod simd {
    use super::*;
    use std::arch::x86_64::*;

    #[inline]
    pub fn supported() -> bool {
        std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("sse4.1")
            && std::arch::is_x86_feature_detected!("ssse3")
    }

    #[inline(always)]
    unsafe fn xmm_to_u128(v: __m128i) -> u128 {
        let mut tmp = [0u64; 2];
        _mm_storeu_si128(tmp.as_mut_ptr() as *mut __m128i, v);
        (tmp[0] as u128) | ((tmp[1] as u128) << 64)
    }

    /// Compute exact unreduced weight `W_p` (degree <= 62, in low 64 bits of `__m128i`)
    /// congruent to `x^(8*suf + 32) mod P`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    unsafe fn weight_x32(suf: usize) -> __m128i {
        if suf < FAST_MAX_OFFSET {
            let lo = *POW_LO.get_unchecked(suf & SPLIT_MASK) as i64;
            let hi = *POW_HI_X32.get_unchecked(suf >> SPLIT_BITS) as i64;
            _mm_clmulepi64_si128(_mm_cvtsi64_si128(lo), _mm_cvtsi64_si128(hi), 0x00)
        } else {
            let w = xpow_mod(8 * suf as u64 + 32) as i64;
            _mm_cvtsi64_si128(w)
        }
    }

    /// Compute exact unreduced weight `W_p` (degree <= 62, in low 64 bits of `__m128i`)
    /// congruent to `x^(8*suf) mod P` (no extra `x^32`).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    unsafe fn weight_plain(suf: usize) -> __m128i {
        if suf < FAST_MAX_OFFSET {
            let lo = *POW_LO.get_unchecked(suf & SPLIT_MASK) as i64;
            let hi = *POW_HI_PLAIN.get_unchecked(suf >> SPLIT_BITS) as i64;
            _mm_clmulepi64_si128(_mm_cvtsi64_si128(lo), _mm_cvtsi64_si128(hi), 0x00)
        } else {
            let w = xpow_mod(8 * suf as u64) as i64;
            _mm_cvtsi64_si128(w)
        }
    }

    /// Four-lane degree-aligned unreduced 256-bit accumulator state.
    /// Represents `sum_{k=0..4} x^(128*(3-k)) * (acc_hi[k] * x^64 ^ acc_lo[k])`.
    /// Every element has degree <= 125 < 128 across arbitrarily many pieces.
    pub struct WpipState {
        pub hi: [__m128i; 4],
        pub lo: [__m128i; 4],
        rev: __m128i,
        k512: __m128i,
    }

    impl WpipState {
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn new() -> Self {
            let z = _mm_setzero_si128();
            Self {
                hi: [z; 4],
                lo: [z; 4],
                rev: _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0),
                k512: _mm_set_epi64x(X576 as i64, X512 as i64),
            }
        }

        /// Feed one piece `ptr[0..len]` located at logical suffix offset `suf`.
        ///
        /// # Safety
        /// Caller guarantees `ptr..ptr + len` is valid and `ptr + 16` is readable whenever
        /// `len > 0` (enforced via 16-byte slack at physical buffer end).
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn feed_piece(&mut self, ptr: *const u8, len: usize, suf: usize) {
            if len == 0 {
                return;
            }
            let w = weight_x32(suf);
            let rev = self.rev;
            let masks_base = RIGHT_REV.0.as_ptr();

            if len <= 64 {
                // Dominant Priority-N path: ZERO loop iterations, ZERO folding, ZERO serial deps!
                if len <= 16 {
                    let mask = _mm_load_si128(masks_base.add(len) as *const __m128i);
                    let c = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(c, w, 0x01));
                    self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(c, w, 0x00));
                } else if len <= 32 {
                    let r = len - 16; // 1..=16
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    self.hi[2] = _mm_xor_si128(self.hi[2], _mm_clmulepi64_si128(c0, w, 0x01));
                    self.lo[2] = _mm_xor_si128(self.lo[2], _mm_clmulepi64_si128(c0, w, 0x00));
                    self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(c1, w, 0x01));
                    self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(c1, w, 0x00));
                } else if len <= 48 {
                    let r = len - 32; // 1..=16
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    self.hi[1] = _mm_xor_si128(self.hi[1], _mm_clmulepi64_si128(c0, w, 0x01));
                    self.lo[1] = _mm_xor_si128(self.lo[1], _mm_clmulepi64_si128(c0, w, 0x00));
                    self.hi[2] = _mm_xor_si128(self.hi[2], _mm_clmulepi64_si128(c1, w, 0x01));
                    self.lo[2] = _mm_xor_si128(self.lo[2], _mm_clmulepi64_si128(c1, w, 0x00));
                    self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(c2, w, 0x01));
                    self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(c2, w, 0x00));
                } else {
                    let r = len - 48; // 1..=16
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    let c3 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 32) as *const __m128i), rev);
                    self.hi[0] = _mm_xor_si128(self.hi[0], _mm_clmulepi64_si128(c0, w, 0x01));
                    self.lo[0] = _mm_xor_si128(self.lo[0], _mm_clmulepi64_si128(c0, w, 0x00));
                    self.hi[1] = _mm_xor_si128(self.hi[1], _mm_clmulepi64_si128(c1, w, 0x01));
                    self.lo[1] = _mm_xor_si128(self.lo[1], _mm_clmulepi64_si128(c1, w, 0x00));
                    self.hi[2] = _mm_xor_si128(self.hi[2], _mm_clmulepi64_si128(c2, w, 0x01));
                    self.lo[2] = _mm_xor_si128(self.lo[2], _mm_clmulepi64_si128(c2, w, 0x00));
                    self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(c3, w, 0x01));
                    self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(c3, w, 0x00));
                }
                return;
            }

            // len > 64: left-zero-pad leading `lead = ((len - 1) & 63) + 1` bytes into (x0..x3),
            // then fold remaining `(len - lead) / 64` full 64B blocks in 4 lanes,
            // then accumulate unreduced (x0..x3) * w directly into (hi, lo) with ZERO reduction!
            let lead = ((len - 1) & 63) + 1; // 1..=64
            let z = _mm_setzero_si128();
            let (mut x0, mut x1, mut x2, mut x3) = if lead <= 16 {
                let mask = _mm_load_si128(masks_base.add(lead) as *const __m128i);
                let c = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                (z, z, z, c)
            } else if lead <= 32 {
                let r = lead - 16;
                let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                (z, z, c0, c1)
            } else if lead <= 48 {
                let r = lead - 32;
                let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                let c2 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                (z, c0, c1, c2)
            } else {
                let r = lead - 48;
                let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                let c2 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                let c3 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 32) as *const __m128i), rev);
                (c0, c1, c2, c3)
            };

            let k512 = self.k512;
            let mut q = ptr.add(lead);
            let end = ptr.add(len);
            while q < end {
                let y0 = _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
                let y1 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(16) as *const __m128i), rev);
                let y2 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(32) as *const __m128i), rev);
                let y3 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(48) as *const __m128i), rev);
                x0 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x0, k512, 0x11),
                        _mm_clmulepi64_si128(x0, k512, 0x00),
                    ),
                    y0,
                );
                x1 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x1, k512, 0x11),
                        _mm_clmulepi64_si128(x1, k512, 0x00),
                    ),
                    y1,
                );
                x2 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x2, k512, 0x11),
                        _mm_clmulepi64_si128(x2, k512, 0x00),
                    ),
                    y2,
                );
                x3 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x3, k512, 0x11),
                        _mm_clmulepi64_si128(x3, k512, 0x00),
                    ),
                    y3,
                );
                q = q.add(64);
            }

            self.hi[0] = _mm_xor_si128(self.hi[0], _mm_clmulepi64_si128(x0, w, 0x01));
            self.lo[0] = _mm_xor_si128(self.lo[0], _mm_clmulepi64_si128(x0, w, 0x00));
            self.hi[1] = _mm_xor_si128(self.hi[1], _mm_clmulepi64_si128(x1, w, 0x01));
            self.lo[1] = _mm_xor_si128(self.lo[1], _mm_clmulepi64_si128(x1, w, 0x00));
            self.hi[2] = _mm_xor_si128(self.hi[2], _mm_clmulepi64_si128(x2, w, 0x01));
            self.lo[2] = _mm_xor_si128(self.lo[2], _mm_clmulepi64_si128(x2, w, 0x00));
            self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(x3, w, 0x01));
            self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(x3, w, 0x00));
        }

        /// Inject an RLE1 repeat run of `count` copies of `byte` at expanded suffix `suf`
        /// in 2 `pclmulqdq` instructions and ZERO reductions!
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn feed_repeat(&mut self, byte: u8, count: u8, suf: usize) {
            if count == 0 || byte == 0 {
                return;
            }
            let a = _mm_cvtsi64_si128(byte as i64);
            let rep = _mm_cvtsi64_si128(*REP_POLY.get_unchecked(count as usize) as i64);
            // deg(a * rep) <= 7 + 31 = 38 < 64
            let run_poly = _mm_clmulepi64_si128(a, rep, 0x00);
            let w = weight_x32(suf);
            // deg(run_poly * w) <= 38 + 62 = 100 < 128 -> fits directly in lo[3]!
            self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(run_poly, w, 0x00));
        }

        /// Merge another worker's `WpipState` in O(1) (8 `pxor` instructions!).
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn merge(&mut self, other: &Self) {
            for i in 0..4 {
                self.hi[i] = _mm_xor_si128(self.hi[i], other.hi[i]);
                self.lo[i] = _mm_xor_si128(self.lo[i], other.lo[i]);
            }
        }

        /// Branchless 64-byte right-zero-padded piece feed with uniform `+512`-bit bias.
        /// For ANY `1 <= len <= 64`, executes ZERO inner branches (4 fixed masked loads from
        /// the 128-byte `MASK_64` constant) using start-suffix `suf + len`.
        /// For `len > 64`, delegates to `feed_piece(ptr, len, suf + 64)` so both share the
        /// exact same `+512`-bit bias, removed ONCE at block end via `finish_unbias_512`.
        ///
        /// # Safety
        /// Caller guarantees `ptr..ptr + len` is valid and `ptr + 64` is readable whenever
        /// `len > 0` (enforced via 64-byte slack at physical buffer end).
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn feed_piece_branchless_x512(&mut self, ptr: *const u8, len: usize, suf: usize) {
            if len == 0 {
                return;
            }
            if len <= 64 {
                let w = weight_x32(suf + len);
                let rev = self.rev;
                let mp = MASK_64.as_ptr().add(64 - len);
                let m0 = _mm_loadu_si128(mp as *const __m128i);
                let m1 = _mm_loadu_si128(mp.add(16) as *const __m128i);
                let m2 = _mm_loadu_si128(mp.add(32) as *const __m128i);
                let m3 = _mm_loadu_si128(mp.add(48) as *const __m128i);
                let c0 = _mm_shuffle_epi8(
                    _mm_and_si128(_mm_loadu_si128(ptr as *const __m128i), m0),
                    rev,
                );
                let c1 = _mm_shuffle_epi8(
                    _mm_and_si128(_mm_loadu_si128(ptr.add(16) as *const __m128i), m1),
                    rev,
                );
                let c2 = _mm_shuffle_epi8(
                    _mm_and_si128(_mm_loadu_si128(ptr.add(32) as *const __m128i), m2),
                    rev,
                );
                let c3 = _mm_shuffle_epi8(
                    _mm_and_si128(_mm_loadu_si128(ptr.add(48) as *const __m128i), m3),
                    rev,
                );
                self.hi[0] = _mm_xor_si128(self.hi[0], _mm_clmulepi64_si128(c0, w, 0x01));
                self.lo[0] = _mm_xor_si128(self.lo[0], _mm_clmulepi64_si128(c0, w, 0x00));
                self.hi[1] = _mm_xor_si128(self.hi[1], _mm_clmulepi64_si128(c1, w, 0x01));
                self.lo[1] = _mm_xor_si128(self.lo[1], _mm_clmulepi64_si128(c1, w, 0x00));
                self.hi[2] = _mm_xor_si128(self.hi[2], _mm_clmulepi64_si128(c2, w, 0x01));
                self.lo[2] = _mm_xor_si128(self.lo[2], _mm_clmulepi64_si128(c2, w, 0x00));
                self.hi[3] = _mm_xor_si128(self.hi[3], _mm_clmulepi64_si128(c3, w, 0x01));
                self.lo[3] = _mm_xor_si128(self.lo[3], _mm_clmulepi64_si128(c3, w, 0x00));
                return;
            }
            self.feed_piece(ptr, len, suf + 64);
        }

        /// Perform the SINGLE final reduction for the entire block.
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn finish(self, total_len: usize) -> u32 {
            let mut r = [0u32; 4];
            for k in 0..4 {
                let h = reduce_u128_const(xmm_to_u128(self.hi[k]));
                let l = reduce_u128_const(xmm_to_u128(self.lo[k]));
                r[k] = mul_mod_const(h, X64) ^ l;
            }
            let linear = mul_mod_const(r[0], X384)
                ^ mul_mod_const(r[1], X256)
                ^ mul_mod_const(r[2], X128)
                ^ r[3];
            !(init_term(total_len) ^ linear)
        }

        /// Single final reduction removing the uniform `+512`-bit bias via `X_INV_512`.
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn finish_unbias_512(self, total_len: usize) -> u32 {
            let mut r = [0u32; 4];
            for k in 0..4 {
                let h = reduce_u128_const(xmm_to_u128(self.hi[k]));
                let l = reduce_u128_const(xmm_to_u128(self.lo[k]));
                r[k] = mul_mod_const(h, X64) ^ l;
            }
            let biased = mul_mod_const(r[0], X384)
                ^ mul_mod_const(r[1], X256)
                ^ mul_mod_const(r[2], X128)
                ^ r[3];
            let linear = mul_mod_const(biased, X_INV_512);
            !(init_term(total_len) ^ linear)
        }
    }

    /// Arm A4b: Branchless physical-order WPIP using uniform `+512`-bit bias and `MASK_64`.
    /// Requires 64-byte buffer slack at end of `phys`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn wpip_verify_physical_branchless(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
        suf_buf: &mut Vec<u32>,
    ) -> u32 {
        assert!(
            phys.len() >= total_len + 64,
            "branchless WPIP requires 64-byte buffer slack"
        );
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= total_len,
            "phys_offs end exceeds total_len"
        );
        suf_buf.resize(k, 0);
        let mut s = 0u32;
        for &id in order.iter().rev() {
            let p = id as usize;
            suf_buf[p] = s;
            let a = phys_offs[p];
            let b = phys_offs[p + 1];
            debug_assert!(a <= b);
            s += b - a;
        }
        assert_eq!(s as usize, total_len, "piece lengths must sum to total_len");
        let base = phys.as_ptr();
        let mut st = WpipState::new();
        for p in 0..k {
            let a = *phys_offs.get_unchecked(p) as usize;
            let b = *phys_offs.get_unchecked(p + 1) as usize;
            debug_assert!(a <= b && b <= total_len);
            let suf = *suf_buf.get_unchecked(p) as usize;
            st.feed_piece_branchless_x512(base.add(a), b - a, suf);
        }
        st.finish_unbias_512(total_len)
    }

    /// Arm A2: WPIP in reverse logical order (ZERO suffix-offset array needed!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn wpip_verify_logical(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        assert!(phys.len() >= total_len + 16, "WPIP requires 16-byte buffer slack");
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= total_len,
            "phys_offs end exceeds total_len"
        );
        let base = phys.as_ptr();
        let mut st = WpipState::new();
        let mut suf = 0usize;
        for &id in order.iter().rev() {
            let p = id as usize;
            let a = phys_offs[p] as usize;
            let b = phys_offs[p + 1] as usize;
            debug_assert!(a <= b && b <= total_len);
            let len = b - a;
            st.feed_piece(base.add(a), len, suf);
            suf += len;
        }
        assert_eq!(suf, total_len, "piece lengths must sum to total_len");
        st.finish(total_len)
    }

    /// Arm A3: O(K) suffix-offset pass + WPIP in contiguous physical row order.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn wpip_verify_physical(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
        suf_buf: &mut Vec<u32>,
    ) -> u32 {
        assert!(phys.len() >= total_len + 16, "WPIP requires 16-byte buffer slack");
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= total_len,
            "phys_offs end exceeds total_len"
        );
        suf_buf.resize(k, 0);
        let mut s = 0u32;
        for &id in order.iter().rev() {
            let p = id as usize;
            suf_buf[p] = s;
            s += phys_offs[p + 1] - phys_offs[p];
        }
        assert_eq!(s as usize, total_len, "piece lengths must sum to total_len");
        let base = phys.as_ptr();
        let mut st = WpipState::new();
        for p in 0..k {
            let a = *phys_offs.get_unchecked(p) as usize;
            let b = *phys_offs.get_unchecked(p + 1) as usize;
            debug_assert!(a <= b && b <= total_len);
            let suf = *suf_buf.get_unchecked(p) as usize;
            st.feed_piece(base.add(a), b - a, suf);
        }
        st.finish(total_len)
    }

    /// Arm A4: 2-piece interleaved physical-order WPIP (dual independent states to saturate ILP).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn wpip_verify_physical_2x(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
        suf_buf: &mut Vec<u32>,
    ) -> u32 {
        assert!(phys.len() >= total_len + 16, "WPIP requires 16-byte buffer slack");
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= total_len,
            "phys_offs end exceeds total_len"
        );
        suf_buf.resize(k, 0);
        let mut s = 0u32;
        for &id in order.iter().rev() {
            let p = id as usize;
            suf_buf[p] = s;
            s += phys_offs[p + 1] - phys_offs[p];
        }
        assert_eq!(s as usize, total_len, "piece lengths must sum to total_len");
        let base = phys.as_ptr();
        let mut st0 = WpipState::new();
        let mut st1 = WpipState::new();
        let pairs = k & !1;
        let mut p = 0;
        while p < pairs {
            let a0 = *phys_offs.get_unchecked(p) as usize;
            let b0 = *phys_offs.get_unchecked(p + 1) as usize;
            let a1 = b0;
            let b1 = *phys_offs.get_unchecked(p + 2) as usize;
            let s0 = *suf_buf.get_unchecked(p) as usize;
            let s1 = *suf_buf.get_unchecked(p + 1) as usize;
            st0.feed_piece(base.add(a0), b0 - a0, s0);
            st1.feed_piece(base.add(a1), b1 - a1, s1);
            p += 2;
        }
        if pairs < k {
            let a = *phys_offs.get_unchecked(pairs) as usize;
            let b = *phys_offs.get_unchecked(pairs + 1) as usize;
            let s0 = *suf_buf.get_unchecked(pairs) as usize;
            st0.feed_piece(base.add(a), b - a, s0);
        }
        st0.merge(&st1);
        st0.finish(total_len)
    }

    /// Arm B2: Pre-expansion `raw-rle1-edit-algebra-verify` directly over raw physical-order
    /// untrimmed Priority-N pieces + Persistent III weighted count vertices!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn raw_edit_wpip_verify_physical(
        raw_phys: &[u8],
        raw_offs: &[u32],
        piece_exp_lens: &[u32],
        edit_ranges: &[u32],
        edits: &[RawEdit],
        order: &[u32],
        total_exp_len: usize,
        suf_buf: &mut Vec<u32>,
    ) -> u32 {
        let k = order.len();
        assert_eq!(raw_offs.len(), k + 1, "raw_offs must have k + 1 entries");
        assert_eq!(piece_exp_lens.len(), k, "piece_exp_lens must have k entries");
        assert_eq!(edit_ranges.len(), k + 1, "edit_ranges must have k + 1 entries");
        assert!(
            *edit_ranges.last().unwrap() as usize <= edits.len(),
            "edit_ranges exceeds edits len"
        );
        let raw_total = *raw_offs.last().unwrap() as usize;
        assert!(
            raw_phys.len() >= raw_total + 16,
            "raw_edit_wpip requires 16-byte buffer slack"
        );
        suf_buf.resize(k, 0);
        let mut s = 0u32;
        for &id in order.iter().rev() {
            let p = id as usize;
            suf_buf[p] = s;
            s += piece_exp_lens[p];
        }
        assert_eq!(s as usize, total_exp_len, "expanded lengths must sum to total_exp_len");
        let base = raw_phys.as_ptr();
        let mut st = WpipState::new();
        for p in 0..k {
            let a = *raw_offs.get_unchecked(p) as usize;
            let b = *raw_offs.get_unchecked(p + 1) as usize;
            let e0 = *edit_ranges.get_unchecked(p) as usize;
            let e1 = *edit_ranges.get_unchecked(p + 1) as usize;
            let piece_suf = *suf_buf.get_unchecked(p) as usize;
            if e0 == e1 {
                st.feed_piece(base.add(a), b - a, piece_suf);
                continue;
            }
            // Sparse edit path: walk piece edits in reverse, injecting closed-form repeat polynomials
            let mut cur_suf = piece_suf;
            let mut raw_end = b - a;
            for idx in (e0..e1).rev() {
                let ed = *edits.get_unchecked(idx);
                let epos = ed.pos_in_piece as usize;
                debug_assert!(epos < raw_end);
                let tail_start = epos + 1;
                if tail_start < raw_end {
                    let tlen = raw_end - tail_start;
                    st.feed_piece(base.add(a + tail_start), tlen, cur_suf);
                    cur_suf += tlen;
                }
                if ed.count > 0 {
                    st.feed_repeat(ed.byte, ed.count, cur_suf);
                    cur_suf += ed.count as usize;
                }
                raw_end = epos;
            }
            if raw_end > 0 {
                st.feed_piece(base.add(a), raw_end, cur_suf);
            }
        }
        st.finish(total_exp_len)
    }

    /// Continuous 4-lane 64B `StreamClmul` carrying `(x0..x3)` across arbitrarily many
    /// 64-byte-aligned L1d tiles with ZERO per-tile reduction and ONE final reduction per block.
    pub struct StreamClmul {
        x0: __m128i,
        x1: __m128i,
        x2: __m128i,
        x3: __m128i,
        rev: __m128i,
        k512: __m128i,
        started: bool,
    }

    impl StreamClmul {
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn new() -> Self {
            let z = _mm_setzero_si128();
            Self {
                x0: z,
                x1: z,
                x2: z,
                x3: z,
                rev: _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0),
                k512: _mm_set_epi64x(X576 as i64, X512 as i64),
                started: false,
            }
        }

        /// Feed a contiguous slice whose length is a non-zero multiple of 64 bytes.
        /// Keeps `(x0..x3)` live in XMM registers with ZERO per-tile reduction!
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn feed_64b_aligned(&mut self, data: &[u8]) {
            debug_assert!(data.len() % 64 == 0);
            if data.is_empty() {
                return;
            }
            let rev = self.rev;
            let k512 = self.k512;
            let mut p = data.as_ptr();
            let end = p.add(data.len());
            let (mut x0, mut x1, mut x2, mut x3) = if !self.started {
                self.started = true;
                let a0 = _mm_xor_si128(
                    _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev),
                    _mm_set_epi32(-1i32, 0, 0, 0),
                );
                let a1 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(16) as *const __m128i), rev);
                let a2 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(32) as *const __m128i), rev);
                let a3 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(48) as *const __m128i), rev);
                p = p.add(64);
                (a0, a1, a2, a3)
            } else {
                (self.x0, self.x1, self.x2, self.x3)
            };
            while p < end {
                let y0 = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev);
                let y1 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(16) as *const __m128i), rev);
                let y2 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(32) as *const __m128i), rev);
                let y3 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(48) as *const __m128i), rev);
                x0 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x0, k512, 0x11),
                        _mm_clmulepi64_si128(x0, k512, 0x00),
                    ),
                    y0,
                );
                x1 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x1, k512, 0x11),
                        _mm_clmulepi64_si128(x1, k512, 0x00),
                    ),
                    y1,
                );
                x2 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x2, k512, 0x11),
                        _mm_clmulepi64_si128(x2, k512, 0x00),
                    ),
                    y2,
                );
                x3 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x3, k512, 0x11),
                        _mm_clmulepi64_si128(x3, k512, 0x00),
                    ),
                    y3,
                );
                p = p.add(64);
            }
            self.x0 = x0;
            self.x1 = x1;
            self.x2 = x2;
            self.x3 = x3;
        }

        /// Finish block with remaining `< 64` (or arbitrary) tail bytes.
        #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
        #[inline]
        pub unsafe fn finish(mut self, tail: &[u8]) -> u32 {
            let aligned = tail.len() & !63;
            if aligned > 0 {
                self.feed_64b_aligned(&tail[..aligned]);
            }
            let rem = &tail[aligned..];
            if !self.started {
                return crc::crc32(rem, Kernels::scalar());
            }
            let rev = self.rev;
            let mut buf = [0u8; 64];
            _mm_storeu_si128(
                buf.as_mut_ptr() as *mut __m128i,
                _mm_shuffle_epi8(self.x0, rev),
            );
            _mm_storeu_si128(
                buf.as_mut_ptr().add(16) as *mut __m128i,
                _mm_shuffle_epi8(self.x1, rev),
            );
            _mm_storeu_si128(
                buf.as_mut_ptr().add(32) as *mut __m128i,
                _mm_shuffle_epi8(self.x2, rev),
            );
            _mm_storeu_si128(
                buf.as_mut_ptr().add(48) as *mut __m128i,
                _mm_shuffle_epi8(self.x3, rev),
            );
            let s = crc::update(0, &buf);
            !crc::update(s, rem)
        }
    }

    /// Arm C4: Consumption-fused L1d-hot tiled gather + continuous 4-lane 64B CLMUL!
    /// Gathers logical pieces directly into contiguous `dst[0..total_len]` and runs
    /// continuous `StreamClmul` every `tile_bytes` (aligned to 64B) while still L1d-hot.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn tiled_gather_clmul(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        dst: &mut [u8],
        tile_bytes: usize,
    ) -> u32 {
        debug_assert!(tile_bytes >= 64 && tile_bytes % 64 == 0);
        let mut st = StreamClmul::new();
        let mut written = 0usize;
        let mut verified = 0usize;
        let src_base = phys.as_ptr();
        let dst_base = dst.as_mut_ptr();
        for &id in order {
            let p = id as usize;
            let a = *phys_offs.get_unchecked(p) as usize;
            let b = *phys_offs.get_unchecked(p + 1) as usize;
            let len = b - a;
            if len > 0 {
                std::ptr::copy_nonoverlapping(src_base.add(a), dst_base.add(written), len);
                written += len;
                if written - verified >= tile_bytes {
                    let avail = (written - verified) & !63;
                    st.feed_64b_aligned(&dst[verified..verified + avail]);
                    verified += avail;
                }
            }
        }
        st.finish(&dst[verified..written])
    }

    /// Arm D3: Streaming L1d-hot 4 KiB stack-tiled CLMUL + 8-byte-aligned `Fold`!
    /// Avoids materializing a full contiguous copy AND eliminates both per-piece CRC
    /// fragmentation AND per-piece 0..7 byte `Fold` seam-carry branches.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn stack_tiled_clmul_fold(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
    ) -> (u32, u64) {
        const TILE: usize = 4096;
        let mut buf = [0u8; TILE];
        let mut st = StreamClmul::new();
        let mut fold_sum = 0u64;
        let mut fill = 0usize;
        let src_base = phys.as_ptr();
        let buf_ptr = buf.as_mut_ptr();

        #[inline(always)]
        unsafe fn fold_64b_aligned(ptr: *const u8, len: usize, sum: &mut u64) {
            let mut s0 = 0u64;
            let mut s1 = 0u64;
            let mut s2 = 0u64;
            let mut s3 = 0u64;
            let mut q = ptr;
            let end = ptr.add(len);
            while q < end {
                s0 = s0.wrapping_add(std::ptr::read_unaligned(q as *const u64));
                s1 = s1.wrapping_add(std::ptr::read_unaligned(q.add(8) as *const u64));
                s2 = s2.wrapping_add(std::ptr::read_unaligned(q.add(16) as *const u64));
                s3 = s3.wrapping_add(std::ptr::read_unaligned(q.add(24) as *const u64));
                q = q.add(32);
            }
            *sum = sum
                .wrapping_add(s0)
                .wrapping_add(s1)
                .wrapping_add(s2)
                .wrapping_add(s3);
        }

        for &id in order {
            let p = id as usize;
            let mut a = *phys_offs.get_unchecked(p) as usize;
            let b = *phys_offs.get_unchecked(p + 1) as usize;
            let mut rem = b - a;
            while rem > 0 {
                // Fast bypass: if stack tile is empty and piece is >= 4096 bytes,
                // process full 64B chunks directly in-place with ZERO copy!
                if fill == 0 && rem >= TILE {
                    let bulk = rem & !63;
                    let slice = std::slice::from_raw_parts(src_base.add(a), bulk);
                    st.feed_64b_aligned(slice);
                    fold_64b_aligned(src_base.add(a), bulk, &mut fold_sum);
                    a += bulk;
                    rem -= bulk;
                    continue;
                }
                let take = rem.min(TILE - fill);
                std::ptr::copy_nonoverlapping(src_base.add(a), buf_ptr.add(fill), take);
                fill += take;
                a += take;
                rem -= take;
                if fill == TILE {
                    st.feed_64b_aligned(&buf);
                    fold_64b_aligned(buf_ptr, TILE, &mut fold_sum);
                    fill = 0;
                }
            }
        }
        // Final partial tile (< 4096 bytes)
        let aligned8 = fill & !7;
        let mut q = 0usize;
        while q < aligned8 {
            fold_sum = fold_sum.wrapping_add(std::ptr::read_unaligned(buf_ptr.add(q) as *const u64));
            q += 8;
        }
        for &byte in &buf[aligned8..fill] {
            fold_sum = fold_sum.wrapping_add(byte as u64);
        }
        let crc_val = st.finish(&buf[..fill]);
        (crc_val, fold_sum)
    }

    /// Fast SIMD Barrett reduction of an unreduced 128-bit polynomial `v` modulo `P(x)`.
    /// Exact: returns `v(x) mod P(x)`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    pub unsafe fn barrett_reduce_128(v: __m128i) -> u32 {
        // Fold upper 64 bits: v_hi = (v3 << 32) | v2; multiply v3*X96 and v2*X64?
        // Simpler: fold v_hi64 * X64 -> degree <= 63 + 31 = 94, then fold bits 64..94 * X64 -> deg <= 62!
        let x64 = _mm_cvtsi64_si128(X64 as i64);
        // Step 1: fold bits 64..127 -> degree <= 94
        let t1 = _mm_xor_si128(_mm_clmulepi64_si128(v, x64, 0x01), _mm_and_si128(v, _mm_set_epi64x(0, -1)));
        // Step 2: fold bits 64..95 of t1 -> degree <= 31 + 31 = 62 (< 64!)
        let t2 = _mm_xor_si128(_mm_clmulepi64_si128(t1, x64, 0x01), _mm_and_si128(t1, _mm_set_epi64x(0, -1)));
        // Step 3: Barrett reduce 64-bit t2 mod P(x)
        let mu = _mm_cvtsi64_si128(BARRETT_MU as i64);
        let poly = _mm_cvtsi64_si128(POLY_FULL as i64);
        let hi32 = _mm_srli_epi64(t2, 32);
        let q = _mm_srli_epi64(_mm_clmulepi64_si128(hi32, mu, 0x00), 32);
        let prod = _mm_clmulepi64_si128(q, poly, 0x00);
        let rem = _mm_xor_si128(t2, prod);
        _mm_cvtsi128_si32(rem) as u32
    }

    /// Compute order-independent zero-init 32-bit piece digests `C_p = poly(P_p) * x^32 mod P`
    /// in physical order using zero-table 4-lane CLMUL + SIMD Barrett reduction.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn compute_piece_digests_clmul(
        phys: &[u8],
        phys_offs: &[u32],
        total_len: usize,
        digests: &mut Vec<u32>,
    ) {
        assert!(phys.len() >= total_len + 16, "digests requires 16-byte buffer slack");
        let k = phys_offs.len() - 1;
        digests.clear();
        digests.reserve(k);
        let base = phys.as_ptr();
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k512 = _mm_set_epi64x(X576 as i64, X512 as i64);
        let k128 = _mm_set_epi64x(xpow_mod(128 + 64) as i64, X128 as i64);
        let x32 = _mm_cvtsi64_si128(X32 as i64);
        let masks_base = RIGHT_REV.0.as_ptr();

        for p in 0..k {
            let a = *phys_offs.get_unchecked(p) as usize;
            let b = *phys_offs.get_unchecked(p + 1) as usize;
            let len = b - a;
            if len == 0 {
                digests.push(0);
                continue;
            }
            let ptr = base.add(a);
            let acc = if len <= 16 {
                let mask = _mm_load_si128(masks_base.add(len) as *const __m128i);
                _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask)
            } else {
                let lead = ((len - 1) & 63) + 1;
                let z = _mm_setzero_si128();
                let (mut x0, mut x1, mut x2, mut x3) = if lead <= 16 {
                    let mask = _mm_load_si128(masks_base.add(lead) as *const __m128i);
                    let c = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    (z, z, z, c)
                } else if lead <= 32 {
                    let r = lead - 16;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    (z, z, c0, c1)
                } else if lead <= 48 {
                    let r = lead - 32;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    (z, c0, c1, c2)
                } else {
                    let r = lead - 48;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    let c3 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 32) as *const __m128i), rev);
                    (c0, c1, c2, c3)
                };
                let mut q = ptr.add(lead);
                let end = ptr.add(len);
                while q < end {
                    let y0 = _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
                    let y1 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(16) as *const __m128i), rev);
                    let y2 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(32) as *const __m128i), rev);
                    let y3 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(48) as *const __m128i), rev);
                    x0 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x0, k512, 0x11),
                            _mm_clmulepi64_si128(x0, k512, 0x00),
                        ),
                        y0,
                    );
                    x1 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x1, k512, 0x11),
                            _mm_clmulepi64_si128(x1, k512, 0x00),
                        ),
                        y1,
                    );
                    x2 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x2, k512, 0x11),
                            _mm_clmulepi64_si128(x2, k512, 0x00),
                        ),
                        y2,
                    );
                    x3 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x3, k512, 0x11),
                            _mm_clmulepi64_si128(x3, k512, 0x00),
                        ),
                        y3,
                    );
                    q = q.add(64);
                }
                // Fold 4 lanes -> 1 lane (x0*x^128 ^ x1 -> fold -> fold -> x3)
                x1 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x0, k128, 0x11),
                        _mm_clmulepi64_si128(x0, k128, 0x00),
                    ),
                    x1,
                );
                x2 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x1, k128, 0x11),
                        _mm_clmulepi64_si128(x1, k128, 0x00),
                    ),
                    x2,
                );
                _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x2, k128, 0x11),
                        _mm_clmulepi64_si128(x2, k128, 0x00),
                    ),
                    x3,
                )
            };
            // Multiply acc (deg < 128) by x^32: reduce acc to 32b first, then * X32 -> deg <= 62 -> Barrett!
            let r_raw = barrett_reduce_128(acc);
            let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(r_raw as i64), x32, 0x00);
            let cp = barrett_reduce_128(shifted);
            digests.push(cp);
        }
    }

    /// Arm E3 (re-verify step): verify ANY logical permutation `order` purely from
    /// precomputed `(digests, phys_offs)` with ZERO payload reads!
    /// 2 `pclmulqdq` per piece, 1 reduction per block, ZERO suffix buffer (reverse order).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn reverify_from_digests(
        digests: &[u32],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        let k = order.len();
        assert_eq!(digests.len(), k, "digests must have k entries");
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        let mut acc0 = _mm_setzero_si128();
        let mut suf = 0usize;
        for &id in order.iter().rev() {
            let p = id as usize;
            let c = digests[p] as i64;
            let len = (phys_offs[p + 1] - phys_offs[p]) as usize;
            let w = weight_plain(suf);
            // deg(c * w) <= 31 + 62 = 93 < 128!
            acc0 = _mm_xor_si128(acc0, _mm_clmulepi64_si128(_mm_cvtsi64_si128(c), w, 0x00));
            suf += len;
        }
        assert_eq!(suf, total_len, "piece lengths must sum to total_len");
        let linear = barrett_reduce_128(acc0);
        !(init_term(total_len) ^ linear)
    }

    /// Addendum Control A1b / W2: Strong individual per-piece zero-table PCLMULQDQ +
    /// per-piece Barrett reduction in logical order.
    /// Preserves the exact sequential per-piece API contract (`state = update(state, piece)`)
    /// with 0 slicing-by-16 data table lookups and 1 Barrett reduction per piece.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn short_clmul_verify_logical(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        assert!(
            phys.len() >= total_len + 16,
            "short_clmul_verify_logical requires 16-byte buffer slack"
        );
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= total_len,
            "phys_offs end exceeds total_len"
        );
        let base = phys.as_ptr();
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k512 = _mm_set_epi64x(X576 as i64, X512 as i64);
        let k128 = _mm_set_epi64x(xpow_mod(128 + 64) as i64, X128 as i64);
        let k_x96_x32 = _mm_set_epi64x(X96 as i64, X32 as i64);
        let masks_base = RIGHT_REV.0.as_ptr();

        let mut state: u32 = !0u32;
        let mut seen = 0usize;
        for &id in order {
            let p = id as usize;
            let a = phys_offs[p] as usize;
            let b = phys_offs[p + 1] as usize;
            debug_assert!(a <= b && b <= total_len);
            let len = b - a;
            if len == 0 {
                continue;
            }
            seen += len;
            let ptr = base.add(a);
            let acc = if len <= 16 {
                let mask = _mm_load_si128(masks_base.add(len) as *const __m128i);
                _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask)
            } else {
                let lead = ((len - 1) & 63) + 1;
                let z = _mm_setzero_si128();
                let (mut x0, mut x1, mut x2, mut x3) = if lead <= 16 {
                    let mask = _mm_load_si128(masks_base.add(lead) as *const __m128i);
                    let c = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    (z, z, z, c)
                } else if lead <= 32 {
                    let r = lead - 16;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    (z, z, c0, c1)
                } else if lead <= 48 {
                    let r = lead - 32;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    (z, c0, c1, c2)
                } else {
                    let r = lead - 48;
                    let mask = _mm_load_si128(masks_base.add(r) as *const __m128i);
                    let c0 = _mm_shuffle_epi8(_mm_loadu_si128(ptr as *const __m128i), mask);
                    let c1 = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r) as *const __m128i), rev);
                    let c2 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 16) as *const __m128i), rev);
                    let c3 =
                        _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(r + 32) as *const __m128i), rev);
                    (c0, c1, c2, c3)
                };
                let mut q = ptr.add(lead);
                let end = ptr.add(len);
                while q < end {
                    let y0 = _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
                    let y1 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(16) as *const __m128i), rev);
                    let y2 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(32) as *const __m128i), rev);
                    let y3 = _mm_shuffle_epi8(_mm_loadu_si128(q.add(48) as *const __m128i), rev);
                    x0 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x0, k512, 0x11),
                            _mm_clmulepi64_si128(x0, k512, 0x00),
                        ),
                        y0,
                    );
                    x1 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x1, k512, 0x11),
                            _mm_clmulepi64_si128(x1, k512, 0x00),
                        ),
                        y1,
                    );
                    x2 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x2, k512, 0x11),
                            _mm_clmulepi64_si128(x2, k512, 0x00),
                        ),
                        y2,
                    );
                    x3 = _mm_xor_si128(
                        _mm_xor_si128(
                            _mm_clmulepi64_si128(x3, k512, 0x11),
                            _mm_clmulepi64_si128(x3, k512, 0x00),
                        ),
                        y3,
                    );
                    q = q.add(64);
                }
                x1 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x0, k128, 0x11),
                        _mm_clmulepi64_si128(x0, k128, 0x00),
                    ),
                    x1,
                );
                x2 = _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x1, k128, 0x11),
                        _mm_clmulepi64_si128(x1, k128, 0x00),
                    ),
                    x2,
                );
                _mm_xor_si128(
                    _mm_xor_si128(
                        _mm_clmulepi64_si128(x2, k128, 0x11),
                        _mm_clmulepi64_si128(x2, k128, 0x00),
                    ),
                    x3,
                )
            };
            // Combine: state * x^(8*len) ^ acc * x^32 mod P in ONE Barrett reduction!
            let w_len = weight_plain(len);
            let s_shift = _mm_clmulepi64_si128(_mm_cvtsi64_si128(state as i64), w_len, 0x00);
            let acc_x32 = _mm_xor_si128(
                _mm_clmulepi64_si128(acc, k_x96_x32, 0x11),
                _mm_clmulepi64_si128(acc, k_x96_x32, 0x00),
            );
            state = barrett_reduce_128(_mm_xor_si128(s_shift, acc_x32));
        }
        assert_eq!(seen, total_len, "piece lengths must sum to total_len");
        !state
    }

    /// Addendum Control D0b: 4 KiB L1d stack-tiled 8-byte-aligned `Fold` ONLY (no CRC).
    /// Isolates stack-tiling's seam-elimination gain (`D0 - D0b`) from the true marginal
    /// cost of fusing continuous 4-lane CLMUL CRC inside the tile (`D3 - D0b`).
    #[target_feature(enable = "sse2")]
    pub unsafe fn stack_tiled_fold_only(
        phys: &[u8],
        phys_offs: &[u32],
        order: &[u32],
    ) -> u64 {
        const TILE: usize = 4096;
        let k = order.len();
        assert_eq!(phys_offs.len(), k + 1, "phys_offs must have k + 1 entries");
        assert!(
            *phys_offs.last().unwrap() as usize <= phys.len(),
            "phys_offs end exceeds phys.len()"
        );
        let mut buf = [0u8; TILE];
        let mut fold_sum = 0u64;
        let mut fill = 0usize;
        let src_base = phys.as_ptr();
        let buf_ptr = buf.as_mut_ptr();

        #[inline(always)]
        unsafe fn fold_64b_aligned(ptr: *const u8, len: usize, sum: &mut u64) {
            let mut s0 = 0u64;
            let mut s1 = 0u64;
            let mut s2 = 0u64;
            let mut s3 = 0u64;
            let mut q = ptr;
            let end = ptr.add(len);
            while q < end {
                s0 = s0.wrapping_add(std::ptr::read_unaligned(q as *const u64));
                s1 = s1.wrapping_add(std::ptr::read_unaligned(q.add(8) as *const u64));
                s2 = s2.wrapping_add(std::ptr::read_unaligned(q.add(16) as *const u64));
                s3 = s3.wrapping_add(std::ptr::read_unaligned(q.add(24) as *const u64));
                q = q.add(32);
            }
            *sum = sum
                .wrapping_add(s0)
                .wrapping_add(s1)
                .wrapping_add(s2)
                .wrapping_add(s3);
        }

        for &id in order {
            let p = id as usize;
            let mut a = phys_offs[p] as usize;
            let b = phys_offs[p + 1] as usize;
            let mut rem = b - a;
            while rem > 0 {
                if fill == 0 && rem >= TILE {
                    let bulk = rem & !63;
                    fold_64b_aligned(src_base.add(a), bulk, &mut fold_sum);
                    a += bulk;
                    rem -= bulk;
                    continue;
                }
                let take = rem.min(TILE - fill);
                std::ptr::copy_nonoverlapping(src_base.add(a), buf_ptr.add(fill), take);
                fill += take;
                a += take;
                rem -= take;
                if fill == TILE {
                    fold_64b_aligned(buf_ptr, TILE, &mut fold_sum);
                    fill = 0;
                }
            }
        }
        let aligned8 = fill & !7;
        let mut q = 0usize;
        while q < aligned8 {
            fold_sum = fold_sum.wrapping_add(std::ptr::read_unaligned(buf_ptr.add(q) as *const u64));
            q += 8;
        }
        for &byte in &buf[aligned8..fill] {
            fold_sum = fold_sum.wrapping_add(byte as u64);
        }
        fold_sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prng(seed: &mut u64) -> u64 {
        let mut x = *seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *seed = x;
        x
    }

    #[test]
    fn barrett_and_constants_exact() {
        assert_eq!(xpow_mod(0), 1);
        assert_eq!(xpow_mod(32), POLY);
        assert_eq!(mul_mod_const(1, POLY), POLY);
        // Check REP_POLY against direct bytewise CRC of a^c
        for &a in &[0u8, 1, 0x55, 0xAA, 0xFF, 0x20, b'a'] {
            for c in 0..=255usize {
                let buf = vec![a; c];
                let want = crc::update_bytewise(0, &buf);
                let got = mul_mod_const(mul_mod_const(a as u32, REP_POLY[c]), X32);
                assert_eq!(got, want, "REP_POLY mismatch a={a:#x} c={c}");
            }
        }
        #[cfg(target_arch = "x86_64")]
        if simd::supported() {
            let mut seed = 0x1234_5678_9abc_def0u64;
            for _ in 0..5000 {
                let lo = prng(&mut seed);
                let hi = prng(&mut seed);
                let v = (lo as u128) | ((hi as u128) << 64);
                let want = reduce_u128_const(v);
                let got = unsafe {
                    let reg = std::arch::x86_64::_mm_set_epi64x(hi as i64, lo as i64);
                    simd::barrett_reduce_128(reg)
                };
                assert_eq!(got, want, "barrett_reduce_128 mismatch for {v:#x}");
            }
        }
    }

    #[test]
    fn wpip_exhaustive_lengths_and_permutations() {
        let mut seed = 0xdead_beef_cafe_babeu64;
        let master: Vec<u8> = (0..4096).map(|_| prng(&mut seed) as u8).collect();
        // Single-piece lengths 0..=257
        for len in 0..=257usize {
            let mut phys = master[..len].to_vec();
            phys.resize(len + 64, 0xCC); // canary slack bytes must never leak into CRC!
            let offs = [0u32, len as u32];
            let order = [0u32];
            let want = !crc::update_bytewise(!0, &master[..len]);
            let mut suf = Vec::new();
            assert_eq!(wpip_verify_physical_safe(&phys, &offs, &order, len, &mut suf), want);
            #[cfg(target_arch = "x86_64")]
            if simd::supported() {
                unsafe {
                    assert_eq!(simd::wpip_verify_logical(&phys, &offs, &order, len), want, "logical len={len}");
                    assert_eq!(simd::wpip_verify_physical(&phys, &offs, &order, len, &mut suf), want, "phys len={len}");
                    assert_eq!(simd::wpip_verify_physical_branchless(&phys, &offs, &order, len, &mut suf), want, "branchless len={len}");
                    assert_eq!(simd::wpip_verify_physical_2x(&phys, &offs, &order, len, &mut suf), want, "phys2x len={len}");
                    let mut dst = vec![0u8; len];
                    assert_eq!(simd::tiled_gather_clmul(&phys, &offs, &order, &mut dst, 64), want, "tiled len={len}");
                    assert_eq!(&dst[..len], &master[..len]);
                    let mut digs = Vec::new();
                    simd::compute_piece_digests_clmul(&phys, &offs, len, &mut digs);
                    assert_eq!(simd::reverify_from_digests(&digs, &offs, &order, len), want, "reverify len={len}");
                }
            }
        }

        // Random multi-piece permuted fragmented blocks including 0-byte, 1-byte, 16B, 64B, >64B pieces
        for trial in 0..200 {
            let n_pieces = (prng(&mut seed) % 60 + 1) as usize;
            let mut logical_pieces: Vec<Vec<u8>> = Vec::with_capacity(n_pieces);
            let mut full_logical = Vec::new();
            for _ in 0..n_pieces {
                let l = match prng(&mut seed) % 6 {
                    0 => 0,
                    1 => 1,
                    2 => (prng(&mut seed) % 16 + 1) as usize,
                    3 => (prng(&mut seed) % 64 + 1) as usize,
                    4 => (prng(&mut seed) % 140 + 1) as usize,
                    _ => (prng(&mut seed) % 500 + 65) as usize,
                };
                let p: Vec<u8> = (0..l).map(|_| prng(&mut seed) as u8).collect();
                full_logical.extend_from_slice(&p);
                logical_pieces.push(p);
            }
            // Permute physical order
            let mut perm: Vec<usize> = (0..n_pieces).collect();
            for i in (1..n_pieces).rev() {
                let j = (prng(&mut seed) as usize) % (i + 1);
                perm.swap(i, j);
            }
            // phys[phys_id] = logical_pieces[perm[phys_id]]
            // So logical_id -> phys_id is inverse of perm
            let mut phys = Vec::with_capacity(full_logical.len() + 64);
            let mut offs = vec![0u32];
            let mut order = vec![0u32; n_pieces];
            for (phys_id, &log_id) in perm.iter().enumerate() {
                phys.extend_from_slice(&logical_pieces[log_id]);
                offs.push(phys.len() as u32);
                order[log_id] = phys_id as u32;
            }
            phys.resize(full_logical.len() + 64, 0xA5);
            let want = !crc::update_bytewise(!0, &full_logical);
            let mut suf = Vec::new();
            assert_eq!(wpip_verify_physical_safe(&phys, &offs, &order, full_logical.len(), &mut suf), want);
            #[cfg(target_arch = "x86_64")]
            if simd::supported() {
                unsafe {
                    assert_eq!(simd::wpip_verify_logical(&phys, &offs, &order, full_logical.len()), want, "trial {trial} logical");
                    assert_eq!(simd::wpip_verify_physical(&phys, &offs, &order, full_logical.len(), &mut suf), want, "trial {trial} phys");
                    assert_eq!(simd::wpip_verify_physical_branchless(&phys, &offs, &order, full_logical.len(), &mut suf), want, "trial {trial} branchless");
                    assert_eq!(simd::wpip_verify_physical_2x(&phys, &offs, &order, full_logical.len(), &mut suf), want, "trial {trial} phys2x");
                    let mut dst = vec![0u8; full_logical.len()];
                    assert_eq!(simd::tiled_gather_clmul(&phys, &offs, &order, &mut dst, 256), want, "trial {trial} tiled");
                    assert_eq!(dst, full_logical);
                    let (scrc, sfold) = simd::stack_tiled_clmul_fold(&phys, &offs, &order);
                    assert_eq!(scrc, want, "trial {trial} stack_crc");
                    // Reference Fold
                    let mut want_fold = 0u64;
                    for w in full_logical.chunks(8) {
                        let v = if w.len() == 8 {
                            u64::from_le_bytes(w.try_into().unwrap())
                        } else {
                            w.iter().map(|&b| b as u64).sum()
                        };
                        want_fold = want_fold.wrapping_add(v);
                    }
                    assert_eq!(sfold, want_fold, "trial {trial} stack_fold");
                    let mut digs = Vec::new();
                    simd::compute_piece_digests_clmul(&phys, &offs, full_logical.len(), &mut digs);
                    assert_eq!(simd::reverify_from_digests(&digs, &offs, &order, full_logical.len()), want, "trial {trial} reverify");

                    // Single-bit corruption detection!
                    if !full_logical.is_empty() {
                        let pos = (prng(&mut seed) as usize) % full_logical.len();
                        let bit = 1u8 << (prng(&mut seed) % 8);
                        phys[pos] ^= bit;
                        let bad = simd::wpip_verify_physical(&phys, &offs, &order, full_logical.len(), &mut suf);
                        assert_ne!(bad, want, "single-bit corruption escaped!");
                        phys[pos] ^= bit;
                    }
                }
            }
        }
    }

    #[test]
    fn raw_rle1_edit_algebra_adversarial() {
        // Test counts at index 0 of a piece, c=0 deletion, c=1 neutral rewrite, c=255 max run,
        // adjacent edits, and random fragmented raw pieces!
        let mut seed = 0xfeed_face_1234_5678u64;
        for trial in 0..100 {
            let raw_len = (prng(&mut seed) % 400 + 20) as usize;
            let mut raw = Vec::with_capacity(raw_len);
            while raw.len() < raw_len {
                if prng(&mut seed) % 10 == 0 && raw.len() + 5 <= raw_len {
                    let a = (prng(&mut seed) % 256) as u8;
                    let c = match prng(&mut seed) % 5 {
                        0 => 0,
                        1 => 1,
                        2 => 255,
                        3 => 2,
                        _ => (prng(&mut seed) % 256) as u8,
                    };
                    raw.extend_from_slice(&[a, a, a, a, c]);
                } else {
                    raw.push((prng(&mut seed) % 256) as u8);
                }
            }
            // Classify RLE1 edits on the whole raw stream
            let mut global_edits = Vec::new(); // (pos, prev_byte, count)
            let mut expanded = Vec::new();
            let mut i = 0;
            while i < raw.len() {
                if i + 4 < raw.len()
                    && raw[i] == raw[i + 1]
                    && raw[i] == raw[i + 2]
                    && raw[i] == raw[i + 3]
                {
                    let a = raw[i];
                    let c = raw[i + 4];
                    expanded.extend_from_slice(&[a, a, a, a]);
                    expanded.resize(expanded.len() + c as usize, a);
                    global_edits.push((i + 4, a, c));
                    i += 5;
                } else {
                    expanded.push(raw[i]);
                    i += 1;
                }
            }
            let want = !crc::update_bytewise(!0, &expanded);

            // Cut raw stream at arbitrary cuts INCLUDING directly before a count byte (pos_in_piece == 0!)
            let mut cuts = vec![0usize];
            for &(epos, _, _) in &global_edits {
                if prng(&mut seed) % 2 == 0 {
                    cuts.push(epos); // Forces count byte to be byte 0 of next piece!
                }
            }
            for _ in 0..12 {
                cuts.push((prng(&mut seed) as usize) % raw.len());
            }
            cuts.push(raw.len());
            cuts.sort_unstable();
            cuts.dedup();
            let n_pieces = cuts.len() - 1;
            let mut perm: Vec<usize> = (0..n_pieces).collect();
            for j in (1..n_pieces).rev() {
                let k = (prng(&mut seed) as usize) % (j + 1);
                perm.swap(j, k);
            }
            let mut raw_phys = Vec::with_capacity(raw.len() + 16);
            let mut raw_offs = vec![0u32];
            let mut piece_exp_lens = Vec::with_capacity(n_pieces);
            let mut edit_ranges = vec![0u32];
            let mut edits = Vec::new();
            let mut order = vec![0u32; n_pieces];

            for (phys_id, &log_id) in perm.iter().enumerate() {
                let s0 = cuts[log_id];
                let s1 = cuts[log_id + 1];
                raw_phys.extend_from_slice(&raw[s0..s1]);
                raw_offs.push(raw_phys.len() as u32);
                let mut exp_l = (s1 - s0) as isize;
                for &(epos, a, c) in &global_edits {
                    if epos >= s0 && epos < s1 {
                        edits.push(RawEdit {
                            pos_in_piece: (epos - s0) as u32,
                            byte: a,
                            count: c,
                        });
                        exp_l += c as isize - 1;
                    }
                }
                piece_exp_lens.push(exp_l as u32);
                edit_ranges.push(edits.len() as u32);
                order[log_id] = phys_id as u32;
            }
            raw_phys.resize(raw.len() + 16, 0xEE);
            let mut suf = Vec::new();
            let got_safe = raw_edit_verify_physical_safe(
                &raw_phys,
                &raw_offs,
                &piece_exp_lens,
                &edit_ranges,
                &edits,
                &order,
                expanded.len(),
                &mut suf,
            );
            assert_eq!(got_safe, want, "safe raw_edit trial {trial}");
            #[cfg(target_arch = "x86_64")]
            if simd::supported() {
                let got_simd = unsafe {
                    simd::raw_edit_wpip_verify_physical(
                        &raw_phys,
                        &raw_offs,
                        &piece_exp_lens,
                        &edit_ranges,
                        &edits,
                        &order,
                        expanded.len(),
                        &mut suf,
                    )
                };
                assert_eq!(got_simd, want, "simd raw_edit trial {trial}");
            }
        }
    }

    #[test]
    fn addendum_controls_and_edge_cases_exact() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        // 1. Empty block (0 bytes, 0 pieces) and 1-byte block
        let empty_phys = vec![0xAAu8; 64];
        let empty_offs = [0u32];
        let empty_order: [u32; 0] = [];
        let want_empty = !crc::update_bytewise(!0, &[]);
        let mut suf = Vec::new();
        assert_eq!(
            wpip_verify_physical_safe(&empty_phys, &empty_offs, &empty_order, 0, &mut suf),
            want_empty
        );
        #[cfg(target_arch = "x86_64")]
        if simd::supported() {
            unsafe {
                assert_eq!(
                    simd::wpip_verify_logical(&empty_phys, &empty_offs, &empty_order, 0),
                    want_empty
                );
                assert_eq!(
                    simd::wpip_verify_physical(&empty_phys, &empty_offs, &empty_order, 0, &mut suf),
                    want_empty
                );
                assert_eq!(
                    simd::wpip_verify_physical_branchless(&empty_phys, &empty_offs, &empty_order, 0, &mut suf),
                    want_empty
                );
                assert_eq!(
                    simd::short_clmul_verify_logical(&empty_phys, &empty_offs, &empty_order, 0),
                    want_empty
                );
                assert_eq!(
                    simd::stack_tiled_fold_only(&empty_phys, &empty_offs, &empty_order),
                    0
                );
            }
        }

        // 2. short_clmul_verify_logical & stack_tiled_fold_only across all lengths 0..=300 and random multi-piece
        let master: Vec<u8> = (0..512).map(|_| prng(&mut seed) as u8).collect();
        #[cfg(target_arch = "x86_64")]
        if simd::supported() {
            for len in 0..=300usize {
                let mut phys = master[..len].to_vec();
                phys.resize(len + 64, 0xCC);
                let offs = [0u32, len as u32];
                let order = [0u32];
                let want = !crc::update_bytewise(!0, &master[..len]);
                let got = unsafe { simd::short_clmul_verify_logical(&phys, &offs, &order, len) };
                assert_eq!(got, want, "short_clmul single len={len}");
            }
            // Multi-piece with >1 MiB total_len to exercise FAST_MAX_OFFSET fallback!
            let big_len = FAST_MAX_OFFSET + 317;
            let mut big_logical = vec![0u8; big_len];
            for b in &mut big_logical {
                *b = prng(&mut seed) as u8;
            }
            // Split into 7 pieces in reversed physical order
            let cuts = [0usize, 13, 1024, 65_537, 500_000, FAST_MAX_OFFSET - 5, FAST_MAX_OFFSET + 100, big_len];
            let k = cuts.len() - 1;
            let mut phys = Vec::with_capacity(big_len + 64);
            let mut offs = vec![0u32];
            let mut order = vec![0u32; k];
            for phys_id in 0..k {
                let log_id = k - 1 - phys_id;
                phys.extend_from_slice(&big_logical[cuts[log_id]..cuts[log_id + 1]]);
                offs.push(phys.len() as u32);
                order[log_id] = phys_id as u32;
            }
            phys.resize(big_len + 64, 0x5A);
            let want_big = crc::crc32(&big_logical, Kernels::detect());
            let mut want_fold = 0u64;
            for w in big_logical.chunks(8) {
                let v = if w.len() == 8 {
                    u64::from_le_bytes(w.try_into().unwrap())
                } else {
                    w.iter().map(|&b| b as u64).sum()
                };
                want_fold = want_fold.wrapping_add(v);
            }
            unsafe {
                assert_eq!(simd::wpip_verify_physical(&phys, &offs, &order, big_len, &mut suf), want_big);
                assert_eq!(simd::wpip_verify_physical_branchless(&phys, &offs, &order, big_len, &mut suf), want_big);
                assert_eq!(simd::wpip_verify_logical(&phys, &offs, &order, big_len), want_big);
                assert_eq!(simd::short_clmul_verify_logical(&phys, &offs, &order, big_len), want_big);
                assert_eq!(simd::stack_tiled_fold_only(&phys, &offs, &order), want_fold);
                let (sc, sf) = simd::stack_tiled_clmul_fold(&phys, &offs, &order);
                assert_eq!(sc, want_big);
                assert_eq!(sf, want_fold);
                // Swapping two pieces MUST fail CRC!
                let mut bad_order = order.clone();
                bad_order.swap(0, 1);
                assert_ne!(
                    simd::wpip_verify_physical_branchless(&phys, &offs, &bad_order, big_len, &mut suf),
                    want_big,
                    "piece swap escaped detection"
                );
                assert_ne!(
                    simd::short_clmul_verify_logical(&phys, &offs, &bad_order, big_len),
                    want_big,
                    "piece swap escaped short_clmul"
                );
            }
        }
    }
}
