//! Branchless 32-byte sign-XOR quadrant-packed PAIR32 collective MTF front
//! + L1d micro-chunked zero-SymBuf Huffman->PAIR32 fusion
//! + PAIR32 Column MTF (`mtf_avx2_compact_pair32`).
//!
//! Compiled as an overlay module inside `mibz2` (zero edits to repository `src/`).

#![allow(clippy::too_many_arguments, dead_code)]

use crate::bits::Bits;
use crate::block::{
    decode_runs_avx2, decode_runs_pub, read_block_header_pub, CompactSymbols, ParsedHeaderPub,
    ScanScratch, SymBuf, MAX_SYMS,
};
use crate::huff::CHUNK_LEN;
use crate::runs::Runs;
use crate::{ErrorKind, Kernels};

const CAP: u64 = 127;
const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;

#[inline]
fn front_fast_p32(k: Kernels) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        k.avx2
            && is_x86_feature_detected!("bmi1")
            && is_x86_feature_detected!("bmi2")
            && is_x86_feature_detected!("lzcnt")
            && is_x86_feature_detected!("popcnt")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = k;
        false
    }
}

// ============================================================================
// 1. Transformation-monoid tables: STEP32 (32 B) & PAIR32 (32 B & 64 B)
// ============================================================================

/// Single-literal or pair 32-byte permutation encoded with vpshufb bit-7 duality:
/// - source byte `k < 16` (from `f0`): stored as `k` (bit 7 = 0)
/// - source byte `k >= 16` (from `f1`): stored as `0x80 | (k - 16)` (bit 7 = 1)
///
/// Applying to `(f0, f1)` with `sign = set1_epi8(-128)`:
///   `nf0 = pshufb(f0, p0) | pshufb(f1, p0 ^ sign)`
///   `nf1 = pshufb(f0, p1) | pshufb(f1, p1 ^ sign)`
#[repr(C, align(32))]
#[derive(Clone, Copy)]
pub struct Perm32 {
    pub p0: [u8; 16],
    pub p1: [u8; 16],
}

/// Pre-XORed 64-byte permutation (`a = p0`, `b = p0 ^ 0x80`, `c = p1`, `d = p1 ^ 0x80`)
/// to measure 64 B (0 vpxor, 4 loads) vs 32 B (2 vpxor, 2 loads, half L1d footprint).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Perm64 {
    pub a: [u8; 16],
    pub b: [u8; 16],
    pub c: [u8; 16],
    pub d: [u8; 16],
}

#[inline(always)]
const fn pi_single(n: usize, i: usize) -> usize {
    if i == 0 {
        n
    } else if i <= n {
        i - 1
    } else {
        i
    }
}

#[inline(always)]
const fn enc_sign(k: usize) -> u8 {
    if k < 16 {
        k as u8
    } else {
        0x80 | ((k - 16) as u8)
    }
}

/// 4-quadrant index for `(n1, n2)` in `0..32 x 0..32`:
/// - Quadrant 0 (`n1 < 16 && n2 < 16`): indices `0..256`   (first 8 KiB!)
/// - Quadrant 1 (`n1 < 16 && n2 >= 16`): indices `256..512` (second 8 KiB)
/// - Quadrant 2 (`n1 >= 16 && n2 < 16`): indices `512..768` (third 8 KiB)
/// - Quadrant 3 (`n1 >= 16 && n2 >= 16`): indices `768..1024` (cold 8 KiB)
#[inline(always)]
pub const fn quad_idx(n1: usize, n2: usize) -> usize {
    ((n1 & 16) << 5) | ((n2 & 16) << 4) | ((n1 & 15) << 4) | (n2 & 15)
}

const fn build_step32_32b() -> [Perm32; 32] {
    let mut t = [Perm32 {
        p0: [0; 16],
        p1: [0; 16],
    }; 32];
    let mut n = 0;
    while n < 32 {
        let mut i = 0;
        while i < 16 {
            t[n].p0[i] = enc_sign(pi_single(n, i));
            t[n].p1[i] = enc_sign(pi_single(n, i + 16));
            i += 1;
        }
        n += 1;
    }
    t
}

const fn build_pair32_lin() -> [Perm32; 1024] {
    let mut t = [Perm32 {
        p0: [0; 16],
        p1: [0; 16],
    }; 1024];
    let mut n1 = 0;
    while n1 < 32 {
        let mut n2 = 0;
        while n2 < 32 {
            let idx = (n1 << 5) | n2;
            let mut i = 0;
            while i < 16 {
                let k0 = pi_single(n1, pi_single(n2, i));
                let k1 = pi_single(n1, pi_single(n2, i + 16));
                t[idx].p0[i] = enc_sign(k0);
                t[idx].p1[i] = enc_sign(k1);
                i += 1;
            }
            n2 += 1;
        }
        n1 += 1;
    }
    t
}

const fn build_pair32_quad() -> [Perm32; 1024] {
    let mut t = [Perm32 {
        p0: [0; 16],
        p1: [0; 16],
    }; 1024];
    let mut n1 = 0;
    while n1 < 32 {
        let mut n2 = 0;
        while n2 < 32 {
            let idx = quad_idx(n1, n2);
            let mut i = 0;
            while i < 16 {
                let k0 = pi_single(n1, pi_single(n2, i));
                let k1 = pi_single(n1, pi_single(n2, i + 16));
                t[idx].p0[i] = enc_sign(k0);
                t[idx].p1[i] = enc_sign(k1);
                i += 1;
            }
            n2 += 1;
        }
        n1 += 1;
    }
    t
}

const fn build_pair32_64b_quad() -> [Perm64; 1024] {
    let mut t = [Perm64 {
        a: [0; 16],
        b: [0; 16],
        c: [0; 16],
        d: [0; 16],
    }; 1024];
    let mut n1 = 0;
    while n1 < 32 {
        let mut n2 = 0;
        while n2 < 32 {
            let idx = quad_idx(n1, n2);
            let mut i = 0;
            while i < 16 {
                let e0 = enc_sign(pi_single(n1, pi_single(n2, i)));
                let e1 = enc_sign(pi_single(n1, pi_single(n2, i + 16)));
                t[idx].a[i] = e0;
                t[idx].b[i] = e0 ^ 0x80;
                t[idx].c[i] = e1;
                t[idx].d[i] = e1 ^ 0x80;
                i += 1;
            }
            n2 += 1;
        }
        n1 += 1;
    }
    t
}

const fn build_step32_64b() -> [Perm64; 32] {
    let mut t = [Perm64 {
        a: [0; 16],
        b: [0; 16],
        c: [0; 16],
        d: [0; 16],
    }; 32];
    let mut n = 0;
    while n < 32 {
        let mut i = 0;
        while i < 16 {
            let e0 = enc_sign(pi_single(n, i));
            let e1 = enc_sign(pi_single(n, i + 16));
            t[n].a[i] = e0;
            t[n].b[i] = e0 ^ 0x80;
            t[n].c[i] = e1;
            t[n].d[i] = e1 ^ 0x80;
            i += 1;
        }
        n += 1;
    }
    t
}

const fn build_pair32_64b_lin() -> [Perm64; 1024] {
    let mut t = [Perm64 {
        a: [0; 16],
        b: [0; 16],
        c: [0; 16],
        d: [0; 16],
    }; 1024];
    let mut n1 = 0;
    while n1 < 32 {
        let mut n2 = 0;
        while n2 < 32 {
            let idx = (n1 << 5) | n2;
            let mut i = 0;
            while i < 16 {
                let e0 = enc_sign(pi_single(n1, pi_single(n2, i)));
                let e1 = enc_sign(pi_single(n1, pi_single(n2, i + 16)));
                t[idx].a[i] = e0;
                t[idx].b[i] = e0 ^ 0x80;
                t[idx].c[i] = e1;
                t[idx].d[i] = e1 ^ 0x80;
                i += 1;
            }
            n2 += 1;
        }
        n1 += 1;
    }
    t
}

pub static STEP32_32B: [Perm32; 32] = build_step32_32b();
pub static STEP32_64B: [Perm64; 32] = build_step32_64b();
pub static PAIR32_LIN: [Perm32; 1024] = build_pair32_lin();
pub static PAIR32_QUAD: [Perm32; 1024] = build_pair32_quad();
pub static PAIR32_64B_LIN: [Perm64; 1024] = build_pair32_64b_lin();
pub static PAIR32_64B_QUAD: [Perm64; 1024] = build_pair32_64b_quad();

