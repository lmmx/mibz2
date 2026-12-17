"""Angle 1 breakthrough prototype:
  - BASE:                 unmodified 0.5.33 Qbase (`attempt_budget`)
  - A1_M1_ZERO_OUTQ_LF:   zero OutQ16, sequential AVX2 backward-LF wiring, tape-level RLE1 edit,
                          reverse-tape hoisted fast emit (keeps `induced_out_scratch_flat` w/o RleMeta)
  - A1_M2_FUSED_MTF:      A1_M1 + fuses Pass 1 (thin counts, thick strips, mark, thin_runs) directly
                          into `runs::front_avx2_compact` (eliminates Pass 1 & records_injective!)
  - A1_M3_ZERO_ELIM_TRACE: A1_M2 + replaces node build, doubly-linked elimination, FlatSlice, and
                          assign_bottom with compact 8-byte Tile + u128-register direct trace!

Every arm is verified 100% byte-for-byte against `mibz2::decode_parallel` on Wikidata x4
(838,800,784 B) before timing, at both W=4 and W=1. Zero edits to committed `src/`.
"""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-angle1")

ANGLE1_MOD = r'''
/// Research only (ten-gbs-four-angles): Angle 1 mode switch and stage timers.
#[doc(hidden)]
pub mod angle1_probe {
    use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};

    pub const MODE_BASE: u8 = 0;
    pub const MODE_M1_ZERO_OUTQ_LF: u8 = 1;
    pub const MODE_M2_FUSED_MTF: u8 = 2;
    pub const MODE_M3_ZERO_ELIM_TRACE: u8 = 3;

    pub static MODE: AtomicU8 = AtomicU8::new(MODE_BASE);
    pub static ACCEPTED: AtomicU64 = AtomicU64::new(0);
    pub static TRACE_USED: AtomicU64 = AtomicU64::new(0);
    pub static TRACE_FALLBACK: AtomicU64 = AtomicU64::new(0);
    pub static TRACE_STEPS: AtomicU64 = AtomicU64::new(0);

    // Optional fine per-stage CPU timers (ns) for diagnostic attribution
    pub const N_STAGES: usize = 7;
    pub const STAGE_NAMES: [&str; N_STAGES] = [
        "mtf_pass1", "induce_or_trace", "wire", "chase", "tape_rle", "emit", "other_plan",
    ];
    pub static STAGE_NS: [AtomicU64; N_STAGES] = [const { AtomicU64::new(0) }; N_STAGES];
    pub static TIMERS_ON: AtomicU8 = AtomicU8::new(0);

    #[repr(C)]
    struct Ts { s: i64, ns: i64 }
    extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
    #[inline(always)]
    pub fn tnow() -> u64 {
        if TIMERS_ON.load(Relaxed) == 0 { return 0; }
        let mut t = Ts { s: 0, ns: 0 };
        unsafe { clock_gettime(3, &mut t) };
        t.s as u64 * 1_000_000_000 + t.ns as u64
    }
    #[inline(always)]
    pub fn tadd(stage: usize, start: u64) {
        if start != 0 {
            let end = tnow();
            STAGE_NS[stage].fetch_add(end.saturating_sub(start), Relaxed);
        }
    }
    pub fn reset_stats() {
        ACCEPTED.store(0, Relaxed);
        TRACE_USED.store(0, Relaxed);
        TRACE_FALLBACK.store(0, Relaxed);
        TRACE_STEPS.store(0, Relaxed);
        for s in &STAGE_NS { s.store(0, Relaxed); }
    }
    pub fn mode() -> u8 { MODE.load(Relaxed) }

    pub fn attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(
            data,
            workers,
            crate::placed::contiguous::MAX_OUTPUT,
        )
    }

    pub fn attempt_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
        crate::placed::contiguous::try_decode_into(data, dst, workers)
    }
}
'''

