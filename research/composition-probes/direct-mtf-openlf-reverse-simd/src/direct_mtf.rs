#![deny(unsafe_op_in_unsafe_fn)]
//! Direct chunk-streamed `Huffman -> AVX2 STEPS[32] MTF` fused consumers:
//! 1. **`DirectOpenLfSink` (`direct-avx2-mtf-openlf-thin-runs`):**
//!    Fuses AVX2 `STEPS[32]` MTF directly into thin-only Backward `OpenLF` Pass 1:
//!    - Thin runs (`1 <= w <= 16`): updates L1d-hot `thin[c]` + `m`, writes a single sequential
//!      `((c << 8) | w) as u16` into `OpenLfKernel.u16_buf` (`0 B` `OutQ16`, `0 B` `OutQ16`
//!      `memset`, `0` 256-way scatter).
//!    - Thick strips (`w > 16`): `#[cold]` helper pushes directly into `OpenLfKernel.edges[3*ns..]`
//!      (splitting around `orig_ptr` if needed).
//!    - Non-Open blocks (`est_syms >= 0.32 * max_len` or non-injective `seq_to_unseq`): routes at
//!      bit 0 directly into `ColumnDirect` (zero replay).
//!    - Chimeric dense blocks (`m > 256_000` or `ns > 16_384` mid-block, or final `r/n >= 0.21`):
//!      exact `O(pos)` linear merge (`OpenLfKernel::reconstruct_ll_prefix`) reconstructs `ll` with
//!      **zero Huffman re-decode** and streams any remaining chunks directly into `ll`.
//!    - Includes a 100% safe scalar fallback (`flush_chunk_openlf_scalar`) for non-AVX2 hosts and
//!      bit-exact differential testing (`--verify` / `cargo test`).
//! 2. **`DirectSlot4Sink` (matched Forward `C3_fwd_dmtf_col1rc` control):**
//!    Uses the identical AVX2 `STEPS[32]` MTF loop and `ColumnDirect` early routing, pushing runs
//!    directly into `FwdStreamPass` (`Slot4 OutQ16`), isolating Zero-`OutQ16` Backward `OpenLF`
//!    against Forward `Slot4` on an identical MTF footing.

use crate::open_core::{DirectLfPass, FwdStreamDone, FwdStreamPass, OpenLfKernel, LIMIT};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use mibz2::ErrorKind;

const CAP_127: u32 = 127;
const MAX_RUN_SYMS: usize = 21;
const BM_WORDS: usize = 68;
const DENSE_M_CAP: u32 = 256_000;
const DENSE_STRIPS_CAP: usize = 16_384;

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
    // SAFETY: Caller guarantees AVX2, `tail` is 64-byte aligned, holds 224 initialized bytes, and `t < 224`.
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

/// 2-load 32-byte AVX2 `u8` bitmap prescan directly on the L1d chunk (`len <= 4160`).
///
/// The loads are unaligned (`loadu`); on the decoder's own 64-byte-aligned `AlignedChunk` they
/// issue the same access.
///
/// # Safety
/// Caller guarantees AVX2 and the chunk-entry contract checked by
/// [`fused_scan_mtf::fused_mtf::chunk_entry_in_contract`]: `len <= CHUNK_LEN - 64`, patches
/// strictly increasing and every one `< len`.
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

    // SAFETY: Caller guarantees AVX2.
    let (v0, v_not1) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi8(!1u8 as i8)) };
    let ptr = chunk.as_ptr();
    let n_words = len.div_ceil(64);

    let mut wi = 0usize;
    while wi < n_words {
        // SAFETY: `wi < ceil(len/64)` and `len <= CHUNK_LEN - 64`, so `wi * 64 + 64 <= CHUNK_LEN`;
        // `loadu` has no alignment requirement (`&[u8; CHUNK_LEN]` carries only 1-byte alignment,
        // and a safe caller may pass a chunk at any address; incident 2026-12-06T224500Z-b5f53a).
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
            self.tail.copy_within(0..t, 1);
            self.tail[0] = self.front[31];
            self.front.copy_within(0..31, 1);
            self.front[0] = v;
            v
        }
    }
}

