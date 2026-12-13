//! Attempt 2 frozen rescue kernels (see PROTOCOL.md §4):
//! - `R1_u8_2p_steps32`: 2-pass compact `u8+pos256` (`classify64_u8`) + branchless `STEPS32`.
//! - `R2_2ch_steps32_1t`: unconfounded 2-pass branchless `STEPS32` single-thread interleaved
//!   2-chain equivariant MTF + exact `π_A` rename (settles `dead-ends.tsv:105`).
//! - `R3_2ch_steps32_2t_pool`: persistent reusable 2-thread worker running 2-pass branchless
//!   `STEPS32` equivariant MTF + exact `π_A` rename (zero per-block OS thread spawns).
//!
//! Safety invariants (B5):
//! - Every `#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]` kernel is dispatched only
//!   after `has_fast_isa()`.
//! - `STEPS32` loads are 64-byte aligned and bounds-guaranteed by `1 <= s <= 32` (`s >= 2` from
//!   `lit` bitmap and `s < 33` branch).
//! - `out` writes stay strictly within `m + slack + 2` reserved capacity; any malformed or
//!   overflow condition returns `None` and falls back to `front_scalar_into`.

use crate::kernels::{front_scalar_into, has_fast_isa, FrontOut, SymU8, CAP};
use crate::tables::STEPS32;
use mibz2::block::Symbols;
use mibz2::ErrorKind;
use std::sync::{Arc, Condvar, Mutex};

