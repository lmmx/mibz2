//! Research only (`ideal-mtf-shape`): the run-shape consumer of decoder-composition lead 6a
//! (research/composition-probes/mtf-rle2-handoff-split/), arm (ii) of the MTF/RLE2 handoff
//! split: **run shape supplied, labels resolved for real**.
//!
//! RUNA/RUNB fix where each BWT run starts and how wide it is before any byte is known. A
//! [`Shape`] carries exactly that, collapsed: one entry per literal (nonzero MTF rank) holding
//! the rank and the width of the run it opens (the literal's row plus the run symbols after it),
//! and the width of the block's opening run. [`front_shape`] then does the rest of `front` for
//! real: each literal's move-to-front list update, the byte it names, the run records (cut at
//! 127 rows), each byte's rows and records. Its records, counts and row count equal `front`'s
//! for the block the shape was taken from (checked outside the clock on every block, both
//! kernels, by `ideal::shape::record`).
//!
//! **What it reads.** The supplied stream replaces the RUNA/RUNB tokens: the consumer never
//! reads them unless [`front_shape`] is asked to (`tokens`), in which case it first streams
//! the whole token array, counting run symbols, and refuses the shape if the count differs.
//! That read prices the token traffic without the width arithmetic; the default prices a
//! different input representation, which a real producer (the Huffman decoder) would have to
//! emit: per literal its rank and its run's width, with no run symbols.
//!
//! **Kernel class.** The AVX2 kernel is `front_avx2`'s second pass with the literal-bitmap
//! seek and the `one`-bitmap width arithmetic replaced by reading the next supplied entry: the
//! same register-resident `(f0, f1)` list, the same `STEPS` shuffles and `second()`, the same
//! record writes and slack accounting, and the same `per` pass under `ideal-mtf`. The scalar
//! kernel is `front_scalar`'s loop on the same entries.

use super::{Runs, CAP};
use crate::block::Symbols;
use crate::{ErrorKind, Kernels};

/// A block's run shape with its labels unresolved
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shape {
    /// rows of the list's first byte before the block's first literal (0 if none)
    pub(crate) open: u32,
    /// one per literal, in order: `nn << 8 | width` with `nn = min(s - 1, 255)` the rank's list
    /// index and `1 <= width <= 255` the run's rows; `nn << 8` alone when the width is in `long`
    pub(crate) lits: Box<[u16]>,
    /// the widths over 255, in order
    pub(crate) long: Box<[u32]>,
    /// the RUNA/RUNB symbols in the token array (the token-read check)
    pub(crate) run_syms: u64,
    /// whether each entry carries its run's byte in place of its rank (labels already resolved:
    /// [`labelled`]; the consumer then makes no list update)
    pub(crate) labelled: bool,
}

impl Shape {
    /// Its bytes as delivered: entries, long widths and the fixed fields
    pub fn byte_size(&self) -> u64 {
        (std::mem::size_of::<Shape>() + self.lits.len() * 2 + self.long.len() * 4) as u64
    }
}

