//! Audited SIMD and algebraic collective CRC-32/BZIP2 + Fold verification kernels.
//!
//! Polynomial: P(x) = x^32 + 0x04C1_1DB7 (MSB-first, non-reflected, init = !0, final xor = !0).
//!
//! Safety (B5): Every `unsafe` SIMD function requires:
//! - `k.clmul` (PCLMULQDQ + SSE4.1 + SSSE3 + SSE2), verified via `Kernels::detect()`.
//! - For red-zone loads (`_mm_loadu_si128` on pieces of length 1..=15), the backing physical
//!   buffer `buf` MUST have at least 16 padding bytes past `data_len` (`buf.len() >= data_len + 16`).
//!   Every public entry point checks this invariant explicitly before calling an unsafe kernel.

use mibz2::{crc, Kernels};

pub const POLY: u32 = 0x04C1_1DB7;
pub const POLY_64: u64 = 0x1_04C1_1DB7;

/// Maximum local group expanded byte length for `M1a` direct-chunk local-group folding.
/// `XPOW_PAIR` covers `0..=512` (8.2 KiB in L1d).
pub const GROUP_CAP: usize = 512;

/// Compute `x^n mod P(x)` over GF(2)[x] as a 32-bit remainder.
pub const fn xpow_mod(n: u32) -> u64 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1 << 32) != 0 {
            r ^= POLY_64;
        }
        i += 1;
    }
    r
}

/// Carryless multiply two 32-bit polynomials modulo P(x) in const context.
const fn gf2_mul_mod(a: u64, b: u64) -> u64 {
    let mut res: u64 = 0;
    let mut cur = a;
    let mut mask = b;
    while mask != 0 {
        if mask & 1 != 0 {
            res ^= cur;
        }
        cur <<= 1;
        if cur & (1 << 32) != 0 {
            cur ^= POLY_64;
        }
        mask >>= 1;
    }
    res
}

/// Compute `x^n mod P(x)` by binary exponentiation (arbitrary `n`).
pub const fn xpow_mod_fast(mut n: u64) -> u64 {
    let mut res: u64 = 1;
    let mut base: u64 = 2; // x^1
    while n != 0 {
        if n & 1 != 0 {
            res = gf2_mul_mod(res, base);
        }
        base = gf2_mul_mod(base, base);
        n >>= 1;
    }
    res
}

/// Barrett constant `mu = floor(x^64 / P(x))` over GF(2)[x] (33-bit value, bit 32 is 1).
const fn compute_barrett_mu() -> u64 {
    let mut rem: u64 = 1 << 32; // x^32
    let mut q: u64 = 1 << 32; // leading x^32 term of x^64 / P(x)
    rem ^= POLY_64;
    let mut bit = 31i32;
    while bit >= 0 {
        rem <<= 1;
        if rem & (1 << 32) != 0 {
            q |= 1u64 << bit;
            rem ^= POLY_64;
        }
        bit -= 1;
    }
    q
}

pub const BARRETT_MU: u64 = compute_barrett_mu();

/// `XPOW_PAIR[t] = [x^(8*t) mod P, x^(8*(t+8)) mod P]` for `t in 0..520` (8,320 B, L1d-resident).
const fn build_xpow_pair() -> [[u64; 2]; 520] {
    let mut tbl = [[0u64; 2]; 520];
    let step = xpow_mod(8);
    let mut cur = 1u64;
    let mut cur_p8 = xpow_mod(64);
    let mut t = 0;
    while t < 520 {
        tbl[t] = [cur, cur_p8];
        cur = gf2_mul_mod(cur, step);
        cur_p8 = gf2_mul_mod(cur_p8, step);
        t += 1;
    }
    tbl
}

/// `XPOW_LO[r] = x^(8*r) mod P` for `r in 0..1024` (4 KiB L1d).
const fn build_xpow_lo() -> [u32; 1024] {
    let mut tbl = [0u32; 1024];
    let step = xpow_mod(8);
    let mut cur = 1u64;
    let mut i = 0;
    while i < 1024 {
        tbl[i] = cur as u32;
        cur = gf2_mul_mod(cur, step);
        i += 1;
    }
    tbl
}

/// `XPOW_HI[q] = x^(8*1024*q) mod P` for `q in 0..2048` (8 KiB L1d, covers 0..2 MiB).
const fn build_xpow_hi() -> [u32; 2048] {
    let mut tbl = [0u32; 2048];
    let step = xpow_mod_fast(8 * 1024);
    let mut cur = 1u64;
    let mut i = 0;
    while i < 2048 {
        tbl[i] = cur as u32;
        cur = gf2_mul_mod(cur, step);
        i += 1;
    }
    tbl
}

/// `REP_Q[r] = sum_{j=0}^{r-1} x^(8*j) mod P` for `r in 0..256` (1 KiB L1d).
/// Closed-form RLE1 run polynomial: unshifted CRC polynomial of `r` copies of byte `a` is
/// `clmul(a, REP_Q[r])` (degree <= 38 < 64, zero reduction needed).
const fn build_rep_q() -> [u32; 256] {
    let mut tbl = [0u32; 256];
    let x8 = xpow_mod(8);
    let mut cur = 0u64;
    let mut r = 0;
    while r < 256 {
        tbl[r] = cur as u32;
        cur = gf2_mul_mod(cur, x8) ^ 1;
        r += 1;
    }
    tbl
}

/// `REV_RIGHT_ALIGN[len]` shuffles a little-endian 16-byte load `[b0, b1, ..., b_{len-1}, ...]`
/// into right-aligned MSB-first polynomial layout:
/// byte 0 = `b_{len-1}` (bits 0..7), ..., byte `len-1` = `b0`, bytes `len..16` = 0.
const fn build_rev_right_align() -> [[i8; 16]; 17] {
    let mut tbl = [[-1i8; 16]; 17];
    let mut len = 0;
    while len <= 16 {
        let mut pos = 0;
        while pos < len {
            tbl[len][pos] = (len - 1 - pos) as i8;
            pos += 1;
        }
        len += 1;
    }
    tbl
}

#[repr(align(64))]
struct AlignedPairs([[u64; 2]; 520]);
#[repr(align(64))]
struct AlignedU32Lo([u32; 1024]);
#[repr(align(64))]
struct AlignedU32Hi([u32; 2048]);
#[repr(align(64))]
struct AlignedRepQ([u32; 256]);
#[repr(align(64))]
struct AlignedMasks([[i8; 16]; 17]);

static XPOW_PAIR_DATA: AlignedPairs = AlignedPairs(build_xpow_pair());
static XPOW_LO_DATA: AlignedU32Lo = AlignedU32Lo(build_xpow_lo());
static XPOW_HI_DATA: AlignedU32Hi = AlignedU32Hi(build_xpow_hi());
static REP_Q_DATA: AlignedRepQ = AlignedRepQ(build_rep_q());
static REV_MASK_DATA: AlignedMasks = AlignedMasks(build_rev_right_align());

pub const K_X64: u64 = xpow_mod(64);
pub const K_X128_LO: u64 = xpow_mod(128);
pub const K_X128_HI: u64 = xpow_mod(128 + 64);
pub const K_X512_LO: u64 = xpow_mod(512);
pub const K_X512_HI: u64 = xpow_mod(512 + 64);

/// Exact piece span descriptor `(start, len)` in a physical buffer.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: u32,
    pub len: u32,
}

/// Exact piece summary for dual-order sparse relocation-delta verification (`M3a`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PieceSummary {
    /// Unreduced 64-bit polynomial `u(x) == P_k(x) mod P(x)` (unshifted, degree <= 63).
    pub poly64: u64,
    /// Expanded byte length of this piece.
    pub len: u32,
    /// Exact 8 byte-lane sums `s[r] = sum_{t % 8 == r} P_k[t]` for phase-rotated `Fold`.
    pub fold_lanes: [u32; 8],
}

/// Persistent III's `weighted.hpp` 32x32 GF(2) bit-matrix shifter (exact reference port).
pub struct MatrixShifter {
    powers: [[u32; 32]; 32],
}

