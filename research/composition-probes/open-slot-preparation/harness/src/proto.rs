//! Exact Control vs Candidate (`front_open_handoff`) for `runs::front` + `OpenCells` slot/queue preparation.
//!
//! Control mirrors shipped `src/runs.rs` (`front_avx2`) + `src/open.rs` (`records_injective`,
//! `within_cap`, `construct_first_slot8`, `process_chunk_slot8`, `take_thick`, `starts`) +
//! `src/open/outq.rs` (`Slot8`, `OutQMeta`, `Spill`) at base commit `47760f30780a`.
//!
//! Candidate (`front_open_handoff`, single justified producer-handoff lever):
//!   1. Removes per-run `cnt[c] += total` RMWs (and the 1 KiB `[u32; 256]` stack array + 256-way
//!      sum) from `front_avx2` Pass 2, keeping a single scalar `n_total: u64` register accumulator.
//!      Fallback (`Segmented` / `runs::fill`) computes `counts` lazily from `runs` only on non-Open blocks.
//!   2. Computes O(256) `s2u_injective` once per block in `front_avx2` (guarded by Pass 1 `max_sym <= 256`)
//!      so `OpenCells` skips the O(records) `records_injective(recs)` pre-scan on real blocks while
//!      falling back to `records_injective(recs)` if `!injective`.

use mibz2::block::Symbols;

pub const CAP: u8 = 127;
pub const LIMIT: u32 = 16;
pub const INLINE: usize = 16;
pub const CHUNK: usize = 1008;
pub const STRIDE: usize = 1024;
pub const EPOCH: u32 = 1 << 16;
const NONE: u32 = u32::MAX;
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