# ---------------------------------------------------------------------------
# 1. Fused MTF + Pass1 (for M2 & M3) in src/runs.rs
# ---------------------------------------------------------------------------
FUSED_MTF_CODE = r'''
/// Fused MTF+RLE2 + Open Pass 1 (Angle 1 M2/M3):
/// Emits ONLY thin runs (`1 <= w <= 16`, plus the single retained row if `orig_ptr` lies
/// inside a thick run) into `thin_runs`, collects thick strips directly into `strips` (`3 * ns` u32s),
/// and counts `thin`, `thick`, `thick_rows`, `m`, `mark`, `mark_byte` in ONE pass with ZERO OutQ16.
/// Returns `Some(FusedFront)` if admitted and injective; `None` falls back to stock `front_compact`.
pub(crate) struct FusedFront {
    pub(crate) n: usize,
    pub(crate) m: u32,
    pub(crate) ns: usize,
    pub(crate) mark: u32,
    pub(crate) mark_byte: u8,
    pub(crate) thin: [u32; 256],
    pub(crate) thick: [u32; 256],
    pub(crate) thick_rows: [u32; 256],
}

pub(crate) fn front_fused_open_compact(
    b: &crate::block::CompactSymbols,
    r: &mut Runs,
    strips: &mut Vec<u32>,
    k: Kernels,
) -> Option<FusedFront> {
    if !b.syms.pos256.is_empty() || !seq_is_injective(&b.seq_to_unseq, b.eob) {
        return None;
    }
    let bytes = &b.syms.bytes;
    let end = bytes.len();
    if end == 0 || b.max_len >= (1 << 24) {
        return None;
    }
    // Check Open admission cheaply: full blocks (>= 65536 max_len)
    if b.max_len < 65_536 {
        return None;
    }
    #[cfg(target_arch = "x86_64")]
    if k.avx2 && std::is_x86_feature_detected!("bmi1") && std::is_x86_feature_detected!("bmi2") {
        // SAFETY: AVX2 + BMI1 + BMI2 verified.
        return unsafe { front_fused_avx2_u8(b, bytes, r, strips) };
    }
    let _ = (r, strips, k);
    None
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2")]
#[inline(never)]
unsafe fn front_fused_avx2_u8(
    b: &crate::block::CompactSymbols,
    bytes: &[u8],
    f: &mut Runs,
    strips: &mut Vec<u32>,
) -> Option<FusedFront> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    const OPEN_LIMIT: u64 = 16;
    let end = bytes.len();
    let sp = bytes.as_ptr();

    // Pass 1: build `lit` and `one` bitmaps from compact u8 symbols (same as front_avx2_u8)
    let words = end / 64 + 1;
    let want = words + 2;
    if f.lit.len() < want {
        f.lit.resize(want, 0);
        f.one.resize(want, 0);
    }
    let litp = f.lit.as_mut_ptr();
    let onep = f.one.as_mut_ptr();
    let v1 = _mm256_set1_epi8(1);
    let v0 = _mm256_setzero_si256();
    let mut i = 0usize;
    let mut wi = 0usize;
    while i + 64 <= end {
        let a = _mm256_loadu_si256(sp.add(i) as *const __m256i);
        let b2 = _mm256_loadu_si256(sp.add(i + 32) as *const __m256i);
        let la = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(a, v1), v1)) as u32 as u64;
        let lb = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(b2, v1), v1)) as u32 as u64;
        let oa = _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, v0)) as u32 as u64;
        let ob = _mm256_movemask_epi8(_mm256_cmpeq_epi8(b2, v0)) as u32 as u64;
        *litp.add(wi) = !(la | (lb << 32));
        *onep.add(wi) = !(oa | (ob << 32));
        i += 64;
        wi += 1;
    }
    let mut lw = 0u64;
    let mut ow = 0u64;
    let rem = end - i;
    for j in 0..rem {
        let s = *sp.add(i + j);
        if s >= 2 { lw |= 1u64 << j; }
        if s != 0 { ow |= 1u64 << j; }
    }
    // Sentinel bit at `end`: `one` bit set (for leading-one of last run), `lit` bit 0.
    ow |= 1u64 << rem;
    *litp.add(wi) = lw;
    *onep.add(wi) = ow;
    *litp.add(wi + 1) = 0;
    *onep.add(wi + 1) = 0;
    *litp.add(wi + 2) = 0;
    *onep.add(wi + 2) = 0;

    // Pass 2: MTF + RLE2 + direct Open Pass 1 (thin_runs + strips + thin/thick counts + mark)!
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows { _data: [u8; 224] }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
        24, 25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();

    // Reserve thin_runs (at most end + 2 entries — never exceeds literal count + 2)
    f.runs.clear();
    f.runs.reserve(end + 4);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;

    // Pre-size strips buffer in `edges` (max 3 * 32768 u32s = 384 KiB, grows if needed)
    let cap_strips_init = 16_384usize;
    if strips.len() < 3 * cap_strips_init {
        strips.resize(3 * cap_strips_init, 0);
    }

    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    let mut ns = 0usize;
    let mut m_ret = 0u32;
    let mut pos = 0u32;
    let p = b.orig_ptr;
    let mut mark = 0u32;
    let mut mark_byte = 0u8;
    let max_len = b.max_len as u64;
    let mut total_n = 0u64;

    macro_rules! push_strip {
        ($c:expr, $x:expr, $w:expr) => {{
            let a = $c as usize;
            let at = 3 * ns;
            if strips.len() < at + 3 {
                strips.resize((at + 3).max(strips.len() * 2), 0);
            }
            let sp_ptr = strips.as_mut_ptr().add(at);
            *sp_ptr = $x;
            *sp_ptr.add(1) = thin[a] + thick_rows[a];
            *sp_ptr.add(2) = (($w) << 8) | ($c as u32);
            ns += 1;
            thick[a] += 1;
            thick_rows[a] += $w;
        }};
    }

    macro_rules! emit_run {
        ($c:expr, $w64:expr, $span:expr) => {{
            let c: u64 = $c;
            let w64: u64 = $w64;
            if $span > 22 {
                return None;
            }
            total_n += w64;
            if total_n > max_len {
                return None;
            }
            let w = w64 as u32;
            let a = c as usize;
            if w64 <= OPEN_LIMIT {
                if p.wrapping_sub(pos) < w {
                    mark = m_ret + (p - pos);
                    mark_byte = c as u8;
                }
                *(out as *mut u8) = w as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                thin[a] += w;
                m_ret += w;
                pos += w;
            } else {
                if p.wrapping_sub(pos) >= w {
                    push_strip!(c, pos, w);
                } else {
                    let end_p = pos + w;
                    if pos < p {
                        push_strip!(c, pos, p - pos);
                    }
                    mark = m_ret;
                    mark_byte = c as u8;
                    *(out as *mut u8) = 1u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                    thin[a] += 1;
                    m_ret += 1;
                    if p + 1 < end_p {
                        push_strip!(c, p + 1, end_p - p - 1);
                    }
                }
                pos += w;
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
                if wi == last { break None; }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        emit_run!(*s2u.as_ptr() as u64, open_len, q + 1);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b2 = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c2 = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b2));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c2), _mm_shuffle_epi8(f0, d));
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
                emit_run!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                emit_run!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }

    let n = total_n as usize;
    if n < 65_536 || (p as usize) >= n || m_ret == 0 {
        return None;
    }
    // Check Open admission caps (match OpenCellsOf::cap: m <= 256_000 && m <= 0.27*n && ns <= 16_384)
    let thin_recs = out.offset_from(out0) as usize;
    let total_runs = thin_recs + ns;
    if total_runs * 64 < n || total_runs * 100 >= 21 * n {
        return None;
    }
    if total_runs * 10 >= n {
        if m_ret > 256_000.min((n as u64 * 27 / 100) as u32) || ns > 16_384 {
            return None;
        }
    }
    f.runs.set_len(thin_recs);
    Some(FusedFront {
        n,
        m: m_ret,
        ns,
        mark,
        mark_byte,
        thin,
        thick,
        thick_rows,
    })
}
'''

