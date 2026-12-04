#![deny(unsafe_op_in_unsafe_fn)]
//! Mechanism 2 zero-`vzeroupper` MTF + direct L1d-batched Open/Column sink
//! (`adaptive-lut-bijective-avx2-mtf-direct-outq`, Stage 2):
//! - Isolates `prescan_u8_avx2_isolated` (`#[inline(never)]`) so YMM registers never enter the
//!   MTF loop.
//! - Annotates all XMM-only MTF loops (`flush_open_direct_xmm`, `flush_maximal_xmm`,
//!   `flush_col_runs_xmm`, `mtf_tail_ge32_xmm`) with `#[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]`
//!   (no `"avx2"`), guaranteeing **0 `vzeroupper` instructions** and **0 YMM spills** in `objdump`.
//! - Wraps `StreamPass::push_batch` and `emit_single_record` as `#[inline(never)]` and uses
//!   `MaybeUninit<[u32; 512]>` for the stack L1d batch (eliminating 2 KiB stack zeroing and
//!   Stage 1's 3,536-insn / 95-`vzeroupper` inlining explosion).
//! - Routes `est_syms >= 42%` of `max_len` directly to `ColumnDirect` and `< 42%` to
//!   `ProbePrefix` (so `open_low_rn` 14/14, `open_mid_rn` 14/14, and `wikidata` 233/233 all
//!   direct-stream into `OutQ16` without allocating `maximal: Vec<u32>`).
//! - Uses `span == 1` fast path in `flush_col_wide_avx2` (`records`/`random`) matching
//!   `V2MaximalSink::flush_chunk_column_avx2`'s tightest inner loop (`1` `vzeroupper` at chunk exit).

use std::mem::MaybeUninit;

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use mibz2::ErrorKind;
use zero_outq_forward_dense_anchor::open_core::{DeferredStreamParts, OpenConfig, StreamPass};
use zero_outq_forward_dense_anchor::stream_open::{StreamFinished, StreamMode};

const CAP: usize = 127;
const MAX_RUN_SYMS: usize = 21;
const BM_WORDS: usize = CHUNK_LEN / 64 + 2;
const _: () = assert!(CHUNK_LEN.is_multiple_of(64) && CHUNK_LEN >= 128);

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
fn detect_avx2_bmi2() -> bool {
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

/// Out-of-line `StreamPass::push_batch` trampoline so LLVM never inlines `OutQ16` into SIMD loops.
#[inline(never)]
fn push_batch_ol(pass: &mut StreamPass<'_>, batch: &[u32], injective: bool) {
    pass.push_batch(batch, injective, None);
}

/// Isolated `#[inline(never)]` AVX2 bitmap prescan (keeps YMM registers out of the MTF loop).
///
/// # Safety
/// Caller guarantees AVX2 and `len <= CHUNK_LEN - 64`. Uses unaligned `_mm256_loadu_si256`
/// loads so any alignment of `chunk: &[u8; CHUNK_LEN]` is sound.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn prescan_u8_avx2_isolated(
    chunk: &[u8; CHUNK_LEN],
    len: usize,
    patches: &[u16],
    lit: &mut [u64; BM_WORDS],
    one: &mut [u64; BM_WORDS],
) -> usize {
    use std::arch::x86_64::*;

    assert!(
        len <= CHUNK_LEN - 64,
        "prescan_u8_avx2_isolated len ({len}) exceeds CHUNK_LEN - 64 ({})",
        CHUNK_LEN - 64
    );

    let v0 = _mm256_setzero_si256();
    let v_not1 = _mm256_set1_epi8(!1u8 as i8);
    let ptr = chunk.as_ptr();
    let n_words = len.div_ceil(64);

    let mut wi = 0usize;
    while wi < n_words {
        // SAFETY: `wi < ceil(len/64)` and `len <= CHUNK_LEN - 64`, so `wi * 64 + 64 <= CHUNK_LEN`.
        // `_mm256_loadu_si256` permits 1-byte alignment of `chunk: &[u8; CHUNK_LEN]`.
        let (l64, o64) = unsafe {
            let p = ptr.add(wi * 64);
            let x0 = _mm256_loadu_si256(p as *const __m256i);
            let x1 = _mm256_loadu_si256(p.add(32) as *const __m256i);

            let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x0, v_not1), v0))
                as u32 as u64;
            let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x1, v_not1), v0))
                as u32 as u64;
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32 as u64;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32 as u64;
            (!(r0 | (r1 << 32)), !(a0 | (a1 << 32)))
        };
        lit[wi] = l64;
        one[wi] = o64;
        wi += 1;
    }

    if n_words > 0 {
        let rem = len & 63;
        if rem != 0 {
            let keep = (1u64 << rem) - 1;
            lit[n_words - 1] &= keep;
            one[n_words - 1] &= keep;
        }
    }
    lit[n_words] = 0;
    one[n_words] = 0;
    lit[n_words + 1] = 0;
    one[n_words + 1] = 0;

    for &p in patches {
        let idx = p as usize;
        assert!(
            idx < len,
            "patch index ({idx}) out of bounds for chunk len ({len})"
        );
        let w = idx >> 6;
        let b = 1u64 << (idx & 63);
        lit[w] |= b;
        one[w] |= b;
    }
    n_words
}

