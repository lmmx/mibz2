#![deny(unsafe_op_in_unsafe_fn)]
//! L1d-chunk fused MTF/RLE2 consumers (`V1RunsSink` and `V2MaximalSink`) operating directly on
//! `Huff::decode_run`'s 4 KiB `AlignedChunk` (`u8`) + `Patches` with zero `Vec<u16>`.
//!
//! Attempt 2 upgrades (appended after Attempt 1 root-cause diagnosis):
//! 1. **4 KiB L1d chunk (`CHUNK_STOP = 4064`, `BM_WORDS = 68` = 544 B/bitmap):**
//!    4x fewer flushes, 4x fewer `vzeroupper`s, 4x fewer `(f0, f1)` reloads/stores, and 4x wider
//!    chunk-0 route sample (`RUN_SHARE = 32` matching `src/runs.rs`), staying ~5.3 KiB << 32 KiB L1d.
//! 2. **Zero per-literal `total_rows > max_len` check in `Runs`, `Maximal`, and `Column`:**
//!    Check `big <= max_len` only on `> 127` long runs and sum `counts[0..256]` once at `is_final`
//!    (identical safety invariant to `src/runs.rs::front_avx2`).
//! 3. **Raw-pointer `Column` literal writes & cached `use_avx2` flag:**
//!    Zero `Vec::push` capacity branches on single-byte literals in `Column` mode, and zero
//!    `is_x86_feature_detected!` calls per chunk.
//! 4. **Branchless `s.wrapping_sub(1)` for symbol `256` & exact bijective base-2 cross-chunk carry.**

use crate::fused_huff::{ChunkSink, CHUNK_LEN};
use mibz2::ErrorKind;

