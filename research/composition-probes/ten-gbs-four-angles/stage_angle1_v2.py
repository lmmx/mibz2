"""Angle 1 v2 + Challenger 4B breakthrough prototype (100% BYTE-EXACT):
  - BASE:               unmodified 0.5.33 Qbase (`attempt_budget` / `try_decode_into`)
  - V2_M1_STREAM_FRONT: Direct Streaming `Huff-1KiB-Chunk -> In-L1d MTF -> Slot8-AVX2 OutQ16 + Strips`
                        (ZERO SymBuf, ZERO lit/one heap alloc, ZERO Runs.runs, ZERO CAP=127 splits,
                         ZERO records_injective, ZERO within_cap!)
  - V2_M2_INREG_ELIM:   Zero-FlatSlice In-Register `u128` Elimination (`Node16` direct u16 links +
                        unchecked arena + u128 shift-OR word concat + direct inline16 sealing)
  - V2_M3_STREAM_INREG: V2_M1_STREAM_FRONT + V2_M2_INREG_ELIM combined (stock Program::emit)
  - V2_M4_FULL_STACK:   V2_M3_STREAM_INREG + Direct Hoisted Speller (A3_3_DIRECT_FAST)

Every arm is verified 100% byte-for-byte against `mibz2::decode_parallel` on Wikidata x4
(838,800,784 B) before timing, at both W=4 and W=1, both fresh and prefaulted.
Zero edits to committed `src/`.
"""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-angle1-v2")

V2_MOD = r'''
/// Research only (ten-gbs-four-angles): Angle 1 v2 mode switch and stage timers.
#[doc(hidden)]
pub mod v2_probe {
    use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};

    pub const MODE_BASE: u8 = 0;
    pub const MODE_STREAM_FRONT: u8 = 1;
    pub const MODE_INREG_ELIM: u8 = 2;
    pub const MODE_STREAM_INREG: u8 = 3;
    pub const MODE_FULL_STACK: u8 = 4;

    pub static MODE: AtomicU8 = AtomicU8::new(MODE_BASE);
    pub static STREAM_OK: AtomicU64 = AtomicU64::new(0);
    pub static STREAM_BAIL: AtomicU64 = AtomicU64::new(0);
    pub static INREG_OK: AtomicU64 = AtomicU64::new(0);
    pub static INREG_SPILLS: AtomicU64 = AtomicU64::new(0);

    pub const N_STAGES: usize = 6;
    pub const NAMES: [&str; N_STAGES] = [
        "huff_mtf_p1", "induce", "wire", "chase", "irle", "emit",
    ];
    pub static NS: [AtomicU64; N_STAGES] = [const { AtomicU64::new(0) }; N_STAGES];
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
    pub fn tadd(i: usize, t0: u64) {
        if t0 != 0 {
            NS[i].fetch_add(tnow().saturating_sub(t0), Relaxed);
        }
    }
    pub fn reset_stats() {
        STREAM_OK.store(0, Relaxed);
        STREAM_BAIL.store(0, Relaxed);
        INREG_OK.store(0, Relaxed);
        INREG_SPILLS.store(0, Relaxed);
        for x in &NS { x.store(0, Relaxed); }
    }
    #[inline(always)]
    pub fn mode() -> u8 { MODE.load(Relaxed) }
    #[inline(always)]
    pub fn use_stream_front() -> bool {
        let m = mode();
        m == MODE_STREAM_FRONT || m == MODE_STREAM_INREG || m == MODE_FULL_STACK
    }
    #[inline(always)]
    pub fn use_inreg_elim() -> bool {
        let m = mode();
        m == MODE_INREG_ELIM || m == MODE_STREAM_INREG || m == MODE_FULL_STACK
    }
    #[inline(always)]
    pub fn use_fast_spell() -> bool {
        mode() == MODE_FULL_STACK
    }

    pub fn attempt(data: &[u8], w: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(data, w, crate::placed::contiguous::MAX_OUTPUT)
    }
    pub fn attempt_into(data: &[u8], dst: &mut [u8], w: usize) -> Option<usize> {
        crate::placed::contiguous::try_decode_into(data, dst, w)
    }
}
'''

