//! T98 Phase 2 single justified prototype: **Lever A — Producer-side per-byte letter counts
//! and primary-row location** (`front_lever_a` + `slots_lever_a` / `slots_lazy_lever_a`).
//!
//! Selected by the frozen Phase 1 attribution rule: `counts_and_primary` (Pass 1 / `census`)
//! is the #1 largest removable bucket in both `Kernel::slots` (30.26 Ir/L, 41.9% of body,
//! 50.0% of Bcm) and `Kernel::slots_lazy` (30.05 Ir/L, 53.8% of body, 49.8% of Bcm).
//!
//! Design invariants:
//! 1. `r.runs` (`Vec<u16>`, 127-capped) and `r.counts` (`[u32; 256]`) remain byte-for-byte
//!    identical to shipped `Runs`, keeping `Segmented` fallback and `OpenCells` untouched.
//! 2. Pass 1 of `front_avx2_lever_a` tracks `max_sym` strictly before `eob` via `_mm256_max_epu16`
//!    (4 instructions per 64 symbols). Once per block, `s2u_injective(&b.seq_to_unseq, used)`
//!    certifies that every reached MTF index maps to a distinct byte, proving adjacent emitted
//!    runs have strictly distinct bytes (`c != prev_c`). Non-injective synthetic blocks set
//!    `counts_valid = false` and fall back seamlessly to unchanged Pass 1 (`census`).
//! 3. Pass 2 pairs `(row_count, letter_count)` per byte in one 2 KiB stack array `[[u32; 2]; 256]`
//!    (same 8-byte word / L1d cache line as shipped `cnt[c]`) and tracks `row` to locate `b.orig_ptr`
//!    with one cold branch taken once per block.
//! 4. `slots_lever_a` and `slots_lazy_lever_a` check identical entry gates (`Invalid`, `Density`,
//!    `Sparse`), then use `r.letter_cnt` and `(prim_ia, prim_ib, prim_cz, prim_start, prim_total)`
//!    when `r.counts_valid && r.len == n && r.prim_p == p`, skipping Pass 1 completely; otherwise
//!    they fall back to verbatim `slots_baseline` / `slots_lazy_baseline`.
#![deny(unsafe_op_in_unsafe_fn)]

use crate::cells_mirror::{
    wr32, wr64, wr_other, Layout, Lazy, MirrorKernel, Refusal, BPAD, BSLOT, BYTES, GAP,
    LAZY_DENSITY, LEN_BITS, MARK, PAD, ROW, SLOT,
};
use crate::runs_mirror::{front_fast, CAP, MAX_RUN_WEIGHT};
use mibz2::block::Symbols;
use mibz2::{ErrorKind, Kernels};

pub struct RunsLeverA {
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub trusted: bool,
    pub len: usize,
    // Lever A producer-side summary for Cells::slots / slots_lazy:
    pub counts_valid: bool,
    pub letter_cnt: [u32; 257],
    pub runs_pre: usize,
    pub prim_p: u32,
    pub prim_ia: usize,
    pub prim_ib: usize,
    pub prim_cz: usize,
    pub prim_start: u32,
    pub prim_total: u32,
}

impl Default for RunsLeverA {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            counts: [0; 256],
            lit: Vec::new(),
            one: Vec::new(),
            trusted: false,
            len: 0,
            counts_valid: false,
            letter_cnt: [0; 257],
            runs_pre: 0,
            prim_p: 0,
            prim_ia: 0,
            prim_ib: 0,
            prim_cz: 0,
            prim_start: 0,
            prim_total: 0,
        }
    }
}

/// Whether `s2u[..used]` contains all distinct bytes (`used <= 256`).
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

#[inline(never)]
pub fn front_lever_a(b: &Symbols, r: &mut RunsLeverA, k: Kernels) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if front_fast(k) {
        if let Some(n) = unsafe { front_avx2_lever_a(b, &b.syms, r) } {
            return Ok(n);
        }
    }
    let _ = k;
    front_scalar_lever_a(b, &b.syms, r)
}