/// The shape of a block's symbols, or `None` where `front` would err or refuse: a run weight
/// past `mtf`'s, no end-of-block symbol, or more rows than the block's bound
pub(crate) fn shape_of(b: &Symbols, syms: &[u16]) -> Option<Shape> {
    let mut lits = Vec::new();
    let mut long = Vec::new();
    let (mut run, mut weight) = (0u64, 1u64);
    let mut open = 0u64;
    let mut pending: Option<(u8, u64)> = None;
    let run_syms = count_scalar(syms);
    let mut rows = 0u64;
    let mut eob = false;
    let push = |lits: &mut Vec<u16>, long: &mut Vec<u32>, (nn, w): (u8, u64)| {
        if w <= 255 {
            lits.push((nn as u16) << 8 | w as u16);
        } else {
            lits.push((nn as u16) << 8);
            long.push(w as u32);
        }
    };
    for &s in syms {
        if s <= 1 {
            if weight >= super::MAX_RUN_WEIGHT as u64 {
                return None;
            }
            run += (s as u64 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            match pending.as_mut() {
                Some((_, w)) => *w += run,
                None => open += run,
            }
            rows += run;
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            eob = true;
            break;
        }
        if let Some(p) = pending.take() {
            push(&mut lits, &mut long, p);
        }
        pending = Some((((s - 1) as usize).min(255) as u8, 1));
        rows += 1;
        if rows > b.max_len as u64 {
            return None;
        }
    }
    if !eob || rows > b.max_len as u64 || open >= 1 << 24 {
        return None;
    }
    if let Some(p) = pending {
        if p.1 >= 1 << 24 {
            return None;
        }
        push(&mut lits, &mut long, p);
    }
    Some(Shape {
        open: open as u32,
        lits: lits.into(),
        long: long.into(),
        run_syms,
        labelled: false,
    })
}

/// The same shape with its labels resolved: each entry's rank replaced by the byte the block's
/// move-to-front list gives it (`perpass`'s labelled arm: the record writes without the list)
pub(crate) fn labelled(b: &Symbols, sh: &Shape) -> Shape {
    let mut list: [u8; 256] = b.seq_to_unseq;
    let lits = sh
        .lits
        .iter()
        .map(|&e| {
            let nn = (e >> 8) as usize;
            let v = list[nn];
            list.copy_within(0..nn, 1);
            list[0] = v;
            (v as u16) << 8 | (e & 255)
        })
        .collect();
    Shape {
        lits,
        labelled: true,
        ..sh.clone()
    }
}

/// The run records `front` gives for the block whose shape `sh` is, into `r`, the labels
/// resolved through the block's own move-to-front list: the rows, or `BlockTooLong` if the
/// widths pass the block's bound. With `tokens`, the token array is streamed first and a run
/// symbol count differing from the shape's is `Internal` (the caller then takes `front`).
pub(crate) fn front_shape(
    b: &Symbols,
    sh: &Shape,
    tokens: Option<&[u16]>,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    r.shared_runs = None;
    if let Some(t) = tokens {
        if count_run_syms(t, k) != sh.run_syms {
            r.trusted = false;
            r.len = 0;
            return Err(ErrorKind::Internal("shape: token count".into()));
        }
    }
    #[cfg(target_arch = "x86_64")]
    if super::front_fast(k) {
        // SAFETY: `front_fast` holds only when AVX2, BMI1, BMI2, LZCNT and POPCNT were
        // detected (`Kernels::avx2` is set only when AVX2 and BMI1 were)
        let n = if sh.labelled {
            unsafe { shape_avx2::<true>(b, sh, r) }
        } else {
            unsafe { shape_avx2::<false>(b, sh, r) }
        };
        if let Some(n) = n {
            return Ok(n);
        }
    }
    shape_scalar(b, sh, r)
}

/// The run symbols in the token array (the shape's `run_syms`): one streaming pass,
/// vectorised by the compiler
fn count_run_syms(t: &[u16], k: Kernels) -> u64 {
    #[cfg(target_arch = "x86_64")]
    if k.avx2 {
        // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
        return unsafe { count_avx2(t) };
    }
    let _ = k;
    count_scalar(t)
}

#[inline(always)]
fn count_scalar(t: &[u16]) -> u64 {
    t.iter().map(|&s| (s <= 1) as u64).sum()
}

/// # Safety
///
/// AVX2 must be available (the body is safe code, compiled for AVX2).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn count_avx2(t: &[u16]) -> u64 {
    count_scalar(t)
}