# ---------------------------------------------------------------------------
# 1. Direct Streaming Huff-Chunk -> MTF -> Slot8-AVX2 OutQ16 + Strips
#    Placed in src/open.rs (uses Slot8, OutQMeta, StripState, process_batch_slot8_avx2)
# ---------------------------------------------------------------------------
STREAM_SINK_OPEN_CODE = r'''
/// Exposed `runs::STEPS` + `second` helper imported for streaming chunk MTF.
#[cfg(target_arch = "x86_64")]
#[repr(align(64))]
struct AlignedTail {
    data: [u8; 224],
}

/// Direct streaming `SymSink`: consumes L1d-hot 1 KiB Huffman chunks directly through
/// AVX2 bitmaps + AVX2 MTF + 1 KiB L1d run batch -> Slot8 AVX2 OutQ16 + thick strips!
/// ZERO SymBuf, ZERO lit/one heap allocs, ZERO Runs.runs, ZERO CAP=127 splits/merges,
/// ZERO records_injective, ZERO within_cap!
pub(crate) struct StreamOpenSink<'a> {
    out: &'a mut [u8],
    slots: [outq::Slot8; 256],
    meta: outq::OutQMeta<'a, { outq::CHUNK }, { outq::STRIDE }>,
    st: StripState<'a>,
    p: u32,
    max_len: u64,
    total_n: u64,
    m: u32,
    pos: u32,
    runs_cnt: usize,
    use_avx2: bool,
    bailed: bool,
    // MTF state persisted across 1 KiB chunks (256 bytes total, L1d-hot!)
    mtf_front: [u8; 32],
    #[cfg(target_arch = "x86_64")]
    mtf_tail: AlignedTail,
    #[cfg(not(target_arch = "x86_64"))]
    mtf_tail: [u8; 224],
    // Cross-chunk RLE2 pending run state
    cur_c: u8,
    has_lit: bool,
    run_bits: u64,
    run_k: u32,
}

impl<'a> StreamOpenSink<'a> {
    #[inline]
    pub(crate) fn new(
        out: &'a mut [u8],
        spill: &'a mut outq::Spill,
        edges: &'a mut Vec<u32>,
        seq_to_unseq: &[u8; 256],
        p: u32,
        max_len: usize,
        avx2: bool,
    ) -> Self {
        let cap_strips = max_len / (LIMIT as usize + 1) + 2;
        let use_avx2 = avx2 && out.len() >= 2 * outq::STRIDE && out.len() <= (u32::MAX - 64) as usize;
        let meta = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            spill,
            max_len as u32,
        );
        let st = StripState {
            edges,
            ns: 0,
            cap_strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let mut mtf_front = [0u8; 32];
        mtf_front.copy_from_slice(&seq_to_unseq[..32]);
        #[cfg(target_arch = "x86_64")]
        let mtf_tail = {
            let mut t = AlignedTail { data: [0u8; 224] };
            t.data.copy_from_slice(&seq_to_unseq[32..256]);
            t
        };
        #[cfg(not(target_arch = "x86_64"))]
        let mtf_tail = {
            let mut t = [0u8; 224];
            t.copy_from_slice(&seq_to_unseq[32..256]);
            t
        };
        Self {
            out,
            slots: [outq::Slot8::default(); 256],
            meta,
            st,
            p,
            max_len: max_len as u64,
            total_n: 0,
            m: 0,
            pos: 0,
            runs_cnt: 0,
            use_avx2,
            bailed: false,
            mtf_front,
            mtf_tail,
            cur_c: seq_to_unseq[0],
            has_lit: false,
            run_bits: 0,
            run_k: 0,
        }
    }

    #[inline(always)]
    fn push_thick_run(&mut self, c: u8, w: u32) {
        let a = usize::from(c);
        let thin_a = self.meta.thin_of(&self.slots, a);
        let p = self.p;
        let pos = self.pos;
        if p.wrapping_sub(pos) >= w {
            self.st.push_strip(c, pos, w, thin_a);
        } else {
            let end = pos + w;
            if pos < p {
                self.st.push_strip(c, pos, p - pos, thin_a);
            }
            self.st.mark = self.m;
            self.st.mark_byte = c;
            self.meta.push_slow(self.out, &mut self.slots, a, self.m, 1);
            self.m += 1;
            if p + 1 < end {
                let thin_a2 = self.meta.thin_of(&self.slots, a);
                self.st.push_strip(c, p + 1, end - p - 1, thin_a2);
            }
        }
        self.pos += w;
    }

    #[inline(always)]
    fn push_one_run(&mut self, c: u8, w64: u64) {
        self.total_n += w64;
        if self.total_n > self.max_len {
            self.bailed = true;
            return;
        }
        let w = w64 as u32;
        self.runs_cnt += 1;
        if w <= LIMIT {
            let a = usize::from(c);
            if self.p.wrapping_sub(self.pos) < w {
                self.st.mark = self.m + (self.p - self.pos);
                self.st.mark_byte = c;
            }
            let s = self.slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = ((self.m & (outq::EPOCH - 1)) + w) < outq::EPOCH;
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                outq::write_iota16(&mut self.out[cur..cur + 32], self.m as u16);
                self.slots[a].cur = next_cur;
            } else {
                self.meta.push_slow(self.out, &mut self.slots, a, self.m, w);
            }
            self.m += w;
            self.pos += w;
        } else {
            self.push_thick_run(c, w);
        }
    }

    /// Flush a batch of packed `(c << 24) | w` maximal runs into Slot8 AVX2 OutQ16 + strips
    /// with hoisted NO_MARK and NO_EPOCH checks (zero register pressure on MTF loop!).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    unsafe fn flush_batch_avx2(&mut self, batch: &[u32], batch_rows: u64) {
        use std::arch::x86_64::*;
        self.total_n += batch_rows;
        if self.total_n > self.max_len {
            self.bailed = true;
            return;
        }
        let p = self.p;
        let mut pos = self.pos;
        let mut m = self.m;
        let no_mark = pos > p || (p - pos) as u64 >= batch_rows;
        let no_epoch = (m & (outq::EPOCH - 1)) + (batch.len() as u32) * LIMIT < outq::EPOCH;
        self.runs_cnt += batch.len();

        let iota = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        let out_ptr = self.out.as_mut_ptr();
        let slots = &mut self.slots;

        macro_rules! run_loop {
            ($nm:expr, $ne:expr) => {{
                for &packed in batch {
                    let w = packed & 0x00FF_FFFF;
                    let c = (packed >> 24) as u8;
                    let a = usize::from(c);
                    if w <= LIMIT {
                        if !$nm && p.wrapping_sub(pos) < w {
                            self.st.mark = m + (p - pos);
                            self.st.mark_byte = c;
                        }
                        let s = *slots.get_unchecked(a);
                        let next_cur = s.cur + (w << 1);
                        let epoch_ok = $ne || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
                        if next_cur <= s.end && epoch_ok {
                            let v = _mm256_add_epi16(_mm256_set1_epi16(m as i16), iota);
                            _mm256_storeu_si256(out_ptr.add(s.cur as usize) as *mut __m256i, v);
                            slots.get_unchecked_mut(a).cur = next_cur;
                        } else {
                            self.meta.push_slow(self.out, slots, a, m, w);
                        }
                        m += w;
                        pos += w;
                    } else {
                        let thin_a = self.meta.thin_of(slots, a);
                        if $nm || p.wrapping_sub(pos) >= w {
                            self.st.push_strip(c, pos, w, thin_a);
                        } else {
                            let end = pos + w;
                            if pos < p {
                                self.st.push_strip(c, pos, p - pos, thin_a);
                            }
                            self.st.mark = m;
                            self.st.mark_byte = c;
                            self.meta.push_slow(self.out, slots, a, m, 1);
                            m += 1;
                            if p + 1 < end {
                                let thin_a2 = self.meta.thin_of(slots, a);
                                self.st.push_strip(c, p + 1, end - p - 1, thin_a2);
                            }
                        }
                        pos += w;
                    }
                }
            }};
        }

        match (no_mark, no_epoch) {
            (true, true) => run_loop!(true, true),
            (true, false) => run_loop!(true, false),
            (false, true) => run_loop!(false, true),
            (false, false) => run_loop!(false, false),
        }
        self.pos = pos;
        self.m = m;
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    #[inline(never)]
    unsafe fn append_chunk_avx2(&mut self, chunk: &[u8], pos256: &[u16]) {
        use std::arch::x86_64::*;
        let end = chunk.len();
        if end == 0 || self.bailed {
            return;
        }
        debug_assert!(end <= crate::huff::CHUNK_LEN);
        // 1. Build L1d stack bitmaps `lit` and `one` (18 * 8 = 144 bytes each!)
        let mut lit = [0u64; 18];
        let mut one = [0u64; 18];
        let sp = chunk.as_ptr();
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
            *lit.get_unchecked_mut(wi) = !(la | (lb << 32));
            *one.get_unchecked_mut(wi) = !(oa | (ob << 32));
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
        *lit.get_unchecked_mut(wi) = lw;
        *one.get_unchecked_mut(wi) = ow;
        // Patch any symbol-256 positions (staged as 0 in `chunk`): both lit and one bits = 1
        for &p256 in pos256 {
            let idx_p = p256 as usize;
            let bit = 1u64 << (idx_p & 63);
            *lit.get_unchecked_mut(idx_p >> 6) |= bit;
            *one.get_unchecked_mut(idx_p >> 6) |= bit;
        }
        let last_wi = end / 64;

        // Helper: fold `count` RUNA/RUNB bits starting at `from` in `one` into `(self.run_bits, self.run_k)`.
        let fold_run_bits = |one_arr: &[u64; 18], from: usize, count: usize, run_bits: &mut u64, run_k: &mut u32| -> bool {
            if count == 0 { return true; }
            if (*run_k as usize) + count > 21 { return false; }
            let raw = ((one_arr.as_ptr() as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            let extracted = _bzhi_u64(raw, count as u32);
            *run_bits |= extracted << (*run_k);
            *run_k += count as u32;
            true
        };

        // Find first literal in chunk
        let mut wi = 0usize;
        let mut w = *lit.get_unchecked(0);
        let first = loop {
            if w != 0 {
                let tz = w.trailing_zeros() as usize;
                w &= w - 1;
                break Some((wi, tz));
            }
            if wi == last_wi { break None; }
            wi += 1;
            w = *lit.get_unchecked(wi);
        };

        let Some((mut wi, mut tz)) = first else {
            // Entire chunk is RUNA/RUNB symbols!
            if !fold_run_bits(&one, 0, end, &mut self.run_bits, &mut self.run_k) {
                self.bailed = true;
            }
            return;
        };

        // 2. Finish pending run carried over from previous chunk (or opening run)
        let first_q = wi * 64 + tz;
        if !fold_run_bits(&one, 0, first_q, &mut self.run_bits, &mut self.run_k) {
            self.bailed = true;
            return;
        }
        let mut batch = [0u32; crate::huff::CHUNK_LEN + 2];
        let mut nb = 0usize;
        let mut batch_rows = 0u64;

        let prev_len = (1u64 << self.run_k) + self.run_bits - u64::from(!self.has_lit);
        if prev_len > 0 {
            if prev_len > 0x00FF_FFFF {
                self.bailed = true;
                return;
            }
            *batch.get_unchecked_mut(nb) = ((self.cur_c as u32) << 24) | (prev_len as u32);
            nb += 1;
            batch_rows += prev_len;
        }

        // 3. Hot AVX2 MTF loop across all literals in this 1 KiB chunk!
        let mut f0 = _mm_loadu_si128(self.mtf_front.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(self.mtf_front.as_ptr().add(16) as *const __m128i);
        let tail = self.mtf_tail.data.as_mut_ptr();
        let idx_v = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = crate::runs::steps_ptr();
        let onep = one.as_ptr();
        let litp = lit.as_ptr();

        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);

        loop {
            let mut s = *spw.add(tz) as usize;
            if s == 0 { s = 256; } // patched symbol-256!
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
                let v = crate::runs::mtf_second(tail, s - 33, f1, idx_v);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let span = t2 - tz;
                if span > 22 { self.bailed = true; return; }
                let run_w = _bzhi_u64(after, t2 as u32) >> tz;
                *batch.get_unchecked_mut(nb) = ((c as u32) << 24) | (run_w as u32);
                nb += 1;
                batch_rows += run_w;
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                // Seek next literal in chunk
                let next = loop {
                    if wi == last_wi { break None; }
                    wi += 1;
                    w = *litp.add(wi);
                    if w != 0 {
                        let nt = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(nt);
                    }
                };
                match next {
                    Some(nt) => {
                        let q2 = wi * 64 + nt;
                        let span = q2 - q;
                        if span > 22 { self.bailed = true; return; }
                        let from = q + 1;
                        let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
                        let run_w = _bzhi_u64(bits, span as u32);
                        *batch.get_unchecked_mut(nb) = ((c as u32) << 24) | (run_w as u32);
                        nb += 1;
                        batch_rows += run_w;
                        tz = nt;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                    }
                    None => {
                        // Last literal in chunk: carry trailing RUNA/RUNB bits into next chunk!
                        self.cur_c = c;
                        self.has_lit = true;
                        self.run_bits = 0;
                        self.run_k = 0;
                        let trail_from = q + 1;
                        let trail_cnt = end - trail_from;
                        if !fold_run_bits(&one, trail_from, trail_cnt, &mut self.run_bits, &mut self.run_k) {
                            self.bailed = true;
                            return;
                        }
                        break;
                    }
                }
            }
        }

        // Save MTF front registers back
        _mm_storeu_si128(self.mtf_front.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(self.mtf_front.as_mut_ptr().add(16) as *mut __m128i, f1);

        // 4. Flush entire 1 KiB batch to Slot8 AVX2 OutQ16 + strips!
        if nb > 0 {
            self.flush_batch_avx2(&batch[..nb], batch_rows);
        }
    }

    pub(crate) fn finish_stream(mut self) -> Option<(First, usize, outq::Heads, usize)> {
        if self.bailed {
            return None;
        }
        // Flush final carried run
        if self.run_k > 21 {
            return None;
        }
        let last_len = (1u64 << self.run_k) + self.run_bits - u64::from(!self.has_lit);
        if last_len > 0 {
            self.push_one_run(self.cur_c, last_len);
            if self.bailed {
                return None;
            }
        }
        let n = self.total_n as usize;
        if n < 65_536 || (self.p as usize) >= n || self.m == 0 || self.meta.over() {
            return None;
        }
        // Check Open admission caps (identical to OpenCells::cap)
        let cap = OpenCells::cap(self.runs_cnt, n, self.p)?;
        if self.m > cap.m || self.st.ns > cap.strips {
            return None;
        }
        let thin = self.meta.all_thin(&self.slots);
        let heads = self.meta.heads();
        let f = First {
            thick_rows: self.st.thick_rows,
            thin,
            thick: self.st.thick,
            m: self.m,
            mark: self.st.mark,
            mark_byte: self.st.mark_byte,
            runs: self.runs_cnt,
        };
        Some((f, self.st.ns, heads, n))
    }
}

impl crate::huff::SymSink for StreamOpenSink<'_> {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 {
            // SAFETY: AVX2+BMI1+BMI2 verified before constructing StreamOpenSink with use_avx2=true.
            unsafe { self.append_chunk_avx2(chunk, pos) };
            return;
        }
        let _ = (chunk, pos);
        self.bailed = true;
    }

    #[inline(always)]
    fn push_end(&mut self, _eob: u16) {}
}
'''

