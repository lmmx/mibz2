#![deny(unsafe_op_in_unsafe_fn)]
//! Guard-Clean Direct AVX2-MTF -> Forward `Slot4` (`GuardCleanDirectSlot4Sink`) and
//! Diagnostic Repaired Direct AVX2-MTF -> `OpenLF` (`RepairedDirectOpenLfSink`).
//!
//! Eliminates all four `#2392` `C3` regressions:
//! 1. **Deferred `OutQ16` init + `WorkerHot` backing:** `FwdStreamPass` is never constructed for
//!    `ColumnDirect` blocks (`records`, `random`, `text`, dense Wikidata), and `WorkerHot` keeps
//!    one L2-hot persistent `outq_buf` per worker (`0` per-block `memset`, `0` cold-slot `out`
//!    touches on `pattern` and parallel slots).
//! 2. **`V2MaximalSink` `ColumnDirect` delegation:** All non-Open blocks (`est_syms >= 0.32 *
//!    max_len` or non-injective) delegate directly to `fused_scan_mtf::fused_mtf::V2MaximalSink`,
//!    removing `#2392`'s per-literal `ll_len >= max_len` regression (`records`/`random`/`text`).
//! 3. **Exact point-of-no-return chimeric bailout (`mathematically_impossible_open`):** Never
//!    falsely demotes non-stationary Open Wikidata blocks on `chunk 0`.
//! 4. **Zero-Replay `OutQ16 -> L` Linear Merge (`reconstruct_ll_and_finish`):** Chimeric bailouts
//!    reconstruct `ll[0..pos]` in-place in `O(pos)` safe Rust (`0 B` extra heap, `0` Huffman
//!    replays).
//!
//! Safety: The only `unsafe` blocks are the verbatim `#2392`/`#2404`-repaired AVX2 `STEPS[32]`
//! MTF loops, tested bit-for-bit against the 100% safe scalar fallback. Every safe
//! `flush_chunk` reaches them only through `DirectMtfScratch::avx2_entry_ok`, which enforces
//! all of their entry preconditions for any input the trait accepts: runtime
//! `AVX2+BMI1+BMI2+LZCNT+POPCNT` detection (the flag is private and can only be cleared),
//! `len <= CHUNK_LEN - 64`, and every patch `< len`. Chunk loads are unaligned, since a
//! `&[u8; CHUNK_LEN]` guarantees only byte alignment; the remaining aligned accesses touch
//! `MtfCore` and `STEPS`, whose layouts are fixed here (`tests/b5_safe_entry.rs`).

use crate::open_core::{
    mathematically_impossible_open, DirectLfPass, FwdStreamDone, FwdStreamParts, FwdStreamPass,
    OpenLfDiagKernel, LIMIT,
};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::V2MaximalSink;
use mibz2::ErrorKind;

const CAP_127: u32 = 127;
const MAX_RUN_SYMS: usize = 21;
const BM_WORDS: usize = 68;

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

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn mtf_second_avx2(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: Caller guarantees AVX2, `tail` is 32B-aligned with 224 initialized bytes, `t < 224`.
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
    // SAFETY: Caller guarantees AVX2 and `len <= AVX2_MAX_LEN` (`avx2_entry_ok`).
    let (v0, v_not1) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi8(!1u8 as i8)) };
    let ptr = chunk.as_ptr();
    let n_words = len.div_ceil(64);
    let mut wi = 0usize;
    while wi < n_words {
        // SAFETY: `wi < n_words = ceil(len / 64)` and `len <= AVX2_MAX_LEN = CHUNK_LEN - 64`,
        // so `wi * 64 + 64 <= CHUNK_LEN` bytes of `chunk` are read. A `&[u8; CHUNK_LEN]` is
        // only byte-aligned, so the loads are unaligned (flag 2026-12-03-dense-pool-chunk-alignment).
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
        let w = idx >> 6;
        let b = 1u64 << (idx & 63);
        lit[w] |= b;
        one[w] |= b;
    }
    n_words
}

#[inline(always)]
fn extract_bits_u64(one: &[u64; BM_WORDS], start: usize, count: usize) -> u64 {
    if count == 0 {
        return 0;
    }
    let w = start >> 6;
    let b = start & 63;
    let mut v = one[w] >> b;
    if b + count > 64 {
        v |= one[w + 1] << (64 - b);
    }
    v & ((1u64 << count) - 1)
}

#[inline(always)]
fn check_injective(seq_to_unseq: &[u8; 256], n_in_use: usize) -> bool {
    let mut seen = [0u64; 4];
    for &b in &seq_to_unseq[..n_in_use.min(256)] {
        let word = (b >> 6) as usize;
        let bit = 1u64 << (b & 63);
        if (seen[word] & bit) != 0 {
            return false;
        }
        seen[word] |= bit;
    }
    true
}

#[repr(C, align(64))]
#[derive(Clone)]
pub struct MtfCore {
    front: [u8; 32],
    tail: [u8; 224],
    open_byte: u8,
    has_open: bool,
    carry_syms: usize,
    carry_bits: u64,
    big_rows: u64,
}

