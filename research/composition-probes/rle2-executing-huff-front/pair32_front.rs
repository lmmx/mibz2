#![deny(unsafe_op_in_unsafe_fn)]
//! Attempt 2 Rescue (refined): Clean 32B-XOR `PAIR32` (`P32_XMM`, `P32_YMM`) and `PAIR24` (`P24_XMM`)
//! Transformation-Monoid Collective MTF Fronts on production `u8` `SymBuf`.
//!
//! Fixes all 5 codegen defects identified by `objdump` + Callgrind on initial `P32`:
//! 1. 4 byte stores instead of 10-instruction `rec32` shift/or packing (-6 insns/pair).
//! 2. Padded `[PairStep; 33 * 32]` table indexed directly by `(s1 << 5) | s2` (0 `sub 2`, 0 extra add;
//!    rows 0..1 are never touched in cache, so L1d footprint is identical to `31 x 31`).
//! 3. Hoisted `spw` and `pair_base` pointers inside tight inner pair loop (0 hot stack spills).
//! 4. `P32_YMM`: 256-bit YMM `PAIR32` (`vperm2i128` + `2 vpshufb` + `vpxor` + `vpor` = 6 vector
//!    instructions / 3 Port-5 ops for TWO literals = 1.5 Port-5 ops/literal, vs S0's 4.0!).
//! 5. `P24_XMM`: 18 KiB L1d-compact `s1, s2 <= 24` variant to test the L1d working-set cliff.

use crate::bits::Bits;
use crate::block::{self, CompactSymbols, ScanScratch, SymBuf};
use crate::runs::{Runs, STEPS};
use crate::{ErrorKind, Kernels};

const CAP: u64 = 127;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrontArm {
    P32Xmm,
    P32Ymm,
    P24Xmm,
}

#[cfg(target_arch = "x86_64")]
#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct PairStep {
    p0: [u8; 16],
    p1: [u8; 16],
}

/// XMM table layout: both `p0` and `p1` encode `0x00..0x0f => f0`, `0x80..0x8f => f1`.
/// Padded to `1057` entries (`32*32 + 32 + 1`) so `idx = (s1 << 5) + s2` requires ZERO subtraction
/// and compiles cleanly with `s2 == 32` without bit-5 collision.
#[cfg(target_arch = "x86_64")]
const fn build_pair32_xmm() -> [PairStep; 1057] {
    let mut tab = [PairStep {
        p0: [0; 16],
        p1: [0; 16],
    }; 1057];
    let mut s1 = 2usize;
    while s1 <= 32 {
        let mut s2 = 2usize;
        while s2 <= 32 {
            let mut arr = [0u8; 32];
            let mut i = 0usize;
            while i < 32 {
                arr[i] = i as u8;
                i += 1;
            }
            let k1 = s1 - 1;
            let v1 = arr[k1];
            let mut j = k1;
            while j > 0 {
                arr[j] = arr[j - 1];
                j -= 1;
            }
            arr[0] = v1;

            let k2 = s2 - 1;
            let v2 = arr[k2];
            let mut j = k2;
            while j > 0 {
                arr[j] = arr[j - 1];
                j -= 1;
            }
            arr[0] = v2;

            let mut p0 = [0u8; 16];
            let mut p1 = [0u8; 16];
            let mut lane = 0usize;
            while lane < 16 {
                let src0 = arr[lane];
                p0[lane] = if src0 < 16 { src0 } else { 0x80 | (src0 - 16) };
                let src1 = arr[16 + lane];
                p1[lane] = if src1 < 16 { src1 } else { 0x80 | (src1 - 16) };
                lane += 1;
            }
            tab[(s1 << 5) + s2] = PairStep { p0, p1 };
            s2 += 1;
        }
        s1 += 1;
    }
    tab
}