#[inline(never)]
pub fn front_scalar_lever_a(
    b: &Symbols,
    syms: &[u16],
    r: &mut RunsLeverA,
) -> Result<usize, ErrorKind> {
    r.trusted = false;
    r.counts_valid = false;
    r.len = 0;
    let p = b.orig_ptr;
    r.runs.clear();
    r.counts = [0; 256];
    r.letter_cnt = [0; 257];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut n = 0usize;
    let mut open = (0u8, 0u32);
    let mut max_sym = 0u16;
    let mut runs_pre = 0usize;
    let mut row_cursor = 0u32;
    let mut prim_found = false;
    let (mut prim_ia, mut prim_ib, mut prim_cz, mut prim_start, mut prim_total) =
        (0usize, 0usize, 0usize, 0u32, 0u32);

    macro_rules! close_open {
        () => {{
            let (c, total) = open;
            if total > 0 {
                let ia = r.runs.len();
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP);
                    r.runs.push((c as u16) << 8 | len as u16);
                    left -= len;
                }
                let ib = r.runs.len();
                r.letter_cnt[c as usize + 1] += 1;
                runs_pre += 1;
                if p.wrapping_sub(row_cursor) < total {
                    prim_ia = ia;
                    prim_ib = ib;
                    prim_cz = c as usize;
                    prim_start = row_cursor;
                    prim_total = total;
                    prim_found = true;
                }
                row_cursor = row_cursor.wrapping_add(total);
            }
        }};
    }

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
            r.counts[c as usize] += run;
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            break;
        }
        if n >= b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        if s > max_sym {
            max_sym = s;
        }
        let nn = ((s - 1) as usize).min(255);
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        close_open!();
        open = (c, 1);
        r.counts[c as usize] += 1;
        n += 1;
    }
    close_open!();
    debug_assert_eq!(row_cursor as usize, n);
    let used = (max_sym as usize).clamp(1, 256);
    let injective = s2u_injective(&b.seq_to_unseq, used);
    r.trusted = n < (1 << 24);
    r.len = n;
    r.runs_pre = runs_pre;
    r.prim_p = p;
    r.prim_ia = prim_ia;
    r.prim_ib = prim_ib;
    r.prim_cz = prim_cz;
    r.prim_start = prim_start;
    r.prim_total = prim_total;
    r.counts_valid = r.trusted && injective && prim_found;
    Ok(n)
}

struct PrimHit {
    p: u32,
    ptr: usize,
    start: u32,
    total: u32,
    cz: u8,
    found: bool,
}

#[cold]
#[inline(never)]
fn record_prim(hit: &mut PrimHit, rem: u32, out: *mut u16, total: u32, c: u8) {
    hit.ptr = out as usize;
    hit.start = hit.p - rem;
    hit.total = total;
    hit.cz = c;
    hit.found = true;
}