impl MatrixShifter {
    pub fn new() -> Self {
        let mut powers = [[0u32; 32]; 32];
        let mut j = 0;
        while j < 32 {
            // feed(1 << j, 0) in CRC-32/BZIP2
            let mut s = 1u32 << j;
            s = (s << 8) ^ crc::update_bytewise(0, &[(s >> 24) as u8]);
            // Note: crc::update_bytewise(1 << j, &[0]) directly computes feed(1 << j, 0).
            powers[0][j] = crc::update_bytewise(1u32 << j, &[0]);
            let _ = s;
            j += 1;
        }
        let mut k = 1;
        while k < 32 {
            let mut j = 0;
            while j < 32 {
                powers[k][j] = Self::apply(&powers[k - 1], powers[k - 1][j]);
                j += 1;
            }
            k += 1;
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
    pub fn shift(&self, mut x: u32, mut n: u32) -> u32 {
        while n != 0 {
            x = Self::apply(&self.powers[n.trailing_zeros() as usize], x);
            n &= n - 1;
        }
        x
    }
}

/// Exact 8-lane byte-residue sum for a slice `bytes` (for `Fold` phase homomorphism).
/// Uses SSE2 16-byte inner `u16` lane accumulation (up to 128 chunks per widen) on x86_64.
#[inline]
pub fn slice_fold_lanes(bytes: &[u8]) -> [u32; 8] {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: SSE2 is architecturally mandatory on x86_64.
        return unsafe { slice_fold_lanes_sse2(bytes) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    slice_fold_lanes_scalar(bytes)
}

#[allow(dead_code)]
#[inline]
fn slice_fold_lanes_scalar(bytes: &[u8]) -> [u32; 8] {
    let mut s = [0u64; 8];
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        s[0] += c[0] as u64;
        s[1] += c[1] as u64;
        s[2] += c[2] as u64;
        s[3] += c[3] as u64;
        s[4] += c[4] as u64;
        s[5] += c[5] as u64;
        s[6] += c[6] as u64;
        s[7] += c[7] as u64;
    }
    for (i, &b) in chunks.remainder().iter().enumerate() {
        s[i] += b as u64;
    }
    [
        s[0] as u32,
        s[1] as u32,
        s[2] as u32,
        s[3] as u32,
        s[4] as u32,
        s[5] as u32,
        s[6] as u32,
        s[7] as u32,
    ]
}

#[cfg(target_arch = "x86_64")]
#[inline]
unsafe fn slice_fold_lanes_sse2(bytes: &[u8]) -> [u32; 8] {
    use std::arch::x86_64::*;
    let zero = _mm_setzero_si128();
    let mut acc32_lo = zero;
    let mut acc32_hi = zero;
    let mut p = bytes.as_ptr();
    let mut rem = bytes.len();

    while rem >= 16 {
        let batch = (rem / 16).min(128);
        let mut acc16 = zero;
        for _ in 0..batch {
            let v = _mm_loadu_si128(p as *const __m128i);
            let lo16 = _mm_unpacklo_epi8(v, zero);
            let hi16 = _mm_unpackhi_epi8(v, zero);
            acc16 = _mm_add_epi16(acc16, _mm_add_epi16(lo16, hi16));
            p = p.add(16);
        }
        acc32_lo = _mm_add_epi32(acc32_lo, _mm_unpacklo_epi16(acc16, zero));
        acc32_hi = _mm_add_epi32(acc32_hi, _mm_unpackhi_epi16(acc16, zero));
        rem -= batch * 16;
    }
    let mut out = [0u32; 8];
    _mm_storeu_si128(out.as_mut_ptr() as *mut __m128i, acc32_lo);
    _mm_storeu_si128(out.as_mut_ptr().add(4) as *mut __m128i, acc32_hi);

    let tail = &bytes[bytes.len() - rem..];
    if tail.len() >= 8 {
        for i in 0..8 {
            out[i] += tail[i] as u32;
        }
        for (i, &b) in tail[8..].iter().enumerate() {
            out[i] += b as u32;
        }
    } else {
        for (i, &b) in tail.iter().enumerate() {
            out[i] += b as u32;
        }
    }
    out
}

/// Combine 8 phase-aligned byte sums + block-end partial word (0..7 bytes) into exact `Fold`.
#[inline]
pub fn finalize_fold_lanes(lanes: &[u64; 8], tail_bytes: &[u8]) -> u64 {
    let mut sum = 0u64;
    for j in 0..8 {
        sum = sum.wrapping_add(lanes[j].wrapping_shl((j * 8) as u32));
    }
    for &b in tail_bytes {
        sum = sum.wrapping_add(u64::from(b));
    }
    sum
}

/// Accumulate `bytes` into `lanes` shifted by logical start phase `phase = start_offset & 7`,
/// stopping before `whole_end = total_len & !7` (caller handles the final `< 8` bytes).
#[inline]
pub fn accumulate_fold_phase_scalar(lanes: &mut [u64; 8], bytes: &[u8], phase: usize) {
    let local = slice_fold_lanes(bytes);
    for r in 0..8 {
        lanes[(r + phase) & 7] += local[r] as u64;
    }
}

/// Exact table-lookup count under shipped `src/crc.rs` (`update_with`) for a slice of `n` bytes.
#[inline]
pub fn shipped_table_lookups(n: usize) -> usize {
    if n < 64 {
        n
    } else {
        64 + (n % 64)
    }
}

/// Operation counter struct for exact algorithmic accounting.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpCounts {
    pub table_lookups: u64,
    pub clmuls: u64,
    pub barretts: u64,
    pub pieces_processed: u64,
    pub groups_processed: u64,
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;

    /// Reduce a 64-bit value `r64` (degree <= 63) modulo `P(x)` via Barrett reduction (2 clmuls).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn barrett_reduce_64(r64: u64) -> u32 {
        let v = _mm_cvtsi64_si128(r64 as i64);
        let hi = _mm_srli_epi64(v, 32);
        let mu = _mm_cvtsi64_si128(BARRETT_MU as i64);
        let poly = _mm_cvtsi64_si128(POLY_64 as i64);
        // q = floor(r64 / P) = (hi * mu) >> 32
        let q = _mm_srli_epi64(_mm_clmulepi64_si128(hi, mu, 0x00), 32);
        let qp = _mm_clmulepi64_si128(q, poly, 0x00);
        (_mm_cvtsi128_si64(_mm_xor_si128(v, qp)) as u64) as u32
    }

