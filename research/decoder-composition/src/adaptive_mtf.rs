#![deny(unsafe_op_in_unsafe_fn)]
//! V7 zero-replay adaptive L1d-chunked MTF+RLE2 engine (`AdaptiveChunkMtf`).
//!
//! - Inlines `second_inline` with hoisted `idx` (matching `src/runs.rs::front_avx2`), eliminating
//!   the `#[cold] #[inline(never)] second_cold` call cliff on high-alphabet `text` blocks.
//! - Probes Chunk 0 into a tiny reused `probe_runs: Vec<u32>` before allocating `ws.open` or
//!   `ws.buf`, then transitions in-place (zero Huffman/MTF replay, zero fitted `n_sel` magic
//!   threshold, zero `ws.open` allocation on non-Open blocks) to either:
//!     * `OpenFold` (zero `syms`, zero `runs`, streaming Open admission caps), or
//!     * `CompactU16Runs` (direct single-pass `u16` `Runs` + stack `[u32; 256]` counts,
//!       2× smaller than `Vec<u32>` `packed_runs`, zero batch copy, zero second counts pass).

use crate::chunk_mtf::{OpenFoldTarget, CAP};
use crate::huff::{ChunkSink, SinkStop, MAX_CHUNK_LEN};
use crate::open::{self, FoldHeads};

const BATCH: usize = 512;
const BITMAP_WORDS: usize = MAX_CHUNK_LEN / 64 + 4;

#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

#[cfg(target_arch = "x86_64")]
const fn build_steps() -> [Step; 32] {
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
static STEPS: [Step; 32] = build_steps();

#[repr(C, align(64))]
struct MtfState {
    front: [u8; 32],
    tail: [u8; 224],
}

fn s2u_injective(s2u: &[u8; 256], used: usize) -> bool {
    let mut seen = [0u64; 4];
    for &b in &s2u[..used.min(256)] {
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
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn second_inline(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    let v = unsafe { *tail.add(t) };
    let row = |j: usize| unsafe { _mm256_load_si256(tail.add(32 * j) as *const __m256i) };
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        unsafe {
            _mm256_store_si256(
                tail as *mut __m256i,
                _mm256_blendv_epi8(r0, on(r0, below0), m),
            );
        }
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            unsafe {
                _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
            }
        }
    }
    v
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn build_bitmaps_u8_avx2(
    chunk: &[u8],
    patches: &[u16],
    lit: &mut [u64; BITMAP_WORDS],
    one: &mut [u64; BITMAP_WORDS],
) -> usize {
    use std::arch::x86_64::*;
    let len = chunk.len();
    let sp = chunk.as_ptr();
    let lit32 = lit.as_mut_ptr() as *mut u32;
    let one32 = one.as_mut_ptr() as *mut u32;
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let mut ci = 0usize;
    while ci * 32 + 32 <= len {
        let v = unsafe { _mm256_loadu_si256(sp.add(ci * 32) as *const __m256i) };
        let is_run = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(v, v1), v)) as u32;
        let is_runa = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, v0)) as u32;
        unsafe {
            *lit32.add(ci) = !is_run;
            *one32.add(ci) = !is_runa;
        }
        ci += 1;
    }
    let rem_start = ci * 32;
    if rem_start < len {
        let mut l = 0u32;
        let mut o = 0u32;
        for (t, &b) in chunk[rem_start..].iter().enumerate() {
            if b != 0 {
                o |= 1u32 << t;
            }
            if b > 1 {
                l |= 1u32 << t;
            }
        }
        unsafe {
            *lit32.add(ci) = l;
            *one32.add(ci) = o;
        }
        ci += 1;
    }
    let last_word = (len - 1) / 64;
    let zero_u32_end = ((last_word + 3) * 2).min(BITMAP_WORDS * 2);
    for i in ci..zero_u32_end {
        unsafe {
            *lit32.add(i) = 0;
            *one32.add(i) = 0;
        }
    }
    for &p in patches {
        let idx = p as usize;
        if idx < len {
            lit[idx >> 6] |= 1u64 << (idx & 63);
            one[idx >> 6] |= 1u64 << (idx & 63);
        }
    }
    last_word
}