/// # Safety
/// Caller must ensure AVX2, BMI1, BMI2, LZCNT, and POPCNT are supported on this CPU.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_avx2_lever_a(b: &Symbols, syms: &[u16], f: &mut RunsLeverA) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    unsafe {
        f.trusted = false;
        f.counts_valid = false;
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
        let mut vmax = v0;
        let mut max_sym_tail = 0u16;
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
                    for j in 0..t as usize {
                        let s = *p0.add(j);
                        if s > max_sym_tail {
                            max_sym_tail = s;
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
                    if s > max_sym_tail {
                        max_sym_tail = s;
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

        // Reduce 16-lane u16 vmax once per block to certify seq_to_unseq injectivity.
        let vhi = _mm256_extracti128_si256::<1>(vmax);
        let v128 = _mm_max_epu16(_mm256_castsi256_si128(vmax), vhi);
        let v64 = _mm_max_epu16(v128, _mm_srli_si128::<8>(v128));
        let v32 = _mm_max_epu16(v64, _mm_srli_si128::<4>(v64));
        let v16 = _mm_max_epu16(v32, _mm_srli_si128::<2>(v32));
        let max_sym = (_mm_cvtsi128_si32(v16) as u16).max(max_sym_tail);
        let used = (max_sym as usize).clamp(1, 256);
        let injective = s2u_injective(&b.seq_to_unseq, used);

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
        // Separate scalar [u32; 256] arrays (avoid LLVM vpinsrd/vpaddd Port-5 contention with MTF).
        let mut cnt = [0u32; 256];
        let mut lcnt = [0u32; 256];
        let mut big = 0u64;
        // Single live 32-bit countdown register to primary row `p` (cold out-of-line record_prim
        // keeps `w`, `STEPS`, and `spw` in GPRs with zero hot-loop spills).
        let mut rem = b.orig_ptr;
        let mut prim = PrimHit {
            p: b.orig_ptr,
            ptr: 0,
            start: 0,
            total: 0,
            cz: 0,
            found: false,
        };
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
                *cnt.get_unchecked_mut(c as usize) += total as u32;
                *lcnt.get_unchecked_mut(c as usize) += 1;
                if rem < total as u32 {
                    record_prim(&mut prim, rem, out, total as u32, c as u8);
                }
                rem = rem.wrapping_sub(total as u32);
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
                    *cnt.get_unchecked_mut(c as usize) += total as u32;
                    *lcnt.get_unchecked_mut(c as usize) += 1;
                    if rem < total as u32 {
                        record_prim(&mut prim, rem, out, total as u32, c as u8);
                    }
                    rem = rem.wrapping_sub(total as u32);
                    out = out.add(1);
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
        let runs_pre: usize = lcnt.iter().map(|&x| x as usize).sum();
        f.runs.set_len(out.offset_from(out0) as usize);
        f.counts = cnt;
        f.letter_cnt[0] = 0;
        f.letter_cnt[1..257].copy_from_slice(&lcnt);
        f.trusted = n < (1 << 24);
        f.len = n as usize;
        f.runs_pre = runs_pre;
        f.prim_p = b.orig_ptr;
        if prim.found {
            let ia = (prim.ptr as *const u16).offset_from(out0) as usize;
            f.prim_ia = ia;
            f.prim_ib = ia + (prim.total as usize).div_ceil(CAP as usize);
            f.prim_cz = prim.cz as usize;
            f.prim_start = prim.start;
            f.prim_total = prim.total;
        }
        f.counts_valid = f.trusted && injective && prim.found;
        Some(n as usize)
    }
}

/// Lever A eager slot preparation: skips Pass 1 (`counts_and_primary`) whenever `r.counts_valid`
/// matches `(n, p)`, falling back to `slots_baseline` otherwise.
#[inline(never)]
pub fn slots_lever_a(
    kern: &mut MirrorKernel,
    r: &RunsLeverA,
    n: usize,
    p: u32,
    budget: usize,
    forced: bool,
    out: &mut Vec<u8>,
) -> Result<(), Refusal> {
    if !(r.counts_valid && r.len == n && r.prim_p == p) {
        return kern.slots_baseline(n, &r.runs, p, budget, forced, out);
    }
    let recs = &r.runs;
    kern.bottom_laid = false;
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if !forced && recs.len() * 10 >= n {
        return Err(Refusal::Density);
    }
    if !forced && recs.len() * 64 < n {
        return Err(Refusal::Sparse);
    }
    let mut cnt = r.letter_cnt;
    let ia = r.prim_ia;
    let ib = r.prim_ib;
    let cz = r.prim_cz;
    let total = r.prim_total;
    let off = p - r.prim_start;
    let extra = (off > 0) as u32 + (total - off > 1) as u32;
    cnt[cz + 1] += extra;
    let letters = r.runs_pre + extra as usize;

    let room = letters;
    let bslot = BSLOT;
    let cap = room * SLOT;
    let bcap = room * bslot;
    let bout = true;
    let tops = PAD;
    let (bots, arena) = (BPAD, tops + cap + GAP);
    let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
    let allocation = rules + 16 * budget + 16 + GAP;
    if allocation >= u32::MAX as usize {
        return Err(Refusal::Invalid);
    }
    if letters - 1 > budget {
        return Err(Refusal::Floor);
    }
    let lay = Layout {
        tops,
        bots,
        bout,
        arena,
        rules,
        ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
    };
    if kern.buf.len() < allocation {
        kern.buf = Vec::new();
        kern.buf = vec![0; allocation];
    }
    if bout && out.len() < bots + bcap + GAP {
        out.resize(bots + bcap + GAP, 0);
    }
    kern.bottom_laid = bout;
    kern.lay = lay;
    kern.letters = letters;
    for b in 0..256 {
        kern.buf[arena + BYTES as usize + b] = b as u8;
    }
    for (i, end) in lay.ends.into_iter().enumerate() {
        if i == 1 && bout {
            out[end..end + GAP].fill(0xA5);
        } else {
            kern.buf[end..end + GAP].fill(0xA5);
        }
    }
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
        cnt[k] = (lay.bots + cnt[k] as usize * bslot) as u32;
    }
    debug_assert_eq!(kern.letters, cnt[256] as usize);
    let base = kern.buf.as_mut_ptr();
    let bb = out.as_mut_ptr();
    let first = lay.arena as u64 + BYTES as u64;
    let mut t = PAD;
    unsafe {
        macro_rules! letter {
            ($lam:expr, $c:expr) => {{
                let (lam, c): (u64, usize) = ($lam as u64, $c);
                let k = *cnt.get_unchecked(c) as usize;
                *cnt.get_unchecked_mut(c) = (k + bslot) as u32;
                let lw = 1 | (first + c as u64) << 32;
                wr64(base, t, t.wrapping_sub(SLOT) as u32 as u64 | lam << 32);
                wr64(base, t + 8, lw);
                wr_other(base, t, k);
                wr64(
                    bb,
                    k,
                    k.wrapping_sub(BSLOT) as u32 as u64 | (t as u64) << 32,
                );
                t += SLOT;
            }};
        }
        let nrec = recs.len();
        let mut i = 0;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    letter!(off, cz);
                }
                let tz = t;
                letter!(1u32, cz);
                wr32(base, tz + 8, 1 | MARK);
                if total - off > 1 {
                    letter!(total - off - 1, cz);
                }
                i = ib;
                continue;
            }
            let rec = *recs.get_unchecked(i);
            let c = (rec >> 8) as usize;
            let mut lam = (rec & 0xFF) as u32;
            i += 1;
            while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                i += 1;
            }
            letter!(lam, c);
        }
        wr32(base, PAD, PAD as u32);
        wr32(bb, lay.bots, lay.bots as u32);
    }
    Ok(())
}

