#![deny(unsafe_op_in_unsafe_fn)]
//! Mechanism 1 MTF + Open/Column consumer (`bmi2-rle2-collapsed-huff-avx2-mtf`, Stage 2):
//! - Zero-`vzeroupper` AVX1+BMI2 `k < 32` bijective MTF (`mtf_idx = s - 1` in `1..=255`, zero
//!   `RUNA`/`RUNB` branches, zero bitmap prescan, zero `Patches`).
//! - Wraps `StreamPass::push_batch` as `#[inline(never)]` and uses `MaybeUninit<[u32; 512]>` for
//!   the L1d stack batch (0 `vzeroupper`s, 0 stack batch zeroing, ~190 insns vs Stage 1's 2,076).
//! - Routes `wide_column` (`4 * est_syms > 3 * max_len`, `records`/`random`) to
//!   `flush_to_column_wide_avx2` (inlined 7-row YMM `mtf_tail_ge32_ymm` handling both runs and
//!   literals), eliminating Stage 1's ~1.2B-Ir `mtf_tail_ge32_xmm` call penalty on `records`.
//! - Routes `< 42%` blocks to `ProbePrefix` when `direct_col_nonopen` is true so `open_low_rn`,
//!   `open_mid_rn`, and `wikidata` all direct-stream into `OutQ16`.

use std::mem::MaybeUninit;

use crate::bmi2_rle2_huff::{TokenSink, RUN_BIG};
use mibz2::ErrorKind;
use zero_outq_forward_dense_anchor::open_core::{DeferredStreamParts, OpenConfig, StreamPass};
use zero_outq_forward_dense_anchor::stream_open::{StreamFinished, StreamMode};

