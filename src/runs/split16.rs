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

#![cfg_attr(
    any(
        feature = "ideal-mtf",
        feature = "ideal-rle1",
        not(feature = "out-scratch-flat")
    ),
    allow(dead_code)
)]

mod retained;

use super::{seq_is_injective, Runs, CAP, STEPS};
use crate::open::{OpenCells, LIMIT};
use crate::{ErrorKind, Kernels};

/// Maximum thick strips (`width > LIMIT = 16`) possible in any valid bzip2 block (`n <= 900_000`),
/// plus 2 for splitting the strip holding `orig_ptr` and 1 slack.
const MAX_STRIPS: usize = 900_000 / (LIMIT as usize + 1) + 4;

/// Packed raw thick strip captured directly inside the MTF hot loop.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct RawStrip {
    pub(crate) from: u32,
    pub(crate) thin_before: u32,
    pub(crate) wb: u32,
}

/// Co-designed MTF -> Pass 1 handoff state kept inside `Runs` (reused across blocks).
pub(crate) struct SplitRuns {
    /// If true, raw_strips has the primary correction in place. The
    /// absolute strip array and thick_rows are unavailable on this route.
    pub(crate) use_rank: bool,
    /// Thin maximal runs (`1 <= w <= 16`) in `L`-order, encoded `(byte << 8) | w`.
    /// When `orig_ptr` fell inside a thick strip, its singleton `(byte << 8) | 1` is already
    /// inserted at its exact `L`-order position.
    pub(crate) thin_runs: Vec<u16>,
    /// Captured in the MTF hot loop. In retained coordinates it also
    /// supplies the final strips to the constructor and the retry path.
    pub(crate) raw_strips: Vec<RawStrip>,
    /// Finalized thick strips in exact `open::Strip` 3-word layout `[from, to_rel, (w << 8) | c]`,
    /// where `to_rel = thin_before_true + thick_rows_before_in_byte` (add `first[c]` in induction).
    pub(crate) strips: Vec<u32>,
    /// Exact thin row count per byte (includes `orig_ptr` singleton if split from a thick strip).
    pub(crate) thin_cnt: [u32; 256],
    /// Exact thick row count per byte (excludes `orig_ptr` singleton if split from a thick strip).
    pub(crate) thick_rows: [u32; 256],
    /// Exact thick strip count per byte (after splitting `orig_ptr` if applicable).
    pub(crate) thick: [u32; 256],
    /// Number of finalized thick strips, in either representation.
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
            use_rank: false,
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