// The aligned SSE/AVX2 loads and stores on `front` (16B) and `tail` (32B rows) rely on this
// layout: `front` at offset 0 and `tail` at offset 32 of a 64-byte-aligned `repr(C)` struct.
const _: () = {
    assert!(std::mem::align_of::<MtfCore>() == 64);
    assert!(std::mem::offset_of!(MtfCore, front) == 0);
    assert!(std::mem::offset_of!(MtfCore, tail) == 32);
};

impl Default for MtfCore {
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

impl MtfCore {
    #[inline]
    pub fn reset(&mut self, seq_to_unseq: &[u8; 256]) {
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
            let b = self.front[nn];
            self.front.copy_within(0..nn, 1);
            self.front[0] = b;
            b
        } else {
            let t = nn - 32;
            let b = self.tail[t];
            let spill = self.front[31];
            self.tail.copy_within(0..t, 1);
            self.tail[0] = spill;
            self.front.copy_within(0..31, 1);
            self.front[0] = b;
            b
        }
    }
}

pub struct DirectMtfScratch {
    pub mtf: MtfCore,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub cap_127_recs: usize,
    /// Set only from runtime CPU detection; safe code can clear it (`disable_avx2`) but never
    /// set it, because every AVX2 kernel relies on it for its target features.
    use_avx2: bool,
}

/// Largest `len` the AVX2 prescan accepts: it reads `ceil(len / 64) * 64` bytes of the chunk.
const AVX2_MAX_LEN: usize = CHUNK_LEN - 64;

impl Default for DirectMtfScratch {
    fn default() -> Self {
        Self {
            mtf: MtfCore::default(),
            ll: Vec::new(),
            counts: [0; 256],
            total_rows: 0,
            cap_127_recs: 0,
            use_avx2: detect_avx2_bmi2(),
        }
    }
}

impl DirectMtfScratch {
    /// Whether the AVX2/BMI1/BMI2/LZCNT/POPCNT kernels were detected and remain enabled.
    #[inline]
    pub fn use_avx2(&self) -> bool {
        self.use_avx2
    }

    /// Route every later flush to the scalar kernels.
    #[inline]
    pub fn disable_avx2(&mut self) {
        self.use_avx2 = false;
    }

    /// The safe-entry preconditions of every AVX2 kernel in this module, checked at each
    /// dispatch from a safe `flush_chunk`: the CPU features were detected, the prescan stays
    /// inside the chunk (`len <= AVX2_MAX_LEN`), and every patch lies inside `chunk[..len]`
    /// (a patch past `len` would add a literal the kernels' `len`-sized reservations do not
    /// cover). Any other input takes the scalar kernel, the reference for malformed input.
    #[inline]
    fn avx2_entry_ok(&self, len: usize, patches: &[u16]) -> bool {
        self.use_avx2 && len <= AVX2_MAX_LEN && patches.iter().all(|&p| usize::from(p) < len)
    }

    #[inline]
    pub fn reset_block(&mut self, seq_to_unseq: &[u8; 256]) {
        self.mtf.reset(seq_to_unseq);
        self.ll.clear();
        self.counts = [0; 256];
        self.total_rows = 0;
        self.cap_127_recs = 0;
    }

    #[inline(always)]
    fn emit_column_run(&mut self, b: u8, count: u64, max_len: usize) -> Result<(), ErrorKind> {
        if count > max_len as u64 || self.ll.len() + count as usize > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let add = count as usize;
        let cur = self.ll.len();
        self.ll.resize(cur + add, b);
        self.counts[usize::from(b)] += add as u32;
        Ok(())
    }

