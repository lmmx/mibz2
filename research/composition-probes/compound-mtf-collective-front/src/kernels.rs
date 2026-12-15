//! Exact AVX2+BMI1+BMI2+LZCNT+POPCNT kernels for collective compound-permutation
//! MTF+RLE2 front evaluation (Stages A & B of PROTOCOL.md).
//!
//! Safety invariants (B5):
//! - Every `#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]` kernel is
//!   called only after runtime `has_fast_isa()` detection.
//! - All `STEP16` / `PAIR16` / `TRIPLE8` / `STEPS32` / `STEPS_HI16` loads are
//!   16-byte aligned (`#[repr(C, align(16))]` / `align(64)`) and bounds-guaranteed
//!   by the `l64` literal mask (`s >= 2`) and `(s1 | s2) < 17` / `(s1 | s2 | s3) < 9`.
//! - `out` writes stay strictly within `m + slack + 2` reserved capacity: at most
//!   one record per literal plus `more` extra records deducted from `slack` for runs > 127.
//! - Any error or edge bailout returns `None`, falling back to `mibz2::runs::front_scalar`
//!   or `mibz2::mtf::mtf_scalar` so malformed-input parity is 100% identical to production.

use crate::tables::{Mask16, Step32, PAIR16, STEP16, STEPS32, STEPS_HI16, TRIPLE8};
use mibz2::block::Symbols;
use mibz2::ErrorKind;

pub const CAP: u32 = 127;

#[cfg(target_arch = "x86_64")]
pub fn has_fast_isa() -> bool {
    std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn has_fast_isa() -> bool {
    false
}

/// Reusable scratch and output for `runs::front` kernels.
pub struct FrontOut {
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub aux_runs: Vec<u16>,
}

impl Default for FrontOut {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            counts: [0; 256],
            lit: Vec::new(),
            one: Vec::new(),
            aux_runs: Vec::new(),
        }
    }
}

/// Compact `u8` symbol buffer (as staged by `Huff::decode_run`'s byte chunk + `Patches`).
/// Symbols `0..=255` before `eob` are stored verbatim; symbol `256` (`alpha == 258`) is
/// staged as `255` with its exact index recorded in `pos256`. Padded with 64 zero bytes
/// past `len` so 32-byte AVX2 loads stay in bounds.
pub struct SymU8 {
    pub bytes: Vec<u8>,
    pub len: usize,
    pub pos256: Vec<u32>,
    pub seq_to_unseq: [u8; 256],
    pub max_len: usize,
    pub eob: u16,
}

impl SymU8 {
    pub fn from_symbols(b: &Symbols) -> Self {
        let mut bytes = Vec::with_capacity(b.syms.len() + 64);
        let mut pos256 = Vec::new();
        for (i, &s) in b.syms.iter().enumerate() {
            if s == b.eob {
                break;
            }
            if s >= 256 {
                pos256.push(i as u32);
                bytes.push(255);
            } else {
                bytes.push(s as u8);
            }
        }
        let len = bytes.len();
        bytes.resize(len + 64, 0);
        Self {
            bytes,
            len,
            pos256,
            seq_to_unseq: b.seq_to_unseq,
            max_len: b.max_len,
            eob: b.eob,
        }
    }
}

/// Exact scalar fallback producing `FrontOut`, matching `mibz2::runs::front_scalar`.
pub fn front_scalar_into(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;
    fn close(open: (u8, u32), runs: &mut Vec<u16>) {
        let (c, mut left) = open;
        while left > 0 {
            let len = left.min(CAP);
            runs.push((c as u16) << 8 | len as u16);
            left -= len;
        }
    }
    f.runs.clear();
    f.counts = [0; 256];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut n = 0usize;
    let mut open = (0u8, 0u32);
    for &s in &b.syms {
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
            f.counts[c as usize] += run;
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
        close(open, &mut f.runs);
        open = (c, 1);
        f.counts[c as usize] += 1;
        n += 1;
    }
    close(open, &mut f.runs);
    Ok(n)
}

/// Real maximal-run consumer matching `src/runs/fold.rs` + `OpenCells::FoldSink` workload:
/// receives maximal `(byte, total)` runs with zero 127-cutting and zero `Vec<u16>` run array,
/// accumulating exact `counts[256]`, `n_maximal_runs`, `n_capped_records` (for OpenCells cap),
/// and a compact `packed: Vec<u32>` (`(c << 24) | total`) mimicking `OutQ16` / maximal-run intake.
pub struct MaximalFoldSink {
    pub counts: [u32; 256],
    pub packed: Vec<u32>,
    pub total_rows: usize,
    pub capped_records: usize,
    open_c: u8,
    open_len: u32,
}

impl Default for MaximalFoldSink {
    fn default() -> Self {
        Self {
            counts: [0; 256],
            packed: Vec::new(),
            total_rows: 0,
            capped_records: 0,
            open_c: 0,
            open_len: 0,
        }
    }
}

impl MaximalFoldSink {
    pub fn reset(&mut self, cap_hint: usize) {
        self.counts = [0; 256];
        self.packed.clear();
        self.packed.reserve(cap_hint);
        self.total_rows = 0;
        self.capped_records = 0;
        self.open_c = 0;
        self.open_len = 0;
    }

    #[inline(always)]
    pub fn push_run(&mut self, c: u8, total: u32) {
        self.counts[c as usize] += total;
        self.total_rows += total as usize;
        self.capped_records += if total <= CAP {
            1
        } else {
            total.div_ceil(CAP) as usize
        };
        if self.open_len == 0 {
            self.open_c = c;
            self.open_len = total;
        } else if self.open_c == c {
            self.open_len += total;
        } else {
            self.packed.push(((self.open_c as u32) << 24) | self.open_len);
            self.open_c = c;
            self.open_len = total;
        }
    }

    #[inline(always)]
    pub fn finish(&mut self) {
        if self.open_len != 0 {
            self.packed.push(((self.open_c as u32) << 24) | self.open_len);
            self.open_len = 0;
        }
    }