/// YMM table layout for `f = [f0 | f1]`, `f_swap = [f1 | f0]`:
/// - Low 16 bytes (`p0`, new `f0`): `0x00..0x0f => same lane (f0)`, `0x80..0x8f => cross lane (f1)`.
/// - High 16 bytes (`p1`, new `f1`): `0x00..0x0f => same lane (f1)`, `0x80..0x8f => cross lane (f0)`.
#[cfg(target_arch = "x86_64")]
const fn build_pair32_ymm() -> [PairStep; 1057] {
    let mut tab = build_pair32_xmm();
    let mut i = 0usize;
    while i < 1057 {
        let mut lane = 0usize;
        while lane < 16 {
            tab[i].p1[lane] ^= 0x80;
            lane += 1;
        }
        i += 1;
    }
    tab
}

/// Compact `PAIR24` table (`23 * 24 = 552` active entries, `19,200 B = 18.75 KiB`).
#[cfg(target_arch = "x86_64")]
const fn build_pair24_xmm() -> [PairStep; 25 * 24] {
    let xmm = build_pair32_xmm();
    let mut tab = [PairStep {
        p0: [0; 16],
        p1: [0; 16],
    }; 25 * 24];
    let mut s1 = 2usize;
    while s1 <= 24 {
        let mut s2 = 2usize;
        while s2 <= 24 {
            tab[(s1 - 2) * 24 + (s2 - 2)] = xmm[(s1 << 5) + s2];
            s2 += 1;
        }
        s1 += 1;
    }
    tab
}

#[cfg(target_arch = "x86_64")]
static PAIR32_XMM: [PairStep; 1057] = build_pair32_xmm();

#[cfg(target_arch = "x86_64")]
static PAIR32_YMM: [PairStep; 1057] = build_pair32_ymm();

#[cfg(target_arch = "x86_64")]
static PAIR24_XMM: [PairStep; 25 * 24] = build_pair24_xmm();

#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn second_cold_p32(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let v = unsafe { *tail.add(t) };
    let row = |j: usize| unsafe { _mm256_load_si256(tail.add(32 * j) as *const __m256i) };
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        unsafe {
            _mm256_store_si256(
                tail as *mut __m256i,
                _mm256_blendv_epi8(r0, on(r0, below0), m),
            );
        }
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            unsafe {
                _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
            }
        }
    }
    v
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn build_bitmaps_u8_p32(syms: &[u8], lit: &mut Vec<u64>, one: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    let m = syms.len();
    let sp = syms.as_ptr();
    let words = m / 64 + 3;
    lit.clear();
    lit.reserve(words);
    one.clear();
    one.reserve(words);
    let lit_base = lit.as_mut_ptr();
    let one_base = one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let mut wi = 0usize;
    let n64 = m >> 6;
    while wi < n64 {
        let p0 = unsafe { sp.add(wi * 64) };
        let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
        let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(x0, v1), v1)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(x1, v1), v1)) as u32;
        let runa64 = (a0 as u64) | ((a1 as u64) << 32);
        let run64 = (r0 as u64) | ((r1 as u64) << 32);
        unsafe {
            *lit_base.add(wi) = !run64;
            *one_base.add(wi) = !runa64;
        }
        wi += 1;
    }
    let (mut l64, mut o64) = (0u64, 0u64);
    let rem = m - wi * 64;
    let tail_p = unsafe { sp.add(wi * 64) };
    for t in 0..rem {
        let s = unsafe { *tail_p.add(t) };
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    unsafe {
        *lit_base.add(wi) = l64;
        *one_base.add(wi) = o64;
        wi += 1;
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        lit.set_len(wi + 2);
        one.set_len(wi + 2);
    }
}

