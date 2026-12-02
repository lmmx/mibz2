#![deny(unsafe_op_in_unsafe_fn)]
//! Zero-`syms`, L1d-chunked pure-`u8` AVX2/XMM MTF + RLE2 engine driven directly from
//! `Huff::decode_run`'s `ChunkSink`.
//!
//! Eliminates both `syms: Vec<u16>` (up to 1.8 MiB/block) and `runs: Vec<u16>` (on Open blocks)
//! by running Pass 1 (`u8` AVX2 -> stack `[u64; 68]` bitmaps) and Pass 2 (pure 128-bit XMM MTF
//! -> stack `[u32; 512]` packed runs) directly on each L1d-hot `chunk: &[u8]` + sparse `patches`.

use crate::huff::{ChunkSink, SinkStop, MAX_CHUNK_LEN};
use crate::open::{self, FoldSink};

pub const CAP: u32 = 127;
const BATCH: usize = 512;
const BITMAP_WORDS: usize = MAX_CHUNK_LEN / 64 + 4; // 68 u64s = 544 B on stack

pub trait ChunkTarget {
    fn run(&mut self, c: u8, width: u32);
    fn batch(&mut self, runs: &[u32], injective: bool);
    fn after_chunk(&mut self, n: u64, recs: usize, chunks_seen: usize) -> Result<(), SinkStop>;
}

/// Direct Open-kernel `FoldSink` target with streaming Open admission guards.
pub struct OpenFoldTarget<'a> {
    pub sink: FoldSink<'a>,
    pub recs_refused: usize,
    pub recs_dense_start: usize,
    pub dense_cap: open::Cap,
    pub early_bail: bool,
}

impl<'a> OpenFoldTarget<'a> {
    pub fn new(sink: FoldSink<'a>, max_len: usize, early_bail: bool) -> Self {
        Self {
            sink,
            recs_refused: (open::OPEN_BAND.0 * max_len).div_ceil(open::OPEN_BAND.1),
            recs_dense_start: (open::OPEN_OUTRIGHT.0 * max_len).div_ceil(open::OPEN_OUTRIGHT.1),
            dense_cap: open::Cap::dense(max_len),
            early_bail,
        }
    }
}

impl ChunkTarget for OpenFoldTarget<'_> {
    #[inline(always)]
    fn run(&mut self, c: u8, width: u32) {
        self.sink.run(c, width);
    }

    #[inline(always)]
    fn batch(&mut self, runs: &[u32], injective: bool) {
        self.sink.batch(runs, injective);
    }

    #[inline(always)]
    fn after_chunk(&mut self, n: u64, recs: usize, chunks_seen: usize) -> Result<(), SinkStop> {
        // Sound streaming admission bounds (identical to mtf-fold-streaming-admission):
        // Since n <= max_len, recs and m and ns are monotone increasing.
        if recs >= self.recs_refused {
            return Err(SinkStop::NotOpen);
        }
        if recs >= self.recs_dense_start
            && (self.sink.retained_m() > self.dense_cap.m
                || self.sink.thick_ns() > self.dense_cap.strips)
        {
            return Err(SinkStop::NotOpen);
        }
        // Optional V2 early bailout: after 4 chunks (~4k symbols), if local record density
        // is overwhelmingly above Open's 0.21 band (e.g. >0.35 on random/records/dense text)
        // or retained rows already exceed 45% of emitted rows at >=12k rows, bail early to Segmented
        // (100% safe: Segmented is exact for all blocks).
        if self.early_bail && chunks_seen == 4 && n >= 2048 {
            let m = self.sink.retained_m() as u64;
            if (recs as u64) * 100 >= n * 35 || (n >= 8192 && m * 100 > n * 45) {
                return Err(SinkStop::NotOpen);
            }
        }
        Ok(())
    }
}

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

#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn second_cold(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    // SAFETY: caller guarantees `tail` is 64-aligned with 224 bytes and `t < 224`.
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