# ---------------------------------------------------------------------------
# 2. InRegElim (Zero-FlatSlice u128 In-Register Elimination + Node16 direct u16 links
#    + unchecked B5-verified arena + direct inline16 sealing) in out_scratch_flat.rs
# ---------------------------------------------------------------------------
INREG_ELIM_CODE = r'''
/// Compact 16-byte node with direct `u16` links (zero shift/mask per link access!).
/// `word`: `0` = empty, `1..=15` = inline bytes in `words[id]: u128` of length `word`,
/// `>= 16` (`0x8000_0000` bit set) = LONG word handle on fallback `FlatSlice` tape.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(in crate::open) struct Node16 {
    prev0: u16,
    next0: u16,
    prev1: u16,
    next1: u16,
    width: u32,
    word: u32,
}

const LONG_WORD_FLAG: u32 = 0x8000_0000;
const INREG_ESC: usize = 4095;

impl Kernel {
    /// Zero-FlatSlice In-Register `u128` Elimination (`V2_M2_INREG_ELIM`):
    /// ~95% of all elimination joins execute as pure register `u128` shift+OR with zero
    /// `FlatSlice` memory reads/writes; `seal` writes `words[id]` directly into `inline16`!
    /// Falls back cleanly to `induced_out_scratch_flat` if `most >= 65_536` or spirals/overflow.
    #[inline(never)]
    pub(in crate::open) fn induced_inreg_u128(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        if most >= 65_536 {
            return self.induced_out_scratch_flat(ns, n, thin, stats, scratch_out);
        }
        if let Some(cursors) = self.induced_inreg_u128_inner(ns, n, thin, stats, most, scratch_out) {
            crate::v2_probe::INREG_OK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return cursors;
        }
        self.rle_meta.reset();
        self.bands.clear();
        self.spelling.clear();
        self.induced_out_scratch_flat(ns, n, thin, stats, scratch_out)
    }

    #[inline(never)]
    fn induced_inreg_u128_inner(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            inreg_nodes,
            inreg_words,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        if inreg_nodes.len() < most {
            inreg_nodes.resize(most, Node16::default());
        }
        if inreg_words.len() < most {
            inreg_words.resize(most, 0u128);
        }
        let nodes = &mut inreg_nodes[..most];
        let words = &mut inreg_words[..most];
        let (strips_raw, rest) = edges.split_at_mut(3 * ns);
        let image_order = &rest[..ns];

        // Lazy FlatSlice tape for the rare ~5% LONG (>= 16B) joins — zero 256B init needed!
        let tape_limit = scratch_out.len().saturating_sub(32).min(FLAT_SPACE);
        if tape_limit < 4096 {
            return None;
        }
        let mut tape_stop = 0usize;

        // SAFETY (B5): `most = 3 * ns + 3 < 65_536`, `nodes.len() == most`, `words.len() == most`.
        // Every allocated node id `0..node_cnt` is `< most`; sentinel is `0`.
        // All `prev0/next0/prev1/next1` link only allocated ids `< node_cnt <= most`.
        unsafe {
            let np = nodes.as_mut_ptr();
            let wp = words.as_mut_ptr();
            let sp = strips_raw.as_ptr();

            // 1. Build nodes and link both circular lists in ONE pass over strips & image_order!
            *np = Node16::default();
            *wp = 0;
            let mut node_cnt = 1u32;
            let mut widest = 0u32;

            // Strips get ids 1..=ns
            for i in 0..ns {
                let w_and_c = *sp.add(3 * i + 2);
                let width = w_and_c >> 8;
                let byte = w_and_c & 0xFF;
                let id = node_cnt as usize;
                node_cnt += 1;
                (*np.add(id)).width = width;
                (*np.add(id)).word = 1;
                *wp.add(id) = byte as u128;
                if width > widest { widest = width; }
            }

            let mut ord0_head = 0u16;
            let mut ord0_tail = 0u16;
            let mut term1_head = 0u16;
            let mut term1_tail = 0u16;
            let mut x = 0u32;
            let mut cum_ret = 0u32;
            let mut fb = 0usize;

            for i in 0..ns {
                let from = *sp.add(3 * i);
                let width = *sp.add(3 * i + 2) >> 8;
                if x < from {
                    let gap = from - x;
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= x {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < from {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                            fb += 1;
                        }
                        cum_ret += gap;
                    }
                    if gap > widest { widest = gap; }
                    let id = node_cnt as u16;
                    node_cnt += 1;
                    let nd = &mut *np.add(id as usize);
                    nd.width = gap;
                    nd.word = 0;
                    // append to ord0 (side 0)
                    if ord0_tail == 0 { ord0_head = id; } else { (*np.add(ord0_tail as usize)).next0 = id; }
                    nd.prev0 = ord0_tail;
                    ord0_tail = id;
                    // append to term1 (side 1)
                    if term1_tail == 0 { term1_head = id; } else { (*np.add(term1_tail as usize)).next1 = id; }
                    nd.prev1 = term1_tail;
                    term1_tail = id;
                }
                // append strip (i + 1) to ord0 (side 0)
                let sid = (i + 1) as u16;
                if ord0_tail == 0 { ord0_head = sid; } else { (*np.add(ord0_tail as usize)).next0 = sid; }
                (*np.add(sid as usize)).prev0 = ord0_tail;
                ord0_tail = sid;
                x = from + width;
            }
            if x < n {
                let gap = n - x;
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < n {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += gap;
                }
                if gap > widest { widest = gap; }
                let id = node_cnt as u16;
                node_cnt += 1;
                let nd = &mut *np.add(id as usize);
                nd.width = gap;
                nd.word = 0;
                if ord0_tail == 0 { ord0_head = id; } else { (*np.add(ord0_tail as usize)).next0 = id; }
                nd.prev0 = ord0_tail;
                ord0_tail = id;
                if term1_tail == 0 { term1_head = id; } else { (*np.add(term1_tail as usize)).next1 = id; }
                nd.prev1 = term1_tail;
                term1_tail = id;
            }
            if collect_meta {
                while fb <= 256 {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
            }

            let mut ord1_head = 0u16;
            let mut ord1_tail = 0u16;
            let mut term0_head = 0u16;
            let mut term0_tail = 0u16;
            x = 0;
            for &idx_u32 in image_order {
                let idx = idx_u32 as usize;
                let to = *sp.add(3 * idx + 1);
                let width = *sp.add(3 * idx + 2) >> 8;
                if x < to {
                    let gap = to - x;
                    if gap > widest { widest = gap; }
                    let id = node_cnt as u16;
                    node_cnt += 1;
                    let nd = &mut *np.add(id as usize);
                    nd.width = gap;
                    nd.word = 0;
                    if ord1_tail == 0 { ord1_head = id; } else { (*np.add(ord1_tail as usize)).next1 = id; }
                    nd.prev1 = ord1_tail;
                    ord1_tail = id;
                    if term0_tail == 0 { term0_head = id; } else { (*np.add(term0_tail as usize)).next0 = id; }
                    nd.prev0 = term0_tail;
                    term0_tail = id;
                }
                let sid = (idx + 1) as u16;
                if ord1_tail == 0 { ord1_head = sid; } else { (*np.add(ord1_tail as usize)).next1 = sid; }
                (*np.add(sid as usize)).prev1 = ord1_tail;
                ord1_tail = sid;
                x = to + width;
            }
            if x < n {
                let gap = n - x;
                if gap > widest { widest = gap; }
                let id = node_cnt as u16;
                node_cnt += 1;
                let nd = &mut *np.add(id as usize);
                nd.width = gap;
                nd.word = 0;
                if ord1_tail == 0 { ord1_head = id; } else { (*np.add(ord1_tail as usize)).next1 = id; }
                nd.prev1 = ord1_tail;
                ord1_tail = id;
                if term0_tail == 0 { term0_head = id; } else { (*np.add(term0_tail as usize)).next0 = id; }
                nd.prev0 = term0_tail;
                term0_tail = id;
            }

            if widest > CERTIFIED_WIDTH {
                // Rare spiral block -> fall back to certified spiral eliminator
                return None;
            }
            debug_assert!((node_cnt as usize) <= most);
            stats.open_nodes = node_cnt as usize - 1;

            // Close circular lists around sentinel 0
            // Side 0: term0 -> ord0
            {
                let mut prev = 0u16;
                for (h, t) in [(term0_head, term0_tail), (ord0_head, ord0_tail)] {
                    if t == 0 { continue; }
                    (*np.add(prev as usize)).next0 = h;
                    (*np.add(h as usize)).prev0 = prev;
                    prev = t;
                }
                (*np.add(prev as usize)).next0 = 0;
                (*np.add(0)).prev0 = prev;
            }
            // Side 1: term1 -> ord1
            {
                let mut prev = 0u16;
                for (h, t) in [(term1_head, term1_tail), (ord1_head, ord1_tail)] {
                    if t == 0 { continue; }
                    (*np.add(prev as usize)).next1 = h;
                    (*np.add(h as usize)).prev1 = prev;
                    prev = t;
                }
                (*np.add(prev as usize)).next1 = 0;
                (*np.add(0)).prev1 = prev;
            }

            // 2. HOT ELIMINATION LOOP: pure register u128 shift-OR for 95% of joins!
            let mut left = n;
            let mut taken = 0usize;
            let mut spills = 0u64;
            let tp = scratch_out.as_mut_ptr();

            while left != 0 {
                let x = (*np).prev0 as usize;
                let y = (*np).prev1 as usize;
                let aw = (*np.add(x)).width;
                let bw = (*np.add(y)).width;
                let w = if aw < bw { aw } else { bw };
                left -= w;
                taken += 1;

                if x == y {
                    let px0 = (*np.add(x)).prev0;
                    (*np.add(px0 as usize)).next0 = 0;
                    (*np).prev0 = px0;
                    let px1 = (*np.add(x)).prev1;
                    (*np.add(px1 as usize)).next1 = 0;
                    (*np).prev1 = px1;
                    continue;
                }

                let wx = (*np.add(x)).word;
                let wy = (*np.add(y)).word;
                let target = if aw <= bw { x } else { y };

                // Concatenate word(x) || word(y) into `target`!
                if wx == 0 {
                    if target != y {
                        (*np.add(target)).word = wy;
                        if wy != 0 && (wy & LONG_WORD_FLAG) == 0 {
                            *wp.add(target) = *wp.add(y);
                        }
                    }
                } else if wy == 0 {
                    if target != x {
                        (*np.add(target)).word = wx;
                        if (wx & LONG_WORD_FLAG) == 0 {
                            *wp.add(target) = *wp.add(x);
                        }
                    }
                } else if (wx | wy) < 16 && wx + wy < 16 {
                    // FAST PATH (~95% of joins!): pure register u128 shift+OR, ZERO FlatSlice!
                    let ux = *wp.add(x);
                    let uy = *wp.add(y);
                    *wp.add(target) = ux | (uy << (wx * 8));
                    (*np.add(target)).word = wx + wy;
                } else {
                    // COLD PATH (~5% of joins): spill to FlatSlice in dead scratch_out
                    spills += 1;
                    let (lx, xp_off) = if (wx & LONG_WORD_FLAG) == 0 {
                        (wx as usize, usize::MAX)
                    } else {
                        let raw = wx & !LONG_WORD_FLAG;
                        let p = (raw & FLAT_MASK) as usize;
                        let ln = (raw >> 19) as usize;
                        if ln >= INREG_ESC {
                            (u32::from_le_bytes(*(tp.add(p - 4) as *const [u8; 4])) as usize, p)
                        } else {
                            (ln, p)
                        }
                    };
                    let (ly, yp_off) = if (wy & LONG_WORD_FLAG) == 0 {
                        (wy as usize, usize::MAX)
                    } else {
                        let raw = wy & !LONG_WORD_FLAG;
                        let p = (raw & FLAT_MASK) as usize;
                        let ln = (raw >> 19) as usize;
                        if ln >= INREG_ESC {
                            (u32::from_le_bytes(*(tp.add(p - 4) as *const [u8; 4])) as usize, p)
                        } else {
                            (ln, p)
                        }
                    };
                    let total_l = lx + ly;
                    let prefix = if total_l >= INREG_ESC { 4 } else { 0 };
                    let next_stop = tape_stop + total_l + prefix;
                    if next_stop > tape_limit {
                        return None;
                    }
                    let dst_off = tape_stop + prefix;
                    tape_stop = next_stop;
                    if prefix != 0 {
                        *(tp.add(dst_off - 4) as *mut [u8; 4]) = (total_l as u32).to_le_bytes();
                    }
                    if xp_off == usize::MAX {
                        let bx = (*wp.add(x)).to_le_bytes();
                        std::ptr::copy_nonoverlapping(bx.as_ptr(), tp.add(dst_off), INLINE);
                    } else {
                        std::ptr::copy_nonoverlapping(tp.add(xp_off), tp.add(dst_off), lx);
                    }
                    if yp_off == usize::MAX {
                        let by = (*wp.add(y)).to_le_bytes();
                        std::ptr::copy_nonoverlapping(by.as_ptr(), tp.add(dst_off + lx), INLINE);
                    } else {
                        std::ptr::copy_nonoverlapping(tp.add(yp_off), tp.add(dst_off + lx), ly);
                    }
                    let handle = ((total_l.min(INREG_ESC) as u32) << 19) | (dst_off as u32);
                    (*np.add(target)).word = LONG_WORD_FLAG | handle;
                }

                // Unlink / splice directly with u16 links (zero bit-masking!)
                if aw <= bw {
                    // pop_tail(x, 0)
                    let px0 = (*np.add(x)).prev0;
                    (*np.add(px0 as usize)).next0 = 0;
                    (*np).prev0 = px0;
                    // insert(y, x, 0)
                    let ny0 = (*np.add(y)).next0;
                    (*np.add(x)).prev0 = y as u16;
                    (*np.add(x)).next0 = ny0;
                    (*np.add(y)).next0 = x as u16;
                    (*np.add(ny0 as usize)).prev0 = x as u16;
                    if aw == bw {
                        // cut(y, 0)
                        let py0 = (*np.add(y)).prev0;
                        let ny0b = (*np.add(y)).next0;
                        (*np.add(py0 as usize)).next0 = ny0b;
                        (*np.add(ny0b as usize)).prev0 = py0;
                        // pop_tail(y, 1)
                        let py1 = (*np.add(y)).prev1;
                        (*np.add(py1 as usize)).next1 = 0;
                        (*np).prev1 = py1;
                    } else {
                        (*np.add(y)).width = bw - w;
                    }
                } else {
                    // pop_tail(y, 1)
                    let py1 = (*np.add(y)).prev1;
                    (*np.add(py1 as usize)).next1 = 0;
                    (*np).prev1 = py1;
                    // insert(x, y, 1)
                    let nx1 = (*np.add(x)).next1;
                    (*np.add(y)).prev1 = x as u16;
                    (*np.add(y)).next1 = nx1;
                    (*np.add(x)).next1 = y as u16;
                    (*np.add(nx1 as usize)).prev1 = y as u16;
                    (*np.add(x)).width = aw - w;
                }
            }
            stats.steps = taken;
            crate::v2_probe::INREG_SPILLS.fetch_add(spills, std::sync::atomic::Ordering::Relaxed);

            // 3. Assign bottom coordinates directly into `(prev1, next1)` packed as u32 (side-1 links dead after read!)
            {
                let mut first = (*np).next1 as usize;
                let mut last = (*np).prev1 as usize;
                let mut lo = 0u32;
                let mut hi = stats.retained as u32;
                while first != last {
                    let nf = (*np.add(first)).next1 as usize;
                    let pl = (*np.add(last)).prev1 as usize;
                    let wf = (*np.add(first)).width;
                    hi -= (*np.add(last)).width;
                    // Store bottom coordinate in `(prev1, next1)` as u32!
                    *(np.add(first) as *mut u32).add(1) = lo;
                    *(np.add(last) as *mut u32).add(1) = hi;
                    lo += wf;
                    if nf == last {
                        debug_assert_eq!(lo, hi);
                        break;
                    }
                    first = nf;
                    last = pl;
                }
                if first == last && first != 0 {
                    *(np.add(first) as *mut u32).add(1) = lo;
                }
            }

            // 4. Direct sealing from `words[id]` straight into `inline16` (ZERO FlatSlice reads for 94% of bands!)
            const LONG_TABLE: usize = 1024;
            let long_table = if edges.len() >= LONG_TABLE {
                edges[..LONG_TABLE].fill(0);
                &mut edges[..LONG_TABLE]
            } else {
                &mut [][..]
            };
            begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
            let mut cursors = [0usize; 256];
            let mut id = (*np).next0 as usize;
            let mut in_node = 0u32;
            let mut k = 0u32;

            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let node_width = (*np.add(id)).width;
                    let node_word = (*np.add(id)).word;
                    let width = (end - k).min(node_width - in_node);
                    let dst = *(np.add(id) as *const u32).add(1) + in_node;

                    let code = if node_word == 0 {
                        if collect_meta { rle_meta.raw_mass += width as usize; }
                        a as u32
                    } else if (node_word & LONG_WORD_FLAG) == 0 {
                        // FAST PATH (~94% of bands): already in u128 register!
                        let wlen = node_word as usize;
                        if collect_meta { rle_meta.raw_mass += (width as usize) * (wlen + 1); }
                        let mut arr = (*wp.add(id)).to_le_bytes();
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        if collect_meta {
                            let ab = a as u8;
                            if arr[wlen - 1] == ab {
                                let mut max_j = 2u8;
                                if wlen >= 2 && arr[wlen - 2] == ab {
                                    max_j = 3;
                                    if wlen >= 3 && arr[wlen - 3] == ab {
                                        max_j = 4;
                                    }
                                }
                                rle_meta.suffix_bands.push(super::super::interval_rle::SuffixBand {
                                    dst, span: width, a: ab, max_j,
                                });
                            }
                            if wlen >= 4 && super::super::interval_rle::swar_u128_has_interior_quartet(arr, wlen + 1) {
                                rle_meta.interior_bands.push(super::super::interval_rle::InteriorBand {
                                    dst, span: width, code,
                                });
                            }
                        }
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        // LONG PATH (~6% of bands)
                        let raw = node_word & !LONG_WORD_FLAG;
                        let p = (raw & FLAT_MASK) as usize;
                        let ln = (raw >> 19) as usize;
                        let wlen = if ln >= INREG_ESC {
                            u32::from_le_bytes(*(tp.add(p - 4) as *const [u8; 4])) as usize
                        } else {
                            ln
                        };
                        if collect_meta { rle_meta.raw_mass += (width as usize) * (wlen + 1); }
                        let start = spelling.len();
                        spelling.extend_from_slice(&scratch_out[p..p + wlen]);
                        spelling.push(a as u8);
                        let (code, long_flags) = if !long_table.is_empty() {
                            let bytes = &spelling[start..];
                            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                            let old_raw = long_table[idx];
                            let old = if collect_meta { (old_raw & 0xFFFF) as usize } else { old_raw as usize };
                            if old != 0 && lens[old] == LONG && super::super::long_word(&inline16[old], spelling) == bytes {
                                spelling.truncate(start);
                                (old as u32, (old_raw >> 16) as u8)
                            } else {
                                let flags = if collect_meta {
                                    super::super::interval_rle::scan_long_word_flags(bytes)
                                } else { 0 };
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                if !collect_meta {
                                    long_table[idx] = code;
                                } else if code < 65_536 {
                                    long_table[idx] = (u32::from(flags) << 16) | code;
                                }
                                (code, flags)
                            }
                        } else {
                            let flags = if collect_meta {
                                super::super::interval_rle::scan_long_word_flags(&spelling[start..])
                            } else { 0 };
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            (code, flags)
                        };
                        if collect_meta {
                            let suff = long_flags & 7;
                            if suff >= 2 {
                                rle_meta.suffix_bands.push(super::super::interval_rle::SuffixBand {
                                    dst, span: width, a: a as u8, max_j: suff,
                                });
                            }
                            if (long_flags >> 3) != 0 {
                                rle_meta.interior_bands.push(super::super::interval_rle::InteriorBand {
                                    dst, span: width, code,
                                });
                            }
                        }
                        code
                    };
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (*np.add(id)).next0 as usize;
                        in_node = 0;
                    }
                }
            }
            debug_assert_eq!(id, 0);
            if collect_meta {
                rle_meta.valid = true;
            }
            Some(cursors)
        }
    }
}
'''