    /// Compute `(u(x) * x^32) mod P(x)` from an unshifted 64-bit polynomial `u` (degree <= 63).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn shift32_and_barrett_64(u: u64) -> u32 {
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        let hi = _mm_cvtsi64_si128((u >> 32) as i64);
        let fold = _mm_cvtsi128_si64(_mm_clmulepi64_si128(hi, kx64, 0x00)) as u64;
        let r64 = fold ^ ((u & 0xFFFF_FFFF) << 32);
        barrett_reduce_64(r64)
    }

    /// Collapse a 128-bit polynomial `acc` (degree <= 127) to a 64-bit polynomial `u` (degree <= 63).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn collapse_128_to_64(acc: __m128i) -> u64 {
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        // hi64 * (x^64 mod P) ^ lo64 -> degree <= 94 (95 bits)
        let t = _mm_xor_si128(_mm_clmulepi64_si128(acc, kx64, 0x01), _mm_move_epi64(acc));
        // hi32(t) * (x^64 mod P) ^ lo64(t) -> degree <= 63 (64 bits)
        let u = _mm_xor_si128(_mm_clmulepi64_si128(t, kx64, 0x01), t);
        _mm_cvtsi128_si64(u) as u64
    }

    /// Collapse a 95-bit polynomial `acc` (degree <= 94, bits 96..127 == 0) to 64 bits (1 clmul!).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn collapse_95_to_64(acc: __m128i) -> u64 {
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        let u = _mm_xor_si128(_mm_clmulepi64_si128(acc, kx64, 0x01), acc);
        _mm_cvtsi128_si64(u) as u64
    }

    /// Compute `x^(8*s) mod P` (32-bit exact) for arbitrary `s` using 2-level L1d tables.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn xpow_bytes_exact(s: usize) -> u32 {
        if s < 1024 {
            return XPOW_LO_DATA.0[s];
        }
        let q = s >> 10;
        let r = s & 1023;
        let hi = if q < 2048 {
            XPOW_HI_DATA.0[q] as u64
        } else {
            xpow_mod_fast((q as u64) * 8 * 1024)
        };
        let lo = XPOW_LO_DATA.0[r] as u64;
        let prod = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
            _mm_cvtsi64_si128(hi as i64),
            _mm_cvtsi64_si128(lo as i64),
            0x00,
        )) as u64;
        barrett_reduce_64(prod)
    }

    /// Compute UNREDUCED 63-bit weight `w == x^(8*s) mod P` (degree <= 62, 1 clmul, NO Barrett!).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn xpow_bytes_unreduced63(s: usize) -> __m128i {
        let q = s >> 10;
        let r = s & 1023;
        let hi = if q < 2048 {
            XPOW_HI_DATA.0[q] as i64
        } else {
            xpow_mod_fast((q as u64) * 8 * 1024) as i64
        };
        let lo = XPOW_LO_DATA.0[r] as i64;
        _mm_clmulepi64_si128(_mm_cvtsi64_si128(hi), _mm_cvtsi64_si128(lo), 0x00)
    }

    /// Finalize an unshifted 64-bit block polynomial `u64_poly == M(x) mod P(x)` of total length
    /// `total_len` into exact CRC-32/BZIP2 (including init = !0 and final xor = !0).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn finalize_block_crc_from_u64(u64_poly: u64, total_len: usize) -> u32 {
        let r0 = shift32_and_barrett_64(u64_poly);
        let wn = xpow_bytes_exact(total_len) as u64;
        let init_prod = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
            _mm_cvtsi64_si128(0xFFFF_FFFFi64),
            _mm_cvtsi64_si128(wn as i64),
            0x00,
        )) as u64;
        let s0_shifted = barrett_reduce_64(init_prod);
        !(s0_shifted ^ r0)
    }

    /// Load `len` bytes (`1 <= len <= 16`) from `p` (with >=16B trailing red zone) right-aligned
    /// in MSB-first polynomial layout.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    unsafe fn load_right_aligned(p: *const u8, len: usize) -> __m128i {
        let raw = _mm_loadu_si128(p as *const __m128i);
        let mask = _mm_loadu_si128(REV_MASK_DATA.0.as_ptr().add(len) as *const __m128i);
        _mm_shuffle_epi8(raw, mask)
    }

    /// Directly accumulate a slice `p[0..len]` whose right end sits at distance `suffix_t` bytes
    /// from the group end (`suffix_t + len <= 512`) into dual 95-bit accumulators `(acc0, acc1)`.
    /// Requires `p` to have >=16B trailing red zone.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    unsafe fn direct_accum_slice_into_group(
        mut p: *const u8,
        mut len: usize,
        suffix_t: usize,
        acc0: &mut __m128i,
        acc1: &mut __m128i,
        rev16: __m128i,
    ) {
        let pairs = XPOW_PAIR_DATA.0.as_ptr();
        let mut t = suffix_t + len;

        // 4-chunk unrolled depth-1 direct weighting for medium pieces (64..512 B)
        while len >= 64 {
            let v0 = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev16);
            let v1 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(16) as *const __m128i), rev16);
            let v2 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(32) as *const __m128i), rev16);
            let v3 = _mm_shuffle_epi8(_mm_loadu_si128(p.add(48) as *const __m128i), rev16);
            let k0 = _mm_loadu_si128(pairs.add(t - 16) as *const __m128i);
            let k1 = _mm_loadu_si128(pairs.add(t - 32) as *const __m128i);
            let k2 = _mm_loadu_si128(pairs.add(t - 48) as *const __m128i);
            let k3 = _mm_loadu_si128(pairs.add(t - 64) as *const __m128i);

            let h0 = _mm_clmulepi64_si128(v0, k0, 0x11);
            let l0 = _mm_clmulepi64_si128(v0, k0, 0x00);
            let h1 = _mm_clmulepi64_si128(v1, k1, 0x11);
            let l1 = _mm_clmulepi64_si128(v1, k1, 0x00);
            let h2 = _mm_clmulepi64_si128(v2, k2, 0x11);
            let l2 = _mm_clmulepi64_si128(v2, k2, 0x00);
            let h3 = _mm_clmulepi64_si128(v3, k3, 0x11);
            let l3 = _mm_clmulepi64_si128(v3, k3, 0x00);

            *acc0 = _mm_xor_si128(*acc0, _mm_xor_si128(_mm_xor_si128(h0, h1), _mm_xor_si128(h2, h3)));
            *acc1 = _mm_xor_si128(*acc1, _mm_xor_si128(_mm_xor_si128(l0, l1), _mm_xor_si128(l2, l3)));
            p = p.add(64);
            len -= 64;
            t -= 64;
        }
        while len >= 16 {
            t -= 16;
            let v = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev16);
            let k = _mm_loadu_si128(pairs.add(t) as *const __m128i);
            *acc0 = _mm_xor_si128(*acc0, _mm_clmulepi64_si128(v, k, 0x11));
            *acc1 = _mm_xor_si128(*acc1, _mm_clmulepi64_si128(v, k, 0x00));
            p = p.add(16);
            len -= 16;
        }
        if len > 0 {
            let v = load_right_aligned(p, len);
            let k = _mm_loadu_si128(pairs.add(suffix_t) as *const __m128i);
            *acc1 = _mm_xor_si128(*acc1, _mm_clmulepi64_si128(v, k, 0x00));
            if len > 8 {
                *acc0 = _mm_xor_si128(*acc0, _mm_clmulepi64_si128(v, k, 0x11));
            }
        }
    }

    /// Fold an arbitrary-length slice `p[0..len]` (>= 128 B) into an unshifted 64-bit polynomial
    /// `u64 == P(x) mod P(x)` with ZERO table lookups and ZERO Barrett reductions!
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fold_long_piece_to_u64(p: *const u8, len: usize) -> u64 {
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        if len < 128 {
            let mut acc0 = _mm_setzero_si128();
            let mut acc1 = _mm_setzero_si128();
            direct_accum_slice_into_group(p, len, 0, &mut acc0, &mut acc1, rev16);
            return collapse_95_to_64(_mm_xor_si128(acc0, acc1));
        }
        let blocks = len / 64;
        let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev16);
        let mut x0 = ld(p);
        let mut x1 = ld(p.add(16));
        let mut x2 = ld(p.add(32));
        let mut x3 = ld(p.add(48));
        let k512 = _mm_set_epi64x(K_X512_HI as i64, K_X512_LO as i64);
        let fold = |x: __m128i, y: __m128i| {
            let h = _mm_clmulepi64_si128(x, k512, 0x11);
            let l = _mm_clmulepi64_si128(x, k512, 0x00);
            _mm_xor_si128(_mm_xor_si128(h, l), y)
        };
        for b in 1..blocks {
            let q = p.add(b * 64);
            x0 = fold(x0, ld(q));
            x1 = fold(x1, ld(q.add(16)));
            x2 = fold(x2, ld(q.add(32)));
            x3 = fold(x3, ld(q.add(48)));
        }
        let rem = len - blocks * 64;
        let pairs = XPOW_PAIR_DATA.0.as_ptr();
        let k0 = _mm_loadu_si128(pairs.add(rem + 48) as *const __m128i);
        let k1 = _mm_loadu_si128(pairs.add(rem + 32) as *const __m128i);
        let k2 = _mm_loadu_si128(pairs.add(rem + 16) as *const __m128i);
        let k3 = _mm_loadu_si128(pairs.add(rem) as *const __m128i);

        let mut acc0 = _mm_xor_si128(
            _mm_xor_si128(_mm_clmulepi64_si128(x0, k0, 0x11), _mm_clmulepi64_si128(x1, k1, 0x11)),
            _mm_xor_si128(_mm_clmulepi64_si128(x2, k2, 0x11), _mm_clmulepi64_si128(x3, k3, 0x11)),
        );
        let mut acc1 = _mm_xor_si128(
            _mm_xor_si128(_mm_clmulepi64_si128(x0, k0, 0x00), _mm_clmulepi64_si128(x1, k1, 0x00)),
            _mm_xor_si128(_mm_clmulepi64_si128(x2, k2, 0x00), _mm_clmulepi64_si128(x3, k3, 0x00)),
        );
        if rem > 0 {
            direct_accum_slice_into_group(
                p.add(blocks * 64),
                rem,
                0,
                &mut acc0,
                &mut acc1,
                rev16,
            );
        }
        collapse_95_to_64(_mm_xor_si128(acc0, acc1))
    }

    /// **A2 (Strong individual short-piece baseline)**: 16B PCLMULQDQ + per-piece Barrett
    /// update (`state -> state`), zero cross-piece collective algebra.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn short16_clmul_barrett_update(state: u32, p: *const u8, len: usize) -> u32 {
        if len == 0 {
            return state;
        }
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        if len >= 128 {
            let u = fold_long_piece_to_u64(p, len);
            let r0 = shift32_and_barrett_64(u);
            let wn = xpow_bytes_exact(len) as u64;
            let sp = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
                _mm_cvtsi64_si128(state as i64),
                _mm_cvtsi64_si128(wn as i64),
                0x00,
            )) as u64;
            return barrett_reduce_64(sp) ^ r0;
        }
        // 16B serial 1-lane PCLMULQDQ + per-piece Barrett
        let k128 = _mm_set_epi64x(K_X128_HI as i64, K_X128_LO as i64);
        let mut off: usize;
        let mut x = if len >= 16 {
            let v = _mm_shuffle_epi8(_mm_loadu_si128(p as *const __m128i), rev16);
            off = 16;
            _mm_xor_si128(v, _mm_set_epi32(state as i32, 0, 0, 0))
        } else {
            // len in 1..15: state * x^(8*len) ^ piece(x) * x^32 mod P
            let v = load_right_aligned(p, len);
            let u = collapse_128_to_64(v);
            let r0 = shift32_and_barrett_64(u);
            let wn = XPOW_LO_DATA.0[len] as u64;
            let sp = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
                _mm_cvtsi64_si128(state as i64),
                _mm_cvtsi64_si128(wn as i64),
                0x00,
            )) as u64;
            return barrett_reduce_64(sp) ^ r0;
        };
        while off + 16 <= len {
            let y = _mm_shuffle_epi8(_mm_loadu_si128(p.add(off) as *const __m128i), rev16);
            let h = _mm_clmulepi64_si128(x, k128, 0x11);
            let l = _mm_clmulepi64_si128(x, k128, 0x00);
            x = _mm_xor_si128(_mm_xor_si128(h, l), y);
            off += 16;
        }
        let rem = len - off;
        let u = collapse_128_to_64(x);
        if rem == 0 {
            shift32_and_barrett_64(u)
        } else {
            let r_prefix = shift32_and_barrett_64(u);
            let v = load_right_aligned(p.add(off), rem);
            let u_tail = collapse_128_to_64(v);
            let r_tail = shift32_and_barrett_64(u_tail);
            let wn = XPOW_LO_DATA.0[rem] as u64;
            let sp = _mm_cvtsi128_si64(_mm_clmulepi64_si128(
                _mm_cvtsi64_si128(r_prefix as i64),
                _mm_cvtsi64_si128(wn as i64),
                0x00,
            )) as u64;
            barrett_reduce_64(sp) ^ r_tail
        }
    }

    /// **M1a (`direct-chunk-local-group-clmul`, logical streaming)**:
    /// Groups consecutive logical pieces up to `GROUP_CAP` (512 B), directly weighting every
    /// 8B/16B chunk via the 8 KiB L1d `XPOW_PAIR` table into dual 95-bit accumulators.
    /// Zero prefix-sum pass, zero per-piece reductions, zero byte lookup tables, 1 Barrett/block!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_local_group_logical(
        buf: *const u8,
        spans: &[Span],
        order: &[u16],
        total_len: usize,
    ) -> u32 {
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        let mut running_u64 = 0u64;
        let mut idx = 0usize;
        let n = order.len();

        while idx < n {
            let first = spans[order[idx] as usize];
            let first_start = first.start as usize;
            let first_len = first.len as usize;
            if first_len > GROUP_CAP {
                assert!(first_start + first_len <= total_len);
                // Single long piece (> 512 B): 4-lane 64B fold directly to u64, combine with running
                let piece_u64 = fold_long_piece_to_u64(buf.add(first_start), first_len);
                if running_u64 != 0 {
                    let w = xpow_bytes_unreduced63(first_len);
                    let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), w, 0x00);
                    running_u64 = collapse_128_to_64(shifted) ^ piece_u64;
                } else {
                    running_u64 = piece_u64;
                }
                idx += 1;
                continue;
            }
            // Greedily pack consecutive logical pieces into one local group of total length <= GROUP_CAP
            let group_start = idx;
            let mut group_len = first_len;
            idx += 1;
            while idx < n {
                let next_len = spans[order[idx] as usize].len as usize;
                if group_len + next_len > GROUP_CAP {
                    break;
                }
                group_len += next_len;
                idx += 1;
            }
            // Direct chunk-weight all pieces in [group_start..idx) into dual 95-bit accumulators!
            let mut acc0 = _mm_setzero_si128();
            let mut acc1 = _mm_setzero_si128();
            let mut rem_suffix = group_len;
            for &ord in &order[group_start..idx] {
                let sp = spans[ord as usize];
                let pstart = sp.start as usize;
                let plen = sp.len as usize;
                rem_suffix -= plen;
                if plen > 0 {
                    assert!(pstart + plen <= total_len);
                    direct_accum_slice_into_group(
                        buf.add(pstart),
                        plen,
                        rem_suffix,
                        &mut acc0,
                        &mut acc1,
                        rev16,
                    );
                }
            }
            // Combine running_u64 * XPOW[group_len] ^ (acc0 ^ acc1) and collapse 95b -> 64b (2 clmuls!)
            let g_acc = _mm_xor_si128(acc0, acc1);
            let combined = if running_u64 != 0 {
                let wg = _mm_cvtsi64_si128(XPOW_PAIR_DATA.0[group_len][0] as i64);
                let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), wg, 0x00);
                _mm_xor_si128(shifted, g_acc)
            } else {
                g_acc
            };
            let u = _mm_xor_si128(_mm_clmulepi64_si128(combined, kx64, 0x01), combined);
            running_u64 = _mm_cvtsi128_si64(u) as u64;
        }
        finalize_block_crc_from_u64(running_u64, total_len)
    }

    /// **M1a-u32**: Same as `direct_chunk_local_group_logical`, accepting `&[u32]` piece indices
    /// (for W3's blocks with > 65,535 pieces, up to 186,672 pieces/block).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_local_group_logical_u32(
        buf: *const u8,
        spans: &[Span],
        order: &[u32],
        total_len: usize,
    ) -> u32 {
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        let mut running_u64 = 0u64;
        let mut idx = 0usize;
        let n = order.len();

        while idx < n {
            let first = spans[order[idx] as usize];
            let first_start = first.start as usize;
            let first_len = first.len as usize;
            if first_len > GROUP_CAP {
                assert!(first_start + first_len <= total_len);
                let piece_u64 = fold_long_piece_to_u64(buf.add(first_start), first_len);
                if running_u64 != 0 {
                    let w = xpow_bytes_unreduced63(first_len);
                    let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), w, 0x00);
                    running_u64 = collapse_128_to_64(shifted) ^ piece_u64;
                } else {
                    running_u64 = piece_u64;
                }
                idx += 1;
                continue;
            }
            let group_start = idx;
            let mut group_len = first_len;
            idx += 1;
            while idx < n {
                let next_len = spans[order[idx] as usize].len as usize;
                if group_len + next_len > GROUP_CAP {
                    break;
                }
                group_len += next_len;
                idx += 1;
            }
            let mut acc0 = _mm_setzero_si128();
            let mut acc1 = _mm_setzero_si128();
            let mut rem_suffix = group_len;
            for &ord in &order[group_start..idx] {
                let sp = spans[ord as usize];
                let pstart = sp.start as usize;
                let plen = sp.len as usize;
                rem_suffix -= plen;
                if plen > 0 {
                    assert!(pstart + plen <= total_len);
                    direct_accum_slice_into_group(
                        buf.add(pstart),
                        plen,
                        rem_suffix,
                        &mut acc0,
                        &mut acc1,
                        rev16,
                    );
                }
            }
            let g_acc = _mm_xor_si128(acc0, acc1);
            let combined = if running_u64 != 0 {
                let wg = _mm_cvtsi64_si128(XPOW_PAIR_DATA.0[group_len][0] as i64);
                let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), wg, 0x00);
                _mm_xor_si128(shifted, g_acc)
            } else {
                g_acc
            };
            let u = _mm_xor_si128(_mm_clmulepi64_si128(combined, kx64, 0x01), combined);
            running_u64 = _mm_cvtsi128_si64(u) as u64;
        }
        finalize_block_crc_from_u64(running_u64, total_len)
    }

    /// **M1b (`direct-chunk-phys-order`)**:
    /// Strictly sequential physical-order scan over `spans[0..K]` (zero logical scatter reads!).
    /// Charges the full `suffix_bytes` acquisition pass inside this function.
    /// Uses direct chunk weighting for `< 128 B` pieces, 4-lane 64B fold for `>= 128 B` pieces,
    /// unreduced 63-bit global suffix weights (`degree <= 125 < 128`), and 1 Barrett per block!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_physical_order(
        buf: *const u8,
        spans: &[Span],
        order: &[u16],
        total_len: usize,
        coalesce: bool,
        suffix_scratch: &mut Vec<u32>,
    ) -> u32 {
        // Acquisition: compute logical suffix length for every physical piece id (charged!)
        let k = spans.len();
        assert_eq!(order.len(), k);
        suffix_scratch.resize(k, 0);
        let mut suf = total_len;
        for &ord in order {
            let pid = ord as usize;
            suf = suf.checked_sub(spans[pid].len as usize).expect("order sum > total_len");
            suffix_scratch[pid] = suf as u32;
        }
        assert_eq!(suf, 0);

        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let mut block_acc = _mm_setzero_si128();
        let mut i = 0usize;

        while i < k {
            let start = spans[i].start as usize;
            let mut len = spans[i].len as usize;
            let mut end_suffix = suffix_scratch[i] as usize;
            i += 1;

            if coalesce {
                // Coalesce adjacent physical pieces that are ALSO adjacent in logical order!
                // Physical adjacency: spans[i].start == start + len
                // Logical adjacency:  suffix[i] + spans[i].len == end_suffix
                while i < k {
                    let next = spans[i];
                    let nlen = next.len as usize;
                    let nsuf = suffix_scratch[i] as usize;
                    if next.start as usize == start + len && nsuf + nlen == end_suffix {
                        len += nlen;
                        end_suffix = nsuf;
                        i += 1;
                    } else {
                        break;
                    }
                }
            }

            if len == 0 {
                continue;
            }
            assert!(start + len <= total_len);
            let u64_piece = if len <= 8 {
                let v = load_right_aligned(buf.add(start), len);
                _mm_cvtsi128_si64(v) as u64
            } else if len < 128 {
                let mut acc0 = _mm_setzero_si128();
                let mut acc1 = _mm_setzero_si128();
                direct_accum_slice_into_group(buf.add(start), len, 0, &mut acc0, &mut acc1, rev16);
                collapse_95_to_64(_mm_xor_si128(acc0, acc1))
            } else {
                fold_long_piece_to_u64(buf.add(start), len)
            };
            let w63 = xpow_bytes_unreduced63(end_suffix);
            let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(u64_piece as i64), w63, 0x00);
            block_acc = _mm_xor_si128(block_acc, prod);
        }
        let u64_block = collapse_128_to_64(block_acc);
        finalize_block_crc_from_u64(u64_block, total_len)
    }

    /// **M1b-u32**: Same as `direct_chunk_physical_order`, accepting `&[u32]` order indices (for W3).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_physical_order_u32(
        buf: *const u8,
        spans: &[Span],
        order: &[u32],
        total_len: usize,
        suffix_scratch: &mut Vec<u32>,
    ) -> u32 {
        let k = spans.len();
        assert_eq!(order.len(), k);
        suffix_scratch.resize(k, 0);
        let mut suf = total_len;
        for &ord in order {
            let pid = ord as usize;
            suf = suf.checked_sub(spans[pid].len as usize).expect("order sum > total_len");
            suffix_scratch[pid] = suf as u32;
        }
        assert_eq!(suf, 0);

        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let mut block_acc = _mm_setzero_si128();

        for i in 0..k {
            let start = spans[i].start as usize;
            let len = spans[i].len as usize;
            if len == 0 {
                continue;
            }
            assert!(start + len <= total_len);
            let end_suffix = suffix_scratch[i] as usize;
            let u64_piece = if len <= 8 {
                let v = load_right_aligned(buf.add(start), len);
                _mm_cvtsi128_si64(v) as u64
            } else if len < 128 {
                let mut acc0 = _mm_setzero_si128();
                let mut acc1 = _mm_setzero_si128();
                direct_accum_slice_into_group(buf.add(start), len, 0, &mut acc0, &mut acc1, rev16);
                collapse_95_to_64(_mm_xor_si128(acc0, acc1))
            } else {
                fold_long_piece_to_u64(buf.add(start), len)
            };
            let w63 = xpow_bytes_unreduced63(end_suffix);
            let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(u64_piece as i64), w63, 0x00);
            block_acc = _mm_xor_si128(block_acc, prod);
        }
        let u64_block = collapse_128_to_64(block_acc);
        finalize_block_crc_from_u64(u64_block, total_len)
    }

    /// **M1b-joint (`direct-chunk-phys-order` + physical-order phase-aligned `Fold`)**:
    /// Computes BOTH exact CRC-32/BZIP2 AND exact `Fold` in ONE strictly sequential physical-order
    /// pass (zero logical scatter reads for either CRC or Fold!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_physical_joint_fold(
        buf: &[u8],
        spans: &[Span],
        order: &[u16],
        total_len: usize,
        suffix_scratch: &mut Vec<u32>,
    ) -> (u32, u64) {
        let k = spans.len();
        assert_eq!(order.len(), k);
        suffix_scratch.resize(k, 0);
        let mut suf = total_len;
        for &ord in order {
            let pid = ord as usize;
            suf = suf.checked_sub(spans[pid].len as usize).expect("order sum > total_len");
            suffix_scratch[pid] = suf as u32;
        }
        assert_eq!(suf, 0);

        let whole_end = total_len & !7;
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let pbase = buf.as_ptr();
        let mut block_acc = _mm_setzero_si128();
        let mut fold_lanes = [0u64; 8];
        let mut tail_sum = 0u64;

        for i in 0..k {
            let start = spans[i].start as usize;
            let len = spans[i].len as usize;
            let end_suffix = suffix_scratch[i] as usize;
            if len == 0 {
                continue;
            }
            assert!(start + len <= total_len);
            // Logical start offset of this piece
            let log_start = total_len - end_suffix - len;
            let slice = &buf[start..start + len];

            // 1. CRC (direct chunk-weighted physical order)
            let u64_piece = if len <= 8 {
                let v = load_right_aligned(pbase.add(start), len);
                _mm_cvtsi128_si64(v) as u64
            } else if len < 128 {
                let mut acc0 = _mm_setzero_si128();
                let mut acc1 = _mm_setzero_si128();
                direct_accum_slice_into_group(pbase.add(start), len, 0, &mut acc0, &mut acc1, rev16);
                collapse_95_to_64(_mm_xor_si128(acc0, acc1))
            } else {
                fold_long_piece_to_u64(pbase.add(start), len)
            };
            let w63 = xpow_bytes_unreduced63(end_suffix);
            let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(u64_piece as i64), w63, 0x00);
            block_acc = _mm_xor_si128(block_acc, prod);

            // 2. Fold (phase-aligned 8-lane sum, zero logical scatter!)
            if log_start + len <= whole_end {
                accumulate_fold_phase_scalar(&mut fold_lanes, slice, log_start & 7);
            } else if log_start >= whole_end {
                for &b in slice {
                    tail_sum = tail_sum.wrapping_add(u64::from(b));
                }
            } else {
                let split = whole_end - log_start;
                accumulate_fold_phase_scalar(&mut fold_lanes, &slice[..split], log_start & 7);
                for &b in &slice[split..] {
                    tail_sum = tail_sum.wrapping_add(u64::from(b));
                }
            }
        }
        let u64_block = collapse_128_to_64(block_acc);
        let crc_val = finalize_block_crc_from_u64(u64_block, total_len);
        let mut fold_val = tail_sum;
        for j in 0..8 {
            fold_val = fold_val.wrapping_add(fold_lanes[j].wrapping_shl((j * 8) as u32));
        }
        (crc_val, fold_val)
    }

    /// **M3a Pass 1**: Build per-piece `PieceSummary` (`poly64`, `len`, `fold_lanes[8]`) in one
    /// strictly sequential physical-order pass over `buf` + `spans`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn build_piece_summaries_physical(
        buf: &[u8],
        data_len: usize,
        spans: &[Span],
        out: &mut Vec<PieceSummary>,
    ) {
        out.clear();
        out.reserve(spans.len());
        let pbase = buf.as_ptr();
        for &sp in spans {
            let start = sp.start as usize;
            let len = sp.len as usize;
            assert!(start + len <= data_len);
            let poly64 = if len == 0 {
                0
            } else {
                fold_long_piece_to_u64(pbase.add(start), len)
            };
            let fold_lanes = slice_fold_lanes(&buf[start..start + len]);
            out.push(PieceSummary {
                poly64,
                len: sp.len,
                fold_lanes,
            });
        }
    }

    /// **M3a Pass 1+**: Evaluate any order `order` from prebuilt `summaries` (zero payload reads
    /// except at most 7 tail bytes at the end of the block for `Fold`).
    /// Also records `suffixes_out` so a subsequent order can use **sparse relocation-delta**!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn verify_order_from_summaries(
        buf: &[u8],
        spans: &[Span],
        summaries: &[PieceSummary],
        order: &[u16],
        total_len: usize,
        suffixes_out: &mut Vec<u32>,
    ) -> (u32, u64, __m128i) {
        let k = summaries.len();
        assert_eq!(order.len(), k);
        suffixes_out.resize(k, 0);
        let whole_end = total_len & !7;
        let mut block_acc = _mm_setzero_si128();
        let mut fold_lanes = [0u64; 8];
        let mut tail_sum = 0u64;
        let mut pos = 0usize;

        for &ord in order {
            let pid = ord as usize;
            let sm = &summaries[pid];
            let len = sm.len as usize;
            let end_suffix = total_len
                .checked_sub(pos + len)
                .expect("order sum > total_len");
            suffixes_out[pid] = end_suffix as u32;

            // CRC contribution
            if len > 0 {
                let w63 = xpow_bytes_unreduced63(end_suffix);
                let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(sm.poly64 as i64), w63, 0x00);
                block_acc = _mm_xor_si128(block_acc, prod);
            }
            // Fold contribution (from cached 8-lane sums unless piece crosses final <8B block tail!)
            if pos + len <= whole_end {
                let phase = pos & 7;
                for r in 0..8 {
                    fold_lanes[(r + phase) & 7] += sm.fold_lanes[r] as u64;
                }
            } else {
                let start = spans[pid].start as usize;
                let slice = &buf[start..start + len];
                if pos >= whole_end {
                    for &b in slice {
                        tail_sum = tail_sum.wrapping_add(u64::from(b));
                    }
                } else {
                    let split = whole_end - pos;
                    accumulate_fold_phase_scalar(&mut fold_lanes, &slice[..split], pos & 7);
                    for &b in &slice[split..] {
                        tail_sum = tail_sum.wrapping_add(u64::from(b));
                    }
                }
            }
            pos += len;
        }
        assert_eq!(pos, total_len);
        let u64_block = collapse_128_to_64(block_acc);
        let crc_val = finalize_block_crc_from_u64(u64_block, total_len);
        let mut fold_val = tail_sum;
        for j in 0..8 {
            fold_val = fold_val.wrapping_add(fold_lanes[j].wrapping_shl((j * 8) as u32));
        }
        (crc_val, fold_val, block_acc)
    }

    /// **M3a Pass 2 (Sparse Relocation-Delta Multi-Order Verification)**:
    /// Given Order 0's unreduced `base_acc` and `base_suffixes`, verify Order 1 by XORing ONLY
    /// pieces whose logical suffix changed (`new_suffix != old_suffix`), reading ZERO payload bytes
    /// (except at most the final 0..7 bytes of the block for `Fold`)!
    /// Returns `(crc1, fold1, moved_pieces_count)`.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn verify_alternate_order_sparse_delta(
        buf: &[u8],
        spans: &[Span],
        summaries: &[PieceSummary],
        base_acc: __m128i,
        base_suffixes: &[u32],
        alt_order: &[u16],
        total_len: usize,
    ) -> (u32, u64, usize) {
        let whole_end = total_len & !7;
        let mut acc = base_acc;
        let mut fold_lanes = [0u64; 8];
        let mut tail_sum = 0u64;
        let mut pos = 0usize;
        let mut moved = 0usize;

        for &ord in alt_order {
            let pid = ord as usize;
            let sm = &summaries[pid];
            let len = sm.len as usize;
            let new_suf = total_len
                .checked_sub(pos + len)
                .expect("alt_order sum > total_len");
            let old_suf = base_suffixes[pid] as usize;

            if new_suf != old_suf && len > 0 {
                moved += 1;
                // Delta weight: w(new_suf) ^ w(old_suf), both unreduced 63-bit -> XOR is degree <= 62!
                let w_delta = _mm_xor_si128(
                    xpow_bytes_unreduced63(new_suf),
                    xpow_bytes_unreduced63(old_suf),
                );
                let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(sm.poly64 as i64), w_delta, 0x00);
                acc = _mm_xor_si128(acc, prod);
            }
            if pos + len <= whole_end {
                let phase = pos & 7;
                for r in 0..8 {
                    fold_lanes[(r + phase) & 7] += sm.fold_lanes[r] as u64;
                }
            } else {
                let start = spans[pid].start as usize;
                let slice = &buf[start..start + len];
                if pos >= whole_end {
                    for &b in slice {
                        tail_sum = tail_sum.wrapping_add(u64::from(b));
                    }
                } else {
                    let split = whole_end - pos;
                    accumulate_fold_phase_scalar(&mut fold_lanes, &slice[..split], pos & 7);
                    for &b in &slice[split..] {
                        tail_sum = tail_sum.wrapping_add(u64::from(b));
                    }
                }
            }
            pos += len;
        }
        assert_eq!(pos, total_len);
        let u64_block = collapse_128_to_64(acc);
        let crc_val = finalize_block_crc_from_u64(u64_block, total_len);
        let mut fold_val = tail_sum;
        for j in 0..8 {
            fold_val = fold_val.wrapping_add(fold_lanes[j].wrapping_shl((j * 8) as u32));
        }
        (crc_val, fold_val, moved)
    }

    /// **M3b Closed-Form RLE1 Run Polynomial**:
    /// Unshifted polynomial of `count` (`0..=255`) copies of `byte`, at local suffix `suffix_t`
    /// (`suffix_t < 512`). Exact in 2 `pclmulqdq`s, zero expanded run bytes written or read!
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn rle1_run_direct_accum(
        byte: u8,
        count: u8,
        suffix_t: usize,
        acc: &mut __m128i,
    ) {
        if count == 0 {
            return;
        }
        let run_poly = _mm_clmulepi64_si128(
            _mm_cvtsi64_si128(byte as i64),
            _mm_cvtsi64_si128(REP_Q_DATA.0[count as usize] as i64),
            0x00,
        );
        let w = _mm_cvtsi64_si128(XPOW_PAIR_DATA.0[suffix_t][0] as i64);
        *acc = _mm_xor_si128(*acc, _mm_clmulepi64_si128(run_poly, w, 0x00));
    }

    /// **M3b Direct-Chunk Weighted-Relocation Verifier** on Persistent III's untrimmed raw pieces
    /// + vertex-carried RLE1 count edits (including counts at piece front!).
    /// Each weighted segment is either a raw literal span `(start, len)` or a count-vertex run
    /// `(byte, count)` encoded via `count_flag` (`len_or_flag == u32::MAX` -> `start = (byte << 8) | count`).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_weighted_atoms(
        raw_buf: *const u8,
        raw_len: usize,
        atoms: &[WeightedAtom],
        total_expanded_len: usize,
    ) -> u32 {
        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let kx64 = _mm_cvtsi64_si128(K_X64 as i64);
        let mut running_u64 = 0u64;
        let mut idx = 0usize;
        let n = atoms.len();

        while idx < n {
            let first = atoms[idx];
            let first_len = first.expanded_len();
            if first_len > GROUP_CAP {
                // Only raw literal spans can exceed 255 bytes (runs are <= 255)
                let fstart = first.start as usize;
                assert!(fstart + first_len <= raw_len);
                let piece_u64 = fold_long_piece_to_u64(raw_buf.add(fstart), first_len);
                if running_u64 != 0 {
                    let w = xpow_bytes_unreduced63(first_len);
                    let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), w, 0x00);
                    running_u64 = collapse_128_to_64(shifted) ^ piece_u64;
                } else {
                    running_u64 = piece_u64;
                }
                idx += 1;
                continue;
            }
            let group_start = idx;
            let mut group_len = first_len;
            idx += 1;
            while idx < n {
                let next_len = atoms[idx].expanded_len();
                if group_len + next_len > GROUP_CAP {
                    break;
                }
                group_len += next_len;
                idx += 1;
            }
            let mut acc0 = _mm_setzero_si128();
            let mut acc1 = _mm_setzero_si128();
            let mut rem_suffix = group_len;
            for &atom in &atoms[group_start..idx] {
                let alen = atom.expanded_len();
                rem_suffix -= alen;
                if atom.is_run() {
                    rle1_run_direct_accum(atom.run_byte(), atom.run_count(), rem_suffix, &mut acc1);
                } else if alen > 0 {
                    let astart = atom.start as usize;
                    assert!(astart + alen <= raw_len);
                    direct_accum_slice_into_group(
                        raw_buf.add(astart),
                        alen,
                        rem_suffix,
                        &mut acc0,
                        &mut acc1,
                        rev16,
                    );
                }
            }
            let g_acc = _mm_xor_si128(acc0, acc1);
            let combined = if running_u64 != 0 {
                let wg = _mm_cvtsi64_si128(XPOW_PAIR_DATA.0[group_len][0] as i64);
                let shifted = _mm_clmulepi64_si128(_mm_cvtsi64_si128(running_u64 as i64), wg, 0x00);
                _mm_xor_si128(shifted, g_acc)
            } else {
                g_acc
            };
            let u = _mm_xor_si128(_mm_clmulepi64_si128(combined, kx64, 0x01), combined);
            running_u64 = _mm_cvtsi128_si64(u) as u64;
        }
        finalize_block_crc_from_u64(running_u64, total_expanded_len)
    }

    /// **M3b-phys (Physical-Order Zero-Expansion Weighted Verifier)**:
    /// Given raw pieces in physical order (`piece_atom_ranges[pid]` = slice of `phys_atoms`),
    /// and logical piece `order: &[u32]`, computes expanded suffix distances per physical piece
    /// (charged!) and accumulates every raw literal span and closed-form RLE1 count vertex in
    /// strict physical order (zero logical payload scatter, zero RLE1 expansion, 1 Barrett/block!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn direct_chunk_weighted_pieces_phys(
        raw_buf: *const u8,
        raw_len: usize,
        phys_atoms: &[WeightedAtom],
        piece_atom_starts: &[u32],
        piece_exp_lens: &[u32],
        order: &[u32],
        total_expanded_len: usize,
        suffix_scratch: &mut Vec<u32>,
    ) -> u32 {
        let k = piece_exp_lens.len();
        assert_eq!(order.len(), k);
        assert_eq!(piece_atom_starts.len(), k + 1);
        suffix_scratch.resize(k, 0);
        let mut suf = total_expanded_len;
        for &ord in order {
            let pid = ord as usize;
            suf = suf
                .checked_sub(piece_exp_lens[pid] as usize)
                .expect("order expanded sum > total_expanded_len");
            suffix_scratch[pid] = suf as u32;
        }
        assert_eq!(suf, 0);

        let rev16 = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let mut block_acc = _mm_setzero_si128();

        for pid in 0..k {
            let exp_len = piece_exp_lens[pid] as usize;
            if exp_len == 0 {
                continue;
            }
            let a0 = piece_atom_starts[pid] as usize;
            let a1 = piece_atom_starts[pid + 1] as usize;
            let mut rem_suffix = suffix_scratch[pid] as usize + exp_len;
            for &atom in &phys_atoms[a0..a1] {
                let alen = atom.expanded_len();
                rem_suffix -= alen;
                if alen == 0 {
                    continue;
                }
                let u64_atom = if atom.is_run() {
                    let run_poly = _mm_clmulepi64_si128(
                        _mm_cvtsi64_si128(atom.run_byte() as i64),
                        _mm_cvtsi64_si128(REP_Q_DATA.0[alen] as i64),
                        0x00,
                    );
                    _mm_cvtsi128_si64(run_poly) as u64
                } else {
                    let astart = atom.start as usize;
                    assert!(astart + alen <= raw_len);
                    if alen <= 8 {
                        let v = load_right_aligned(raw_buf.add(astart), alen);
                        _mm_cvtsi128_si64(v) as u64
                    } else if alen < 128 {
                        let mut acc0 = _mm_setzero_si128();
                        let mut acc1 = _mm_setzero_si128();
                        direct_accum_slice_into_group(
                            raw_buf.add(astart),
                            alen,
                            0,
                            &mut acc0,
                            &mut acc1,
                            rev16,
                        );
                        collapse_95_to_64(_mm_xor_si128(acc0, acc1))
                    } else {
                        fold_long_piece_to_u64(raw_buf.add(astart), alen)
                    }
                };
                let w63 = xpow_bytes_unreduced63(rem_suffix);
                let prod = _mm_clmulepi64_si128(_mm_cvtsi64_si128(u64_atom as i64), w63, 0x00);
                block_acc = _mm_xor_si128(block_acc, prod);
            }
        }
        let u64_block = collapse_128_to_64(block_acc);
        finalize_block_crc_from_u64(u64_block, total_expanded_len)
    }
}