const fn steps() -> [Step; 32] {
    let mut t = [Step {
        a: [0; 16],
        b: [0; 16],
        c: [0; 16],
        d: [0; 16],
    }; 32];
    let mut nn = 1usize;
    while nn < 32 {
        let mut i = 0usize;
        while i < 16 {
            t[nn].a[i] = 0x80;
            t[nn].b[i] = 0x80;
            t[nn].c[i] = 0x80;
            t[nn].d[i] = 0x80;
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
                if i > 0 {
                    t[nn].a[i] = (i - 1) as u8;
                }
                if i > 0 {
                    t[nn].c[i] = if i <= nn - 16 { (i - 1) as u8 } else { i as u8 };
                }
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

static STEPS: [Step; 32] = steps();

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
pub fn s2u_injective(s2u: &[u8; 256], used: usize) -> bool {
    let mut seen = [0u64; 4];
    for &b in &s2u[..used] {
        let word = (b >> 6) as usize;
        let bit = 1u64 << (b & 63);
        if seen[word] & bit != 0 {
            return false;
        }
        seen[word] |= bit;
    }
    true
}

pub struct ProtoRuns {
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    pub counts_valid: bool,
    pub injective: bool,
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub trusted: bool,
    pub len: usize,
}

impl Default for ProtoRuns {
    fn default() -> Self {
        ProtoRuns {
            runs: Vec::new(),
            counts: [0; 256],
            counts_valid: false,
            injective: false,
            lit: Vec::new(),
            one: Vec::new(),
            trusted: false,
            len: 0,
        }
    }
}

impl ProtoRuns {
    #[inline(never)]
    pub fn ensure_counts(&mut self) -> &[u32; 256] {
        if !self.counts_valid {
            let mut cnt = [0u32; 256];
            for &rec in &self.runs {
                cnt[(rec >> 8) as usize] += u32::from(rec & 0xFF);
            }
            self.counts = cnt;
            self.counts_valid = true;
        }
        &self.counts
    }
}

/// Exact shipped `front_avx2` (Control)
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_avx2_control(b: &Symbols, syms: &[u16], f: &mut ProtoRuns) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    f.trusted = false;
    f.len = 0;
    f.injective = false;
    f.counts_valid = false;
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
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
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
    f.counts_valid = true;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

/// Candidate (`front_open_handoff`): removes per-run `cnt[c] += total` RMWs from Pass 2
/// (replacing with scalar `n_total: u64`) and sets exact `f.injective` via Pass-1 `max_sym` +
/// O(256) `s2u_injective`.
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_avx2_candidate(b: &Symbols, syms: &[u16], f: &mut ProtoRuns) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    f.trusted = false;
    f.len = 0;
    f.injective = false;
    f.counts_valid = false;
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
    let mut vmax = _mm256_setzero_si256();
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
    let mut tail_max: u16 = 0;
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
                for k in 0..t as usize {
                    let s = *p0.add(k);
                    if s > tail_max {
                        tail_max = s;
                    }
                }
                let keep = if t == 63 { u64::MAX } else { (2u64 << t) - 1 };
                l64 &= keep >> 1;
                o64 &= keep;
                *lit_base.add(wi) = l64;
                *one_base.add(wi) = o64;
                wi += 1;
                break;
            }
        }
        let m0 = _mm256_max_epu16(x0, y0);
        let m1 = _mm256_max_epu16(x1, y1);
        vmax = _mm256_max_epu16(vmax, _mm256_max_epu16(m0, m1));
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
                if s > tail_max {
                    tail_max = s;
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

    // Horizontal max of 16 u16 lanes in `vmax`
    let hi128 = _mm256_extracti128_si256::<1>(vmax);
    let lo128 = _mm256_castsi256_si128(vmax);
    let mut m128 = _mm_max_epu16(lo128, hi128);
    m128 = _mm_max_epu16(m128, _mm_srli_si128::<8>(m128));
    m128 = _mm_max_epu16(m128, _mm_srli_si128::<4>(m128));
    m128 = _mm_max_epu16(m128, _mm_srli_si128::<2>(m128));
    let max_sym = (_mm_cvtsi128_si32(m128) as u16).max(tail_max);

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
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut n_total = 0u64;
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
            n_total += total;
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
                n_total += total;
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
    if n_total > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    let n = n_total as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    // Exact soundness: every literal s before EOB has 2 <= s <= max_sym, accessing index
    // idx = s - 1 in 1..used where used = max_sym.min(256). When max_sym <= 256 and
    // s2u[..used.max(1)] has all distinct bytes, adjacent runs never share a byte unless split at CAP=127.
    f.injective = max_sym <= 256 && s2u_injective(s2u, (max_sym as usize).max(1));
    Some(n)
}

// =========================================================================
// Exact shipped OpenCells first pass (`src/open.rs` + `src/open/outq.rs`)
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

#[inline]
pub fn lazy_counts_admit(records: usize, n: usize) -> bool {
    n > 0 && n <= 900_000 && records * 64 >= n && records * 100 < n * 15
}

pub fn open_cap(records: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || p as usize >= n {
        None
    } else if lazy_counts_admit(records, n) {
        if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
            Some(Cap::NONE)
        } else {
            Some(Cap::dense(n))
        }
    } else if records * 64 >= n && records * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

pub fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    let mut m = 0u32;
    let mut strips = 0usize;
    let mut pos = 0u32;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        if width <= limit {
            m += width;
            if m > cap.m {
                return false;
            }
        } else {
            if pos <= p && p < pos + width {
                m += 1;
                if pos < p {
                    strips += 1;
                }
                if p + 1 < pos + width {
                    strips += 1;
                }
                if m > cap.m || strips > cap.strips {
                    return false;
                }
            } else {
                strips += 1;
                if strips > cap.strips {
                    return false;
                }
            }
        }
        pos += width;
    }
    true
}

#[inline(never)]
pub fn records_injective(records: &[u16]) -> bool {
    let mut bad = false;
    for (&a, &b) in records.iter().zip(&records[records.len().min(1)..]) {
        bad |= ((a ^ b) < 0x100) & ((a & 0xFF) != 127);
    }
    !bad
}