# ---------------------------------------------------------------------------
# 3. Direct Hoisted Fast Speller (A3_3_DIRECT_FAST) in program.rs
# ---------------------------------------------------------------------------
FAST_SPELL_CODE = r'''
    #[inline(never)]
    fn emit_fast_hoisted(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        let t_em = crate::v2_probe::tnow();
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

        for &(first, last, count) in &self.segments {
            let mut page = first;
            loop {
                let words = if page == last { usize::from(count) } else { PAGE_CODES };
                let base = page_start(scratch_len, page, U16_PAGE_BYTES);
                let raw = scratch.get(base..base + words * 2)?;
                let mut i = 0usize;
                if d + words * INLINE <= dst_len {
                    let p_base = raw.as_ptr();
                    while i + 2 <= words {
                        unsafe {
                            let pair = u32::from_le((p_base.add(i * 2) as *const u32).read_unaligned());
                            let w0 = (pair & 0xFFFF) as usize;
                            let w1 = (pair >> 16) as usize;
                            let l0 = *w_ptr.add(w0);
                            let l1 = *w_ptr.add(w1);
                            if ((l0 | l1) & 0x80) == 0 {
                                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_ptr.add(d), INLINE);
                                d += usize::from(l0);
                                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst_ptr.add(d), INLINE);
                                d += usize::from(l1);
                                i += 2;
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
                            i += 2;
                            if d + (words - i) * INLINE > dst_len {
                                break;
                            }
                        }
                    }
                }
                while i < words {
                    let w = usize::from(u16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]));
                    let l = widths[w];
                    let b = if l == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(l)] };
                    dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                    d += b.len();
                    i += 1;
                }
                if d - at >= 16384 {
                    sum = crc::update_with(sum, &dst[at..d], kernels);
                    at = d;
                }
                if page == last { break; }
                page = self.arena.next_page[usize::from(page)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], kernels);
        crate::v2_probe::tadd(5, t_em);
        (d == self.len).then_some(!sum)
    }
'''