/// Streaming L1d-chunked MTF + RLE2 state persisted across `Huff::decode_run` flushes.
pub struct ChunkMtf<T: ChunkTarget> {
    mtf: MtfState,
    pub target: T,
    max_len: u64,
    injective: bool,
    has_open: bool,
    open_byte: u8,
    carry_bits: u64,
    carry_len: u32,
    pub n: u64,
    pub recs: usize,
    pub chunks_seen: usize,
    use_avx2: bool,
}

impl<T: ChunkTarget> ChunkMtf<T> {
    pub fn new(seq_to_unseq: &[u8; 256], n_in_use: usize, max_len: usize, target: T, use_avx2: bool) -> Self {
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
        Self {
            mtf: MtfState { front, tail },
            target,
            max_len: max_len as u64,
            injective,
            has_open: false,
            open_byte: seq_to_unseq[0],
            carry_bits: 0,
            carry_len: 0,
            n: 0,
            recs: 0,
            chunks_seen: 0,
            use_avx2: avx2_ok,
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
        self.target.run(c, len as u32);
        Ok(())
    }

    fn consume_scalar(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        let mut pi = 0usize;
        let mut batch = [0u32; BATCH];
        let mut blen = 0usize;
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
            // Close pending open run
            let r = self.carry_len;
            let run_len = if self.has_open {
                (1u64 << r) | self.carry_bits
            } else {
                ((1u64 << r) | self.carry_bits) - 1
            };
            self.carry_bits = 0;
            self.carry_len = 0;
            if run_len > 0 {
                self.n += run_len;
                if self.n > self.max_len {
                    return Err(SinkStop::Overflow);
                }
                self.recs += run_len.div_ceil(CAP as u64) as usize;
                batch[blen] = ((self.open_byte as u32) << 24) | (run_len as u32);
                blen += 1;
                if blen == BATCH {
                    self.target.batch(&batch[..blen], self.injective);
                    blen = 0;
                }
            }
            // MTF step on `s - 1`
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
        if blen > 0 {
            self.target.batch(&batch[..blen], self.injective);
        }
        self.chunks_seen += 1;
        self.target.after_chunk(self.n, self.recs, self.chunks_seen)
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
            // SAFETY: ci*32 + 32 <= len.
            let v = unsafe { _mm256_loadu_si256(sp.add(ci * 32) as *const __m256i) };
            let is_run = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(v, v1), v)) as u32;
            let is_runa = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, v0)) as u32;
            // SAFETY: ci < 2 * BITMAP_WORDS since len <= MAX_CHUNK_LEN.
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
        // Zero up through 2 sentinel u64 words past `last_word`.
        let last_word = (len - 1) / 64;
        let zero_u32_end = ((last_word + 3) * 2).min(BITMAP_WORDS * 2);
        for i in ci..zero_u32_end {
            unsafe {
                *lit32.add(i) = 0;
                *one32.add(i) = 0;
            }
        }
        // Restore symbol-256 patches (staged as 0 in `chunk`, both `lit` and `one` are 1).
        for &p in patches {
            let idx = p as usize;
            if idx < len {
                lit[idx >> 6] |= 1u64 << (idx & 63);
                one[idx >> 6] |= 1u64 << (idx & 63);
            }
        }
        last_word
    }

    /// Pure 128-bit XMM Pass 2 over one chunk's interior literals (starting at `(wi, tz)` with `w`
    /// already cleared of `tz`). Writes packed `(c << 24) | total` runs into `batch` up to `BATCH`
    /// or chunk end. Returns `(blen, done, next_wi, next_w, next_tz, last_c, tail_r, tail_bits, added_n, extra_recs)`.
    ///
    /// # Safety
    /// AVX2, BMI1, BMI2, LZCNT, POPCNT available; `lit` and `one` built by `build_bitmaps_u8_avx2`
    /// with at least 2 zero sentinel u64 words past `last_word`.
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
        // SAFETY: MtfState is repr(C, align(64)) with `front` at offset 0.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();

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
            // SAFETY: bit `wi*64 + tz` is set in `lit`, so `< len`.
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
                let v = unsafe { second_cold(tail, (s - 1).min(255) - 32, f1) };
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
                        // Last literal of this chunk: leave open across chunk boundary.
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

    #[cfg(target_arch = "x86_64")]
    fn consume_avx2(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        let len = chunk.len();
        let mut lit = [0u64; BITMAP_WORDS];
        let mut one = [0u64; BITMAP_WORDS];
        // SAFETY: `self.use_avx2` verified AVX2+BMI1+BMI2+LZCNT+POPCNT.
        let last_word = unsafe { Self::build_bitmaps_u8_avx2(chunk, patches, &mut lit, &mut one) };

        // Locate first literal in this chunk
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
            // Entire chunk is RUNA/RUNB
            let head_r = len as u32;
            if self.carry_len + head_r > 21 {
                return Err(SinkStop::Overflow);
            }
            let head_bits = one[0] & ((1u64 << head_r) - 1);
            self.carry_bits |= head_bits << self.carry_len;
            self.carry_len += head_r;
            self.chunks_seen += 1;
            return self.target.after_chunk(self.n, self.recs, self.chunks_seen);
        };

        // Close previous pending run with leading `0..q0` RUNA/RUNB symbols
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

        // Process all literals in this chunk in L1d `[u32; 512]` batches
        let mut batch = [0u32; BATCH];
        loop {
            let (blen, done, nwi, nw, ntz, last_c, tail_r, tail_bits, added_n, extra_recs) =
                unsafe {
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
                self.target.batch(&batch[..blen], self.injective);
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
        self.target.after_chunk(self.n, self.recs, self.chunks_seen)
    }
}