/// Compact atom for Persistent III weighted-relocation verification (`M3b`):
/// either a raw literal span in `raw_buf` (`len_or_flag != u32::MAX`) or a closed-form
/// RLE1 count vertex (`len_or_flag == u32::MAX`, `start = (byte << 8) | count`).
#[derive(Clone, Copy, Debug)]
pub struct WeightedAtom {
    pub start: u32,
    pub len_or_flag: u32,
}

impl WeightedAtom {
    #[inline]
    pub fn raw(start: u32, len: u32) -> Self {
        debug_assert!(len != u32::MAX);
        Self {
            start,
            len_or_flag: len,
        }
    }
    #[inline]
    pub fn run(byte: u8, count: u8) -> Self {
        Self {
            start: ((byte as u32) << 8) | (count as u32),
            len_or_flag: u32::MAX,
        }
    }
    #[inline]
    pub fn is_run(self) -> bool {
        self.len_or_flag == u32::MAX
    }
    #[inline]
    pub fn run_byte(self) -> u8 {
        (self.start >> 8) as u8
    }
    #[inline]
    pub fn run_count(self) -> u8 {
        (self.start & 0xFF) as u8
    }
    #[inline]
    pub fn expanded_len(self) -> usize {
        if self.is_run() {
            (self.start & 0xFF) as usize
        } else {
            self.len_or_flag as usize
        }
    }
}

