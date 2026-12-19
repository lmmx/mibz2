//! Research (`split-flatq`): co-designed MTF/RLE2 front that splits maximal runs at `LIMIT = 16`
//! directly during MTF, emitting `thin_runs` (`1 <= w <= 16`), exact `WordIET` thick `strips`
//! (`[from, to_rel, (width << 8) | byte]`), exact per-byte `thin_cnt[256]`, and exact retained
//! `mark` in `O(strips)` post-loop work.
//!
//! Eliminates `1.18M` `CAP = 127` continuation records, `take_thick` merging, `OutQ16` chunked
//! queues (`346 KiB` mean -> `231 KiB` L2-resident `FlatQ-u16`), `push_slow`, `Spill`, and
//! `NO_MARK` checks from Open's Pass 1.
//!
//! Off by default (`#[cfg(feature = "split-flatq")]`). On any non-Open, non-injective,
//! out-of-bound, or non-AVX2 block, returns `Ok(None)` without taking `b.syms`, so the caller
//! falls back identically to the shipped `runs::front_compact` path.

use super::{seq_is_injective, Runs, CAP, STEPS};
use crate::open::{OpenCells, LIMIT};
use crate::{ErrorKind, Kernels};

/// Maximum thick strips (`width > LIMIT = 16`) possible in any valid bzip2 block (`n <= 900_000`),
/// plus 2 for splitting the strip holding `orig_ptr` and 1 slack.
const MAX_STRIPS: usize = 900_000 / (LIMIT as usize + 1) + 4;

/// Packed raw thick strip captured directly inside the MTF hot loop.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawStrip {
    from: u32,
    thin_before: u32,
    wb: u32,
}

/// Co-designed MTF -> Pass 1 handoff state kept inside `Runs` (reused across blocks).
pub(crate) struct SplitRuns {
    /// Thin maximal runs (`1 <= w <= 16`) in `L`-order, encoded `(byte << 8) | w`.
    /// When `orig_ptr` fell inside a thick strip, its singleton `(byte << 8) | 1` is already
    /// inserted at its exact `L`-order position.
    pub(crate) thin_runs: Vec<u16>,
    /// Scratch buffer of raw thick strips captured in the MTF hot loop.
    raw_strips: Vec<RawStrip>,
    /// Finalized thick strips in exact `open::Strip` 3-word layout `[from, to_rel, (w << 8) | c]`,
    /// where `to_rel = thin_before_true + thick_rows_before_in_byte` (add `first[c]` in induction).
    pub(crate) strips: Vec<u32>,
    /// Exact thin row count per byte (includes `orig_ptr` singleton if split from a thick strip).
    pub(crate) thin_cnt: [u32; 256],
    /// Exact thick row count per byte (excludes `orig_ptr` singleton if split from a thick strip).
    pub(crate) thick_rows: [u32; 256],
    /// Exact thick strip count per byte (after splitting `orig_ptr` if applicable).
    pub(crate) thick: [u32; 256],
    /// Number of finalized thick strips (`strips.len() == 3 * ns`).
    pub(crate) ns: usize,
    /// Total retained thin rows `m = sum(thin_cnt)`.
    pub(crate) m: u32,
    /// Total block rows `n = m + sum(thick_rows)`.
    pub(crate) n: usize,
    /// Exact retained rank of `orig_ptr`.
    pub(crate) mark: u32,
    /// Byte at `orig_ptr` (populated lazily if needed by bidirectional XOR fallback).
    pub(crate) mark_byte: u8,
    /// Total maximal runs (before `orig_ptr` split).
    pub(crate) runs: usize,
}

impl Default for SplitRuns {
    fn default() -> Self {
        Self {
            thin_runs: Vec::new(),
            raw_strips: Vec::new(),
            strips: Vec::new(),
            thin_cnt: [0; 256],
            thick_rows: [0; 256],
            thick: [0; 256],
            ns: 0,
            m: 0,
            n: 0,
            mark: 0,
            mark_byte: 0,
            runs: 0,
        }
    }
}

impl SplitRuns {
    /// Reconstruct standard `CAP = 127` `Runs` records from `SplitRuns` on the rare event that
    /// `out_tail_tour::try_walk_settle` returns `RetryFromRuns` (short cycle, >2n RLE1 expansion,
    /// or terminal quartet). Zero cost on normal blocks.
    #[cold]
    #[inline(never)]
    pub(crate) fn materialize_cap127(&self, out_runs: &mut Vec<u16>, counts: &mut [u32; 256]) {
        out_runs.clear();
        for ((dst, &thin), &thick) in counts
            .iter_mut()
            .zip(self.thin_cnt.iter())
            .zip(self.thick_rows.iter())
        {
            *dst = thin + thick;
        }
        // Merge `thin_runs` (cumulative positions tracked by `pos`) with `strips` sorted by `from`.
        let mut ti = 0usize;
        let mut si = 0usize;
        let mut pos = 0u32;
        while ti < self.thin_runs.len() || si < self.ns {
            if si < self.ns {
                let s_from = self.strips[3 * si];
                if pos == s_from {
                    let wb = self.strips[3 * si + 2];
                    let c = (wb & 0xFF) as u16;
                    let mut left = wb >> 8;
                    pos += left;
                    while left > 0 {
                        let chunk = left.min(CAP);
                        out_runs.push((c << 8) | (chunk as u16));
                        left -= chunk;
                    }
                    si += 1;
                    continue;
                }
            }
            let rec = self.thin_runs[ti];
            out_runs.push(rec);
            pos += u32::from(rec & 0xFF);
            ti += 1;
        }
    }