    /// 100% safe scalar column tail flush (used ONLY on the rare chimeric tail after a mid-block
    /// `OutQ16 -> L` bailout, or when `force_scalar` is set for differential verification).
    /// All initial `ColumnDirect` blocks (`records`, `random`, `text`, dense Wikidata) delegate
    /// directly to `V2MaximalSink` and never call this function.
    fn flush_chunk_column_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
        max_len: usize,
    ) -> Result<(), ErrorKind> {
        let mut patch_i = 0usize;
        for (i, &sym_raw) in chunk[..len].iter().enumerate() {
            let is_patch = patch_i < patches.len() && patches[patch_i] as usize == i;
            if is_patch {
                patch_i += 1;
            }
            let sym = if is_patch { 256usize } else { sym_raw as usize };
            if sym < 2 {
                if self.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                if sym == 1 {
                    self.mtf.carry_bits |= 1u64 << self.mtf.carry_syms;
                }
                self.mtf.carry_syms += 1;
            } else {
                let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
                let prev_total = if self.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let b = self.mtf.open_byte;
                    self.emit_column_run(b, prev_total, max_len)?;
                }
                self.mtf.carry_syms = 0;
                self.mtf.carry_bits = 0;
                let b = self.mtf.step_scalar(sym - 1);
                self.mtf.open_byte = b;
                self.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
            let open_total = if self.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if open_total > 0 {
                let b = self.mtf.open_byte;
                self.emit_column_run(b, open_total, max_len)?;
            }
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
            self.total_rows = self.ll.len();
        }
        Ok(())
    }

    /// AVX2 column tail flush for rare mid-block chimeric bailout tails (verbatim `#2404`-repaired
    /// loop with `#![deny(unsafe_op_in_unsafe_fn)]`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_column_avx2_tail(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
        max_len: usize,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller checked `avx2_entry_ok(len, patches)`.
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
        let total_lead_syms = self.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.mtf.carry_bits | (extract_bits_u64(&one, 0, q_lead) << self.mtf.carry_syms);

        let Some(first_pos) = first_lit else {
            self.mtf.carry_syms = total_lead_syms;
            self.mtf.carry_bits = lead_bits;
            if is_final {
                let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
                let open_total = if self.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if open_total > 0 {
                    let b = self.mtf.open_byte;
                    self.emit_column_run(b, open_total, max_len)?;
                }
                self.total_rows = self.ll.len();
                self.mtf.carry_syms = 0;
                self.mtf.carry_bits = 0;
            }
            return Ok(());
        };

        let run_add = lead_bits + (1u64 << total_lead_syms) - 1;
        let prev_total = if self.mtf.has_open {
            1 + run_add
        } else {
            run_add
        };
        if prev_total > 0 {
            let b = self.mtf.open_byte;
            self.emit_column_run(b, prev_total, max_len)?;
        }
        self.mtf.carry_syms = 0;
        self.mtf.carry_bits = 0;

        // Saturating: a safe caller can set `max_len` near `usize::MAX` (public `RepairedDirectOpenLfSink`
        // fields); a wrapped floor would let the `ll_len + add <= max_len` checks admit writes past
        // the allocation. Saturated, `ensure_capacity` either guarantees `max_len + 16` or panics.
        fused_scan_mtf::ensure_capacity(&mut self.ll, max_len.saturating_add(16));

        let ll_vec = &mut self.ll;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;

        // SAFETY: `mtf.front` is 64B-aligned 32B.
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
        let ll0 = ll_vec.as_mut_ptr();
        let mut ll_len = ll_vec.len();

        let last_word = n_words - 1;
        let mut tz = first_pos & 63;
        let mut after = one[wi] >> 1;
        // SAFETY: `wi < n_words`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32`, `STEPS` has 32 64B-aligned entries.
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let cc = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned 224 B (`MtfCore` layout asserts).
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span, next_tz, next_wi_changed) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                (total, t2 - tz, t2, false)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < n_words`.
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
                            // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`.
                            unsafe { ll_vec.set_len(ll_len) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` has 2 slack zero words past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        (total, span, t, true)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if span > MAX_RUN_SYMS + 1 {
                // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`.
                unsafe { ll_vec.set_len(ll_len) };
                return Err(ErrorKind::RunTooLong);
            }
            if total == 1 {
                if ll_len >= max_len {
                    // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`.
                    unsafe { ll_vec.set_len(ll_len) };
                    return Err(ErrorKind::BlockTooLong);
                }
                // SAFETY: `ll_len < max_len < ll_vec.capacity()`.
                unsafe { *ll0.add(ll_len) = c };
                ll_len += 1;
                counts[usize::from(c)] += 1;
            } else {
                let add = total as usize;
                if total > max_len as u64 || ll_len + add > max_len {
                    // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`.
                    unsafe { ll_vec.set_len(ll_len) };
                    return Err(ErrorKind::BlockTooLong);
                }
                // SAFETY: `ll_len + add <= max_len < ll_vec.capacity()`.
                unsafe { std::ptr::write_bytes(ll0.add(ll_len), c, add) };
                ll_len += add;
                counts[usize::from(c)] += add as u32;
            }

            tz = next_tz;
            if next_wi_changed {
                // SAFETY: `wi <= last_word < n_words`.
                unsafe {
                    after = *onep.add(wi) >> 1;
                    spw = sp.add(wi * 64);
                }
            }
        }

        // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`, all written.
        unsafe { ll_vec.set_len(ll_len) };
        // SAFETY: `mtf.front` is 64B-aligned 32B.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        mtf.open_byte = last_byte;
        mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_column_run(last_byte, 1 + run_add, max_len)?;
            self.total_rows = self.ll.len();
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
        } else {
            mtf.carry_syms = tail_syms;
            mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    #[inline]
    fn flush_chunk_column_tail(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
        max_len: usize,
        force_scalar: bool,
    ) -> Result<(), ErrorKind> {
        #[cfg(target_arch = "x86_64")]
        if !force_scalar && self.avx2_entry_ok(len, patches) {
            // SAFETY: `avx2_entry_ok`: CPU features detected, `len <= AVX2_MAX_LEN`, patches `< len`.
            return unsafe {
                self.flush_chunk_column_avx2_tail(chunk, len, patches, is_final, max_len)
            };
        }
        let _ = force_scalar;
        self.flush_chunk_column_scalar(chunk, len, patches, is_final, max_len)
    }
}

