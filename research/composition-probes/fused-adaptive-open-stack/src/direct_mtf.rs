#![deny(unsafe_op_in_unsafe_fn)]
//! Direct AVX2-MTF -> `Slot4` `OutQ16` fused chunk consumer (`direct-avx2-mtf-slot4-outq`).
//!
//! Eliminates `V2MaximalSink`'s intermediate `maximal: Vec<u32>` materialization, `u32` pack/unpack,
//! and per-thin-run `counts[c]` RMW on streamed Open blocks by emitting `Slot4` 32-byte AVX2 iotas
//! straight from the 2-cycle `STEPS[32]` MTF loop into `out` (`OutQ16`), with a 1-chunk prefix probe
//! that bails cleanly to `KeepMaxRuns` on dense `text` blocks without replay.

use crate::open_core::{OpenConfig, StreamParts, StreamPass, StreamPassOf};
use crate::stream_open::{StreamFinished, StreamMode};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, V2MaximalSink};
use mibz2::ErrorKind;

const CAP: u32 = 127;
const MAX_RUN_SYMS: usize = 21;
const BM_WORDS: usize = 68;
const OVF_BIT: u32 = 1 << 31;
const OFFSET_MASK: u32 = 2048 - 1;
const EPOCH: u32 = 1 << 16;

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

#[inline]
pub fn has_avx2_bmi2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[repr(C, align(64))]
struct DirectMtfState {
    front: [u8; 32],
    tail: [u8; 224],
    open_byte: u8,
    has_open: bool,
    carry_syms: usize,
    carry_bits: u64,
    big_rows: u64,
}

impl Default for DirectMtfState {
    fn default() -> Self {
        Self {
            front: [0; 32],
            tail: [0; 224],
            open_byte: 0,
            has_open: false,
            carry_syms: 0,
            carry_bits: 0,
            big_rows: 0,
        }
    }
}

impl DirectMtfState {
    #[inline(always)]
    fn reset(&mut self, seq_to_unseq: &[u8; 256]) {
        self.front.copy_from_slice(&seq_to_unseq[..32]);
        self.tail.copy_from_slice(&seq_to_unseq[32..256]);
        self.open_byte = seq_to_unseq[0];
        self.has_open = false;
        self.carry_syms = 0;
        self.carry_bits = 0;
        self.big_rows = 0;
    }

    #[inline(always)]
    fn mtf_step_scalar(&mut self, nn: usize) -> u8 {
        if nn < 32 {
            let v = self.front[nn];
            self.front.copy_within(0..nn, 1);
            self.front[0] = v;
            v
        } else {
            let t = nn - 32;
            let v = self.tail[t];
            let carry = self.front[31];
            self.tail.copy_within(0..t, 1);
            self.tail[0] = carry;
            self.front.copy_within(0..31, 1);
            self.front[0] = v;
            v
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn mtf_second_avx2(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: Caller guarantees AVX2, `tail` is 64-byte aligned with 224 initialized bytes, `t < 224`.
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

/// 2-load 32-byte AVX2 `u8` bitmap prescan directly on the 64B-aligned L1d chunk (`len <= 4096`).
///
/// # Safety
/// Caller guarantees AVX2 and `len <= CHUNK_LEN - 64`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn prescan_u8_avx2(
    chunk: &[u8; CHUNK_LEN],
    len: usize,
    patches: &[u16],
    lit: &mut [u64; BM_WORDS],
    one: &mut [u64; BM_WORDS],
) -> usize {
    use std::arch::x86_64::*;
    let p = chunk.as_ptr();
    let (v0, v1) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi8(1)) };
    let n64 = len >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        // SAFETY: `wi * 64 + 64 <= len <= CHUNK_LEN - 64`.
        unsafe {
            let x0 = _mm256_loadu_si256(p.add(wi * 64) as *const __m256i);
            let x1 = _mm256_loadu_si256(p.add(wi * 64 + 32) as *const __m256i);
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            let b0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v1)) as u32;
            let b1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v1)) as u32;
            let runa64 = (a0 as u64) | ((a1 as u64) << 32);
            let runb64 = (b0 as u64) | ((b1 as u64) << 32);
            lit[wi] = !(runa64 | runb64);
            one[wi] = !runa64;
        }
        wi += 1;
    }
    let rem = len & 63;
    if rem > 0 {
        let base = wi * 64;
        let (mut l64, mut o64) = (0u64, 0u64);
        for t in 0..rem {
            // SAFETY: `base + t < len < CHUNK_LEN`.
            let s = unsafe { *p.add(base + t) };
            o64 |= ((s != 0) as u64) << t;
            l64 |= ((s > 1) as u64) << t;
        }
        lit[wi] = l64;
        one[wi] = o64;
        wi += 1;
    }
    // Patch any symbol `256` stored as `0` in `chunk` (matches `fused_mtf.rs`).
    for &idx_u16 in patches {
        let idx = idx_u16 as usize;
        let w = idx >> 6;
        let b = 1u64 << (idx & 63);
        lit[w] |= b;
        one[w] |= b;
    }
    lit[wi] = 0;
    one[wi] = 0;
    lit[wi + 1] = 0;
    one[wi + 1] = 0;
    // Set sentinel bit at `len` in `one` AFTER clearing trailing words (handles `len % 64 == 0`).
    let tail_w = len >> 6;
    let tail_b = len & 63;
    one[tail_w] |= 1u64 << tail_b;
    wi
}

