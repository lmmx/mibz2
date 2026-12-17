//! `A3_fused_mtf_lf`: AVX2 `runs::front_avx2` fused with `OpenLF` Pass 1.
//!
//! Records the ~3,544 thick strips (`w > 16`) and `thick_rows[a]` on the cold `total > LIMIT`
//! path directly inside `front_avx2`, deriving `thin[a] = counts[a] - thick_rows[a]` and `mark`
//! with ZERO separate Pass 1 scan over `records`. Still emits exact `CAP = 127` `records` so
//! `wire_lf_fast_narrow_avx2` and `Segmented` fallback work losslessly on every block.

use crate::open_lf::{Cap, FirstPass, OpenLfKernel, LIMIT};
use mibz2::block::Symbols;
use mibz2::Kernels;

const CAP: u32 = 127;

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
#[inline(always)]
unsafe fn second(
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

#[inline]
fn seq_is_injective(s2u: &[u8; 256], eob: u16) -> bool {
    let used = (usize::from(eob).saturating_sub(1)).min(256);
    let mut seen = [0u64; 4];
    for &b in &s2u[..used] {
        let word = &mut seen[(b >> 6) as usize];
        let bit = 1u64 << (b & 63);
        if (*word & bit) != 0 {
            return false;
        }
        *word |= bit;
    }
    true
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn record_thick_strip(
    fp: &mut FirstPass,
    edges: &mut Vec<u32>,
    c: u8,
    pos: u32,
    width: u32,
    cnt_before: u32,
    p: u32,
    rec_idx: usize,
    thick_total: &mut u32,
    mark: &mut u32,
) {
    // Cap strips at 16_384 + 1 (we check `Cap::for_block` exact cap at the end of front_avx2).
    const MAX_CAP_STRIPS: usize = 65_536;
    if p.wrapping_sub(pos) >= width {
        OpenLfKernel::push_thick_piece(fp, edges, MAX_CAP_STRIPS, c, pos, width, cnt_before);
        *thick_total += width;
    } else {
        let end = pos + width;
        let mut to_rel = cnt_before;
        if pos < p {
            let w0 = p - pos;
            OpenLfKernel::push_thick_piece(fp, edges, MAX_CAP_STRIPS, c, pos, w0, to_rel);
            *thick_total += w0;
            to_rel += w0;
        }
        *mark = p - *thick_total;
        fp.mark_thick_rec = rec_idx;
        to_rel += 1;
        if p + 1 < end {
            let w1 = end - p - 1;
            OpenLfKernel::push_thick_piece(fp, edges, MAX_CAP_STRIPS, c, p + 1, w1, to_rel);
            *thick_total += w1;
        }
    }
}

#[derive(Default)]
pub struct FusedMtfScratch {
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub runs: Vec<u16>,
}

impl FusedMtfScratch {
    pub fn scratch_bytes(&self) -> usize {
        self.lit.capacity() * 8 + self.one.capacity() * 8 + self.runs.capacity() * 2
    }
}

/// Fused AVX2 MTF + RLE2 + `OpenLF` Pass 1.
/// Returns `Ok((n, Some(fp)))` if the block was fused and admitted to `OpenLF` (with records in
/// `scratch.runs`), `Ok((n, None))` if the block declined `OpenLF` (caller falls back to
/// `mibz2::runs::front` + `Segmented`), or `Err` on malformed block.
pub fn front_fused_open_lf(
    b: &Symbols,
    edges: &mut Vec<u32>,
    scratch: &mut FusedMtfScratch,
    k: Kernels,
) -> Result<Option<(usize, FirstPass)>, mibz2::ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if k.avx2()
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && seq_is_injective(&b.seq_to_unseq, b.eob)
        && b.max_len <= 900_000
    {
        // SAFETY: AVX2+BMI1+BMI2 checked, injective `seq_to_unseq`, `b.max_len <= 900_000`.
        if let Some((n, fp)) = unsafe { front_avx2_fused_lf(b, &b.syms, edges, scratch) } {
            if (b.orig_ptr as usize) >= n {
                return Err(mibz2::ErrorKind::BadOrigPtr);
            }
            if let Some(cap) = Cap::for_block(n, scratch.runs.len()) {
                if fp.m <= cap.m && fp.ns <= cap.strips {
                    return Ok(Some((n, fp)));
                }
            }
            return Ok(None);
        }
    }
    Ok(None)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_avx2_fused_lf(
    b: &Symbols,
    syms: &[u16],
    edges: &mut Vec<u32>,
    scratch: &mut FusedMtfScratch,
) -> Option<(usize, FirstPass)> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: 64-symbol `u64` bitmaps with `vptest` EOB fast path (verbatim from src/runs.rs) ----
    let words = m / 64 + 3;
    scratch.lit.clear();
    scratch.lit.reserve(words);
    scratch.one.clear();
    scratch.one.reserve(words);
    let lit_base = scratch.lit.as_mut_ptr();
    let one_base = scratch.one.as_mut_ptr();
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
    scratch.lit.set_len(wi + 2);
    scratch.one.set_len(wi + 2);
    if !found_eob {
        return None;
    }

    // ---- Pass 2: 2-cycle 128-bit `(f0, f1)` MTF fused with OpenLF thick-strip collection ----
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
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();

    let mut slack = b.max_len / CAP as usize + 1;
    scratch.runs.clear();
    scratch.runs.reserve(m + slack + 2);
    let out0 = scratch.runs.as_mut_ptr();
    let mut out = out0;

    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let mut fp = FirstPass::default();
    let p_orig = b.orig_ptr;
    let mut pos = 0u32;
    let mut thick_total = 0u32;
    let mut mark = 0u32;

    let litp = scratch.lit.as_ptr();
    let onep = scratch.one.as_ptr();

    macro_rules! emit_fused {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total <= LIMIT as u64 {
                let tw = total as u32;
                if p_orig.wrapping_sub(pos) < tw {
                    mark = (pos - thick_total) + (p_orig - pos);
                }
                *(out as *mut u8) = tw as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += tw;
                pos += tw;
            } else {
                if total > CAP as u64 {
                    if $span > 22 {
                        return None;
                    }
                    let recs = total.div_ceil(CAP as u64);
                    let more = recs.saturating_sub(1) as usize;
                    big += total;
                    if more > slack || big > b.max_len as u64 {
                        return None;
                    }
                    slack -= more;
                    let rec_idx = out.offset_from(out0) as usize;
                    record_thick_strip(
                        &mut fp,
                        edges,
                        c as u8,
                        pos,
                        total as u32,
                        cnt[c as usize],
                        p_orig,
                        rec_idx,
                        &mut thick_total,
                        &mut mark,
                    );
                    cnt[c as usize] += total as u32;
                    pos += total as u32;
                    let mut left = total;
                    while left > 0 {
                        let len = left.min(CAP as u64);
                        *out = ((c << 8) | len) as u16;
                        out = out.add(1);
                        left -= len;
                    }
                } else {
                    let tw = total as u32;
                    let rec_idx = out.offset_from(out0) as usize;
                    record_thick_strip(
                        &mut fp,
                        edges,
                        c as u8,
                        pos,
                        tw,
                        cnt[c as usize],
                        p_orig,
                        rec_idx,
                        &mut thick_total,
                        &mut mark,
                    );
                    *(out as *mut u8) = tw as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                    cnt[c as usize] += tw;
                    pos += tw;
                }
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
        emit_fused!(*s2u.as_ptr() as u64, open_len, q + 1);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_shuf = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_shuf = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_shuf));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_shuf), _mm_shuffle_epi8(f0, d));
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
                emit_fused!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 {
                    return None;
                }
                emit_fused!(c, count!(q, q2), q2 - q);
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
    scratch.runs.set_len(out.offset_from(out0) as usize);
    let n_usize = n as usize;

    for a in 0..256 {
        fp.thin[a] = cnt[a] - fp.thick_rows[a];
    }
    fp.m = (n as u32) - thick_total;
    fp.mark = mark;
    fp.fast_records = true;
    Some((n_usize, fp))
}