// ============================================================================
// 1. GuardCleanDirectSlot4Sink
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardSlot4Mode {
    /// Delegated 100% to `V2MaximalSink` (`0` OutQ16 init, `0` per-literal check!).
    ColumnV2,
    /// Direct AVX2-MTF -> Forward `Slot4 OutQ16` (`WorkerHot` persistent backing).
    DirectSlot4,
    /// Mid-block chimeric bailout reconstructed in-place via `OutQ16 -> L` (`0` Huffman replays).
    ColumnChimeric,
}

#[allow(clippy::large_enum_variant)]
pub enum GuardSlot4Finished {
    Slot4Ready {
        done: FwdStreamDone,
        total_rows: usize,
        cap_127_recs: usize,
    },
    /// Column is in `v2.ll` / `v2.counts`.
    ColumnV2Ready { total_rows: usize },
    /// Column is in `scratch.ll` / `scratch.counts` (from zero-replay chimeric bailout).
    ColumnChimericReady { total_rows: usize },
}

pub struct GuardCleanDirectSlot4Sink<'a> {
    pub scratch: &'a mut DirectMtfScratch,
    pub v2: &'a mut V2MaximalSink,
    parts: Option<FwdStreamParts<'a>>,
    pass: Option<FwdStreamPass<'a>>,
    orig_ptr: u32,
    max_len: usize,
    mode: GuardSlot4Mode,
    force_scalar: bool,
}

impl<'a> GuardCleanDirectSlot4Sink<'a> {
    pub fn new(
        scratch: &'a mut DirectMtfScratch,
        v2: &'a mut V2MaximalSink,
        parts: FwdStreamParts<'a>,
        orig_ptr: u32,
        force_scalar: bool,
    ) -> Self {
        Self {
            scratch,
            v2,
            parts: Some(parts),
            pass: None,
            orig_ptr,
            max_len: 0,
            mode: GuardSlot4Mode::ColumnV2,
            force_scalar,
        }
    }

    pub fn finish(mut self) -> GuardSlot4Finished {
        match self.mode {
            GuardSlot4Mode::DirectSlot4 => {
                let done = self.pass.take().expect("pass present").finish();
                GuardSlot4Finished::Slot4Ready {
                    done,
                    total_rows: self.scratch.total_rows,
                    cap_127_recs: self.scratch.cap_127_recs,
                }
            }
            GuardSlot4Mode::ColumnV2 => GuardSlot4Finished::ColumnV2Ready {
                total_rows: self.v2.total_rows,
            },
            GuardSlot4Mode::ColumnChimeric => GuardSlot4Finished::ColumnChimericReady {
                total_rows: self.scratch.total_rows,
            },
        }
    }

    #[cold]
    #[inline(never)]
    fn emit_slot4_slow(
        pass: &mut FwdStreamPass<'_>,
        big_rows: &mut u64,
        extra_cap127: &mut usize,
        max_len: u64,
        c: u8,
        total: u64,
        span: usize,
    ) -> Result<(), ErrorKind> {
        if span > MAX_RUN_SYMS + 1 {
            return Err(ErrorKind::RunTooLong);
        }
        if total > CAP_127 as u64 {
            *big_rows += total;
            if *big_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            *extra_cap127 += (total as usize - 1) / CAP_127 as usize;
        }
        if total > max_len || u64::from(pass.pos) + total > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        pass.push_run_direct(c, total as u32);
        Ok(())
    }

    fn flush_chunk_slot4_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        let pass = self.pass.as_mut().expect("pass present");
        let max_len = self.max_len as u64;
        let mut patch_i = 0usize;
        let mut extra_cap127 = 0usize;
        let mut runs_added = 0usize;