// ---------- Safe public entry points with explicit B5 red-zone checks ----------

#[inline]
fn assert_red_zone(buf: &[u8], data_len: usize) {
    assert!(
        buf.len() >= data_len + 16,
        "B5 red-zone invariant violated: buf.len()={} < data_len+16={}",
        buf.len(),
        data_len + 16
    );
}

fn scalar_crc_and_fold(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    k: Kernels,
) -> (u32, u64) {
    let mut s = !0u32;
    let mut fold_lanes = [0u64; 8];
    let mut tail_sum = 0u64;
    let whole_end = data_len & !7;
    let mut pos = 0usize;
    for &ord in order {
        let sp = spans[ord as usize];
        let start = sp.start as usize;
        let len = sp.len as usize;
        let sl = &buf[start..start + len];
        s = crc::update_with(s, sl, k);
        if pos + len <= whole_end {
            accumulate_fold_phase_scalar(&mut fold_lanes, sl, pos & 7);
        } else if pos >= whole_end {
            for &b in sl {
                tail_sum = tail_sum.wrapping_add(u64::from(b));
            }
        } else {
            let split = whole_end - pos;
            accumulate_fold_phase_scalar(&mut fold_lanes, &sl[..split], pos & 7);
            for &b in &sl[split..] {
                tail_sum = tail_sum.wrapping_add(u64::from(b));
            }
        }
        pos += len;
    }
    assert_eq!(pos, data_len);
    let mut fold_val = tail_sum;
    for j in 0..8 {
        fold_val = fold_val.wrapping_add(fold_lanes[j].wrapping_shl((j * 8) as u32));
    }
    (!s, fold_val)
}