// ============================================================================
// 2. AVX2 MTF primitives (zero vzeroupper, exact match with src/runs.rs)
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn second_level(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    let v = *tail.add(t);
    let row = |j: usize| _mm256_load_si256(tail.add(32 * j) as *const __m256i);
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        _mm256_store_si256(
            tail as *mut __m256i,
            _mm256_blendv_epi8(r0, on(r0, below0), m),
        );
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
        }
    }
    v
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn apply_perm32(
    f0: &mut std::arch::x86_64::__m128i,
    f1: &mut std::arch::x86_64::__m128i,
    p: *const Perm32,
    sign: std::arch::x86_64::__m128i,
) {
    use std::arch::x86_64::*;
    let p0 = _mm_load_si128((*p).p0.as_ptr() as *const __m128i);
    let p1 = _mm_load_si128((*p).p1.as_ptr() as *const __m128i);
    let nf0 = _mm_or_si128(
        _mm_shuffle_epi8(*f0, p0),
        _mm_shuffle_epi8(*f1, _mm_xor_si128(p0, sign)),
    );
    *f1 = _mm_or_si128(
        _mm_shuffle_epi8(*f0, p1),
        _mm_shuffle_epi8(*f1, _mm_xor_si128(p1, sign)),
    );
    *f0 = nf0;
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn apply_perm64(
    f0: &mut std::arch::x86_64::__m128i,
    f1: &mut std::arch::x86_64::__m128i,
    p: *const Perm64,
) {
    use std::arch::x86_64::*;
    let a = _mm_load_si128((*p).a.as_ptr() as *const __m128i);
    let b = _mm_load_si128((*p).b.as_ptr() as *const __m128i);
    let c = _mm_load_si128((*p).c.as_ptr() as *const __m128i);
    let d = _mm_load_si128((*p).d.as_ptr() as *const __m128i);
    let nf0 = _mm_or_si128(_mm_shuffle_epi8(*f0, a), _mm_shuffle_epi8(*f1, b));
    *f1 = _mm_or_si128(_mm_shuffle_epi8(*f0, c), _mm_shuffle_epi8(*f1, d));
    *f0 = nf0;
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn step_one_32b(
    s: usize,
    f0: &mut std::arch::x86_64::__m128i,
    f1: &mut std::arch::x86_64::__m128i,
    tail: *mut u8,
    idx: std::arch::x86_64::__m256i,
    steps: *const Perm32,
    sign: std::arch::x86_64::__m128i,
) -> u64 {
    use std::arch::x86_64::*;
    if s < 33 {
        apply_perm32(f0, f1, steps.add(s - 1), sign);
    } else {
        let v = second_level(tail, s - 33, *f1, idx);
        *f1 = _mm_alignr_epi8::<15>(*f1, *f0);
        *f0 = _mm_or_si128(_mm_slli_si128::<1>(*f0), _mm_cvtsi32_si128(v as i32));
    }
    (_mm_cvtsi128_si32(*f0) as u8) as u64
}

// ============================================================================
// 3. Exhaustive algebraic proof check for all 31x31 = 961 pairs
// ============================================================================

#[cfg(target_arch = "x86_64")]
pub fn verify_pair32_algebra() -> Result<(), String> {
    if !is_x86_feature_detected!("avx2") || !is_x86_feature_detected!("bmi2") {
        return Err("AVX2/BMI2 required".into());
    }
    unsafe { verify_pair32_algebra_inner() }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn verify_pair32_algebra_inner() -> Result<(), String> {
    use std::arch::x86_64::*;
    let init: [u8; 32] = std::array::from_fn(|i| ((i * 7 + 13) & 0xff) as u8);
    let sign = _mm_set1_epi8(-128i8);
    let f0_init = _mm_loadu_si128(init.as_ptr() as *const __m128i);
    let f1_init = _mm_loadu_si128(init.as_ptr().add(16) as *const __m128i);

    for n1 in 1usize..32 {
        for n2 in 1usize..32 {
            // Scalar reference
            let mut list = init;
            let c1 = list[n1];
            list.copy_within(0..n1, 1);
            list[0] = c1;
            let c2 = list[n2];
            list.copy_within(0..n2, 1);
            list[0] = c2;

            // Check PAIR32_LIN, PAIR32_QUAD, PAIR32_64B_QUAD
            for mode in 0..3 {
                let mut f0 = f0_init;
                let mut f1 = f1_init;
                match mode {
                    0 => apply_perm32(&mut f0, &mut f1, PAIR32_LIN.as_ptr().add((n1 << 5) | n2), sign),
                    1 => apply_perm32(&mut f0, &mut f1, PAIR32_QUAD.as_ptr().add(quad_idx(n1, n2)), sign),
                    _ => apply_perm64(&mut f0, &mut f1, PAIR32_64B_QUAD.as_ptr().add(quad_idx(n1, n2))),
                }
                let mut got = [0u8; 32];
                _mm_storeu_si128(got.as_mut_ptr() as *mut __m128i, f0);
                _mm_storeu_si128(got.as_mut_ptr().add(16) as *mut __m128i, f1);
                let c12 = _mm_cvtsi128_si32(f0) as u32;
                let gc2 = (c12 & 0xff) as u8;
                let gc1 = ((c12 >> 8) & 0xff) as u8;
                if got != list || gc1 != c1 || gc2 != c2 {
                    return Err(format!(
                        "mode={mode} n1={n1} n2={n2}: got c=({gc1},{gc2}) want ({c1},{c2})"
                    ));
                }
            }
        }
    }
    Ok(())
}

// ============================================================================
// 4. Axis A: Standalone PAIR32 Collective Front on Production Compact u8 SymBuf
// ============================================================================

/// Variant modes for Axis A:
/// - `MODE = 0`: `P32_lin`       (32 B linear, 2 byte stores per record)
/// - `MODE = 1`: `P32_quad`      (32 B 4-quadrant, 2 byte stores per record)
/// - `MODE = 2`: `P32_64b`       (64 B pre-XORed 4-quadrant, 2 byte stores per record)
/// - `MODE = 3`: `P32_quad_s32`  (32 B 4-quadrant, packed u32 dual-record store)
/// - `MODE = 4`: `P32_lin_s32`   (32 B linear, packed u32 dual-record store)
/// - `MODE = 5`: `P32_64b_s32`   (64 B pre-XORed 4-quadrant, packed u32 dual-record store)
pub fn front_compact_pair32<const MODE: u8>(
    b: &CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if front_fast_p32(k) && b.syms.pos256.is_empty() {
        if let Some(n) = unsafe { front_avx2_u8_pair32::<MODE>(b, &b.syms.bytes, r) } {
            return Ok(n);
        }
    }
    crate::runs::front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_avx2_u8_pair32<const MODE: u8>(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    f.trusted = false;
    f.len = 0;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: identical 64-symbol u8 bitmap extraction (zero extra work) ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    wi += 1;
    *lit_base.add(wi) = 0;
    *one_base.add(wi) = 0;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    f.lit.set_len(wi + 2);
    f.one.set_len(wi + 2);
    let end = m;

    // ---- Pass 2: Branchless PAIR32 Collective Front ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let sign = _mm_set1_epi8(-128i8);
    let steps = STEP32_32B.as_ptr();
    let pair_lin = PAIR32_LIN.as_ptr();
    let pair_quad = PAIR32_QUAD.as_ptr();
    let pair_64b = PAIR32_64B_QUAD.as_ptr();

    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! long {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP);
            let more = recs.saturating_sub(1) as usize;
            big += total;
            if more > slack || big > b.max_len as u64 {
                return None;
            }
            slack -= more;
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }

    macro_rules! emit_one {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP {
                if $span > 22 {
                    return None;
                }
                long!(c, total);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            }
        }};
    }

    macro_rules! emit_pair {
        ($c1:expr, $l1:expr, $sp1:expr, $c2:expr, $l2:expr, $sp2:expr) => {{
            let (c1, l1, c2, l2): (u64, u64, u64, u64) = ($c1, $l1, $c2, $l2);
            if (l1 | l2) <= CAP {
                if MODE >= 3 {
                    let packed: u32 = (l1 as u32)
                        | ((c1 as u32) << 8)
                        | ((l2 as u32) << 16)
                        | ((c2 as u32) << 24);
                    (out as *mut u32).write_unaligned(packed);
                    out = out.add(2);
                } else {
                    *(out as *mut u8) = l1 as u8;
                    *(out as *mut u8).add(1) = c1 as u8;
                    *(out as *mut u8).add(2) = l2 as u8;
                    *(out as *mut u8).add(3) = c2 as u8;
                    out = out.add(2);
                }
                cnt[c1 as usize] += l1 as u32;
                cnt[c2 as usize] += l2 as u32;
            } else {
                emit_one!(c1, l1, $sp1);
                emit_one!(c2, l2, $sp2);
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(*s2u.as_ptr() as u64, open_len);
    }

    if let Some(mut t1) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            if w != 0 {
                // Fast pair path: two literals t1, t2 inside the same 64-symbol word.
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let s1 = *spw.add(t1) as usize;
                let s2 = *spw.add(t2) as usize;
                let n1 = s1 - 1;
                let n2 = s2 - 1;
                let (c1, c2) = if (n1 | n2) < 32 {
                    match MODE {
                        0 | 4 => {
                            let idx = (n1 << 5) | n2;
                            apply_perm32(&mut f0, &mut f1, pair_lin.add(idx), sign);
                        }
                        1 | 3 => {
                            let idx = ((n1 & 16) << 5)
                                | ((n2 & 16) << 4)
                                | ((n1 & 15) << 4)
                                | (n2 & 15);
                            apply_perm32(&mut f0, &mut f1, pair_quad.add(idx), sign);
                        }
                        _ => {
                            let idx = ((n1 & 16) << 5)
                                | ((n2 & 16) << 4)
                                | ((n1 & 15) << 4)
                                | (n2 & 15);
                            apply_perm64(&mut f0, &mut f1, pair_64b.add(idx));
                        }
                    }
                    let c12 = _mm_cvtsi128_si32(f0) as u32;
                    (((c12 >> 8) & 0xff) as u64, (c12 & 0xff) as u64)
                } else {
                    let c1 = step_one_32b(s1, &mut f0, &mut f1, tail, idx_v, steps, sign);
                    let c2 = step_one_32b(s2, &mut f0, &mut f1, tail, idx_v, steps, sign);
                    (c1, c2)
                };

                let len1 = _bzhi_u64(after, t2 as u32) >> t1;
                if w != 0 {
                    let t3 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let len2 = _bzhi_u64(after, t3 as u32) >> t2;
                    emit_pair!(c1, len1, t2 - t1, c2, len2, t3 - t2);
                    t1 = t3;
                } else {
                    let q2 = wi * 64 + t2;
                    let next = seek!();
                    let q3 = next.map_or(end, |t| wi * 64 + t);
                    if q3 - q2 > 22 {
                        return None;
                    }
                    let len2 = count!(q2, q3);
                    emit_pair!(c1, len1, t2 - t1, c2, len2, q3 - q2);
                    match next {
                        Some(t) => (t1, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                        None => break,
                    }
                }
            } else {
                // Single trailing literal in word `wi` (~3% of words)
                let s1 = *spw.add(t1) as usize;
                let c1 = step_one_32b(s1, &mut f0, &mut f1, tail, idx_v, steps, sign);
                let q1 = wi * 64 + t1;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q1 > 22 {
                    return None;
                }
                emit_one!(c1, count!(q1, q2), q2 - q1);
                match next {
                    Some(t) => (t1, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

// ============================================================================
// 5. Axis A (Column blocks): PAIR32 on `mtf_avx2_compact` (`records`/`random`)
// ============================================================================

pub fn mtf_compact_pair32(
    b: &CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if front_fast_p32(k) {
        return unsafe { mtf_avx2_compact_pair32(b, &b.syms.bytes, &b.syms.pos256, ll, counts) };
    }
    crate::mtf::mtf_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, ll, counts)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn mtf_avx2_compact_pair32(
    b: &CompactSymbols,
    bytes: &[u8],
    pos256: &[u32],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0u8; 224]);
    rows.0.copy_from_slice(&s2u[32..]);
    let tail = rows.0.as_mut_ptr();
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let sign = _mm_set1_epi8(-128i8);
    let steps = STEP32_32B.as_ptr();
    let pair_quad = PAIR32_QUAD.as_ptr();
    let (mut run, mut weight) = (0u32, 1u32);
    let out = ll.as_mut_ptr();
    let mut n = 0usize;

    macro_rules! flush_run {
        () => {{
            if run != 0 {
                if n + run as usize > max {
                    ll.set_len(n);
                    return Err(ErrorKind::BlockTooLong);
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                counts[c as usize] += run;
                if run <= 64 && n + 64 <= max {
                    let v = _mm256_broadcastb_epi8(f0);
                    _mm256_storeu_si256(out.add(n) as *mut __m256i, v);
                    _mm256_storeu_si256(out.add(n + 32) as *mut __m256i, v);
                } else {
                    std::ptr::write_bytes(out.add(n), c, run as usize);
                }
                n += run as usize;
                run = 0;
                weight = 1;
            }
        }};
    }

    macro_rules! run_slice {
        ($sl:expr) => {{
            let sl: &[u8] = $sl;
            let len = sl.len();
            let sp = sl.as_ptr();
            let mut i = 0usize;
            while i < len {
                let s1 = *sp.add(i) as usize;
                if s1 <= 1 {
                    if weight >= MAX_RUN_WEIGHT {
                        ll.set_len(n);
                        return Err(ErrorKind::RunTooLong);
                    }
                    run += (s1 as u32 + 1) * weight;
                    weight <<= 1;
                    i += 1;
                    continue;
                }
                flush_run!();
                // Try consecutive literal pair when both in [2..=32]
                if i + 1 < len && n + 2 <= max {
                    let s2 = *sp.add(i + 1) as usize;
                    if s2 >= 2 {
                        let n1 = s1 - 1;
                        let n2 = s2 - 1;
                        if (n1 | n2) < 32 {
                            let qidx = ((n1 & 16) << 5)
                                | ((n2 & 16) << 4)
                                | ((n1 & 15) << 4)
                                | (n2 & 15);
                            apply_perm32(&mut f0, &mut f1, pair_quad.add(qidx), sign);
                            let c12 = _mm_cvtsi128_si32(f0) as u32;
                            let c2 = (c12 & 0xff) as u8;
                            let c1 = ((c12 >> 8) & 0xff) as u8;
                            *out.add(n) = c1;
                            *out.add(n + 1) = c2;
                            counts[c1 as usize] += 1;
                            counts[c2 as usize] += 1;
                            n += 2;
                            i += 2;
                            continue;
                        }
                    }
                }
                if n >= max {
                    ll.set_len(n);
                    return Err(ErrorKind::BlockTooLong);
                }
                let c = step_one_32b(s1, &mut f0, &mut f1, tail, idx_v, steps, sign) as u8;
                counts[c as usize] += 1;
                *out.add(n) = c;
                n += 1;
                i += 1;
            }
        }};
    }

    let mut cur = 0usize;
    for &p in pos256 {
        let pi = p as usize;
        run_slice!(&bytes[cur..pi]);
        flush_run!();
        if n >= max {
            ll.set_len(n);
            return Err(ErrorKind::BlockTooLong);
        }
        let v = second_level(tail, 255 - 32, f1, idx_v);
        f1 = _mm_alignr_epi8::<15>(f1, f0);
        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        counts[v as usize] += 1;
        *out.add(n) = v;
        n += 1;
        cur = pi + 1;
    }
    run_slice!(&bytes[cur..]);
    flush_run!();
    ll.set_len(n);
    Ok(n)
}

// ============================================================================
// 6. Axis B: Co-designed L1d Micro-Chunked Zero-SymBuf Huffman -> PAIR32 Runs
// ============================================================================

/// L1d-resident state bridging `Huff::decode_run`'s 1 KiB `chunk: [u8; CHUNK_LEN]`
/// directly into `Runs` via `PAIR32`, eliminating `SymBuf` (`u8` Vec) and heap bitmaps
/// for Runs-eligible blocks (`n_in_use <= 255`).
#[repr(C, align(64))]
struct FusedPair32State {
    // 64-byte aligned 224-byte MTF tail at offset 0 for `_mm256_load_si256` / `_mm256_store_si256`
    tail: [u8; 224],
    // 32-byte MTF front stored as arrays across chunk boundaries (zero vzeroupper across Huff)
    f0_arr: [u8; 16],
    f1_arr: [u8; 16],
    counts: [u32; 256],
    // Pending literal / run state across 1 KiB chunk boundaries
    cur_byte: u8,
    has_pending: bool,
    pending_run: u64,
    pending_weight: u32,
    total_rows: u64,
    max_len: usize,
    slack: usize,
    err: Option<ErrorKind>,
}

impl FusedPair32State {
    fn new(seq_to_unseq: &[u8; 256], max_len: usize, runs: &mut Runs) -> Self {
        let mut f0_arr = [0u8; 16];
        let mut f1_arr = [0u8; 16];
        let mut tail = [0u8; 224];
        f0_arr.copy_from_slice(&seq_to_unseq[0..16]);
        f1_arr.copy_from_slice(&seq_to_unseq[16..32]);
        tail.copy_from_slice(&seq_to_unseq[32..256]);
        runs.trusted = false;
        runs.len = 0;
        runs.runs.clear();
        let slack = max_len / CAP as usize + 1;
        // Pre-reserve once for the entire block: every record covers >= 1 row, so a valid
        // block with <= max_len rows produces at most `max_len` records (even if every run
        // is length 1, or split at CAP=127), plus 16 safety margin. Zero reallocs inside AVX2!
        runs.runs.reserve(max_len + slack + 16);
        Self {
            f0_arr,
            f1_arr,
            tail,
            counts: [0u32; 256],
            cur_byte: seq_to_unseq[0],
            has_pending: false,
            pending_run: 0,
            pending_weight: 1,
            total_rows: 0,
            max_len,
            slack,
            err: None,
        }
    }

    #[inline(always)]
    fn push_long(&mut self, runs: &mut Runs, c: u8, total: u64) -> bool {
        self.total_rows += total;
        if self.total_rows > self.max_len as u64 {
            self.err = Some(ErrorKind::BlockTooLong);
            return false;
        }
        self.counts[c as usize] += total as u32;
        let mut left = total;
        while left > 0 {
            let len = left.min(CAP);
            runs.runs.push(((c as u16) << 8) | (len as u16));
            left -= len;
        }
        true
    }

    /// Drain one L1d-hot `chunk` (up to `CHUNK_LEN` bytes, zero `pos256` since `n_in_use <= 255`)
    /// directly into `runs` using stack-resident `u64` bitmaps + `PAIR32` (zero `SymBuf` alloc,
    /// zero reallocs, zero hot `vzeroupper`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn drain_chunk_avx2(&mut self, chunk: &[u8], runs: &mut Runs) {
        use std::arch::x86_64::*;
        if self.err.is_some() || chunk.is_empty() {
            return;
        }
        let m = chunk.len();
        debug_assert!(m <= CHUNK_LEN);
        let sp = chunk.as_ptr();

        // Stack-resident 20-word L1d-hot bitmaps (zero heap allocation!)
        let mut lit_arr = [0u64; 20];
        let mut one_arr = [0u64; 20];
        let v0 = _mm256_setzero_si256();
        let v1 = _mm256_set1_epi8(1);
        let n64 = m >> 6;
        let mut wi = 0usize;
        while wi < n64 {
            let p0 = sp.add(wi * 64);
            let x0 = _mm256_loadu_si256(p0 as *const __m256i);
            let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
            let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
            let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            *lit_arr.as_mut_ptr().add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
            *one_arr.as_mut_ptr().add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
            wi += 1;
        }
        let rem = m & 63;
        let (mut l64, mut o64) = (0u64, 0u64);
        let tail_p = sp.add(wi * 64);
        for t in 0..rem {
            let s = *tail_p.add(t);
            o64 |= ((s != 0) as u64) << t;
            l64 |= ((s > 1) as u64) << t;
        }
        o64 |= 1u64 << rem;
        *lit_arr.as_mut_ptr().add(wi) = l64;
        *one_arr.as_mut_ptr().add(wi) = o64;
        let last = m / 64;

        let litp = lit_arr.as_ptr();
        let onep = one_arr.as_ptr();
        let mut wi = 0usize;
        let mut w = *litp;

        macro_rules! seek {
            () => {{
                loop {
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = *litp.add(wi);
                }
            }};
        }
        macro_rules! count_bits {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        // 1. Absorb leading RUNA/RUNB symbols of this chunk into pending_run
        let first = seek!();
        let q0 = first.map_or(m, |t| wi * 64 + t);
        if q0 > 0 {
            let mut weight = self.pending_weight;
            let mut run = self.pending_run;
            for i in 0..q0 {
                if weight >= MAX_RUN_WEIGHT {
                    self.err = Some(ErrorKind::RunTooLong);
                    return;
                }
                let sb = *sp.add(i) as u64;
                run += (sb + 1) * (weight as u64);
                weight <<= 1;
            }
            self.pending_run = run;
            self.pending_weight = weight;
        }

        let Some(mut t1) = first else {
            return;
        };

        let base_len = runs.runs.len();
        let out0 = runs.runs.as_mut_ptr().add(base_len);
        let mut out = out0;
        let out_limit = runs.runs.as_mut_ptr().add(self.max_len + self.slack);
        let cnt = &mut self.counts;
        let mut chunk_rows = 0u64;

        // Flush previous pending byte+run directly via `out` (zero Vec::push / zero vzeroupper!)
        let close_len = self.pending_run + if self.has_pending { 1 } else { 0 };
        if close_len > 0 {
            chunk_rows += close_len;
            if self.total_rows + chunk_rows > self.max_len as u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            let c = self.cur_byte as u64;
            cnt[c as usize] += close_len as u32;
            let mut left = close_len;
            while left > 0 {
                let len = left.min(CAP);
                if out >= out_limit {
                    self.err = Some(ErrorKind::BlockTooLong);
                    return;
                }
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }
        self.pending_run = 0;
        self.pending_weight = 1;
        self.has_pending = false;

        // Guard short-record capacity for the whole chunk once (`m` literals max):
        if out.add(m + 2) > out_limit {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }

        let mut f0 = _mm_loadu_si128(self.f0_arr.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(self.f1_arr.as_ptr() as *const __m128i);
        let tail_ptr = self.tail.as_mut_ptr();
        let idx_v = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let sign = _mm_set1_epi8(-128i8);
        let steps = STEP32_32B.as_ptr();
        let pair_quad = PAIR32_QUAD.as_ptr();
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);

        macro_rules! emit_one_chunk {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total > CAP {
                    if $span > 22 {
                        self.err = Some(ErrorKind::RunTooLong);
                        return;
                    }
                    chunk_rows += total;
                    if self.total_rows + chunk_rows > self.max_len as u64 {
                        self.err = Some(ErrorKind::BlockTooLong);
                        return;
                    }
                    cnt[c as usize] += total as u32;
                    let mut left = total;
                    while left > 0 {
                        let len = left.min(CAP);
                        if out >= out_limit {
                            self.err = Some(ErrorKind::BlockTooLong);
                            return;
                        }
                        *out = ((c << 8) | len) as u16;
                        out = out.add(1);
                        left -= len;
                    }
                } else {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                    cnt[c as usize] += total as u32;
                    chunk_rows += total;
                }
            }};
        }

        macro_rules! emit_pair_chunk {
            ($c1:expr, $l1:expr, $sp1:expr, $c2:expr, $l2:expr, $sp2:expr) => {{
                let (c1, l1, c2, l2): (u64, u64, u64, u64) = ($c1, $l1, $c2, $l2);
                if (l1 | l2) <= CAP {
                    let packed: u32 = (l1 as u32)
                        | ((c1 as u32) << 8)
                        | ((l2 as u32) << 16)
                        | ((c2 as u32) << 24);
                    (out as *mut u32).write_unaligned(packed);
                    out = out.add(2);
                    cnt[c1 as usize] += l1 as u32;
                    cnt[c2 as usize] += l2 as u32;
                    chunk_rows += l1 + l2;
                } else {
                    emit_one_chunk!(c1, l1, $sp1);
                    emit_one_chunk!(c2, l2, $sp2);
                }
            }};
        }

        let last_byte: u8;
        let last_pos: usize;
        loop {
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let s1 = *spw.add(t1) as usize;
                let s2 = *spw.add(t2) as usize;
                let n1 = s1 - 1;
                let n2 = s2 - 1;
                let (c1, c2) = if (n1 | n2) < 32 {
                    let qidx = ((n1 & 16) << 5)
                        | ((n2 & 16) << 4)
                        | ((n1 & 15) << 4)
                        | (n2 & 15);
                    apply_perm32(&mut f0, &mut f1, pair_quad.add(qidx), sign);
                    let c12 = _mm_cvtsi128_si32(f0) as u32;
                    (((c12 >> 8) & 0xff) as u64, (c12 & 0xff) as u64)
                } else {
                    let c1 = step_one_32b(s1, &mut f0, &mut f1, tail_ptr, idx_v, steps, sign);
                    let c2 = step_one_32b(s2, &mut f0, &mut f1, tail_ptr, idx_v, steps, sign);
                    (c1, c2)
                };
                let len1 = _bzhi_u64(after, t2 as u32) >> t1;
                if w != 0 {
                    let t3 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let len2 = _bzhi_u64(after, t3 as u32) >> t2;
                    emit_pair_chunk!(c1, len1, t2 - t1, c2, len2, t3 - t2);
                    t1 = t3;
                } else {
                    let q2 = wi * 64 + t2;
                    let next = seek!();
                    match next {
                        Some(t3) => {
                            let q3 = wi * 64 + t3;
                            if q3 - q2 > 22 {
                                self.err = Some(ErrorKind::RunTooLong);
                                return;
                            }
                            let len2 = count_bits!(q2, q3);
                            emit_pair_chunk!(c1, len1, t2 - t1, c2, len2, q3 - q2);
                            t1 = t3;
                            after = *onep.add(wi) >> 1;
                            spw = sp.add(wi * 64);
                        }
                        None => {
                            emit_one_chunk!(c1, len1, t2 - t1);
                            last_byte = c2 as u8;
                            last_pos = q2;
                            break;
                        }
                    }
                }
            } else {
                let s1 = *spw.add(t1) as usize;
                let c1 = step_one_32b(s1, &mut f0, &mut f1, tail_ptr, idx_v, steps, sign);
                let q1 = wi * 64 + t1;
                let next = seek!();
                match next {
                    Some(t2) => {
                        let q2 = wi * 64 + t2;
                        if q2 - q1 > 22 {
                            self.err = Some(ErrorKind::RunTooLong);
                            return;
                        }
                        emit_one_chunk!(c1, count_bits!(q1, q2), q2 - q1);
                        t1 = t2;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                    }
                    None => {
                        last_byte = c1 as u8;
                        last_pos = q1;
                        break;
                    }
                }
            }
        }

        let cur_n = out.offset_from(out0) as usize;
        runs.runs.set_len(base_len + cur_n);
        self.total_rows += chunk_rows;
        if self.total_rows > self.max_len as u64 {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }
        _mm_storeu_si128(self.f0_arr.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(self.f1_arr.as_mut_ptr() as *mut __m128i, f1);

        self.cur_byte = last_byte;
        self.has_pending = true;
        let mut run = 0u64;
        let mut weight = 1u32;
        for i in (last_pos + 1)..m {
            if weight >= MAX_RUN_WEIGHT {
                self.err = Some(ErrorKind::RunTooLong);
                return;
            }
            let sb = *sp.add(i) as u64;
            run += (sb + 1) * (weight as u64);
            weight <<= 1;
        }
        self.pending_run = run;
        self.pending_weight = weight;
    }

    fn finish(mut self, runs: &mut Runs) -> Result<usize, ErrorKind> {
        if let Some(e) = self.err {
            return Err(e);
        }
        let close_len = self.pending_run + if self.has_pending { 1 } else { 0 };
        if close_len > 0 {
            if !self.push_long(runs, self.cur_byte, close_len) {
                return Err(self.err.unwrap_or(ErrorKind::BlockTooLong));
            }
        }
        if self.total_rows > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        runs.counts = self.counts;
        let n = self.total_rows as usize;
        runs.trusted = n < (1 << 24);
        runs.len = n;
        Ok(n)
    }
}

struct FusedPair32Sink<'a> {
    st: FusedPair32State,
    runs: &'a mut Runs,
}

impl<'a> crate::huff::SymSink for FusedPair32Sink<'a> {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], _pos: &[u16]) {
        // Only invoked for blocks with `n_in_use <= 255` (`_pos` always empty).
        unsafe { self.st.drain_chunk_avx2(chunk, self.runs) };
    }
    #[inline(always)]
    fn push_end(&mut self, _eob: u16) {}
}

pub enum FusedFrontItem {
    Runs {
        crc: u32,
        orig_ptr: u32,
        max_len: usize,
        n: usize,
    },
    Column(CompactSymbols),
    End(u32),
}

/// Fused L1d micro-chunked Huffman -> PAIR32 Runs acquisition (`F1_P32`):
/// For Runs-eligible blocks (`n_in_use <= 255` and `n_sel >= 100` heuristic matching
/// large Wikidata/text/runs blocks, with exact `takes_runs` equivalence on small/alpha-256
/// blocks via `Column` fallback), streams `Huff::decode_run`'s 1 KiB L1d chunk straight into
/// `FusedPair32Sink` with zero `SymBuf` allocation and zero heap bitmaps!
///
/// NOTE: For exact parity with `takes_runs_compact` (`n_in_use <= 255` and `m <= max_len`),
/// blocks where `n_in_use == 256` or `n_sel < 80` use the compact `SymBuf` path (`Column` /
/// `PAIR32` front). On malformed inputs, preserves exact `ErrorKind` precedence (Huffman
/// errors before RLE2/MTF errors, matching `read_item_compact` -> `front_compact`).
pub fn read_item_fused_pair32(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    runs: &mut Runs,
    sc: &mut ScanScratch,
    k: Kernels,
) -> Result<(FusedFrontItem, SymBuf), (ErrorKind, SymBuf)> {
    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) =
        match read_block_header_pub(br, level, sc) {
            Ok(ParsedHeaderPub::End(stored)) => return Ok((FusedFrontItem::End(stored), syms)),
            Ok(ParsedHeaderPub::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            Err(e) => return Err((e, syms)),
        };

    let total_sel: usize = sc.runs[..n_runs].iter().map(|&(_, c)| c as usize).sum();
    let max_syms_est = total_sel * 50;
    // Gate F1_P32 to AVX2+BMI2, zero symbol-256 (`eob <= 256`), non-tiny (`total_sel >= 16`),
    // and compressible (`max_syms_est <= max_len * 3 / 4`), matching `takes_runs_compact`
    // while keeping tiny/random/records blocks on the compact SymBuf path.
    let use_fused = front_fast_p32(k)
        && eob <= 256
        && total_sel >= 16
        && max_syms_est <= (max_len / 4) * 3;

    let data = br.parts().0;
    if use_fused {
        let mut sink = FusedPair32Sink {
            st: FusedPair32State::new(&seq_to_unseq, max_len, runs),
            runs,
        };
        let (res, r) = decode_runs_pub(
            &sc.tables,
            &sc.runs[..n_runs],
            r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &mut sink,
        );
        br.set(r);
        match res {
            Ok(()) => match sink.st.finish(sink.runs) {
                Ok(n) => Ok((
                    FusedFrontItem::Runs {
                        crc,
                        orig_ptr,
                        max_len,
                        n,
                    },
                    syms,
                )),
                Err(e) => Err((e, syms)),
            },
            Err(e) => Err((e, syms)),
        }
    } else {
        syms.clear();
        if syms.bytes.capacity() < MAX_SYMS {
            syms.bytes.reserve(MAX_SYMS);
        }
        let (res, r) = decode_runs_pub(
            &sc.tables,
            &sc.runs[..n_runs],
            r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &mut syms,
        );
        br.set(r);
        match res {
            Ok(()) => Ok((
                FusedFrontItem::Column(CompactSymbols {
                    crc,
                    orig_ptr,
                    seq_to_unseq,
                    syms,
                    eob,
                    max_len,
                }),
                SymBuf::default(),
            )),
            Err(e) => Err((e, syms)),
        }
    }
}

// ============================================================================
// 7. Attempt 2 Rescue #1: Zero-Spill Nested-Loop PAIR32 + Outlined Cold Paths
// ============================================================================

struct LongState {
    slack: usize,
    big: u64,
    max_len: u64,
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[cold]
#[inline(never)]
unsafe fn emit_long_cold(
    mut out: *mut u16,
    cnt: *mut u32,
    st: &mut LongState,
    c: u64,
    total: u64,
) -> *mut u16 {
    // Inside a 64-bit word `span > 22` iff `total >= (1 << 22)`; cross-word and opening runs
    // pre-check `span <= 22` so valid totals are always strictly `< (1 << 22)`.
    if total >= (1u64 << 22) {
        return std::ptr::null_mut();
    }
    let recs = total.div_ceil(CAP);
    let more = recs.saturating_sub(1) as usize;
    st.big += total;
    if more > st.slack || st.big > st.max_len {
        return std::ptr::null_mut();
    }
    st.slack -= more;
    *cnt.add(c as usize) += total as u32;
    let mut left = total;
    while left > 0 {
        let len = left.min(CAP);
        *out = ((c << 8) | len) as u16;
        out = out.add(1);
        left -= len;
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[cold]
#[inline(never)]
unsafe fn step_one_slow(
    f: std::arch::x86_64::__m256i,
    n: usize,
    tail: *mut u8,
) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::*;
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let mut f0 = _mm256_castsi256_si128(f);
    let mut f1 = _mm256_extracti128_si256::<1>(f);
    let v = second_level(tail, n - 32, f1, idx_v);
    f1 = _mm_alignr_epi8::<15>(f1, f0);
    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
    _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[cold]
#[inline(never)]
unsafe fn step_pair_slow(
    f: std::arch::x86_64::__m256i,
    n1: usize,
    n2: usize,
    tail: *mut u8,
) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::*;
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps64 = STEP32_64B.as_ptr();
    let mut f0 = _mm256_castsi256_si128(f);
    let mut f1 = _mm256_extracti128_si256::<1>(f);
    if n1 < 32 {
        // Guaranteed `(n1 | n2) >= 32` => `n2 >= 32` deterministically (zero branch on n2!).
        apply_perm64(&mut f0, &mut f1, steps64.add(n1));
        let v2 = second_level(tail, n2 - 32, f1, idx_v);
        f1 = _mm_alignr_epi8::<15>(f1, f0);
        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v2 as i32));
    } else {
        let v1 = second_level(tail, n1 - 32, f1, idx_v);
        f1 = _mm_alignr_epi8::<15>(f1, f0);
        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v1 as i32));
        if n2 < 32 {
            apply_perm64(&mut f0, &mut f1, steps64.add(n2));
        } else {
            let v2 = second_level(tail, n2 - 32, f1, idx_v);
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v2 as i32));
        }
    }
    _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1)
}