/// Clean 128-bit XMM `PAIR32` Pass 2 (4 byte stores, zero-sub `(s1<<5)|s2` index, zero `vzeroupper`).
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn front_pair32_xmm_pass2(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m = syms.len();
    let end = m;
    let sp = syms.as_ptr();
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    let sign = _mm_set1_epi8(-128i8);

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }

    let steps = STEPS.as_ptr();
    let pair_base = PAIR32_XMM.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    let (lit_vec, one_vec, runs_vec) = f.raw_parts_mut_pub();
    runs_vec.clear();
    runs_vec.reserve(m + slack + 2);
    let out0 = runs_vec.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = lit_vec.as_ptr();
    let onep = one_vec.as_ptr();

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
                unsafe {
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                }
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
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, unsafe { *litp });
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
                w = unsafe { *litp.add(wi) };
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = unsafe {
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7)
            };
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(unsafe { *onep }, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(s2u[0] as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        loop {
            // Tight inner PAIR32 loop: runs while at least 2 more bits remain in `w` (`(w & (w-1)) != 0`)
            // Notice: `(w & (w - 1)) != 0` handles BOTH `w != 0` and `w2 != 0` in ONE check!
            loop {
                let w2 = w & w.wrapping_sub(1);
                if w2 == 0 {
                    break;
                }
                let t2 = w.trailing_zeros() as usize;
                let s1 = unsafe { *spw.add(tz) as usize };
                let s2 = unsafe { *spw.add(t2) as usize };
                if (s1 | s2) >= 33 {
                    break;
                }
                let t3 = w2.trailing_zeros() as usize;
                w = w2 & (w2 - 1);
                let p = unsafe { pair_base.add((s1 << 5) + s2) };
                let p0 = unsafe { _mm_load_si128((*p).p0.as_ptr() as *const __m128i) };
                let p1 = unsafe { _mm_load_si128((*p).p1.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(
                    _mm_shuffle_epi8(f0, p0),
                    _mm_shuffle_epi8(f1, _mm_xor_si128(p0, sign)),
                );
                f1 = _mm_or_si128(
                    _mm_shuffle_epi8(f0, p1),
                    _mm_shuffle_epi8(f1, _mm_xor_si128(p1, sign)),
                );
                f0 = nf0;
                let c12 = _mm_cvtsi128_si32(f0) as u32;
                let c2 = (c12 & 0xff) as usize;
                let c1 = ((c12 >> 8) & 0xff) as usize;
                let tot1 = _bzhi_u64(after, t2 as u32) >> tz;
                let tot2 = _bzhi_u64(after, t3 as u32) >> t2;
                if (tot1 | tot2) <= CAP {
                    unsafe {
                        let ob = out as *mut u8;
                        *ob = tot1 as u8;
                        *ob.add(1) = c1 as u8;
                        *ob.add(2) = tot2 as u8;
                        *ob.add(3) = c2 as u8;
                        out = out.add(2);
                    }
                    cnt[c1] += tot1 as u32;
                    cnt[c2] += tot2 as u32;
                } else {
                    emit!(c1 as u64, tot1, t2 - tz);
                    emit!(c2 as u64, tot2, t3 - t2);
                }
                tz = t3;
            }

            // Single-literal step (word boundary or s >= 33)
            let s = unsafe { *spw.add(tz) as usize };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let d = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                let v = unsafe { second_cold_p32(tail, s - 33, f1) };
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
                    Some(t) => {
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    unsafe {
        runs_vec.set_len(out.offset_from(out0) as usize);
    }
    f.finish_fused(cnt, n as usize);
    Some(n as usize)
}

/// 256-bit YMM `PAIR32` Pass 2: 6 vector instructions / 3 Port-5 ops for TWO literals
/// (`vperm2i128` + `vmovdqa ymm` + `vpxor ymm` + `2 vpshufb ymm` + `vpor ymm`)!
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn front_pair32_ymm_pass2(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m = syms.len();
    let end = m;
    let sp = syms.as_ptr();
    let s2u = &b.seq_to_unseq;
    let mut fv = unsafe { _mm256_loadu_si256(s2u.as_ptr() as *const __m256i) };
    let sign256 = _mm256_set1_epi8(-128i8);

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }

    let steps = STEPS.as_ptr();
    let pair_base = PAIR32_YMM.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    let (lit_vec, one_vec, runs_vec) = f.raw_parts_mut_pub();
    runs_vec.clear();
    runs_vec.reserve(m + slack + 2);
    let out0 = runs_vec.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = lit_vec.as_ptr();
    let onep = one_vec.as_ptr();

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
                unsafe {
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                }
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
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, unsafe { *litp });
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
                w = unsafe { *litp.add(wi) };
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = unsafe {
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7)
            };
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(unsafe { *onep }, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(s2u[0] as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        loop {
            loop {
                let w2 = w & w.wrapping_sub(1);
                if w2 == 0 {
                    break;
                }
                let t2 = w.trailing_zeros() as usize;
                let s1 = unsafe { *spw.add(tz) as usize };
                let s2 = unsafe { *spw.add(t2) as usize };
                if (s1 | s2) >= 33 {
                    break;
                }
                let t3 = w2.trailing_zeros() as usize;
                w = w2 & (w2 - 1);
                let p = unsafe { _mm256_load_si256(pair_base.add((s1 << 5) + s2) as *const __m256i) };
                let f_swap = _mm256_permute2x128_si256::<0x01>(fv, fv);
                let same = _mm256_shuffle_epi8(fv, p);
                let cross = _mm256_shuffle_epi8(f_swap, _mm256_xor_si256(p, sign256));
                fv = _mm256_or_si256(same, cross);

                let c12 = _mm_cvtsi128_si32(_mm256_castsi256_si128(fv)) as u32;
                let c2 = (c12 & 0xff) as usize;
                let c1 = ((c12 >> 8) & 0xff) as usize;
                let tot1 = _bzhi_u64(after, t2 as u32) >> tz;
                let tot2 = _bzhi_u64(after, t3 as u32) >> t2;
                if (tot1 | tot2) <= CAP {
                    unsafe {
                        let ob = out as *mut u8;
                        *ob = tot1 as u8;
                        *ob.add(1) = c1 as u8;
                        *ob.add(2) = tot2 as u8;
                        *ob.add(3) = c2 as u8;
                        out = out.add(2);
                    }
                    cnt[c1] += tot1 as u32;
                    cnt[c2] += tot2 as u32;
                } else {
                    emit!(c1 as u64, tot1, t2 - tz);
                    emit!(c2 as u64, tot2, t3 - t2);
                }
                tz = t3;
            }

            // Single-literal step (word boundary or s >= 33)
            let mut f0 = _mm256_castsi256_si128(fv);
            let mut f1 = _mm256_extracti128_si256::<1>(fv);
            let s = unsafe { *spw.add(tz) as usize };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let d = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                let v = unsafe { second_cold_p32(tail, s - 33, f1) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            fv = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1);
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
                    Some(t) => {
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    unsafe {
        runs_vec.set_len(out.offset_from(out0) as usize);
    }
    f.finish_fused(cnt, n as usize);
    Some(n as usize)
}

/// Compact `PAIR24` XMM Pass 2 (`18.75 KiB` table fits comfortably in 32 KiB L1d alongside `cnt` + `syms`).
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn front_pair24_xmm_pass2(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m = syms.len();
    let end = m;
    let sp = syms.as_ptr();
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    let sign = _mm_set1_epi8(-128i8);

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }

    let steps = STEPS.as_ptr();
    let pair_base = PAIR24_XMM.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    let (lit_vec, one_vec, runs_vec) = f.raw_parts_mut_pub();
    runs_vec.clear();
    runs_vec.reserve(m + slack + 2);
    let out0 = runs_vec.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = lit_vec.as_ptr();
    let onep = one_vec.as_ptr();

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
                unsafe {
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                }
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
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = end / 64;
    let (mut wi, mut w) = (0usize, unsafe { *litp });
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
                w = unsafe { *litp.add(wi) };
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = unsafe {
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7)
            };
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(unsafe { *onep }, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(s2u[0] as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        loop {
            loop {
                let w2 = w & w.wrapping_sub(1);
                if w2 == 0 {
                    break;
                }
                let t2 = w.trailing_zeros() as usize;
                let s1 = unsafe { *spw.add(tz) as usize };
                let s2 = unsafe { *spw.add(t2) as usize };
                if s1.max(s2) >= 25 {
                    break;
                }
                let t3 = w2.trailing_zeros() as usize;
                w = w2 & (w2 - 1);
                let p = unsafe { pair_base.add((s1 - 2) * 24 + (s2 - 2)) };
                let p0 = unsafe { _mm_load_si128((*p).p0.as_ptr() as *const __m128i) };
                let p1 = unsafe { _mm_load_si128((*p).p1.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(
                    _mm_shuffle_epi8(f0, p0),
                    _mm_shuffle_epi8(f1, _mm_xor_si128(p0, sign)),
                );
                f1 = _mm_or_si128(
                    _mm_shuffle_epi8(f0, p1),
                    _mm_shuffle_epi8(f1, _mm_xor_si128(p1, sign)),
                );
                f0 = nf0;
                let c12 = _mm_cvtsi128_si32(f0) as u32;
                let c2 = (c12 & 0xff) as usize;
                let c1 = ((c12 >> 8) & 0xff) as usize;
                let tot1 = _bzhi_u64(after, t2 as u32) >> tz;
                let tot2 = _bzhi_u64(after, t3 as u32) >> t2;
                if (tot1 | tot2) <= CAP {
                    unsafe {
                        let ob = out as *mut u8;
                        *ob = tot1 as u8;
                        *ob.add(1) = c1 as u8;
                        *ob.add(2) = tot2 as u8;
                        *ob.add(3) = c2 as u8;
                        out = out.add(2);
                    }
                    cnt[c1] += tot1 as u32;
                    cnt[c2] += tot2 as u32;
                } else {
                    emit!(c1 as u64, tot1, t2 - tz);
                    emit!(c2 as u64, tot2, t3 - t2);
                }
                tz = t3;
            }

            let s = unsafe { *spw.add(tz) as usize };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let d = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                let v = unsafe { second_cold_p32(tail, s - 33, f1) };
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
                    Some(t) => {
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    unsafe {
        runs_vec.set_len(out.offset_from(out0) as usize);
    }
    f.finish_fused(cnt, n as usize);
    Some(n as usize)
}

pub(crate) fn front_compact_pair(
    b: &CompactSymbols,
    f: &mut Runs,
    k: Kernels,
    arm: FrontArm,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        let m = b.syms.bytes.len();
        if b.syms.pos256.is_empty() && b.max_len < (1 << 31) && m < (1 << 24) {
            let (lit_vec, one_vec, _) = f.raw_parts_mut_pub();
            unsafe {
                build_bitmaps_u8_p32(&b.syms.bytes, lit_vec, one_vec);
            }
            let res = match arm {
                FrontArm::P32Xmm => unsafe { front_pair32_xmm_pass2(b, &b.syms.bytes, f) },
                FrontArm::P32Ymm => unsafe { front_pair32_ymm_pass2(b, &b.syms.bytes, f) },
                FrontArm::P24Xmm => unsafe { front_pair24_xmm_pass2(b, &b.syms.bytes, f) },
            };
            if let Some(n) = res {
                return Ok(n);
            }
        }
    }
    crate::runs::front_compact(b, f, k)
}

#[inline(always)]
fn parse_stream_header(br: &mut Bits) -> Result<u32, ErrorKind> {
    let b0 = br.bits(8) as u8;
    let b1 = br.bits(8) as u8;
    let b2 = br.bits(8) as u8;
    let b3 = br.bits(8) as u8;
    if br.overran() || b0 != b'B' || b1 != b'Z' || b2 != b'h' || !(b'1'..=b'9').contains(&b3) {
        return Err(ErrorKind::NotBz2);
    }
    Ok((b3 - b'0') as u32)
}

#[inline(always)]
fn align_byte(br: &mut Bits) {
    let rem = (8 - (br.bit_pos() & 7)) & 7;
    if rem != 0 {
        br.skip(rem as u32);
    }
}

#[inline(always)]
fn at_eof(br: &Bits, data_len: usize) -> bool {
    (br.bit_pos() >> 3) as usize >= data_len
}

pub fn bench_stage_pair(data: &[u8], arm: FrontArm) -> Result<(usize, usize, u64), crate::Error> {
    if data.is_empty() {
        return Err(crate::Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    let mut br = Bits::at(data, 0);
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut runs = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut bno = 0u64;

    loop {
        let level = parse_stream_header(&mut br).map_err(|kind| crate::Error {
            kind,
            block: None,
            bit: Some(br.bit_pos()),
        })?;
        loop {
            let bit = br.bit_pos();
            match block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc) {
                Ok((block::CompactItem::Block(b), _)) => {
                    let _n = front_compact_pair(&b, &mut runs, k, arm).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        }
                    })?;
                    let recs = runs.records();
                    total_recs += recs.len();
                    hash ^= (recs.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    if let Some(&first) = recs.first() {
                        hash = hash.rotate_left(7) ^ (first as u64);
                    }
                    if let Some(&last) = recs.last() {
                        hash = hash.rotate_left(13) ^ (last as u64);
                    }
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                    bno += 1;
                }
                Ok((block::CompactItem::End(_), ret_syms)) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, hash));
                    }
                    break;
                }
                Err((kind, _)) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                    return Err(crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    });
                }
            }
        }
    }
}

pub fn decode_seq_pair(data: &[u8], arm: FrontArm) -> Result<Vec<u8>, crate::Error> {
    use crate::bwt::InverseBwt;
    let mut sc = crate::stream::Scanner::new(crate::stream::SliceSource(data));
    let mut out = Vec::new();
    let mut s = crate::Scratch::<crate::open::SeqRouted>::default();
    let mut syms = SymBuf::default();
    let k = Kernels::detect();
    loop {
        match sc.next_compact(syms)? {
            crate::stream::CompactEvent::Block {
                index,
                bit,
                symbols: b,
                ..
            } => {
                s.inverse.route_block_compact(&b);
                if crate::runs::takes_runs_compact(&b) {
                    let n = front_compact_pair(&b, &mut s.runs, k, arm).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        }
                    })?;
                    if b.orig_ptr as usize >= n {
                        return Err(crate::Error {
                            kind: ErrorKind::BadOrigPtr,
                            block: Some(index),
                            bit: Some(bit),
                        });
                    }
                    let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
                    debug_assert!(done);
                    crate::finish(&s.ll, b.crc, k, &mut out).map_err(|kind| crate::Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    })?;
                } else {
                    crate::decode_block_compact(&b, k, &mut s, &mut out).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        }
                    })?;
                }
                syms = b.syms;
            }
            crate::stream::CompactEvent::Done => return Ok(out),
        }
    }
}