#[derive(Default)]
pub struct Spill {
    pub next: Vec<u32>,
    pub ovf: Vec<u8>,
    pub cuts: Vec<[u32; 256]>,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Slot8 {
    pub cur: u32,
    pub end: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Heads {
    pub heads: [u32; 256],
    pub in_out: u32,
}

pub struct OutQMeta<'a, const C: usize, const S: usize> {
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    ovf_fill: [u32; 256],
    cap_thin: [u32; 256],
    limit: u32,
    over: bool,
}

#[inline(always)]
fn write_up_to_4(dst: &mut [u8], mut v: u16) {
    let mut it = dst.chunks_exact_mut(2);
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

#[inline(always)]
fn write_iota16(dst: &mut [u8], lo: u16) {
    let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
    for (d, v) in dst.chunks_exact_mut(2).zip(iota) {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

impl<'a, const C: usize, const S: usize> OutQMeta<'a, C, S> {
    const BYTES: usize = 2 * S;

    fn new(out_len: usize, spill: &'a mut Spill, limit: u32) -> Self {
        const { assert!(C + 16 <= S) };
        spill.ovf.clear();
        spill.cuts.clear();
        OutQMeta {
            in_out: (out_len / Self::BYTES) as u32,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    fn thin_of(&self, slots: &[Slot8; 256], a: usize) -> u32 {
        let s = slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    fn all_thin(&self, slots: &[Slot8; 256]) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(slots, a))
    }

    fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    fn take_chunk(&mut self, slots: &mut [Slot8; 256], a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * Self::BYTES;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * Self::BYTES) as u32;
            slots[a] = Slot8 {
                cur: base,
                end: base + (2 * C) as u32,
            };
            self.cap_thin[a] += C as u32;
        } else {
            slots[a] = Slot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(
        &mut self,
        out: &mut [u8],
        slots: &mut [Slot8; 256],
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == NONE {
                    C
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                C - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == C {
                self.take_chunk(slots, a);
            }
            let s = slots[a];
            let lo = m & (EPOCH - 1);
            if s.end != 0 {
                let rem = (s.end - s.cur) >> 1;
                let take = left.min(rem).min(EPOCH - lo).min(4);
                let cur = s.cur as usize;
                let dst = &mut out[cur..cur + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                slots[a].cur = s.cur + 2 * take;
                m += take;
                left -= take;
            } else {
                let f = self.ovf_fill[a] as usize;
                let take = left.min((C - f) as u32).min(EPOCH - lo).min(4);
                let id = self.tails[a];
                let base = (id - self.in_out) as usize * Self::BYTES + 2 * f;
                let dst = &mut self.spill.ovf[base..base + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
                m += take;
                left -= take;
            }
            if m % EPOCH == 0 {
                let cut = self.all_thin(slots);
                self.spill.cuts.push(cut);
            }
        }
    }
}

struct StripState<'a> {
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    thick: [u32; 256],
    thick_rows: [u32; 256],
    mark: u32,
    mark_byte: u8,
    merged: usize,
}

impl StripState<'_> {
    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn push_strip(&mut self, c: u8, x: u32, w: u32, thin_a: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                self.grow_edges(at);
            }
            self.edges[at..at + 3].copy_from_slice(&[
                x,
                thin_a + self.thick_rows[a],
                (w << 8) | u32::from(c),
            ]);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, CHUNK, STRIDE>,
    st: &mut StripState<'_>,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
            st.merged += 1;
        }
    }
    let thin_a = meta.thin_of(slots, a);
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        meta.push_slow(out, slots, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = meta.thin_of(slots, a);
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
        }
    }
    (i, m, pos + width)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, CHUNK, STRIDE>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FirstOut {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub starts: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
    pub ns: usize,
    pub heads: Heads,
    pub over: bool,
    pub used_fast_slot8: bool,
}

#[derive(Default)]
pub struct OpenSlotScratch {
    pub edges: Vec<u32>,
    pub spill: Spill,
}

impl OpenSlotScratch {
    /// Run exact `OpenCells` slot/queue preparation (from `cap` through `starts(all)`).
    /// When `TRUST_INJECTIVE` is false (Control), runs `records_injective(recs)` on every block.
    /// When `TRUST_INJECTIVE` is true (Candidate), skips `records_injective(recs)` when `r.injective` is true.
    #[inline(never)]
    pub fn prepare_slots<const TRUST_INJECTIVE: bool>(
        &mut self,
        r: &ProtoRuns,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> Option<FirstOut> {
        let recs = &r.runs;
        let cap = open_cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        let inj = if TRUST_INJECTIVE && r.trusted && r.injective {
            true
        } else {
            records_injective(recs)
        };
        out.resize(n + INLINE, 0);
        if !inj {
            // Non-injective fallback (synthetic/malformed blocks): exact maximal merge path
            return Some(self.prepare_generic(recs, p, cap, &mut out[..]));
        }
        const BATCH: usize = 256;
        let mut slots = [Slot8::default(); 256];
        let mut meta = OutQMeta::<CHUNK, STRIDE>::new(out.len(), &mut self.spill, cap.m);
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = recs.len();
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => process_chunk_slot8::<true, true>(
                    recs, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (true, false) => process_chunk_slot8::<true, false>(
                    recs, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, true) => process_chunk_slot8::<false, true>(
                    recs, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, false) => process_chunk_slot8::<false, false>(
                    recs, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
            };
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over;
        if over || m > cap.m || st.ns > cap.strips {
            return None;
        }
        let mut total = 0u32;
        let starts: [u32; 256] = std::array::from_fn(|a| {
            let s = total;
            total += thin[a] + st.thick_rows[a];
            s
        });
        Some(FirstOut {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            starts,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
            ns: st.ns,
            heads,
            over,
            used_fast_slot8: true,
        })
    }

    #[cold]
    #[inline(never)]
    fn prepare_generic(&mut self, recs: &[u16], p: u32, cap: Cap, out: &mut [u8]) -> FirstOut {
        let mut slots = [Slot8::default(); 256];
        let mut meta = OutQMeta::<CHUNK, STRIDE>::new(out.len(), &mut self.spill, cap.m);
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let mut i = 0usize;
        let mut m = 0u32;
        let mut pos = 0u32;
        let mut runs = 0usize;
        while i < recs.len() {
            let rec = recs[i];
            let a = usize::from(rec >> 8);
            let mut width = u32::from(rec & 0xFF);
            i += 1;
            while i < recs.len() && usize::from(recs[i] >> 8) == a {
                width += u32::from(recs[i] & 0xFF);
                i += 1;
            }
            runs += 1;
            if width <= LIMIT {
                if p.wrapping_sub(pos) < width {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
                let s = slots[a];
                let next_cur = s.cur + (width << 1);
                if next_cur <= s.end && ((m & (EPOCH - 1)) + width < EPOCH) {
                    let cur = s.cur as usize;
                    write_iota16(&mut out[cur..cur + 32], m as u16);
                    slots[a].cur = next_cur;
                } else {
                    meta.push_slow(out, &mut slots, a, m, width);
                }
                m += width;
            } else {
                let thin_a = meta.thin_of(&slots, a);
                if p.wrapping_sub(pos) >= width {
                    st.push_strip(a as u8, pos, width, thin_a);
                } else {
                    let end = pos + width;
                    if pos < p {
                        st.push_strip(a as u8, pos, p - pos, thin_a);
                    }
                    st.mark = m;
                    st.mark_byte = a as u8;
                    meta.push_slow(out, &mut slots, a, m, 1);
                    m += 1;
                    if p + 1 < end {
                        let thin_a2 = meta.thin_of(&slots, a);
                        st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
                    }
                }
            }
            pos += width;
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over;
        let mut total = 0u32;
        let starts: [u32; 256] = std::array::from_fn(|a| {
            let s = total;
            total += thin[a] + st.thick_rows[a];
            s
        });
        FirstOut {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            starts,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs,
            ns: st.ns,
            heads,
            over,
            used_fast_slot8: false,
        }
    }
}

/// Extract exact rank streams for every byte from `OutQ16` for bit-exact slot verification.
pub fn extract_outq_ranks(out: &[u8], spill: &Spill, first: &FirstOut) -> Vec<Vec<u32>> {
    let mut res = vec![Vec::new(); 256];
    let chunk_bytes = 2 * STRIDE;
    for a in 0..256 {
        let want = first.thin[a] as usize;
        if want == 0 {
            continue;
        }
        let mut ranks = Vec::with_capacity(want);
        let mut cid = first.heads.heads[a];
        let mut read = 0usize;
        let mut epoch = 0usize;
        while read < want && cid != NONE {
            let buf: &[u8] = if cid < first.heads.in_out {
                let at = cid as usize * chunk_bytes;
                &out[at..at + 2 * CHUNK]
            } else {
                let at = (cid - first.heads.in_out) as usize * chunk_bytes;
                &spill.ovf[at..at + 2 * CHUNK]
            };
            let take = CHUNK.min(want - read);
            for j in 0..take {
                while epoch < spill.cuts.len() && (read as u32) >= spill.cuts[epoch][a] {
                    epoch += 1;
                }
                let lo = u16::from_le_bytes([buf[2 * j], buf[2 * j + 1]]) as u32;
                ranks.push(((epoch as u32) << 16) | lo);
                read += 1;
            }
            cid = spill.next[cid as usize];
        }
        assert_eq!(ranks.len(), want);
        res[a] = ranks;
    }
    res
}