#[inline(always)]
fn extract_bits_u64(one: &[u64; BM_WORDS], start: usize, count: usize) -> u64 {
    if count == 0 {
        return 0;
    }
    let word = start >> 6;
    let bit = start & 63;
    let mask = if count >= 64 {
        u64::MAX
    } else {
        (1u64 << count) - 1
    };
    let mut v = one[word] >> bit;
    if bit + count > 64 {
        v |= one[word + 1] << (64 - bit);
    }
    v & mask
}

/// Persistent scratch for `DirectMtfOpenSink` (reused across blocks).
pub struct DirectMtfScratch {
    mtf: DirectMtfState,
    use_avx2: bool,
    pub total_rows: usize,
    pub cap_127_recs: usize,
    pub total_syms: usize,
}

impl Default for DirectMtfScratch {
    fn default() -> Self {
        Self {
            mtf: DirectMtfState::default(),
            use_avx2: has_avx2_bmi2(),
            total_rows: 0,
            cap_127_recs: 0,
            total_syms: 0,
        }
    }
}

pub struct DirectMtfOpenSink<'a> {
    pub v2: &'a mut V2MaximalSink,
    pub dm: &'a mut DirectMtfScratch,
    parts: Option<StreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    pub mode: StreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    prefix_rows: usize,
    force_scalar: bool,
}

impl<'a> DirectMtfOpenSink<'a> {
    pub fn new(
        v2: &'a mut V2MaximalSink,
        dm: &'a mut DirectMtfScratch,
        parts: StreamParts<'a>,
        orig_ptr: u32,
        cfg: OpenConfig,
        force_scalar: bool,
    ) -> Self {
        Self {
            v2,
            dm,
            parts: Some(parts),
            pass: None,
            cfg,
            orig_ptr,
            max_len: 0,
            injective: true,
            mode: StreamMode::ProbePrefix,
            bailed_early: false,
            started_column: false,
            prefix_rows: 0,
            force_scalar,
        }
    }

    pub fn finish(mut self) -> (StreamFinished, usize, usize) {
        if let Some(pass) = self.pass.take() {
            let done = pass.finish();
            (
                StreamFinished::OpenPassDone(done),
                self.dm.total_rows,
                self.dm.cap_127_recs,
            )
        } else if self.mode == StreamMode::ColumnDirect {
            (
                StreamFinished::ColumnReady,
                self.v2.total_rows,
                self.v2.cap_127_recs,
            )
        } else {
            (
                StreamFinished::MaxRunsReady,
                self.dm.total_rows,
                self.dm.cap_127_recs,
            )
        }
    }