/// `front_scalar`'s loop on the shape's entries
fn shape_scalar(b: &Symbols, sh: &Shape, r: &mut Runs) -> Result<usize, ErrorKind> {
    fn emit(r: &mut Runs, n: &mut u64, c: u8, total: u64) {
        r.counts[c as usize] = r.counts[c as usize].wrapping_add(total as u32);
        *n += total;
        let mut left = total;
        while left > 0 {
            let len = left.min(CAP as u64);
            r.runs.push((c as u16) << 8 | len as u16);
            r.per[c as usize] += 1;
            left -= len;
        }
    }
    r.trusted = false;
    r.len = 0;
    r.runs.clear();
    r.counts = [0; 256];
    r.per = [0; 256];
    let mut n = 0u64;
    let mut list: [u8; 256] = b.seq_to_unseq;
    if sh.open > 0 {
        emit(r, &mut n, list[0], sh.open as u64);
    }
    let mut long = sh.long.iter();
    for &e in sh.lits.iter() {
        let nn = (e >> 8) as usize;
        let total = match e & 255 {
            0 => *long
                .next()
                .ok_or_else(|| ErrorKind::Internal("shape: long width".into()))?
                as u64,
            w => w as u64,
        };
        let v = if sh.labelled {
            nn as u8
        } else {
            let v = list[nn];
            list.copy_within(0..nn, 1);
            list[0] = v;
            v
        };
        emit(r, &mut n, v, total);
        if n > b.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
    }
    let n = n as usize;
    r.trusted = n < (1 << 24);
    r.len = n;
    Ok(n)
}

/// `front_avx2`'s second pass with the literal seek and the width arithmetic replaced by the
/// shape's entries. `None` where `front_avx2` gives up (a bound past `2^31`, a width past the
/// block's bound or the records' slack); the scalar kernel then decides.
///
/// What it writes: records within `f.runs`'s reserved `lits + slack + 3`: one for each literal
/// (its run's first), the opening run's first in the `+ 1`, and each further record of a run
/// over 127 rows taken from `slack` (`max_len / 127 + 1`) and refused past it, as `front_avx2`
/// accounts them. Counts as `front_avx2`'s: at most `max_len < 2^31` rows in all.
///
/// # Safety
///
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn shape_avx2<const LABELLED: bool>(b: &Symbols, sh: &Shape, f: &mut Runs) -> Option<usize> {
    use super::{second, STEPS};
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    f.trusted = false;
    f.len = 0;
    if b.max_len >= 1 << 31 {
        return None;
    }
    let s2u = &b.seq_to_unseq;
    // SAFETY: `s2u` has 256 bytes, so loading bytes `0..16`, `16..32` and copying `32..256` are
    // in bounds.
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
    let lits = &sh.lits[..];
    let mut long = sh.long.iter();
    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(lits.len() + slack + 3);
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
                // SAFETY: within the `lits + slack + 3` reserved slots: this run's first record
                // is its literal's (or the opening run's), and the `more` extra records were
                // deducted from `slack` above.
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    if sh.open > 0 {
        long!(*s2u.as_ptr() as u64, sh.open as u64);
    }
    for &e in lits {
        let c = if LABELLED {
            (e >> 8) as u64
        } else {
            let s = (e >> 8) as usize + 1;
            if s < 33 {
                // SAFETY: `2 <= s <= 32` (`nn = s - 1 >= 1` for a literal; an entry of `nn = 0`
                // takes this arm too, `s - 1 = 0 < 32`), so `s - 1 < 32` is within
                // `STEPS: [Step; 32]`; `Step` is `#[repr(C, align(64))]`, so its rows are 16-byte
                // aligned for `_mm_load_si128`.
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bb = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                // SAFETY: `33 <= s <= 256`, so `s - 1 - 32 < 224`; `tail` is 64-byte aligned with
                // 224 initialized bytes.
                let v = second(tail, s - 1 - 32, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            _mm_cvtsi128_si32(f0) as u8 as u64
        };
        let w = (e & 255) as u64;
        if w != 0 && w <= CAP as u64 {
            // SAFETY: the literal's own record, within the `lits` reserved for literals.
            *(out as *mut u8) = w as u8;
            *(out as *mut u8).add(1) = c as u8;
            out = out.add(1);
            cnt[c as usize] += w as u32;
            big += w;
        } else if w != 0 {
            // (128..=255 rows: two records, the second from `slack`)
            long!(c, w);
        } else {
            let total = *long.next()? as u64;
            if total <= CAP as u64 {
                return None;
            }
            long!(c, total);
        }
    }
    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 || big != n {
        return None;
    }
    // SAFETY: `out0..out` were all written within `f.runs`'s reserved capacity.
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    if crate::ideal::mtf::per_pass() {
        f.per = [0; 256];
        for &rec in &f.runs {
            f.per[(rec >> 8) as usize] += 1;
        }
    }
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}