const CAP: usize = 127;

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
        a: [Z; 16],
        b: [Z; 16],
        c: [Z; 16],
        d: [Z; 16],
    }; 32];
    let mut nn = 0usize;
    while nn < 32 {
        let mut i = 0usize;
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
pub fn detect_avx2_bmi2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[inline(never)]
fn push_batch_ol(pass: &mut StreamPass<'_>, batch: &[u32], injective: bool) {
    pass.push_batch(batch, injective, None);
}

/// Zero-`vzeroupper` 128-bit XMM tail shift (`avx` (VEX-128) only -> guaranteed 0 `vzeroupper`s).
///
/// # Safety
/// Caller guarantees AVX1, `tail` is 16B-aligned with 224 initialized bytes, and `t < 224`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
#[cold]
#[inline(never)]
unsafe fn mtf_tail_ge32_xmm(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: Caller guarantees `tail` is 16B-aligned with 224 initialized bytes and `t < 224`.
    unsafe {
        let v = *tail.add(t);
        let idx = _mm_setr_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        if t < 16 {
            let r0 = _mm_load_si128(tail as *const __m128i);
            let m = _mm_cmpgt_epi8(_mm_set1_epi8((t as i8) + 1), idx);
            let s0 = _mm_alignr_epi8::<15>(r0, f1);
            _mm_store_si128(tail as *mut __m128i, _mm_blendv_epi8(r0, s0, m));
        } else if t < 32 {
            let r0 = _mm_load_si128(tail as *const __m128i);
            let r1 = _mm_load_si128(tail.add(16) as *const __m128i);
            _mm_store_si128(tail as *mut __m128i, _mm_alignr_epi8::<15>(r0, f1));
            let m1 = _mm_cmpgt_epi8(_mm_set1_epi8(((t - 16) as i8) + 1), idx);
            let s1 = _mm_alignr_epi8::<15>(r1, r0);
            _mm_store_si128(tail.add(16) as *mut __m128i, _mm_blendv_epi8(r1, s1, m1));
        } else {
            let tv = _mm_set1_epi8(t as u8 as i8);
            let r: [__m128i; 14] =
                std::array::from_fn(|j| _mm_load_si128(tail.add(16 * j) as *const __m128i));
            for j in 0..14 {
                let p = _mm_add_epi8(idx, _mm_set1_epi8((16 * j) as u8 as i8));
                let m = _mm_cmpeq_epi8(_mm_min_epu8(p, tv), p);
                let below = if j == 0 { f1 } else { r[j - 1] };
                let s = _mm_alignr_epi8::<15>(r[j], below);
                _mm_store_si128(
                    tail.add(16 * j) as *mut __m128i,
                    _mm_blendv_epi8(r[j], s, m),
                );
            }
        }
        v
    }
}

/// Branchless 256-bit AVX2 tail shift for wide-alphabet high-entropy blocks (`records`/`random`).
///
/// # Safety
/// Caller guarantees AVX2, `tail` is 32B-aligned with 224 initialized bytes, and `t < 224`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn mtf_tail_ge32_ymm(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: Caller guarantees `tail` is 32B-aligned with 224 initialized bytes and `t < 224`.
    unsafe {
        let v = *tail.add(t);
        let row = |j: usize| _mm256_load_si256(tail.add(32 * j) as *const __m256i);
        let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
        let on = |r: __m256i, below: __m256i| {
            _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
        };
        if t < 32 {
            let r0 = row(0);
            let m = _mm256_cmpgt_epi8(_mm256_set1_epi8((t as i8) + 1), idx);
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

#[repr(C, align(64))]
struct MtfState {
    front: [u8; 32],
    tail: [u8; 224],
}

impl Default for MtfState {
    fn default() -> Self {
        Self {
            front: [0; 32],
            tail: [0; 224],
        }
    }
}

impl MtfState {
    #[inline(always)]
    fn reset(&mut self, seq_to_unseq: &[u8; 256]) {
        self.front.copy_from_slice(&seq_to_unseq[..32]);
        self.tail.copy_from_slice(&seq_to_unseq[32..256]);
    }

    #[inline(always)]
    fn front_byte(&self) -> u8 {
        self.front[0]
    }

    /// 100% safe portable MTF step for `nn` in `1..=255`.
    #[inline(always)]
    fn step_scalar(&mut self, nn: usize) -> u8 {
        if nn < 32 {
            let c = self.front[nn];
            self.front.copy_within(0..nn, 1);
            self.front[0] = c;
            c
        } else {
            let t = nn - 32;
            let c = self.tail[t];
            let carry = self.front[31];
            self.tail.copy_within(0..t, 1);
            self.tail[0] = carry;
            self.front.copy_within(0..31, 1);
            self.front[0] = c;
            c
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M1EmitMode {
    /// Writes maximal runs into `maximal: Vec<u32>` then drains to `StreamPass` (`M1_rle2_avx2_vec`).
    VecBuffered,
    /// Drains an L1d stack `[MaybeUninit<u32>; 512]` batch directly to `StreamPass`.
    DirectL1Batch,
}

pub struct Rle2Avx2MtfScratch {
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub maximal: Vec<u32>,
    pub total_rows: usize,
    pub cap_127_recs: usize,
    mtf: MtfState,
    pub force_scalar: bool,
}

impl Default for Rle2Avx2MtfScratch {
    fn default() -> Self {
        Self {
            ll: Vec::new(),
            counts: [0u32; 256],
            maximal: Vec::new(),
            total_rows: 0,
            cap_127_recs: 0,
            mtf: MtfState::default(),
            force_scalar: false,
        }
    }
}

impl Rle2Avx2MtfScratch {
    #[inline]
    pub fn reset_for_block(&mut self, seq_to_unseq: &[u8; 256]) {
        self.counts = [0u32; 256];
        self.maximal.clear();
        self.total_rows = 0;
        self.cap_127_recs = 0;
        self.mtf.reset(seq_to_unseq);
    }

    #[inline]
    fn ensure_ll_len(&mut self, max_len: usize) {
        let need = max_len + 16;
        if self.ll.len() < need {
            self.ll.resize(need, 0);
        }
    }

    pub fn heap_bytes(&self) -> usize {
        self.ll.capacity() + self.maximal.capacity() * std::mem::size_of::<u32>()
    }
}

pub struct Rle2Avx2OpenSink<'a> {
    pub scratch: &'a mut Rle2Avx2MtfScratch,
    parts: Option<DeferredStreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    emit_mode: M1EmitMode,
    direct_col_nonopen: bool,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    wide_column: bool,
    pub mode: StreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    force_column: bool,
    prefix_rows: usize,
}

impl<'a> Rle2Avx2OpenSink<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scratch: &'a mut Rle2Avx2MtfScratch,
        parts: Option<DeferredStreamParts<'a>>,
        orig_ptr: u32,
        cfg: OpenConfig,
        emit_mode: M1EmitMode,
        direct_col_nonopen: bool,
        force_column: bool,
    ) -> Self {
        Self {
            scratch,
            parts,
            pass: None,
            cfg,
            emit_mode,
            direct_col_nonopen,
            orig_ptr,
            max_len: 0,
            injective: true,
            wide_column: false,
            mode: if force_column {
                StreamMode::ColumnDirect
            } else {
                StreamMode::ProbePrefix
            },
            bailed_early: false,
            started_column: force_column,
            force_column,
            prefix_rows: 0,
        }
    }

    pub fn finish(mut self) -> StreamFinished {
        if let Some(pass) = self.pass.take() {
            StreamFinished::Slot4Done(pass.finish())
        } else if self.mode == StreamMode::ColumnDirect {
            self.scratch.ll.truncate(self.scratch.total_rows);
            StreamFinished::ColumnReady
        } else {
            StreamFinished::MaxRunsReady
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let def = self
            .parts
            .take()
            .expect("DeferredStreamParts available once");
        let mat = def.materialize();
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut pass = StreamPass::from_parts(
            mat,
            self.orig_ptr,
            self.max_len as u32,
            cap_strips,
            self.cfg,
        );
        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
            256
        } else {
            512
        };
        for sub in self.scratch.maximal.chunks(chunk_sz) {
            push_batch_ol(&mut pass, sub, self.injective);
        }
        self.scratch.maximal.clear();
        self.pass = Some(pass);
        self.mode = StreamMode::DirectOpenPass1;
    }

    #[inline(always)]
    fn use_simd(&self) -> bool {
        !self.scratch.force_scalar && detect_avx2_bmi2()
    }

    #[cold]
    #[inline(never)]
    fn emit_lead_run(&mut self, lead_run: u64) -> Result<(), ErrorKind> {
        if lead_run == 0 {
            return Ok(());
        }
        let next = (self.scratch.total_rows as u64).saturating_add(lead_run);
        if next > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        let c = self.scratch.mtf.front_byte();
        let total = lead_run as usize;
        self.scratch.counts[c as usize] += total as u32;
        match self.mode {
            StreamMode::ColumnDirect => {
                let pos = self.scratch.total_rows;
                self.scratch.ll[pos..pos + total].fill(c);
                self.scratch.total_rows = pos + total;
            }
            StreamMode::DirectOpenPass1 => {
                self.scratch.cap_127_recs += total.div_ceil(CAP);
                self.scratch.total_rows += total;
                let rec = ((c as u32) << 24) | (total as u32);
                if let Some(pass) = self.pass.as_mut() {
                    push_batch_ol(pass, &[rec], self.injective);
                }
            }
            StreamMode::ProbePrefix | StreamMode::KeepMaxRuns => {
                self.scratch.cap_127_recs += total.div_ceil(CAP);
                self.scratch.total_rows += total;
                self.scratch
                    .maximal
                    .push(((c as u32) << 24) | (total as u32));
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn flush_to_column_scalar(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let mut pos = self.scratch.total_rows;
        let max_len = self.max_len;
        let ll = &mut self.scratch.ll;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;

        if !has_runs {
            if pos + lits.len() > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for &idx in lits {
                let c = mtf.step_scalar(idx as usize);
                ll[pos] = c;
                pos += 1;
                counts[c as usize] += 1;
            }
        } else {
            let mut big_i = 0usize;
            for (&idx, &r) in lits.iter().zip(runs.iter()) {
                let c = mtf.step_scalar(idx as usize);
                let total = if r != RUN_BIG {
                    1usize + (r as usize)
                } else {
                    let v = big_runs[big_i] as usize;
                    big_i += 1;
                    1usize.saturating_add(v)
                };
                if pos.saturating_add(total) > max_len {
                    self.scratch.total_rows = pos;
                    return Err(ErrorKind::BlockTooLong);
                }
                if total == 1 {
                    ll[pos] = c;
                } else {
                    ll[pos..pos + total].fill(c);
                }
                pos += total;
                counts[c as usize] += total as u32;
            }
        }
        self.scratch.total_rows = pos;
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 `ColumnDirect` consumer with branchless 8-byte run-splat (`text`).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI2 and `self.scratch.ll.len() >= self.max_len + 16`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi2")]
    #[inline(never)]
    unsafe fn flush_to_column_runs_xmm(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let mut pos = self.scratch.total_rows;
        let max_len = self.max_len;
        let n = lits.len();
        assert!(
            pos <= max_len && self.scratch.ll.len() >= max_len.saturating_add(16),
            "ColumnDirect invariant violated: ll.len()={} < max_len+16 ({}) or total_rows={} > max_len ({})",
            self.scratch.ll.len(),
            max_len.saturating_add(16),
            pos,
            max_len,
        );
        assert!(
            runs.len() >= n,
            "runs.len() ({}) < lits.len() ({n})",
            runs.len()
        );
        let ll_ptr = self.scratch.ll.as_mut_ptr();
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let steps = STEPS.as_ptr();
        let tail_ptr = mtf.tail.as_mut_ptr();

        // SAFETY: `mtf.front` is 64-byte aligned with 32 initialized bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };

        let mut big_i = 0usize;
        let lp = lits.as_ptr();
        let rp = runs.as_ptr();

        for i in 0..n {
            // SAFETY: `i < n == lits.len() == runs.len()`.
            let (nn, r) = unsafe { (*lp.add(i) as usize, *rp.add(i)) };
            if nn < 32 {
                // SAFETY: `nn < 32` is within `STEPS[0..32]` (64B-aligned).
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                // SAFETY: `nn` is `32..=255`, so `nn - 32 < 224`; `tail_ptr` is 32B-aligned (offset 32 of align(64)), 224 B.
                unsafe {
                    let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            let total = if r != RUN_BIG {
                1usize + (r as usize)
            } else {
                let v = big_runs[big_i] as usize;
                big_i += 1;
                1usize.saturating_add(v)
            };
            if pos.saturating_add(total) > max_len {
                // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
                unsafe {
                    _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
                    _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                }
                self.scratch.total_rows = pos;
                return Err(ErrorKind::BlockTooLong);
            }
            if total <= 8 {
                // SAFETY: `pos < max_len`, so `pos + 8 <= max_len + 7 < max_len + 16 <= ll.len()`.
                unsafe {
                    (ll_ptr.add(pos) as *mut u64).write_unaligned(u64::from_ne_bytes([c; 8]));
                }
            } else {
                // SAFETY: `pos + total <= max_len < ll.len()`.
                unsafe {
                    std::ptr::write_bytes(ll_ptr.add(pos), c, total);
                }
            }
            pos += total;
            counts[c as usize] += total as u32;
        }

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.scratch.total_rows = pos;
        Ok(())
    }

    /// Dedicated wide-alphabet `ColumnDirect` consumer (`records`/`random`) handling BOTH
    /// `has_runs == false` and `has_runs == true` with inlined 7-row YMM `mtf_tail_ge32_ymm`
    /// (`1` `vzeroupper` at chunk exit only).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI2 and `self.scratch.ll.len() >= self.max_len + 16`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi2")]
    #[inline(never)]
    unsafe fn flush_to_column_wide_avx2(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let mut pos = self.scratch.total_rows;
        let max_len = self.max_len;
        let n = lits.len();
        assert!(
            pos <= max_len && self.scratch.ll.len() >= max_len.saturating_add(16),
            "ColumnDirect invariant violated: ll.len()={} < max_len+16 ({}) or total_rows={} > max_len ({})",
            self.scratch.ll.len(),
            max_len.saturating_add(16),
            pos,
            max_len,
        );
        if has_runs {
            assert!(
                runs.len() >= n,
                "runs.len() ({}) < lits.len() ({n})",
                runs.len()
            );
        }
        let ll_ptr = self.scratch.ll.as_mut_ptr();
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let steps = STEPS.as_ptr();
        let tail_ptr = mtf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let lp = lits.as_ptr();

        if !has_runs {
            if pos.saturating_add(n) > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for i in 0..n {
                // SAFETY: `i < n == lits.len()`.
                let nn = unsafe { *lp.add(i) as usize };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224` and `tail_ptr` is 32B-aligned (offset 32 of align(64)) with 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_ymm(tail_ptr, nn - 32, f1, idx);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                // SAFETY: `pos + n <= max_len < ll.len()`.
                unsafe {
                    *ll_ptr.add(pos + i) = c;
                }
                counts[c as usize] += 1;
            }
            pos += n;
        } else {
            let rp = runs.as_ptr();
            let mut big_i = 0usize;
            for i in 0..n {
                // SAFETY: `i < n == lits.len() == runs.len()`.
                let (nn, r) = unsafe { (*lp.add(i) as usize, *rp.add(i)) };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224` and `tail_ptr` is 32B-aligned (offset 32 of align(64)) with 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_ymm(tail_ptr, nn - 32, f1, idx);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                if r == 0 {
                    if pos >= max_len {
                        // SAFETY: `mtf.front` 64B-aligned.
                        unsafe {
                            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
                            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                        }
                        self.scratch.total_rows = pos;
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `pos < max_len < ll.len()`.
                    unsafe {
                        *ll_ptr.add(pos) = c;
                    }
                    pos += 1;
                    counts[c as usize] += 1;
                } else {
                    let total = if r != RUN_BIG {
                        1usize + (r as usize)
                    } else {
                        let v = big_runs[big_i] as usize;
                        big_i += 1;
                        1usize.saturating_add(v)
                    };
                    if pos.saturating_add(total) > max_len {
                        // SAFETY: `mtf.front` 64B-aligned.
                        unsafe {
                            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
                            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                        }
                        self.scratch.total_rows = pos;
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `pos + total <= max_len < ll.len()`.
                    unsafe {
                        std::ptr::write_bytes(ll_ptr.add(pos), c, total);
                    }
                    pos += total;
                    counts[c as usize] += total as u32;
                }
            }
        }

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.scratch.total_rows = pos;
        Ok(())
    }

    #[inline(never)]
    fn flush_to_maximal_scalar(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let mut total_rows = self.scratch.total_rows;
        let max_len = self.max_len;
        let mut cap_127 = self.scratch.cap_127_recs;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let maximal = &mut self.scratch.maximal;
        maximal.reserve(lits.len());

        if !has_runs {
            if total_rows + lits.len() > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for &idx in lits {
                let c = mtf.step_scalar(idx as usize);
                maximal.push(((c as u32) << 24) | 1);
                counts[c as usize] += 1;
            }
            total_rows += lits.len();
            cap_127 += lits.len();
        } else {
            let mut big_i = 0usize;
            for (&idx, &r) in lits.iter().zip(runs.iter()) {
                let c = mtf.step_scalar(idx as usize);
                let total = if r != RUN_BIG {
                    1usize + (r as usize)
                } else {
                    let v = big_runs[big_i] as usize;
                    big_i += 1;
                    1usize.saturating_add(v)
                };
                if total_rows.saturating_add(total) > max_len {
                    self.scratch.total_rows = total_rows;
                    self.scratch.cap_127_recs = cap_127;
                    return Err(ErrorKind::BlockTooLong);
                }
                total_rows += total;
                cap_127 += if total <= CAP { 1 } else { total.div_ceil(CAP) };
                maximal.push(((c as u32) << 24) | (total as u32));
                counts[c as usize] += total as u32;
            }
        }
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 maximal-vec consumer (`M1_rle2_avx2_vec` & `ProbePrefix`).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI2.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi2")]
    #[inline(never)]
    unsafe fn flush_to_maximal_xmm(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let n = lits.len();
        if n == 0 {
            return Ok(());
        }
        self.scratch.maximal.reserve(n);
        let mut total_rows = self.scratch.total_rows;
        let max_len = self.max_len;
        let mut cap_127 = self.scratch.cap_127_recs;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let maximal = &mut self.scratch.maximal;
        let steps = STEPS.as_ptr();
        let tail_ptr = mtf.tail.as_mut_ptr();

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };

        let start_len = maximal.len();
        let out0 = maximal.as_mut_ptr();
        // SAFETY: `maximal.reserve(n)` guarantees `start_len + n <= maximal.capacity()`.
        let mut out_ptr = unsafe { out0.add(start_len) };
        let lp = lits.as_ptr();

        if !has_runs {
            if total_rows.saturating_add(n) > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for i in 0..n {
                // SAFETY: `i < n == lits.len()`.
                let nn = unsafe { *lp.add(i) as usize };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned (offset 32 of align(64)), 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                // SAFETY: `out_ptr` advances `n` times within reserved capacity.
                unsafe {
                    *out_ptr = ((c as u32) << 24) | 1;
                    out_ptr = out_ptr.add(1);
                }
                counts[c as usize] += 1;
            }
            total_rows += n;
            cap_127 += n;
        } else {
            assert!(
                runs.len() >= n,
                "runs.len() ({}) < lits.len() ({n})",
                runs.len()
            );
            let rp = runs.as_ptr();
            let mut big_i = 0usize;
            for i in 0..n {
                // SAFETY: `i < n == lits.len() == runs.len()`.
                let (nn, r) = unsafe { (*lp.add(i) as usize, *rp.add(i)) };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned (offset 32 of align(64)), 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                let total = if r != RUN_BIG {
                    1usize + (r as usize)
                } else {
                    let v = big_runs[big_i] as usize;
                    big_i += 1;
                    1usize.saturating_add(v)
                };
                if total_rows.saturating_add(total) > max_len {
                    // SAFETY: all slots before `out_ptr` were initialized.
                    unsafe {
                        maximal.set_len(out_ptr.offset_from(out0) as usize);
                        _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
                        _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                    }
                    self.scratch.total_rows = total_rows;
                    self.scratch.cap_127_recs = cap_127;
                    return Err(ErrorKind::BlockTooLong);
                }
                total_rows += total;
                cap_127 += if total <= CAP { 1 } else { total.div_ceil(CAP) };
                // SAFETY: `out_ptr` advances at most `n` times within reserved capacity.
                unsafe {
                    *out_ptr = ((c as u32) << 24) | (total as u32);
                    out_ptr = out_ptr.add(1);
                }
                counts[c as usize] += total as u32;
            }
        }

        // SAFETY: `start_len + n` elements are now initialized; `mtf.front` is 64B-aligned.
        unsafe {
            maximal.set_len(start_len + n);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;
        Ok(())
    }

    #[inline(never)]
    fn flush_direct_open_scalar(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let mut batch = [0u32; 512];
        let mut blen = 0usize;
        let mut total_rows = self.scratch.total_rows;
        let max_len = self.max_len;
        let mut cap_127 = self.scratch.cap_127_recs;
        let injective = self.injective;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let pass = self.pass.as_mut().expect("StreamPass active");

        if !has_runs {
            if total_rows + lits.len() > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for &idx in lits {
                let c = mtf.step_scalar(idx as usize);
                batch[blen] = ((c as u32) << 24) | 1;
                blen += 1;
                counts[c as usize] += 1;
                if blen == 512 {
                    push_batch_ol(pass, &batch, injective);
                    blen = 0;
                }
            }
            total_rows += lits.len();
            cap_127 += lits.len();
        } else {
            let mut big_i = 0usize;
            for (&idx, &r) in lits.iter().zip(runs.iter()) {
                let c = mtf.step_scalar(idx as usize);
                let total = if r != RUN_BIG {
                    1usize + (r as usize)
                } else {
                    let v = big_runs[big_i] as usize;
                    big_i += 1;
                    1usize.saturating_add(v)
                };
                if total_rows.saturating_add(total) > max_len {
                    self.scratch.total_rows = total_rows;
                    self.scratch.cap_127_recs = cap_127;
                    return Err(ErrorKind::BlockTooLong);
                }
                total_rows += total;
                cap_127 += if total <= CAP { 1 } else { total.div_ceil(CAP) };
                batch[blen] = ((c as u32) << 24) | (total as u32);
                blen += 1;
                counts[c as usize] += total as u32;
                if blen == 512 {
                    push_batch_ol(pass, &batch, injective);
                    blen = 0;
                }
            }
        }
        if blen > 0 {
            push_batch_ol(pass, &batch[..blen], injective);
        }
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 direct L1d `[MaybeUninit<u32>; 512]` -> `StreamPass`
    /// (`M1_rle2_avx2_direct`: guaranteed `0` `vzeroupper`s and `0` stack batch zeroing).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI2.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi2")]
    #[inline(never)]
    unsafe fn flush_direct_open_xmm(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let n = lits.len();
        if n == 0 {
            return Ok(());
        }
        let mut batch: [MaybeUninit<u32>; 512] = [MaybeUninit::uninit(); 512];
        let mut blen = 0usize;
        let mut total_rows = self.scratch.total_rows;
        let max_len = self.max_len;
        let mut cap_127 = self.scratch.cap_127_recs;
        let injective = self.injective;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let pass = self.pass.as_mut().expect("StreamPass active");
        let steps = STEPS.as_ptr();
        let tail_ptr = mtf.tail.as_mut_ptr();

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let lp = lits.as_ptr();

        if !has_runs {
            if total_rows.saturating_add(n) > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            for i in 0..n {
                // SAFETY: `i < n == lits.len()`.
                let nn = unsafe { *lp.add(i) as usize };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned (offset 32 of align(64)), 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                batch[blen].write(((c as u32) << 24) | 1);
                blen += 1;
                counts[c as usize] += 1;
                if blen == 512 {
                    // SAFETY: all 512 elements of `batch` were initialized above.
                    let slice =
                        unsafe { std::slice::from_raw_parts(batch.as_ptr() as *const u32, 512) };
                    push_batch_ol(pass, slice, injective);
                    blen = 0;
                }
            }
            total_rows += n;
            cap_127 += n;
        } else {
            assert!(
                runs.len() >= n,
                "runs.len() ({}) < lits.len() ({n})",
                runs.len()
            );
            let rp = runs.as_ptr();
            let mut big_i = 0usize;
            for i in 0..n {
                // SAFETY: `i < n == lits.len() == runs.len()`.
                let (nn, r) = unsafe { (*lp.add(i) as usize, *rp.add(i)) };
                if nn < 32 {
                    // SAFETY: `nn < 32` is within `STEPS[0..32]`.
                    unsafe {
                        let t = steps.add(nn);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c_m = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_m), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    }
                } else {
                    // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned (offset 32 of align(64)), 224 bytes.
                    unsafe {
                        let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                        f1 = _mm_alignr_epi8::<15>(f1, f0);
                        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                    }
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                let total = if r != RUN_BIG {
                    1usize + (r as usize)
                } else {
                    let v = big_runs[big_i] as usize;
                    big_i += 1;
                    1usize.saturating_add(v)
                };
                if total_rows.saturating_add(total) > max_len {
                    // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
                    unsafe {
                        _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
                        _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                    }
                    self.scratch.total_rows = total_rows;
                    self.scratch.cap_127_recs = cap_127;
                    return Err(ErrorKind::BlockTooLong);
                }
                total_rows += total;
                cap_127 += if total <= CAP { 1 } else { total.div_ceil(CAP) };
                batch[blen].write(((c as u32) << 24) | (total as u32));
                blen += 1;
                counts[c as usize] += total as u32;
                if blen == 512 {
                    // SAFETY: all 512 elements of `batch` were initialized above.
                    let slice =
                        unsafe { std::slice::from_raw_parts(batch.as_ptr() as *const u32, 512) };
                    push_batch_ol(pass, slice, injective);
                    blen = 0;
                }
            }
        }
        if blen > 0 {
            // SAFETY: elements `0..blen` of `batch` were initialized above.
            let slice = unsafe { std::slice::from_raw_parts(batch.as_ptr() as *const u32, blen) };
            push_batch_ol(pass, slice, injective);
        }
        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;
        Ok(())
    }
}

impl TokenSink for Rle2Avx2OpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.scratch.reset_for_block(seq_to_unseq);
        self.max_len = max_len;
        self.prefix_rows = 0;
        self.bailed_early = false;

        let mut seen = [0u64; 4];
        let mut inj = cfg!(target_arch = "x86_64");
        if inj {
            for &b in &seq_to_unseq[..n_in_use.min(256)] {
                let word = (b >> 6) as usize;
                let bit = 1u64 << (b & 63);
                if (seen[word] & bit) != 0 {
                    inj = false;
                    break;
                }
                seen[word] |= bit;
            }
        }
        self.injective = inj;

        let est_syms = n_sel.saturating_mul(50);
        self.wide_column = 4usize.saturating_mul(est_syms) > 3usize.saturating_mul(max_len);
        if self.force_column || max_len > 900_000 || self.wide_column {
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
            self.scratch.ensure_ll_len(max_len);
        } else if self.direct_col_nonopen
            && est_syms.saturating_mul(100) >= max_len.saturating_mul(42)
        {
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
            self.bailed_early = true;
            self.scratch.ensure_ll_len(max_len);
        } else if est_syms.saturating_mul(100) >= max_len.saturating_mul(32) {
            self.mode = StreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
        } else {
            self.mode = StreamMode::ProbePrefix;
            self.started_column = false;
        }
    }

    fn flush_tokens(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        lead_run: u64,
        has_runs: bool,
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        if lead_run > 0 {
            self.emit_lead_run(lead_run)?;
        }
        let simd = self.use_simd();
        match self.mode {
            StreamMode::ColumnDirect => {
                if simd {
                    #[cfg(target_arch = "x86_64")]
                    {
                        if self.wide_column || !has_runs {
                            // SAFETY: `simd` verified AVX2+BMI2; `ll.len() >= max_len + 16`.
                            unsafe {
                                self.flush_to_column_wide_avx2(lits, runs, big_runs, has_runs)?;
                            }
                        } else {
                            // SAFETY: `simd` verified AVX1+BMI2; `ll.len() >= max_len + 16`.
                            unsafe {
                                self.flush_to_column_runs_xmm(lits, runs, big_runs)?;
                            }
                        }
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    unreachable!()
                } else {
                    self.flush_to_column_scalar(lits, runs, big_runs, has_runs)?;
                }
                Ok(())
            }
            StreamMode::KeepMaxRuns => {
                if simd {
                    #[cfg(target_arch = "x86_64")]
                    // SAFETY: `simd` verified AVX1+BMI2.
                    unsafe {
                        self.flush_to_maximal_xmm(lits, runs, big_runs, has_runs)?;
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    unreachable!()
                } else {
                    self.flush_to_maximal_scalar(lits, runs, big_runs, has_runs)?;
                }
                Ok(())
            }
            StreamMode::DirectOpenPass1 => {
                if self.emit_mode == M1EmitMode::DirectL1Batch {
                    if simd {
                        #[cfg(target_arch = "x86_64")]
                        // SAFETY: `simd` verified AVX1+BMI2.
                        unsafe {
                            self.flush_direct_open_xmm(lits, runs, big_runs, has_runs)?;
                        }
                        #[cfg(not(target_arch = "x86_64"))]
                        unreachable!()
                    } else {
                        self.flush_direct_open_scalar(lits, runs, big_runs, has_runs)?;
                    }
                } else {
                    debug_assert!(self.scratch.maximal.is_empty());
                    if simd {
                        #[cfg(target_arch = "x86_64")]
                        // SAFETY: `simd` verified AVX1+BMI2.
                        unsafe {
                            self.flush_to_maximal_xmm(lits, runs, big_runs, has_runs)?;
                        }
                        #[cfg(not(target_arch = "x86_64"))]
                        unreachable!()
                    } else {
                        self.flush_to_maximal_scalar(lits, runs, big_runs, has_runs)?;
                    }
                    if let Some(pass) = self.pass.as_mut() {
                        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
                            256
                        } else {
                            512
                        };
                        for sub in self.scratch.maximal.chunks(chunk_sz) {
                            push_batch_ol(pass, sub, self.injective);
                        }
                    }
                    self.scratch.maximal.clear();
                }
                Ok(())
            }
            StreamMode::ProbePrefix => {
                let prev_rows = self.scratch.total_rows;
                if simd {
                    #[cfg(target_arch = "x86_64")]
                    // SAFETY: `simd` verified AVX1+BMI2.
                    unsafe {
                        self.flush_to_maximal_xmm(lits, runs, big_runs, has_runs)?;
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    unreachable!()
                } else {
                    self.flush_to_maximal_scalar(lits, runs, big_runs, has_runs)?;
                }
                self.prefix_rows += self.scratch.total_rows - prev_rows;
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    let cap127 = self.scratch.cap_127_recs;
                    if cap127 * 100 >= self.prefix_rows * 28 {
                        self.mode = StreamMode::KeepMaxRuns;
                        self.bailed_early = true;
                    } else {
                        self.promote_prefix_to_open_stream();
                    }
                }
                Ok(())
            }
        }
    }
}