# ---------------------------------------------------------------------------
# 2. Angle 1 Open kernel methods (Zero-OutQ16 Pass 1, Zero-Elim Tile-Reg Trace,
#    Sequential AVX2 Backward-LF Wiring) in src/open.rs
# ---------------------------------------------------------------------------
OPEN_ANGLE1_CODE = r'''
/// Compact 8-byte tile for Zero-Elimination direct register-trace (Angle 1 M3):
/// `delta_sym = ((delta as i32) << 9) as u32 | (sym & 0x1FF)`, with `sym == 256` for TERMINAL.
#[derive(Clone, Copy, Default)]
struct Tile8 {
    end: u32,
    delta_sym: u32,
}

#[derive(Clone, Copy, Default)]
struct BandCur {
    idx: u32,
    rem: u32,
    dst_cur: u32,
    code_sh: u32,
}

impl Kernel {
    /// Zero-OutQ16 Pass 1 over `records` (Angle 1 M1): counts `thin/thick/thick_rows`,
    /// locates `mark`, and pushes thick strips into `self.edges[0..3*ns]` + thin runs into `thin_out`.
    fn pass1_zero_outq(
        &mut self,
        records: &[u16],
        injective: bool,
        p: u32,
        cap: Cap,
        thin_out: &mut Vec<u16>,
    ) -> Option<(First, usize)> {
        thin_out.clear();
        thin_out.reserve(records.len());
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
        let mut thin = [0u32; 256];
        let mut m = 0u32;
        let mut pos = 0u32;

        if injective {
            let mut i = 0usize;
            let len = records.len();
            while i < len {
                let rec = records[i];
                let mut w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    if p.wrapping_sub(pos) < w {
                        st.mark = m + (p - pos);
                        st.mark_byte = a as u8;
                    }
                    thin_out.push(rec);
                    thin[a] += w;
                    m += w;
                    pos += w;
                } else {
                    if w == 127 {
                        let c_hi = rec & 0xFF00;
                        while i < len && (records[i] & 0xFF00) == c_hi {
                            w += u32::from(records[i] & 0xFF);
                            i += 1;
                            st.merged += 1;
                        }
                    }
                    if p.wrapping_sub(pos) >= w {
                        st.push_strip(a as u8, pos, w, thin[a]);
                    } else {
                        let end_p = pos + w;
                        if pos < p {
                            st.push_strip(a as u8, pos, p - pos, thin[a]);
                        }
                        st.mark = m;
                        st.mark_byte = a as u8;
                        thin_out.push(((a as u16) << 8) | 1);
                        thin[a] += 1;
                        m += 1;
                        if p + 1 < end_p {
                            st.push_strip(a as u8, p + 1, end_p - p - 1, thin[a]);
                        }
                    }
                    pos += w;
                }
            }
        } else {
            maximal(records, |c, rpos, w| {
                let a = usize::from(c);
                if w <= LIMIT {
                    if p.wrapping_sub(rpos) < w {
                        st.mark = m + (p - rpos);
                        st.mark_byte = c;
                    }
                    thin_out.push(((c as u16) << 8) | (w as u16));
                    thin[a] += w;
                    m += w;
                } else if p.wrapping_sub(rpos) >= w {
                    st.push_strip(c, rpos, w, thin[a]);
                } else {
                    let end_p = rpos + w;
                    if rpos < p {
                        st.push_strip(c, rpos, p - rpos, thin[a]);
                    }
                    st.mark = m;
                    st.mark_byte = c;
                    thin_out.push(((c as u16) << 8) | 1);
                    thin[a] += 1;
                    m += 1;
                    if p + 1 < end_p {
                        st.push_strip(c, p + 1, end_p - p - 1, thin[a]);
                    }
                }
            });
        }
        if m == 0 || m > cap.m || st.ns > cap.strips {
            return None;
        }
        Some((
            First {
                thick_rows: st.thick_rows,
                thin,
                thick: st.thick,
                m,
                mark: st.mark,
                mark_byte: st.mark_byte,
                runs: records.len() - st.merged,
            },
            st.ns,
        ))
    }

    /// Zero-Node, Zero-Elimination Compact 8-Byte Tile + u128-Register Direct Trace (Angle 1 M3).
    /// Returns `Some(cursors)` on success, or `None` on adversarial spiral (caller falls back to OSF).
    #[inline(never)]
    fn trace_zero_elim_reg(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        first: &[u32; 256],
        all: &[u32; 256],
        write: &[u32; 256],
        tiles8: &mut Vec<Tile8>,
        dir: &mut Vec<u32>,
    ) -> Option<[usize; 256]> {
        // Step 1: Build compact 8-byte tiles from strips_raw[0..3*ns] (already in L-order!).
        tiles8.clear();
        tiles8.reserve(2 * ns + 2);
        let mut last_x = 0u32;
        let mut retained_x = 0u32;
        let mut widest = 0u32;
        let strips_raw = &self.edges[..3 * ns];
        for i in 0..ns {
            let from = strips_raw[3 * i];
            let to = strips_raw[3 * i + 1];
            let w_and_c = strips_raw[3 * i + 2];
            let byte = w_and_c & 0xFF;
            let width = w_and_c >> 8;
            widest = widest.max(width);
            if from > last_x {
                let delta = (retained_x as i32 - last_x as i32) << 9;
                tiles8.push(Tile8 {
                    end: from,
                    delta_sym: (delta as u32) | 256,
                });
                retained_x += from - last_x;
            }
            last_x = from + width;
            let delta = (to as i32 - from as i32) << 9;
            tiles8.push(Tile8 {
                end: last_x,
                delta_sym: (delta as u32) | byte,
            });
        }
        if last_x < n {
            let delta = (retained_x as i32 - last_x as i32) << 9;
            tiles8.push(Tile8 {
                end: n,
                delta_sym: (delta as u32) | 256,
            });
        }
        // Refuse spirals cheaply before tracing
        if widest > 32_768 {
            return None;
        }
        // Build 64-row directory (14k u32s = 56 KiB)
        let dir_len = (n as usize + 63) >> 6;
        dir.clear();
        dir.reserve(dir_len);
        let mut ti = 0u32;
        let mut x = 0u32;
        while x < n {
            while tiles8[ti as usize].end <= x {
                ti += 1;
            }
            dir.push(ti);
            x += 64;
        }

        // Step 2: Reset inline16/lens/spelling/bands; use dead tail of edges for 4 KiB LONG dedup
        self.bands.clear();
        self.spelling.clear();
        self.inline16.clear();
        self.lens.clear();
        self.inline16.resize(256, [0u8; INLINE]);
        for (b, slot) in self.inline16.iter_mut().enumerate() {
            slot[0] = b as u8;
        }
        self.lens.resize(256, 1);

        const LONG_TABLE: usize = 1024;
        let mut long_table = [0u32; LONG_TABLE];
        let step_cap = (m as usize).saturating_mul(8).max(65_536);
        let mut total_steps = 0usize;

        let mut cursors = [0usize; 256];
        let mut k = 0u32;
        let mut si = 0usize;
        let t_ptr = tiles8.as_ptr();
        let d_ptr = dir.as_ptr();

        for a in 0..256 {
            cursors[a] = self.bands.len();
            let mut fx = first[a];
            let f_end_bucket = fx + all[a];
            let si_end = write[a] as usize;
            // Trace each F-gap `[fx, gap_end)` between thick strips in F-order
            loop {
                let (gap_end, next_fx) = if si < si_end {
                    let idx = self.edges[3 * ns + si] as usize;
                    let s_to = self.edges[3 * idx + 1];
                    let s_w = self.edges[3 * idx + 2] >> 8;
                    si += 1;
                    (s_to, s_to + s_w)
                } else {
                    (f_end_bucket, f_end_bucket)
                };
                let mut x0 = fx;
                while x0 < gap_end {
                    let mut width = gap_end - x0;
                    let mut cx = x0;
                    let mut acc: u128 = 0;
                    let mut height = 0usize;
                    let mut sp_start = 0usize;
                    let exit = loop {
                        // SAFETY: `cx < n` holds by BWT bijection; `dir` covers `0..n` at stride 64,
                        // and `tiles8` ends at `n` so the scan always terminates in bounds.
                        let t = unsafe {
                            let mut q = *d_ptr.add((cx >> 6) as usize) as usize;
                            while cx >= (*t_ptr.add(q)).end {
                                q += 1;
                            }
                            *t_ptr.add(q)
                        };
                        let slack = t.end - cx;
                        if slack < width {
                            width = slack;
                        }
                        let delta = (t.delta_sym as i32) >> 9;
                        cx = (cx as i32 + delta) as u32;
                        let sym = t.delta_sym & 0x1FF;
                        total_steps += 1;
                        if sym == 256 {
                            break cx;
                        }
                        if height < INLINE - 1 {
                            acc = (acc << 8) | (sym as u128);
                            height += 1;
                        } else {
                            if height == INLINE - 1 {
                                sp_start = self.spelling.len();
                                let cur = acc.to_le_bytes();
                                // `cur[0..15]` is already reversed `[s14, s13, ..., s0]`; push in forward
                                // trace order `[s0..s14]` so final `.reverse()` restores exact word!
                                for idx_b in (0..INLINE - 1).rev() {
                                    self.spelling.push(cur[idx_b]);
                                }
                            }
                            self.spelling.push(sym as u8);
                            height += 1;
                            if total_steps > step_cap {
                                return None;
                            }
                        }
                    };
                    let code = if height == 0 {
                        a as u32
                    } else if height < INLINE {
                        let mut arr = acc.to_le_bytes();
                        arr[height] = a as u8;
                        let code = self.lens.len() as u32;
                        self.inline16.push(arr);
                        self.lens.push((height + 1) as u8);
                        code
                    } else {
                        self.spelling[sp_start..].reverse();
                        self.spelling.push(a as u8);
                        let bytes = &self.spelling[sp_start..];
                        // FNV/sampled hash for 1024-entry LONG dedup
                        let part = |off: usize| u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap());
                        let h = part(0).wrapping_mul(0xBF58_476D_1CE4_E5B9)
                            ^ part(bytes.len() - 8).rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
                            ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                        let idx = ((h ^ (h >> 30)) as usize) & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && self.lens[old] == LONG
                            && long_word(&self.inline16[old], &self.spelling) == bytes
                        {
                            self.spelling.truncate(sp_start);
                            old as u32
                        } else {
                            let code = self.lens.len() as u32;
                            self.inline16.push(long_slot(sp_start as u32, self.spelling.len() as u32));
                            self.lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    };
                    self.bands.push(Band::new(k + width, exit, code));
                    k += width;
                    x0 += width;
                }
                if gap_end == f_end_bucket {
                    break;
                }
                fx = next_fx;
            }
        }
        debug_assert_eq!(k, m);
        crate::angle1_probe::TRACE_STEPS.fetch_add(total_steps as u64, std::sync::atomic::Ordering::Relaxed);
        Some(cursors)
    }
}

/// Sequential AVX2 Backward-LF wiring: writes `edges[0..m]` in strictly ascending sequential
/// order from `thin_runs` using a 4 KiB L1d-resident `cur[256]` band cursor array.
/// ZERO OutQ16 readback, ZERO scattered writes into `edges`!
#[inline(never)]
fn wire_bwd_edges_seq(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    bits: u32,
    edges: &mut [u32],
    avx2: bool,
) {
    let mut cur = [BandCur::default(); 256];
    for a in 0..256 {
        let start = cursors[a];
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        if start < end {
            let b = bands[start];
            let prev_k = if start == 0 { 0 } else { bands[start - 1].end() };
            cur[a] = BandCur {
                idx: start as u32,
                rem: b.end() - prev_k,
                dst_cur: b.dst(),
                code_sh: b.code() << bits,
            };
        }
    }
    #[cfg(target_arch = "x86_64")]
    if avx2 && edges.len() >= m + 16 {
        // SAFETY: AVX2 verified and `edges` has >= m + 16 slack u32 slots for 16-wide stores.
        unsafe { wire_bwd_edges_seq_avx2(thin_runs, bands, &mut cur, bits, edges) };
        return;
    }
    let _ = avx2;
    let mut j = 0usize;
    for &rec in thin_runs {
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let c = &mut cur[a];
        if w <= c.rem {
            let mut val = c.code_sh | c.dst_cur;
            for e in &mut edges[j..j + w as usize] {
                *e = val;
                val += 1;
            }
            c.dst_cur += w;
            c.rem -= w;
            j += w as usize;
        } else {
            while w > 0 {
                let take = w.min(c.rem);
                let mut val = c.code_sh | c.dst_cur;
                for e in &mut edges[j..j + take as usize] {
                    *e = val;
                    val += 1;
                }
                c.dst_cur += take;
                c.rem -= take;
                j += take as usize;
                w -= take;
                if c.rem == 0 {
                    let ni = c.idx as usize + 1;
                    if ni < bands.len() {
                        let prev_end = bands[c.idx as usize].end();
                        let nb = bands[ni];
                        c.idx = ni as u32;
                        c.rem = nb.end() - prev_end;
                        c.dst_cur = nb.dst();
                        c.code_sh = nb.code() << bits;
                    }
                }
            }
        }
    }
    debug_assert_eq!(j, m);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn wire_bwd_edges_seq_avx2(
    thin_runs: &[u16],
    bands: &[Band],
    cur: &mut [BandCur; 256],
    bits: u32,
    edges: &mut [u32],
) {
    use std::arch::x86_64::*;
    let iota0 = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let iota1 = _mm256_setr_epi32(8, 9, 10, 11, 12, 13, 14, 15);
    let mut dst = edges.as_mut_ptr();
    for &rec in thin_runs {
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let c = cur.get_unchecked_mut(a);
        if w <= c.rem {
            let base = c.code_sh | c.dst_cur;
            if w <= 8 {
                let v = _mm256_add_epi32(_mm256_set1_epi32(base as i32), iota0);
                _mm256_storeu_si256(dst as *mut __m256i, v);
            } else {
                let vb = _mm256_set1_epi32(base as i32);
                _mm256_storeu_si256(dst as *mut __m256i, _mm256_add_epi32(vb, iota0));
                _mm256_storeu_si256(dst.add(8) as *mut __m256i, _mm256_add_epi32(vb, iota1));
            }
            c.dst_cur += w;
            c.rem -= w;
            dst = dst.add(w as usize);
        } else {
            while w > 0 {
                let take = w.min(c.rem);
                let mut val = c.code_sh | c.dst_cur;
                for t in 0..take as usize {
                    *dst.add(t) = val;
                    val += 1;
                }
                c.dst_cur += take;
                c.rem -= take;
                dst = dst.add(take as usize);
                w -= take;
                if c.rem == 0 {
                    let ni = c.idx as usize + 1;
                    if ni < bands.len() {
                        let prev_end = bands.get_unchecked(c.idx as usize).end();
                        let nb = *bands.get_unchecked(ni);
                        c.idx = ni as u32;
                        c.rem = nb.end() - prev_end;
                        c.dst_cur = nb.dst();
                        c.code_sh = nb.code() << bits;
                    }
                }
            }
        }
    }
}
'''