    #[inline(always)]
    fn emit_to_maximal(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.dm.mtf.big_rows += total;
            if self.dm.mtf.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            self.dm.cap_127_recs += (total as usize - 1) / CAP as usize;
        }
        self.dm.cap_127_recs += 1;
        self.dm.total_rows += total as usize;
        self.v2.maximal.push(((c as u32) << 24) | (total as u32));
        Ok(())
    }

    #[inline(never)]
    fn promote_prefix_to_direct(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut cfg = self.cfg;
        cfg.slot8 = true;
        let mut pass =
            StreamPass::from_parts(parts, self.orig_ptr, self.max_len as u32, cap_strips, cfg);
        for sub in self.v2.maximal.chunks(256) {
            pass.push_batch(sub, self.injective, None);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
        self.mode = StreamMode::DirectOpenPass1;
    }

    /// Emit a single run `(c, total)` into the active `StreamPass` (used at chunk seams and in scalar mode).
    #[inline(always)]
    fn emit_one_to_pass(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.dm.mtf.big_rows += total;
            if self.dm.mtf.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            self.dm.cap_127_recs += (total as usize - 1) / CAP as usize;
        }
        self.dm.cap_127_recs += 1;
        self.dm.total_rows += total as usize;
        let packed = ((c as u32) << 24) | (total as u32);
        if let Some(pass) = self.pass.as_mut() {
            pass.push_batch(&[packed], self.injective, None);
        }
        Ok(())
    }

    /// Scalar chunk MTF -> `v2.maximal` (used in `ProbePrefix` / `KeepMaxRuns` and scalar fallback).
    fn flush_chunk_maximal_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.dm.total_syms += len;
        if self.dm.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        for (i, &raw) in chunk.iter().enumerate().take(len) {
            let mut s = raw as u16;
            if pi < patches.len() && patches[pi] as usize == i {
                s = 256;
                pi += 1;
            }
            if s <= 1 {
                if self.dm.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.dm.mtf.carry_bits |= (s as u64) << self.dm.mtf.carry_syms;
                self.dm.mtf.carry_syms += 1;
            } else {
                let run_add = self.dm.mtf.carry_bits + (1u64 << self.dm.mtf.carry_syms) - 1;
                let prev_total = if self.dm.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                self.dm.mtf.carry_syms = 0;
                self.dm.mtf.carry_bits = 0;
                if prev_total > 0 {
                    self.emit_to_maximal(self.dm.mtf.open_byte, prev_total)?;
                }
                let nn = (s - 1) as usize;
                let byte = self.dm.mtf.mtf_step_scalar(nn);
                self.dm.mtf.open_byte = byte;
                self.dm.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.dm.mtf.carry_bits + (1u64 << self.dm.mtf.carry_syms) - 1;
            let total = if self.dm.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            self.dm.mtf.carry_syms = 0;
            self.dm.mtf.carry_bits = 0;
            if total > 0 {
                self.emit_to_maximal(self.dm.mtf.open_byte, total)?;
            }
            if self.dm.total_rows > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
        }
        Ok(())
    }

    /// Scalar direct MTF -> `StreamPass` (used for differential exactness testing and non-AVX2 hosts).
    fn flush_chunk_direct_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.dm.total_syms += len;
        if self.dm.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        for (i, &raw) in chunk.iter().enumerate().take(len) {
            let mut s = raw as u16;
            if pi < patches.len() && patches[pi] as usize == i {
                s = 256;
                pi += 1;
            }
            if s <= 1 {
                if self.dm.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.dm.mtf.carry_bits |= (s as u64) << self.dm.mtf.carry_syms;
                self.dm.mtf.carry_syms += 1;
            } else {
                let run_add = self.dm.mtf.carry_bits + (1u64 << self.dm.mtf.carry_syms) - 1;
                let prev_total = if self.dm.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                self.dm.mtf.carry_syms = 0;
                self.dm.mtf.carry_bits = 0;
                if prev_total > 0 {
                    self.emit_one_to_pass(self.dm.mtf.open_byte, prev_total)?;
                }
                let nn = (s - 1) as usize;
                let byte = self.dm.mtf.mtf_step_scalar(nn);
                self.dm.mtf.open_byte = byte;
                self.dm.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.dm.mtf.carry_bits + (1u64 << self.dm.mtf.carry_syms) - 1;
            let total = if self.dm.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            self.dm.mtf.carry_syms = 0;
            self.dm.mtf.carry_bits = 0;
            if total > 0 {
                self.emit_one_to_pass(self.dm.mtf.open_byte, total)?;
            }
            if self.dm.total_rows > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
        }
        Ok(())
    }

    /// AVX2 `STEPS[32]` MTF -> `v2.maximal` (for `ProbePrefix` and `KeepMaxRuns`).
    ///
    /// # Safety
    /// Caller guarantees AVX2 + BMI1 + BMI2 + LZCNT + POPCNT.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_maximal_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        self.dm.total_syms += len;
        if self.dm.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        let n_words = unsafe { prescan_u8_avx2(chunk, len, patches, &mut lit, &mut one) };

        let mut wi = 0usize;
        let mut w = if n_words > 0 { lit[0] } else { 0 };
        let first_lit: Option<usize> = loop {
            if w != 0 {
                let tz = w.trailing_zeros() as usize;
                w &= w - 1;
                break Some(wi * 64 + tz);
            }
            if wi + 1 >= n_words {
                break None;
            }
            wi += 1;
            w = lit[wi];
        };

        let q_lead = first_lit.unwrap_or(len);
        let total_lead_syms = self.dm.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.dm.mtf.carry_bits
            | (extract_bits_u64(&one, 0, q_lead) << self.dm.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.dm.mtf.carry_syms = total_lead_syms;
            self.dm.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = self.dm.mtf.carry_bits + (1u64 << self.dm.mtf.carry_syms) - 1;
                let total = if self.dm.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                self.dm.mtf.carry_syms = 0;
                self.dm.mtf.carry_bits = 0;
                self.emit_to_maximal(self.dm.mtf.open_byte, total)?;
                if self.dm.total_rows > self.max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.dm.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            self.emit_to_maximal(self.dm.mtf.open_byte, prev_total)?;
        }
        self.dm.mtf.carry_syms = 0;
        self.dm.mtf.carry_bits = 0;

        if self.v2.maximal.capacity() - self.v2.maximal.len() < len + 2 {
            self.v2.maximal.reserve(len + 2);
        }

        let max_vec = &mut self.v2.maximal;
        let mtf = &mut self.dm.mtf;
        let max_len = self.max_len as u64;
        let mut big_rows = mtf.big_rows;
        let mut extra_cap127 = 0usize;
        let mut chunk_rows = 0usize;

        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        let mut spw = unsafe { sp.add(wi * 64) };

        let out0 = max_vec.as_mut_ptr();
        let start_len = max_vec.len();
        let mut out_ptr = unsafe { out0.add(start_len) };

        macro_rules! emit_max {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total > CAP as u64 {
                    if $span > MAX_RUN_SYMS + 1 {
                        unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    big_rows += total;
                    if big_rows > max_len {
                        unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    extra_cap127 += (total as usize - 1) / CAP as usize;
                }
                // SAFETY: `max_vec` reserved at least `len + 2` slots above `start_len`.
                unsafe {
                    *out_ptr = ((c as u32) << 24) | (total as u32);
                    out_ptr = out_ptr.add(1);
                }
                chunk_rows += total as usize;
            }};
        }

        let last_byte: u8;
        let last_pos: usize;
        loop {
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_max!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    let lw = unsafe { *litp.add(wi) };
                    if lw != 0 {
                        let t = lw.trailing_zeros() as usize;
                        w = lw & (lw - 1);
                        break Some(t);
                    }
                };
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        let span = q2 - q;
                        if span > MAX_RUN_SYMS + 1 {
                            unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_max!(c, total, span);
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            }
        }

        let new_len = unsafe { out_ptr.offset_from(out0) as usize };
        unsafe { max_vec.set_len(new_len) };
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        mtf.big_rows = big_rows;
        self.dm.total_rows += chunk_rows;
        self.dm.cap_127_recs += (new_len - start_len) + extra_cap127;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        mtf.open_byte = last_byte;
        mtf.has_open = true;
        if is_final {
            let total = 1 + tail_bits + (1u64 << tail_syms) - 1;
            mtf.carry_syms = 0;
            mtf.carry_bits = 0;
            self.emit_to_maximal(last_byte, total)?;
            if self.dm.total_rows > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
        } else {
            mtf.carry_syms = tail_syms;
            mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Cold slow-path emission for `flush_chunk_direct_avx2` (chunk spill, epoch rollover,
    /// `orig_ptr` crossing, or thick run). Outlined to keep the AVX2 MTF + Slot4 hot loop compact.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn emit_direct_slow<const C: usize, const STRIDE: usize>(
        pass: &mut StreamPassOf<'_, C, STRIDE>,
        c: u8,
        total: u64,
        span: usize,
        pos: &mut u32,
        m: &mut u32,
        p: u32,
        limit: u32,
        max_len_u64: u64,
        big_rows: &mut u64,
        extra_cap127: &mut usize,
        runs_emitted: usize,
    ) -> Result<u32, ErrorKind> {
        if total <= limit as u64 {
            let w32 = total as u32;
            *m = pass.direct_slow_thin(c, *pos, *m, w32);
            *pos += w32;
        } else {
            if total > CAP as u64 {
                if span > MAX_RUN_SYMS + 1 {
                    pass.direct_commit(*pos, *m, runs_emitted);
                    return Err(ErrorKind::RunTooLong);
                }
                *big_rows += total;
                if *big_rows > max_len_u64 {
                    pass.direct_commit(*pos, *m, runs_emitted);
                    return Err(ErrorKind::BlockTooLong);
                }
                *extra_cap127 += (total as usize - 1) / CAP as usize;
            }
            let w32 = total as u32;
            *m = pass.direct_thick(c, *pos, *m, w32);
            *pos += w32;
        }
        let m_rem = EPOCH - (*m & (EPOCH - 1));
        let fast_rem = if *pos <= p {
            m_rem.min((p - *pos).saturating_add(1))
        } else {
            m_rem
        };
        Ok(fast_rem)
    }

    /// Direct AVX2 `STEPS[32]` MTF -> `Slot4` `OutQ16` fused loop (zero `maximal: Vec<u32>`).
    ///
    /// # Safety
    /// Caller guarantees AVX2 + BMI1 + BMI2 + LZCNT + POPCNT, `self.injective == true`,
    /// and `pass` has `C_BYTES = 2 * C` with `2 * C + (if WIDE_Q { 64 } else { 32 }) <= 2048`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_chunk_direct_avx2<const C: usize, const STRIDE: usize, const WIDE_Q: bool>(
        pass: &mut StreamPassOf<'_, C, STRIDE>,
        dm: &mut DirectMtfScratch,
        max_len: usize,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        const { assert!(STRIDE == 1024) };
        let c_bytes: u32 = (2 * C) as u32;

        dm.total_syms += len;
        if dm.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        let n_words = unsafe { prescan_u8_avx2(chunk, len, patches, &mut lit, &mut one) };

        let mut wi = 0usize;
        let mut w = if n_words > 0 { lit[0] } else { 0 };
        let first_lit: Option<usize> = loop {
            if w != 0 {
                let tz = w.trailing_zeros() as usize;
                w &= w - 1;
                break Some(wi * 64 + tz);
            }
            if wi + 1 >= n_words {
                break None;
            }
            wi += 1;
            w = lit[wi];
        };

        let q_lead = first_lit.unwrap_or(len);
        let total_lead_syms = dm.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            dm.mtf.carry_bits | (extract_bits_u64(&one, 0, q_lead) << dm.mtf.carry_syms);

        let (mut pos, mut m, p, limit) = pass.direct_meta();
        let max_len_u64 = max_len as u64;
        let mut big_rows = dm.mtf.big_rows;
        let mut extra_cap127 = 0usize;
        let mut runs_emitted = 0usize;

        // Helper for rare seam / final run emission (not in hot inner loop).
        macro_rules! emit_seam {
            ($c:expr, $total:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total > 0 {
                    if total > CAP as u64 {
                        big_rows += total;
                        if big_rows > max_len_u64 {
                            dm.mtf.big_rows = big_rows;
                            return Err(ErrorKind::BlockTooLong);
                        }
                        extra_cap127 += (total as usize - 1) / CAP as usize;
                    }
                    let w32 = total as u32;
                    if w32 <= limit {
                        m = pass.direct_slow_thin(c, pos, m, w32);
                    } else {
                        m = pass.direct_thick(c, pos, m, w32);
                    }
                    pos += w32;
                    runs_emitted += 1;
                }
            }};
        }

        let Some(first_pos) = first_lit else {
            dm.mtf.carry_syms = total_lead_syms;
            dm.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = dm.mtf.carry_bits + (1u64 << dm.mtf.carry_syms) - 1;
                let total = if dm.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                dm.mtf.carry_syms = 0;
                dm.mtf.carry_bits = 0;
                emit_seam!(dm.mtf.open_byte, total);
                pass.direct_commit(pos, m, runs_emitted);
                dm.mtf.big_rows = big_rows;
                dm.total_rows = pos as usize;
                dm.cap_127_recs += runs_emitted + extra_cap127;
                if dm.total_rows > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if dm.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            emit_seam!(dm.mtf.open_byte, prev_total);
        }
        dm.mtf.carry_syms = 0;
        dm.mtf.carry_bits = 0;

        // Combined single countdown guarding BOTH epoch rollover (`(m & 0xffff) + w32 < 65536`)
        // and `orig_ptr` crossing (`pos + w32 <= p` when `pos <= p`).
        let mut fast_rem: u32 = {
            let m_rem = EPOCH - (m & (EPOCH - 1));
            if pos <= p {
                m_rem.min((p - pos).saturating_add(1))
            } else {
                m_rem
            }
        };

        // Hoist `slots` and `out` raw pointers into registers for the entire 4 KiB chunk.
        let (mut slots_ptr, mut out_ptr, out_len_dbg) = {
            let (sr, or) = pass.direct_slot_parts_mut();
            (sr.as_mut_ptr(), or.as_mut_ptr(), or.len())
        };

        let iota0 = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        let iota1 = _mm256_setr_epi16(
            16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        );

        let mtf = &mut dm.mtf;
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        let mut spw = unsafe { sp.add(wi * 64) };

        // Direct AVX2 Slot4 emission right inside the MTF loop (zero `maximal` buffer).
        macro_rules! emit_direct {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                runs_emitted += 1;
                if total <= limit as u64 {
                    let w32 = total as u32;
                    let w2 = w32 << 1;
                    // SAFETY: `c: u8` is strictly in `0..256`, within `slots: [u32; 256]`.
                    let s = unsafe { *slots_ptr.add(c as usize) };
                    let rem = s & (OVF_BIT | OFFSET_MASK);
                    if rem + w2 <= c_bytes && w32 < fast_rem {
                        // SAFETY:
                        // 1. `rem + w2 <= c_bytes < OVF_BIT` implies `OVF_BIT == 0`, so chunk index
                        //    `s >> 11 < in_out`, hence `(s & !OFFSET_MASK) + 2048 <= out.len()`.
                        // 2. For `WIDE_Q == false`, `c_bytes == 2016` -> `rem + 32 <= 2048`.
                        //    For `WIDE_Q == true`, `c_bytes == 1984` -> `rem + 64 <= 2048`.
                        // 3. `w32 < fast_rem` guarantees neither epoch rollover nor `orig_ptr` crossing.
                        unsafe {
                            let vbase = _mm256_set1_epi16(m as i16);
                            let v0 = _mm256_add_epi16(vbase, iota0);
                            debug_assert!((s as usize) + 32 <= out_len_dbg);
                            _mm256_storeu_si256(out_ptr.add(s as usize) as *mut __m256i, v0);
                            if WIDE_Q && w32 > 16 {
                                let v1 = _mm256_add_epi16(vbase, iota1);
                                debug_assert!((s as usize) + 64 <= out_len_dbg);
                                _mm256_storeu_si256(
                                    out_ptr.add(s as usize + 32) as *mut __m256i,
                                    v1,
                                );
                            }
                            *slots_ptr.add(c as usize) = s + w2;
                        }
                        m += w32;
                        pos += w32;
                        fast_rem -= w32;
                    } else {
                        fast_rem = Self::emit_direct_slow(
                            pass,
                            c,
                            total,
                            $span,
                            &mut pos,
                            &mut m,
                            p,
                            limit,
                            max_len_u64,
                            &mut big_rows,
                            &mut extra_cap127,
                            runs_emitted,
                        )?;
                        let (sr, or) = pass.direct_slot_parts_mut();
                        slots_ptr = sr.as_mut_ptr();
                        out_ptr = or.as_mut_ptr();
                    }
                } else {
                    fast_rem = Self::emit_direct_slow(
                        pass,
                        c,
                        total,
                        $span,
                        &mut pos,
                        &mut m,
                        p,
                        limit,
                        max_len_u64,
                        &mut big_rows,
                        &mut extra_cap127,
                        runs_emitted,
                    )?;
                    let (sr, or) = pass.direct_slot_parts_mut();
                    slots_ptr = sr.as_mut_ptr();
                    out_ptr = or.as_mut_ptr();
                }
            }};
        }

        let last_byte: u8;
        let last_pos: usize;
        loop {
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_direct!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    let lw = unsafe { *litp.add(wi) };
                    if lw != 0 {
                        let t = lw.trailing_zeros() as usize;
                        w = lw & (lw - 1);
                        break Some(t);
                    }
                };
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        let span = q2 - q;
                        if span > MAX_RUN_SYMS + 1 {
                            pass.direct_commit(pos, m, runs_emitted);
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_direct!(c, total, span);
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            }
        }

        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            pass.direct_commit(pos, m, runs_emitted);
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        mtf.open_byte = last_byte;
        mtf.has_open = true;
        if is_final {
            let total = 1 + tail_bits + (1u64 << tail_syms) - 1;
            mtf.carry_syms = 0;
            mtf.carry_bits = 0;
            emit_seam!(last_byte, total);
        } else {
            mtf.carry_syms = tail_syms;
            mtf.carry_bits = tail_bits;
        }
        pass.direct_commit(pos, m, runs_emitted);
        dm.mtf.big_rows = big_rows;
        dm.total_rows = pos as usize;
        dm.cap_127_recs += runs_emitted + extra_cap127;
        if is_final && dm.total_rows > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        Ok(())
    }
}