/// Lever A lazy slot preparation: skips Pass 1 (`census`) whenever `r.counts_valid` matches
/// `(n, p)`, falling back to `slots_lazy_baseline` otherwise.
#[inline(never)]
pub fn slots_lazy_lever_a(
    kern: &mut MirrorKernel,
    r: &RunsLeverA,
    n: usize,
    p: u32,
    budget: usize,
    forced: bool,
    out: &mut Vec<u8>,
) -> Result<(), Refusal> {
    if !(r.counts_valid && r.len == n && r.prim_p == p) {
        return kern.slots_lazy_baseline(n, &r.runs, p, budget, forced, out);
    }
    let recs = &r.runs;
    kern.bottom_laid = false;
    kern.lz.bend = 0;
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if !forced && recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
        return Err(Refusal::Density);
    }
    if !forced && recs.len() * 64 < n {
        return Err(Refusal::Sparse);
    }
    if n >= 1 << LEN_BITS {
        return Err(Refusal::Invalid);
    }
    let mut cnt = r.letter_cnt;
    let ia = r.prim_ia;
    let ib = r.prim_ib;
    let cz = r.prim_cz;
    let total = r.prim_total;
    let off = p - r.prim_start;
    let extra = (off > 0) as u32 + (total - off > 1) as u32;
    cnt[cz + 1] += extra;
    let letters = r.runs_pre + extra as usize;

    let room = letters;
    let cap = room * SLOT;
    let tops = PAD;
    let arena = tops + cap + GAP;
    let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
    let allocation = rules + 16 * budget + 16 + GAP;
    let tby = BPAD + 4 * letters;
    let streams = tby + letters;
    let bots = streams + GAP;
    let bend = bots + letters * BSLOT;
    if allocation >= 1 << 31 || bend + GAP >= 1 << 31 {
        return Err(Refusal::Invalid);
    }
    if letters - 1 > budget {
        return Err(Refusal::Floor);
    }
    let lay = Layout {
        tops,
        bots,
        bout: true,
        arena,
        rules,
        ends: [tops + cap, streams, rules - GAP, allocation - GAP],
    };
    if kern.buf.len() < allocation {
        kern.buf = Vec::new();
        kern.buf = vec![0; allocation];
    }
    if out.len() < bend + GAP {
        out.resize(bend + GAP, 0);
    }
    kern.bottom_laid = true;
    kern.lay = lay;
    kern.letters = letters;
    for b in 0..256 {
        kern.buf[arena + BYTES as usize + b] = b as u8;
    }
    for (i, end) in lay.ends.into_iter().enumerate() {
        if i == 1 {
            out[end..end + GAP].fill(0xA5);
        } else {
            kern.buf[end..end + GAP].fill(0xA5);
        }
    }
    out[bend..bend + GAP].fill(0xA5);
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }
    debug_assert_eq!(letters, cnt[256] as usize);
    let bb = out.as_mut_ptr();
    let mut t = 0usize;
    unsafe {
        macro_rules! letter {
            ($lam:expr, $c:expr, $row:expr) => {{
                let (lam, c): (u32, usize) = ($lam, $c);
                let k = *cnt.get_unchecked(c) as usize;
                *cnt.get_unchecked_mut(c) = k as u32 + 1;
                debug_assert!(k < letters && t < letters && lam < 1 << LEN_BITS);
                wr32(bb, BPAD + 4 * k, lam | (c as u32) << LEN_BITS | $row);
                *bb.add(tby + t) = c as u8;
                t += 1;
            }};
        }
        let nrec = recs.len();
        let mut i = 0;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    letter!(off, cz, 0);
                }
                letter!(1u32, cz, ROW);
                if total - off > 1 {
                    letter!(total - off - 1, cz, 0);
                }
                i = ib;
                continue;
            }
            let rec = *recs.get_unchecked(i);
            let c = (rec >> 8) as usize;
            let mut lam = (rec & 0xFF) as u32;
            i += 1;
            while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                i += 1;
            }
            letter!(lam, c, 0);
        }
    }
    debug_assert_eq!(t, letters);
    let mut nt = [0u32; 256];
    for (c, last) in nt.iter_mut().enumerate() {
        *last = cnt[c].wrapping_sub(1);
    }
    kern.lz = Lazy {
        tby,
        bend,
        nt,
        peak: 0,
    };
    Ok(())
}