impl<T: ChunkTarget> ChunkSink for ChunkMtf<T> {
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

/// Zero-`syms`, zero-`runs` L1d-chunked Column MTF (`Huff -> ChunkMtfColumn -> ll + counts`).
/// Keeps `second()` inlined with `idx` in a YMM register for the entire chunk and writes directly
/// into `ll` (2x32B AVX2 stores for short runs, single byte store for literals), avoiding the
/// `second_cold` call cliff on high-entropy `random`/`records`/`text` Segmented blocks.
pub struct ChunkMtfColumn<'a> {
    mtf: MtfState,
    ll: &'a mut Vec<u8>,
    counts: &'a mut [u32; 256],
    max_len: usize,
    run: u32,
    weight: u32,
    pub n: usize,
    pub chunks_seen: usize,
    use_avx2: bool,
}

const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;

impl<'a> ChunkMtfColumn<'a> {
    pub fn new(
        seq_to_unseq: &[u8; 256],
        max_len: usize,
        ll: &'a mut Vec<u8>,
        counts: &'a mut [u32; 256],
        use_avx2: bool,
    ) -> Self {
        let mut front = [0u8; 32];
        front.copy_from_slice(&seq_to_unseq[..32]);
        let mut tail = [0u8; 224];
        tail.copy_from_slice(&seq_to_unseq[32..]);
        ll.clear();
        if ll.capacity() < max_len + 64 {
            ll.reserve(max_len + 64 - ll.len());
        }
        counts.fill(0);
        #[cfg(target_arch = "x86_64")]
        let avx2_ok = use_avx2 && std::is_x86_feature_detected!("avx2");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2_ok = {
            let _ = use_avx2;
            false
        };
        Self {
            mtf: MtfState { front, tail },
            ll,
            counts,
            max_len,
            run: 0,
            weight: 1,
            n: 0,
            chunks_seen: 0,
            use_avx2: avx2_ok,
        }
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
    #[target_feature(enable = "avx2")]
    unsafe fn consume_avx2(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        use std::arch::x86_64::*;
        let max = self.max_len;
        let out = self.ll.as_mut_ptr();
        let mut n = self.n;
        let mut run = self.run;
        let mut weight = self.weight;

        let mut f0 = unsafe { _mm_load_si128(self.mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(self.mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail = self.mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );

        let mut res = Ok(());
        macro_rules! step_sym {
            ($s:expr) => {{
                let s: usize = $s;
                if s <= 1 {
                    if weight >= MAX_RUN_WEIGHT {
                        res = Err(SinkStop::Overflow);
                        break;
                    }
                    run += (s as u32 + 1) * weight;
                    weight <<= 1;
                    continue;
                }
                if run != 0 {
                    if n + run as usize > max {
                        res = Err(SinkStop::Overflow);
                        break;
                    }
                    let c = _mm_cvtsi128_si32(f0) as u8;
                    self.counts[c as usize] += run;
                    if run <= 64 {
                        let v = _mm256_broadcastb_epi8(f0);
                        unsafe {
                            _mm256_storeu_si256(out.add(n) as *mut __m256i, v);
                            _mm256_storeu_si256(out.add(n + 32) as *mut __m256i, v);
                        }
                    } else {
                        unsafe { std::ptr::write_bytes(out.add(n), c, run as usize) };
                    }
                    n += run as usize;
                    run = 0;
                    weight = 1;
                }
                if n >= max {
                    res = Err(SinkStop::Overflow);
                    break;
                }
                let nn = (s - 1).min(255);
                if nn < 32 {
                    let t = unsafe { steps.add(nn) };
                    let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                    let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                    let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                    let dd = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                    let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, dd));
                    f0 = g0;
                } else {
                    let v = unsafe { Self::second_inline(tail, nn - 32, f1, idx) };
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                self.counts[c as usize] += 1;
                unsafe { *out.add(n) = c };
                n += 1;
            }};
        }

        if patches.is_empty() {
            for &raw in chunk {
                step_sym!(raw as usize);
            }
        } else {
            let mut pi = 0usize;
            for (i, &raw) in chunk.iter().enumerate() {
                let s = if pi < patches.len() && patches[pi] as usize == i {
                    pi += 1;
                    256usize
                } else {
                    raw as usize
                };
                step_sym!(s);
            }
        }

        unsafe {
            _mm_store_si128(self.mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(self.mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
            self.ll.set_len(n);
        }
        self.n = n;
        self.run = run;
        self.weight = weight;
        self.chunks_seen += 1;
        res
    }

    fn consume_scalar(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        let mut pi = 0usize;
        for (i, &raw) in chunk.iter().enumerate() {
            let s = if pi < patches.len() && patches[pi] as usize == i {
                pi += 1;
                256usize
            } else {
                raw as usize
            };
            if s <= 1 {
                if self.weight >= MAX_RUN_WEIGHT {
                    return Err(SinkStop::Overflow);
                }
                self.run += (s as u32 + 1) * self.weight;
                self.weight <<= 1;
                continue;
            }
            if self.run != 0 {
                if self.n + self.run as usize > self.max_len {
                    return Err(SinkStop::Overflow);
                }
                let c = self.mtf.front[0];
                self.counts[c as usize] += self.run;
                self.ll.resize(self.n + self.run as usize, c);
                self.n += self.run as usize;
                self.run = 0;
                self.weight = 1;
            }
            if self.n >= self.max_len {
                return Err(SinkStop::Overflow);
            }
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
            self.counts[c as usize] += 1;
            self.ll.push(c);
            self.n += 1;
        }
        self.chunks_seen += 1;
        Ok(())
    }
}

impl ChunkSink for ChunkMtfColumn<'_> {
    #[inline(never)]
    fn consume(&mut self, chunk: &[u8], patches: &[u16]) -> Result<(), SinkStop> {
        if chunk.is_empty() {
            return Ok(());
        }
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 {
            // SAFETY: `self.use_avx2` verified AVX2.
            return unsafe { self.consume_avx2(chunk, patches) };
        }
        self.consume_scalar(chunk, patches)
    }

    #[inline(never)]
    fn finish_eob(&mut self, _eob: u16) -> Result<(), SinkStop> {
        if self.run != 0 {
            if self.n + self.run as usize > self.max_len {
                return Err(SinkStop::Overflow);
            }
            let c = self.mtf.front[0];
            self.counts[c as usize] += self.run;
            self.ll.resize(self.n + self.run as usize, c);
            self.n += self.run as usize;
            self.run = 0;
            self.weight = 1;
        }
        Ok(())
    }
}