        if self.use_rank {
            *counts = self.thin_cnt;
            for r in &self.raw_strips {
                counts[(r.wb & 255) as usize] += r.wb >> 8;
            }
        } else {
            for ((dst, &thin), &thick) in counts
                .iter_mut()
                .zip(self.thin_cnt.iter())
                .zip(self.thick_rows.iter())
            {
                *dst = thin + thick;
            }
        }
        // Merge `thin_runs` (cumulative positions tracked by `pos`) with `strips` sorted by `from`,
        // coalescing adjacent same-byte runs (which arise when `orig_ptr` split a thick strip into
        // `left`, singleton `1`, and `right`) before chunking by `CAP = 127` so the canonical
        // `Runs::injective` invariant holds strictly.
        let mut ti = 0usize;
        let mut si = 0usize;
        let mut pos = 0u32;
        let mut pending: Option<(u16, u32)> = None;
        let flush = |out_runs: &mut Vec<u16>, c: u16, mut left: u32| {
            while left > 0 {
                let chunk = left.min(CAP);
                out_runs.push((c << 8) | (chunk as u16));
                left -= chunk;
            }
        };
        while ti < self.thin_runs.len() || si < self.ns {
            let (c, w) = if si < self.ns
                && pos
                    == (if self.use_rank {
                        self.raw_strips[si].from
                    } else {
                        self.strips[3 * si]
                    }) {
                let wb = if self.use_rank {
                    self.raw_strips[si].wb
                } else {
                    self.strips[3 * si + 2]
                };
                si += 1;
                ((wb & 0xFF) as u16, wb >> 8)
            } else {
                let rec = self.thin_runs[ti];
                ti += 1;
                (rec >> 8, u32::from(rec & 0xFF))
            };
            pos += w;
            match pending {
                Some((pc, plen)) if pc == c => pending = Some((pc, plen + w)),
                Some((pc, plen)) => {
                    flush(out_runs, pc, plen);
                    pending = Some((c, w));
                }
                None => pending = Some((c, w)),
            }
        }
        if let Some((pc, plen)) = pending {
            flush(out_runs, pc, plen);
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
                if $span > 22 || total > max_len.saturating_sub(pos) || sout == strip_end {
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

    // All pointer writes are complete. Only safe Vec access after set_len.
    sr.use_rank = cfg!(feature = "retained-ranks");
    if sr.use_rank {
        return retained::finish_rank(sr, thin_cnt, n, b.orig_ptr);
    }
    // ---- Absolute-coordinate finalisation O(strips) (~3,240 strips/block) ----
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{CompactSymbols, SymBuf};

    fn make_compact(bytes: Vec<u8>, orig_ptr: u32, max_len: usize) -> CompactSymbols {
        let mut s2u = [0u8; 256];
        for (i, slot) in s2u.iter_mut().enumerate() {
            *slot = i as u8;
        }
        CompactSymbols {
            syms: SymBuf {
                bytes,
                pos256: Vec::new(),
            },
            eob: 256,
            seq_to_unseq: s2u,
            orig_ptr,
            crc: 0,
            max_len,
        }
    }

    fn is_canonical_injective(recs: &[u16]) -> bool {
        for pair in recs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a >> 8) == (b >> 8) && (a & 0xFF) != CAP as u16 {
                return false;
            }
        }
        true
    }

    fn expand_records(recs: &[u16]) -> Vec<u8> {
        let mut out = Vec::new();
        for &rec in recs {
            let byte = (rec >> 8) as u8;
            let w = (rec & 0xFF) as usize;
            out.extend(std::iter::repeat_n(byte, w));
        }
        out
    }

    #[test]
    fn materialize_cap127_preserves_injectivity_across_orig_ptr_split() {
        // Simulate a thick strip of byte 7 (length 200) split at orig_ptr = 10 + 55:
        // left strip [10..65) len 55, singleton thin (7, 1), right strip [66..210) len 144,
        // framed by thin runs of byte 3 (len 10) and byte 9 (len 4).
        let mut sr = SplitRuns {
            thin_runs: vec![(3u16 << 8) | 10, (7u16 << 8) | 1, (9u16 << 8) | 4],
            strips: vec![10, 0, (55u32 << 8) | 7, 66, 56, (144u32 << 8) | 7],
            ns: 2,
            m: 15,
            n: 214,
            ..Default::default()
        };
        sr.thin_cnt[3] = 10;
        sr.thin_cnt[7] = 1;
        sr.thin_cnt[9] = 4;
        sr.thick_rows[7] = 199;

        let mut out_runs = Vec::new();
        let mut counts = [0u32; 256];
        sr.materialize_cap127(&mut out_runs, &mut counts);

        assert!(
            is_canonical_injective(&out_runs),
            "materialized records must be canonical CAP=127 injective: {:?}",
            out_runs
        );
        assert_eq!(
            out_runs,
            vec![(3 << 8) | 10, (7 << 8) | 127, (7 << 8) | 73, (9 << 8) | 4]
        );
        assert_eq!(counts[3], 10);
        assert_eq!(counts[7], 200);
        assert_eq!(counts[9], 4);
    }