#[cfg(target_arch = "x86_64")]
mod x86_rescue {
    use super::*;
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }

    #[inline(always)]
    unsafe fn second(tail: *mut u8, t: usize, f1: __m128i, idx: __m256i) -> u8 {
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

    #[inline(always)]
    unsafe fn extract_perm(f0: __m128i, f1: __m128i, tail: *const u8) -> [u8; 256] {
        let mut pi = [0u8; 256];
        _mm_storeu_si128(pi.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(pi.as_mut_ptr().add(16) as *mut __m128i, f1);
        std::ptr::copy_nonoverlapping(tail, pi.as_mut_ptr().add(32), 224);
        pi
    }

    #[inline(always)]
    unsafe fn classify64_u8(p0: *const u8, v0: __m256i, v1: __m256i) -> (u64, u64) {
        let a = _mm256_loadu_si256(p0 as *const __m256i);
        let b = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let ra0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, v0)) as u32 as u64;
        let ra1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(b, v0)) as u32 as u64;
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, a), v0)) as u32
            as u64;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, b), v0)) as u32
            as u64;
        (!(r0 | (r1 << 32)), !(ra0 | (ra1 << 32)))
    }

    #[inline(always)]
    unsafe fn classify64_u16_eob(
        p0: *const u16,
        v0: __m256i,
        ve: __m256i,
    ) -> (u64, u64, Option<usize>) {
        macro_rules! bits {
            ($x:expr, $y:expr) => {
                _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                    as u32
            };
        }
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let y0 = _mm256_loadu_si256(p0.add(16) as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let y1 = _mm256_loadu_si256(p0.add(48) as *const __m256i);

        let r0 = bits!(
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x0), v0),
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y0), v0)
        );
        let r1 = bits!(
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x1), v0),
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y1), v0)
        );
        let a0 = bits!(_mm256_cmpeq_epi16(x0, v0), _mm256_cmpeq_epi16(y0, v0));
        let a1 = bits!(_mm256_cmpeq_epi16(x1, v0), _mm256_cmpeq_epi16(y1, v0));

        let ex0 = _mm256_cmpeq_epi16(x0, ve);
        let ey0 = _mm256_cmpeq_epi16(y0, ve);
        let ex1 = _mm256_cmpeq_epi16(x1, ve);
        let ey1 = _mm256_cmpeq_epi16(y1, ve);
        let eob_any = _mm256_or_si256(_mm256_or_si256(ex0, ey0), _mm256_or_si256(ex1, ey1));

        let run64 = (r0 as u64) | ((r1 as u64) << 32);
        let runa64 = (a0 as u64) | ((a1 as u64) << 32);
        let mut l64 = !run64;
        let mut o64 = !runa64;

        if _mm256_testz_si256(eob_any, eob_any) == 0 {
            let e0 = bits!(ex0, ey0) as u64;
            let e1 = bits!(ex1, ey1) as u64;
            let eob64 = (e0 | (e1 << 32)) & !run64;
            if eob64 != 0 {
                let t = eob64.trailing_zeros();
                let keep = if t == 63 { u64::MAX } else { (2u64 << t) - 1 };
                l64 &= keep >> 1;
                o64 &= keep;
                return (l64, o64, Some(t as usize));
            }
        }
        (l64, o64, None)
    }

    /// `R1_u8_2p_steps32`: 2-pass `u8+pos256` (`classify64_u8`) + branchless `STEPS32`.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_r1_u8_2p_steps32(u: &SymU8, f: &mut FrontOut) -> Option<usize> {
        let end = u.len;
        let sp = u.bytes.as_ptr();
        if u.max_len >= 1 << 31 || end >= 1 << 24 {
            return None;
        }
        let words = end / 64 + 3;
        f.lit.clear();
        f.lit.reserve(words);
        f.one.clear();
        f.one.reserve(words);
        let lit_base = f.lit.as_mut_ptr();
        let one_base = f.one.as_mut_ptr();

        let v0 = _mm256_setzero_si256();
        let v1 = _mm256_set1_epi8(1);
        let n64 = end >> 6;
        for wi in 0..n64 {
            let (l64, o64) = classify64_u8(sp.add(wi * 64), v0, v1);
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
        }
        let rem = end & 63;
        if rem > 0 {
            let (l64, o64) = classify64_u8(sp.add(n64 * 64), v0, v1);
            let mask = (1u64 << rem) - 1;
            *lit_base.add(n64) = l64 & mask;
            // Set EOB sentinel bit at `rem` in `one` so `count!(q, end)` gets the leading `1 << d`.
            *one_base.add(n64) = (o64 & mask) | (1u64 << rem);
            *lit_base.add(n64 + 1) = 0;
            *one_base.add(n64 + 1) = 0;
            *lit_base.add(n64 + 2) = 0;
            *one_base.add(n64 + 2) = 0;
            f.lit.set_len(n64 + 3);
            f.one.set_len(n64 + 3);
        } else {
            // EOB is at bit 0 of word `n64`.
            *lit_base.add(n64) = 0;
            *one_base.add(n64) = 1u64;
            *lit_base.add(n64 + 1) = 0;
            *one_base.add(n64 + 1) = 0;
            *lit_base.add(n64 + 2) = 0;
            *one_base.add(n64 + 2) = 0;
            f.lit.set_len(n64 + 3);
            f.one.set_len(n64 + 3);
        }

        let s2u = &u.seq_to_unseq;
        let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS32.as_ptr();
        let has_patches = !u.pos256.is_empty();
        let mut patch_idx = 0usize;
        let mut slack = u.max_len / CAP as usize + 1;
        f.runs.clear();
        f.runs.reserve(end + slack + 2);
        let out0 = f.runs.as_mut_ptr();
        let mut out = out0;
        let mut cnt = [0u32; 256];
        let mut big = 0u64;
        let litp = f.lit.as_ptr();
        let onep = f.one.as_ptr();

        macro_rules! long {
            ($c:expr, $total:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                big += total;
                if more > slack || big > u.max_len as u64 {
                    return None;
                }
                slack -= more;
                cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                    left -= len;
                }
            }};
        }
        macro_rules! emit {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total > CAP as u64 {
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
                let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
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
                let s = *spw.add(tz) as usize;
                if s < 33 {
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                } else {
                    let mut s_real = s;
                    if has_patches && s == 255 {
                        let abs_pos = wi * 64 + tz;
                        while patch_idx < u.pos256.len()
                            && (u.pos256[patch_idx] as usize) < abs_pos
                        {
                            patch_idx += 1;
                        }
                        if patch_idx < u.pos256.len() && (u.pos256[patch_idx] as usize) == abs_pos
                        {
                            s_real = 256;
                            patch_idx += 1;
                        }
                    }
                    let v = second(tail, (s_real - 1).min(255) - 32, f1, idx);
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
        if n > u.max_len as u64 {
            return None;
        }
        f.runs.set_len(out.offset_from(out0) as usize);
        f.counts = cnt;
        Some(n as usize)
    }

    /// Single-half 2-pass branchless `STEPS32` worker for `R3_2ch_steps32_2t_pool`
    /// (zero EOB search needed inside the half since `[0..end)` is already bounded).
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn run_half_2p_steps32(
        syms: &[u16],
        init_s2u: &[u8; 256],
        is_first_half: bool,
        max_len: usize,
        lit: &mut Vec<u64>,
        one: &mut Vec<u64>,
        runs: &mut Vec<u16>,
        counts: &mut [u32; 256],
    ) -> Option<(usize, [u8; 256])> {
        let end = syms.len();
        let sp = syms.as_ptr();
        let words = end / 64 + 3;
        lit.clear();
        lit.reserve(words);
        one.clear();
        one.reserve(words);
        let lit_base = lit.as_mut_ptr();
        let one_base = one.as_mut_ptr();

        let v0 = _mm256_setzero_si256();
        let n64 = end >> 6;
        macro_rules! bits {
            ($x:expr, $y:expr) => {
                _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                    as u32
            };
        }
        for wi in 0..n64 {
            let p0 = sp.add(wi * 64);
            let x0 = _mm256_loadu_si256(p0 as *const __m256i);
            let y0 = _mm256_loadu_si256(p0.add(16) as *const __m256i);
            let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
            let y1 = _mm256_loadu_si256(p0.add(48) as *const __m256i);
            let r0 = bits!(
                _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x0), v0),
                _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y0), v0)
            );
            let r1 = bits!(
                _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x1), v0),
                _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y1), v0)
            );
            let a0 = bits!(_mm256_cmpeq_epi16(x0, v0), _mm256_cmpeq_epi16(y0, v0));
            let a1 = bits!(_mm256_cmpeq_epi16(x1, v0), _mm256_cmpeq_epi16(y1, v0));
            *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
            *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        }
        let rem = end & 63;
        if rem > 0 {
            let tail_p = sp.add(n64 * 64);
            let (mut l64, mut o64) = (0u64, 0u64);
            for t in 0..rem {
                let s = *tail_p.add(t);
                o64 |= ((s != 0) as u64) << t;
                if s > 1 {
                    l64 |= 1u64 << t;
                }
            }
            *lit_base.add(n64) = l64;
            *one_base.add(n64) = o64 | (1u64 << rem);
        } else {
            *lit_base.add(n64) = 0;
            *one_base.add(n64) = 1u64;
        }
        *lit_base.add(n64 + 1) = 0;
        *one_base.add(n64 + 1) = 0;
        *lit_base.add(n64 + 2) = 0;
        *one_base.add(n64 + 2) = 0;
        lit.set_len(n64 + 3);
        one.set_len(n64 + 3);

        let mut f0 = _mm_loadu_si128(init_s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(init_s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(init_s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS32.as_ptr();
        let mut slack = max_len / CAP as usize + 2;
        runs.clear();
        runs.reserve(end + slack + 2);
        let out0 = runs.as_mut_ptr();
        let mut out = out0;
        let mut cnt = [0u32; 256];
        let mut big = 0u64;
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        macro_rules! long {
            ($c:expr, $total:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                big += total;
                if more > slack || big > max_len as u64 {
                    return None;
                }
                slack -= more;
                cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                    left -= len;
                }
            }};
        }
        macro_rules! emit {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total > CAP as u64 {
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
                let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        let first = seek!();
        let q = first.map_or(end, |t| wi * 64 + t);
        if q > 21 {
            return None;
        }
        if is_first_half {
            let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
            if open_len > 0 {
                long!(*init_s2u.as_ptr() as u64, open_len);
            }
        }
        if let Some(mut tz) = first {
            let mut after = *onep.add(wi) >> 1;
            let mut spw = sp.add(wi * 64);
            loop {
                let s = *spw.add(tz) as usize;
                if s < 33 {
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                } else {
                    let v = second(tail, (s - 1).min(255) - 32, f1, idx);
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
        if n > max_len as u64 {
            return None;
        }
        runs.set_len(out.offset_from(out0) as usize);
        *counts = cnt;
        let pi = extract_perm(f0, f1, tail);
        Some((n as usize, pi))
    }

    /// `R2_2ch_steps32_1t`: Unconfounded 2-pass **branchless `STEPS32`** single-thread
    /// interleaved 2-chain equivariant MTF + exact `π_A` rename.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_r2_2ch_steps32_1t(
        b: &Symbols,
        f: &mut FrontOut,
        rename_ns_acc: Option<&mut u64>,
    ) -> Option<usize> {
        let syms = &b.syms;
        let m = syms.len();
        let sp = syms.as_ptr();
        if b.max_len >= 1 << 31 || m >= 1 << 24 {
            return None;
        }
        let words = m / 64 + 3;
        f.lit.clear();
        f.lit.reserve(words);
        f.one.clear();
        f.one.reserve(words);
        let lit_base = f.lit.as_mut_ptr();
        let one_base = f.one.as_mut_ptr();
        let v0 = _mm256_setzero_si256();
        let ve = _mm256_set1_epi16(b.eob as i16);
        let mut end = m;
        let mut found_eob = false;
        let mut wi = 0usize;
        let n64 = m >> 6;
        while wi < n64 {
            let (l64, o64, eob_t) = classify64_u16_eob(sp.add(wi * 64), v0, ve);
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
            wi += 1;
            if let Some(t) = eob_t {
                end = (wi - 1) * 64 + t;
                found_eob = true;
                break;
            }
        }
        if !found_eob && (wi * 64) < m {
            let (mut l64, mut o64) = (0u64, 0u64);
            let rem = m - wi * 64;
            let tail_p = sp.add(wi * 64);
            for t in 0..rem {
                let s = *tail_p.add(t);
                o64 |= ((s != 0) as u64) << t;
                if s > 1 {
                    if s == b.eob {
                        end = wi * 64 + t;
                        found_eob = true;
                        break;
                    }
                    l64 |= 1u64 << t;
                }
            }
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
            wi += 1;
        }
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        f.lit.set_len(wi + 2);
        f.one.set_len(wi + 2);
        if !found_eob {
            return None;
        }

        // Fall back to single-chain C1 on short blocks (< 2048 syms)
        if end < 2048 {
            return crate::kernels::run_c1_ctrl(b, f).ok();
        }

        // Pick a literal split point `mid = mid_wi * 64 + mid_tz` near `end / 2`.
        let last = end / 64;
        let litp = f.lit.as_ptr();
        let onep = f.one.as_ptr();
        let mut mid_wi = last / 2;
        while mid_wi < last && *litp.add(mid_wi) == 0 {
            mid_wi += 1;
        }
        if mid_wi == 0 || mid_wi >= last || *litp.add(mid_wi) == 0 {
            return crate::kernels::run_c1_ctrl(b, f).ok();
        }
        let mid_w = *litp.add(mid_wi);
        let mid_tz = mid_w.trailing_zeros() as usize;
        let mid = mid_wi * 64 + mid_tz;
        // Split word `mid_wi` cleanly: Chain A stops at `mid` (all lit bits < mid_tz),
        // Chain B starts at `mid` (all lit bits >= mid_tz).
        let mid_a_mask = if mid_tz == 0 {
            0u64
        } else {
            (1u64 << mid_tz) - 1
        };
        let mid_a_word = mid_w & mid_a_mask;
        let mid_b_word = mid_w & !mid_a_mask;

        let s2u = &b.seq_to_unseq;
        let id_s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut f0a = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1a = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut f0b = _mm_loadu_si128(id_s2u.as_ptr() as *const __m128i);
        let mut f1b = _mm_loadu_si128(id_s2u.as_ptr().add(16) as *const __m128i);
        let mut rows_a = MaybeUninit::<AlignedRows>::uninit();
        let mut rows_b = MaybeUninit::<AlignedRows>::uninit();
        let tail_a = rows_a.as_mut_ptr() as *mut u8;
        let tail_b = rows_b.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail_a, 224);
        std::ptr::copy_nonoverlapping(id_s2u.as_ptr().add(32), tail_b, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS32.as_ptr();

        let slack_init = b.max_len / CAP as usize + 2;
        f.runs.clear();
        f.runs.reserve(end + slack_init + 4);
        f.aux_runs.clear();
        f.aux_runs.reserve((end - mid) + slack_init + 2);
        let out_a0 = f.runs.as_mut_ptr();
        let mut out_a = out_a0;
        let out_b0 = f.aux_runs.as_mut_ptr();
        let mut out_b = out_b0;
        let mut cnt_a = [0u32; 256];
        let mut cnt_b = [0u32; 256];
        let mut slack_a = slack_init;
        let mut slack_b = slack_init;
        let mut big_a = 0u64;
        let mut big_b = 0u64;

        macro_rules! emit_ch {
            ($out:ident, $cnt:ident, $slack:ident, $big:ident, $c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total > CAP as u64 {
                    if $span > 22 {
                        return None;
                    }
                    let recs = total.div_ceil(CAP as u64);
                    let more = recs.saturating_sub(1) as usize;
                    $big += total;
                    if more > $slack || $big > b.max_len as u64 {
                        return None;
                    }
                    $slack -= more;
                    $cnt[c as usize] += total as u32;
                    let mut left = total;
                    while left > 0 {
                        let len = left.min(CAP as u64);
                        *$out = ((c << 8) | len) as u16;
                        $out = $out.add(1);
                        left -= len;
                    }
                } else {
                    *($out as *mut u8) = total as u8;
                    *($out as *mut u8).add(1) = c as u8;
                    $out = $out.add(1);
                    $cnt[c as usize] += total as u32;
                }
            }};
        }
        macro_rules! count {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        // Chain A cursor: words 0..=mid_wi (with word mid_wi masked to mid_a_word), sentinel `mid`.
        let mut wia = 0usize;
        let mut wa = if mid_wi == 0 { mid_a_word } else { *litp };
        macro_rules! seek_a {
            () => {{
                loop {
                    if wa != 0 {
                        let t = wa.trailing_zeros() as usize;
                        wa &= wa - 1;
                        break Some(t);
                    }
                    if wia == mid_wi {
                        break None;
                    }
                    wia += 1;
                    wa = if wia == mid_wi {
                        mid_a_word
                    } else {
                        *litp.add(wia)
                    };
                }
            }};
        }
        // Chain B cursor: words mid_wi..=last (starting with mid_b_word), sentinel `end`.
        let mut wib = mid_wi;
        let mut wb = mid_b_word;
        macro_rules! seek_b {
            () => {{
                loop {
                    if wb != 0 {
                        let t = wb.trailing_zeros() as usize;
                        wb &= wb - 1;
                        break Some(t);
                    }
                    if wib == last {
                        break None;
                    }
                    wib += 1;
                    wb = *litp.add(wib);
                }
            }};
        }

        // Opening run before Chain A's first literal.
        let first_a = seek_a!();
        let qa0 = first_a.map_or(mid, |t| wia * 64 + t);
        if qa0 > 21 {
            return None;
        }
        let open_len = _bzhi_u64(*onep, qa0 as u32 + 1) - 1;
        if open_len > 0 {
            emit_ch!(out_a, cnt_a, slack_a, big_a, *s2u.as_ptr() as u64, open_len, qa0 + 1);
        }

        let first_b = seek_b!();
        let mut opt_a = first_a.map(|tz| (tz, *onep.add(wia) >> 1, sp.add(wia * 64)));
        let mut opt_b = first_b.map(|tz| (tz, *onep.add(wib) >> 1, sp.add(wib * 64)));

        // Interleaved 2-chain branchless STEPS32 loop!
        while let (Some((mut tza, mut after_a, mut spwa)), Some((mut tzb, mut after_b, mut spwb))) =
            (opt_a, opt_b)
        {
            loop {
                let sa = *spwa.add(tza) as usize;
                let sb = *spwb.add(tzb) as usize;
                if sa < 33 && sb < 33 {
                    let ta = steps.add(sa - 1);
                    let tb = steps.add(sb - 1);
                    let aa = _mm_load_si128((*ta).a.as_ptr() as *const __m128i);
                    let ba = _mm_load_si128((*ta).b.as_ptr() as *const __m128i);
                    let ca_m = _mm_load_si128((*ta).c.as_ptr() as *const __m128i);
                    let da = _mm_load_si128((*ta).d.as_ptr() as *const __m128i);
                    let ab = _mm_load_si128((*tb).a.as_ptr() as *const __m128i);
                    let bb = _mm_load_si128((*tb).b.as_ptr() as *const __m128i);
                    let cb_m = _mm_load_si128((*tb).c.as_ptr() as *const __m128i);
                    let db = _mm_load_si128((*tb).d.as_ptr() as *const __m128i);

                    let nf0a = _mm_or_si128(_mm_shuffle_epi8(f0a, aa), _mm_shuffle_epi8(f1a, ba));
                    let nf0b = _mm_or_si128(_mm_shuffle_epi8(f0b, ab), _mm_shuffle_epi8(f1b, bb));
                    f1a = _mm_or_si128(_mm_shuffle_epi8(f1a, ca_m), _mm_shuffle_epi8(f0a, da));
                    f1b = _mm_or_si128(_mm_shuffle_epi8(f1b, cb_m), _mm_shuffle_epi8(f0b, db));
                    f0a = nf0a;
                    f0b = nf0b;
                } else {
                    if sa < 33 {
                        let t = steps.add(sa - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0a, a), _mm_shuffle_epi8(f1a, b));
                        f1a = _mm_or_si128(_mm_shuffle_epi8(f1a, c), _mm_shuffle_epi8(f0a, d));
                        f0a = nf0;
                    } else {
                        let v = second(tail_a, (sa - 1).min(255) - 32, f1a, idx);
                        f1a = _mm_alignr_epi8::<15>(f1a, f0a);
                        f0a = _mm_or_si128(_mm_slli_si128::<1>(f0a), _mm_cvtsi32_si128(v as i32));
                    }
                    if sb < 33 {
                        let t = steps.add(sb - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0b, a), _mm_shuffle_epi8(f1b, b));
                        f1b = _mm_or_si128(_mm_shuffle_epi8(f1b, c), _mm_shuffle_epi8(f0b, d));
                        f0b = nf0;
                    } else {
                        let v = second(tail_b, (sb - 1).min(255) - 32, f1b, idx);
                        f1b = _mm_alignr_epi8::<15>(f1b, f0b);
                        f0b = _mm_or_si128(_mm_slli_si128::<1>(f0b), _mm_cvtsi32_si128(v as i32));
                    }
                }

                let ca = _mm_cvtsi128_si32(f0a) as u8 as u64;
                let cb = _mm_cvtsi128_si32(f0b) as u8 as u64;

                let mut a_alive = true;
                if wa != 0 {
                    let t2 = wa.trailing_zeros() as usize;
                    wa &= wa - 1;
                    emit_ch!(
                        out_a,
                        cnt_a,
                        slack_a,
                        big_a,
                        ca,
                        _bzhi_u64(after_a, t2 as u32) >> tza,
                        t2 - tza
                    );
                    tza = t2;
                } else {
                    let q = wia * 64 + tza;
                    let next = seek_a!();
                    let q2 = next.map_or(mid, |t| wia * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_ch!(out_a, cnt_a, slack_a, big_a, ca, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => {
                            tza = t;
                            after_a = *onep.add(wia) >> 1;
                            spwa = sp.add(wia * 64);
                        }
                        None => {
                            opt_a = None;
                            a_alive = false;
                        }
                    }
                }

                let mut b_alive = true;
                if wb != 0 {
                    let t2 = wb.trailing_zeros() as usize;
                    wb &= wb - 1;
                    emit_ch!(
                        out_b,
                        cnt_b,
                        slack_b,
                        big_b,
                        cb,
                        _bzhi_u64(after_b, t2 as u32) >> tzb,
                        t2 - tzb
                    );
                    tzb = t2;
                } else {
                    let q = wib * 64 + tzb;
                    let next = seek_b!();
                    let q2 = next.map_or(end, |t| wib * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_ch!(out_b, cnt_b, slack_b, big_b, cb, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => {
                            tzb = t;
                            after_b = *onep.add(wib) >> 1;
                            spwb = sp.add(wib * 64);
                        }
                        None => {
                            opt_b = None;
                            b_alive = false;
                        }
                    }
                }

                if !a_alive || !b_alive {
                    if a_alive {
                        opt_a = Some((tza, after_a, spwa));
                    }
                    if b_alive {
                        opt_b = Some((tzb, after_b, spwb));
                    }
                    break;
                }
            }
        }

        // Drain whichever chain has remaining literals.
        if let Some((mut tza, mut after_a, mut spwa)) = opt_a {
            loop {
                let sa = *spwa.add(tza) as usize;
                if sa < 33 {
                    let t = steps.add(sa - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0a, a), _mm_shuffle_epi8(f1a, b));
                    f1a = _mm_or_si128(_mm_shuffle_epi8(f1a, c), _mm_shuffle_epi8(f0a, d));
                    f0a = nf0;
                } else {
                    let v = second(tail_a, (sa - 1).min(255) - 32, f1a, idx);
                    f1a = _mm_alignr_epi8::<15>(f1a, f0a);
                    f0a = _mm_or_si128(_mm_slli_si128::<1>(f0a), _mm_cvtsi32_si128(v as i32));
                }
                let ca = _mm_cvtsi128_si32(f0a) as u8 as u64;
                if wa != 0 {
                    let t2 = wa.trailing_zeros() as usize;
                    wa &= wa - 1;
                    emit_ch!(
                        out_a,
                        cnt_a,
                        slack_a,
                        big_a,
                        ca,
                        _bzhi_u64(after_a, t2 as u32) >> tza,
                        t2 - tza
                    );
                    tza = t2;
                } else {
                    let q = wia * 64 + tza;
                    let next = seek_a!();
                    let q2 = next.map_or(mid, |t| wia * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_ch!(out_a, cnt_a, slack_a, big_a, ca, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => (tza, after_a, spwa) = (t, *onep.add(wia) >> 1, sp.add(wia * 64)),
                        None => break,
                    }
                }
            }
        }
        if let Some((mut tzb, mut after_b, mut spwb)) = opt_b {
            loop {
                let sb = *spwb.add(tzb) as usize;
                if sb < 33 {
                    let t = steps.add(sb - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0b, a), _mm_shuffle_epi8(f1b, b));
                    f1b = _mm_or_si128(_mm_shuffle_epi8(f1b, c), _mm_shuffle_epi8(f0b, d));
                    f0b = nf0;
                } else {
                    let v = second(tail_b, (sb - 1).min(255) - 32, f1b, idx);
                    f1b = _mm_alignr_epi8::<15>(f1b, f0b);
                    f0b = _mm_or_si128(_mm_slli_si128::<1>(f0b), _mm_cvtsi32_si128(v as i32));
                }
                let cb = _mm_cvtsi128_si32(f0b) as u8 as u64;
                if wb != 0 {
                    let t2 = wb.trailing_zeros() as usize;
                    wb &= wb - 1;
                    emit_ch!(
                        out_b,
                        cnt_b,
                        slack_b,
                        big_b,
                        cb,
                        _bzhi_u64(after_b, t2 as u32) >> tzb,
                        t2 - tzb
                    );
                    tzb = t2;
                } else {
                    let q = wib * 64 + tzb;
                    let next = seek_b!();
                    let q2 = next.map_or(end, |t| wib * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit_ch!(out_b, cnt_b, slack_b, big_b, cb, count!(q, q2), q2 - q);
                    match next {
                        Some(t) => (tzb, after_b, spwb) = (t, *onep.add(wib) >> 1, sp.add(wib * 64)),
                        None => break,
                    }
                }
            }
        }

        let t_ren0 = rename_ns_acc.as_ref().map(|_| std::time::Instant::now());
        let len_a = out_a.offset_from(out_a0) as usize;
        let len_b = out_b.offset_from(out_b0) as usize;
        f.runs.set_len(len_a);
        f.aux_runs.set_len(len_b);

        let pi_a = extract_perm(f0a, f1a, tail_a);
        for slot in 0..256 {
            let v = cnt_b[slot];
            if v != 0 {
                cnt_a[pi_a[slot] as usize] += v;
            }
        }
        let n: u64 = cnt_a.iter().map(|&x| x as u64).sum();
        if n > b.max_len as u64 {
            return None;
        }
        f.runs.reserve(len_b);
        let dst = f.runs.as_mut_ptr().add(len_a);
        let src = f.aux_runs.as_ptr();
        for i in 0..len_b {
            let rec = *src.add(i);
            let real_c = *pi_a.get_unchecked((rec >> 8) as usize) as u16;
            *dst.add(i) = (real_c << 8) | (rec & 0xff);
        }
        f.runs.set_len(len_a + len_b);
        f.counts = cnt_a;
        if let (Some(acc), Some(t0)) = (rename_ns_acc, t_ren0) {
            *acc += t0.elapsed().as_nanos() as u64;
        }
        Some(n as usize)
    }
}

pub fn run_r1_u8_2p_steps32(u: &SymU8, b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86_rescue::front_r1_u8_2p_steps32(u, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_r2_2ch_steps32_1t(
    b: &Symbols,
    f: &mut FrontOut,
    rename_ns_acc: Option<&mut u64>,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86_rescue::front_r2_2ch_steps32_1t(b, f, rename_ns_acc) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

/// Find exact `end` (EOB) and a literal midpoint `mid` near `end / 2`.
#[inline]
fn find_eob_and_mid(syms: &[u16], eob: u16, min_split: usize) -> Option<(usize, Option<usize>)> {
    let end = if syms.last() == Some(&eob) && !syms[..syms.len() - 1].contains(&eob) {
        syms.len() - 1
    } else {
        syms.iter().position(|&s| s == eob)?
    };
    if end < min_split {
        return Some((end, None));
    }
    let mut mid = end / 2;
    while mid < end && syms[mid] <= 1 {
        mid += 1;
    }
    if mid >= end - 64 {
        return Some((end, None));
    }
    Some((end, Some(mid)))
}

struct WorkerJob {
    /// Raw pointer + length into caller's `&[u16]` slice, valid strictly while `active == true`
    /// and caller is blocked waiting for `done == true`.
    ptr: usize,
    len: usize,
    max_len: usize,
    gen: u64,
    shutdown: bool,
    done_gen: u64,
    result: Option<usize>,
    counts: [u32; 256],
    runs: Vec<u16>,
}

/// Persistent reusable 2-thread equivariant MTF worker (`R3_2ch_steps32_2t_pool`).
/// Zero per-block OS thread creation; worker owns its own reusable `lit`/`one`/`runs` scratch.
pub struct TwoChainPool {
    shared: Arc<(Mutex<WorkerJob>, Condvar)>,
    handle: Option<std::thread::JoinHandle<()>>,
    gen: u64,
}

impl TwoChainPool {
    pub fn new() -> Self {
        let shared = Arc::new((
            Mutex::new(WorkerJob {
                ptr: 0,
                len: 0,
                max_len: 0,
                gen: 0,
                shutdown: false,
                done_gen: 0,
                result: None,
                counts: [0; 256],
                runs: Vec::new(),
            }),
            Condvar::new(),
        ));
        let bg = Arc::clone(&shared);
        let handle = std::thread::Builder::new()
            .name("r3-2ch-worker".into())
            .spawn(move || {
                let id_s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
                let mut lit = Vec::new();
                let mut one = Vec::new();
                let mut local_runs = Vec::new();
                let mut local_cnt = [0u32; 256];
                let mut seen_gen = 0u64;
                loop {
                    let (ptr, len, max_len, my_gen) = {
                        let mut g = bg.0.lock().unwrap();
                        while g.gen == seen_gen && !g.shutdown {
                            g = bg.1.wait(g).unwrap();
                        }
                        if g.shutdown {
                            return;
                        }
                        seen_gen = g.gen;
                        (g.ptr, g.len, g.max_len, g.gen)
                    };
                    let res = if has_fast_isa() {
                        #[cfg(target_arch = "x86_64")]
                        unsafe {
                            let slice = std::slice::from_raw_parts(ptr as *const u16, len);
                            x86_rescue::run_half_2p_steps32(
                                slice,
                                &id_s2u,
                                false,
                                max_len,
                                &mut lit,
                                &mut one,
                                &mut local_runs,
                                &mut local_cnt,
                            )
                            .map(|(nb, _)| nb)
                        }
                        #[cfg(not(target_arch = "x86_64"))]
                        {
                            None
                        }
                    } else {
                        None
                    };
                    let mut g = bg.0.lock().unwrap();
                    g.result = res;
                    g.counts = local_cnt;
                    std::mem::swap(&mut g.runs, &mut local_runs);
                    g.done_gen = my_gen;
                    bg.1.notify_one();
                }
            })
            .expect("spawn persistent r3 worker");
        Self {
            shared,
            handle: Some(handle),
            gen: 0,
        }
    }

    pub fn run(
        &mut self,
        b: &Symbols,
        f: &mut FrontOut,
        min_split: usize,
    ) -> Result<usize, ErrorKind> {
        #[cfg(target_arch = "x86_64")]
        if has_fast_isa() {
            if let Some(n) = self.run_fast(b, f, min_split) {
                return Ok(n);
            }
        }
        front_scalar_into(b, f)
    }

    #[cfg(target_arch = "x86_64")]
    fn run_fast(&mut self, b: &Symbols, f: &mut FrontOut, min_split: usize) -> Option<usize> {
        let syms = &b.syms;
        if b.max_len >= 1 << 31 || syms.len() >= 1 << 24 {
            return None;
        }
        let (end, opt_mid) = find_eob_and_mid(syms, b.eob, min_split)?;
        let Some(mid) = opt_mid else {
            return crate::kernels::run_c1_ctrl(b, f).ok();
        };
        let sa = &syms[..mid];
        let sb = &syms[mid..end];

        self.gen += 1;
        let my_gen = self.gen;
        {
            let mut g = self.shared.0.lock().unwrap();
            g.ptr = sb.as_ptr() as usize;
            g.len = sb.len();
            g.max_len = b.max_len;
            g.gen = my_gen;
            self.shared.1.notify_one();
        }

        // Main thread computes Chain A concurrently!
        let mut cnt_a = [0u32; 256];
        let res_a = unsafe {
            x86_rescue::run_half_2p_steps32(
                sa,
                &b.seq_to_unseq,
                true,
                b.max_len,
                &mut f.lit,
                &mut f.one,
                &mut f.runs,
                &mut cnt_a,
            )
        };

        // Wait for persistent worker to finish Chain B.
        let (res_b, cnt_b) = {
            let mut g = self.shared.0.lock().unwrap();
            while g.done_gen != my_gen {
                g = self.shared.1.wait(g).unwrap();
            }
            std::mem::swap(&mut f.aux_runs, &mut g.runs);
            (g.result, g.counts)
        };

        let (na, pi_a) = res_a?;
        let nb = res_b?;
        if na + nb > b.max_len {
            return None;
        }
        for slot in 0..256 {
            let v = cnt_b[slot];
            if v != 0 {
                cnt_a[pi_a[slot] as usize] += v;
            }
        }
        let len_a = f.runs.len();
        let len_b = f.aux_runs.len();
        f.runs.reserve(len_b);
        unsafe {
            let dst = f.runs.as_mut_ptr().add(len_a);
            let src = f.aux_runs.as_ptr();
            for i in 0..len_b {
                let rec = *src.add(i);
                let real_c = *pi_a.get_unchecked((rec >> 8) as usize) as u16;
                *dst.add(i) = (real_c << 8) | (rec & 0xff);
            }
            f.runs.set_len(len_a + len_b);
        }
        f.counts = cnt_a;
        Some(na + nb)
    }
}

impl Drop for TwoChainPool {
    fn drop(&mut self) {
        {
            let mut g = self.shared.0.lock().unwrap();
            g.shutdown = true;
            self.shared.1.notify_one();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