impl ChunkSink for DirectMtfOpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        self.dm.mtf.reset(seq_to_unseq);
        self.dm.total_rows = 0;
        self.dm.cap_127_recs = 0;
        self.dm.total_syms = 0;
        self.max_len = max_len;
        self.prefix_rows = 0;
        self.bailed_early = false;

        let mut seen = [0u64; 4];
        let mut inj = true;
        for &b in &seq_to_unseq[..n_in_use.min(256)] {
            let word = (b >> 6) as usize;
            let bit = 1u64 << (b & 63);
            if (seen[word] & bit) != 0 {
                inj = false;
                break;
            }
            seen[word] |= bit;
        }
        self.injective = inj;

        let est_syms = n_sel.saturating_mul(50);
        if self.v2.route == BlockRoute::Column || max_len > 900_000 {
            self.v2.route = BlockRoute::Column;
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
        } else if est_syms * 100 >= max_len * 32 || !self.injective {
            self.mode = StreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = est_syms * 100 >= max_len * 32;
        } else {
            self.mode = StreamMode::ProbePrefix;
            self.started_column = false;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        match self.mode {
            StreamMode::ColumnDirect => self.v2.flush_chunk(chunk, len, patches, is_final),
            StreamMode::KeepMaxRuns => {
                #[cfg(target_arch = "x86_64")]
                if self.dm.use_avx2 && !self.force_scalar {
                    return unsafe {
                        self.flush_chunk_maximal_avx2(chunk, len, patches, is_final)
                    };
                }
                self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)
            }
            StreamMode::DirectOpenPass1 => {
                #[cfg(target_arch = "x86_64")]
                if self.dm.use_avx2 && !self.force_scalar && self.injective {
                    let max_len = self.max_len;
                    let dm = &mut *self.dm;
                    return match self.pass.as_mut().expect("StreamPass active") {
                        StreamPass::Slot8Fold16(p) => unsafe {
                            Self::flush_chunk_direct_avx2::<1008, 1024, false>(
                                p, dm, max_len, chunk, len, patches, is_final,
                            )
                        },
                        StreamPass::Slot8Wide32(p) => unsafe {
                            Self::flush_chunk_direct_avx2::<992, 1024, true>(
                                p, dm, max_len, chunk, len, patches, is_final,
                            )
                        },
                        _ => unreachable!("DirectOpenPass1 always initializes Slot8"),
                    };
                }
                self.flush_chunk_direct_scalar(chunk, len, patches, is_final)
            }
            StreamMode::ProbePrefix => {
                #[cfg(target_arch = "x86_64")]
                if self.dm.use_avx2 && !self.force_scalar {
                    unsafe {
                        self.flush_chunk_maximal_avx2(chunk, len, patches, is_final)?;
                    }
                } else {
                    self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)?;

                self.prefix_rows = self.dm.total_rows;
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    if self.dm.cap_127_recs * 100 >= self.prefix_rows * 28 {
                        self.mode = StreamMode::KeepMaxRuns;
                        self.bailed_early = true;
                    } else {
                        self.promote_prefix_to_direct();
                    }
                }
                Ok(())
            }
        }
    }
}