pub const CAP: u32 = 127;
const MAX_RUN_SYMS: usize = 21;
/// `ceil(4224 / 64) + 2` slack words = 68 `u64`s (544 B per bitmap, 100% L1d-resident).
const BM_WORDS: usize = 68;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteMode {
    /// Route to `Column` if chunk 0 (`<= 4 KiB`) has `< 1/32` run symbols (`RUN_SHARE = 32`), else `Runs`.
    Adaptive,
    ForceRuns,
    ForceColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRoute {
    Undecided,
    Runs,
    Column,
}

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

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn mtf_second_avx2(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: Caller guarantees `tail` is 32-byte aligned (`MtfState::tail`, offset 32 in a
    // `repr(C, align(64))` struct), holds 224 initialized bytes, and `t < 224`.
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
}

/// The chunk-entry contract of the unchecked AVX2 flushes, checked at every safe entry.
///
/// `len <= CHUNK_LEN - 64` bounds the prescan's 64-byte reads and the bitmap words
/// (`ceil(len/64) + 2 <= BM_WORDS`). Every patch position `< len` keeps each literal bit inside
/// `[0, len)`: the flushes reserve output for `len + 2` (+ slack) records and then write through
/// raw pointers once per literal bit, so a patch at or past `len` that lands in the last scanned
/// word would add records beyond the reservation. Patches must also be strictly increasing: the
/// scalar path pairs them with positions in order, so unsorted or repeated patches would make the
/// two paths disagree (not unsound, but wrong). Patches are rare (symbols above 255 in a chunk),
/// so the scan is negligible next to the chunk's 64-byte prescan. Both entries assert this
/// contract: a violation is a caller bug, reported loudly rather than routed to another path.
#[inline(always)]
pub fn chunk_entry_in_contract(len: usize, patches: &[u16]) -> bool {
    len <= CHUNK_LEN - 64
        && patches.windows(2).all(|w| w[0] < w[1])
        && patches.last().is_none_or(|&p| (p as usize) < len)
}

/// 2-load 32-byte AVX2 `u8` bitmap prescan directly on the L1d chunk (`len <= 4096`).
///
/// The loads are unaligned (`loadu`): `&[u8; CHUNK_LEN]` carries only 1-byte alignment, and a
/// safe caller may pass a chunk at any address (incident 2026-12-06T224500Z-b5f53a). On the
/// decoder's own 64-byte-aligned `AlignedChunk` the unaligned form issues the same access.
///
/// # Safety
/// Caller guarantees AVX2 and the chunk-entry contract checked by [`chunk_entry_in_contract`]:
/// `len <= CHUNK_LEN - 64`, patches strictly increasing and every one `< len`.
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

    let (v0, v_not1) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi8(!1u8 as i8)) };
    let ptr = chunk.as_ptr();
    let n_words = len.div_ceil(64);

    let mut wi = 0usize;
    while wi < n_words {
        // SAFETY: `wi < ceil(len/64)` and `len <= 4160`, so `wi * 64 + 64 <= 4224 == CHUNK_LEN`;
        // `loadu` has no alignment requirement.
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

/// Variant V1: L1d-chunk fused `Huffman -> u8-bitmap AVX2 MTF -> Runs` (or `Column ll`).
pub struct V1RunsSink {
    pub runs: Vec<u16>,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub total_syms: usize,
    pub route: BlockRoute,
    pub mode: RouteMode,
    pub force_scalar: bool,
    use_avx2: bool,
    max_len: usize,
    slack: usize,
    mtf: MtfState,
}

impl V1RunsSink {
    pub fn new(mode: RouteMode) -> Self {
        Self {
            runs: Vec::new(),
            ll: Vec::new(),
            counts: [0; 256],
            total_rows: 0,
            total_syms: 0,
            route: BlockRoute::Undecided,
            mode,
            force_scalar: false,
            use_avx2: detect_avx2_bmi2(),
            max_len: 0,
            slack: 0,
            mtf: MtfState::default(),
        }
    }

    #[inline(always)]
    fn emit_run_records(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.mtf.big_rows += total;
            if self.mtf.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            self.counts[c as usize] += total as u32;
            let mut left = total;
            let hi = (c as u16) << 8;
            while left > 0 {
                let len = left.min(CAP as u64);
                self.runs.push(hi | (len as u16));
                left -= len;
            }
        } else {
            self.counts[c as usize] += total as u32;
            self.runs.push(((c as u16) << 8) | (total as u16));
        }
        Ok(())
    }

    #[inline(always)]
    fn emit_column_run(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        let next = self.ll.len() as u64 + total;
        if next > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.counts[c as usize] += total as u32;
        if total == 1 {
            self.ll.push(c);
        } else {
            self.ll.resize(next as usize, c);
        }
        Ok(())
    }

    #[inline(always)]
    fn finalize_rows_check(&mut self) -> Result<(), ErrorKind> {
        let n: u64 = self.counts.iter().map(|&x| x as u64).sum();
        if n > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = n as usize;
        Ok(())
    }

    fn flush_chunk_scalar(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        self.total_syms += len;
        if self.route == BlockRoute::Undecided {
            self.route = match self.mode {
                RouteMode::ForceRuns => BlockRoute::Runs,
                RouteMode::ForceColumn => BlockRoute::Column,
                RouteMode::Adaptive => {
                    let mut run_syms = 0usize;
                    let mut pi = 0usize;
                    for (i, &b) in chunk[..len].iter().enumerate() {
                        let is_patch = pi < patches.len() && patches[pi] as usize == i;
                        if is_patch {
                            pi += 1;
                        } else if b <= 1 {
                            run_syms += 1;
                        }
                    }
                    if len >= 256 && run_syms * 32 < len {
                        BlockRoute::Column
                    } else {
                        BlockRoute::Runs
                    }
                }
            };
        }

        let mut list = [0u8; 256];
        list[..32].copy_from_slice(&self.mtf.front);
        list[32..].copy_from_slice(&self.mtf.tail);
        let mut pi = 0usize;
        let to_col = self.route == BlockRoute::Column;

        for (i, &raw) in chunk[..len].iter().enumerate() {
            let is_patch = pi < patches.len() && patches[pi] as usize == i;
            if !is_patch && raw <= 1 {
                if self.mtf.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.mtf.carry_bits |= (raw as u64) << self.mtf.carry_syms;
                self.mtf.carry_syms += 1;
                continue;
            }
            if is_patch {
                pi += 1;
            }
            let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
            let open_total = if self.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if open_total > 0 {
                if to_col {
                    self.emit_column_run(self.mtf.open_byte, open_total)?;
                } else {
                    self.emit_run_records(self.mtf.open_byte, open_total)?;
                }
            }
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;

            let nn = raw.wrapping_sub(1) as usize;
            let c = list[nn];
            list.copy_within(0..nn, 1);
            list[0] = c;
            self.mtf.open_byte = c;
            self.mtf.has_open = true;
        }

        if is_final {
            let run_add = self.mtf.carry_bits + (1u64 << self.mtf.carry_syms) - 1;
            let open_total = if self.mtf.has_open {
                1 + run_add
            } else {
                run_add
            };
            if open_total > 0 {
                if to_col {
                    self.emit_column_run(self.mtf.open_byte, open_total)?;
                } else {
                    self.emit_run_records(self.mtf.open_byte, open_total)?;
                }
            }
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
            self.finalize_rows_check()?;
        }

        self.mtf.front.copy_from_slice(&list[..32]);
        self.mtf.tail.copy_from_slice(&list[32..]);
        Ok(())
    }

    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `chunk_entry_in_contract(len, patches)`
    /// (for the column flush: of the chunk whose prescan produced `lit`/`one`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        self.total_syms += len;
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        let n_words = unsafe { prescan_u8_avx2(chunk, len, patches, &mut lit, &mut one) };

        if self.route == BlockRoute::Column {
            return unsafe {
                self.flush_chunk_column_avx2(chunk, len, n_words, &lit, &one, is_final)
            };
        }

        if self.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }

        // First literal in this chunk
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
                self.emit_run_records(self.mtf.open_byte, open_total)?;
                self.mtf.carry_syms = 0;
                self.mtf.carry_bits = 0;
                self.finalize_rows_check()?;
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
            self.emit_run_records(self.mtf.open_byte, prev_total)?;
        }
        self.mtf.carry_syms = 0;
        self.mtf.carry_bits = 0;

        // Reserve ONCE for all possible records in this chunk (<= len literals + slack for long runs).
        let need = len + self.slack + 2;
        if self.runs.capacity() - self.runs.len() < need {
            self.runs.reserve(need);
        }

        // Split disjoint borrows so LLVM proves `out_ptr`, `counts`, `mtf`, `lit`, `one`, `chunk`
        // are completely non-aliasing, with ZERO function calls or Vec::reserve inside the hot loop!
        let runs_vec = &mut self.runs;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;
        let max_len = self.max_len as u64;
        let mut slack = self.slack;
        let mut big_rows = mtf.big_rows;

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

        let out0 = runs_vec.as_mut_ptr();
        let mut out_ptr = unsafe { out0.add(runs_vec.len()) };

        macro_rules! emit_inline {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total <= CAP as u64 {
                    unsafe {
                        *(out_ptr as *mut u8) = total as u8;
                        *(out_ptr as *mut u8).add(1) = c;
                        out_ptr = out_ptr.add(1);
                    }
                    counts[c as usize] += total as u32;
                } else {
                    if $span > MAX_RUN_SYMS + 1 {
                        unsafe { runs_vec.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    let recs = total.div_ceil(CAP as u64) as usize;
                    let more = recs.saturating_sub(1);
                    big_rows += total;
                    if more > slack || big_rows > max_len {
                        unsafe { runs_vec.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    slack -= more;
                    counts[c as usize] += total as u32;
                    let mut left = total;
                    let hi = (c as u16) << 8;
                    while left > 0 {
                        let l = left.min(CAP as u64);
                        unsafe {
                            *out_ptr = hi | (l as u16);
                            out_ptr = out_ptr.add(1);
                        }
                        left -= l;
                    }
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
                emit_inline!(c, total, t2 - tz);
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
                            unsafe { runs_vec.set_len(out_ptr.offset_from(out0) as usize) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let from = q + 1;
                        let bits = unsafe {
                            ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                >> (from & 7)
                        };
                        let total = _bzhi_u64(bits, span as u32);
                        emit_inline!(c, total, span);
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
            runs_vec.set_len(out_ptr.offset_from(out0) as usize);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        mtf.big_rows = big_rows;
        self.slack = slack;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.mtf.open_byte = last_byte;
        self.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_run_records(last_byte, 1 + run_add)?;
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
            self.finalize_rows_check()?;
        } else {
            self.mtf.carry_syms = tail_syms;
            self.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Raw-pointer AVX2 `Column` streaming loop: zero `Vec::push`, zero `reserve` inside hot loop!
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `chunk_entry_in_contract(len, patches)`
    /// (for the column flush: of the chunk whose prescan produced `lit`/`one`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_column_avx2(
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
        let total_lead_syms = self.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.mtf.carry_bits | (extract_bits_u64(one, 0, q_lead) << self.mtf.carry_syms);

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
                self.emit_column_run(self.mtf.open_byte, open_total)?;
                self.mtf.carry_syms = 0;
                self.mtf.carry_bits = 0;
                self.total_rows = self.ll.len();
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
            self.emit_column_run(self.mtf.open_byte, prev_total)?;
        }
        self.mtf.carry_syms = 0;
        self.mtf.carry_bits = 0;

        // Guarantee `ll` can hold the entire block up to `max_len` with ZERO inner reserves!
        let max_len = self.max_len;
        // The unchecked `ll` writes below are bounded by `max_len`; they need this absolute floor.
        // `max_len` comes from the safe `begin_block`, so the floor saturates: an unchecked
        // `max_len + 16` wraps for `max_len > usize::MAX - 16` to a tiny floor, and the
        // `cur + total > max_len` bound then admits writes far past the allocation.
        // Saturated, `ensure_capacity` panics (capacity overflow) before any write.
        crate::ensure_capacity(&mut self.ll, max_len.saturating_add(16));

        let ll_vec = &mut self.ll;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;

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

        let ll0 = ll_vec.as_mut_ptr();
        let ll_end = unsafe { ll0.add(max_len) };
        let mut ll_ptr = unsafe { ll0.add(ll_vec.len()) };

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
                let span = t2 - tz;
                if span == 1 {
                    if ll_ptr >= ll_end {
                        unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    unsafe {
                        *ll_ptr = c;
                        ll_ptr = ll_ptr.add(1);
                    }
                    counts[c as usize] += 1;
                } else {
                    if span > MAX_RUN_SYMS + 1 {
                        unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    let total = (_bzhi_u64(after, t2 as u32) >> tz) as usize;
                    let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                    if cur + total > max_len {
                        unsafe { ll_vec.set_len(cur) };
                        return Err(ErrorKind::BlockTooLong);
                    }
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
                                unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                                return Err(ErrorKind::BlockTooLong);
                            }
                            unsafe {
                                *ll_ptr = c;
                                ll_ptr = ll_ptr.add(1);
                            }
                            counts[c as usize] += 1;
                        } else {
                            if span > MAX_RUN_SYMS + 1 {
                                unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                                return Err(ErrorKind::RunTooLong);
                            }
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            let total = _bzhi_u64(bits, span as u32) as usize;
                            let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                            if cur + total > max_len {
                                unsafe { ll_vec.set_len(cur) };
                                return Err(ErrorKind::BlockTooLong);
                            }
                            unsafe {
                                std::ptr::write_bytes(ll_ptr, c, total);
                                ll_ptr = ll_ptr.add(total);
                            }
                            counts[c as usize] += total as u32;
                        }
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
            ll_vec.set_len(ll_ptr.offset_from(ll0) as usize);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.mtf.open_byte = last_byte;
        self.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_column_run(last_byte, 1 + run_add)?;
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
            self.total_rows = self.ll.len();
        } else {
            self.mtf.carry_syms = tail_syms;
            self.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }
}

impl ChunkSink for V1RunsSink {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        _n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.runs.clear();
        self.ll.clear();
        self.counts = [0; 256];
        self.total_rows = 0;
        self.total_syms = 0;
        self.max_len = max_len;
        self.slack = max_len / CAP as usize + 1;
        self.mtf.reset(seq_to_unseq);
        let est_syms = n_sel.saturating_mul(50);
        self.route = match self.mode {
            RouteMode::ForceRuns => BlockRoute::Runs,
            RouteMode::ForceColumn => BlockRoute::Column,
            RouteMode::Adaptive => {
                if max_len >= (1 << 24) || 4 * est_syms > 3 * max_len {
                    BlockRoute::Column
                } else {
                    BlockRoute::Runs
                }
            }
        };
        if self.route == BlockRoute::Column {
            let cap_hint = max_len.saturating_add(16);
            if self.ll.capacity() < cap_hint {
                self.ll.reserve(cap_hint - self.ll.capacity());
            }
        } else {
            let cap_hint = est_syms.min(max_len).saturating_add(self.slack + 128);
            if self.runs.capacity() < cap_hint {
                self.runs.reserve(cap_hint - self.runs.capacity());
            }
        }
    }

    #[inline(never)]
    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        assert!(
            chunk_entry_in_contract(len, patches),
            "flush_chunk: len {len} or patches outside the chunk contract"
        );
        #[cfg(target_arch = "x86_64")]
        if !self.force_scalar && self.use_avx2 {
            // SAFETY: `self.use_avx2` was initialized via `detect_avx2_bmi2()`, and the assertion
            // above establishes `chunk_entry_in_contract(len, patches)`; the prescan's loads are
            // unaligned, so the chunk's address is unconstrained.
            return unsafe { self.flush_chunk_avx2(chunk, len, patches, is_final) };
        }
        self.flush_chunk_scalar(chunk, len, patches, is_final)
    }
}

/// Variant V2: L1d-chunk fused `Huffman -> u8-bitmap AVX2 MTF -> maximal packed u32 runs`
/// (`(c << 24) | w`, zero `CAP = 127` cut/re-merge) + streaming `OpenCells` admission stats.
pub struct V2MaximalSink {
    pub maximal: Vec<u32>,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub total_syms: usize,
    pub thin_rows: usize,
    pub thick_strips: usize,
    pub cap_127_recs: usize,
    pub injective: bool,
    pub route: BlockRoute,
    pub mode: RouteMode,
    use_avx2: bool,
    max_len: usize,
    mtf: MtfState,
}

impl V2MaximalSink {
    pub fn new(mode: RouteMode) -> Self {
        Self {
            maximal: Vec::new(),
            ll: Vec::new(),
            counts: [0; 256],
            total_rows: 0,
            total_syms: 0,
            thin_rows: 0,
            thick_strips: 0,
            cap_127_recs: 0,
            injective: true,
            route: BlockRoute::Undecided,
            mode,
            use_avx2: detect_avx2_bmi2(),
            max_len: 0,
            mtf: MtfState::default(),
        }
    }

    #[inline(always)]
    fn emit_maximal(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.mtf.big_rows += total;
            if self.mtf.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
        }
        self.counts[c as usize] += total as u32;
        if total <= 16 {
            self.thin_rows += total as usize;
            self.cap_127_recs += 1;
        } else {
            self.thick_strips += 1;
            self.cap_127_recs += (total as usize).div_ceil(CAP as usize);
        }
        self.maximal.push(((c as u32) << 24) | (total as u32));
        Ok(())
    }

    #[inline(always)]
    fn emit_column_run(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        let next = self.ll.len() as u64 + total;
        if next > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.counts[c as usize] += total as u32;
        if total == 1 {
            self.ll.push(c);
        } else {
            self.ll.resize(next as usize, c);
        }
        Ok(())
    }

    #[inline(always)]
    fn finalize_rows_check(&mut self) -> Result<(), ErrorKind> {
        let n: u64 = self.counts.iter().map(|&x| x as u64).sum();
        if n > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = n as usize;
        Ok(())
    }

    pub fn expand_to_cap127(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.cap_127_recs);
        for &p in &self.maximal {
            let c = (p >> 24) as u16;
            let mut left = p & 0x00FF_FFFF;
            while left > 0 {
                let len = left.min(CAP);
                out.push((c << 8) | (len as u16));
                left -= len;
            }
        }
        out
    }

    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `chunk_entry_in_contract(len, patches)`
    /// (for the column flush: of the chunk whose prescan produced `lit`/`one`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_avx2(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        self.total_syms += len;
        let mut lit = [0u64; BM_WORDS];
        let mut one = [0u64; BM_WORDS];
        let n_words = unsafe { prescan_u8_avx2(chunk, len, patches, &mut lit, &mut one) };

        if self.route == BlockRoute::Column {
            return unsafe {
                self.flush_chunk_column_avx2(chunk, len, n_words, &lit, &one, is_final)
            };
        }

        if self.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }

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
                self.emit_maximal(self.mtf.open_byte, open_total)?;
                self.finalize_rows_check()?;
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
            self.emit_maximal(self.mtf.open_byte, prev_total)?;
        }
        self.mtf.carry_syms = 0;
        self.mtf.carry_bits = 0;

        if self.maximal.capacity() - self.maximal.len() < len + 2 {
            self.maximal.reserve(len + 2);
        }

        let max_vec = &mut self.maximal;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;
        let max_len = self.max_len as u64;
        let mut big_rows = mtf.big_rows;
        let mut extra_cap127 = 0usize;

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

        macro_rules! emit_max_inline {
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
                unsafe {
                    *out_ptr = ((c as u32) << 24) | (total as u32);
                    out_ptr = out_ptr.add(1);
                }
                counts[c as usize] += total as u32;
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
                emit_max_inline!(c, total, t2 - tz);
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

        let new_len = unsafe { out_ptr.offset_from(out0) as usize };
        unsafe {
            max_vec.set_len(new_len);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.cap_127_recs += (new_len - start_len) + extra_cap127;
        mtf.big_rows = big_rows;

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(&one, last_pos + 1, tail_syms);
        self.mtf.open_byte = last_byte;
        self.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_maximal(last_byte, 1 + run_add)?;
            self.finalize_rows_check()?;
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
        } else {
            self.mtf.carry_syms = tail_syms;
            self.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }

    /// Separate Column AVX2 helper for `V2MaximalSink` so the maximal-runs loop stays tiny.
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT and `chunk_entry_in_contract(len, patches)`
    /// (for the column flush: of the chunk whose prescan produced `lit`/`one`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_chunk_column_avx2(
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
        let total_lead_syms = self.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let lead_bits =
            self.mtf.carry_bits | (extract_bits_u64(one, 0, q_lead) << self.mtf.carry_syms);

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
                self.emit_column_run(self.mtf.open_byte, open_total)?;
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
            self.emit_column_run(self.mtf.open_byte, prev_total)?;
        }
        self.mtf.carry_syms = 0;
        self.mtf.carry_bits = 0;

        let max_len = self.max_len;
        // The unchecked `ll` writes below are bounded by `max_len`; they need this absolute floor.
        // `max_len` comes from the safe `begin_block`, so the floor saturates: an unchecked
        // `max_len + 16` wraps for `max_len > usize::MAX - 16` to a tiny floor, and the
        // `cur + total > max_len` bound then admits writes far past the allocation.
        // Saturated, `ensure_capacity` panics (capacity overflow) before any write.
        crate::ensure_capacity(&mut self.ll, max_len.saturating_add(16));

        let ll_vec = &mut self.ll;
        let counts = &mut self.counts;
        let mtf = &mut self.mtf;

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

        let ll0 = ll_vec.as_mut_ptr();
        let ll_end = unsafe { ll0.add(max_len) };
        let mut ll_ptr = unsafe { ll0.add(ll_vec.len()) };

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
                let span = t2 - tz;
                if span == 1 {
                    if ll_ptr >= ll_end {
                        unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    unsafe {
                        *ll_ptr = c;
                        ll_ptr = ll_ptr.add(1);
                    }
                    counts[c as usize] += 1;
                } else {
                    if span > MAX_RUN_SYMS + 1 {
                        unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    let total = (_bzhi_u64(after, t2 as u32) >> tz) as usize;
                    let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                    if cur + total > max_len {
                        unsafe { ll_vec.set_len(cur) };
                        return Err(ErrorKind::BlockTooLong);
                    }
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
                                unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                                return Err(ErrorKind::BlockTooLong);
                            }
                            unsafe {
                                *ll_ptr = c;
                                ll_ptr = ll_ptr.add(1);
                            }
                            counts[c as usize] += 1;
                        } else {
                            if span > MAX_RUN_SYMS + 1 {
                                unsafe { ll_vec.set_len(ll_ptr.offset_from(ll0) as usize) };
                                return Err(ErrorKind::RunTooLong);
                            }
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            let total = _bzhi_u64(bits, span as u32) as usize;
                            let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                            if cur + total > max_len {
                                unsafe { ll_vec.set_len(cur) };
                                return Err(ErrorKind::BlockTooLong);
                            }
                            unsafe {
                                std::ptr::write_bytes(ll_ptr, c, total);
                                ll_ptr = ll_ptr.add(total);
                            }
                            counts[c as usize] += total as u32;
                        }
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
            ll_vec.set_len(ll_ptr.offset_from(ll0) as usize);
            _mm_store_si128(mtf.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(mtf.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }

        let tail_syms = len - 1 - last_pos;
        if tail_syms > MAX_RUN_SYMS {
            return Err(ErrorKind::RunTooLong);
        }
        let tail_bits = extract_bits_u64(one, last_pos + 1, tail_syms);
        self.mtf.open_byte = last_byte;
        self.mtf.has_open = true;
        if is_final {
            let run_add = tail_bits + (1u64 << tail_syms) - 1;
            self.emit_column_run(last_byte, 1 + run_add)?;
            self.total_rows = self.ll.len();
            self.mtf.carry_syms = 0;
            self.mtf.carry_bits = 0;
        } else {
            self.mtf.carry_syms = tail_syms;
            self.mtf.carry_bits = tail_bits;
        }
        Ok(())
    }
}