    #[test]
    fn split16_isa_bounds_and_malformed_guards() {
        // Build a valid compact symbol stream with one thick strip (length 40 of byte 0,
        // via RUNA/RUNB prefix) + alternating literals so sym_open_compact admits it.
        // 40 = 0b101000 -> RUNA/RUNB encoding of 40: 40 + 1 = 41 = 0b101001 => bits 0..5: 1,0,0,1,0 => RUNB,RUNA,RUNA,RUNB,RUNA (1+0+0+8+0? wait: use valid block).
        let mut syms = vec![0u8; 6]; // RUNA x6 = 63 copies of byte 0
        for i in 0..200u16 {
            syms.push(((i % 5) + 2) as u8);
        }

        // Scalar kernel must cleanly return Ok(None) without modifying syms.
        let b = make_compact(syms.clone(), 10, 100_000);
        let mut r = Runs::default();
        assert_eq!(
            try_front_split16_compact(&b, &mut r, Kernels::scalar()),
            Ok(None)
        );

        // max_len == 0 or > 900_000 cleanly falls back.
        let b0 = make_compact(syms.clone(), 0, 0);
        assert_eq!(
            try_front_split16_compact(&b0, &mut r, Kernels::detect()),
            Ok(None)
        );
        let bbig = make_compact(syms.clone(), 0, 900_001);
        assert_eq!(
            try_front_split16_compact(&bbig, &mut r, Kernels::detect()),
            Ok(None)
        );

        // pos256 non-empty cleanly falls back.
        let mut b256 = make_compact(syms.clone(), 0, 100_000);
        b256.syms.pos256.push(0);
        assert_eq!(
            try_front_split16_compact(&b256, &mut r, Kernels::detect()),
            Ok(None)
        );

        // Non-injective seq_to_unseq cleanly falls back.
        let mut bnoninj = make_compact(syms.clone(), 0, 100_000);
        bnoninj.seq_to_unseq[1] = bnoninj.seq_to_unseq[0];
        assert_eq!(
            try_front_split16_compact(&bnoninj, &mut r, Kernels::detect()),
            Ok(None)
        );

        // Overflowing block (max_len < actual n) falls back cleanly to Ok(None) so front_compact
        // produces the exact BlockOverflow error.
        let bover = make_compact(syms.clone(), 0, 10);
        assert_eq!(
            try_front_split16_compact(&bover, &mut r, Kernels::detect()),
            Ok(None)
        );

        // BadOrigPtr matches front_compact error when split16 runs (x86_64 AVX2).
        let mut r_ref = Runs::default();
        let b_ok = make_compact(syms.clone(), 0, 100_000);
        let n_ref = crate::runs::front_compact(&b_ok, &mut r_ref, Kernels::detect()).unwrap();
        let b_bad_p = make_compact(syms.clone(), n_ref as u32, 100_000);
        let res_bad_p = try_front_split16_compact(&b_bad_p, &mut r, Kernels::detect());
        if Kernels::detect().avx2 {
            // Either BadOrigPtr (if sym_open_compact admitted) or Ok(None) (fallback catches it).
            assert!(
                matches!(res_bad_p, Err(ErrorKind::BadOrigPtr) | Ok(None)),
                "unexpected result for bad orig_ptr: {:?}",
                res_bad_p
            );
        }

        // Verify front_split16_avx2 directly against front_compact for orig_ptr at strip start,
        // middle, and end on x86_64 AVX2 hosts.
        #[cfg(target_arch = "x86_64")]
        if Kernels::detect().avx2
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
        {
            let expected_col = expand_records(r_ref.records());
            for &p in &[0u32, 31, 62, 63, (n_ref - 1) as u32] {
                let bp = make_compact(syms.clone(), p, 100_000);
                let mut rs = Runs::default();
                let (n_got, _) = unsafe { front_split16_avx2(&bp, &bp.syms.bytes, &mut rs) }
                    .expect("valid block must succeed");
                assert_eq!(n_got, n_ref);
                let mut mat_runs = Vec::new();
                let mut mat_counts = [0u32; 256];
                rs.split.materialize_cap127(&mut mat_runs, &mut mat_counts);
                assert!(is_canonical_injective(&mat_runs));
                assert_eq!(expand_records(&mat_runs), expected_col);
                assert_eq!(mat_runs, r_ref.records());
            }
        }
    }
}