    /// Find `mark_byte` by scanning `thin_runs` up to rank `mark` (called only on the rare
    /// bidirectional-XOR wiring fallback, never on the forward `out_tail_tour` / `lanes` path).
    #[cold]
    #[inline(never)]
    pub(crate) fn resolve_mark_byte(&self) -> u8 {
        let mut acc = 0u32;
        for &rec in &self.thin_runs {
            let w = u32::from(rec & 0xFF);
            if self.mark < acc + w {
                return (rec >> 8) as u8;
            }
            acc += w;
        }
        self.mark_byte
    }
}

/// Try to run the co-designed `SplitMtf` front directly on compact symbols for an Open-eligible
/// block. Returns:
/// - `Ok(Some(n))` when `r.split` is fully populated, `orig_ptr < n`, and `OpenCells::cap` admits
///   the block (`m <= cap.m && ns <= cap.strips`) — caller proceeds straight to `FlatQ-u16`.
/// - `Ok(None)` when the block should take the shipped `runs::front_compact` path (non-AVX2,
///   `pos256` present, non-injective `seq_to_unseq`, `max_len > 900_000`, not Open-admitted, or
///   rare long-span/overflow edge case). `b.syms` is untouched.
/// - `Err(ErrorKind::BadOrigPtr)` when `n` was validly decoded and `orig_ptr as usize >= n`.
#[inline]
pub(crate) fn try_front_split16_compact(
    b: &crate::block::CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<Option<usize>, ErrorKind> {
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (b, r, k);
        return Ok(None);
    }
    #[cfg(target_arch = "x86_64")]
    {
        if !k.avx2
            || !(std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("lzcnt")
                && std::is_x86_feature_detected!("popcnt"))
            || b.max_len == 0
            || b.max_len > 900_000
            || !b.syms.pos256.is_empty()
            || !crate::open::sym_open_compact(b)
            || !seq_is_injective(&b.seq_to_unseq, b.eob)
        {
            return Ok(None);
        }
        let Some((n, records_equiv)) = (unsafe { front_split16_avx2(b, &b.syms.bytes, r) }) else {
            return Ok(None);
        };
        if (b.orig_ptr as usize) >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let Some(cap) = OpenCells::cap(records_equiv, n, b.orig_ptr) else {
            return Ok(None);
        };
        let sr = &r.split;
        if sr.m == 0 || sr.m > cap.m || sr.ns > cap.strips {
            return Ok(None);
        }
        Ok(Some(n))
    }
}