/// Attempt 2 Rescue #1 front modes:
/// - `MODE = 0`: `S1_step32_cold` (single-literal 64B `STEP32_64B` + outlined cold paths, scientific control)
/// - `MODE = 1`: `P32v2_lin`      (32B linear `PAIR32_LIN`, zero-shift `u16` store, outlined cold paths)
/// - `MODE = 2`: `P32v2_quad`     (32B 4-quadrant `PAIR32_QUAD`, zero-shift `u16` store, outlined cold paths)
/// - `MODE = 3`: `P32v2_64b_lin`  (64B pre-XORed linear `PAIR32_64B_LIN`, 0 `vpxor`, zero-shift `u16` store)
/// - `MODE = 4`: `P32v2_lin_u8s`  (32B linear `PAIR32_LIN`, separate `u8` stores)
pub fn front_compact_v2<const MODE: u8>(
    b: &CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if front_fast_p32(k) && b.syms.pos256.is_empty() {
        if let Some(n) = unsafe { front_avx2_u8_v2::<MODE>(b, &b.syms.bytes, r) } {
            return Ok(n);
        }
    }
    crate::runs::front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_avx2_u8_v2<const MODE: u8>(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    f.trusted = false;
    f.len = 0;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: identical 64-symbol u8 bitmap extraction ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    wi += 1;
    *lit_base.add(wi) = 0;
    *one_base.add(wi) = 0;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    f.lit.set_len(wi + 2);
    f.one.set_len(wi + 2);
    let end = m;

    // ---- Pass 2: Zero-Spill Nested-Loop Front ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);

    let mut long_st = LongState {
        slack: b.max_len / CAP as usize + 1,
        big: 0,
        max_len: b.max_len as u64,
    };
    f.runs.clear();
    f.runs.reserve(m + long_st.slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let cnt_ptr = cnt.as_mut_ptr();
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);

    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        out = emit_long_cold(out, cnt_ptr, &mut long_st, *s2u.as_ptr() as u64, open_len);
        if out.is_null() {
            return None;
        }
    }

    let steps64 = STEP32_64B.as_ptr();
    if MODE == 0 {
        // Scientific control: single-literal 64B STEPS with outlined cold paths & nested loop.
        if let Some(mut t1) = first {
            'words0: loop {
                let after = *onep.add(wi) >> 1;
                let spw = sp.add(wi * 64);
                let c_tail: u64;
                loop {
                    let n1 = (*spw.add(t1) as usize) - 1;
                    if n1 < 32 {
                        apply_perm64(&mut f0, &mut f1, steps64.add(n1));
                    } else {
                        let fv = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1);
                        let nf = step_one_slow(fv, n1, tail);
                        f0 = _mm256_castsi256_si128(nf);
                        f1 = _mm256_extracti128_si256::<1>(nf);
                    }
                    let c = (_mm_cvtsi128_si32(f0) as u8) as u64;
                    if w == 0 {
                        c_tail = c;
                        break;
                    }
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let len = _bzhi_u64(after, t2 as u32) >> t1;
                    if len <= CAP {
                        *(out as *mut u8) = len as u8;
                        *(out as *mut u8).add(1) = c as u8;
                        out = out.add(1);
                        *cnt_ptr.add(c as usize) += len as u32;
                    } else {
                        out = emit_long_cold(out, cnt_ptr, &mut long_st, c, len);
                        if out.is_null() {
                            return None;
                        }
                    }
                    t1 = t2;
                }
                let q1 = wi * 64 + t1;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q1 > 22 {
                    return None;
                }
                let len = count!(q1, q2);
                if len <= CAP {
                    *(out as *mut u8) = len as u8;
                    *(out as *mut u8).add(1) = c_tail as u8;
                    out = out.add(1);
                    *cnt_ptr.add(c_tail as usize) += len as u32;
                } else {
                    out = emit_long_cold(out, cnt_ptr, &mut long_st, c_tail, len);
                    if out.is_null() {
                        return None;
                    }
                }
                match next {
                    Some(t) => t1 = t,
                    None => break 'words0,
                }
            }
        }
    } else if let Some(mut t1) = first {
        let sign = _mm_set1_epi8(-128i8);
        let pair_lin = PAIR32_LIN.as_ptr();
        let pair_quad = PAIR32_QUAD.as_ptr();
        let pair_64b_lin = PAIR32_64B_LIN.as_ptr();
        'words: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let (c_tail, t_tail): (u64, usize);
            loop {
                if w == 0 {
                    let n1 = (*spw.add(t1) as usize) - 1;
                    if n1 < 32 {
                        apply_perm64(&mut f0, &mut f1, steps64.add(n1));
                    } else {
                        let fv = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1);
                        let nf = step_one_slow(fv, n1, tail);
                        f0 = _mm256_castsi256_si128(nf);
                        f1 = _mm256_extracti128_si256::<1>(nf);
                    }
                    c_tail = (_mm_cvtsi128_si32(f0) as u8) as u64;
                    t_tail = t1;
                    break;
                }
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let len1 = _bzhi_u64(after, t2 as u32) >> t1;
                let n1 = (*spw.add(t1) as usize) - 1;
                let n2 = (*spw.add(t2) as usize) - 1;
                // `t1` is dead beyond this point!
                if (n1 | n2) < 32 {
                    match MODE {
                        1 | 4 => apply_perm32(&mut f0, &mut f1, pair_lin.add((n1 << 5) | n2), sign),
                        2 => apply_perm32(&mut f0, &mut f1, pair_quad.add(quad_idx(n1, n2)), sign),
                        _ => apply_perm64(&mut f0, &mut f1, pair_64b_lin.add((n1 << 5) | n2)),
                    }
                } else {
                    let fv = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1);
                    let nf = step_pair_slow(fv, n1, n2, tail);
                    f0 = _mm256_castsi256_si128(nf);
                    f1 = _mm256_extracti128_si256::<1>(nf);
                }
                let c12 = _mm_cvtsi128_si32(f0) as u32;
                let c1 = ((c12 >> 8) & 0xff) as usize;
                let c2 = (c12 & 0xff) as usize;
                if len1 <= CAP {
                    if MODE == 4 {
                        *(out as *mut u8) = len1 as u8;
                        *(out as *mut u8).add(1) = c1 as u8;
                    } else {
                        *out = ((c12 & 0xff00) | (len1 as u32)) as u16;
                    }
                    out = out.add(1);
                    *cnt_ptr.add(c1) += len1 as u32;
                } else {
                    out = emit_long_cold(out, cnt_ptr, &mut long_st, c1 as u64, len1);
                    if out.is_null() {
                        return None;
                    }
                }
                if w == 0 {
                    c_tail = c2 as u64;
                    t_tail = t2;
                    break;
                }
                let t3 = w.trailing_zeros() as usize;
                w &= w - 1;
                let len2 = _bzhi_u64(after, t3 as u32) >> t2;
                if len2 <= CAP {
                    if MODE == 4 {
                        *(out as *mut u8) = len2 as u8;
                        *(out as *mut u8).add(1) = c2 as u8;
                    } else {
                        *out = (((c2 as u32) << 8) | (len2 as u32)) as u16;
                    }
                    out = out.add(1);
                    *cnt_ptr.add(c2) += len2 as u32;
                } else {
                    out = emit_long_cold(out, cnt_ptr, &mut long_st, c2 as u64, len2);
                    if out.is_null() {
                        return None;
                    }
                }
                t1 = t3;
            }
            let q1 = wi * 64 + t_tail;
            let next = seek!();
            let q2 = next.map_or(end, |t| wi * 64 + t);
            if q2 - q1 > 22 {
                return None;
            }
            let len = count!(q1, q2);
            if len <= CAP {
                *out = (((c_tail as u32) << 8) | (len as u32)) as u16;
                out = out.add(1);
                *cnt_ptr.add(c_tail as usize) += len as u32;
            } else {
                out = emit_long_cold(out, cnt_ptr, &mut long_st, c_tail, len);
                if out.is_null() {
                    return None;
                }
            }
            match next {
                Some(t) => t1 = t,
                None => break 'words,
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

// ============================================================================
// 8. Attempt 3 Rescue #2: Pure Zero-Call Leaf PAIR32 (Single `second_level`)
// ============================================================================

/// Attempt 3 pure leaf modes (zero `call`s, single `second_level`, hoisted base ptr):
/// - `MODE = 0`: `P32v3_lin`     (32B linear PAIR32, zero-shift u16 stores)
/// - `MODE = 1`: `P32v3_64b_lin` (64B pre-XORed linear PAIR32, 0 vpxor, zero-shift u16 stores)
/// - `MODE = 2`: `P32v3_64b_u8s` (64B pre-XORed linear PAIR32, 0 vpxor, separate u8 stores)
pub fn front_compact_v3<const MODE: u8>(
    b: &CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if front_fast_p32(k) && b.syms.pos256.is_empty() {
        if let Some(n) = unsafe { front_avx2_u8_v3::<MODE>(b, &b.syms.bytes, r) } {
            return Ok(n);
        }
    }
    crate::runs::front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_avx2_u8_v3<const MODE: u8>(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    f.trusted = false;
    f.len = 0;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: identical 64-symbol u8 bitmap extraction ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    wi += 1;
    *lit_base.add(wi) = 0;
    *one_base.add(wi) = 0;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    f.lit.set_len(wi + 2);
    f.one.set_len(wi + 2);
    let end = m;

    // ---- Pass 2: Pure Leaf Zero-Call PAIR32 ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let sign = _mm_set1_epi8(-128i8);
    let steps64 = STEP32_64B.as_ptr();
    let pair_lin = PAIR32_LIN.as_ptr();
    let pair_64b = PAIR32_64B_LIN.as_ptr();

    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! long {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP);
            let more = recs.saturating_sub(1) as usize;
            big += total;
            if more > slack || big > b.max_len as u64 {
                return None;
            }
            slack -= more;
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP {
                if $span > 22 {
                    return None;
                }
                long!(c, total);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(*s2u.as_ptr() as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s1 = *spw.add(tz) as usize;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                let s2 = *spw.add(t2) as usize;
                let n1 = s1 - 1;
                let n2 = s2 - 1;
                if (n1 | n2) < 32 {
                    w &= w - 1;
                    let len1 = _bzhi_u64(after, t2 as u32) >> tz;
                    let idx = (n1 << 5) | n2;
                    if MODE == 0 {
                        apply_perm32(&mut f0, &mut f1, pair_lin.add(idx), sign);
                    } else {
                        apply_perm64(&mut f0, &mut f1, pair_64b.add(idx));
                    }
                    let c12 = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((c12 >> 8) & 0xff) as u64;
                    let c2 = (c12 & 0xff) as u64;
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        let len2 = _bzhi_u64(after, t3 as u32) >> t2;
                        if (len1 | len2) <= CAP {
                            if MODE == 2 {
                                *(out as *mut u8) = len1 as u8;
                                *(out as *mut u8).add(1) = c1 as u8;
                                *(out as *mut u8).add(2) = len2 as u8;
                                *(out as *mut u8).add(3) = c2 as u8;
                            } else {
                                *out = ((c12 & 0xff00) | (len1 as u32)) as u16;
                                *out.add(1) = (((c2 as u32) << 8) | (len2 as u32)) as u16;
                            }
                            out = out.add(2);
                            cnt[c1 as usize] += len1 as u32;
                            cnt[c2 as usize] += len2 as u32;
                            tz = t3;
                            continue;
                        }
                        emit!(c1, len1, t2 - tz);
                        emit!(c2, len2, t3 - t2);
                        tz = t3;
                        continue;
                    }
                    // Pair ended on last literal `t2` of word `wi`
                    emit!(c1, len1, t2 - tz);
                    let q = wi * 64 + t2;
                    let next = seek!();
                    let q2 = next.map_or(end, |t| wi * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit!(c2, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                        None => break,
                    }
                    continue;
                }
            }
            // Single-literal path (word-end odd literal OR `(n1 | n2) >= 32` cold fallback).
            // ONLY ONE `second_level` in the entire function!
            if s1 < 33 {
                apply_perm64(&mut f0, &mut f1, steps64.add(s1 - 1));
            } else {
                let v = second_level(tail, s1 - 33, f1, idx_v);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 {
                    return None;
                }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

// ============================================================================
// 9. Exploratory Follow-Up v4: Zero-Spill Leaf PAIR32 + Single-Test Slow Path
// ============================================================================

/// Exploratory v4 leaf modes (0 `call`s, 1 `second_level`, immediate `c1` emit, single-test `s2`):
/// - `MODE = 0`: `P32v4_64b_u8s` (64B pre-XORed linear PAIR32, 0 vpxor, u8 stores)
/// - `MODE = 1`: `P32v4_32b_u8s` (32B sign-XOR linear PAIR32, u8 stores)
pub fn front_compact_v4<const MODE: u8>(
    b: &CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if front_fast_p32(k) && b.syms.pos256.is_empty() {
        if let Some(n) = unsafe { front_avx2_u8_v4::<MODE>(b, &b.syms.bytes, r) } {
            return Ok(n);
        }
    }
    crate::runs::front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_avx2_u8_v4<const MODE: u8>(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    f.trusted = false;
    f.len = 0;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: 64-symbol u8 bitmaps ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    wi += 1;
    *lit_base.add(wi) = 0;
    *one_base.add(wi) = 0;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    f.lit.set_len(wi + 2);
    f.one.set_len(wi + 2);
    let end = m;

    // ---- Pass 2: Zero-Spill Leaf PAIR32 + Single-Test Slow Path ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let sign = _mm_set1_epi8(-128i8);
    let steps64 = STEP32_64B.as_ptr();
    let pair_64b = PAIR32_64B_LIN.as_ptr();
    let pair_32b = PAIR32_LIN.as_ptr();

    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! long {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP);
            let more = recs.saturating_sub(1) as usize;
            big += total;
            if more > slack || big > b.max_len as u64 {
                return None;
            }
            slack -= more;
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    macro_rules! emit_intra {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total <= CAP {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            } else {
                if total >= (1u64 << 22) {
                    return None;
                }
                long!(c, total);
            }
        }};
    }
    macro_rules! emit_cross {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total <= CAP {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            } else {
                if $span > 22 {
                    return None;
                }
                long!(c, total);
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(*s2u.as_ptr() as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s1 = *spw.add(tz) as usize;
            let s_slow: usize;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                let s2 = *spw.add(t2) as usize;
                let n1 = s1 - 1;
                let n2 = s2 - 1;
                if (n1 | n2) < 32 {
                    w &= w - 1;
                    let len1 = _bzhi_u64(after, t2 as u32) >> tz;
                    // `tz` is DEAD here!
                    let idx = (n1 << 5) | n2;
                    if MODE == 0 {
                        apply_perm64(&mut f0, &mut f1, pair_64b.add(idx));
                    } else {
                        apply_perm32(&mut f0, &mut f1, pair_32b.add(idx), sign);
                    }
                    let c12 = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((c12 >> 8) & 0xff) as u64;
                    let c2 = (c12 & 0xff) as u64;
                    // Emit c1 immediately -> `c1`, `len1`, `c12` all die before touching t3/len2!
                    emit_intra!(c1, len1);
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        let len2 = _bzhi_u64(after, t3 as u32) >> t2;
                        emit_intra!(c2, len2);
                        tz = t3;
                        continue;
                    }
                    // Cross-word for c2
                    let q = wi * 64 + t2;
                    let next = seek!();
                    let q2 = next.map_or(end, |t| wi * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_cross!(c2, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                        None => break,
                    }
                    continue;
                }
                // Cold `(n1 | n2) >= 32` path: zero double-testing of `s2`!
                if n1 < 32 {
                    w &= w - 1;
                    let len1 = _bzhi_u64(after, t2 as u32) >> tz;
                    apply_perm64(&mut f0, &mut f1, steps64.add(n1));
                    let c1 = (_mm_cvtsi128_si32(f0) as u8) as u64;
                    emit_intra!(c1, len1);
                    tz = t2;
                    s_slow = s2; // guaranteed >= 33!
                } else {
                    s_slow = s1; // guaranteed >= 33!
                }
            } else {
                // Odd trailing literal in word `wi`
                if s1 < 33 {
                    apply_perm64(&mut f0, &mut f1, steps64.add(s1 - 1));
                    let c = (_mm_cvtsi128_si32(f0) as u8) as u64;
                    let q = wi * 64 + tz;
                    let next = seek!();
                    let q2 = next.map_or(end, |t| wi * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_cross!(c, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                        None => break,
                    }
                    continue;
                }
                s_slow = s1;
            }
            // SINGLE `second_level` in the entire function (`s_slow >= 33` guaranteed!)
            let v = second_level(tail, s_slow - 33, f1, idx_v);
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            let c = v as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let len = _bzhi_u64(after, t2 as u32) >> tz;
                emit_intra!(c, len);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 {
                    return None;
                }
                emit_cross!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

// ============================================================================
// 10. Axis B Rescue: Zero-SymBuf, Zero-vzeroupper L1d Fusion (`F2_S0`)
// ============================================================================

#[repr(C, align(64))]
struct FusedS0State {
    // 64-byte aligned 224-byte MTF tail at offset 0 for `_mm256_load_si256` / `_mm256_store_si256`
    tail: [u8; 224],
    f0_arr: [u8; 16],
    f1_arr: [u8; 16],
    counts: [u32; 256],
    cur_byte: u8,
    has_pending: bool,
    pending_run: u64,
    pending_weight: u32,
    total_rows: u64,
    max_len: usize,
    slack: usize,
    err: Option<ErrorKind>,
}

impl FusedS0State {
    fn new(seq_to_unseq: &[u8; 256], max_len: usize, runs: &mut Runs) -> Self {
        let mut tail = [0u8; 224];
        let mut f0_arr = [0u8; 16];
        let mut f1_arr = [0u8; 16];
        f0_arr.copy_from_slice(&seq_to_unseq[0..16]);
        f1_arr.copy_from_slice(&seq_to_unseq[16..32]);
        tail.copy_from_slice(&seq_to_unseq[32..256]);
        runs.trusted = false;
        runs.len = 0;
        runs.runs.clear();
        let slack = max_len / CAP as usize + 1;
        runs.runs.reserve(max_len + slack + 16);
        Self {
            tail,
            f0_arr,
            f1_arr,
            counts: [0u32; 256],
            cur_byte: seq_to_unseq[0],
            has_pending: false,
            pending_run: 0,
            pending_weight: 1,
            total_rows: 0,
            max_len,
            slack,
            err: None,
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn drain_chunk_s0_avx2(&mut self, chunk: &[u8], runs: &mut Runs) {
        use std::arch::x86_64::*;
        if self.err.is_some() || chunk.is_empty() {
            return;
        }
        let m = chunk.len();
        debug_assert!(m <= CHUNK_LEN);
        let sp = chunk.as_ptr();

        // Stack-resident 20-word L1d-hot bitmaps (320 B total, zero heap alloc!)
        let mut lit_arr = [0u64; 20];
        let mut one_arr = [0u64; 20];
        let v0 = _mm256_setzero_si256();
        let v1 = _mm256_set1_epi8(1);
        let n64 = m >> 6;
        let mut wi = 0usize;
        while wi < n64 {
            let p0 = sp.add(wi * 64);
            let x0 = _mm256_loadu_si256(p0 as *const __m256i);
            let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
            let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
            let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            *lit_arr.as_mut_ptr().add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
            *one_arr.as_mut_ptr().add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
            wi += 1;
        }
        let rem = m & 63;
        let (mut l64, mut o64) = (0u64, 0u64);
        let tail_p = sp.add(wi * 64);
        for t in 0..rem {
            let s = *tail_p.add(t);
            o64 |= ((s != 0) as u64) << t;
            l64 |= ((s > 1) as u64) << t;
        }
        o64 |= 1u64 << rem;
        *lit_arr.as_mut_ptr().add(wi) = l64;
        *one_arr.as_mut_ptr().add(wi) = o64;
        let last = m / 64;

        let litp = lit_arr.as_ptr();
        let onep = one_arr.as_ptr();
        let mut wi = 0usize;
        let mut w = *litp;

        macro_rules! seek {
            () => {{
                loop {
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = *litp.add(wi);
                }
            }};
        }
        macro_rules! count_bits {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        // Absorb leading RUNA/RUNB into pending_run
        let first = seek!();
        let q0 = first.map_or(m, |t| wi * 64 + t);
        if q0 > 0 {
            let mut weight = self.pending_weight;
            let mut run = self.pending_run;
            for i in 0..q0 {
                if weight >= MAX_RUN_WEIGHT {
                    self.err = Some(ErrorKind::RunTooLong);
                    return;
                }
                let sb = *sp.add(i) as u64;
                run += (sb + 1) * (weight as u64);
                weight <<= 1;
            }
            self.pending_run = run;
            self.pending_weight = weight;
        }

        let Some(mut tz) = first else {
            return;
        };

        let base_len = runs.runs.len();
        let out0 = runs.runs.as_mut_ptr().add(base_len);
        let mut out = out0;
        let out_limit = runs.runs.as_mut_ptr().add(self.max_len + self.slack);
        let cnt = self.counts.as_mut_ptr();
        let mut chunk_rows = 0u64;

        // Flush previous chunk's pending byte+run
        let close_len = self.pending_run + if self.has_pending { 1 } else { 0 };
        if close_len > 0 {
            chunk_rows += close_len;
            if self.total_rows + chunk_rows > self.max_len as u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            let c = self.cur_byte as u64;
            *cnt.add(c as usize) += close_len as u32;
            let mut left = close_len;
            while left > 0 {
                let len = left.min(CAP);
                if out >= out_limit {
                    self.err = Some(ErrorKind::BlockTooLong);
                    return;
                }
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }
        self.pending_run = 0;
        self.pending_weight = 1;
        self.has_pending = false;

        if out.add(m + 2) > out_limit {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }

        // Exact `S0_stock` 24-instruction leaf `STEP32_64B` loop (`2 KiB` L1d-hot!)
        let mut f0 = _mm_loadu_si128(self.f0_arr.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(self.f1_arr.as_ptr() as *const __m128i);
        let tail_ptr = self.tail.as_mut_ptr();
        let idx_v = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEP32_64B.as_ptr();
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);

        macro_rules! emit_s0 {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total <= CAP {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                    *cnt.add(c as usize) += total as u32;
                    chunk_rows += total;
                } else {
                    if $span > 22 {
                        self.err = Some(ErrorKind::RunTooLong);
                        return;
                    }
                    chunk_rows += total;
                    if self.total_rows + chunk_rows > self.max_len as u64 {
                        self.err = Some(ErrorKind::BlockTooLong);
                        return;
                    }
                    *cnt.add(c as usize) += total as u32;
                    let mut left = total;
                    while left > 0 {
                        let len = left.min(CAP);
                        if out >= out_limit {
                            self.err = Some(ErrorKind::BlockTooLong);
                            return;
                        }
                        *out = ((c << 8) | len) as u16;
                        out = out.add(1);
                        left -= len;
                    }
                }
            }};
        }

        let last_byte: u8;
        let last_pos: usize;
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                apply_perm64(&mut f0, &mut f1, steps.add(s - 1));
            } else {
                let v = second_level(tail_ptr, s - 33, f1, idx_v);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = (_mm_cvtsi128_si32(f0) as u8) as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit_s0!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q1 = wi * 64 + tz;
                let next = seek!();
                match next {
                    Some(t2) => {
                        let q2 = wi * 64 + t2;
                        if q2 - q1 > 22 {
                            self.err = Some(ErrorKind::RunTooLong);
                            return;
                        }
                        emit_s0!(c, count_bits!(q1, q2), q2 - q1);
                        tz = t2;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                    }
                    None => {
                        last_byte = c as u8;
                        last_pos = q1;
                        break;
                    }
                }
            }
        }

        let cur_n = out.offset_from(out0) as usize;
        runs.runs.set_len(base_len + cur_n);
        self.total_rows += chunk_rows;
        if self.total_rows > self.max_len as u64 {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }
        _mm_storeu_si128(self.f0_arr.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(self.f1_arr.as_mut_ptr() as *mut __m128i, f1);

        self.cur_byte = last_byte;
        self.has_pending = true;
        let mut run = 0u64;
        let mut weight = 1u32;
        for i in (last_pos + 1)..m {
            if weight >= MAX_RUN_WEIGHT {
                self.err = Some(ErrorKind::RunTooLong);
                return;
            }
            let sb = *sp.add(i) as u64;
            run += (sb + 1) * (weight as u64);
            weight <<= 1;
        }
        self.pending_run = run;
        self.pending_weight = weight;
    }

    fn finish(mut self, runs: &mut Runs) -> Result<usize, ErrorKind> {
        if let Some(e) = self.err {
            return Err(e);
        }
        let close_len = self.pending_run + if self.has_pending { 1 } else { 0 };
        if close_len > 0 {
            self.total_rows += close_len;
            if self.total_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = self.cur_byte;
            self.counts[c as usize] += close_len as u32;
            let mut left = close_len;
            while left > 0 {
                let len = left.min(CAP);
                runs.runs.push(((c as u16) << 8) | (len as u16));
                left -= len;
            }
        }
        if self.total_rows > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        runs.counts = self.counts;
        let n = self.total_rows as usize;
        runs.trusted = n < (1 << 24);
        runs.len = n;
        Ok(n)
    }
}

struct FusedS0Sink<'a> {
    st: FusedS0State,
    runs: &'a mut Runs,
}

impl<'a> crate::huff::SymSink for FusedS0Sink<'a> {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], _pos: &[u16]) {
        unsafe { self.st.drain_chunk_s0_avx2(chunk, self.runs) };
    }
    #[inline(always)]
    fn push_end(&mut self, _eob: u16) {}
}

/// Zero-`SymBuf`, zero-`vzeroupper`, L1d-resident `Huff::decode_run` -> `S0_stock` `STEP32_64B`
/// fusion (`F2_S0`). Uses `decode_runs_avx2` so both producer and consumer share the exact
/// `avx2,bmi1,bmi2,lzcnt,popcnt` target feature set with zero `vzeroupper` transitions.
pub fn read_item_fused_s0(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    runs: &mut Runs,
    sc: &mut ScanScratch,
    k: Kernels,
) -> Result<(FusedFrontItem, SymBuf), (ErrorKind, SymBuf)> {
    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) =
        match read_block_header_pub(br, level, sc) {
            Ok(ParsedHeaderPub::End(stored)) => return Ok((FusedFrontItem::End(stored), syms)),
            Ok(ParsedHeaderPub::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            Err(e) => return Err((e, syms)),
        };

    let total_sel: usize = sc.runs[..n_runs].iter().map(|&(_, c)| c as usize).sum();
    let max_syms_est = total_sel * 50;
    let use_fused = front_fast_p32(k)
        && eob <= 256
        && total_sel >= 16
        && max_syms_est <= (max_len / 4) * 3;

    let data = br.parts().0;
    if use_fused {
        let mut sink = FusedS0Sink {
            st: FusedS0State::new(&seq_to_unseq, max_len, runs),
            runs,
        };
        let (res, r) = unsafe {
            decode_runs_avx2(
                &sc.tables,
                &sc.runs[..n_runs],
                r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                &mut sink,
            )
        };
        br.set(r);
        match res {
            Ok(()) => match sink.st.finish(sink.runs) {
                Ok(n) => Ok((
                    FusedFrontItem::Runs {
                        crc,
                        orig_ptr,
                        max_len,
                        n,
                    },
                    syms,
                )),
                Err(e) => Err((e, syms)),
            },
            Err(e) => Err((e, syms)),
        }
    } else {
        syms.clear();
        if syms.bytes.capacity() < MAX_SYMS {
            syms.bytes.reserve(MAX_SYMS);
        }
        let (res, r) = decode_runs_pub(
            &sc.tables,
            &sc.runs[..n_runs],
            r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &mut syms,
        );
        br.set(r);
        match res {
            Ok(()) => Ok((
                FusedFrontItem::Column(CompactSymbols {
                    crc,
                    orig_ptr,
                    seq_to_unseq,
                    syms,
                    eob,
                    max_len,
                }),
                SymBuf::default(),
            )),
            Err(e) => Err((e, syms)),
        }
    }
}