impl ChunkSink for V2MaximalSink {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        _n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.maximal.clear();
        self.ll.clear();
        self.counts = [0; 256];
        self.total_rows = 0;
        self.total_syms = 0;
        self.thin_rows = 0;
        self.thick_strips = 0;
        self.cap_127_recs = 0;
        self.injective = true;
        self.max_len = max_len;
        self.mtf.reset(seq_to_unseq);
        let est_syms = n_sel.saturating_mul(50);
        self.route = match self.mode {
            RouteMode::ForceRuns => BlockRoute::Runs,
            RouteMode::ForceColumn => BlockRoute::Column,
            RouteMode::Adaptive => {
                if max_len >= (1 << 24) || 4 * est_syms > 3 * max_len {
                    BlockRoute::Column
                } else {
                    BlockRoute::Runs
                }
            }
        };
        let cap_hint = est_syms.min(max_len).saturating_add(64);
        if self.route == BlockRoute::Column {
            if self.ll.capacity() < cap_hint {
                self.ll.reserve(cap_hint - self.ll.capacity());
            }
        } else if self.maximal.capacity() < cap_hint {
            self.maximal.reserve(cap_hint - self.maximal.capacity());
        }
    }

    #[inline(never)]
    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        assert!(
            chunk_entry_in_contract(len, patches),
            "flush_chunk: len {len} or patches outside the chunk contract"
        );
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 {
            // SAFETY: `self.use_avx2` was initialized via `detect_avx2_bmi2()`, and the assertion
            // above establishes `chunk_entry_in_contract(len, patches)`; the prescan's loads are
            // unaligned, so the chunk's address is unconstrained.
            return unsafe { self.flush_chunk_avx2(chunk, len, patches, is_final) };
        }
        let mut tmp = V1RunsSink::new(self.mode);
        tmp.force_scalar = true;
        tmp.mtf.front = self.mtf.front;
        tmp.mtf.tail = self.mtf.tail;
        tmp.mtf.open_byte = self.mtf.open_byte;
        tmp.mtf.has_open = self.mtf.has_open;
        tmp.mtf.carry_syms = self.mtf.carry_syms;
        tmp.mtf.carry_bits = self.mtf.carry_bits;
        tmp.mtf.big_rows = self.mtf.big_rows;
        tmp.max_len = self.max_len;
        tmp.route = self.route;
        tmp.flush_chunk_scalar(chunk, len, patches, is_final)?;
        self.mtf = tmp.mtf;
        self.route = tmp.route;
        self.total_syms += len;
        if self.route == BlockRoute::Column {
            self.ll.extend_from_slice(&tmp.ll);
            for i in 0..256 {
                self.counts[i] += tmp.counts[i];
            }
            if is_final {
                self.total_rows = self.ll.len();
            }
        } else {
            for &rec in &tmp.runs {
                let c = (rec >> 8) as u8;
                let w = (rec & 0xff) as u32;
                if let Some(last) = self.maximal.last_mut() {
                    if (*last >> 24) as u8 == c {
                        let prev = *last & 0x00FF_FFFF;
                        *last = ((c as u32) << 24) | (prev + w);
                        self.counts[c as usize] += w;
                        continue;
                    }
                }
                self.maximal.push(((c as u32) << 24) | w);
                self.counts[c as usize] += w;
            }
            if is_final {
                self.finalize_rows_check()?;
            }
        }
        Ok(())
    }
}