/// AVX2 `SplitMtf` front: mirrors `runs::front_avx2_u8` (`2x32B` bitmap pass + 2-cycle 128-bit
/// `(f0, f1)` `STEPS` loop), splitting at `total > LIMIT = 16` into `thin_runs` + `raw_strips`
/// directly in the hot loop, followed by an `O(strips)` post-loop finalisation.
///
/// # Safety (B5)
/// - Caller verified `k.avx2` (AVX2 + BMI1) and `bmi2` + `lzcnt` + `popcnt` via
///   `std::is_x86_feature_detected!` before entering this `#[target_feature]` function.
/// - `words = m / 64 + 3` words reserved in `f.lit` and `f.one`; `n64 = m >> 6` writes words
///   `0..n64`, tail writes word `n64` with implicit EOB bit at `m & 63 < 64`, plus two zero
///   slack words at `n64 + 1` and `n64 + 2`.
/// - `thin_runs` reserves `m + 4` slots; every literal + opening run emits at most 1 thin run
///   (so `out <= out0 + m + 1 < out0 + m + 4`), and the single possible `orig_ptr` insert stays
///   within `m + 4`.
/// - `raw_strips` reserves `strip_cap = (m + 4).min(MAX_STRIPS)` slots; every thick store checks
///   `sout == strip_end` before writing (returning `None` on overflow, which falls back to `front_compact`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_split16_avx2(
    b: &crate::block::CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<(usize, usize)> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m_syms = syms.len();
    let sp = syms.as_ptr();
    if b.max_len > 900_000 || m_syms >= (1 << 24) {
        return None;
    }

    // ---- Pass 1: 64-symbol `u8` bitmaps (identical to `front_avx2_u8`) ----
    let words = m_syms / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m_syms >> 6;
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
    let rem = m_syms & 63;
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
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);

    // ---- Pass 2: 2-cycle `(f0, f1)` MTF + direct `LIMIT = 16` split ----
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

    let sr = &mut f.split;
    sr.thin_runs.clear();
    sr.thin_runs.reserve(m_syms + 4);
    let strip_cap = (m_syms + 4).min(MAX_STRIPS);
    sr.raw_strips.clear();
    sr.raw_strips.reserve(strip_cap);

    let out0 = sr.thin_runs.as_mut_ptr();
    let mut out = out0;
    let strip0 = sr.raw_strips.as_mut_ptr();
    let mut sout = strip0;
    let strip_end = strip0.add(strip_cap);
    let mut thin_cnt = [0u32; 256];
    let mut pos = 0u64;
    let max_len = b.max_len as u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > LIMIT as u64 {
                if $span > 22 || total > max_len || sout == strip_end {
                    return None;
                }
                *sout = RawStrip {
                    from: pos as u32,
                    thin_before: thin_cnt[c as usize],
                    wb: ((total as u32) << 8) | (c as u32),
                };
                sout = sout.add(1);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                thin_cnt[c as usize] += total as u32;
            }
            pos += total;
        }};
    }

    let last = m_syms / 64;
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
    let q = first.map_or(m_syms, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        emit!(*s2u.as_ptr() as u64, open_len, q);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_ = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_ = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d_ = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_), _mm_shuffle_epi8(f0, d_));
                f0 = nf0;
            } else {
                let v = super::second(tail, s - 33, f1, idx);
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
                let q2 = next.map_or(m_syms, |t| wi * 64 + t);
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

    if pos == 0 || pos > max_len {
        return None;
    }
    let n = pos as usize;
    let n_thin_recs = out.offset_from(out0) as usize;
    let n_raw_strips = sout.offset_from(strip0) as usize;
    sr.thin_runs.set_len(n_thin_recs);
    sr.raw_strips.set_len(n_raw_strips);

    // ---- Post-loop O(strips) finalisation (~3,240 strips/block) ----
    // Computes `thick_rows[256]`, `thick[256]`, `records_equiv`, exact `strips` in WordIET
    // `[from, to_rel, (w << 8) | c]` layout, exact `mark`, and splits `orig_ptr` if inside a strip.
    let p = b.orig_ptr;
    sr.strips.clear();
    sr.strips.reserve(3 * (n_raw_strips + 1));
    let mut thick_rows = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut total_thick_rows = 0u32;
    let mut thick_before_p = 0u32;
    let mut records_equiv = n_thin_recs;
    let mut p_split: Option<(u8, u32, u32)> = None; // (byte, strip_from, thick_before_strip)
    let mut p_split_byte: Option<u8> = None;

    for idx_s in 0..n_raw_strips {
        let rs = sr.raw_strips[idx_s];
        let byte = (rs.wb & 0xFF) as u8;
        let a = usize::from(byte);
        let width = rs.wb >> 8;
        let spos = rs.from;
        records_equiv += (width as usize).div_ceil(CAP as usize);
        let extra = u32::from(p_split_byte == Some(byte));

        if spos + width <= p {
            thick_before_p += width;
            let to_rel = rs.thin_before + extra + thick_rows[a];
            sr.strips.extend_from_slice(&[spos, to_rel, rs.wb]);
            thick_rows[a] += width;
            thick[a] += 1;
            total_thick_rows += width;
        } else if p >= spos && p < spos + width {
            p_split = Some((byte, spos, thick_before_p));
            p_split_byte = Some(byte);
            let left = p - spos;
            let right = spos + width - (p + 1);
            if left > 0 {
                let to_rel = rs.thin_before + thick_rows[a];
                sr.strips
                    .extend_from_slice(&[spos, to_rel, (left << 8) | u32::from(byte)]);
                thick_rows[a] += left;
                thick[a] += 1;
            }
            thin_cnt[a] += 1;
            if right > 0 {
                let to_rel = (rs.thin_before + 1) + thick_rows[a];
                sr.strips
                    .extend_from_slice(&[p + 1, to_rel, (right << 8) | u32::from(byte)]);
                thick_rows[a] += right;
                thick[a] += 1;
            }
            total_thick_rows += width - 1;
        } else {
            let to_rel = rs.thin_before + extra + thick_rows[a];
            sr.strips.extend_from_slice(&[spos, to_rel, rs.wb]);
            thick_rows[a] += width;
            thick[a] += 1;
            total_thick_rows += width;
        }
    }

    if let Some((byte, spos, tb_before)) = p_split {
        let target_m = spos - tb_before;
        let mut acc_m = 0u32;
        let mut ins_i = 0usize;
        while acc_m < target_m {
            acc_m += u32::from(sr.thin_runs[ins_i] & 0xFF);
            ins_i += 1;
        }
        debug_assert_eq!(acc_m, target_m);
        sr.thin_runs.insert(ins_i, (u16::from(byte) << 8) | 1);
        sr.mark = target_m;
        sr.mark_byte = byte;
    } else {
        sr.mark = p.wrapping_sub(thick_before_p);
        sr.mark_byte = 0;
    }

    sr.thin_cnt = thin_cnt;
    sr.thick_rows = thick_rows;
    sr.thick = thick;
    sr.ns = sr.strips.len() / 3;
    sr.m = (n as u32) - total_thick_rows;
    sr.n = n;
    sr.runs = n_thin_recs + n_raw_strips;
    Some((n, records_equiv))
}