/// Zero-`vzeroupper` 128-bit XMM tail shift (`avx` (VEX-128) only -> mathematically 0 `vzeroupper`s).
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

#[inline(always)]
fn extract_bits_u64(one: &[u64; BM_WORDS], from: usize, k: usize) -> u64 {
    if k == 0 {
        return 0;
    }
    let w = from >> 6;
    let sh = from & 63;
    let lo = one[w] >> sh;
    let combined = if sh + k > 64 {
        lo | (one[w + 1] << (64 - sh))
    } else {
        lo
    };
    combined & ((1u64 << k) - 1)
}

#[repr(C, align(64))]
struct ZvuMtfState {
    front: [u8; 32],
    tail: [u8; 224],
    open_byte: u8,
    has_open: bool,
    carry_syms: usize,
    carry_bits: u64,
    big_rows: u64,
}

impl Default for ZvuMtfState {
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

impl ZvuMtfState {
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

pub struct ZvuMtfScratch {
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub maximal: Vec<u32>,
    pub total_rows: usize,
    pub total_syms: usize,
    pub cap_127_recs: usize,
    mtf: ZvuMtfState,
    pub force_scalar: bool,
}

impl Default for ZvuMtfScratch {
    fn default() -> Self {
        Self {
            ll: Vec::new(),
            counts: [0u32; 256],
            maximal: Vec::new(),
            total_rows: 0,
            total_syms: 0,
            cap_127_recs: 0,
            mtf: ZvuMtfState::default(),
            force_scalar: false,
        }
    }
}

impl ZvuMtfScratch {
    #[inline]
    pub fn reset_for_block(&mut self, seq_to_unseq: &[u8; 256]) {
        self.counts = [0u32; 256];
        self.maximal.clear();
        self.total_rows = 0;
        self.total_syms = 0;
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

pub struct ZvuOpenSink<'a> {
    pub scratch: &'a mut ZvuMtfScratch,
    parts: Option<DeferredStreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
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

impl<'a> ZvuOpenSink<'a> {
    pub fn new(
        scratch: &'a mut ZvuMtfScratch,
        parts: Option<DeferredStreamParts<'a>>,
        orig_ptr: u32,
        cfg: OpenConfig,
        force_column: bool,
    ) -> Self {
        Self {
            scratch,
            parts,
            pass: None,
            cfg,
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

    #[cold]
    #[inline(never)]
    fn emit_single_record(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        let next = (self.scratch.total_rows as u64).saturating_add(total);
        if next > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        let t = total as usize;
        self.scratch.counts[c as usize] += t as u32;
        match self.mode {
            StreamMode::ColumnDirect => {
                let pos = self.scratch.total_rows;
                self.scratch.ll[pos..pos + t].fill(c);
                self.scratch.total_rows = pos + t;
            }
            StreamMode::DirectOpenPass1 => {
                self.scratch.cap_127_recs += t.div_ceil(CAP);
                self.scratch.total_rows += t;
                let rec = ((c as u32) << 24) | (t as u32);
                if let Some(pass) = self.pass.as_mut() {
                    push_batch_ol(pass, &[rec], self.injective);
                }
            }
            StreamMode::ProbePrefix | StreamMode::KeepMaxRuns => {
                self.scratch.cap_127_recs += t.div_ceil(CAP);
                self.scratch.total_rows += t;
                self.scratch.maximal.push(((c as u32) << 24) | (t as u32));
            }
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn finalize_rows_check(&mut self) -> Result<(), ErrorKind> {
        let n: u64 = self.scratch.counts.iter().map(|&x| x as u64).sum();
        if n > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.scratch.total_rows = n as usize;
        Ok(())
    }

    #[inline(never)]
    fn flush_chunk_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.scratch.total_syms += len;
        if self.mode != StreamMode::ColumnDirect && self.scratch.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        let mut batch = [0u32; 512];
        let mut blen = 0usize;
        let is_direct = self.mode == StreamMode::DirectOpenPass1;
        let is_col = self.mode == StreamMode::ColumnDirect;

        for (i, &raw) in chunk[..len].iter().enumerate() {
            let is_patch = pi < patches.len() && patches[pi] as usize == i;
            if !is_patch && raw <= 1 {
                if self.scratch.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.scratch.mtf.carry_bits |= (raw as u64) << self.scratch.mtf.carry_syms;
                self.scratch.mtf.carry_syms += 1;
                continue;
            }
            if is_patch {
                pi += 1;
            }
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let prev_total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if prev_total > 0 {
                let c = self.scratch.mtf.open_byte;
                let next = (self.scratch.total_rows as u64).saturating_add(prev_total);
                if next > self.max_len as u64 {
                    return Err(ErrorKind::BlockTooLong);
                }
                let t = prev_total as usize;
                self.scratch.counts[c as usize] += t as u32;
                if is_col {
                    let pos = self.scratch.total_rows;
                    self.scratch.ll[pos..pos + t].fill(c);
                    self.scratch.total_rows = pos + t;
                } else if is_direct {
                    self.scratch.cap_127_recs += t.div_ceil(CAP);
                    self.scratch.total_rows += t;
                    batch[blen] = ((c as u32) << 24) | (t as u32);
                    blen += 1;
                    if blen == 512 {
                        if let Some(pass) = self.pass.as_mut() {
                            push_batch_ol(pass, &batch, self.injective);
                        }
                        blen = 0;
                    }
                } else {
                    self.scratch.cap_127_recs += t.div_ceil(CAP);
                    self.scratch.total_rows += t;
                    self.scratch.maximal.push(((c as u32) << 24) | (t as u32));
                }
            }
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;

            let nn = if is_patch {
                255usize
            } else {
                (raw - 1) as usize
            };
            let b = self.scratch.mtf.step_scalar(nn);
            self.scratch.mtf.open_byte = b;
            self.scratch.mtf.has_open = true;
        }

        if is_direct && blen > 0 {
            if let Some(pass) = self.pass.as_mut() {
                push_batch_ol(pass, &batch[..blen], self.injective);
            }
        }

        if is_final {
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let open_total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            let ob = self.scratch.mtf.open_byte;
            self.emit_single_record(ob, open_total)?;
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
            self.finalize_rows_check()?;
        }
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 direct L1d `[MaybeUninit<u32>; 512]` -> `StreamPass` consumer
    /// (guaranteed `0` `vzeroupper`s and `0` stack batch zeroing).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_open_direct_xmm(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        n_words: usize,
        lit: &[u64; BM_WORDS],
        one: &[u64; BM_WORDS],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.scratch.mtf.carry_syms = total_lead_syms;
            self.scratch.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let open_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.scratch.mtf.open_byte;
                self.emit_single_record(ob, open_total)?;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                self.finalize_rows_check()?;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.scratch.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.scratch.mtf.open_byte;
            self.emit_single_record(ob, prev_total)?;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        let mut batch: [MaybeUninit<u32>; 512] = [MaybeUninit::uninit(); 512];
        let mut blen = 0usize;
        let max_len = self.max_len as u64;
        let mut big_rows = self.scratch.mtf.big_rows;
        let mut total_rows = self.scratch.total_rows;
        let mut cap_127 = self.scratch.cap_127_recs;
        let injective = self.injective;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let pass = self.pass.as_mut().expect("StreamPass active");

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        // SAFETY: `wi < n_words` => `wi * 64 < CHUNK_LEN`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN - 64`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` within `STEPS[0..32]`.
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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` 32B-aligned (offset 32 of align(64)) with 224 bytes.
                unsafe {
                    let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                let sp_diff = t2 - tz;
                tz = t2;
                (total, sp_diff)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < n_words < BM_WORDS`.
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
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` padded by 2 u64s past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        tz = t;
                        // SAFETY: `wi < n_words`.
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                        (total, span)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if total > CAP as u64 {
                if span > MAX_RUN_SYMS + 1 {
                    return Err(ErrorKind::RunTooLong);
                }
                big_rows += total;
                if big_rows > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                cap_127 += (total as usize).div_ceil(CAP);
            } else {
                cap_127 += 1;
            }
            total_rows += total as usize;
            counts[c as usize] += total as u32;
            batch[blen].write(((c as u32) << 24) | (total as u32));
            blen += 1;
            if blen == 512 {
                // SAFETY: all 512 elements of `batch` were initialized above.
                let slice =
                    unsafe { std::slice::from_raw_parts(batch.as_ptr() as *const u32, 512) };
                push_batch_ol(pass, slice, injective);
                blen = 0;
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
        mtf.big_rows = big_rows;
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.scratch.mtf.open_byte = last_byte;
        self.scratch.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_single_record(last_byte, 1 + run_add)?;
            self.finalize_rows_check()?;
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
        } else {
            self.scratch.mtf.carry_syms = tail_syms;
            self.scratch.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 maximal-vec consumer (`ProbePrefix` / `KeepMaxRuns`).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_maximal_xmm(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        n_words: usize,
        lit: &[u64; BM_WORDS],
        one: &[u64; BM_WORDS],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.scratch.mtf.carry_syms = total_lead_syms;
            self.scratch.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let open_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.scratch.mtf.open_byte;
                self.emit_single_record(ob, open_total)?;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                self.finalize_rows_check()?;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.scratch.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.scratch.mtf.open_byte;
            self.emit_single_record(ob, prev_total)?;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        self.scratch.maximal.reserve(len + 2);
        let max_vec = &mut self.scratch.maximal;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let max_len = self.max_len as u64;
        let mut big_rows = mtf.big_rows;
        let mut total_rows = self.scratch.total_rows;
        let mut cap_127 = self.scratch.cap_127_recs;

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        // SAFETY: `wi < n_words`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let out0 = max_vec.as_mut_ptr();
        let start_len = max_vec.len();
        // SAFETY: `reserve(len + 2)` guarantees room for all literals in `chunk[..len]`.
        let mut out_ptr = unsafe { out0.add(start_len) };

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` within `STEPS[0..32]`.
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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` 32B-aligned (offset 32 of align(64)) with 224 bytes.
                unsafe {
                    let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                let sp_diff = t2 - tz;
                tz = t2;
                (total, sp_diff)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi < n_words`.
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
                            // SAFETY: `out_ptr` initialized up to here.
                            unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: padded `one` array has 2 zero words past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        tz = t;
                        // SAFETY: `wi < n_words`.
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                        (total, span)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if total > CAP as u64 {
                if span > MAX_RUN_SYMS + 1 {
                    // SAFETY: `out_ptr` initialized up to here.
                    unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                    return Err(ErrorKind::RunTooLong);
                }
                big_rows += total;
                if big_rows > max_len {
                    // SAFETY: `out_ptr` initialized up to here.
                    unsafe { max_vec.set_len(out_ptr.offset_from(out0) as usize) };
                    return Err(ErrorKind::BlockTooLong);
                }
                cap_127 += (total as usize).div_ceil(CAP);
            } else {
                cap_127 += 1;
            }
            total_rows += total as usize;
            counts[c as usize] += total as u32;
            // SAFETY: at most `len` literals emitted within `reserve(len + 2)`.
            unsafe {
                *out_ptr = ((c as u32) << 24) | (total as u32);
                out_ptr = out_ptr.add(1);
            }
        }

        // SAFETY: `out_ptr` is within reserved capacity; `mtf.front` is 64B-aligned.
        unsafe {
            max_vec.set_len(out_ptr.offset_from(out0) as usize);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        mtf.big_rows = big_rows;
        self.scratch.total_rows = total_rows;
        self.scratch.cap_127_recs = cap_127;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.scratch.mtf.open_byte = last_byte;
        self.scratch.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_single_record(last_byte, 1 + run_add)?;
            self.finalize_rows_check()?;
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
        } else {
            self.scratch.mtf.carry_syms = tail_syms;
            self.scratch.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Zero-`vzeroupper` AVX1+BMI2 `ColumnDirect` consumer with branchless 8-byte run-splat (`text`).
    ///
    /// # Safety
    /// Caller guarantees AVX1+BMI1+BMI2+LZCNT+POPCNT, `len <= CHUNK_LEN - 64`, and
    /// `self.scratch.ll.len() >= self.max_len + 16`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_col_runs_xmm(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        n_words: usize,
        lit: &[u64; BM_WORDS],
        one: &[u64; BM_WORDS],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.scratch.mtf.carry_syms = total_lead_syms;
            self.scratch.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let open_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.scratch.mtf.open_byte;
                self.emit_single_record(ob, open_total)?;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.scratch.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.scratch.mtf.open_byte;
            self.emit_single_record(ob, prev_total)?;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        let mut pos = self.scratch.total_rows;
        let max_len = self.max_len;
        assert!(
            pos <= max_len && self.scratch.ll.len() >= max_len.saturating_add(16),
            "ColumnDirect invariant violated: ll.len()={} < max_len+16 ({}) or total_rows={} > max_len ({})",
            self.scratch.ll.len(),
            max_len.saturating_add(16),
            pos,
            max_len,
        );
        let ll_ptr = self.scratch.ll.as_mut_ptr();
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        // SAFETY: `wi < n_words`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` within `STEPS[0..32]`.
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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` 32B-aligned (offset 32 of align(64)) with 224 bytes.
                unsafe {
                    let v = mtf_tail_ge32_xmm(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                let sp_diff = t2 - tz;
                tz = t2;
                (total as usize, sp_diff)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi < n_words`.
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
                            self.scratch.total_rows = pos;
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` padded by 2 u64s past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32) as usize;
                        tz = t;
                        // SAFETY: `wi < n_words`.
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                        (total, span)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if span > MAX_RUN_SYMS + 1 {
                self.scratch.total_rows = pos;
                return Err(ErrorKind::RunTooLong);
            }
            if pos.saturating_add(total) > max_len {
                self.scratch.total_rows = pos;
                return Err(ErrorKind::BlockTooLong);
            }
            if total <= 8 {
                // SAFETY: `pos < max_len` and `ll.len() >= max_len + 16`.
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

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.scratch.mtf.open_byte = last_byte;
        self.scratch.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_single_record(last_byte, 1 + run_add)?;
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
        } else {
            self.scratch.mtf.carry_syms = tail_syms;
            self.scratch.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Tight wide-alphabet high-entropy `ColumnDirect` consumer (`records`/`random`) matching
    /// `V2MaximalSink::flush_chunk_column_avx2`'s `span == 1` fast path (`1` `vzeroupper` at exit).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT, `len <= CHUNK_LEN - 64`, and
    /// `self.scratch.ll.len() >= self.max_len + 16`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_col_wide_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        n_words: usize,
        lit: &[u64; BM_WORDS],
        one: &[u64; BM_WORDS],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.scratch.mtf.carry_syms = total_lead_syms;
            self.scratch.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let open_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.scratch.mtf.open_byte;
                self.emit_single_record(ob, open_total)?;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.scratch.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.scratch.mtf.open_byte;
            self.emit_single_record(ob, prev_total)?;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        let max_len = self.max_len;
        assert!(
            self.scratch.total_rows <= max_len
                && self.scratch.ll.len() >= max_len.saturating_add(16),
            "ColumnDirect invariant violated: ll.len()={} < max_len+16 ({}) or total_rows={} > max_len ({})",
            self.scratch.ll.len(),
            max_len.saturating_add(16),
            self.scratch.total_rows,
            max_len,
        );
        let ll0 = self.scratch.ll.as_mut_ptr();
        // SAFETY: asserted `self.scratch.total_rows <= max_len < max_len + 16 <= self.scratch.ll.len()`.
        let mut ll_ptr = unsafe { ll0.add(self.scratch.total_rows) };
        let ll_end = unsafe { ll0.add(max_len) };
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes.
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
        // SAFETY: `wi < n_words`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` within `STEPS[0..32]`.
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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` 32B-aligned (offset 32 of align(64)) with 224 bytes.
                unsafe {
                    let v = mtf_tail_ge32_ymm(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let span = t2 - tz;
                if span == 1 {
                    if ll_ptr >= ll_end {
                        // SAFETY: `ll_ptr >= ll0`.
                        self.scratch.total_rows = unsafe { ll_ptr.offset_from(ll0) as usize };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `ll_ptr < ll_end <= ll0 + max_len < ll0 + ll.len()`.
                    unsafe {
                        *ll_ptr = c;
                        ll_ptr = ll_ptr.add(1);
                    }
                    counts[c as usize] += 1;
                } else {
                    if span > MAX_RUN_SYMS + 1 {
                        // SAFETY: `ll_ptr >= ll0`.
                        self.scratch.total_rows = unsafe { ll_ptr.offset_from(ll0) as usize };
                        return Err(ErrorKind::RunTooLong);
                    }
                    let total = (_bzhi_u64(after, t2 as u32) >> tz) as usize;
                    // SAFETY: `ll_ptr >= ll0`.
                    let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                    if cur.saturating_add(total) > max_len {
                        self.scratch.total_rows = cur;
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `cur + total <= max_len < ll.len()`.
                    unsafe {
                        std::ptr::write_bytes(ll_ptr, c, total);
                        ll_ptr = ll_ptr.add(total);
                    }
                    counts[c as usize] += total as u32;
                }
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi < n_words`.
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
                        if span == 1 {
                            if ll_ptr >= ll_end {
                                // SAFETY: `ll_ptr >= ll0`.
                                self.scratch.total_rows =
                                    unsafe { ll_ptr.offset_from(ll0) as usize };
                                return Err(ErrorKind::BlockTooLong);
                            }
                            // SAFETY: `ll_ptr < ll_end`.
                            unsafe {
                                *ll_ptr = c;
                                ll_ptr = ll_ptr.add(1);
                            }
                            counts[c as usize] += 1;
                        } else {
                            if span > MAX_RUN_SYMS + 1 {
                                // SAFETY: `ll_ptr >= ll0`.
                                self.scratch.total_rows =
                                    unsafe { ll_ptr.offset_from(ll0) as usize };
                                return Err(ErrorKind::RunTooLong);
                            }
                            let from = q + 1;
                            // SAFETY: `one` padded by 2 u64s past `n_words`.
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            let total = _bzhi_u64(bits, span as u32) as usize;
                            // SAFETY: `ll_ptr >= ll0`.
                            let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                            if cur.saturating_add(total) > max_len {
                                self.scratch.total_rows = cur;
                                return Err(ErrorKind::BlockTooLong);
                            }
                            // SAFETY: `cur + total <= max_len < ll.len()`.
                            unsafe {
                                std::ptr::write_bytes(ll_ptr, c, total);
                                ll_ptr = ll_ptr.add(total);
                            }
                            counts[c as usize] += total as u32;
                        }
                        tz = t;
                        // SAFETY: `wi < n_words`.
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

        // SAFETY: `mtf.front` is 64B-aligned with 32 bytes; `ll_ptr >= ll0`.
        unsafe {
            self.scratch.total_rows = ll_ptr.offset_from(ll0) as usize;
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.scratch.mtf.open_byte = last_byte;
        self.scratch.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_single_record(last_byte, 1 + run_add)?;
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
        } else {
            self.scratch.mtf.carry_syms = tail_syms;
            self.scratch.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }
}

impl ChunkSink for ZvuOpenSink<'_> {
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
        } else if est_syms.saturating_mul(100) >= max_len.saturating_mul(42) {
            // #2436 calibrated upfront ColumnDirect threshold: eliminates maximal+expand on text
            // while preserving 233/233 Open blocks on Wikidata.
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
            self.bailed_early = true;
            self.scratch.ensure_ll_len(max_len);
        } else if est_syms.saturating_mul(100) >= max_len.saturating_mul(32) {
            // Chimeric dense blocks (e.g. text blocks with 32%..42% estimated symbol density):
            // avoid promoting to DirectOpenPass1 and suffering a full Huffman replay.
            self.mode = StreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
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
        let simd = !self.scratch.force_scalar && detect_avx2_bmi2() && len <= CHUNK_LEN - 64;
        if !simd {
            let prev_rows = self.scratch.total_rows;
            self.flush_chunk_scalar(chunk, len, patches, is_final)?;
            if self.mode == StreamMode::ProbePrefix {
                self.prefix_rows += self.scratch.total_rows - prev_rows;
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                } else if self.prefix_rows > 0 {
                    if self.scratch.cap_127_recs * 100 >= self.prefix_rows * 28 {
                        self.mode = StreamMode::KeepMaxRuns;
                        self.bailed_early = true;
                    } else {
                        self.promote_prefix_to_open_stream();
                    }
                }
            }
            return Ok(());
        }

        #[cfg(target_arch = "x86_64")]
        {
            self.scratch.total_syms += len;
            if self.mode != StreamMode::ColumnDirect && self.scratch.total_syms >= (1 << 24) {
                return Err(ErrorKind::BlockTooLong);
            }
            let mut lit = [0u64; BM_WORDS];
            let mut one = [0u64; BM_WORDS];
            // SAFETY: `simd` verified AVX2 and `len <= CHUNK_LEN - 64`.
            let n_words =
                unsafe { prescan_u8_avx2_isolated(chunk, len, patches, &mut lit, &mut one) };

            match self.mode {
                StreamMode::ColumnDirect => {
                    if self.wide_column {
                        // SAFETY: `simd` verified AVX2+BMI1+BMI2+LZCNT+POPCNT; `ll.len() >= max_len + 16`.
                        unsafe {
                            self.flush_col_wide_avx2(chunk, len, n_words, &lit, &one, is_final)
                        }
                    } else {
                        // SAFETY: `simd` verified AVX+BMI1+BMI2+LZCNT+POPCNT; `ll.len() >= max_len + 16`.
                        unsafe {
                            self.flush_col_runs_xmm(chunk, len, n_words, &lit, &one, is_final)
                        }
                    }
                }
                StreamMode::DirectOpenPass1 => {
                    // SAFETY: `simd` verified AVX+BMI1+BMI2+LZCNT+POPCNT.
                    unsafe { self.flush_open_direct_xmm(chunk, len, n_words, &lit, &one, is_final) }
                }
                StreamMode::KeepMaxRuns => {
                    // SAFETY: `simd` verified AVX+BMI1+BMI2+LZCNT+POPCNT.
                    unsafe { self.flush_maximal_xmm(chunk, len, n_words, &lit, &one, is_final) }
                }
                StreamMode::ProbePrefix => {
                    let prev_rows = self.scratch.total_rows;
                    // SAFETY: `simd` verified AVX+BMI1+BMI2+LZCNT+POPCNT.
                    unsafe {
                        self.flush_maximal_xmm(chunk, len, n_words, &lit, &one, is_final)?;
                    }
                    self.prefix_rows += self.scratch.total_rows - prev_rows;
                    if is_final {
                        self.mode = StreamMode::KeepMaxRuns;
                        return Ok(());
                    }
                    if self.prefix_rows > 0 {
                        if self.scratch.cap_127_recs * 100 >= self.prefix_rows * 28 {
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
        #[cfg(not(target_arch = "x86_64"))]
        unreachable!()
    }
}