#[inline(always)]
fn push_u16_run(runs_u16: &mut Vec<u16>, counts: &mut [u32; 256], c: u8, len: u64) {
    if len == 0 {
        return;
    }
    counts[usize::from(c)] += len as u32;
    let hi = (c as u16) << 8;
    let mut left = len;
    while left > 0 {
        let take = left.min(CAP as u64) as u16;
        runs_u16.push(hi | take);
        left -= u64::from(take);
    }
}

pub enum AdaptiveOutcome {
    Open {
        f: open::First,
        ns: usize,
        heads: FoldHeads,
        over: bool,
    },
    Runs,
}

enum Mode<'a> {
    Empty,
    Probe {
        open: &'a mut open::Kernel,
        buf: &'a mut Vec<u8>,
        probe_runs: &'a mut Vec<u32>,
        runs_u16: &'a mut Vec<u16>,
        counts: &'a mut [u32; 256],
        n_sel: usize,
        orig_ptr: u32,
        strips: usize,
    },
    Open(OpenFoldTarget<'a>),
    Runs {
        runs_u16: &'a mut Vec<u16>,
        counts: &'a mut [u32; 256],
    },
}

pub struct AdaptiveChunkMtf<'a> {
    mtf: MtfState,
    mode: Mode<'a>,
    max_len: u64,
    injective: bool,
    has_open: bool,
    open_byte: u8,
    carry_bits: u64,
    carry_len: u32,
    pub n: u64,
    pub recs: usize,
    pub chunks_seen: usize,
    pub probe_routed_runs: bool,
    use_avx2: bool,
}