        for (i, &sym_raw) in chunk[..len].iter().enumerate() {
            let is_patch = patch_i < patches.len() && patches[patch_i] as usize == i;
            if is_patch {
                patch_i += 1;
            }
            let sym = if is_patch { 256usize } else { sym_raw as usize };
            if sym < 2 {
                if self.scratch.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                if sym == 1 {
                    self.scratch.mtf.carry_bits |= 1u64 << self.scratch.mtf.carry_syms;
                }
                self.scratch.mtf.carry_syms += 1;
            } else {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let prev_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    let span = self.scratch.mtf.carry_syms + 1;
                    if prev_total <= LIMIT as u64 {
                        pass.push_thin_direct_hot::<false>(b, prev_total as u32);
                    } else {
                        Self::emit_slot4_slow(
                            pass,
                            &mut self.scratch.mtf.big_rows,
                            &mut extra_cap127,
                            max_len,
                            b,
                            prev_total,
                            span,
                        )?;
                    }
                    runs_added += 1;
                }
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                let b = self.scratch.mtf.step_scalar(sym - 1);
                self.scratch.mtf.open_byte = b;
                self.scratch.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let open_total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if open_total > 0 {
                let b = self.scratch.mtf.open_byte;
                let span = self.scratch.mtf.carry_syms + 1;
                Self::emit_slot4_slow(
                    pass,
                    &mut self.scratch.mtf.big_rows,
                    &mut extra_cap127,
                    max_len,
                    b,
                    open_total,
                    span,
                )?;
                runs_added += 1;
            }
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
            if pass.pos as usize > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            self.scratch.total_rows = pass.pos as usize;
        }
        self.scratch.cap_127_recs += runs_added + extra_cap127;
        Ok(())
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_slot4_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller checked `avx2_entry_ok(len, patches)`.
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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(&one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let max_len = self.max_len as u64;
        let pass = self.pass.as_mut().expect("pass present");
        let mut extra_cap127 = 0usize;
        let mut runs_added = 0usize;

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
                if open_total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    Self::emit_slot4_slow(
                        pass,
                        &mut self.scratch.mtf.big_rows,
                        &mut extra_cap127,
                        max_len,
                        b,
                        open_total,
                        total_lead_syms + 1,
                    )?;
                    runs_added += 1;
                }
                self.scratch.cap_127_recs += runs_added + extra_cap127;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                if pass.pos as usize > self.max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                self.scratch.total_rows = pass.pos as usize;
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
            let b = self.scratch.mtf.open_byte;
            Self::emit_slot4_slow(
                pass,
                &mut self.scratch.mtf.big_rows,
                &mut extra_cap127,
                max_len,
                b,
                prev_total,
                total_lead_syms + 1,
            )?;
            runs_added += 1;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        let mtf = &mut self.scratch.mtf;
        let mut big_rows = mtf.big_rows;

        // SAFETY: `mtf.front` is 64B-aligned 32B.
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
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32`, `STEPS` has 32 64B-aligned entries.
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let cc = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned 224 B (`MtfCore` layout asserts).
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span, next_tz, wi_changed) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                (total, t2 - tz, t2, false)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < n_words`.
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
                        // SAFETY: `one` has 2 slack zero words past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        (total, span, t, true)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if total <= LIMIT as u64 {
                pass.push_thin_direct_hot::<false>(c, total as u32);
                runs_added += 1;
            } else {
                Self::emit_slot4_slow(
                    pass,
                    &mut big_rows,
                    &mut extra_cap127,
                    max_len,
                    c,
                    total,
                    span,
                )?;
                runs_added += 1;
            }

            tz = next_tz;
            if wi_changed {
                // SAFETY: `wi <= last_word < n_words`.
                unsafe {
                    after = *onep.add(wi) >> 1;
                    spw = sp.add(wi * 64);
                }
            }
        }

        mtf.big_rows = big_rows;
        // SAFETY: `mtf.front` is 64B-aligned 32B.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        mtf.open_byte = last_byte;
        mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            Self::emit_slot4_slow(
                pass,
                &mut mtf.big_rows,
                &mut extra_cap127,
                max_len,
                last_byte,
                1 + run_add,
                tail_syms + 1,
            )?;
            runs_added += 1;
            if pass.pos as usize > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            self.scratch.total_rows = pass.pos as usize;
            mtf.carry_syms = 0;
            mtf.carry_bits = 0;
        } else {
            mtf.carry_syms = tail_syms;
            mtf.carry_bits = tail_bits;
        }
        self.scratch.cap_127_recs += runs_added + extra_cap127;
        Ok(())
    }

    fn check_and_bail_chimeric(&mut self, is_final: bool) -> Result<(), ErrorKind> {
        let Some(pass) = self.pass.as_ref() else {
            return Ok(());
        };
        if pass.pos as usize > self.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        if is_final {
            return Ok(());
        }
        if mathematically_impossible_open(self.scratch.cap_127_recs, pass.m, pass.ns, self.max_len)
        {
            let pass = self.pass.take().expect("pass present");
            pass.reconstruct_ll_and_finish(&mut self.scratch.ll, &mut self.scratch.counts);
            self.mode = GuardSlot4Mode::ColumnChimeric;
        }
        Ok(())
    }
}