# ---------------------------------------------------------------------------
# 3. Reverse-Tape Program::capture_bwd_lf, tape-level RLE1 edit, and fast reverse emit
#    in src/open/out_tail_tour/program.rs
# ---------------------------------------------------------------------------
PROGRAM_ANGLE1_CODE = r'''
    /// Capture backward-LF `edges`: chases `edges_LF`, flattens pages in forward output order
    /// (codes within each page stored in reverse order), runs exact linear-tape RLE1 length+edit,
    /// and returns exact post-RLE1 length `end`.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn capture_bwd_lf(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        scratch: &mut Vec<u8>,
    ) -> Option<usize> {
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.lens.len() + 2 > stop as usize
        {
            return None;
        }

        let t_ch = crate::angle1_probe::tnow();
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        crate::angle1_probe::tadd(3, t_ch);

        let t_rle = crate::angle1_probe::tnow();
        // Flatten segment pages into forward output order:
        // Backward chase recorded segments `segments[0..N]` in reverse order, and pages within
        // each segment in reverse order. So iterating segments N-1..=0 and each segment's pages
        // in reverse gives pages in exact forward output order!
        self.rev_pages.clear();
        let mut seg_tmp: Vec<(u16, u16)> = Vec::with_capacity(16);
        for &(first, last, count) in self.segments.iter().rev() {
            seg_tmp.clear();
            let mut p = first;
            loop {
                let words = if p == last { count } else { PAGE_CODES as u16 };
                seg_tmp.push((p, words));
                if p == last { break; }
                p = self.arena.next_page[usize::from(p)];
            }
            for &pair in seg_tmp.iter().rev() {
                self.rev_pages.push(pair);
            }
        }

        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);

        let end = self.edit_rle1_on_rev_tape(scratch, n, stop as usize)?;
        crate::angle1_probe::tadd(4, t_rle);
        if end == 0 || end > 2 * n {
            return None;
        }
        self.len = end;
        self.is_rev = true;
        crate::angle1_probe::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(end)
    }

    /// Exact single-pass RLE1 quartet scanner & in-place editor on the linear reverse-code tape.
    /// Zero RleMeta, zero AaBand, zero interval_rle binary searches!
    #[inline(never)]
    fn edit_rle1_on_rev_tape(&mut self, scratch: &mut [u8], raw_n: usize, stop: usize) -> Option<usize> {
        #[derive(Clone, Copy, Default)]
        struct WordMeta {
            first: u8,
            last: u8,
            pref: u8,
            suff: u8,
            has_int: u8,
            _pad: [u8; 3],
        }
        let n_codes = self.widths.len();
        let mut meta = vec![WordMeta::default(); n_codes];
        for w in 256..n_codes {
            let l = self.widths[w];
            let bytes = if l == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(l)]
            };
            if bytes.is_empty() { continue; }
            let first = bytes[0];
            let last = bytes[bytes.len() - 1];
            let mut pref = 1u8;
            while (pref as usize) < bytes.len() && pref < 4 && bytes[pref as usize] == first {
                pref += 1;
            }
            let mut suff = 1u8;
            while (suff as usize) < bytes.len() && suff < 4 && bytes[bytes.len() - 1 - suff as usize] == last {
                suff += 1;
            }
            let has_int = if bytes.len() >= 4 && crate::crc::has_rle1_quartet(bytes) { 1 } else { 0 };
            meta[w] = WordMeta { first, last, pref, suff, has_int, _pad: [0; 3] };
        }

        // Collect all code positions `(pi, ci)` (page index in `rev_pages`, code index `count-1..=0`)
        // that participate in any quartet window! In the 99.99% common case there are ~0-20 hits/block.
        let mut hits: Vec<(usize, usize)> = Vec::new();
        let scratch_len = scratch.len();
        let mut prev_b: u16 = 256;
        let mut run: u8 = 0;
        let mut run_start_pi: usize = 0;
        let mut run_start_ci: usize = 0;

        for (pi, &(page_id, count)) in self.rev_pages.iter().enumerate() {
            let base = page_start(scratch_len, page_id, U16_PAGE_BYTES);
            let raw = &scratch[base..base + usize::from(count) * 2];
            let mut ci = usize::from(count);
            while ci > 0 {
                ci -= 1;
                let w = u16::from_le_bytes([raw[ci * 2], raw[ci * 2 + 1]]) as usize;
                if w < 256 {
                    if w as u16 == prev_b {
                        run += 1;
                        if run == 4 {
                            hits.push((run_start_pi, run_start_ci));
                            // Skip recording overlapping hits until reset; the exact window pass handles everything
                            run = 0;
                            prev_b = 256;
                        }
                    } else {
                        prev_b = w as u16;
                        run = 1;
                        run_start_pi = pi;
                        run_start_ci = ci;
                    }
                } else {
                    // SAFETY: `w < n_codes == meta.len()`
                    let wm = unsafe { *meta.get_unchecked(w) };
                    if wm.has_int != 0 {
                        let start = if wm.first as u16 == prev_b && run > 0 {
                            (run_start_pi, run_start_ci)
                        } else {
                            (pi, ci)
                        };
                        hits.push(start);
                        // Conservative: reset so exact pass handles any carry out of this word
                        prev_b = wm.last as u16;
                        run = wm.suff;
                        run_start_pi = pi;
                        run_start_ci = ci;
                    } else if wm.first as u16 == prev_b && run + wm.pref >= 4 {
                        hits.push((run_start_pi, run_start_ci));
                        prev_b = wm.last as u16;
                        run = wm.suff;
                        run_start_pi = pi;
                        run_start_ci = ci;
                    } else {
                        // Fast path: no quartet!
                        let wlen = usize::from(self.widths[w]);
                        if wlen != usize::from(LONG) && wm.pref as usize == wlen && wm.first as u16 == prev_b {
                            // Whole word extends current run
                            run = (run + wm.pref).min(4);
                        } else {
                            prev_b = wm.last as u16;
                            run = wm.suff;
                            run_start_pi = pi;
                            run_start_ci = ci;
                        }
                    }
                }
            }
        }

        if hits.is_empty() {
            return Some(raw_n);
        }

        // Allocate one EMPTY_CODE (len == 0) for splicing multi-code RLE1 edits
        let empty_code = self.widths.len();
        if empty_code >= stop { return None; }
        self.slots.push([0u8; INLINE]);
        self.widths.push(0);

        // Helper to advance linear tape cursor `(pi, ci)` forward by 1 code
        let rev_pages_len = self.rev_pages.len();
        let next_pos = |pi: usize, ci: usize, rev_pages: &[(u16, u16)]| -> Option<(usize, usize)> {
            if ci > 0 {
                Some((pi, ci - 1))
            } else if pi + 1 < rev_pages_len {
                let mut np = pi + 1;
                while np < rev_pages_len && rev_pages[np].1 == 0 {
                    np += 1;
                }
                if np < rev_pages_len {
                    Some((np, usize::from(rev_pages[np].1) - 1))
                } else {
                    None
                }
            } else {
                None
            }
        };

        let mut delta_len: isize = 0;
        let mut cursor_done_pi = 0usize;
        let mut cursor_done_ci = usize::MAX; // already edited strictly before this position
        let mut raw_buf: Vec<u8> = Vec::with_capacity(128);
        let mut exp_buf: Vec<u8> = Vec::with_capacity(512);
        let mut consumed: Vec<(usize, usize)> = Vec::with_capacity(16);

        let before_or_eq = |a: (usize, usize), b: (usize, usize)| -> bool {
            a.0 < b.0 || (a.0 == b.0 && a.1 >= b.1)
        };

        for &(h_pi, h_ci) in &hits {
            if cursor_done_ci != usize::MAX && before_or_eq((h_pi, h_ci), (cursor_done_pi, cursor_done_ci)) {
                continue;
            }
            raw_buf.clear();
            exp_buf.clear();
            consumed.clear();

            // Run exact byte-level RLE1 state machine starting at `(h_pi, h_ci)` until we have
            // consumed at least one complete quartet AND exited any active run of >= 1 byte
            // (so the boundary after the last consumed code cannot split a quartet!).
            let mut cur = Some((h_pi, h_ci));
            let mut st_prev: u16 = 256;
            let mut st_run: u8 = 0;
            let mut pending_count = false;
            let mut saw_quartet = false;

            while let Some((pi, ci)) = cur {
                let page_id = self.rev_pages[pi].0;
                let base = page_start(scratch_len, page_id, U16_PAGE_BYTES);
                let w = u16::from_le_bytes([scratch[base + ci * 2], scratch[base + ci * 2 + 1]]) as usize;
                let wlen = self.widths[w];
                let wbytes: &[u8] = if wlen == LONG {
                    long_word(&self.slots[w], &self.long)
                } else {
                    &self.slots[w][..usize::from(wlen)]
                };
                consumed.push((pi, ci));
                raw_buf.extend_from_slice(wbytes);
                for &byte in wbytes {
                    if pending_count {
                        let extra = usize::from(byte);
                        exp_buf.resize(exp_buf.len() + extra, st_prev as u8);
                        pending_count = false;
                        st_prev = 256;
                        st_run = 0;
                    } else {
                        exp_buf.push(byte);
                        if byte as u16 == st_prev {
                            st_run += 1;
                            if st_run == 4 {
                                pending_count = true;
                                saw_quartet = true;
                            }
                        } else {
                            st_prev = byte as u16;
                            st_run = 1;
                        }
                    }
                }
                cur = next_pos(pi, ci, &self.rev_pages);
                // Stop once we've finished the quartet AND aren't waiting on a count byte AND
                // next code cannot form a seam quartet with `st_run` (or if `st_run == 0`, always safe!)
                if saw_quartet && !pending_count {
                    if st_run == 0 {
                        break;
                    }
                    // Peek next code: if its first byte != st_prev, we are cleanly decoupled!
                    let safe_stop = match cur {
                        None => true,
                        Some((npi, nci)) => {
                            let npid = self.rev_pages[npi].0;
                            let nbase = page_start(scratch_len, npid, U16_PAGE_BYTES);
                            let nw = u16::from_le_bytes([scratch[nbase + nci * 2], scratch[nbase + nci * 2 + 1]]) as usize;
                            let nfirst = if nw < 256 {
                                nw as u8
                            } else {
                                let nl = self.widths[nw];
                                if nl == 0 { 255u8 } else if nl == LONG { long_word(&self.slots[nw], &self.long)[0] } else { self.slots[nw][0] }
                            };
                            nfirst as u16 != st_prev
                        }
                    };
                    if safe_stop {
                        break;
                    }
                }
                // Safety bound against pathological huge chains -> clean fallback
                if consumed.len() > 256 || exp_buf.len() > 8192 {
                    return None;
                }
            }
            if pending_count {
                // Terminal unfinished quartet -> refuse so stock RunUnfinished error path fires!
                return None;
            }
            if !saw_quartet {
                continue;
            }

            // Create new dictionary code for `exp_buf`
            let new_code = self.widths.len();
            if new_code >= stop { return None; }
            if exp_buf.len() <= INLINE {
                let mut arr = [0u8; INLINE];
                arr[..exp_buf.len()].copy_from_slice(&exp_buf);
                self.slots.push(arr);
                self.widths.push(exp_buf.len() as u8);
            } else {
                let start = self.long.len();
                self.long.extend_from_slice(&exp_buf);
                self.slots.push(super::super::long_slot(start as u32, self.long.len() as u32));
                self.widths.push(LONG);
            }

            // Splice onto tape: first consumed slot gets `new_code`, rest get `empty_code`
            let (fpi, fci) = consumed[0];
            let fbase = page_start(scratch_len, self.rev_pages[fpi].0, U16_PAGE_BYTES);
            let nc_le = (new_code as u16).to_le_bytes();
            scratch[fbase + fci * 2] = nc_le[0];
            scratch[fbase + fci * 2 + 1] = nc_le[1];
            let ec_le = (empty_code as u16).to_le_bytes();
            for &(cpi, cci) in &consumed[1..] {
                let cbase = page_start(scratch_len, self.rev_pages[cpi].0, U16_PAGE_BYTES);
                scratch[cbase + cci * 2] = ec_le[0];
                scratch[cbase + cci * 2 + 1] = ec_le[1];
            }
            delta_len += exp_buf.len() as isize - raw_buf.len() as isize;
            let &(lpi, lci) = consumed.last().unwrap();
            cursor_done_pi = lpi;
            cursor_done_ci = lci;
        }

        let final_len = (raw_n as isize + delta_len).try_into().ok()?;
        Some(final_len)
    }

    /// Fast hoisted reverse-code-tape speller (spells `rev_pages` forward, each page's u16 codes
    /// from `count - 1` down to `0`, directly into `dst` with 16 KiB tile CRC).
    #[inline(never)]
    fn emit_rev_fast(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let t_em = crate::angle1_probe::tnow();
        let mut d = 0usize;
        let mut at = 0usize;
        let mut sum = !0u32;
        let slots = &self.slots;
        let widths = &self.widths;
        let long = &self.long;
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let dst_ptr = dst.as_mut_ptr();
        let dst_len = dst.len();
        let scratch_len = scratch.len();

        for &(page_id, count) in &self.rev_pages {
            let cnt = usize::from(count);
            if cnt == 0 { continue; }
            let base = page_start(scratch_len, page_id, U16_PAGE_BYTES);
            let raw = scratch.get(base..base + cnt * 2)?;
            if d + cnt * INLINE <= dst_len {
                let mut ci = cnt;
                let p_base = raw.as_ptr();
                // 2x-unrolled reverse loop: reads 2 u16 codes at once via u32 load
                while ci >= 2 {
                    ci -= 2;
                    // SAFETY: `ci + 2 <= cnt`, `d + (ci + 2) * INLINE <= dst_len`, codes < widths.len().
                    unsafe {
                        let pair = u32::from_le((p_base.add(ci * 2) as *const u32).read_unaligned());
                        let w0 = (pair >> 16) as usize; // higher index is FIRST in output order!
                        let w1 = (pair & 0xFFFF) as usize;
                        let l0 = *w_ptr.add(w0);
                        let l1 = *w_ptr.add(w1);
                        if ((l0 | l1) & 0x80) == 0 {
                            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_ptr.add(d), INLINE);
                            d += usize::from(l0);
                            std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst_ptr.add(d), INLINE);
                            d += usize::from(l1);
                            continue;
                        }
                        if l0 != LONG {
                            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_ptr.add(d), INLINE);
                            d += usize::from(l0);
                        } else {
                            let b0 = long_word(&slots[w0], long);
                            if d + b0.len() > dst_len { return None; }
                            super::copy_long_slice(&mut dst[d..d + b0.len()], b0);
                            d += b0.len();
                        }
                        if l1 != LONG {
                            if d + INLINE <= dst_len {
                                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst_ptr.add(d), INLINE);
                                d += usize::from(l1);
                            } else {
                                dst.get_mut(d..d + usize::from(l1))?.copy_from_slice(&slots[w1][..usize::from(l1)]);
                                d += usize::from(l1);
                            }
                        } else {
                            let b1 = long_word(&slots[w1], long);
                            if d + b1.len() > dst_len { return None; }
                            super::copy_long_slice(&mut dst[d..d + b1.len()], b1);
                            d += b1.len();
                        }
                        if d + ci * INLINE > dst_len {
                            while ci > 0 {
                                ci -= 1;
                                let w = usize::from(u16::from_le_bytes([raw[ci * 2], raw[ci * 2 + 1]]));
                                let l = widths[w];
                                let b = if l == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(l)] };
                                dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                                d += b.len();
                            }
                            break;
                        }
                    }
                }
                if ci == 1 {
                    let w = usize::from(u16::from_le_bytes([raw[0], raw[1]]));
                    let l = widths[w];
                    let b = if l == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(l)] };
                    dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                    d += b.len();
                }
            } else {
                let mut ci = cnt;
                while ci > 0 {
                    ci -= 1;
                    let w = usize::from(u16::from_le_bytes([raw[ci * 2], raw[ci * 2 + 1]]));
                    let l = widths[w];
                    let b = if l == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(l)] };
                    dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                    d += b.len();
                }
            }
            if d - at >= 16384 {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        crate::angle1_probe::tadd(5, t_em);
        (d == self.len).then_some(!sum)
    }
'''

