#![allow(unsafe_op_in_unsafe_fn)]

use crate::arms::{
    finish_pass2, init_pass2, pass1_pub, second, AlignedRows, BlockInput, Scratch, CAP,
    COMP16_4K, STEPS, STEPS16, STEPS_V3B,
};
use std::arch::x86_64::*;
use std::mem::MaybeUninit;

macro_rules! p2_macros_inline {
    ($b:expr, $out:expr, $cnt:expr, $slack:expr, $big:expr, $litp:expr, $onep:expr, $last:expr, $wi:expr, $w:expr) => {
        macro_rules! long {
            ($c:expr, $total:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                $big += total;
                if more > $slack || $big > $b.max_len as u64 {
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
                    *($out as *mut u8) = total as u8;
                    *($out as *mut u8).add(1) = c as u8;
                    $out = $out.add(1);
                    $cnt[c as usize] += total as u32;
                }
            }};
        }
        macro_rules! seek {
            () => {{
                loop {
                    if $w != 0 {
                        let t = $w.trailing_zeros() as usize;
                        $w &= $w - 1;
                        break Some(t);
                    }
                    if $wi == $last {
                        break None;
                    }
                    $wi += 1;
                    $w = *$litp.add($wi) as u64;
                }
            }};
        }
        macro_rules! count {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = (($onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }
    };
}

macro_rules! step_lt33 {
    ($steps:expr, $s:expr, $f0:expr, $f1:expr) => {{
        let t = $steps.add($s - 1);
        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
        let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
        let nf0 = _mm_or_si128(_mm_shuffle_epi8($f0, a), _mm_shuffle_epi8($f1, bv));
        $f1 = _mm_or_si128(_mm_shuffle_epi8($f1, cv), _mm_shuffle_epi8($f0, d));
        $f0 = nf0;
    }};
}

macro_rules! step_lt33_v3b {
    ($steps:expr, $s:expr, $f0:expr, $f1:expr) => {{
        let t = $steps.add($s - 1);
        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
        let mv = _mm_load_si128((*t).m.as_ptr() as *const __m128i);
        let sh = _mm_alignr_epi8::<15>($f1, $f0);
        let nf0 = _mm_or_si128(_mm_shuffle_epi8($f0, a), _mm_shuffle_epi8($f1, bv));
        $f1 = _mm_blendv_epi8($f1, sh, mv);
        $f0 = nf0;
    }};
}

macro_rules! step_any {
    ($steps:expr, $tail:expr, $idx:expr, $s:expr, $f0:expr, $f1:expr) => {{
        if $s < 33 {
            step_lt33!($steps, $s, $f0, $f1);
        } else {
            let v = second($tail, $s - 33, $f1, $idx);
            $f1 = _mm_alignr_epi8::<15>($f1, $f0);
            $f0 = _mm_or_si128(_mm_slli_si128::<1>($f0), _mm_cvtsi32_si128(v as i32));
        }
    }};
}

macro_rules! step_any_v3b {
    ($steps:expr, $tail:expr, $idx:expr, $s:expr, $f0:expr, $f1:expr) => {{
        if $s < 33 {
            step_lt33_v3b!($steps, $s, $f0, $f1);
        } else {
            let v = second($tail, $s - 33, $f1, $idx);
            $f1 = _mm_alignr_epi8::<15>($f1, $f0);
            $f0 = _mm_or_si128(_mm_slli_si128::<1>($f0), _mm_cvtsi32_si128(v as i32));
        }
    }};
}

#[inline(always)]
unsafe fn run_inline<
    const G: usize,
    const USE_COMP16: bool,
    const USE_V3B: bool,
    const PAIR_NOCHECK: bool,
>(
    b: &BlockInput,
    f: &mut Scratch,
) -> Option<usize> {
    f.trusted = false;
    f.len = 0;
    f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }
    let end = pass1_pub(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps_v3b = STEPS_V3B.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16_4K.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let onep = f.one.as_ptr();

    macro_rules! body {
        ($litp:expr, $one_wp:expr, $last:expr, $check:expr) => {{
            let litp = $litp;
            let one_wp = $one_wp;
            let last = $last;
            let (mut wi, mut w) = (0usize, *litp as u64);
            p2_macros_inline!(b, out, cnt, slack, big, litp, onep, last, wi, w);
            let first = seek!();
            let q = first.map_or(end, |t| wi * G + t);
            if q > 21 {
                return None;
            }
            let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
            if open_len > 0 {
                long!(*b.s2u.as_ptr() as u64, open_len);
            }
            if let Some(mut tz) = first {
                'word: loop {
                    let after = (*one_wp.add(wi) as u64) >> 1;
                    let spw = sp.add(wi * G);
                    let (all_lt17, all_lt33) = if wi < last {
                        $check(spw)
                    } else {
                        (false, false)
                    };
                    if USE_COMP16 && all_lt17 {
                        if PAIR_NOCHECK {
                            while (w & (w - 1)) != 0 {
                                let t2 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                let t3 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                let s1 = *spw.add(tz) as usize;
                                let s2 = *spw.add(t2) as usize;
                                let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                                f0 = _mm_shuffle_epi8(f0, a);
                                let cc = _mm_cvtsi128_si32(f0) as u32;
                                let c1 = ((cc >> 8) & 0xff) as u64;
                                let c2 = (cc & 0xff) as u64;
                                emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                                emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                                tz = t3;
                            }
                            if w != 0 {
                                let t2 = w.trailing_zeros() as usize;
                                let s1 = *spw.add(tz) as usize;
                                let s2 = *spw.add(t2) as usize;
                                let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                                f0 = _mm_shuffle_epi8(f0, a);
                                let cc = _mm_cvtsi128_si32(f0) as u32;
                                let c1 = ((cc >> 8) & 0xff) as u64;
                                let c2 = (cc & 0xff) as u64;
                                emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                                w = 0;
                                let q = wi * G + t2;
                                let next = seek!();
                                let q2 = next.map_or(end, |t| wi * G + t);
                                if q2 - q > 22 { return None; }
                                emit!(c2, count!(q, q2), q2 - q);
                                match next {
                                    Some(t) => { tz = t; continue 'word; }
                                    None => break 'word,
                                }
                            }
                        } else {
                            while w != 0 {
                                let t2 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                let s1 = *spw.add(tz) as usize;
                                let s2 = *spw.add(t2) as usize;
                                let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                                f0 = _mm_shuffle_epi8(f0, a);
                                let cc = _mm_cvtsi128_si32(f0) as u32;
                                let c1 = ((cc >> 8) & 0xff) as u64;
                                let c2 = (cc & 0xff) as u64;
                                emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                                if w != 0 {
                                    let t3 = w.trailing_zeros() as usize;
                                    w &= w - 1;
                                    emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                                    tz = t3;
                                } else {
                                    let q = wi * G + t2;
                                    let next = seek!();
                                    let q2 = next.map_or(end, |t| wi * G + t);
                                    if q2 - q > 22 { return None; }
                                    emit!(c2, count!(q, q2), q2 - q);
                                    match next {
                                        Some(t) => { tz = t; continue 'word; }
                                        None => break 'word,
                                    }
                                }
                            }
                        }
                        let s = *spw.add(tz) as usize;
                        let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                        f0 = _mm_shuffle_epi8(f0, a);
                        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                        let q = wi * G + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * G + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    } else if all_lt33 {
                        while w != 0 {
                            let s = *spw.add(tz) as usize;
                            if USE_V3B {
                                step_lt33_v3b!(steps_v3b, s, f0, f1);
                            } else {
                                step_lt33!(steps, s, f0, f1);
                            }
                            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                            let t2 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            tz = t2;
                        }
                        let s = *spw.add(tz) as usize;
                        if USE_V3B {
                            step_lt33_v3b!(steps_v3b, s, f0, f1);
                        } else {
                            step_lt33!(steps, s, f0, f1);
                        }
                        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                        let q = wi * G + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * G + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    } else {
                        while w != 0 {
                            let s = *spw.add(tz) as usize;
                            if USE_V3B {
                                step_any_v3b!(steps_v3b, tail, idx, s, f0, f1);
                            } else {
                                step_any!(steps, tail, idx, s, f0, f1);
                            }
                            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                            let t2 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            tz = t2;
                        }
                        let s = *spw.add(tz) as usize;
                        if USE_V3B {
                            step_any_v3b!(steps_v3b, tail, idx, s, f0, f1);
                        } else {
                            step_any!(steps, tail, idx, s, f0, f1);
                        }
                        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                        let q = wi * G + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * G + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
            }
        }};
    }

    if G == 64 {
        let v16 = _mm256_set1_epi8(16);
        let v32 = _mm256_set1_epi8(32);
        body!(f.lit.as_ptr(), onep, end / 64, |spw: *const u8| {
            let x0 = _mm256_loadu_si256(spw as *const __m256i);
            let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
            let mx = _mm256_max_epu8(x0, x1);
            if USE_COMP16 {
                let d16 = _mm256_subs_epu8(mx, v16);
                if _mm256_testz_si256(d16, d16) != 0 {
                    return (true, true);
                }
            }
            let d32 = _mm256_subs_epu8(mx, v32);
            (false, _mm256_testz_si256(d32, d32) != 0)
        });
    } else if G == 32 {
        let v16 = _mm256_set1_epi8(16);
        let v32 = _mm256_set1_epi8(32);
        body!(
            f.lit.as_ptr() as *const u32,
            onep as *const u32,
            end / 32,
            |spw: *const u8| {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                if USE_COMP16 {
                    let d16 = _mm256_subs_epu8(x0, v16);
                    if _mm256_testz_si256(d16, d16) != 0 {
                        return (true, true);
                    }
                }
                let d32 = _mm256_subs_epu8(x0, v32);
                (false, _mm256_testz_si256(d32, d32) != 0)
            }
        );
    }

    finish_pass2(b, f, cnt, out0, out)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t1_64b_v3b(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<64, true, true, false>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t2_64b_pair_nocheck(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<64, true, false, true>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t3_64b_v3b_pair(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<64, true, true, true>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t4_32b_v3b_pair(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<32, true, true, true>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t5_64b_lt33_v3b(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<64, false, true, false>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t6_32b_lt33_v3b(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<32, false, true, false>(b, f)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_t7_32b_pair(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    run_inline::<32, true, false, true>(b, f)
}