impl<'a> AdaptiveChunkMtf<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
        orig_ptr: u32,
        try_open: bool,
        open: &'a mut open::Kernel,
        buf: &'a mut Vec<u8>,
        probe_runs: &'a mut Vec<u32>,
        runs_u16: &'a mut Vec<u16>,
        counts: &'a mut [u32; 256],
        use_avx2: bool,
    ) -> Self {
        let mut front = [0u8; 32];
        front.copy_from_slice(&seq_to_unseq[..32]);
        let mut tail = [0u8; 224];
        tail.copy_from_slice(&seq_to_unseq[32..]);
        let injective = s2u_injective(seq_to_unseq, n_in_use.clamp(1, 256));
        #[cfg(target_arch = "x86_64")]
        let avx2_ok = use_avx2
            && std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2_ok = {
            let _ = use_avx2;
            false
        };

        let mode = if try_open {
            probe_runs.clear();
            let strips = max_len / (open::LIMIT as usize + 1) + 2;
            Mode::Probe {
                open,
                buf,
                probe_runs,
                runs_u16,
                counts,
                n_sel,
                orig_ptr,
                strips,
            }
        } else {
            runs_u16.clear();
            let est = (n_sel * 50).min(max_len) + max_len / CAP as usize + 64;
            if runs_u16.capacity() < est {
                runs_u16.reserve(est - runs_u16.len());
            }
            counts.fill(0);
            Mode::Runs { runs_u16, counts }
        };

        Self {
            mtf: MtfState { front, tail },
            mode,
            max_len: max_len as u64,
            injective,
            has_open: false,
            open_byte: seq_to_unseq[0],
            carry_bits: 0,
            carry_len: 0,
            n: 0,
            recs: 0,
            chunks_seen: 0,
            probe_routed_runs: false,
            use_avx2: avx2_ok,
        }
    }

    pub fn into_outcome(mut self) -> AdaptiveOutcome {
        match std::mem::replace(&mut self.mode, Mode::Empty) {
            Mode::Open(target) => {
                let (f, ns, heads, over) = target.sink.into_state();
                AdaptiveOutcome::Open { f, ns, heads, over }
            }
            Mode::Runs { .. } => AdaptiveOutcome::Runs,
            Mode::Probe {
                probe_runs,
                runs_u16,
                counts,
                ..
            } => {
                // Runt/short block that reached EOB inside Probe: drain directly into `runs_u16`.
                runs_u16.clear();
                counts.fill(0);
                for &packed in probe_runs.iter() {
                    let c = (packed >> 24) as u8;
                    let w = u64::from(packed & 0x00FF_FFFF);
                    push_u16_run(runs_u16, counts, c, w);
                }
                AdaptiveOutcome::Runs
            }
            Mode::Empty => AdaptiveOutcome::Runs,
        }
    }

    #[inline(always)]
    fn emit_single_run(&mut self, c: u8, len: u64) -> Result<(), SinkStop> {
        if len == 0 {
            return Ok(());
        }
        self.n += len;
        if self.n > self.max_len {
            return Err(SinkStop::Overflow);
        }
        self.recs += len.div_ceil(CAP as u64) as usize;
        match &mut self.mode {
            Mode::Probe { probe_runs, .. } => {
                probe_runs.push(((c as u32) << 24) | (len as u32));
            }
            Mode::Open(target) => {
                target.sink.run(c, len as u32);
            }
            Mode::Runs { runs_u16, counts } => {
                push_u16_run(runs_u16, counts, c, len);
            }
            Mode::Empty => {}
        }
        Ok(())
    }

    #[inline(always)]
    fn maybe_decide_after_chunk(&mut self) -> Result<(), SinkStop> {
        match &mut self.mode {
            Mode::Open(target) => {
                use crate::chunk_mtf::ChunkTarget;
                target.after_chunk(self.n, self.recs, self.chunks_seen)
            }
            Mode::Runs { .. } | Mode::Empty => Ok(()),
            Mode::Probe { .. } => {
                // Wait until at least 256 rows have been decoded (almost always chunk 0).
                if self.n < 256 {
                    return Ok(());
                }
                let bound = self.max_len as usize;
                let recs_refused = (open::OPEN_BAND.0 * bound).div_ceil(open::OPEN_BAND.1);
                // Whole-block dense routing uses `n_sel * 50 / bound` in `decoder.rs` (BWT
                // prefix chunk 0 is sorted by smallest byte and is NOT an unbiased density
                // sample). Here we screen only ultra-long-run blocks (`recs * 64 < n`, e.g.
                // `runs`) and early cap exhaustion before allocating `ws.open`.
                let choose_open = self.recs < recs_refused
                    && !(self.n >= 16_384 && (self.recs as u64) * 64 < self.n);

                let Mode::Probe {
                    open,
                    buf,
                    probe_runs,
                    runs_u16,
                    counts,
                    n_sel,
                    orig_ptr,
                    strips,
                } = std::mem::replace(&mut self.mode, Mode::Empty)
                else {
                    unreachable!();
                };

                if choose_open {
                    let room = bound + bound / 16 + 64;
                    if buf.capacity() < room {
                        buf.reserve_exact(room - buf.len());
                    }
                    buf.resize(bound + open::INLINE, 0);
                    let buf_slice = Vec::as_mut_slice(buf);
                    let sink = open.begin_fold_sink(buf_slice, bound as u32, strips, orig_ptr);
                    let mut target = OpenFoldTarget::new(sink, bound, false);
                    if !probe_runs.is_empty() {
                        target.sink.batch(probe_runs, self.injective);
                    }
                    use crate::chunk_mtf::ChunkTarget;
                    let check = target.after_chunk(self.n, self.recs, self.chunks_seen);
                    self.mode = Mode::Open(target);
                    check
                } else {
                    self.probe_routed_runs = true;
                    runs_u16.clear();
                    let est = (n_sel * 50).min(bound) + bound / CAP as usize + 64;
                    if runs_u16.capacity() < est {
                        runs_u16.reserve(est - runs_u16.len());
                    }
                    counts.fill(0);
                    for &packed in probe_runs.iter() {
                        let c = (packed >> 24) as u8;
                        let w = u64::from(packed & 0x00FF_FFFF);
                        push_u16_run(runs_u16, counts, c, w);
                    }
                    self.mode = Mode::Runs { runs_u16, counts };
                    Ok(())
                }
            }
        }
    }

    /// Pass 2 for `Open` / `Probe`: writes packed `(c << 24) | total` into `batch` with
    /// inlined `second_inline` and hoisted `idx`.
    #[cfg(target_arch = "x86_64")]
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[allow(clippy::too_many_arguments)]
    unsafe fn fill_chunk_batch_avx2(
        mtf: &mut MtfState,
        sp: *const u8,
        len: usize,
        litp: *const u64,
        onep: *const u64,
        last_word: usize,
        mut wi: usize,
        mut w: u64,
        mut tz: usize,
        batch: &mut [u32; BATCH],
    ) -> Result<(usize, bool, usize, u64, usize, u8, u32, u64, u64, usize), SinkStop> {
        use std::arch::x86_64::*;
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );

        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };

        let out0 = batch.as_mut_ptr();
        let mut out = out0;
        let out_end = unsafe { out0.add(BATCH) };

        let mut added_n = 0u64;
        let mut extra_recs = 0usize;
        let mut done = false;
        let mut last_c = 0u8;
        let mut tail_r = 0u32;
        let mut tail_bits = 0u64;

        loop {
            let raw = unsafe { *spw.add(tz) } as usize;
            let s = if raw == 0 { 256 } else { raw };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let dd = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, dd));
                f0 = g0;
            } else {
                let v = unsafe { second_inline(tail, (s - 1).min(255) - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let span = t2 - tz;
                if span > 22 {
                    return Err(SinkStop::Overflow);
                }
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                tz = t2;
                added_n += total;
                if total > CAP as u64 {
                    extra_recs += (total.div_ceil(CAP as u64) - 1) as usize;
                }
                unsafe {
                    *out = ((c << 24) | total) as u32;
                    out = out.add(1);
                }
                if out == out_end {
                    break;
                }
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    let nw = unsafe { *litp.add(wi) };
                    if nw != 0 {
                        let t = nw.trailing_zeros() as usize;
                        w = nw & (nw - 1);
                        break Some(t);
                    }
                };
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        let span = q2 - q;
                        if span > 22 {
                            return Err(SinkStop::Overflow);
                        }
                        let from = q + 1;
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                        added_n += total;
                        if total > CAP as u64 {
                            extra_recs += (total.div_ceil(CAP as u64) - 1) as usize;
                        }
                        unsafe {
                            *out = ((c << 24) | total) as u32;
                            out = out.add(1);
                        }
                        if out == out_end {
                            break;
                        }
                    }
                    None => {
                        done = true;
                        last_c = c as u8;
                        let rem = len - 1 - q;
                        if rem > 21 {
                            return Err(SinkStop::Overflow);
                        }
                        tail_r = rem as u32;
                        if tail_r != 0 {
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            tail_bits = _bzhi_u64(bits, tail_r);
                        }
                        break;
                    }
                }
            }
        }

        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        let blen = unsafe { out.offset_from(out0) as usize };
        Ok((
            blen, done, wi, w, tz, last_c, tail_r, tail_bits, added_n, extra_recs,
        ))
    }

    /// Direct single-pass `u16` `Runs` + `[u32; 256]` counts Pass 2 for `Mode::Runs` (`text`, `runs`,
    /// `pattern`, `onebyte`): eliminates `[u32; 512]` batching, `Vec<u32>` `packed_runs`, and
    /// second-pass `counts` accumulation, matching `src/runs.rs::front_avx2` directly on L1d `u8` chunks.
    #[cfg(target_arch = "x86_64")]
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[allow(clippy::too_many_arguments)]
    unsafe fn fill_chunk_u16_runs_avx2(
        mtf: &mut MtfState,
        sp: *const u8,
        len: usize,
        litp: *const u64,
        onep: *const u64,
        last_word: usize,
        mut wi: usize,
        mut w: u64,
        mut tz: usize,
        max_add_n: u64,
        runs_u16: &mut Vec<u16>,
        counts: &mut [u32; 256],
    ) -> Result<(u64, u8, u32, u64), SinkStop> {
        use std::arch::x86_64::*;
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );

        // Reserve enough for every literal in this chunk + max possible cap-127 splits within `max_add_n`.
        let max_extra = (max_add_n / CAP as u64) as usize + 2;
        let need_total = len + max_extra;
        if runs_u16.capacity() - runs_u16.len() < need_total {
            runs_u16.reserve(need_total);
        }
        let base_len = runs_u16.len();
        let out0 = unsafe { runs_u16.as_mut_ptr().add(base_len) };
        let mut out = out0;

        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        let mut added_n = 0u64;
        let last_c;
        let tail_r;
        let mut tail_bits = 0u64;

        macro_rules! emit_u16 {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                added_n += total;
                if added_n > max_add_n {
                    return Err(SinkStop::Overflow);
                }
                if total > CAP as u64 {
                    if $span > 22 {
                        return Err(SinkStop::Overflow);
                    }
                    counts[c as usize] += total as u32;
                    let mut left = total;
                    while left > 0 {
                        let l = left.min(CAP as u64);
                        unsafe {
                            *out = ((c << 8) | l) as u16;
                            out = out.add(1);
                        }
                        left -= l;
                    }
                } else {
                    unsafe {
                        *(out as *mut u8) = total as u8;
                        *(out as *mut u8).add(1) = c as u8;
                        out = out.add(1);
                    }
                    counts[c as usize] += total as u32;
                }
            }};
        }

        loop {
            let raw = unsafe { *spw.add(tz) } as usize;
            let s = if raw == 0 { 256 } else { raw };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let dd = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, dd));
                f0 = g0;
            } else {
                let v = unsafe { second_inline(tail, (s - 1).min(255) - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let span = t2 - tz;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                tz = t2;
                emit_u16!(c, total, span);
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    let nw = unsafe { *litp.add(wi) };
                    if nw != 0 {
                        let t = nw.trailing_zeros() as usize;
                        w = nw & (nw - 1);
                        break Some(t);
                    }
                };
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        let span = q2 - q;
                        let from = q + 1;
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                        emit_u16!(c, total, span);
                    }
                    None => {
                        last_c = c as u8;
                        let rem = len - 1 - q;
                        if rem > 21 {
                            return Err(SinkStop::Overflow);
                        }
                        tail_r = rem as u32;
                        if tail_r != 0 {
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            tail_bits = _bzhi_u64(bits, tail_r);
                        }
                        break;
                    }
                }
            }
        }

        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
            let written = out.offset_from(out0) as usize;
            runs_u16.set_len(base_len + written);
        }
        Ok((added_n, last_c, tail_r, tail_bits))
    }

    #[cfg(target_arch = "x86_64")]
    fn consume_avx2(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        let len = chunk.len();
        let mut lit = [0u64; BITMAP_WORDS];
        let mut one = [0u64; BITMAP_WORDS];
        let last_word = unsafe { build_bitmaps_u8_avx2(chunk, patches, &mut lit, &mut one) };

        let mut wi = 0usize;
        let mut w = lit[0];
        let first = loop {
            if w != 0 {
                let t = w.trailing_zeros() as usize;
                w &= w - 1;
                break Some(t);
            }
            if wi == last_word {
                break None;
            }
            wi += 1;
            w = lit[wi];
        };

        let Some(mut tz) = first else {
            let head_r = len as u32;
            if self.carry_len + head_r > 21 {
                return Err(SinkStop::Overflow);
            }
            let head_bits = one[0] & ((1u64 << head_r) - 1);
            self.carry_bits |= head_bits << self.carry_len;
            self.carry_len += head_r;
            self.chunks_seen += 1;
            return self.maybe_decide_after_chunk();
        };

        let q0 = wi * 64 + tz;
        let head_r = q0 as u32;
        let r = self.carry_len + head_r;
        if r > 21 {
            return Err(SinkStop::Overflow);
        }
        let head_bits = if head_r == 0 {
            0
        } else {
            one[0] & ((1u64 << head_r) - 1)
        };
        let combined = self.carry_bits | (head_bits << self.carry_len);
        let run_len = if self.has_open {
            (1u64 << r) | combined
        } else {
            ((1u64 << r) | combined) - 1
        };
        self.carry_bits = 0;
        self.carry_len = 0;
        self.emit_single_run(self.open_byte, run_len)?;

        // Fast direct `u16` `Runs` path (zero batch buffer, zero double pass).
        if let Mode::Runs { runs_u16, counts } = &mut self.mode {
            let max_add_n = self.max_len - self.n;
            let (added_n, last_c, tail_r, tail_bits) = unsafe {
                Self::fill_chunk_u16_runs_avx2(
                    &mut self.mtf,
                    chunk.as_ptr(),
                    len,
                    lit.as_ptr(),
                    one.as_ptr(),
                    last_word,
                    wi,
                    w,
                    tz,
                    max_add_n,
                    runs_u16,
                    counts,
                )?
            };
            self.n += added_n;
            self.has_open = true;
            self.open_byte = last_c;
            self.carry_len = tail_r;
            self.carry_bits = tail_bits;
            self.chunks_seen += 1;
            return Ok(());
        }

        // `Mode::Open` or `Mode::Probe` path.
        let mut batch = [0u32; BATCH];
        loop {
            let (blen, done, nwi, nw, ntz, last_c, tail_r, tail_bits, added_n, extra_recs) = unsafe {
                Self::fill_chunk_batch_avx2(
                    &mut self.mtf,
                    chunk.as_ptr(),
                    len,
                    lit.as_ptr(),
                    one.as_ptr(),
                    last_word,
                    wi,
                    w,
                    tz,
                    &mut batch,
                )?
            };
            if blen != 0 {
                self.n += added_n;
                if self.n > self.max_len {
                    return Err(SinkStop::Overflow);
                }
                self.recs += blen + extra_recs;
                match &mut self.mode {
                    Mode::Probe { probe_runs, .. } => {
                        probe_runs.extend_from_slice(&batch[..blen]);
                    }
                    Mode::Open(target) => {
                        target.sink.batch(&batch[..blen], self.injective);
                    }
                    Mode::Runs { .. } | Mode::Empty => unreachable!(),
                }
            }
            wi = nwi;
            w = nw;
            tz = ntz;
            if done {
                self.has_open = true;
                self.open_byte = last_c;
                self.carry_len = tail_r;
                self.carry_bits = tail_bits;
                break;
            }
        }

        self.chunks_seen += 1;
        self.maybe_decide_after_chunk()
    }

    fn consume_scalar(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        let mut pi = 0usize;
        for (idx, &raw) in chunk.iter().enumerate() {
            let s = if pi < patches.len() && patches[pi] as usize == idx {
                pi += 1;
                256usize
            } else {
                raw as usize
            };
            if s <= 1 {
                if self.carry_len >= 21 {
                    return Err(SinkStop::Overflow);
                }
                self.carry_bits |= (s as u64) << self.carry_len;
                self.carry_len += 1;
                continue;
            }
            let r = self.carry_len;
            let run_len = if self.has_open {
                (1u64 << r) | self.carry_bits
            } else {
                ((1u64 << r) | self.carry_bits) - 1
            };
            self.carry_bits = 0;
            self.carry_len = 0;
            self.emit_single_run(self.open_byte, run_len)?;

            let nn = (s - 1).min(255);
            let c = if nn < 32 {
                let v = self.mtf.front[nn];
                self.mtf.front.copy_within(0..nn, 1);
                self.mtf.front[0] = v;
                v
            } else {
                let t = nn - 32;
                let v = self.mtf.tail[t];
                let spill = self.mtf.front[31];
                self.mtf.tail.copy_within(0..t, 1);
                self.mtf.tail[0] = spill;
                self.mtf.front.copy_within(0..31, 1);
                self.mtf.front[0] = v;
                v
            };
            self.has_open = true;
            self.open_byte = c;
        }
        self.chunks_seen += 1;
        self.maybe_decide_after_chunk()
    }
}

impl ChunkSink for AdaptiveChunkMtf<'_> {
    #[inline(never)]
    fn consume(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        if chunk.is_empty() {
            return Ok(());
        }
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 {
            return self.consume_avx2(chunk, patches);
        }
        self.consume_scalar(chunk, patches)
    }

    #[inline(never)]
    fn finish_eob(&mut self, _eob: u16) -> Result<(), SinkStop> {
        if self.has_open || self.carry_len > 0 {
            let r = self.carry_len;
            let run_len = if self.has_open {
                (1u64 << r) | self.carry_bits
            } else {
                ((1u64 << r) | self.carry_bits) - 1
            };
            self.carry_bits = 0;
            self.carry_len = 0;
            self.has_open = false;
            self.emit_single_run(self.open_byte, run_len)?;
        }
        Ok(())
    }
}