impl ChunkSink for GuardCleanDirectSlot4Sink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.max_len = max_len;
        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            // Delegate 100% to `V2MaximalSink` (`ForceColumn`): zero `FwdStreamPass` init,
            // zero `OutQ16` touch, zero per-literal `ll_len >= max_len` regression!
            self.mode = GuardSlot4Mode::ColumnV2;
            self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        } else {
            self.scratch.reset_block(seq_to_unseq);
            let parts = self.parts.take().expect("parts present");
            let cap_strips = max_len / 17 + 2;
            // Set `OutQ16` limit to `max_len` so `over` never drops entries before
            // `mathematically_impossible_open` triggers exact zero-replay `OutQ16 -> L`!
            self.pass = Some(FwdStreamPass::new(
                parts,
                self.orig_ptr,
                max_len as u32,
                cap_strips,
            ));
            self.mode = GuardSlot4Mode::DirectSlot4;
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
            GuardSlot4Mode::ColumnV2 => self.v2.flush_chunk(chunk, len, patches, is_final),
            GuardSlot4Mode::ColumnChimeric => self.scratch.flush_chunk_column_tail(
                chunk,
                len,
                patches,
                is_final,
                self.max_len,
                self.force_scalar,
            ),
            GuardSlot4Mode::DirectSlot4 => {
                #[cfg(target_arch = "x86_64")]
                if !self.force_scalar && self.scratch.avx2_entry_ok(len, patches) {
                    // SAFETY: `avx2_entry_ok`: CPU features detected, `len <= AVX2_MAX_LEN`, patches `< len`.
                    unsafe { self.flush_chunk_slot4_avx2(chunk, len, patches, is_final)? };
                } else {
                    self.flush_chunk_slot4_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.flush_chunk_slot4_scalar(chunk, len, patches, is_final)?;

                self.check_and_bail_chimeric(is_final)
            }
        }
    }
}

// ============================================================================
// 2. RepairedDirectOpenLfSink (D1_lf_repaired diagnostic arm)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairedLfMode {
    ColumnV2,
    DirectOpenLf,
    ColumnChimeric,
}

#[allow(clippy::large_enum_variant)]
pub enum RepairedLfFinished {
    OpenLfReady {
        pass: DirectLfPass,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnV2Ready {
        total_rows: usize,
    },
    ColumnChimericReady {
        total_rows: usize,
    },
}

pub struct RepairedDirectOpenLfSink<'a> {
    pub scratch: &'a mut DirectMtfScratch,
    pub v2: &'a mut V2MaximalSink,
    pub lf: &'a mut OpenLfDiagKernel,
    pub pass: DirectLfPass,
    pub orig_ptr: u32,
    pub max_len: usize,
    pub mode: RepairedLfMode,
    pub force_scalar: bool,
}

impl<'a> RepairedDirectOpenLfSink<'a> {
    pub fn new(
        scratch: &'a mut DirectMtfScratch,
        v2: &'a mut V2MaximalSink,
        lf: &'a mut OpenLfDiagKernel,
        orig_ptr: u32,
        force_scalar: bool,
    ) -> Self {
        Self {
            scratch,
            v2,
            lf,
            pass: DirectLfPass::default(),
            orig_ptr,
            max_len: 0,
            mode: RepairedLfMode::ColumnV2,
            force_scalar,
        }
    }