pub fn verify_pair_parity(data: &[u8], arm: FrontArm) -> Result<(usize, usize, usize), String> {
    let mut br = Bits::at(data, 0);
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut runs_s = Runs::default();
    let mut runs_p = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut total_rows = 0usize;

    loop {
        let level = parse_stream_header(&mut br).map_err(|e| format!("hdr: {e:?}"))?;
        loop {
            let (item, ret_syms) =
                block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc)
                    .map_err(|(e, _)| format!("blk {blocks}: {e:?}"))?;
            match item {
                block::CompactItem::End(_) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, total_rows));
                    }
                    break;
                }
                block::CompactItem::Block(b) => {
                    let ns = crate::runs::front_compact(&b, &mut runs_s, k)
                        .map_err(|e| format!("S0 blk {blocks}: {e:?}"))?;
                    let np = front_compact_pair(&b, &mut runs_p, k, arm)
                        .map_err(|e| format!("PAIR blk {blocks}: {e:?}"))?;
                    if ns != np {
                        return Err(format!("blk {blocks}: row mismatch S0={ns} PAIR={np}"));
                    }
                    if runs_s.records() != runs_p.records() {
                        return Err(format!(
                            "blk {blocks}: records mismatch S0={} PAIR={}",
                            runs_s.records().len(),
                            runs_p.records().len()
                        ));
                    }
                    if runs_s.counts_pub() != runs_p.counts_pub() {
                        return Err(format!("blk {blocks}: counts mismatch"));
                    }
                    total_recs += runs_p.records().len();
                    total_rows += np;
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                }
            }
        }
    }
}