    /// Reference maximal runs from `FrontOut` (merging adjacent same-byte runs).
    pub fn from_front_out(&mut self, f: &FrontOut) {
        self.reset(f.runs.len());
        for &rec in &f.runs {
            let c = (rec >> 8) as u8;
            let len = (rec & 0xff) as u32;
            self.push_run(c, len);
        }
        self.finish();
    }
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }

    /// Exact copy of `src/runs.rs::second`.
    /// # Safety
    /// AVX2; `tail` is 64-byte aligned with 224 initialized bytes; `t < 224`.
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

    /// Single MTF step for `s >= 2` using `STEP16` (`s < 17`), `STEPS_HI16` (`17..33`), or `second()`.
    #[inline(always)]
    unsafe fn step_one_fast(
        s: usize,
        f0: &mut __m128i,
        f1: &mut __m128i,
        tail: *mut u8,
        idx: __m256i,
        step16: *const Mask16,
        steps_hi: *const Step32,
    ) -> u64 {
        if s < 17 {
            let m = _mm_load_si128((*step16.add(s - 1)).0.as_ptr() as *const __m128i);
            *f0 = _mm_shuffle_epi8(*f0, m);
        } else if s < 33 {
            let t = steps_hi.add(s - 17);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
            let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(*f0, a), _mm_shuffle_epi8(*f1, b));
            *f1 = _mm_or_si128(_mm_shuffle_epi8(*f1, c), _mm_shuffle_epi8(*f0, d));
            *f0 = nf0;
        } else {
            let v = second(tail, (s - 1).min(255) - 32, *f1, idx);
            *f1 = _mm_alignr_epi8::<15>(*f1, *f0);
            *f0 = _mm_or_si128(_mm_slli_si128::<1>(*f0), _mm_cvtsi32_si128(v as i32));
        }
        _mm_cvtsi128_si32(*f0) as u8 as u64
    }

    /// Build 64-symbol `(l64, o64, eob_pos)` from 64 `u16` symbols at `p0`.
    #[inline(always)]
    unsafe fn classify64_u16(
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

    /// Build 64-symbol `(l64, o64)` from 64 compact `u8` symbols at `p0` (2 AVX2 loads!).
    /// `eob` is known at `len` (already stripped by scanner), so no `ve` compare needed!
    #[inline(always)]
    unsafe fn classify64_u8(p0: *const u8, v0: __m256i, v1: __m256i) -> (u64, u64) {
        let a = _mm256_loadu_si256(p0 as *const __m256i);
        let b = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        // `s <= 1` iff `(s & 0xFE) == 0` -> use `_mm256_andnot_si256(v1, a) == 0`
        let ra0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, v0)) as u32 as u64;
        let ra1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(b, v0)) as u32 as u64;
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, a), v0)) as u32
            as u64;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, b), v0)) as u32
            as u64;
        let run64 = r0 | (r1 << 32);
        let runa64 = ra0 | (ra1 << 32);
        (!run64, !runa64)
    }

    /// `C1_samebin_ctrl`: verbatim copy of `src/runs.rs::front_avx2` inside the probe crate.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_c1_ctrl(b: &Symbols, f: &mut FrontOut) -> Option<usize> {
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
            let (l64, o64, eob_t) = classify64_u16(sp.add(wi * 64), v0, ve);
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

        let s2u = &b.seq_to_unseq;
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
        Some(n as usize)
    }

    /// `V2b_twopass_pair16`: 2-pass bitmap control + `PAIR16` + `STEP16` (isolates compound MTF
    /// from single-pass register-bitmap elimination).
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_v2b_twopass_pair16(b: &Symbols, f: &mut FrontOut) -> Option<usize> {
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
            let (l64, o64, eob_t) = classify64_u16(sp.add(wi * 64), v0, ve);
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

        let s2u = &b.seq_to_unseq;
        let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();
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
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    if (s1 | s2) < 17 {
                        w &= w - 1;
                        let pm = _mm_load_si128(
                            (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, pm);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        let c1 = ((pair >> 8) & 0xff) as u64;
                        let c2 = (pair & 0xff) as u64;
                        emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        if w != 0 {
                            let t3 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            tz = t3;
                        } else {
                            let q = wi * 64 + t2;
                            let next = seek!();
                            let q2 = next.map_or(end, |t| wi * 64 + t);
                            if q2 - q > 22 {
                                return None;
                            }
                            emit!(c2, count!(q, q2), q2 - q);
                            match next {
                                Some(t) => {
                                    (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64))
                                }
                                None => break,
                            }
                        }
                        continue;
                    }
                    // Unpaired step on s1
                    w &= w - 1;
                    let c1 = step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi);
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                } else {
                    let s1 = *spw.add(tz) as usize;
                    let c1 = step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi);
                    let q = wi * 64 + tz;
                    let next = seek!();
                    let q2 = next.map_or(end, |t| wi * 64 + t);
                    if q2 - q > 22 {
                        return None;
                    }
                    emit!(c1, count!(q, q2), q2 - q);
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
        Some(n as usize)
    }

    /// Unified single-pass 64-symbol register-bitmap `runs::front` engine parameterized by
    /// `MODE`:
    /// - `MODE = 1` (`V1_onepass_step16`): single-move `STEP16` `f1`-bypass
    /// - `MODE = 2` (`V2_pair16`): compound `PAIR16` + `STEP16`
    /// - `MODE = 3` (`V3_triple8_pair16`): compound `TRIPLE8` + `PAIR16` + `STEP16`
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_onepass_u16<const MODE: u8>(b: &Symbols, f: &mut FrontOut) -> Option<usize> {
        let syms = &b.syms;
        let m = syms.len();
        let sp = syms.as_ptr();
        if b.max_len >= 1 << 31 || m >= 1 << 24 {
            return None;
        }
        let s2u = &b.seq_to_unseq;
        let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let triple8 = TRIPLE8.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();

        let mut slack = b.max_len / CAP as usize + 1;
        f.runs.clear();
        f.runs.reserve(m + slack + 2);
        let out0 = f.runs.as_mut_ptr();
        let mut out = out0;
        let mut cnt = [0u32; 256];
        let mut big = 0u64;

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

        let v0 = _mm256_setzero_si256();
        let ve = _mm256_set1_epi16(b.eob as i16);

        // Cross-chunk carry state: before the first literal, `open_bias == 1` (opening run).
        let mut open_c: u64 = *s2u.as_ptr() as u64;
        let mut open_bias: u64 = 1;
        let mut run_bits: u64 = 0;
        let mut run_digits: u32 = 0;

        let mut wi = 0usize;
        let n64 = m >> 6;
        let mut found_eob = false;

        while wi <= n64 {
            let chunk_start = wi * 64;
            if chunk_start >= m {
                break;
            }
            let spw = sp.add(chunk_start);
            let (l64, o64, eob_t, chunk_len) = if wi < n64 {
                let (l, o, e) = classify64_u16(spw, v0, ve);
                (l, o, e, 64usize)
            } else {
                let rem = m - chunk_start;
                let (mut l, mut o) = (0u64, 0u64);
                let mut e = None;
                for t in 0..rem {
                    let s = *spw.add(t);
                    o |= ((s != 0) as u64) << t;
                    if s > 1 {
                        if s == b.eob {
                            e = Some(t);
                            break;
                        }
                        l |= 1u64 << t;
                    }
                }
                (l, o, e, rem)
            };
            wi += 1;

            if l64 == 0 {
                if let Some(et) = eob_t {
                    let d = run_digits + et as u32;
                    if d > 21 {
                        return None;
                    }
                    let total =
                        ((1u64 << d) | run_bits | (_bzhi_u64(o64, et as u32) << run_digits))
                            - open_bias;
                    if total > 0 {
                        if total > CAP as u64 {
                            long!(open_c, total);
                        } else {
                            emit!(open_c, total, d + 1);
                        }
                    }
                    found_eob = true;
                    break;
                }
                let d = run_digits + chunk_len as u32;
                if d > 21 {
                    return None;
                }
                run_bits |= _bzhi_u64(o64, chunk_len as u32) << run_digits;
                run_digits = d;
                continue;
            }

            // Close the carried-over run at the first literal `tz0`.
            let tz0 = l64.trailing_zeros() as usize;
            let d0 = run_digits + tz0 as u32;
            if d0 > 21 {
                return None;
            }
            let prev_total =
                ((1u64 << d0) | run_bits | (_bzhi_u64(o64, tz0 as u32) << run_digits)) - open_bias;
            if prev_total > 0 {
                if prev_total > CAP as u64 {
                    long!(open_c, prev_total);
                } else {
                    emit!(open_c, prev_total, d0 + 1);
                }
            }
            open_bias = 0;

            let after = o64 >> 1;
            let mut w = l64 & (l64 - 1);
            let mut tz = tz0;

            // Process all literals inside this 64-symbol register word.
            loop {
                if MODE == 3 && w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let w2 = w & (w - 1);
                    if w2 != 0 {
                        let t3 = w2.trailing_zeros() as usize;
                        let s1 = *spw.add(tz) as usize;
                        let s2 = *spw.add(t2) as usize;
                        let s3 = *spw.add(t3) as usize;
                        if (s1 | s2 | s3) < 9 {
                            w = w2 & (w2 - 1);
                            let idx3 = ((s1 - 1) << 6) | ((s2 - 1) << 3) | (s3 - 1);
                            let tm = _mm_load_si128((*triple8.add(idx3)).0.as_ptr() as *const __m128i);
                            f0 = _mm_shuffle_epi8(f0, tm);
                            let packed = _mm_cvtsi128_si32(f0) as u32;
                            let c3 = (packed & 0xff) as u64;
                            let c2 = ((packed >> 8) & 0xff) as u64;
                            let c1 = if s3 == 2 {
                                c3
                            } else {
                                ((packed >> 16) & 0xff) as u64
                            };
                            emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            if w != 0 {
                                let t4 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                emit!(c3, _bzhi_u64(after, t4 as u32) >> t3, t4 - t3);
                                tz = t4;
                                continue;
                            } else {
                                open_c = c3;
                                tz = t3;
                                break;
                            }
                        }
                    }
                }
                if MODE >= 2 && w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    if (s1 | s2) < 17 {
                        w &= w - 1;
                        let pm = _mm_load_si128(
                            (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, pm);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        let c1 = ((pair >> 8) & 0xff) as u64;
                        let c2 = (pair & 0xff) as u64;
                        emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        if w != 0 {
                            let t3 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            tz = t3;
                            continue;
                        } else {
                            open_c = c2;
                            tz = t2;
                            break;
                        }
                    }
                }
                let s1 = *spw.add(tz) as usize;
                let c1 = step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi);
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                } else {
                    open_c = c1;
                    break;
                }
            }

            if let Some(et) = eob_t {
                // `tz < et` because `l64` has only bits `< et`.
                if et - tz > 22 {
                    return None;
                }
                emit!(open_c, _bzhi_u64(after, et as u32) >> tz, et - tz);
                found_eob = true;
                break;
            }
            let rem_digits = (chunk_len - 1 - tz) as u32;
            if rem_digits > 21 {
                return None;
            }
            run_digits = rem_digits;
            run_bits = if tz + 1 >= 64 {
                0
            } else {
                _bzhi_u64(o64 >> (tz + 1), rem_digits)
            };
        }

        if !found_eob {
            return None;
        }
        let n: u64 = cnt.iter().map(|&x| x as u64).sum();
        if n > b.max_len as u64 {
            return None;
        }
        f.runs.set_len(out.offset_from(out0) as usize);
        f.counts = cnt;
        Some(n as usize)
    }

    /// Extract final 256-byte permutation `pi` from `(f0, f1, tail)`.
    #[inline(always)]
    unsafe fn extract_perm(f0: __m128i, f1: __m128i, tail: *const u8) -> [u8; 256] {
        let mut pi = [0u8; 256];
        _mm_storeu_si128(pi.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(pi.as_mut_ptr().add(16) as *mut __m128i, f1);
        std::ptr::copy_nonoverlapping(tail, pi.as_mut_ptr().add(32), 224);
        pi
    }

    /// Run a single half-slice `[start..end)` of `syms` starting on a literal boundary (`start == 0`
    /// or `syms[start] >= 2`, `start < end`) with initial alphabet `init_s2u`, using `PAIR16`+`STEP16`.
    /// Returns `(n_written_runs, total_rows, final_perm)` or `None` on bailout.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn run_slice_pair16(
        syms: &[u16],
        init_s2u: &[u8; 256],
        is_first_half: bool,
        max_len: usize,
        out_vec: &mut Vec<u16>,
        counts: &mut [u32; 256],
    ) -> Option<(usize, [u8; 256])> {
        let m = syms.len();
        let sp = syms.as_ptr();
        let mut f0 = _mm_loadu_si128(init_s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(init_s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(init_s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();

        let mut slack = max_len / CAP as usize + 2;
        out_vec.clear();
        out_vec.reserve(m + slack + 2);
        let out0 = out_vec.as_mut_ptr();
        let mut out = out0;
        let mut cnt = [0u32; 256];
        let mut big = 0u64;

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

        let v0 = _mm256_setzero_si256();
        let mut open_c: u64 = init_s2u[0] as u64;
        let mut open_bias: u64 = 1;
        let mut run_bits: u64 = 0;
        let mut run_digits: u32 = 0;

        let n64 = m >> 6;
        let mut wi = 0usize;
        macro_rules! bits {
            ($x:expr, $y:expr) => {
                _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                    as u32
            };
        }
        while wi <= n64 {
            let chunk_start = wi * 64;
            if chunk_start >= m {
                break;
            }
            let spw = sp.add(chunk_start);
            let (l64, o64, chunk_len) = if wi < n64 {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let y0 = _mm256_loadu_si256(spw.add(16) as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let y1 = _mm256_loadu_si256(spw.add(48) as *const __m256i);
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
                (
                    !((r0 as u64) | ((r1 as u64) << 32)),
                    !((a0 as u64) | ((a1 as u64) << 32)),
                    64usize,
                )
            } else {
                let rem = m - chunk_start;
                let (mut l, mut o) = (0u64, 0u64);
                for t in 0..rem {
                    let s = *spw.add(t);
                    o |= ((s != 0) as u64) << t;
                    if s > 1 {
                        l |= 1u64 << t;
                    }
                }
                (l, o, rem)
            };
            wi += 1;

            if l64 == 0 {
                let d = run_digits + chunk_len as u32;
                if d > 21 {
                    return None;
                }
                run_bits |= _bzhi_u64(o64, chunk_len as u32) << run_digits;
                run_digits = d;
                continue;
            }
            let tz0 = l64.trailing_zeros() as usize;
            let d0 = run_digits + tz0 as u32;
            if d0 > 21 {
                return None;
            }
            if is_first_half || open_bias == 0 {
                let prev_total =
                    ((1u64 << d0) | run_bits | (_bzhi_u64(o64, tz0 as u32) << run_digits))
                        - open_bias;
                if prev_total > 0 {
                    if prev_total > CAP as u64 {
                        long!(open_c, prev_total);
                    } else {
                        emit!(open_c, prev_total, d0 + 1);
                    }
                }
            }
            open_bias = 0;

            let after = o64 >> 1;
            let mut w = l64 & (l64 - 1);
            let mut tz = tz0;
            loop {
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    if (s1 | s2) < 17 {
                        w &= w - 1;
                        let pm = _mm_load_si128(
                            (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, pm);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        let c1 = ((pair >> 8) & 0xff) as u64;
                        let c2 = (pair & 0xff) as u64;
                        emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        if w != 0 {
                            let t3 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            tz = t3;
                            continue;
                        } else {
                            open_c = c2;
                            tz = t2;
                            break;
                        }
                    }
                    w &= w - 1;
                    let c1 = step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi);
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                } else {
                    let s1 = *spw.add(tz) as usize;
                    open_c = step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi);
                    break;
                }
            }
            let rem_digits = (chunk_len - 1 - tz) as u32;
            if rem_digits > 21 {
                return None;
            }
            run_digits = rem_digits;
            run_bits = if tz + 1 >= 64 {
                0
            } else {
                _bzhi_u64(o64 >> (tz + 1), rem_digits)
            };
        }

        // Flush final open run at end of slice.
        if run_digits > 21 {
            return None;
        }
        let final_total = ((1u64 << run_digits) | run_bits) - open_bias;
        if final_total > 0 {
            if final_total > CAP as u64 {
                long!(open_c, final_total);
            } else {
                emit!(open_c, final_total, run_digits + 1);
            }
        }
        let n: u64 = cnt.iter().map(|&x| x as u64).sum();
        if n > max_len as u64 {
            return None;
        }
        out_vec.set_len(out.offset_from(out0) as usize);
        *counts = cnt;
        let pi = extract_perm(f0, f1, tail);
        Some((n as usize, pi))
    }

    /// Find exact `end` (EOB position) and a literal split point `mid` near `end / 2`.
    #[inline]
    fn find_eob_and_mid(syms: &[u16], eob: u16) -> Option<(usize, Option<usize>)> {
        // Fast scan for EOB from end (in valid decoded blocks, EOB is the last symbol!)
        let end = if syms.last() == Some(&eob) && !syms[..syms.len() - 1].contains(&eob) {
            syms.len() - 1
        } else {
            syms.iter().position(|&s| s == eob)?
        };
        if end < 2048 {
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

    /// Clean, zero-bug `V4_twochain_1t` (interleaved 2-chain equivariant `PAIR16` on 1 core)
    /// + exact `π_A` rename pass.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_v4_twochain_1t_clean(b: &Symbols, f: &mut FrontOut) -> Option<usize> {
        let syms = &b.syms;
        if b.max_len >= 1 << 31 || syms.len() >= 1 << 24 {
            return None;
        }
        let (end, opt_mid) = find_eob_and_mid(syms, b.eob)?;
        let Some(mid) = opt_mid else {
            return front_onepass_u16::<2>(b, f);
        };

        let sa = &syms[..mid];
        let sb = &syms[mid..end];
        let mut cnt_a = [0u32; 256];
        let mut cnt_b = [0u32; 256];
        let id_s2u: [u8; 256] = std::array::from_fn(|i| i as u8);

        let mut f0a = _mm_loadu_si128(b.seq_to_unseq.as_ptr() as *const __m128i);
        let mut f1a = _mm_loadu_si128(b.seq_to_unseq.as_ptr().add(16) as *const __m128i);
        let mut f0b = _mm_loadu_si128(id_s2u.as_ptr() as *const __m128i);
        let mut f1b = _mm_loadu_si128(id_s2u.as_ptr().add(16) as *const __m128i);
        let mut rows_a = MaybeUninit::<AlignedRows>::uninit();
        let mut rows_b = MaybeUninit::<AlignedRows>::uninit();
        let tail_a = rows_a.as_mut_ptr() as *mut u8;
        let tail_b = rows_b.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(b.seq_to_unseq.as_ptr().add(32), tail_a, 224);
        std::ptr::copy_nonoverlapping(id_s2u.as_ptr().add(32), tail_b, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();

        let slack_init = b.max_len / CAP as usize + 2;
        f.runs.clear();
        f.runs.reserve(end + slack_init + 4);
        f.aux_runs.clear();
        f.aux_runs.reserve(sb.len() + slack_init + 2);
        let out_a0 = f.runs.as_mut_ptr();
        let mut out_a = out_a0;
        let out_b0 = f.aux_runs.as_mut_ptr();
        let mut out_b = out_b0;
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

        let v0 = _mm256_setzero_si256();
        let n64_a = sa.len() >> 6;
        let n64_b = sb.len() >> 6;
        let n64_both = n64_a.min(n64_b);

        let mut open_ca = b.seq_to_unseq[0] as u64;
        let mut bias_a = 1u64;
        let mut rbits_a = 0u64;
        let mut rdig_a = 0u32;

        let mut open_cb = 0u64;
        let mut bias_b = 1u64;
        let mut rbits_b = 0u64;
        let mut rdig_b = 0u32;

        macro_rules! bits {
            ($x:expr, $y:expr) => {
                _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                    as u32
            };
        }
        macro_rules! cls64 {
            ($ptr:expr) => {{
                let x0 = _mm256_loadu_si256($ptr as *const __m256i);
                let y0 = _mm256_loadu_si256($ptr.add(16) as *const __m256i);
                let x1 = _mm256_loadu_si256($ptr.add(32) as *const __m256i);
                let y1 = _mm256_loadu_si256($ptr.add(48) as *const __m256i);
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
                (
                    !((r0 as u64) | ((r1 as u64) << 32)),
                    !((a0 as u64) | ((a1 as u64) << 32)),
                )
            }};
        }

        // Helper macro to drain remaining literals of one chain inside a 64-symbol word
        // starting at pending literal `tz` (unstepped) with remaining mask `w`.
        macro_rules! drain_one {
            ($sp:expr, $after:expr, $tz:ident, $w:ident, $open_c:ident, $f0:ident, $f1:ident, $tail:expr, $out:ident, $cnt:ident, $slack:ident, $big:ident) => {{
                loop {
                    if $w != 0 {
                        let t2 = $w.trailing_zeros() as usize;
                        let s1 = *$sp.add($tz) as usize;
                        let s2 = *$sp.add(t2) as usize;
                        if (s1 | s2) < 17 {
                            $w &= $w - 1;
                            let pm = _mm_load_si128(
                                (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr()
                                    as *const __m128i,
                            );
                            $f0 = _mm_shuffle_epi8($f0, pm);
                            let pair = _mm_cvtsi128_si32($f0) as u32;
                            emit_ch!(
                                $out,
                                $cnt,
                                $slack,
                                $big,
                                ((pair >> 8) & 0xff) as u64,
                                _bzhi_u64($after, t2 as u32) >> $tz,
                                t2 - $tz
                            );
                            let c2 = (pair & 0xff) as u64;
                            if $w != 0 {
                                let t3 = $w.trailing_zeros() as usize;
                                $w &= $w - 1;
                                emit_ch!(
                                    $out,
                                    $cnt,
                                    $slack,
                                    $big,
                                    c2,
                                    _bzhi_u64($after, t3 as u32) >> t2,
                                    t3 - t2
                                );
                                $tz = t3;
                                continue;
                            } else {
                                $open_c = c2;
                                $tz = t2;
                                break;
                            }
                        }
                        $w &= $w - 1;
                        let c1 = step_one_fast(s1, &mut $f0, &mut $f1, $tail, idx, step16, steps_hi);
                        emit_ch!(
                            $out,
                            $cnt,
                            $slack,
                            $big,
                            c1,
                            _bzhi_u64($after, t2 as u32) >> $tz,
                            t2 - $tz
                        );
                        $tz = t2;
                    } else {
                        let s1 = *$sp.add($tz) as usize;
                        $open_c =
                            step_one_fast(s1, &mut $f0, &mut $f1, $tail, idx, step16, steps_hi);
                        break;
                    }
                }
            }};
        }

        for wi in 0..n64_both {
            let spa = sa.as_ptr().add(wi * 64);
            let spb = sb.as_ptr().add(wi * 64);
            let (la, oa) = cls64!(spa);
            let (lb, ob) = cls64!(spb);
            if la == 0 || lb == 0 {
                return None;
            }
            let tza0 = la.trailing_zeros() as usize;
            let da0 = rdig_a + tza0 as u32;
            if da0 > 21 {
                return None;
            }
            let prev_a = ((1u64 << da0) | rbits_a | (_bzhi_u64(oa, tza0 as u32) << rdig_a)) - bias_a;
            if prev_a > 0 {
                emit_ch!(out_a, cnt_a, slack_a, big_a, open_ca, prev_a, da0 + 1);
            }
            bias_a = 0;

            let tzb0 = lb.trailing_zeros() as usize;
            let db0 = rdig_b + tzb0 as u32;
            if db0 > 21 {
                return None;
            }
            if bias_b == 0 {
                let prev_b = (1u64 << db0) | rbits_b | (_bzhi_u64(ob, tzb0 as u32) << rdig_b);
                emit_ch!(out_b, cnt_b, slack_b, big_b, open_cb, prev_b, db0 + 1);
            }
            bias_b = 0;

            let after_a = oa >> 1;
            let after_b = ob >> 1;
            let mut wa = la & (la - 1);
            let mut wb = lb & (lb - 1);
            let mut tza = tza0;
            let mut tzb = tzb0;
            let mut done_a = false;
            let mut done_b = false;

            while wa != 0 && wb != 0 {
                let ta2 = wa.trailing_zeros() as usize;
                let tb2 = wb.trailing_zeros() as usize;
                let sa1 = *spa.add(tza) as usize;
                let sa2 = *spa.add(ta2) as usize;
                let sb1 = *spb.add(tzb) as usize;
                let sb2 = *spb.add(tb2) as usize;
                if (sa1 | sa2 | sb1 | sb2) < 17 {
                    wa &= wa - 1;
                    wb &= wb - 1;
                    let pma = _mm_load_si128(
                        (*pair16.add(((sa1 - 1) << 4) | (sa2 - 1))).0.as_ptr() as *const __m128i,
                    );
                    let pmb = _mm_load_si128(
                        (*pair16.add(((sb1 - 1) << 4) | (sb2 - 1))).0.as_ptr() as *const __m128i,
                    );
                    f0a = _mm_shuffle_epi8(f0a, pma);
                    f0b = _mm_shuffle_epi8(f0b, pmb);
                    let pa = _mm_cvtsi128_si32(f0a) as u32;
                    let pb = _mm_cvtsi128_si32(f0b) as u32;
                    emit_ch!(
                        out_a,
                        cnt_a,
                        slack_a,
                        big_a,
                        ((pa >> 8) & 0xff) as u64,
                        _bzhi_u64(after_a, ta2 as u32) >> tza,
                        ta2 - tza
                    );
                    emit_ch!(
                        out_b,
                        cnt_b,
                        slack_b,
                        big_b,
                        ((pb >> 8) & 0xff) as u64,
                        _bzhi_u64(after_b, tb2 as u32) >> tzb,
                        tb2 - tzb
                    );
                    let ca2 = (pa & 0xff) as u64;
                    let cb2 = (pb & 0xff) as u64;
                    if wa != 0 {
                        let ta3 = wa.trailing_zeros() as usize;
                        wa &= wa - 1;
                        emit_ch!(
                            out_a,
                            cnt_a,
                            slack_a,
                            big_a,
                            ca2,
                            _bzhi_u64(after_a, ta3 as u32) >> ta2,
                            ta3 - ta2
                        );
                        tza = ta3;
                    } else {
                        open_ca = ca2;
                        tza = ta2;
                        done_a = true;
                    }
                    if wb != 0 {
                        let tb3 = wb.trailing_zeros() as usize;
                        wb &= wb - 1;
                        emit_ch!(
                            out_b,
                            cnt_b,
                            slack_b,
                            big_b,
                            cb2,
                            _bzhi_u64(after_b, tb3 as u32) >> tb2,
                            tb3 - tb2
                        );
                        tzb = tb3;
                    } else {
                        open_cb = cb2;
                        tzb = tb2;
                        done_b = true;
                    }
                    if done_a || done_b {
                        break;
                    }
                } else {
                    wa &= wa - 1;
                    wb &= wb - 1;
                    let ca1 = step_one_fast(sa1, &mut f0a, &mut f1a, tail_a, idx, step16, steps_hi);
                    let cb1 = step_one_fast(sb1, &mut f0b, &mut f1b, tail_b, idx, step16, steps_hi);
                    emit_ch!(
                        out_a,
                        cnt_a,
                        slack_a,
                        big_a,
                        ca1,
                        _bzhi_u64(after_a, ta2 as u32) >> tza,
                        ta2 - tza
                    );
                    emit_ch!(
                        out_b,
                        cnt_b,
                        slack_b,
                        big_b,
                        cb1,
                        _bzhi_u64(after_b, tb2 as u32) >> tzb,
                        tb2 - tzb
                    );
                    tza = ta2;
                    tzb = tb2;
                }
            }
            if !done_a {
                drain_one!(
                    spa, after_a, tza, wa, open_ca, f0a, f1a, tail_a, out_a, cnt_a, slack_a, big_a
                );
            }
            if !done_b {
                drain_one!(
                    spb, after_b, tzb, wb, open_cb, f0b, f1b, tail_b, out_b, cnt_b, slack_b, big_b
                );
            }
            rdig_a = (63 - tza) as u32;
            if rdig_a > 21 {
                return None;
            }
            rbits_a = if tza == 63 { 0 } else { _bzhi_u64(oa >> (tza + 1), rdig_a) };

            rdig_b = (63 - tzb) as u32;
            if rdig_b > 21 {
                return None;
            }
            rbits_b = if tzb == 63 { 0 } else { _bzhi_u64(ob >> (tzb + 1), rdig_b) };
        }

        // Finish remaining tail chunks of A and B cleanly (<= 1 full chunk + partial tail each).
        macro_rules! finish_tail {
            ($slice:expr, $start_wi:expr, $is_first:expr, $open_c:ident, $bias:ident, $rbits:ident, $rdig:ident, $f0:ident, $f1:ident, $tail:expr, $out:ident, $cnt:ident, $slack:ident, $big:ident) => {{
                let sl = $slice;
                let m_sl = sl.len();
                let mut wi = $start_wi;
                while wi * 64 < m_sl {
                    let spw = sl.as_ptr().add(wi * 64);
                    let rem = (m_sl - wi * 64).min(64);
                    let (mut l, mut o) = (0u64, 0u64);
                    for t in 0..rem {
                        let s = *spw.add(t);
                        o |= ((s != 0) as u64) << t;
                        if s > 1 {
                            l |= 1u64 << t;
                        }
                    }
                    wi += 1;
                    if l == 0 {
                        let d = $rdig + rem as u32;
                        if d > 21 {
                            return None;
                        }
                        $rbits |= _bzhi_u64(o, rem as u32) << $rdig;
                        $rdig = d;
                        continue;
                    }
                    let tz0 = l.trailing_zeros() as usize;
                    let d0 = $rdig + tz0 as u32;
                    if d0 > 21 {
                        return None;
                    }
                    if $is_first || $bias == 0 {
                        let pt = ((1u64 << d0) | $rbits | (_bzhi_u64(o, tz0 as u32) << $rdig)) - $bias;
                        if pt > 0 {
                            emit_ch!($out, $cnt, $slack, $big, $open_c, pt, d0 + 1);
                        }
                    }
                    $bias = 0;
                    let after = o >> 1;
                    let mut w = l & (l - 1);
                    let mut tz = tz0;
                    drain_one!(spw, after, tz, w, $open_c, $f0, $f1, $tail, $out, $cnt, $slack, $big);
                    $rdig = (rem - 1 - tz) as u32;
                    if $rdig > 21 {
                        return None;
                    }
                    $rbits = if tz + 1 >= 64 {
                        0
                    } else {
                        _bzhi_u64(o >> (tz + 1), $rdig)
                    };
                }
                if $rdig > 21 {
                    return None;
                }
                let ft = ((1u64 << $rdig) | $rbits) - $bias;
                if ft > 0 {
                    emit_ch!($out, $cnt, $slack, $big, $open_c, ft, $rdig + 1);
                }
            }};
        }

        finish_tail!(
            sa, n64_both, true, open_ca, bias_a, rbits_a, rdig_a, f0a, f1a, tail_a, out_a, cnt_a,
            slack_a, big_a
        );
        finish_tail!(
            sb, n64_both, false, open_cb, bias_b, rbits_b, rdig_b, f0b, f1b, tail_b, out_b, cnt_b,
            slack_b, big_b
        );

        let len_a = out_a.offset_from(out_a0) as usize;
        let len_b = out_b.offset_from(out_b0) as usize;
        f.runs.set_len(len_a);
        f.aux_runs.set_len(len_b);

        // Exact equivariant reconciliation: rename Chain B through Chain A's final permutation π_A!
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
        Some(n as usize)
    }

    /// `V5_twochain_2t`: 2-thread parallel equivariant `PAIR16` (`std::thread::scope`) +
    /// exact `π_A` rename pass (charged in full).
    pub fn front_v5_twochain_2t(b: &Symbols, f: &mut FrontOut) -> Option<usize> {
        let syms = &b.syms;
        if b.max_len >= 1 << 31 || syms.len() >= 1 << 24 {
            return None;
        }
        let (end, opt_mid) = find_eob_and_mid(syms, b.eob)?;
        let Some(mid) = opt_mid else {
            return unsafe { front_onepass_u16::<2>(b, f) };
        };
        let sa = &syms[..mid];
        let sb = &syms[mid..end];
        let s2u = &b.seq_to_unseq;
        let id_s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
        let max_len = b.max_len;
        let mut cnt_a = [0u32; 256];
        let mut cnt_b = [0u32; 256];
        let runs_a = &mut f.runs;
        let runs_b = &mut f.aux_runs;

        let (res_a, res_b) = std::thread::scope(|s| {
            let hb = s.spawn(|| unsafe {
                run_slice_pair16(sb, &id_s2u, false, max_len, runs_b, &mut cnt_b)
            });
            let ra = unsafe { run_slice_pair16(sa, s2u, true, max_len, runs_a, &mut cnt_a) };
            let rb = hb.join().unwrap();
            (ra, rb)
        });
        let (na, pi_a) = res_a?;
        let (nb, _) = res_b?;
        if na + nb > max_len {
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

    /// Stage B compact `u8+pos256` single-pass front:
    /// - `MODE = 0` (`U0_u8_ctrl`): `STEPS32` (isolates `u8` bandwidth gain)
    /// - `MODE = 2` (`U2_u8_pair16`): `PAIR16` + `STEP16`
    /// - `MODE = 3` (`U3_u8_triple8`): `TRIPLE8` + `PAIR16` + `STEP16`
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn front_onepass_u8<const MODE: u8>(u: &SymU8, f: &mut FrontOut) -> Option<usize> {
        let m = u.len;
        let sp = u.bytes.as_ptr();
        if u.max_len >= 1 << 31 || m >= 1 << 24 {
            return None;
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
        let steps32 = STEPS32.as_ptr();
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let triple8 = TRIPLE8.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();
        let has_patches = !u.pos256.is_empty();
        let mut patch_idx = 0usize;

        let mut slack = u.max_len / CAP as usize + 1;
        f.runs.clear();
        f.runs.reserve(m + slack + 2);
        let out0 = f.runs.as_mut_ptr();
        let mut out = out0;
        let mut cnt = [0u32; 256];
        let mut big = 0u64;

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
        macro_rules! step_u8 {
            ($s_raw:expr, $abs_pos:expr) => {{
                let mut s = $s_raw as usize;
                if has_patches && s == 255 {
                    while patch_idx < u.pos256.len() && (u.pos256[patch_idx] as usize) < $abs_pos {
                        patch_idx += 1;
                    }
                    if patch_idx < u.pos256.len() && (u.pos256[patch_idx] as usize) == $abs_pos {
                        s = 256;
                        patch_idx += 1;
                    }
                }
                if MODE == 0 {
                    if s < 33 {
                        let t = steps32.add(s - 1);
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
                    _mm_cvtsi128_si32(f0) as u8 as u64
                } else {
                    step_one_fast(s, &mut f0, &mut f1, tail, idx, step16, steps_hi)
                }
            }};
        }

        let v0 = _mm256_setzero_si256();
        let v1 = _mm256_set1_epi8(1);
        let mut open_c = *s2u.as_ptr() as u64;
        let mut open_bias = 1u64;
        let mut run_bits = 0u64;
        let mut run_digits = 0u32;

        let n64 = m >> 6;
        let mut wi = 0usize;
        while wi <= n64 {
            let chunk_start = wi * 64;
            if chunk_start >= m {
                break;
            }
            let spw = sp.add(chunk_start);
            let (l64, o64, chunk_len) = if wi < n64 {
                let (l, o) = classify64_u8(spw, v0, v1);
                (l, o, 64usize)
            } else {
                let rem = m - chunk_start;
                let (l, o) = classify64_u8(spw, v0, v1);
                let mask = (1u64 << rem) - 1;
                (l & mask, o & mask, rem)
            };
            wi += 1;

            if l64 == 0 {
                let d = run_digits + chunk_len as u32;
                if d > 21 {
                    return None;
                }
                run_bits |= _bzhi_u64(o64, chunk_len as u32) << run_digits;
                run_digits = d;
                continue;
            }
            let tz0 = l64.trailing_zeros() as usize;
            let d0 = run_digits + tz0 as u32;
            if d0 > 21 {
                return None;
            }
            let prev_total =
                ((1u64 << d0) | run_bits | (_bzhi_u64(o64, tz0 as u32) << run_digits)) - open_bias;
            if prev_total > 0 {
                if prev_total > CAP as u64 {
                    long!(open_c, prev_total);
                } else {
                    emit!(open_c, prev_total, d0 + 1);
                }
            }
            open_bias = 0;

            let after = o64 >> 1;
            let mut w = l64 & (l64 - 1);
            let mut tz = tz0;
            loop {
                if MODE == 3 && w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let w2 = w & (w - 1);
                    if w2 != 0 {
                        let t3 = w2.trailing_zeros() as usize;
                        let s1 = *spw.add(tz) as usize;
                        let s2 = *spw.add(t2) as usize;
                        let s3 = *spw.add(t3) as usize;
                        if (s1 | s2 | s3) < 9 {
                            w = w2 & (w2 - 1);
                            let idx3 = ((s1 - 1) << 6) | ((s2 - 1) << 3) | (s3 - 1);
                            let tm =
                                _mm_load_si128((*triple8.add(idx3)).0.as_ptr() as *const __m128i);
                            f0 = _mm_shuffle_epi8(f0, tm);
                            let packed = _mm_cvtsi128_si32(f0) as u32;
                            let c3 = (packed & 0xff) as u64;
                            let c2 = ((packed >> 8) & 0xff) as u64;
                            let c1 = if s3 == 2 {
                                c3
                            } else {
                                ((packed >> 16) & 0xff) as u64
                            };
                            emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            if w != 0 {
                                let t4 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                emit!(c3, _bzhi_u64(after, t4 as u32) >> t3, t4 - t3);
                                tz = t4;
                                continue;
                            } else {
                                open_c = c3;
                                tz = t3;
                                break;
                            }
                        }
                    }
                }
                if MODE >= 2 && w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    if (s1 | s2) < 17 {
                        w &= w - 1;
                        let pm = _mm_load_si128(
                            (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, pm);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        let c1 = ((pair >> 8) & 0xff) as u64;
                        let c2 = (pair & 0xff) as u64;
                        emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        if w != 0 {
                            let t3 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            tz = t3;
                            continue;
                        } else {
                            open_c = c2;
                            tz = t2;
                            break;
                        }
                    }
                }
                let c1 = step_u8!(*spw.add(tz), chunk_start + tz);
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                } else {
                    open_c = c1;
                    break;
                }
            }
            let rem_digits = (chunk_len - 1 - tz) as u32;
            if rem_digits > 21 {
                return None;
            }
            run_digits = rem_digits;
            run_bits = if tz + 1 >= 64 {
                0
            } else {
                _bzhi_u64(o64 >> (tz + 1), rem_digits)
            };
        }
        if run_digits > 21 {
            return None;
        }
        let ft = ((1u64 << run_digits) | run_bits) - open_bias;
        if ft > 0 {
            if ft > CAP as u64 {
                long!(open_c, ft);
            } else {
                emit!(open_c, ft, run_digits + 1);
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

    /// Stage B direct maximal-run `FoldSink` emission (`MODE = 0` `STEPS32` ctrl vs `MODE = 2` `PAIR16`).
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn fold_onepass_u16<const MODE: u8>(
        b: &Symbols,
        sink: &mut MaximalFoldSink,
    ) -> Option<usize> {
        let syms = &b.syms;
        let m = syms.len();
        let sp = syms.as_ptr();
        if b.max_len >= 1 << 31 || m >= 1 << 24 {
            return None;
        }
        sink.reset(m);
        let s2u = &b.seq_to_unseq;
        let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps32 = STEPS32.as_ptr();
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();

        let v0 = _mm256_setzero_si256();
        let ve = _mm256_set1_epi16(b.eob as i16);
        let mut open_c = *s2u.as_ptr() as u64;
        let mut open_bias = 1u64;
        let mut run_bits = 0u64;
        let mut run_digits = 0u32;
        let mut found_eob = false;
        let n64 = m >> 6;
        let mut wi = 0usize;

        macro_rules! push_f {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if $span > 22 || total > b.max_len as u64 {
                    return None;
                }
                sink.push_run(c as u8, total as u32);
            }};
        }

        while wi <= n64 {
            let chunk_start = wi * 64;
            if chunk_start >= m {
                break;
            }
            let spw = sp.add(chunk_start);
            let (l64, o64, eob_t, chunk_len) = if wi < n64 {
                let (l, o, e) = classify64_u16(spw, v0, ve);
                (l, o, e, 64usize)
            } else {
                let rem = m - chunk_start;
                let (mut l, mut o) = (0u64, 0u64);
                let mut e = None;
                for t in 0..rem {
                    let s = *spw.add(t);
                    o |= ((s != 0) as u64) << t;
                    if s > 1 {
                        if s == b.eob {
                            e = Some(t);
                            break;
                        }
                        l |= 1u64 << t;
                    }
                }
                (l, o, e, rem)
            };
            wi += 1;

            if l64 == 0 {
                if let Some(et) = eob_t {
                    let d = run_digits + et as u32;
                    if d > 21 {
                        return None;
                    }
                    let total =
                        ((1u64 << d) | run_bits | (_bzhi_u64(o64, et as u32) << run_digits))
                            - open_bias;
                    if total > 0 {
                        push_f!(open_c, total, d + 1);
                    }
                    found_eob = true;
                    break;
                }
                let d = run_digits + chunk_len as u32;
                if d > 21 {
                    return None;
                }
                run_bits |= _bzhi_u64(o64, chunk_len as u32) << run_digits;
                run_digits = d;
                continue;
            }
            let tz0 = l64.trailing_zeros() as usize;
            let d0 = run_digits + tz0 as u32;
            if d0 > 21 {
                return None;
            }
            let prev_total =
                ((1u64 << d0) | run_bits | (_bzhi_u64(o64, tz0 as u32) << run_digits)) - open_bias;
            if prev_total > 0 {
                push_f!(open_c, prev_total, d0 + 1);
            }
            open_bias = 0;

            let after = o64 >> 1;
            let mut w = l64 & (l64 - 1);
            let mut tz = tz0;
            loop {
                if MODE == 2 && w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    if (s1 | s2) < 17 {
                        w &= w - 1;
                        let pm = _mm_load_si128(
                            (*pair16.add(((s1 - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, pm);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        push_f!(
                            ((pair >> 8) & 0xff) as u64,
                            _bzhi_u64(after, t2 as u32) >> tz,
                            t2 - tz
                        );
                        let c2 = (pair & 0xff) as u64;
                        if w != 0 {
                            let t3 = w.trailing_zeros() as usize;
                            w &= w - 1;
                            push_f!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                            tz = t3;
                            continue;
                        } else {
                            open_c = c2;
                            tz = t2;
                            break;
                        }
                    }
                }
                let s1 = *spw.add(tz) as usize;
                let c1 = if MODE == 0 {
                    if s1 < 33 {
                        let t = steps32.add(s1 - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    } else {
                        let v = second(tail, (s1 - 1).min(255) - 32, f1, idx);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                    _mm_cvtsi128_si32(f0) as u8 as u64
                } else {
                    step_one_fast(s1, &mut f0, &mut f1, tail, idx, step16, steps_hi)
                };
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    push_f!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                } else {
                    open_c = c1;
                    break;
                }
            }
            if let Some(et) = eob_t {
                push_f!(open_c, _bzhi_u64(after, et as u32) >> tz, et - tz);
                found_eob = true;
                break;
            }
            let rem_digits = (chunk_len - 1 - tz) as u32;
            if rem_digits > 21 {
                return None;
            }
            run_digits = rem_digits;
            run_bits = if tz + 1 >= 64 {
                0
            } else {
                _bzhi_u64(o64 >> (tz + 1), rem_digits)
            };
        }
        if !found_eob || sink.total_rows > b.max_len {
            return None;
        }
        sink.finish();
        Some(sink.total_rows)
    }

    /// Stage B `Column`-route `mtf::mtf` with `PAIR16` + `STEP16` (`M2_col_pair16`).
    /// Writes exact `ll: Vec<u8>` and `counts: [u32; 256]`, preserving all error checks.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub unsafe fn mtf_m2_col_pair16(
        b: &Symbols,
        ll: &mut Vec<u8>,
        counts: &mut [u32; 256],
    ) -> Result<usize, ErrorKind> {
        const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;
        let max = b.max_len;
        ll.clear();
        ll.reserve(max);
        *counts = [0; 256];
        let s2u = &b.seq_to_unseq;
        let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
        let mut rows = MaybeUninit::<AlignedRows>::uninit();
        let tail = rows.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let step16 = STEP16.as_ptr();
        let pair16 = PAIR16.as_ptr();
        let steps_hi = STEPS_HI16.as_ptr();
        let syms = &b.syms;
        let m = syms.len();
        let sp = syms.as_ptr();
        let eob = b.eob as usize;
        let out0 = ll.as_mut_ptr();
        let mut n = 0usize;
        let mut i = 0usize;
        let (mut run, mut weight) = (0u32, 1u32);

        while i < m {
            let s = *sp.add(i) as usize;
            if s <= 1 {
                if weight >= MAX_RUN_WEIGHT {
                    return Err(ErrorKind::RunTooLong);
                }
                run += (s as u32 + 1) * weight;
                weight <<= 1;
                i += 1;
                continue;
            }
            if run != 0 {
                let r = run as usize;
                if n + r > max {
                    return Err(ErrorKind::BlockTooLong);
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                counts[c as usize] += run;
                std::ptr::write_bytes(out0.add(n), c, r);
                n += r;
                (run, weight) = (0, 1);
            }
            if s == eob {
                break;
            }
            // Check 2-literal PAIR16 fast path when next symbol is also a hot literal (`2..=16`, != eob)
            if i + 1 < m && n + 2 <= max {
                let s2 = *sp.add(i + 1) as usize;
                if s >= 2 && s2 >= 2 && (s | s2) < 17 && s2 != eob {
                    let pm = _mm_load_si128(
                        (*pair16.add(((s - 1) << 4) | (s2 - 1))).0.as_ptr() as *const __m128i,
                    );
                    f0 = _mm_shuffle_epi8(f0, pm);
                    let pair = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((pair >> 8) & 0xff) as u8;
                    let c2 = (pair & 0xff) as u8;
                    *out0.add(n) = c1;
                    *out0.add(n + 1) = c2;
                    counts[c1 as usize] += 1;
                    counts[c2 as usize] += 1;
                    n += 2;
                    i += 2;
                    continue;
                }
            }
            if n >= max {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = step_one_fast(s, &mut f0, &mut f1, tail, idx, step16, steps_hi) as u8;
            *out0.add(n) = c;
            counts[c as usize] += 1;
            n += 1;
            i += 1;
        }
        if run != 0 {
            let r = run as usize;
            if n + r > max {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            counts[c as usize] += run;
            std::ptr::write_bytes(out0.add(n), c, r);
            n += r;
        }
        ll.set_len(n);
        Ok(n)
    }
}

// Public safe dispatch wrappers with exact scalar fallback.

pub fn run_c1_ctrl(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_c1_ctrl(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v1_onepass_step16(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u16::<1>(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v2_pair16(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u16::<2>(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v2b_twopass_pair16(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_v2b_twopass_pair16(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v3_triple8_pair16(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u16::<3>(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v4_twochain_1t(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_v4_twochain_1t_clean(b, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_v5_twochain_2t(b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = x86::front_v5_twochain_2t(b, f) {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_u0_u8_ctrl(u: &SymU8, b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u8::<0>(u, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_u2_u8_pair16(u: &SymU8, b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u8::<2>(u, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_u3_u8_triple8(u: &SymU8, b: &Symbols, f: &mut FrontOut) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::front_onepass_u8::<3>(u, f) } {
            return Ok(n);
        }
    }
    front_scalar_into(b, f)
}

pub fn run_f0_fold_ctrl(b: &Symbols, sink: &mut MaximalFoldSink) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::fold_onepass_u16::<0>(b, sink) } {
            return Ok(n);
        }
    }
    let mut f = FrontOut::default();
    let n = front_scalar_into(b, &mut f)?;
    sink.from_front_out(&f);
    Ok(n)
}

pub fn run_f2_fold_pair16(b: &Symbols, sink: &mut MaximalFoldSink) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        if let Some(n) = unsafe { x86::fold_onepass_u16::<2>(b, sink) } {
            return Ok(n);
        }
    }
    let mut f = FrontOut::default();
    let n = front_scalar_into(b, &mut f)?;
    sink.from_front_out(&f);
    Ok(n)
}

pub fn run_m2_col_pair16(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if has_fast_isa() {
        return unsafe { x86::mtf_m2_col_pair16(b, ll, counts) };
    }
    mibz2::mtf::mtf_scalar(b, ll, counts)
}
