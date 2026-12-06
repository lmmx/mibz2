#![deny(unsafe_op_in_unsafe_fn)]
//! Direct AVX2 `STEPS[32]` MTF -> `Slot4 OutQ16` fusion (`DirectOpenSink`) with:
//! - Zero `maximal: Vec<u32>` intermediate buffer on Open-streamed blocks (`M3`);
//! - Combined `fast_rem` countdown (`min(epoch_rem, mark_rem)`) folding thin/epoch/mark/CAP
//!   checks into one fast-path guard plus two 128-bit XMM iota stores directly into `out`
//!   (zero dirty YMM registers in the hot loop);
//! - AVX2 Chunk-0 probe + zero-replay `ColumnDirect` `text`/`runs` bailout (`28%` Chunk-0 gate,
//!   `32%` header `n_sel` gate);
//! - 100% safe portable scalar twin (`flush_chunk_direct_scalar` / `flush_chunk_column_scalar` /
//!   `flush_chunk_maximal_scalar`) for B5 differential verification against AVX2.

use crate::open_core::outq::{FOLD_C_BYTES, FOLD_OFFSET_MASK, OVF_BIT};
use crate::open_core::{OpenConfig, StreamParts, StreamPass, StreamPassDone};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use mibz2::ErrorKind;

const CAP: u32 = 127;
const MAX_RUN_SYMS: usize = 21;
const BM_WORDS: usize = 68;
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
pub fn detect_avx2_bmi2() -> bool {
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

/// # Safety
/// Caller guarantees AVX2, `tail` is 64-byte aligned with 224 initialized bytes, and `t < 224`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[cold]
#[inline(never)]
unsafe fn mtf_second_avx2(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    debug_assert!(t < 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    // SAFETY: Caller guarantees `tail` points to 224 aligned initialized bytes and `t < 224`.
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

/// # Safety
/// Caller guarantees AVX2 and `len <= CHUNK_LEN - 64` (so `ceil(len/64)*64 <= CHUNK_LEN`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn prescan_u8_avx2(
    chunk: &[u8; CHUNK_LEN],
    len: usize,
    patches: &[u16],
    lit: &mut [u64; BM_WORDS],
    one: &mut [u64; BM_WORDS],
) -> usize {
    use std::arch::x86_64::*;
    let v0 = _mm256_setzero_si256();
    let v_not1 = _mm256_set1_epi8(!1u8 as i8);
    let ptr = chunk.as_ptr();
    let n_words = len.div_ceil(64);
    debug_assert!(n_words * 64 <= CHUNK_LEN && n_words + 1 < BM_WORDS);

    let mut wi = 0usize;
    while wi < n_words {
        // SAFETY: `wi < n_words` and `n_words * 64 <= CHUNK_LEN`, chunk is 64B aligned in caller
        // (using unaligned load for extra safety even if caller stack alignment varies).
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
        if idx < len {
            let w = idx >> 6;
            let b = 1u64 << (idx & 63);
            lit[w] |= b;
            one[w] |= b;
        }
    }
    n_words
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
struct MtfState {
    front: [u8; 32],
    tail: [u8; 224],
    open_byte: u8,
    has_open: bool,
    carry_syms: usize,
    carry_bits: u64,
    big_rows: u64,
}

impl Default for MtfState {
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

impl MtfState {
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
    fn mtf_scalar_step(&mut self, nn: usize) -> u8 {
        if nn < 32 {
            let c = self.front[nn];
            for i in (1..=nn).rev() {
                self.front[i] = self.front[i - 1];
            }
            self.front[0] = c;
            c
        } else {
            let t = nn - 32;
            let c = self.tail[t];
            for i in (1..=t).rev() {
                self.tail[i] = self.tail[i - 1];
            }
            self.tail[0] = self.front[31];
            for i in (1..32).rev() {
                self.front[i] = self.front[i - 1];
            }
            self.front[0] = c;
            c
        }
    }
}

/// Ensure `v.capacity() >= min_cap`.
///
/// `Vec::reserve(additional)` guarantees `capacity >= len + additional`: it is relative to
/// `len`, not to `capacity`. The former `reserve(min_cap - capacity)` therefore left
/// `capacity < min_cap` on reused scratch (`len == 0`, `min_cap / 2 <= capacity < min_cap`, e.g.
/// a level-1 block followed by a level-2 block), and the unchecked `ColumnDirect` writes, which
/// are bounded only by `max_len`, could run past the allocation (flag
/// `2026-12-02-rolling-slab-column-reserve`; same defect as PR #2404).
#[inline]
pub fn ensure_capacity<T>(v: &mut Vec<T>, min_cap: usize) {
    if v.capacity() < min_cap {
        // `len <= capacity < min_cap`, so the subtraction cannot underflow.
        v.reserve(min_cap - v.len());
    }
    assert!(v.capacity() >= min_cap);
}

/// Persistent worker-side scratch for `DirectOpenSink` (reused across blocks).
pub struct DirectMtfScratch {
    mtf: MtfState,
    pub maximal: Vec<u32>,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub total_syms: usize,
    pub cap_127_recs: usize,
    pub max_len: usize,
    pub injective: bool,
    pub use_avx2: bool,
}

impl Default for DirectMtfScratch {
    fn default() -> Self {
        Self::new(false)
    }
}

impl DirectMtfScratch {
    pub fn new(force_scalar: bool) -> Self {
        Self {
            mtf: MtfState::default(),
            maximal: Vec::new(),
            ll: Vec::new(),
            counts: [0; 256],
            total_rows: 0,
            total_syms: 0,
            cap_127_recs: 0,
            max_len: 0,
            injective: true,
            use_avx2: !force_scalar && detect_avx2_bmi2(),
        }
    }

    fn reset_block(&mut self, seq_to_unseq: &[u8; 256], n_in_use: usize, max_len: usize) {
        self.mtf.reset(seq_to_unseq);
        self.maximal.clear();
        self.ll.clear();
        self.counts = [0; 256];
        self.total_rows = 0;
        self.total_syms = 0;
        self.cap_127_recs = 0;
        self.max_len = max_len;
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
    }

    #[inline(always)]
    fn finalize_rows_check(&mut self) -> Result<(), ErrorKind> {
        let sum: u64 = self.counts.iter().map(|&c| u64::from(c)).sum();
        if sum > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = sum as usize;
        Ok(())
    }

    #[inline(always)]
    fn emit_maximal_one(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.mtf.big_rows += total;
            if self.mtf.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            self.cap_127_recs += ((total as usize) - 1) / (CAP as usize) + 1;
        } else {
            self.cap_127_recs += 1;
        }
        self.maximal.push(((c as u32) << 24) | (total as u32));
        self.counts[c as usize] += total as u32;
        Ok(())
    }

    #[inline(always)]
    fn emit_column_one(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > self.max_len as u64 || self.ll.len() + (total as usize) > self.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let cur = self.ll.len();
        self.ll.resize(cur + total as usize, c);
        self.counts[c as usize] += total as u32;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectMode {
    ColumnDirect,
    ProbeChunk0,
    DirectOpenSlot4,
    KeepMaxRuns,
}

#[allow(clippy::large_enum_variant)]
pub enum DirectFinished {
    OpenPassDone(StreamPassDone),
    ColumnReady,
    MaxRunsReady,
}

/// Fused chunk sink: `Huffman -> Direct AVX2 MTF -> Slot4 OutQ16` (zero `maximal: Vec<u32>`)
/// with tightened `0.21` chunk-0 gate and zero-replay `ColumnDirect` `text` bailout.
pub struct DirectOpenSink<'a> {
    pub st: &'a mut DirectMtfScratch,
    parts: Option<StreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    orig_ptr: u32,
    pub mode: DirectMode,
    pub bailed_early: bool,
    pub started_column: bool,
    prefix_rows: usize,
}

impl<'a> DirectOpenSink<'a> {
    pub fn new(
        st: &'a mut DirectMtfScratch,
        parts: StreamParts<'a>,
        orig_ptr: u32,
        cfg: OpenConfig,
    ) -> Self {
        Self {
            st,
            parts: Some(parts),
            pass: None,
            cfg,
            orig_ptr,
            mode: DirectMode::ProbeChunk0,
            bailed_early: false,
            started_column: false,
            prefix_rows: 0,
        }
    }

    pub fn finish(mut self) -> DirectFinished {
        if let Some(pass) = self.pass.take() {
            DirectFinished::OpenPassDone(pass.finish())
        } else if self.mode == DirectMode::ColumnDirect {
            DirectFinished::ColumnReady
        } else {
            DirectFinished::MaxRunsReady
        }
    }

    #[inline(never)]
    fn promote_chunk0_to_direct_open(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.st.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut pass = StreamPass::from_parts(
            parts,
            self.orig_ptr,
            self.st.max_len as u32,
            cap_strips,
            self.cfg,
        );
        for sub in self.st.maximal.chunks(256) {
            pass.push_batch(sub, self.st.injective, None);
        }
        self.st.maximal.clear();
        self.pass = Some(pass);
        self.mode = DirectMode::DirectOpenSlot4;
    }

    #[inline(never)]
    fn bail_chunk0_to_column_direct(&mut self) {
        self.st.ll.clear();
        ensure_capacity(&mut self.st.ll, self.st.max_len);
        for &packed in &self.st.maximal {
            let c = (packed >> 24) as u8;
            let w = (packed & 0x00FF_FFFF) as usize;
            let cur = self.st.ll.len();
            self.st.ll.resize(cur + w, c);
        }
        self.st.maximal.clear();
        self.mode = DirectMode::ColumnDirect;
        self.bailed_early = true;
    }

    /// Emit one carried run directly into `StreamPass` (with `CAP=127` + `big_rows` accounting).
    #[inline(always)]
    fn emit_direct_one(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.st.mtf.big_rows += total;
            if self.st.mtf.big_rows > self.st.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            self.st.cap_127_recs += ((total as usize) - 1) / (CAP as usize) + 1;
        } else {
            self.st.cap_127_recs += 1;
        }
        self.st.counts[c as usize] += total as u32;
        if let Some(pass) = self.pass.as_mut() {
            pass.emit_direct_slow(c, total as u32, self.st.injective);
        }
        Ok(())
    }

    /// 100% safe scalar chunk processor for `ProbeChunk0` / `KeepMaxRuns`.
    fn flush_chunk_maximal_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        for (i, ch_b) in chunk.iter().copied().enumerate().take(len) {
            let is_patch = if pi < patches.len() && patches[pi] as usize == i {
                pi += 1;
                true
            } else {
                false
            };
            let sym = if is_patch { 256u16 } else { u16::from(ch_b) };
            if sym < 2 {
                if self.st.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.st.mtf.carry_bits |= u64::from(sym) << self.st.mtf.carry_syms;
                self.st.mtf.carry_syms += 1;
            } else {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let prev_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let ob = self.st.mtf.open_byte;
                    self.st.emit_maximal_one(ob, prev_total)?;
                }
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
                let c = self.st.mtf.mtf_scalar_step((sym - 1) as usize);
                self.st.mtf.open_byte = c;
                self.st.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
            let open_total = if self.st.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            let ob = self.st.mtf.open_byte;
            self.st.emit_maximal_one(ob, open_total)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        }
        Ok(())
    }

    /// 100% safe scalar chunk processor for `ColumnDirect`.
    fn flush_chunk_column_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        for (i, ch_b) in chunk.iter().copied().enumerate().take(len) {
            let is_patch = if pi < patches.len() && patches[pi] as usize == i {
                pi += 1;
                true
            } else {
                false
            };
            let sym = if is_patch { 256u16 } else { u16::from(ch_b) };
            if sym < 2 {
                if self.st.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.st.mtf.carry_bits |= u64::from(sym) << self.st.mtf.carry_syms;
                self.st.mtf.carry_syms += 1;
            } else {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let prev_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let ob = self.st.mtf.open_byte;
                    self.st.emit_column_one(ob, prev_total)?;
                }
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
                let c = self.st.mtf.mtf_scalar_step((sym - 1) as usize);
                self.st.mtf.open_byte = c;
                self.st.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
            let open_total = if self.st.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            let ob = self.st.mtf.open_byte;
            self.st.emit_column_one(ob, open_total)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        }
        Ok(())
    }

    /// 100% safe scalar twin for `DirectOpenSlot4` (B5 differential reference).
    fn flush_chunk_direct_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut pi = 0usize;
        for (i, ch_b) in chunk.iter().copied().enumerate().take(len) {
            let is_patch = if pi < patches.len() && patches[pi] as usize == i {
                pi += 1;
                true
            } else {
                false
            };
            let sym = if is_patch { 256u16 } else { u16::from(ch_b) };
            if sym < 2 {
                if self.st.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.st.mtf.carry_bits |= u64::from(sym) << self.st.mtf.carry_syms;
                self.st.mtf.carry_syms += 1;
            } else {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let prev_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let ob = self.st.mtf.open_byte;
                    self.emit_direct_one(ob, prev_total)?;
                }
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
                let c = self.st.mtf.mtf_scalar_step((sym - 1) as usize);
                self.st.mtf.open_byte = c;
                self.st.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
            let open_total = if self.st.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            let ob = self.st.mtf.open_byte;
            self.emit_direct_one(ob, open_total)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        }
        Ok(())
    }

    /// AVX2 `ColumnDirect` chunk emitter (zero `maximal`, direct into `st.ll`).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_column_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller guarantees AVX2 and `len <= CHUNK_LEN - 64`.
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
        let total_lead_syms = self.st.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.st.mtf.carry_bits | (extract_bits_u64(&one, 0, q_lead) << self.st.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.st.mtf.carry_syms = total_lead_syms;
            self.st.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let open_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.st.mtf.open_byte;
                self.st.emit_column_one(ob, open_total)?;
                self.st.finalize_rows_check()?;
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.st.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.st.mtf.open_byte;
            self.st.emit_column_one(ob, prev_total)?;
        }
        self.st.mtf.carry_syms = 0;
        self.st.mtf.carry_bits = 0;

        let max_len = self.st.max_len;
        // The raw writes below are bounded only by `max_len`, so they need the absolute floor
        // `ll.capacity() >= max_len` (flag 2026-12-02-rolling-slab-column-reserve).
        ensure_capacity(&mut self.st.ll, max_len);

        let ll = &mut self.st.ll;
        let counts = &mut self.st.counts;
        let mtf = &mut self.st.mtf;

        // SAFETY: `mtf.front` is 64B aligned and 32 bytes long.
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
        // SAFETY: `wi < n_words` and `wi * 64 < CHUNK_LEN`.
        let mut spw = unsafe { sp.add(wi * 64) };
        let ll_base = ll.as_mut_ptr();
        let mut ll_len = ll.len();

        macro_rules! emit_col_inline {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total == 1 {
                    if ll_len >= max_len {
                        // SAFETY: `ll_len <= max_len <= ll.capacity()` and `ll[..ll_len]` initialized.
                        unsafe { ll.set_len(ll_len) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `ll_len < max_len <= ll.capacity()`.
                    unsafe { *ll_base.add(ll_len) = c };
                    ll_len += 1;
                } else {
                    if $span > MAX_RUN_SYMS + 1 {
                        unsafe { ll.set_len(ll_len) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    let t_us = total as usize;
                    if total > max_len as u64 || ll_len + t_us > max_len {
                        unsafe { ll.set_len(ll_len) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: `ll_len + t_us <= max_len <= ll.capacity()`.
                    unsafe { std::ptr::write_bytes(ll_base.add(ll_len), c, t_us) };
                    ll_len += t_us;
                }
                counts[c as usize] += total as u32;
            }};
        }

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` is in bounds of `STEPS: [Step; 32]`, 64B aligned.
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
                // SAFETY: `32 <= nn <= 255`, so `nn - 32 < 224` and `tail_ptr` is 64B-aligned 224B.
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_col_inline!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < BM_WORDS`.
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
                            unsafe { ll.set_len(ll_len) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` has 2 trailing zero words (`n_words + 1 < BM_WORDS`), so
                        // `(from >> 3) + 8 <= BM_WORDS * 8`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_col_inline!(c, total, span);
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

        // SAFETY: `ll[..ll_len]` initialized, `ll_len <= max_len <= ll.capacity()`; `mtf.front` 32B aligned.
        unsafe {
            ll.set_len(ll_len);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.st.mtf.open_byte = last_byte;
        self.st.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            let ob = last_byte;
            self.st.emit_column_one(ob, 1 + run_add)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        } else {
            self.st.mtf.carry_syms = tail_syms;
            self.st.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Direct AVX2 `STEPS[32]` MTF -> `Slot4 OutQ16` fused chunk kernel (`M3`).
    ///
    /// Eliminates `maximal: Vec<u32>` completely: each `(c, w)` run produced by AVX2 MTF is
    /// written directly into `out[slots[c]..slots[c]+32]` via a single 256-bit AVX2 iota store
    /// when `injective && w <= 16 && w < fast_rem && (s & (OVF_BIT | FOLD_OFFSET_MASK)) + (w<<1) <= FOLD_C_BYTES`.
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_direct_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller guarantees AVX2 and `len <= CHUNK_LEN - 64`.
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
        let total_lead_syms = self.st.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.st.mtf.carry_bits | (extract_bits_u64(&one, 0, q_lead) << self.st.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.st.mtf.carry_syms = total_lead_syms;
            self.st.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let open_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.st.mtf.open_byte;
                self.emit_direct_one(ob, open_total)?;
                self.st.finalize_rows_check()?;
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.st.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.st.mtf.open_byte;
            self.emit_direct_one(ob, prev_total)?;
        }
        self.st.mtf.carry_syms = 0;
        self.st.mtf.carry_bits = 0;

        let injective = self.st.injective;
        let pass = self.pass.as_mut().expect("DirectOpenSlot4 requires pass");
        pass.flush_pending_direct(injective);
        let (mut m, mut cur, p_mark, mut runs) = pass.direct_state();
        let compute_fast_rem = |m_v: u32, cur_v: u32| -> u32 {
            let ep_rem = EPOCH - (m_v & (EPOCH - 1));
            let mk_rem = if p_mark >= cur_v {
                p_mark - cur_v
            } else {
                u32::MAX
            };
            ep_rem.min(mk_rem)
        };
        let mut fast_rem = compute_fast_rem(m, cur);

        let counts = &mut self.st.counts;
        let mtf = &mut self.st.mtf;
        let max_len = self.st.max_len as u64;
        let mut big_rows = mtf.big_rows;
        let mut emitted_runs = 0usize;
        let mut extra_cap127 = 0usize;

        // SAFETY: `mtf.front` is 64B aligned and 32 bytes long.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(mtf.front.as_ptr().add(16) as *const __m128i) };
        let tail_ptr = mtf.tail.as_mut_ptr();
        let iota_lo = _mm_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7);
        let iota_hi = _mm_setr_epi16(8, 9, 10, 11, 12, 13, 14, 15);
        let steps = STEPS.as_ptr();
        let sp = chunk.as_ptr();
        let litp = lit.as_ptr();
        let onep = one.as_ptr();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        #[cold]
        #[inline(never)]
        #[allow(clippy::too_many_arguments)]
        fn direct_slow_bridge(
            pass: &mut StreamPass<'_>,
            counts: &mut [u32; 256],
            c: u8,
            total: u64,
            span: usize,
            injective: bool,
            max_len: u64,
            p_mark: u32,
            big_rows: &mut u64,
            extra_cap127: &mut usize,
            m: &mut u32,
            cur: &mut u32,
            runs: &mut usize,
            fast_rem: &mut u32,
        ) -> Result<(), ErrorKind> {
            if total > CAP as u64 {
                if span > MAX_RUN_SYMS + 1 {
                    pass.sync_direct_state(*m, *cur, *runs);
                    return Err(ErrorKind::RunTooLong);
                }
                *big_rows += total;
                if *big_rows > max_len {
                    pass.sync_direct_state(*m, *cur, *runs);
                    return Err(ErrorKind::BlockTooLong);
                }
                *extra_cap127 += (total as usize - 1) / CAP as usize;
            }
            let wt = total as u32;
            counts[usize::from(c)] += wt;
            pass.sync_direct_state(*m, *cur, *runs);
            pass.emit_direct_slow(c, wt, injective);
            let (nm, ncur, _, nruns) = pass.direct_state();
            *m = nm;
            *cur = ncur;
            *runs = nruns;
            let ep_rem = EPOCH - (nm & (EPOCH - 1));
            let mk_rem = if p_mark >= ncur {
                p_mark - ncur
            } else {
                u32::MAX
            };
            *fast_rem = ep_rem.min(mk_rem);
            Ok(())
        }

        macro_rules! emit_direct_inline {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                let a = usize::from(c);
                emitted_runs += 1;
                if injective && total <= 16 && total < u64::from(fast_rem) {
                    let wt = total as u32;
                    let (out_buf, slots) = pass.slot4_raw_buffers();
                    let s = slots[a];
                    let w2 = wt << 1;
                    if (s & (OVF_BIT | FOLD_OFFSET_MASK)) + w2 <= FOLD_C_BYTES {
                        counts[a] += wt;
                        let at = s as usize;
                        debug_assert!(at + 32 <= out_buf.len());
                        // SAFETY:
                        // 1. `s & OVF_BIT == 0` guarantees `tail = s >> 11 < in_out`, so
                        //    `tail * 2048 + 2048 <= out_buf.len()`.
                        // 2. `(s & 0x7FF) + (wt << 1) <= 2016` with `wt >= 1` guarantees
                        //    `(s & 0x7FF) <= 2014`, hence `at + 32 <= tail * 2048 + 2046 <= out_buf.len()`.
                        // 3. Two 128-bit `_mm_storeu_si128` stores write 32 unaligned bytes inside
                        //    `out_buf` with zero dirty YMM state in the hot loop.
                        unsafe {
                            let base = _mm_set1_epi16(m as i16);
                            let dst = out_buf.as_mut_ptr().add(at);
                            _mm_storeu_si128(dst as *mut __m128i, _mm_add_epi16(base, iota_lo));
                            _mm_storeu_si128(
                                dst.add(16) as *mut __m128i,
                                _mm_add_epi16(base, iota_hi),
                            );
                        }
                        slots[a] = s + w2;
                        m += wt;
                        cur += wt;
                        fast_rem -= wt;
                        runs += 1;
                    } else {
                        direct_slow_bridge(
                            pass,
                            counts,
                            c,
                            total,
                            $span,
                            true,
                            max_len,
                            p_mark,
                            &mut big_rows,
                            &mut extra_cap127,
                            &mut m,
                            &mut cur,
                            &mut runs,
                            &mut fast_rem,
                        )?;
                    }
                } else {
                    direct_slow_bridge(
                        pass,
                        counts,
                        c,
                        total,
                        $span,
                        injective,
                        max_len,
                        p_mark,
                        &mut big_rows,
                        &mut extra_cap127,
                        &mut m,
                        &mut cur,
                        &mut runs,
                        &mut fast_rem,
                    )?;
                }
            }};
        }

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` indexes 64B-aligned `STEPS: [Step; 32]`.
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
                // SAFETY: `32 <= nn <= 255`, `nn - 32 < 224`, `tail_ptr` is 64B-aligned 224B.
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_direct_inline!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < BM_WORDS`.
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
                            pass.sync_direct_state(m, cur, runs);
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` has 2 trailing zero words (`n_words + 1 < BM_WORDS`).
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_direct_inline!(c, total, span);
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

        pass.sync_direct_state(m, cur, runs);
        // SAFETY: `mtf.front` is 64B-aligned 32 bytes.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        mtf.big_rows = big_rows;
        self.st.cap_127_recs += emitted_runs + extra_cap127;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.st.mtf.open_byte = last_byte;
        self.st.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_direct_one(last_byte, 1 + run_add)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        } else {
            self.st.mtf.carry_syms = tail_syms;
            self.st.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// AVX2 `STEPS[32]` MTF -> packed `maximal: Vec<u32>` chunk kernel for `ProbeChunk0` and
    /// `KeepMaxRuns` (eliminates scalar MTF overhead on Chunk 0 and small/runt blocks).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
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

        self.st.total_syms += len;
        if self.st.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller guarantees AVX2 and `len <= CHUNK_LEN - 64`.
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
        let total_lead_syms = self.st.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.st.mtf.carry_bits | (extract_bits_u64(&one, 0, q_lead) << self.st.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.st.mtf.carry_syms = total_lead_syms;
            self.st.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = self.st.mtf.carry_bits + (1u64 << self.st.mtf.carry_syms) - 1;
                let open_total = if self.st.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                let ob = self.st.mtf.open_byte;
                self.st.emit_maximal_one(ob, open_total)?;
                self.st.finalize_rows_check()?;
                self.st.mtf.carry_syms = 0;
                self.st.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.st.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let ob = self.st.mtf.open_byte;
            self.st.emit_maximal_one(ob, prev_total)?;
        }
        self.st.mtf.carry_syms = 0;
        self.st.mtf.carry_bits = 0;

        let max_len = self.st.max_len as u64;
        let maximal = &mut self.st.maximal;
        maximal.reserve(len);
        let counts = &mut self.st.counts;
        let mtf = &mut self.st.mtf;
        let mut big_rows = mtf.big_rows;
        let mut emitted_runs = 0usize;
        let mut extra_cap127 = 0usize;

        // SAFETY: `mtf.front` is 64B aligned and 32 bytes long.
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
        // SAFETY: `wi < n_words` and `wi * 64 < CHUNK_LEN`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        macro_rules! emit_max_inline {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                emitted_runs += 1;
                if total > CAP as u64 {
                    if $span > MAX_RUN_SYMS + 1 {
                        return Err(ErrorKind::RunTooLong);
                    }
                    big_rows += total;
                    if big_rows > max_len {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    extra_cap127 += ((total as usize) - 1) / (CAP as usize);
                }
                maximal.push(((c as u32) << 24) | (total as u32));
                counts[usize::from(c)] += total as u32;
            }};
        }

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32` is in bounds of `STEPS: [Step; 32]`, 64B aligned.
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
                // SAFETY: `32 <= nn <= 255`, `nn - 32 < 224`, `tail_ptr` is 64B-aligned 224B.
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_max_inline!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < BM_WORDS`.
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
                        // SAFETY: `one` has 2 trailing zero words (`n_words + 1 < BM_WORDS`).
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_max_inline!(c, total, span);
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

        // SAFETY: `mtf.front` is 64B-aligned 32 bytes.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        mtf.big_rows = big_rows;
        self.st.cap_127_recs += emitted_runs + extra_cap127;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.st.mtf.open_byte = last_byte;
        self.st.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            let ob = last_byte;
            self.st.emit_maximal_one(ob, 1 + run_add)?;
            self.st.finalize_rows_check()?;
            self.st.mtf.carry_syms = 0;
            self.st.mtf.carry_bits = 0;
        } else {
            self.st.mtf.carry_syms = tail_syms;
            self.st.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }
}

impl ChunkSink for DirectOpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.st.reset_block(seq_to_unseq, n_in_use, max_len);
        self.prefix_rows = 0;
        self.bailed_early = false;
        let est_syms = n_sel.saturating_mul(50);
        if max_len > 900_000 || (self.cfg.col_direct_bail && est_syms * 100 >= max_len * 32) {
            self.mode = DirectMode::ColumnDirect;
            self.started_column = true;
        } else if est_syms * 100 >= max_len * 32 {
            self.mode = DirectMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
        } else {
            self.mode = DirectMode::ProbeChunk0;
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
            DirectMode::ColumnDirect => {
                #[cfg(target_arch = "x86_64")]
                if self.st.use_avx2 && len <= CHUNK_LEN - 64 {
                    // SAFETY: `self.st.use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT.
                    return unsafe { self.flush_chunk_column_avx2(chunk, len, patches, is_final) };
                }
                self.flush_chunk_column_scalar(chunk, len, patches, is_final)
            }
            DirectMode::DirectOpenSlot4 => {
                #[cfg(target_arch = "x86_64")]
                if self.st.use_avx2 && len <= CHUNK_LEN - 64 {
                    // SAFETY: `self.st.use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT.
                    return unsafe { self.flush_chunk_direct_avx2(chunk, len, patches, is_final) };
                }
                self.flush_chunk_direct_scalar(chunk, len, patches, is_final)
            }
            DirectMode::KeepMaxRuns => {
                #[cfg(target_arch = "x86_64")]
                if self.st.use_avx2 && len <= CHUNK_LEN - 64 {
                    // SAFETY: `self.st.use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT.
                    return unsafe { self.flush_chunk_maximal_avx2(chunk, len, patches, is_final) };
                }
                self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)
            }
            DirectMode::ProbeChunk0 => {
                let prev_len = self.st.maximal.len();
                #[cfg(target_arch = "x86_64")]
                if self.st.use_avx2 && len <= CHUNK_LEN - 64 {
                    // SAFETY: `self.st.use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT.
                    unsafe { self.flush_chunk_maximal_avx2(chunk, len, patches, is_final)? };
                } else {
                    self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                {
                    self.flush_chunk_maximal_scalar(chunk, len, patches, is_final)?;
                }
                for &packed in &self.st.maximal[prev_len..] {
                    self.prefix_rows += (packed & 0x00FF_FFFF) as usize;
                }
                if is_final {
                    self.mode = DirectMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    // Keep loose 28% threshold on Chunk 0 (first 4 KiB BWT F-prefix has local
                    // density bias; 21% falsely bails 13/15 open_low_rn and 16/16 open_mid_rn).
                    if self.st.cap_127_recs * 100 >= self.prefix_rows * 28 {
                        if self.cfg.col_direct_bail {
                            self.bail_chunk0_to_column_direct();
                        } else {
                            self.mode = DirectMode::KeepMaxRuns;
                            self.bailed_early = true;
                        }
                    } else {
                        self.promote_chunk0_to_direct_open();
                    }
                }
                Ok(())
            }
        }
    }
}