/// Reusable MTF + Column fallback scratch owned by the worker (persists across blocks).
pub struct DirectMtfScratch {
    pub mtf: MtfCore,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub cap_127_recs: usize,
    /// Private: the safe flushes take the `#[target_feature(enable = "avx2,…")]` paths on this
    /// value alone, so it must only ever hold `detect_avx2_bmi2()` (set in `Default`). A public
    /// field let safe code set it on a host without AVX2/BMI2 and execute unsupported
    /// instructions (B5 review of #2737).
    use_avx2: bool,
}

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
    #[inline]
    fn reset_block(&mut self, seq_to_unseq: &[u8; 256]) {
        self.mtf.reset(seq_to_unseq);
        self.ll.clear();
        self.counts = [0; 256];
        self.total_rows = 0;
        self.cap_127_recs = 0;
    }

    #[inline(always)]
    fn emit_column_run(&mut self, c: u8, total: u64, max_len: usize) -> Result<(), ErrorKind> {
        let cur = self.ll.len();
        let add = total as usize;
        let new_len = cur.saturating_add(add);
        if total > max_len as u64 || new_len > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        self.ll.resize(new_len, c);
        self.counts[usize::from(c)] += add as u32;
        Ok(())
    }

    /// Safe scalar column chunk consumer (used on non-AVX2 hosts or differential tests).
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
                self.mtf.carry_bits |= (sym as u64) << self.mtf.carry_syms;
                self.mtf.carry_syms += 1;
            } else {
                let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
                let total = if self.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if total > 0 {
                    let b = self.mtf.open_byte;
                    self.emit_column_run(b, total, max_len)?;
                }
                self.mtf.carry_syms = 0;
                self.mtf.carry_bits = 0;
                let c = self.mtf.mtf_step_scalar(sym - 1);
                self.mtf.open_byte = c;
                self.mtf.has_open = true;
            }
        }
        if is_final {
            let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
            let total = if self.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if total > 0 {
                let b = self.mtf.open_byte;
                self.emit_column_run(b, total, max_len)?;
            }
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
            self.total_rows = self.ll.len();
        }
        Ok(())
    }

    /// AVX2 `STEPS[32]` ColumnDirect chunk consumer (zero `maximal`, direct `ll` writes).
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
        max_len: usize,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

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

        // The unchecked `ll` writes below are bounded by `max_len`; they need this absolute floor.
        // `max_len` comes from the safe `begin_block`, so the floor saturates: an unchecked
        // `max_len + 16` wraps for `max_len > usize::MAX - 16` to a tiny floor, and the
        // `ll_len + add > max_len` bound then admits writes far past the allocation.
        // Saturated, `ensure_capacity` panics (capacity overflow) before any write.
        fused_scan_mtf::ensure_capacity(&mut self.ll, max_len.saturating_add(16));

        let ll_vec = &mut self.ll;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;

        // SAFETY: `mtf.front` is 64-byte aligned and 32 bytes long.
        let mut f0 = unsafe { _mm_load_si128(mtf.front.as_ptr() as *const __m128i) };
        // SAFETY: `mtf.front` is 32 bytes long, offset 16 is 16-byte aligned.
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
        // SAFETY: `wi < n_words` and `n_words * 64 <= CHUNK_LEN`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let ll0 = ll_vec.as_mut_ptr();
        let mut ll_len = ll_vec.len();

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
                // SAFETY: `nn - 32 < 224` (since `nn <= 255`), `tail_ptr` is 64B-aligned 224 B.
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
                            // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`.
                            unsafe { ll_vec.set_len(ll_len) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        // SAFETY: `one` has 2 slack zero words past `n_words`, so reading 8 bytes
                        // at `from >> 3` is always inside `one`.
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

        // SAFETY: `ll_len <= max_len <= ll_vec.capacity()`, and `mtf.front` is 64B-aligned 32B.
        unsafe {
            ll_vec.set_len(ll_len);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.mtf.open_byte = last_byte;
        self.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_column_run(last_byte, 1 + run_add, max_len)?;
            self.total_rows = self.ll.len();
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
        } else {
            self.mtf.carry_syms = tail_syms;
            self.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    fn flush_chunk_column(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
        max_len: usize,
    ) -> Result<(), ErrorKind> {
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 {
            // SAFETY: `self.use_avx2` verified AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
            return unsafe { self.flush_chunk_column_avx2(chunk, len, patches, is_final, max_len) };
        }
        self.flush_chunk_column_scalar(chunk, len, patches, is_final, max_len)
    }
}

// ============================================================================
// 1. DirectOpenLfSink: Chunk-Streamed AVX2 MTF -> Thin-Only OpenLF Pass 1
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectLfMode {
    DirectOpenLf,
    ColumnDirect,
    ColumnChimeric,
}

#[allow(clippy::large_enum_variant)]
pub enum DirectLfFinished {
    OpenLfReady {
        pass: DirectLfPass,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnReady {
        total_rows: usize,
        bailed_chimeric: bool,
    },
}

pub struct DirectOpenLfSink<'a> {
    pub scratch: &'a mut DirectMtfScratch,
    pub lf: &'a mut OpenLfKernel,
    pub pass: DirectLfPass,
    pub orig_ptr: u32,
    pub max_len: usize,
    pub mode: DirectLfMode,
    pub chunk_idx: usize,
    pub force_scalar: bool,
}

impl<'a> DirectOpenLfSink<'a> {
    pub fn new(scratch: &'a mut DirectMtfScratch, lf: &'a mut OpenLfKernel, orig_ptr: u32) -> Self {
        Self {
            scratch,
            lf,
            pass: DirectLfPass::default(),
            orig_ptr,
            max_len: 0,
            mode: DirectLfMode::DirectOpenLf,
            chunk_idx: 0,
            force_scalar: false,
        }
    }

    pub fn finish(self) -> DirectLfFinished {
        match self.mode {
            DirectLfMode::DirectOpenLf => DirectLfFinished::OpenLfReady {
                pass: self.pass,
                total_rows: self.pass.pos as usize,
                cap_127_recs: self.scratch.cap_127_recs,
            },
            DirectLfMode::ColumnDirect => DirectLfFinished::ColumnReady {
                total_rows: self.scratch.total_rows,
                bailed_chimeric: false,
            },
            DirectLfMode::ColumnChimeric => DirectLfFinished::ColumnReady {
                total_rows: self.scratch.total_rows,
                bailed_chimeric: true,
            },
        }
    }

    /// Cold helper handling thick strips (`w > 16`), run-too-long / block-too-long checks,
    /// `cap_127_recs` overflow accounting, and `orig_ptr` splitting inside thick strips.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn emit_run_slow(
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
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                pass.mark = pass.m + (p - pos);
            }
            pass.thin[usize::from(c)] += w;
            pass.m += w;
            thin_runs.push((u16::from(c) << 8) | (w as u16));
        } else if p.wrapping_sub(pos) >= w {
            OpenLfKernel::push_thick_strip(pass, edges, DENSE_STRIPS_CAP + 8192, c, pos, w);
        } else {
            let end = pos + w;
            if pos < p {
                OpenLfKernel::push_thick_strip(
                    pass,
                    edges,
                    DENSE_STRIPS_CAP + 8192,
                    c,
                    pos,
                    p - pos,
                );
            }
            pass.mark = pass.m;
            pass.thin[usize::from(c)] += 1;
            pass.m += 1;
            thin_runs.push((u16::from(c) << 8) | 1);
            if p + 1 < end {
                OpenLfKernel::push_thick_strip(
                    pass,
                    edges,
                    DENSE_STRIPS_CAP + 8192,
                    c,
                    p + 1,
                    end - p - 1,
                );
            }
        }
        pass.pos = pos + w;
        Ok(())
    }

    fn check_and_bail_chimeric(&mut self, is_final: bool) -> Result<(), ErrorKind> {
        if self.pass.pos as usize > self.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        if is_final || self.mode != DirectLfMode::DirectOpenLf {
            return Ok(());
        }
        let over_cap = self.pass.m > DENSE_M_CAP || self.pass.ns > DENSE_STRIPS_CAP;
        let chunk0_dense = self.chunk_idx == 0
            && self.pass.pos >= 8_192
            && self.scratch.cap_127_recs * 100 >= (self.pass.pos as usize) * 28;
        if over_cap || chunk0_dense {
            OpenLfKernel::reconstruct_ll_prefix(
                &self.pass,
                &self.lf.u16_buf,
                &self.lf.edges,
                &mut self.scratch.ll,
                &mut self.scratch.counts,
            );
            self.mode = DirectLfMode::ColumnChimeric;
        }
        Ok(())
    }

    /// 100% safe scalar Direct-MTF -> OpenLF Pass 1 (used on non-AVX2 hosts and differential tests).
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
                self.scratch.mtf.carry_bits |= (sym as u64) << self.scratch.mtf.carry_syms;
                self.scratch.mtf.carry_syms += 1;
            } else {
                let span = self.scratch.mtf.carry_syms + 1;
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    Self::emit_run_slow(
                        &mut self.pass,
                        &mut self.lf.u16_buf,
                        &mut self.lf.edges,
                        &mut self.scratch.mtf.big_rows,
                        &mut extra_cap127,
                        p,
                        max_len,
                        b,
                        total,
                        span,
                    )?;
                    runs_added += 1;
                }
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                let c = self.scratch.mtf.mtf_step_scalar(sym - 1);
                self.scratch.mtf.open_byte = c;
                self.scratch.mtf.has_open = true;
            }
        }

        if is_final {
            let span = self.scratch.mtf.carry_syms + 1;
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if total > 0 {
                let b = self.scratch.mtf.open_byte;
                Self::emit_run_slow(
                    &mut self.pass,
                    &mut self.lf.u16_buf,
                    &mut self.lf.edges,
                    &mut self.scratch.mtf.big_rows,
                    &mut extra_cap127,
                    p,
                    max_len,
                    b,
                    total,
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

    /// Hot AVX2 `STEPS[32]` MTF -> thin-only `OpenLF` Pass 1.
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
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
                    Self::emit_run_slow(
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
            Self::emit_run_slow(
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

        // Grow `u16_buf` in bounded 32 KiB-element steps (`reserve_exact`) to avoid 2x Vec
        // doubling overshoot (`508.9 KiB` -> `~300 KiB` on `open_mid_rn`).
        if self.lf.u16_buf.capacity() - self.lf.u16_buf.len() < len + 4 {
            let cur_len = self.lf.u16_buf.len();
            let need = cur_len + len + 4;
            let target = ((need + 16_383) & !16_383).max(16_384);
            self.lf.u16_buf.reserve_exact(target - cur_len);
        }

        let thin_vec = &mut self.lf.u16_buf;
        let edges = &mut self.lf.edges;
        let pass = &mut self.pass;
        let mtf = &mut self.scratch.mtf;
        let mut big_rows = mtf.big_rows;

        // SAFETY: `mtf.front` is 64-byte aligned, 32 bytes long.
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
        // SAFETY: `wi < n_words` and `n_words * 64 <= CHUNK_LEN`.
        let mut spw = unsafe { sp.add(wi * 64) };

        let mut thin_len = thin_vec.len();
        let mut thin_ptr = thin_vec.as_mut_ptr();
        let mut pos = pass.pos;
        let mut m = pass.m;
        let mut mark = pass.mark;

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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` is 64B-aligned 224 B.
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
                            pass.pos = pos;
                            pass.m = m;
                            pass.mark = mark;
                            // SAFETY: `thin_len <= thin_vec.capacity()`.
                            unsafe { thin_vec.set_len(thin_len) };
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
                let rw = total as u32;
                if p.wrapping_sub(pos) < rw {
                    mark = m + (p - pos);
                }
                pass.thin[usize::from(c)] += rw;
                m += rw;
                pos += rw;
                // SAFETY: We reserved `len + 4` entries in `thin_vec` before the loop, and each
                // loop iteration corresponds to a distinct literal in `chunk[..len]`.
                unsafe {
                    *thin_ptr.add(thin_len) = (u16::from(c) << 8) | (rw as u16);
                }
                thin_len += 1;
                runs_added += 1;
            } else {
                pass.pos = pos;
                pass.m = m;
                pass.mark = mark;
                // SAFETY: `thin_len <= thin_vec.capacity()`.
                unsafe { thin_vec.set_len(thin_len) };
                Self::emit_run_slow(
                    pass,
                    thin_vec,
                    edges,
                    &mut big_rows,
                    &mut extra_cap127,
                    p,
                    max_len,
                    c,
                    total,
                    span,
                )?;
                runs_added += 1;
                pos = pass.pos;
                m = pass.m;
                mark = pass.mark;
                thin_len = thin_vec.len();
                // Re-ensure spare capacity after potential slow push (if `p` split a thick strip).
                if thin_vec.capacity() - thin_len < len {
                    let need = thin_len + len;
                    let target = ((need + 16_383) & !16_383).max(16_384);
                    thin_vec.reserve_exact(target - thin_len);
                }
                thin_ptr = thin_vec.as_mut_ptr();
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

        pass.pos = pos;
        pass.m = m;
        pass.mark = mark;
        mtf.big_rows = big_rows;
        // SAFETY: `thin_len <= thin_vec.capacity()`, and `mtf.front` is 64B-aligned 32B.
        unsafe {
            thin_vec.set_len(thin_len);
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
            Self::emit_run_slow(
                pass,
                thin_vec,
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
}

impl ChunkSink for DirectOpenLfSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.scratch.reset_block(seq_to_unseq);
        self.pass = DirectLfPass::default();
        self.lf.u16_buf.clear();
        self.max_len = max_len;
        self.chunk_idx = 0;

        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            self.mode = DirectLfMode::ColumnDirect;
        } else {
            self.mode = DirectLfMode::DirectOpenLf;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        // Every unchecked path below (the AVX2 prescan and the raw-pointer flushes) relies on the
        // chunk-entry contract; the safe entry enforces it (RULES B5, as #2643 for fused-scan-mtf).
        assert!(
            fused_scan_mtf::fused_mtf::chunk_entry_in_contract(len, patches),
            "flush_chunk: len {len} or patches outside the chunk contract"
        );
        match self.mode {
            DirectLfMode::ColumnDirect | DirectLfMode::ColumnChimeric => {
                if self.force_scalar {
                    self.scratch.flush_chunk_column_scalar(
                        chunk,
                        len,
                        patches,
                        is_final,
                        self.max_len,
                    )
                } else {
                    self.scratch
                        .flush_chunk_column(chunk, len, patches, is_final, self.max_len)
                }
            }
            DirectLfMode::DirectOpenLf => {
                #[cfg(target_arch = "x86_64")]
                if self.scratch.use_avx2 && !self.force_scalar {
                    // SAFETY: `use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
                    unsafe { self.flush_chunk_openlf_avx2(chunk, len, patches, is_final)? };
                } else {
                    self.flush_chunk_openlf_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.flush_chunk_openlf_scalar(chunk, len, patches, is_final)?;

                self.check_and_bail_chimeric(is_final)?;
                self.chunk_idx += 1;
                Ok(())
            }
        }
    }
}

// ============================================================================
// 2. DirectSlot4Sink: Matched Forward AVX2 MTF -> Slot4 OutQ16 Control (`C3`)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectSlot4Mode {
    DirectSlot4,
    ColumnDirect,
}