DRIVER = r'''//! Angle 1 whole-decoder benchmark (BASE vs M1 zero-OutQ16 bwd-LF vs M2 fused-MTF
//! vs M3 zero-elim tile-reg-trace) on Wikidata x4 (838,800,784 B), 100% BYTE-EXACT.
use mibz2::angle1_probe as a1;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tv { s: i64, us: i64 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru { utime: Tv, stime: Tv, rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, r: *mut Ru) -> i32; }
fn ru() -> Ru {
    let mut r = Ru::default();
    unsafe { getrusage(0, &mut r) };
    r
}
fn us(t: Tv) -> f64 { t.s as f64 * 1e6 + t.us as f64 }

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = &args[1];
    let repeat: usize = args[2].parse().unwrap();
    let workers: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();

    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    let reference = mibz2::decode_parallel(&data, workers).unwrap();
    let ref_len = reference.len();

    let arms: &[(&str, u8, bool)] = &[
        ("BASE",                a1::MODE_BASE,              false),
        ("A1_M1_ZERO_OUTQ_LF",  a1::MODE_M1_ZERO_OUTQ_LF,   false),
        ("A1_M2_FUSED_MTF",     a1::MODE_M2_FUSED_MTF,      false),
        ("A1_M3_ZERO_ELIM",     a1::MODE_M3_ZERO_ELIM_TRACE,false),
        ("PF_BASE",             a1::MODE_BASE,              true),
        ("PF_M1_ZERO_OUTQ_LF",  a1::MODE_M1_ZERO_OUTQ_LF,   true),
        ("PF_M2_FUSED_MTF",     a1::MODE_M2_FUSED_MTF,      true),
        ("PF_M3_ZERO_ELIM",     a1::MODE_M3_ZERO_ELIM_TRACE,true),
    ];

    let mut pf_buf = vec![0u8; ref_len];

    // 1. Verify exact byte equality + record diagnostic stage breakdown for each arm
    for &(name, mode, pf) in arms {
        a1::MODE.store(mode, Relaxed);
        a1::reset_stats();
        a1::TIMERS_ON.store(if !pf { 1 } else { 0 }, Relaxed);
        if !pf {
            let (out, _) = a1::attempt(&data, workers).expect(name);
            assert!(out == reference, "EXACT MISMATCH on {name}");
            let acc = a1::ACCEPTED.load(Relaxed);
            let tu = a1::TRACE_USED.load(Relaxed);
            let tf = a1::TRACE_FALLBACK.load(Relaxed);
            let ts = a1::TRACE_STEPS.load(Relaxed);
            eprint!("EXACT PASS: {name:20} accepted={acc} trace_ok={tu} trace_fb={tf} trace_steps={ts}");
            if mode != a1::MODE_BASE {
                eprint!(" | stages(ms):");
                for i in 0..a1::N_STAGES {
                    let ms = a1::STAGE_NS[i].load(Relaxed) as f64 / 1e6;
                    if ms > 0.1 {
                        eprint!(" {}={:.1}", a1::STAGE_NAMES[i], ms);
                    }
                }
            }
            eprintln!();
            drop(out);
        } else {
            let n = a1::attempt_into(&data, &mut pf_buf, workers).expect(name);
            assert_eq!(n, ref_len);
            assert!(pf_buf == reference, "EXACT MISMATCH on {name}");
            eprintln!("EXACT PASS: {name:20}");
        }
    }
    drop(reference);
    a1::TIMERS_ON.store(0, Relaxed);

    // 2. Interleaved untimered benchmark rounds
    let mut res: Vec<Vec<(f64, f64, f64, f64, i64)>> = (0..arms.len()).map(|_| Vec::new()).collect();
    for r in 0..rounds {
        for k in 0..arms.len() {
            let idx = (k + r) % arms.len();
            let (name, mode, pf) = arms[idx];
            a1::MODE.store(mode, Relaxed);
            if !pf {
                let r0 = ru();
                let t0 = Instant::now();
                let (out, _) = a1::attempt(&data, workers).expect(name);
                let api = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(out.len());
                drop(out);
                let u = (us(r1.utime) - us(r0.utime)) / 1e3;
                let s = (us(r1.stime) - us(r0.stime)) / 1e3;
                res[idx].push((api, u + s, u, s, r1.rest[4] - r0.rest[4]));
            } else {
                let r0 = ru();
                let t0 = Instant::now();
                let n = a1::attempt_into(&data, &mut pf_buf, workers).expect(name);
                let api = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(n);
                let u = (us(r1.utime) - us(r0.utime)) / 1e3;
                let s = (us(r1.stime) - us(r0.stime)) / 1e3;
                res[idx].push((api, u + s, u, s, r1.rest[4] - r0.rest[4]));
            }
        }
    }

    let base_cpu = median(res[0].iter().map(|x| x.1).collect());
    let pf_base_cpu = median(res[4].iter().map(|x| x.1).collect());
    println!("\n=== Angle 1 Direct Construction Results (wikidata x{repeat}, W={workers}, rounds={rounds}, 100% BYTE-EXACT) ===");
    println!("{:<22} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9}",
        "ARM", "api_ms", "cpu_ms", "user_ms", "sys_ms", "minflt", "dCPU%", "ratio");
    for (i, &(name, _, pf)) in arms.iter().enumerate() {
        let api = median(res[i].iter().map(|x| x.0).collect());
        let cpu = median(res[i].iter().map(|x| x.1).collect());
        let u   = median(res[i].iter().map(|x| x.2).collect());
        let s   = median(res[i].iter().map(|x| x.3).collect());
        let flt = median(res[i].iter().map(|x| x.4 as f64).collect());
        let ref_c = if pf { pf_base_cpu } else { base_cpu };
        println!("{:<22} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.0} {:>+8.2}% {:>8.4}x",
            name, api, cpu, u, s, flt, (cpu - ref_c) / ref_c * 100.0, cpu / ref_c);
    }
}
'''