DRIVER = r'''//! Angle 1 v2 + Challenger 4B whole-decoder benchmark (100% BYTE-EXACT).
use mibz2::v2_probe as v2;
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
        ("BASE",               v2::MODE_BASE,         false),
        ("V2_M1_STREAM_FRONT", v2::MODE_STREAM_FRONT, false),
        ("V2_M2_INREG_ELIM",   v2::MODE_INREG_ELIM,   false),
        ("V2_M3_STREAM_INREG", v2::MODE_STREAM_INREG, false),
        ("V2_M4_FULL_STACK",   v2::MODE_FULL_STACK,   false),
        ("PF_BASE",            v2::MODE_BASE,         true),
        ("PF_M1_STREAM_FRONT", v2::MODE_STREAM_FRONT, true),
        ("PF_M2_INREG_ELIM",   v2::MODE_INREG_ELIM,   true),
        ("PF_M3_STREAM_INREG", v2::MODE_STREAM_INREG, true),
        ("PF_M4_FULL_STACK",   v2::MODE_FULL_STACK,   true),
    ];

    // Touch every page of pf_buf BEFORE timing so prefaulted arms have 0 page faults!
    let mut pf_buf = vec![1u8; ref_len];

    // 1. Exactness verification + stage diagnostic
    for &(name, mode, pf) in arms {
        v2::MODE.store(mode, Relaxed);
        v2::reset_stats();
        v2::TIMERS_ON.store(if pf { 1 } else { 0 }, Relaxed);
        if !pf {
            let (out, _) = v2::attempt(&data, workers).expect(name);
            assert!(out == reference, "EXACT MISMATCH on {name}");
            eprintln!("EXACT PASS: {name:20} stream_ok={} stream_bail={} inreg_ok={} inreg_spills={}",
                v2::STREAM_OK.load(Relaxed), v2::STREAM_BAIL.load(Relaxed),
                v2::INREG_OK.load(Relaxed), v2::INREG_SPILLS.load(Relaxed));
            drop(out);
        } else {
            let n = v2::attempt_into(&data, &mut pf_buf, workers).expect(name);
            assert_eq!(n, ref_len);
            assert!(pf_buf == reference, "EXACT MISMATCH on {name}");
            eprint!("EXACT PASS: {name:20} | stages(ms):");
            for i in 0..v2::N_STAGES {
                let ms = v2::NS[i].load(Relaxed) as f64 / 1e6;
                eprint!(" {}={:.1}", v2::NAMES[i], ms);
            }
            eprintln!();
        }
    }
    drop(reference);
    v2::TIMERS_ON.store(0, Relaxed);

    // 2. Interleaved untimered benchmark
    let mut res: Vec<Vec<(f64, f64, f64, f64, i64)>> = (0..arms.len()).map(|_| Vec::new()).collect();
    for r in 0..rounds {
        for k in 0..arms.len() {
            let idx = (k + r) % arms.len();
            let (name, mode, pf) = arms[idx];
            v2::MODE.store(mode, Relaxed);
            if !pf {
                let r0 = ru();
                let t0 = Instant::now();
                let (out, _) = v2::attempt(&data, workers).expect(name);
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
                let n = v2::attempt_into(&data, &mut pf_buf, workers).expect(name);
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
    let pf_base_cpu = median(res[5].iter().map(|x| x.1).collect());
    println!("\n=== Angle 1 v2 + Challenger 4B Results (wikidata x{repeat}, W={workers}, rounds={rounds}, 100% BYTE-EXACT) ===");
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
        s, d = ROOT / item, DEST / item
        if s.is_dir(): shutil.copytree(s, d)
        elif s.exists(): shutil.copy2(s, d)
    (DEST / "examples" / "angle1_v2.rs").write_text(DRIVER)

    # 1. Expose v2_probe in src/lib.rs
    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + V2_MOD)

    # 2. Expose STEPS + second + seq_is_injective in src/runs.rs
    patch(DEST / "src/runs.rs",
        "struct Step {",
        "pub(crate) struct Step {")
    patch(DEST / "src/runs.rs",
        "    a: [u8; 16],\n    b: [u8; 16],\n    c: [u8; 16],\n    d: [u8; 16],",
        "    pub(crate) a: [u8; 16],\n    pub(crate) b: [u8; 16],\n    pub(crate) c: [u8; 16],\n    pub(crate) d: [u8; 16],")
    patch(DEST / "src/runs.rs",
        "static STEPS: [Step; 32] =",
        "#[inline(always)]\npub(crate) fn steps_ptr() -> *const Step { STEPS.as_ptr() }\n#[cfg(target_arch = \"x86_64\")]\n#[target_feature(enable = \"avx2\")]\n#[inline]\npub(crate) unsafe fn mtf_second(tail: *mut u8, pos: usize, f1: std::arch::x86_64::__m128i, idx: std::arch::x86_64::__m256i) -> u8 { second(tail, pos, f1, idx) }\nstatic STEPS: [Step; 32] =")
    patch(DEST / "src/runs.rs",
        "fn seq_is_injective(",
        "pub(crate) fn seq_is_injective(")

    # 3. Expose read_block_header + decode_runs in src/block.rs
    patch(DEST / "src/block.rs",
        "enum ParsedHeader {",
        "pub(crate) enum ParsedHeader {")
    patch(DEST / "src/block.rs",
        "fn read_block_header(",
        "pub(crate) fn read_block_header(")
    patch(DEST / "src/block.rs",
        "fn decode_runs<S: SymSink>(",
        "pub(crate) fn decode_runs<S: SymSink>(")
    patch(DEST / "src/block.rs",
        "    runs: Box<[(u8, u16); MAX_SELECTORS]>,\n    tables: Box<[Huff; MAX_GROUPS]>,\n    chunk: Box<[u8; CHUNK_LEN]>,\n    patches: Box<Patches>,",
        "    pub(crate) runs: Box<[(u8, u16); MAX_SELECTORS]>,\n    pub(crate) tables: Box<[Huff; MAX_GROUPS]>,\n    pub(crate) chunk: Box<[u8; CHUNK_LEN]>,\n    pub(crate) patches: Box<Patches>,")
    # Also make ParsedHeader::Block fields accessible (enum variants are already pub(crate) when enum is pub(crate))

    # 4. Add InRegElim to src/open/endpoint/out_scratch_flat.rs & scratch Vecs to Kernel in src/open.rs
    osf = DEST / "src/open/endpoint/out_scratch_flat.rs"
    osf.write_text(osf.read_text() + "\n" + INREG_ELIM_CODE)
    patch(DEST / "src/open.rs",
        "    rle_meta: interval_rle::RleMeta,\n}",
        "    rle_meta: interval_rle::RleMeta,\n    inreg_nodes: Vec<endpoint::Node16>,\n    inreg_words: Vec<u128>,\n}")
    patch(DEST / "src/open/endpoint.rs",
        "mod out_scratch_flat;",
        "mod out_scratch_flat;\n#[cfg(feature = \"out-scratch-flat\")]\npub(in crate::open) use out_scratch_flat::Node16;")
    # Route induced_shipped to induced_inreg_u128 when enabled!
    patch(DEST / "src/open.rs",
        "        #[cfg(feature = \"out-scratch-flat\")]\n        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);",
        "        #[cfg(feature = \"out-scratch-flat\")]\n        {\n            let t_i = crate::v2_probe::tnow();\n            let c = if crate::v2_probe::use_inreg_elim() {\n                self.induced_inreg_u128(ns, n, thin, stats, tail)\n            } else {\n                self.induced_out_scratch_flat(ns, n, thin, stats, tail)\n            };\n            crate::v2_probe::tadd(1, t_i);\n            return c;\n        }")

    # 5. Add StreamOpenSink + OpenCellsOf::try_stream_program in src/open.rs
    patch(DEST / "src/open.rs",
        "pub(crate) const LIMIT: u32 = 16;",
        STREAM_SINK_OPEN_CODE + "\npub(crate) const LIMIT: u32 = 16;")
    patch(DEST / "src/open.rs",
        "    pub(crate) fn try_program(",
        '''    /// Direct streaming `Huff-1KiB-Chunk -> MTF -> Slot8-AVX2 OutQ16 + Strips -> Open Program`
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_stream_program(
        &mut self,
        br: &mut crate::bits::Bits,
        level: u32,
        scan: &mut crate::block::ScanScratch,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<(u32, usize, u64)> {
        use crate::block::{decode_runs, read_block_header, ParsedHeader};
        let t0 = crate::v2_probe::tnow();
        let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) = match read_block_header(br, level, scan).ok()? {
            ParsedHeader::Block { crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r } =>
                (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            ParsedHeader::End(_) => return None,
        };
        #[cfg(target_arch = "x86_64")]
        let has_isa = k.avx2 && std::is_x86_feature_detected!("bmi1") && std::is_x86_feature_detected!("bmi2");
        #[cfg(not(target_arch = "x86_64"))]
        let has_isa = false;
        if !has_isa || max_len < 65_536 || max_len > 900_000 || orig_ptr as usize >= max_len
            || !crate::runs::seq_is_injective(&seq_to_unseq, eob)
        {
            crate::v2_probe::STREAM_BAIL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        work.resize(max_len + INLINE, 0);
        let data = br.parts().0;
        let (res, r_end, stream_out) = {
            let mut sink = StreamOpenSink::new(
                &mut work[..],
                &mut self.open.spill,
                &mut self.open.edges,
                &seq_to_unseq,
                orig_ptr,
                max_len,
                true,
            );
            let (res, r_end) = decode_runs(
                &scan.tables,
                &scan.runs[..n_runs],
                r,
                data,
                &mut scan.chunk,
                &mut scan.patches,
                &mut sink,
            );
            let out = if res.is_ok() { sink.finish_stream() } else { None };
            (res, r_end, out)
        };
        br.set(r_end);
        if res.is_err() || br.overran() {
            crate::v2_probe::STREAM_BAIL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        let Some((f, ns, heads, n)) = stream_out else {
            crate::v2_probe::STREAM_BAIL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        };
        crate::v2_probe::tadd(0, t0);
        // Now run Open's exact finish (induced + wire_fwd + interval_rle + chase_pages)!
        self.open.rle_meta.enabled = true;
        let (stats, mark, bits) = self.open.finish::<true, true>(
            &f, ns, &[], n as u32, orig_ptr, LIMIT, &mut work[..], &heads,
        );
        self.open.rle_meta.enabled = false;
        if !self.open.predecessor.is_none() || !self.open.extra.is_empty() {
            crate::v2_probe::STREAM_BAIL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        let len = plan.capture(&mut self.open, n, stats.retained, mark, bits, scratch)?;
        crate::v2_probe::STREAM_OK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some((crc, len, br.bit_pos()))
    }

    pub(crate) fn try_program(''')

    # 6. Wire fast hoisted speller + stage timers in program.rs and open.rs
    patch(DEST / "src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "// staged research\n")
    patch(DEST / "src/open/out_tail_tour.rs", "fn copy_long_slice(", "pub(super) fn copy_long_slice(")
    patch(DEST / "src/open/out_tail_tour.rs",
        "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}",
        "pub(super) struct Arena {\n    pub(super) next_page: Vec<u16>,\n}")
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "    pub(crate) fn reset(&mut self) {\n        self.len = 0;\n    }",
        "    pub(crate) fn reset(&mut self) {\n        self.len = 0;\n    }" + FAST_SPELL_CODE)
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
        "        let t_ir = crate::v2_probe::tnow();\n        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {")
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {",
        "        crate::v2_probe::tadd(4, t_ir);\n        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {")
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
        "        let t_ch = crate::v2_probe::tnow();\n        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n        crate::v2_probe::tadd(3, t_ch);")
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "        self.emit(scratch, dst, kernels)",
        "        if crate::v2_probe::use_fast_spell() { return self.emit_fast_hoisted(scratch, dst, kernels); }\n        let t_em = crate::v2_probe::tnow();\n        let r = self.emit(scratch, dst, kernels);\n        crate::v2_probe::tadd(5, t_em);\n        r")
    patch(DEST / "src/open.rs",
        "        } else if QUEUE {\n            wire_fwd_edges::<CHUNK, STRIDE>(",
        "        } else if QUEUE {\n            let t_w = crate::v2_probe::tnow();\n            wire_fwd_edges::<CHUNK, STRIDE>(")
    patch(DEST / "src/open.rs",
        "                &mut self.rle_meta,\n            );",
        "                &mut self.rle_meta,\n            );\n            crate::v2_probe::tadd(2, t_w);")

    # 7. Hook V2_M1_STREAM_FRONT into src/placed/contiguous.rs Decoder::plan
    patch(DEST / "src/placed/contiguous.rs",
        "        let mut br = Bits::at(item_window(data, bit), bit);\n        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(",
        '''        let t_front = crate::v2_probe::tnow();
        if crate::v2_probe::use_stream_front() {
            let mut br_s = Bits::at(item_window(data, bit), bit);
            #[cfg(feature = "out-scratch-flat")]
            {
                let program = buf.program.get_or_insert_with(Box::default);
                program.reset();
                buf.settled_crc = None;
                if let Some((crc, len, end)) = self.scratch.inverse.try_stream_program(
                    &mut br_s, level, &mut self.scan, &mut self.scratch.rle, &mut buf.pre, program, k
                ) {
                    return Some(Plan { end, level, len, crc });
                }
                program.reset();
            }
        }
        let mut br = Bits::at(item_window(data, bit), bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(''')
    patch(DEST / "src/placed/contiguous.rs",
        "                    s.inverse\n                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)",
        "                    { crate::v2_probe::tadd(0, t_front); s.inverse.try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k) }")

    print(f"Staged Angle 1 v2 at {DEST}")

if __name__ == "__main__":
    main()