#[allow(clippy::large_enum_variant)]
pub enum DirectSlot4Finished {
    Slot4Ready {
        done: FwdStreamDone,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnReady {
        total_rows: usize,
    },
}

pub struct DirectSlot4Sink<'a> {
    pub scratch: &'a mut DirectMtfScratch,
    pub pass: Option<FwdStreamPass<'a>>,
    pub max_len: usize,
    pub mode: DirectSlot4Mode,
}

impl<'a> DirectSlot4Sink<'a> {
    pub fn new(scratch: &'a mut DirectMtfScratch, pass: FwdStreamPass<'a>) -> Self {
        Self {
            scratch,
            pass: Some(pass),
            max_len: 0,
            mode: DirectSlot4Mode::DirectSlot4,
        }
    }

    pub fn finish(mut self) -> DirectSlot4Finished {
        match self.mode {
            DirectSlot4Mode::DirectSlot4 => {
                let done = self.pass.take().expect("pass present").finish();
                DirectSlot4Finished::Slot4Ready {
                    done,
                    total_rows: self.scratch.total_rows,
                    cap_127_recs: self.scratch.cap_127_recs,
                }
            }
            DirectSlot4Mode::ColumnDirect => DirectSlot4Finished::ColumnReady {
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
                self.scratch.mtf.carry_bits |= (sym as u64) << self.scratch.mtf.carry_syms;
                self.scratch.mtf.carry_syms += 1;
            } else {
                let span = self.scratch.mtf.carry_syms + 1;
                let run_add =
                    self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
                let total = if self.scratch.mtf.has_open {
                    1 + run_add
                } else {
                    run_add
                };
                if total > 0 {
                    let b = self.scratch.mtf.open_byte;
                    Self::emit_slot4_slow(
                        pass,
                        &mut self.scratch.mtf.big_rows,
                        &mut extra_cap127,
                        max_len,
                        b,
                        total,
                        span,
                    )?;
                    runs_added += 1;
                }
                self.scratch.mtf.carry_syms = 0;
                self.scratch.mtf.carry_bits = 0;
                let c = self.scratch.mtf.mtf_step_scalar(sym - 1);
                self.scratch.mtf.open_byte = c;
                self.scratch.mtf.has_open = true;
            }
        }
        if is_final {
            let span = self.scratch.mtf.carry_syms + 1;
            let run_add = self.scratch.mtf.carry_bits + (1u64 << self.scratch.mtf.carry_syms) - 1;
            let total = if self.scratch.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if total > 0 {
                let b = self.scratch.mtf.open_byte;
                Self::emit_slot4_slow(
                    pass,
                    &mut self.scratch.mtf.big_rows,
                    &mut extra_cap127,
                    max_len,
                    b,
                    total,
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

    /// Hot AVX2 `STEPS[32]` MTF -> Forward `Slot4 OutQ16` (matched `C3` control).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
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
                // SAFETY: `nn - 32 < 224`, `tail_ptr` is 64B-aligned 224 B.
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
                pass.push_run_direct(c, total as u32);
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
}

impl ChunkSink for DirectSlot4Sink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.scratch.reset_block(seq_to_unseq);
        self.max_len = max_len;
        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            self.mode = DirectSlot4Mode::ColumnDirect;
        } else {
            self.mode = DirectSlot4Mode::DirectSlot4;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        // Every unchecked path below (the AVX2 prescan and the raw-pointer flushes) relies on the
        // chunk-entry contract; the safe entry enforces it (RULES B5, as #2643 for fused-scan-mtf).
        assert!(
            fused_scan_mtf::fused_mtf::chunk_entry_in_contract(len, patches),
            "flush_chunk: len {len} or patches outside the chunk contract"
        );
        match self.mode {
            DirectSlot4Mode::ColumnDirect => {
                self.scratch
                    .flush_chunk_column(chunk, len, patches, is_final, self.max_len)
            }
            DirectSlot4Mode::DirectSlot4 => {
                #[cfg(target_arch = "x86_64")]
                if self.scratch.use_avx2 {
                    // SAFETY: `use_avx2` checked AVX2+BMI1+BMI2+LZCNT+POPCNT and `len <= CHUNK_LEN - 64`.
                    unsafe { self.flush_chunk_slot4_avx2(chunk, len, patches, is_final)? };
                } else {
                    self.flush_chunk_slot4_scalar(chunk, len, patches, is_final)?;
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.flush_chunk_slot4_scalar(chunk, len, patches, is_final)?;
                if let Some(pass) = self.pass.as_ref() {
                    if pass.pos as usize > self.max_len {
                        return Err(ErrorKind::BlockTooLong);
                    }
                }
                Ok(())
            }
        }
    }
}

/// Regression for the AVX2 column flush's `ll` capacity floor (decoder-composition--probe-ll-capacity-floor-wrap).
///
/// `ChunkSink::begin_block` is safe and takes any `max_len`; a `max_len` above 900 000 routes the
/// block to `ColumnDirect`. The AVX2 column flush bounds its unchecked `ll` writes by `max_len` and
/// secured capacity with `ensure_capacity(ll, max_len + 16)`, which wraps for
/// `max_len > usize::MAX - 16`. All-safe code. The repaired floor saturates, so the reservation
/// fails loudly (capacity overflow) before any write. A panic, or any result whose `ll` stays within
/// its allocation, passes.
#[cfg(test)]
mod column_capacity_floor {
    use super::*;
    use crate::open_core::OpenLfKernel;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn identity() -> [u8; 256] {
        std::array::from_fn(|i| i as u8)
    }

    /// A literal, 20 RUNB symbols (a run of 2 * (2^20 - 1) rows), then a literal: len 22.
    fn long_run_chunk() -> Box<[u8; CHUNK_LEN]> {
        let mut c = Box::new([0u8; CHUNK_LEN]);
        c[0] = 2;
        c[1..21].fill(1);
        c[21] = 2;
        c
    }

    #[test]
    fn openlf_column_huge_max_len_never_writes_past_ll() {
        let c = long_run_chunk();
        for max_len in [usize::MAX, usize::MAX - 1, usize::MAX - 15] {
            for force_scalar in [false, true] {
                let mut scratch = DirectMtfScratch::default();
                let mut lf = OpenLfKernel::default();
                let r = catch_unwind(AssertUnwindSafe(|| {
                    let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
                    s.force_scalar = force_scalar;
                    s.begin_block(&identity(), 256, max_len, 1);
                    s.flush_chunk(&c, 22, &[], true)
                }));
                assert!(
                    scratch.ll.len() <= scratch.ll.capacity(),
                    "max_len {max_len}: ll.len {} > capacity {} ({r:?})",
                    scratch.ll.len(),
                    scratch.ll.capacity()
                );
            }
        }
    }

    /// The safe entry accepts a chunk at any address (the prescan loads are unaligned) and
    /// decodes it exactly as the same bytes at an aligned address; out-of-contract `len` or
    /// patches are refused before any unchecked code (incident 2026-12-06T224500Z-b5f53a class).
    #[test]
    fn openlf_misaligned_chunk_matches_aligned_and_contract_is_enforced() {
        let aligned = long_run_chunk();
        let mut buf = vec![0u8; CHUNK_LEN + 64];
        let off = (0..64)
            .find(|&o| !(buf.as_ptr() as usize + o).is_multiple_of(32))
            .unwrap();
        buf[off..off + CHUNK_LEN].copy_from_slice(&aligned[..]);
        let mis: &[u8; CHUNK_LEN] = (&buf[off..off + CHUNK_LEN]).try_into().unwrap();
        let mut out = Vec::new();
        for chunk in [&*aligned, mis] {
            for force_scalar in [false, true] {
                let mut scratch = DirectMtfScratch::default();
                let mut lf = OpenLfKernel::default();
                {
                    let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
                    s.force_scalar = force_scalar;
                    s.begin_block(&identity(), 256, 900_000 * 9, 1);
                    s.flush_chunk(chunk, 22, &[], true).unwrap();
                }
                out.push(scratch.ll);
            }
        }
        assert!(out.iter().all(|v| *v == out[0]));
        for (len, patches) in [
            (CHUNK_LEN - 63, &[][..]),
            (CHUNK_LEN, &[][..]),
            (22, &[22u16][..]),
            (22, &[5u16, 5][..]),
            (22, &[7u16, 3][..]),
        ] {
            let mut scratch = DirectMtfScratch::default();
            let mut lf = OpenLfKernel::default();
            let r = catch_unwind(AssertUnwindSafe(|| {
                let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
                s.begin_block(&identity(), 256, 900_000 * 9, 1);
                s.flush_chunk(&aligned, len, patches, true)
            }));
            assert!(r.is_err(), "len {len} patches {patches:?} was not refused");
        }
    }

    /// The in-range column flush is unchanged: the same chunk under an ordinary `max_len`
    /// decodes the run in full on the AVX2 and scalar paths alike.
    #[test]
    fn openlf_column_long_run_in_range_unchanged() {
        let c = long_run_chunk();
        let rows = 1 + 2 * ((1usize << 20) - 1) + 1;
        let mut out = Vec::new();
        for force_scalar in [false, true] {
            let mut scratch = DirectMtfScratch::default();
            let mut lf = OpenLfKernel::default();
            {
                let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
                s.force_scalar = force_scalar;
                s.begin_block(&identity(), 256, 900_000 * 9, 1);
                s.flush_chunk(&c, 22, &[], true).unwrap();
            }
            assert_eq!(scratch.ll.len(), rows);
            out.push(scratch.ll);
        }
        assert_eq!(out[0], out[1]);
    }
}