def patch(path: Path, old: str, new: str):
    txt = path.read_text()
    c = txt.count(old)
    if c != 1:
        raise RuntimeError(f"{path}: expected 1 occurrence, got {c} for:\n{old[:160]}")
    path.write_text(txt.replace(old, new, 1))

def main():
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for item in ["Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches", "rust-toolchain.toml"]:
        src = ROOT / item
        dst = DEST / item
        if src.is_dir():
            shutil.copytree(src, dst)
        elif src.exists():
            shutil.copy2(src, dst)
    (DEST / "examples" / "angle1.rs").write_text(DRIVER)

    # 1. Expose angle1_probe in src/lib.rs
    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ANGLE1_MOD)

    # 2. Add fused MTF+Pass1 to src/runs.rs
    patch(
        DEST / "src/runs.rs",
        "pub(crate) fn front_compact(",
        FUSED_MTF_CODE + "\npub(crate) fn front_compact(",
    )

    # 3. Allow unsafe in staged program.rs, add rev_pages + is_rev + capture_bwd_lf + emit_rev_fast
    patch(DEST / "src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "// staged research\n")
    patch(DEST / "src/open/out_tail_tour.rs", "fn copy_long_slice(", "pub(super) fn copy_long_slice(")
    patch(
        DEST / "src/open/out_tail_tour.rs",
        "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}",
        "pub(super) struct Arena {\n    pub(super) next_page: Vec<u16>,\n}",
    )
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    arena: Arena,
    // Each descriptor is a segment in final order. The page links already
    // exist. Keeping the first, last and tail count avoids a page rescan.
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}''',
        '''#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    pub(crate) is_rev: bool,
    rev_pages: Vec<(u16, u16)>,
    arena: Arena,
    // Each descriptor is a segment in final order. The page links already
    // exist. Keeping the first, last and tail count avoids a page rescan.
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}'''
    )
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }''',
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
        self.is_rev = false;
    }''' + PROGRAM_ANGLE1_CODE
    )
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }''',
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        if self.is_rev {
            return self.emit_rev_fast(scratch, dst, kernels);
        }
        self.emit(scratch, dst, kernels)
    }'''
    )

    # 4. Add Angle 1 methods & reusable scratch fields to OpenCellsOf / Kernel in src/open.rs
    patch(
        DEST / "src/open.rs",
        '''#[derive(Default)]