/// A2: Individual short-piece 16B PCLMULQDQ + per-piece Barrett baseline.
pub fn verify_short16_barrett(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        let mut s = !0u32;
        let p = buf.as_ptr();
        for &ord in order {
            let sp = spans[ord as usize];
            let start = sp.start as usize;
            let len = sp.len as usize;
            assert!(start + len <= data_len);
            // SAFETY: `k.clmul()` verified, `start + len <= data_len`, and `buf.len() >= data_len + 16`.
            s = unsafe { x86::short16_clmul_barrett_update(s, p.add(start), len) };
        }
        return !s;
    }
    let mut s = !0u32;
    for &ord in order {
        let sp = spans[ord as usize];
        s = crc::update_with(s, &buf[sp.start as usize..(sp.start + sp.len) as usize], k);
    }
    !s
}

/// A2 (u32 order variant for W3).
pub fn verify_short16_barrett_u32(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u32],
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        let mut s = !0u32;
        let p = buf.as_ptr();
        for &ord in order {
            let sp = spans[ord as usize];
            let start = sp.start as usize;
            let len = sp.len as usize;
            assert!(start + len <= data_len);
            // SAFETY: `k.clmul()` verified, `start + len <= data_len`, and `buf.len() >= data_len + 16`.
            s = unsafe { x86::short16_clmul_barrett_update(s, p.add(start), len) };
        }
        return !s;
    }
    let mut s = !0u32;
    for &ord in order {
        let sp = spans[ord as usize];
        s = crc::update_with(s, &buf[sp.start as usize..(sp.start + sp.len) as usize], k);
    }
    !s
}

/// M1a: Direct chunk-weighted 95-bit local-group PCLMULQDQ (logical streaming).
pub fn verify_m1a_logical(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and span bounds checked in kernel.
        return unsafe { x86::direct_chunk_local_group_logical(buf.as_ptr(), spans, order, data_len) };
    }
    verify_short16_barrett(buf, data_len, spans, order, k)
}

/// M1a (u32 order variant).
pub fn verify_m1a_logical_u32(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u32],
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and span bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_local_group_logical_u32(buf.as_ptr(), spans, order, data_len)
        };
    }
    verify_short16_barrett_u32(buf, data_len, spans, order, k)
}

/// M1b: Strictly sequential physical-order direct chunk-weighted PCLMULQDQ (zero scatter reads).
pub fn verify_m1b_physical(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    coalesce: bool,
    suffix_scratch: &mut Vec<u32>,
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_physical_order(
                buf.as_ptr(),
                spans,
                order,
                data_len,
                coalesce,
                suffix_scratch,
            )
        };
    }
    verify_short16_barrett(buf, data_len, spans, order, k)
}

/// M1b (u32 order variant for W3).
pub fn verify_m1b_physical_u32(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u32],
    suffix_scratch: &mut Vec<u32>,
    k: Kernels,
) -> u32 {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_physical_order_u32(
                buf.as_ptr(),
                spans,
                order,
                data_len,
                suffix_scratch,
            )
        };
    }
    verify_short16_barrett_u32(buf, data_len, spans, order, k)
}

/// M1b-joint: Strictly sequential physical-order joint `CRC + Fold` (zero logical scatter reads).
pub fn verify_m1b_physical_joint_fold(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    suffix_scratch: &mut Vec<u32>,
    k: Kernels,
) -> (u32, u64) {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_physical_joint_fold(buf, spans, order, data_len, suffix_scratch)
        };
    }
    scalar_crc_and_fold(buf, data_len, spans, order, k)
}

/// Standalone physical-order phase-aligned `Fold`-only (zero logical scatter reads, charges
/// logical offset acquisition inside this call).
pub fn verify_fold_physical_only(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order: &[u16],
    offset_scratch: &mut Vec<u32>,
) -> u64 {
    let k = spans.len();
    assert_eq!(order.len(), k);
    offset_scratch.resize(k, 0);
    let mut pos = 0usize;
    for &ord in order {
        let pid = ord as usize;
        offset_scratch[pid] = pos as u32;
        pos += spans[pid].len as usize;
    }
    assert_eq!(pos, data_len);

    let whole_end = data_len & !7;
    let mut fold_lanes = [0u64; 8];
    let mut tail_sum = 0u64;
    for i in 0..k {
        let start = spans[i].start as usize;
        let len = spans[i].len as usize;
        if len == 0 {
            continue;
        }
        let log_start = offset_scratch[i] as usize;
        let slice = &buf[start..start + len];
        if log_start + len <= whole_end {
            accumulate_fold_phase_scalar(&mut fold_lanes, slice, log_start & 7);
        } else if log_start >= whole_end {
            for &b in slice {
                tail_sum = tail_sum.wrapping_add(u64::from(b));
            }
        } else {
            let split = whole_end - log_start;
            accumulate_fold_phase_scalar(&mut fold_lanes, &slice[..split], log_start & 7);
            for &b in &slice[split..] {
                tail_sum = tail_sum.wrapping_add(u64::from(b));
            }
        }
    }
    let mut fold_val = tail_sum;
    for j in 0..8 {
        fold_val = fold_val.wrapping_add(fold_lanes[j].wrapping_shl((j * 8) as u32));
    }
    fold_val
}

/// M3a: Dual-order sparse relocation-delta verification (Order 0 summary + Order 1 sparse delta).
/// Returns `(crc0, fold0, crc1, fold1, moved_pieces)`.
pub fn verify_m3a_dual_order(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order0: &[u16],
    order1: &[u16],
    summaries: &mut Vec<PieceSummary>,
    suffixes0: &mut Vec<u32>,
    k: Kernels,
) -> (u32, u64, u32, u64, usize) {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernels.
        unsafe {
            x86::build_piece_summaries_physical(buf, data_len, spans, summaries);
            let (crc0, fold0, acc0) =
                x86::verify_order_from_summaries(buf, spans, summaries, order0, data_len, suffixes0);
            let (crc1, fold1, moved) = x86::verify_alternate_order_sparse_delta(
                buf, spans, summaries, acc0, suffixes0, order1, data_len,
            );
            return (crc0, fold0, crc1, fold1, moved);
        }
    }
    let (crc0, fold0) = scalar_crc_and_fold(buf, data_len, spans, order0, k);
    let (crc1, fold1) = scalar_crc_and_fold(buf, data_len, spans, order1, k);
    let mut suf = data_len;
    suffixes0.resize(spans.len(), 0);
    for &ord in order0 {
        let pid = ord as usize;
        suf -= spans[pid].len as usize;
        suffixes0[pid] = suf as u32;
    }
    let mut suf1 = data_len;
    let mut moved = 0usize;
    for &ord in order1 {
        let pid = ord as usize;
        let len = spans[pid].len as usize;
        suf1 -= len;
        if len > 0 && suf1 != suffixes0[pid] as usize {
            moved += 1;
        }
    }
    (crc0, fold0, crc1, fold1, moved)
}

