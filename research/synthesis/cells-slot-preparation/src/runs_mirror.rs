//! Verbatim mirror of shipped `src/runs.rs` (`front_avx2` and `front_scalar`) at commit
//! `01f755059330939e6123cd03e259dd2d09336798`.
//!
//! Verified bit-exact against `mibz2::runs::front` on every Wikidata and guard block.
#![deny(unsafe_op_in_unsafe_fn)]

use mibz2::block::Symbols;
use mibz2::{ErrorKind, Kernels};

pub const CAP: u32 = 127;
pub const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;

pub struct RunsMirror {
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub trusted: bool,
    pub len: usize,
}

impl Default for RunsMirror {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            counts: [0; 256],
            lit: Vec::new(),
            one: Vec::new(),
            trusted: false,
            len: 0,
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

#[cfg(target_arch = "x86_64")]
const fn steps() -> [Step; 32] {
    const Z: u8 = 0x80;
    let mut t = [Step {
        a: [0; 16],
        b: [Z; 16],
        c: [0; 16],
        d: [Z; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut i = 0;
        while i < 16 {
            if nn < 16 {
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].c[i] = i as u8;
            } else {
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                t[nn].c[i] = if i == 0 {
                    Z
                } else if i <= nn - 16 {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                    t[nn].d[i] = 15;
                }
            }
            i += 1;
        }
        nn += 1;
    }
    t
}

#[cfg(target_arch = "x86_64")]
static STEPS: [Step; 32] = steps();

#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn second(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    unsafe {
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
}

#[cfg(target_arch = "x86_64")]
pub fn front_fast(k: Kernels) -> bool {
    k.avx2()
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

#[inline(never)]
pub fn front_baseline(b: &Symbols, r: &mut RunsMirror, k: Kernels) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if front_fast(k) {
        if let Some(n) = unsafe { front_avx2_baseline(b, &b.syms, r) } {
            return Ok(n);
        }
    }
    let _ = k;
    front_scalar_baseline(b, &b.syms, r)
}

#[inline(never)]
pub fn front_scalar_baseline(
    b: &Symbols,
    syms: &[u16],
    r: &mut RunsMirror,
) -> Result<usize, ErrorKind> {
    fn close(open: (u8, u32), runs: &mut Vec<u16>) {
        let (c, mut left) = open;
        while left > 0 {
            let len = left.min(CAP);
            runs.push((c as u16) << 8 | len as u16);
            left -= len;
        }
    }
    r.trusted = false;
    r.len = 0;
    let (runs, counts) = (&mut r.runs, &mut r.counts);
    runs.clear();
    *counts = [0; 256];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut n = 0usize;
    let mut open = (0u8, 0u32);
    for &s in syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(ErrorKind::RunTooLong);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > b.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = b.seq_to_unseq[list[0] as usize];
            open = (c, open.1 + run);
            counts[c as usize] += run;
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            break;
        }
        if n >= b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let nn = ((s - 1) as usize).min(255);
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        close(open, runs);
        open = (c, 1);
        counts[c as usize] += 1;
        n += 1;
    }
    close(open, runs);
    r.trusted = n < (1 << 24);
    r.len = n;
    Ok(n)
}

/// # Safety
/// Caller must ensure AVX2, BMI1, BMI2, LZCNT, and POPCNT are supported on this CPU.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_avx2_baseline(b: &Symbols, syms: &[u16], f: &mut RunsMirror) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    unsafe {
        f.trusted = false;
        f.len = 0;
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
        macro_rules! bits {
            ($x:expr, $y:expr) => {
                _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                    as u32
            };
        }
        let mut end = m;
        let mut found_eob = false;
        let mut wi = 0usize;
        let n64 = m >> 6;
        while wi < n64 {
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
                    end = wi * 64 + t as usize;
                    found_eob = true;
                    let keep = if t == 63 { u64::MAX } else { (2u64 << t) - 1 };
                    l64 &= keep >> 1;
                    o64 &= keep;
                    *lit_base.add(wi) = l64;
                    *one_base.add(wi) = o64;
                    wi += 1;
                    break;
                }
            }
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
            wi += 1;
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
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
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
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                big += total;
                if more > slack || big > b.max_len as u64 {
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
        if n > b.max_len as u64 {
            return None;
        }
        f.runs.set_len(out.offset_from(out0) as usize);
        f.counts = cnt;
        f.trusted = n < (1 << 24);
        f.len = n as usize;
        Some(n as usize)
    }
}