    pub fn finish(self) -> RepairedLfFinished {
        match self.mode {
            RepairedLfMode::DirectOpenLf => RepairedLfFinished::OpenLfReady {
                pass: self.pass,
                total_rows: self.scratch.total_rows,
                cap_127_recs: self.scratch.cap_127_recs,
            },
            RepairedLfMode::ColumnV2 => RepairedLfFinished::ColumnV2Ready {
                total_rows: self.v2.total_rows,
            },
            RepairedLfMode::ColumnChimeric => RepairedLfFinished::ColumnChimericReady {
                total_rows: self.scratch.total_rows,
            },
        }
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn emit_openlf_slow(
        pass: &mut DirectLfPass,
        thin_runs: &mut Vec<u16>,
        edges: &mut Vec<u32>,
        big_rows: &mut u64,
        extra_cap127: &mut usize,
        p: u32,
        max_len: u64,
        c: u8,
        total: u64,
        span: usize,
    ) -> Result<(), ErrorKind> {
        if span > MAX_RUN_SYMS + 1 {
            return Err(ErrorKind::RunTooLong);
        }
        if total > CAP_127 as u64 {
            *big_rows += total;
            if *big_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            *extra_cap127 += (total as usize - 1) / CAP_127 as usize;
        }
        if total > max_len || u64::from(pass.pos) + total > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let w = total as u32;
        let pos = pass.pos;
        let cap_strips = (max_len as usize) / 17 + 2;
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                pass.mark = pass.m + (p - pos);
            }
            pass.thin[usize::from(c)] += w;
            pass.m += w;
            thin_runs.push((u16::from(c) << 8) | (w as u16));
        } else if p.wrapping_sub(pos) >= w {
            OpenLfDiagKernel::push_thick_strip(pass, edges, cap_strips, c, pos, w);
        } else {
            let end = pos + w;
            if pos < p {
                OpenLfDiagKernel::push_thick_strip(pass, edges, cap_strips, c, pos, p - pos);
            }
            pass.mark = pass.m;
            pass.thin[usize::from(c)] += 1;
            pass.m += 1;
            thin_runs.push((u16::from(c) << 8) | 1);
            if p + 1 < end {
                OpenLfDiagKernel::push_thick_strip(pass, edges, cap_strips, c, p + 1, end - p - 1);
            }
        }
        pass.pos = pos + w;
        Ok(())
    }

    fn flush_chunk_openlf_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        let mut patch_i = 0usize;
        let max_len = self.max_len as u64;
        let p = self.orig_ptr;
        let mut extra_cap127 = 0usize;
        let mut runs_added = 0usize;
        for (i, &sym_raw) in chunk[..len].iter().enumerate() {
            let is_patch = patch_i < patches.len() && patches[patch_i] as usize == i;
            if is_patch {
                patch_i += 1;
            }
            let sym = if is_patch { 256usize } else { sym_raw as usize };
            if sym < 2 {
                if self.scratch.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                if sym == 1 {
                    self.scratch.mtf.carry_bits |= 1u64 << self.scratch.mtf.carry_syms;
                }
                self.scratch.mtf.carry_syms += 1;
            } else {
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let prev_total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if prev_total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    let span = self.scratch.mtf.carry_syms + 1;
                    Self::emit_openlf_slow(
                        &mut self.pass,
                        &mut self.lf.u16_buf,
                        &mut self.lf.edges,
                        &mut self.scratch.mtf.big_rows,
                        &mut extra_cap127,
                        p,
                        max_len,
                        b,
                        prev_total,
                        span,
                    )?;
                    runs_added += 1;
                }
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                let b = self.scratch.mtf.step_scalar(sym - 1);
                self.scratch.mtf.open_byte = b;
                self.scratch.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let open_total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if open_total > 0 {
                let b = self.scratch.mtf.open_byte;
                let span = self.scratch.mtf.carry_syms + 1;
                Self::emit_openlf_slow(
                    &mut self.pass,
                    &mut self.lf.u16_buf,
                    &mut self.lf.edges,
                    &mut self.scratch.mtf.big_rows,
                    &mut extra_cap127,
                    p,
                    max_len,
                    b,
                    open_total,
                    span,
                )?;
                runs_added += 1;
            }
            self.scratch.mtf.carry_syms = 0;
            self.scratch.mtf.carry_bits = 0;
            if self.pass.pos as usize > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            self.scratch.total_rows = self.pass.pos as usize;
        }
        self.scratch.cap_127_recs += runs_added + extra_cap127;
        Ok(())
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_openlf_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        // SAFETY: Caller checked `avx2_entry_ok(len, patches)`.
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
        let total_lead_syms = self.scratch.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits = self.scratch.mtf.carry_bits
            | (extract_bits_u64(&one, 0, q_lead) << self.scratch.mtf.carry_syms);

        let max_len = self.max_len as u64;
        let p = self.orig_ptr;
        let mut extra_cap127 = 0usize;
        let mut runs_added = 0usize;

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
                if open_total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    Self::emit_openlf_slow(
                        &mut self.pass,
                        &mut self.lf.u16_buf,
                        &mut self.lf.edges,
                        &mut self.scratch.mtf.big_rows,
                        &mut extra_cap127,
                        p,
                        max_len,
                        b,
                        open_total,
                        total_lead_syms + 1,
                    )?;
                    runs_added += 1;
                }
                self.scratch.cap_127_recs += runs_added + extra_cap127;
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                if self.pass.pos as usize > self.max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                self.scratch.total_rows = self.pass.pos as usize;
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
            let b = self.scratch.mtf.open_byte;
            Self::emit_openlf_slow(
                &mut self.pass,
                &mut self.lf.u16_buf,
                &mut self.lf.edges,
                &mut self.scratch.mtf.big_rows,
                &mut extra_cap127,
                p,
                max_len,
                b,
                prev_total,
                total_lead_syms + 1,
            )?;
            runs_added += 1;
        }
        self.scratch.mtf.carry_syms = 0;
        self.scratch.mtf.carry_bits = 0;

        let need_cap = self.lf.u16_buf.len() + len + 4;
        if self.lf.u16_buf.capacity() < need_cap {
            let step_cap = (need_cap + 16_383) & !16_383;
            let add = step_cap - self.lf.u16_buf.len();
            self.lf.u16_buf.reserve_exact(add);
        }

        let mtf = &mut self.scratch.mtf;
        let mut big_rows = mtf.big_rows;
        let pass = &mut self.pass;
        let thin_runs = &mut self.lf.u16_buf;
        let edges = &mut self.lf.edges;

        // SAFETY: `mtf.front` is 64B-aligned 32B.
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

        let mut tr_len = thin_runs.len();
        let tr_ptr = thin_runs.as_mut_ptr();

        let last_byte: u8;
        let last_pos: usize;

        loop {
            // SAFETY: `wi * 64 + tz < len <= CHUNK_LEN`.
            let nn = unsafe { (*spw.add(tz)).wrapping_sub(1) as usize };
            if nn < 32 {
                // SAFETY: `nn < 32`, `STEPS` has 32 64B-aligned entries.
                unsafe {
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let cc = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                // SAFETY: `nn - 32 < 224`, `tail_ptr` is 32B-aligned 224 B (`MtfCore` layout asserts).
                unsafe {
                    let v = mtf_second_avx2(tail_ptr, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
            }
            let c = _mm_cvtsi128_si32(f0) as u8;

            let (total, span, next_tz, wi_changed) = if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                (total, t2 - tz, t2, false)
            } else {
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last_word {
                        break None;
                    }
                    wi += 1;
                    // SAFETY: `wi <= last_word < n_words`.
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
                            // SAFETY: `tr_len <= thin_runs.capacity()`.
                            unsafe { thin_runs.set_len(tr_len) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` has 2 slack zero words past `n_words`.
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        (total, span, t, true)
                    }
                    None => {
                        last_byte = c;
                        last_pos = q;
                        break;
                    }
                }
            };

            if total <= LIMIT as u64 {
                let ww = total as u32;
                let pos = pass.pos;
                if p.wrapping_sub(pos) < ww {
                    pass.mark = pass.m + (p - pos);
                }
                pass.thin[usize::from(c)] += ww;
                pass.m += ww;
                pass.pos = pos + ww;
                // SAFETY: `tr_len < thin_runs.capacity()` (reserved `len + 4` ahead).
                unsafe { *tr_ptr.add(tr_len) = (u16::from(c) << 8) | (ww as u16) };
                tr_len += 1;
                runs_added += 1;
            } else {
                // SAFETY: `tr_len <= thin_runs.capacity()`.
                unsafe { thin_runs.set_len(tr_len) };
                Self::emit_openlf_slow(
                    pass,
                    thin_runs,
                    edges,
                    &mut big_rows,
                    &mut extra_cap127,
                    p,
                    max_len,
                    c,
                    total,
                    span,
                )?;
                tr_len = thin_runs.len();
                runs_added += 1;
            }

            tz = next_tz;
            if wi_changed {
                // SAFETY: `wi <= last_word < n_words`.
                unsafe {
                    after = *onep.add(wi) >> 1;
                    spw = sp.add(wi * 64);
                }
            }
        }

        // SAFETY: `tr_len <= thin_runs.capacity()`.
        unsafe { thin_runs.set_len(tr_len) };
        mtf.big_rows = big_rows;
        // SAFETY: `mtf.front` is 64B-aligned 32B.
        unsafe {
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        mtf.open_byte = last_byte;
        mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            Self::emit_openlf_slow(
                pass,
                thin_runs,
                edges,
                &mut mtf.big_rows,
                &mut extra_cap127,
                p,
                max_len,
                last_byte,
                1 + run_add,
                tail_syms + 1,
            )?;
            runs_added += 1;
            if pass.pos as usize > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            self.scratch.total_rows = pass.pos as usize;
            mtf.carry_syms = 0;
            mtf.carry_bits = 0;
        } else {
            mtf.carry_syms = tail_syms;
            mtf.carry_bits = tail_bits;
        }
        self.scratch.cap_127_recs += runs_added + extra_cap127;
        Ok(())
    }

    fn check_and_bail_chimeric(&mut self, is_final: bool) -> Result<(), ErrorKind> {
        if self.pass.pos as usize > self.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        if is_final || self.mode != RepairedLfMode::DirectOpenLf {
            return Ok(());
        }
        // Exact point-of-no-return bailout: NO `chunk0_dense` non-stationary false demotion!
        if mathematically_impossible_open(
            self.scratch.cap_127_recs,
            self.pass.m,
            self.pass.ns,
            self.max_len,
        ) {
            OpenLfDiagKernel::reconstruct_ll_prefix(
                &self.pass,
                &self.lf.u16_buf,
                &self.lf.edges,
                &mut self.scratch.ll,
                &mut self.scratch.counts,
            );
            self.mode = RepairedLfMode::ColumnChimeric;
        }
        Ok(())
    }
}

impl ChunkSink for RepairedDirectOpenLfSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.max_len = max_len;
        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            self.mode = RepairedLfMode::ColumnV2;
            self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        } else {
            self.scratch.reset_block(seq_to_unseq);
            self.pass = DirectLfPass::default();
            self.lf.u16_buf.clear();
            self.mode = RepairedLfMode::DirectOpenLf;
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
            RepairedLfMode::ColumnV2 => self.v2.flush_chunk(chunk, len, patches, is_final),
            RepairedLfMode::ColumnChimeric => self.scratch.flush_chunk_column_tail(
                chunk,
                len,
                patches,
                is_final,
                self.max_len,
                self.force_scalar,
            ),
            RepairedLfMode::DirectOpenLf => {
                #[cfg(target_arch = "x86_64")]
                if !self.force_scalar && self.scratch.avx2_entry_ok(len, patches) {
                    // SAFETY: `avx2_entry_ok`: CPU features detected, `len <= AVX2_MAX_LEN`, patches `< len`.
                    unsafe { self.flush_chunk_openlf_avx2(chunk, len, patches, is_final)? };
                } else {
                    self.flush_chunk_openlf_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.flush_chunk_openlf_scalar(chunk, len, patches, is_final)?;

                self.check_and_bail_chimeric(is_final)
            }
        }
    }
}