pub struct OpenCellsOf<const FORCED: bool> {
    open: Kernel,''',
        OPEN_ANGLE1_CODE + '''
#[derive(Default)]
pub struct OpenCellsOf<const FORCED: bool> {
    open: Kernel,
    thin_runs_buf: Vec<u16>,
    tiles8_buf: Vec<Tile8>,
    dir8_buf: Vec<u32>,'''
    )
    patch(
        DEST / "src/open.rs",
        '''    pub(crate) fn try_program(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {''',
        '''    pub(crate) fn try_program_angle1_m1(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        let t0 = crate::angle1_probe::tnow();
        let (f, ns) = self.open.pass1_zero_outq(recs, records_injective(recs), p, cap, &mut self.thin_runs_buf)?;
        crate::angle1_probe::tadd(0, t0);
        self.finish_angle1_common(&f, ns, n as u32, false, work, scratch, plan, k, true)
    }

    pub(crate) fn try_program_angle1_fused(
        &mut self,
        b: &crate::block::CompactSymbols,
        runs: &mut Runs,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        use_trace: bool,
    ) -> Option<usize> {
        let t0 = crate::angle1_probe::tnow();
        let ff = crate::runs::front_fused_open_compact(b, runs, &mut self.open.edges, k)?;
        crate::angle1_probe::tadd(0, t0);
        let f = First {
            thick_rows: ff.thick_rows,
            thin: ff.thin,
            thick: ff.thick,
            m: ff.m,
            mark: ff.mark,
            mark_byte: ff.mark_byte,
            runs: runs.records().len() + ff.ns,
        };
        // Temporarily swap `runs.records()` into `self.thin_runs_buf`? No, borrow `runs.records()` directly!
        self.finish_angle1_with_thin(&f, ff.ns, ff.n as u32, use_trace, runs.records(), work, scratch, plan, k)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_angle1_common(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        use_trace: bool,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        _from_buf: bool,
    ) -> Option<usize> {
        let thin_runs = std::mem::take(&mut self.thin_runs_buf);
        let res = self.finish_angle1_with_thin(f, ns, n, use_trace, &thin_runs, work, scratch, plan, k);
        self.thin_runs_buf = thin_runs;
        res
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_angle1_with_thin(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        use_trace: bool,
        thin_runs: &[u16],
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        let t_ind = crate::angle1_probe::tnow();
        let m = f.m;
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.open.arena_words(ns, m as usize).max(m as usize + 16);
        if self.open.edges.len() < need {
            let add = need - self.open.edges.len();
            self.open.edges.reserve_exact(add);
            self.open.edges.resize(need, 0);
        }
        // Set `to` and build `image_order`
        {
            let (strips_raw, rest_edges) = self.open.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let a = usize::from((sw[2] & 0xFF) as u8);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        let cursors = if use_trace {
            if let Some(c) = self.open.trace_zero_elim_reg(
                ns, n, m, &first, &all, &write, &mut self.tiles8_buf, &mut self.dir8_buf,
            ) {
                crate::angle1_probe::TRACE_USED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                c
            } else {
                crate::angle1_probe::TRACE_FALLBACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if work.len() < (1 << 19) + 64 {
                    work.resize((1 << 19) + 64, 0);
                }
                self.open.bands.clear();
                self.open.spelling.clear();
                self.open.rle_meta.enabled = false;
                let mut stats = Counts { n: n as usize, retained: m as usize, thick: ns, ..Counts::default() };
                self.open.induced_out_scratch_flat(ns, n, &f.thin, &mut stats, work)
            }
        } else {
            if work.len() < (1 << 19) + 64 {
                work.resize((1 << 19) + 64, 0);
            }
            self.open.bands.clear();
            self.open.spelling.clear();
            self.open.rle_meta.enabled = false;
            let mut stats = Counts { n: n as usize, retained: m as usize, thick: ns, ..Counts::default() };
            self.open.induced_out_scratch_flat(ns, n, &f.thin, &mut stats, work)
        };
        crate::angle1_probe::tadd(1, t_ind);

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.open.lens.len() + 2 > (u32::MAX >> bits) as usize;
        if wide {
            return None;
        }
        let t_wire = crate::angle1_probe::tnow();
        if self.open.edges.len() < m as usize + 16 {
            self.open.edges.resize(m as usize + 16, 0);
        }
        wire_bwd_edges_seq(
            thin_runs,
            &self.open.bands,
            &cursors,
            m as usize,
            bits,
            &mut self.open.edges,
            k.avx2,
        );
        crate::angle1_probe::tadd(2, t_wire);

        plan.capture_bwd_lf(&mut self.open, n as usize, m as usize, f.mark, bits, scratch)
    }

    pub(crate) fn try_program(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {'''
    )

    # 5. Wire Angle 1 modes into src/placed/contiguous.rs Decoder::plan
    patch(
        DEST / "src/placed/contiguous.rs",
        '''        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
                }
            }''',
        '''        let amode = crate::angle1_probe::mode();
        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            if amode >= crate::angle1_probe::MODE_M2_FUSED_MTF {
                let program = buf.program.get_or_insert_with(Box::default);
                let use_trace = amode == crate::angle1_probe::MODE_M3_ZERO_ELIM_TRACE;
                if let Some(len) = s.inverse.try_program_angle1_fused(
                    &b, &mut s.runs, &mut s.rle, &mut buf.pre, program, k, use_trace
                ) {
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
                }
                program.reset();
            }
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                let prog_len = if amode == crate::angle1_probe::MODE_M1_ZERO_OUTQ_LF {
                    s.inverse.try_program_angle1_m1(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                } else {
                    s.inverse.try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                };
                if let Some(len) = prog_len {
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
                }
                program.reset();
            }'''
    )

    print(f"Staged Angle 1 at {DEST}")

if __name__ == "__main__":
    main()