/// M3a split helper: Pass 1 (physical summaries + Order 0) returning opaque `[u64; 2]` acc0.
pub fn verify_m3a_pass1(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    order0: &[u16],
    summaries: &mut Vec<PieceSummary>,
    suffixes0: &mut Vec<u32>,
    k: Kernels,
) -> (u32, u64, [u64; 2]) {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernels.
        unsafe {
            use std::arch::x86_64::*;
            x86::build_piece_summaries_physical(buf, data_len, spans, summaries);
            let (crc0, fold0, acc0) =
                x86::verify_order_from_summaries(buf, spans, summaries, order0, data_len, suffixes0);
            let mut raw = [0u64; 2];
            _mm_storeu_si128(raw.as_mut_ptr() as *mut __m128i, acc0);
            return (crc0, fold0, raw);
        }
    }
    let (crc0, fold0) = scalar_crc_and_fold(buf, data_len, spans, order0, k);
    (crc0, fold0, [0, 0])
}

/// M3a split helper: Pass 2 (zero-payload sparse relocation-delta for Order 1).
pub fn verify_m3a_pass2_delta(
    buf: &[u8],
    data_len: usize,
    spans: &[Span],
    summaries: &[PieceSummary],
    acc0_raw: [u64; 2],
    suffixes0: &[u32],
    order1: &[u16],
    k: Kernels,
) -> (u32, u64, usize) {
    assert_red_zone(buf, data_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `buf.len() >= data_len + 16`, and bounds checked in kernel.
        unsafe {
            use std::arch::x86_64::*;
            let acc0 = _mm_loadu_si128(acc0_raw.as_ptr() as *const __m128i);
            return x86::verify_alternate_order_sparse_delta(
                buf, spans, summaries, acc0, suffixes0, order1, data_len,
            );
        }
    }
    let (crc1, fold1) = scalar_crc_and_fold(buf, data_len, spans, order1, k);
    (crc1, fold1, 0)
}

/// M3b: Direct-chunk + closed-form RLE1 run-polynomial verifier for Persistent III weighted pieces.
pub fn verify_m3b_weighted_atoms(
    raw_buf: &[u8],
    raw_len: usize,
    atoms: &[WeightedAtom],
    total_expanded_len: usize,
    k: Kernels,
) -> u32 {
    assert_red_zone(raw_buf, raw_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `raw_buf.len() >= raw_len + 16`, and atom bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_weighted_atoms(raw_buf.as_ptr(), raw_len, atoms, total_expanded_len)
        };
    }
    let mut s = !0u32;
    let mut run_buf = [0u8; 255];
    for &atom in atoms {
        if atom.is_run() {
            let cnt = atom.run_count() as usize;
            run_buf[..cnt].fill(atom.run_byte());
            s = crc::update_with(s, &run_buf[..cnt], k);
        } else {
            let st = atom.start as usize;
            let len = atom.len_or_flag as usize;
            s = crc::update_with(s, &raw_buf[st..st + len], k);
        }
    }
    !s
}

/// M3b-phys: Physical-order zero-expansion weighted-relocation verifier for Persistent III.
pub fn verify_m3b_weighted_pieces_phys(
    raw_buf: &[u8],
    raw_len: usize,
    phys_atoms: &[WeightedAtom],
    piece_atom_starts: &[u32],
    piece_exp_lens: &[u32],
    order: &[u32],
    total_expanded_len: usize,
    suffix_scratch: &mut Vec<u32>,
    k: Kernels,
) -> u32 {
    assert_red_zone(raw_buf, raw_len);
    #[cfg(target_arch = "x86_64")]
    if k.clmul() {
        // SAFETY: `k.clmul()` verified, `raw_buf.len() >= raw_len + 16`, and atom bounds checked in kernel.
        return unsafe {
            x86::direct_chunk_weighted_pieces_phys(
                raw_buf.as_ptr(),
                raw_len,
                phys_atoms,
                piece_atom_starts,
                piece_exp_lens,
                order,
                total_expanded_len,
                suffix_scratch,
            )
        };
    }
    let mut s = !0u32;
    let mut run_buf = [0u8; 255];
    for &pid in order {
        let a0 = piece_atom_starts[pid as usize] as usize;
        let a1 = piece_atom_starts[pid as usize + 1] as usize;
        for &atom in &phys_atoms[a0..a1] {
            if atom.is_run() {
                let cnt = atom.run_count() as usize;
                run_buf[..cnt].fill(atom.run_byte());
                s = crc::update_with(s, &run_buf[..cnt], k);
            } else {
                let st = atom.start as usize;
                let len = atom.len_or_flag as usize;
                s = crc::update_with(s, &raw_buf[st..st + len], k);
            }
        }
    }
    !s
}

/// Count exact algorithmic operations (table lookups, clmuls, Barretts) for `M1a` on a partition.
pub fn count_ops_m1a(spans: &[Span], order: &[u16]) -> OpCounts {
    let mut ops = OpCounts {
        table_lookups: 0,
        clmuls: 0,
        barretts: 2, // final block Barrett (r0 + s0_shifted)
        pieces_processed: order.len() as u64,
        groups_processed: 0,
    };
    let mut idx = 0usize;
    let n = order.len();
    let mut has_running = false;
    while idx < n {
        let first_len = spans[order[idx] as usize].len as usize;
        if first_len > GROUP_CAP {
            ops.groups_processed += 1;
            let blocks = first_len / 64;
            let rem = first_len % 64;
            // 4-lane fold: (blocks - 1) * 8 clmuls + 8 lane weights + rem chunks + 1 collapse
            ops.clmuls += ((blocks.saturating_sub(1)) * 8 + 8) as u64;
            ops.clmuls += ((rem / 16) * 2 + if rem % 16 > 8 { 2 } else if rem % 16 > 0 { 1 } else { 0 }) as u64;
            ops.clmuls += 1; // collapse_95_to_64
            if has_running {
                ops.clmuls += 4; // xpow_unreduced63 + shift + collapse_128_to_64
            }
            has_running = true;
            idx += 1;
            continue;
        }
        let gstart = idx;
        let mut glen = first_len;
        idx += 1;
        while idx < n && glen + spans[order[idx] as usize].len as usize <= GROUP_CAP {
            glen += spans[order[idx] as usize].len as usize;
            idx += 1;
        }
        ops.groups_processed += 1;
        for &ord in &order[gstart..idx] {
            let plen = spans[ord as usize].len as usize;
            ops.clmuls += ((plen / 16) * 2
                + if plen % 16 > 8 {
                    2
                } else if plen % 16 > 0 {
                    1
                } else {
                    0
                }) as u64;
        }
        // Group combine: running shift (1 clmul if has_running) + 95->64 collapse (1 clmul)
        ops.clmuls += if has_running { 2 } else { 1 };
        has_running = true;
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state
    }

    fn oracle_fold(x: &[u8]) -> u64 {
        let mut sum = 0u64;
        for w in x.chunks(8) {
            let val = if w.len() == 8 {
                u64::from_le_bytes(w.try_into().unwrap())
            } else {
                w.iter().map(|&b| u64::from(b)).sum()
            };
            sum = sum.wrapping_add(val);
        }
        sum
    }

    #[test]
    fn exact_single_piece_all_lengths_0_to_1024() {
        let k = Kernels::detect();
        assert!(k.clmul(), "x86_64 PCLMULQDQ expected on this host");
        let mut rng = 0x1234_5678_9abc_def0u64;
        let mut buf = vec![0u8; 1024 + 32];
        for b in &mut buf[..1024] {
            *b = (lcg(&mut rng) >> 32) as u8;
        }
        let mut scratch = Vec::new();
        for n in 0..=1024 {
            let want = !crc::update_bytewise(!0, &buf[..n]);
            let want_fold = oracle_fold(&buf[..n]);
            let spans = [Span {
                start: 0,
                len: n as u32,
            }];
            let ord = [0u16];
            assert_eq!(verify_short16_barrett(&buf, n, &spans, &ord, k), want, "A2 n={n}");
            assert_eq!(verify_m1a_logical(&buf, n, &spans, &ord, k), want, "M1a n={n}");
            assert_eq!(
                verify_m1b_physical(&buf, n, &spans, &ord, false, &mut scratch, k),
                want,
                "M1b n={n}"
            );
            let (jc, jf) = verify_m1b_physical_joint_fold(&buf, n, &spans, &ord, &mut scratch, k);
            assert_eq!(jc, want, "M1b-joint crc n={n}");
            assert_eq!(jf, want_fold, "M1b-joint fold n={n}");
        }
        // Standard CRC-32/BZIP2 check vector "123456789" -> 0xFC891918
        let mut tv = b"123456789".to_vec();
        tv.resize(9 + 16, 0);
        let sp = [Span { start: 0, len: 9 }];
        assert_eq!(verify_m1a_logical(&tv, 9, &sp, &[0], k), 0xFC89_1918);

        // Exhaustive alignments 0..16 across lengths 0..=260
        for align in 0..16usize {
            let aligned_len = 260;
            let mut abuf = vec![0u8; align + aligned_len + 16];
            for b in &mut abuf[align..align + aligned_len] {
                *b = (lcg(&mut rng) >> 32) as u8;
            }
            for n in [0usize, 1, 2, 7, 8, 9, 15, 16, 17, 31, 32, 63, 64, 127, 128, 129, 255, 260] {
                let sub = &abuf[align..];
                let want = !crc::update_bytewise(!0, &sub[..n]);
                let sp0 = [Span {
                    start: 0,
                    len: n as u32,
                }];
                let mut sc = Vec::new();
                assert_eq!(verify_short16_barrett(sub, n, &sp0, &[0], k), want);
                assert_eq!(verify_m1a_logical(sub, n, &sp0, &[0], k), want);
                assert_eq!(verify_m1b_physical(sub, n, &sp0, &[0], false, &mut sc, k), want);
                assert_eq!(verify_m1b_physical(sub, n, &sp0, &[0], false, &mut sc, Kernels::scalar()), want);
            }
        }
    }

    #[test]
    fn exact_arbitrary_fragmented_permutations_and_dual_orders() {
        let k = Kernels::detect();
        let ks = Kernels::scalar();
        let mut rng = 0xdead_beef_cafe_babeu64;
        let mut scratch = Vec::new();
        let mut summaries = Vec::new();
        let mut suf0 = Vec::new();

        for trial in 0..300 {
            let total_len = ((lcg(&mut rng) >> 32) % 4096) as usize;
            let mut phys = vec![0u8; total_len + 16];
            for b in &mut phys[..total_len] {
                *b = (lcg(&mut rng) >> 32) as u8;
            }
            // Cut physical buffer into random short/medium/long pieces (lengths 1..700)
            let mut spans = Vec::new();
            let mut off = 0usize;
            while off < total_len {
                let max_l = match trial % 3 {
                    0 => 16,  // ultra-short (W3 regime)
                    1 => 96,  // short Priority-N regime
                    _ => 700, // mixed including > GROUP_CAP
                };
                let l = (1 + ((lcg(&mut rng) >> 32) as usize % max_l)).min(total_len - off);
                spans.push(Span {
                    start: off as u32,
                    len: l as u32,
                });
                off += l;
            }
            let m = spans.len();
            let mut ord0: Vec<u16> = (0..m as u16).collect();
            let mut ord1: Vec<u16> = (0..m as u16).collect();
            for i in (1..m).rev() {
                let j = ((lcg(&mut rng) >> 32) as usize) % (i + 1);
                ord0.swap(i, j);
            }
            for i in (1..m).rev() {
                let j = ((lcg(&mut rng) >> 32) as usize) % (i + 1);
                ord1.swap(i, j);
            }
            let ord0_u32: Vec<u32> = ord0.iter().map(|&x| x as u32).collect();

            let build_stream = |buf: &[u8], ord: &[u16]| -> Vec<u8> {
                let mut v = Vec::with_capacity(total_len);
                for &id in ord {
                    let sp = spans[id as usize];
                    v.extend_from_slice(&buf[sp.start as usize..(sp.start + sp.len) as usize]);
                }
                v
            };
            let s0 = build_stream(&phys, &ord0);
            let s1 = build_stream(&phys, &ord1);
            let want_crc0 = !crc::update_bytewise(!0, &s0);
            let want_crc1 = !crc::update_bytewise(!0, &s1);
            let want_fold0 = oracle_fold(&s0);
            let want_fold1 = oracle_fold(&s1);

            assert_eq!(verify_short16_barrett(&phys, total_len, &spans, &ord0, k), want_crc0);
            assert_eq!(verify_m1a_logical(&phys, total_len, &spans, &ord0, k), want_crc0);
            assert_eq!(verify_m1a_logical_u32(&phys, total_len, &spans, &ord0_u32, k), want_crc0);
            assert_eq!(
                verify_m1b_physical(&phys, total_len, &spans, &ord0, false, &mut scratch, k),
                want_crc0
            );
            assert_eq!(
                verify_m1b_physical(&phys, total_len, &spans, &ord0, true, &mut scratch, k),
                want_crc0
            );
            assert_eq!(
                verify_m1b_physical_u32(&phys, total_len, &spans, &ord0_u32, &mut scratch, k),
                want_crc0
            );
            let (jc, jf) =
                verify_m1b_physical_joint_fold(&phys, total_len, &spans, &ord0, &mut scratch, k);
            assert_eq!((jc, jf), (want_crc0, want_fold0));
            let (jcs, jfs) =
                verify_m1b_physical_joint_fold(&phys, total_len, &spans, &ord0, &mut scratch, ks);
            assert_eq!((jcs, jfs), (want_crc0, want_fold0));

            let (c0, f0, c1, f1, _) = verify_m3a_dual_order(
                &phys,
                total_len,
                &spans,
                &ord0,
                &ord1,
                &mut summaries,
                &mut suf0,
                k,
            );
            assert_eq!((c0, f0, c1, f1), (want_crc0, want_fold0, want_crc1, want_fold1));
            let (c0s, f0s, c1s, f1s, _) = verify_m3a_dual_order(
                &phys,
                total_len,
                &spans,
                &ord0,
                &ord1,
                &mut summaries,
                &mut suf0,
                ks,
            );
            assert_eq!((c0s, f0s, c1s, f1s), (want_crc0, want_fold0, want_crc1, want_fold1));

            // Adversarial single-bit flip detection across EVERY mechanism
            if total_len > 0 {
                let flip_pos = ((lcg(&mut rng) >> 32) as usize) % total_len;
                phys[flip_pos] ^= 1 << ((trial % 8) as u8);
                let bad_stream = build_stream(&phys, &ord0);
                let want_bad = !crc::update_bytewise(!0, &bad_stream);
                assert_ne!(want_bad, want_crc0);
                assert_eq!(verify_short16_barrett(&phys, total_len, &spans, &ord0, k), want_bad);
                assert_eq!(verify_m1a_logical(&phys, total_len, &spans, &ord0, k), want_bad);
                assert_eq!(
                    verify_m1b_physical(&phys, total_len, &spans, &ord0, false, &mut scratch, k),
                    want_bad
                );
                assert_eq!(
                    verify_m1b_physical(&phys, total_len, &spans, &ord0, true, &mut scratch, k),
                    want_bad
                );
                let (bad_m3a, _, _, _, _) = verify_m3a_dual_order(
                    &phys,
                    total_len,
                    &spans,
                    &ord0,
                    &ord1,
                    &mut summaries,
                    &mut suf0,
                    k,
                );
                assert_eq!(bad_m3a, want_bad);
                phys[flip_pos] ^= 1 << ((trial % 8) as u8);
            }

            // Adversarial piece-swap detection (swapping two unequal pieces matches exact mutated CRC)
            if m >= 2 {
                let mut swapped = ord0.clone();
                swapped.swap(0, m - 1);
                let swap_stream = build_stream(&phys, &swapped);
                let want_swap = !crc::update_bytewise(!0, &swap_stream);
                assert_eq!(verify_m1a_logical(&phys, total_len, &spans, &swapped, k), want_swap);
                assert_eq!(
                    verify_m1b_physical(&phys, total_len, &spans, &swapped, false, &mut scratch, k),
                    want_swap
                );
            }
        }
    }

    #[test]
    fn exact_all_256x256_rle1_run_polynomials_and_weighted_atoms() {
        let k = Kernels::detect();
        let ks = Kernels::scalar();
        // Exhaustive verification of ALL 256 x 256 = 65,536 (byte, count) pairs!
        let dummy_raw = vec![0u8; 32];
        let mut expanded_buf = [0u8; 255];
        for byte in 0..=255u8 {
            expanded_buf.fill(byte);
            let mut s = !0u32;
            for count in 0..=255u8 {
                let want = !s;
                let atoms = [WeightedAtom::run(byte, count)];
                let got = verify_m3b_weighted_atoms(&dummy_raw, 0, &atoms, count as usize, k);
                assert_eq!(got, want, "byte={byte} count={count}");
                if count < 255 {
                    s = crc::update_bytewise(s, &[byte]);
                }
            }
        }
        // Mixed sequences including count-at-front, count-at-end, >512B literals, and physical order
        let mut rng = 0xfeed_face_1234_5678u64;
        let mut raw = vec![0u8; 2048 + 16];
        for b in &mut raw[..2048] {
            *b = (lcg(&mut rng) >> 32) as u8;
        }
        let mut scratch = Vec::new();
        for _ in 0..200 {
            let num_pieces = 1 + ((lcg(&mut rng) >> 32) as usize % 25);
            let mut phys_atoms = Vec::new();
            let mut piece_atom_starts = vec![0u32];
            let mut piece_exp_lens = Vec::new();
            for _ in 0..num_pieces {
                let n_atoms = 1 + ((lcg(&mut rng) >> 32) as usize % 4);
                let mut plen = 0usize;
                for _ in 0..n_atoms {
                    if (lcg(&mut rng) >> 32) % 3 == 0 {
                        let b = (lcg(&mut rng) >> 32) as u8;
                        let c = (lcg(&mut rng) >> 32) as u8;
                        phys_atoms.push(WeightedAtom::run(b, c));
                        plen += c as usize;
                    } else {
                        let st = ((lcg(&mut rng) >> 32) as usize) % 1400;
                        let l = 1 + (((lcg(&mut rng) >> 32) as usize) % 600);
                        phys_atoms.push(WeightedAtom::raw(st as u32, l as u32));
                        plen += l;
                    }
                }
                piece_atom_starts.push(phys_atoms.len() as u32);
                piece_exp_lens.push(plen as u32);
            }
            let mut order: Vec<u32> = (0..num_pieces as u32).collect();
            for i in (1..num_pieces).rev() {
                let j = ((lcg(&mut rng) >> 32) as usize) % (i + 1);
                order.swap(i, j);
            }
            let mut logical_atoms = Vec::new();
            let mut expanded = Vec::new();
            for &pid in &order {
                let a0 = piece_atom_starts[pid as usize] as usize;
                let a1 = piece_atom_starts[pid as usize + 1] as usize;
                for &atom in &phys_atoms[a0..a1] {
                    logical_atoms.push(atom);
                    if atom.is_run() {
                        expanded.resize(expanded.len() + atom.run_count() as usize, atom.run_byte());
                    } else {
                        let st = atom.start as usize;
                        let l = atom.len_or_flag as usize;
                        expanded.extend_from_slice(&raw[st..st + l]);
                    }
                }
            }
            let want = !crc::update_bytewise(!0, &expanded);
            assert_eq!(verify_m3b_weighted_atoms(&raw, 2048, &logical_atoms, expanded.len(), k), want);
            assert_eq!(verify_m3b_weighted_atoms(&raw, 2048, &logical_atoms, expanded.len(), ks), want);
            assert_eq!(
                verify_m3b_weighted_pieces_phys(
                    &raw,
                    2048,
                    &phys_atoms,
                    &piece_atom_starts,
                    &piece_exp_lens,
                    &order,
                    expanded.len(),
                    &mut scratch,
                    k
                ),
                want
            );
            assert_eq!(
                verify_m3b_weighted_pieces_phys(
                    &raw,
                    2048,
                    &phys_atoms,
                    &piece_atom_starts,
                    &piece_exp_lens,
                    &order,
                    expanded.len(),
                    &mut scratch,
                    ks
                ),
                want
            );
        }
        // Also check MatrixShifter matches crc::update_bytewise
        let ms = MatrixShifter::new();
        for &n in &[0u32, 1, 5, 16, 63, 64, 511, 1024, 12345] {
            let zeros = vec![0u8; n as usize];
            let s = 0x1234_5678u32;
            assert_eq!(ms.shift(s, n), crc::update_bytewise(s, &zeros));
        }
    }
}
