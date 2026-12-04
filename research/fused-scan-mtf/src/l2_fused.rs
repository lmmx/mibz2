#![deny(unsafe_op_in_unsafe_fn)]
//! Variant V4: `64 KiB` L2-resident `u8` symbol buffer + register-pinned 4 KiB-tiled AVX2 MTF
//! (`V4L2Scratch`), split into focused `Runs`, `Maximal`, and `Column` kernels with stack-local
//! `cnt: [u32; 256]` and zero `&mut self` calls / zero `Vec::reserve` inside the hot loops.
//!
//! Isolates the exact L1d-ping-pong hypothesis against `V1`/`V2` (4 KiB L1d chunk) and `C0`
//! (`Vec<u16>`): Huffman owns L1d for 65,536 symbols (16x fewer transitions than `V1`), then MTF
//! sweeps the L2-hot `u8` buffer in 4 KiB L1d tiles with `(f0, f1)`, `cnt`, and `out_ptr` kept
//! resident across all <= 16 tiles.

use crate::fused_huff::FusedItem;
use crate::fused_mtf::{BlockRoute, RouteMode, CAP};
use mibz2::ErrorKind;

const MAX_RUN_SYMS: usize = 21;

/// `64 KiB` L2-resident `u8` buffer (`65_472` trigger + `192` bytes padding -> `65_664` bytes).
pub const L2_STOP: usize = 65_472;
pub const L2_LEN: usize = 65_664;
/// 4 KiB L1d tile for tiled AVX2 MTF sweep over the 64 KiB L2 buffer (`64 u64` words + 2 slack = 66).
const TILE_LEN: usize = 4096;
const TILE_WORDS: usize = 66;

#[repr(C, align(64))]
struct AlignedL2Buf {
    bytes: [u8; L2_LEN],
}

impl Default for AlignedL2Buf {
    fn default() -> Self {
        Self {
            bytes: [0u8; L2_LEN],
        }
    }
}

/// Reusable `64 KiB` L2-fused scratch & output (`V4`): zero `Vec<u16>`!
pub struct V4L2Scratch {
    buf: Box<AlignedL2Buf>,
    /// Patch positions inside the current 64 KiB L2 buffer where `0` stands for literal `256`.
    patches: Vec<u32>,
    pub runs: Vec<u16>,
    pub maximal: Vec<u32>,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub total_syms: usize,
    pub route: BlockRoute,
    pub mode: RouteMode,
    pub emit_maximal: bool,
    pub force_scalar: bool,
    use_avx2: bool,
    // Persistent MTF state across 64 KiB L2 buffers within one block
    front: [u8; 32],
    tail: [u8; 224],
    open_byte: u8,
    has_open: bool,
    carry_syms: usize,
    carry_bits: u64,
    big_rows: u64,
    max_len: usize,
    slack: usize,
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

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn mtf_second_avx2(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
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

/// Inline 2-load 32B AVX2 `u8` bitmap prescan for one `<= 4096`-byte tile inside the 64B-aligned L2 buffer.
///
/// # Safety
/// Caller guarantees AVX2, `tile_ptr` is 32B-aligned with `>= ceil(tlen/64)*64` readable bytes.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn prescan_tile_avx2(
    tile_ptr: *const u8,
    tlen: usize,
    tile_off: usize,
    patches: &[u32],
    patch_idx: &mut usize,
    lit: &mut [u64; TILE_WORDS],
    one: &mut [u64; TILE_WORDS],
) -> usize {
    use std::arch::x86_64::*;

    let (v0, v_not1) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi8(!1u8 as i8)) };
    let n_words = tlen.div_ceil(64);
    let mut wi = 0usize;
    while wi < n_words {
        let (l64, o64) = unsafe {
            let p = tile_ptr.add(wi * 64);
            let x0 = _mm256_load_si256(p as *const __m256i);
            let x1 = _mm256_load_si256(p.add(32) as *const __m256i);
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
        let rem = tlen & 63;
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

    let tile_end = tile_off + tlen;
    while *patch_idx < patches.len() && (patches[*patch_idx] as usize) < tile_end {
        let rel = (patches[*patch_idx] as usize) - tile_off;
        let w = rel >> 6;
        let b = 1u64 << (rel & 63);
        lit[w] |= b;
        one[w] |= b;
        *patch_idx += 1;
    }
    n_words
}

impl V4L2Scratch {
    pub fn new(mode: RouteMode, emit_maximal: bool) -> Self {
        #[cfg(target_arch = "x86_64")]
        let use_avx2 = std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt");
        #[cfg(not(target_arch = "x86_64"))]
        let use_avx2 = false;

        Self {
            buf: Box::new(AlignedL2Buf::default()),
            patches: Vec::with_capacity(64),
            runs: Vec::new(),
            maximal: Vec::new(),
            ll: Vec::new(),
            counts: [0; 256],
            total_rows: 0,
            total_syms: 0,
            route: BlockRoute::Undecided,
            mode,
            emit_maximal,
            force_scalar: false,
            use_avx2,
            front: [0; 32],
            tail: [0; 224],
            open_byte: 0,
            has_open: false,
            carry_syms: 0,
            carry_bits: 0,
            big_rows: 0,
            max_len: 0,
            slack: 0,
        }
    }

    pub fn expand_to_cap127(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.maximal.len());
        for &rec in &self.maximal {
            let c = (rec >> 24) as u16;
            let mut left = rec & 0x00ff_ffff;
            let hi = c << 8;
            while left > 0 {
                let len = left.min(CAP);
                out.push(hi | (len as u16));
                left -= len;
            }
        }
        out
    }

    pub fn peak_buf_bytes(&self) -> usize {
        let out_bytes = if self.route == BlockRoute::Column {
            self.ll.capacity()
        } else if self.emit_maximal {
            self.maximal.capacity() * std::mem::size_of::<u32>()
        } else {
            self.runs.capacity() * std::mem::size_of::<u16>()
        };
        L2_LEN + out_bytes
    }

    #[inline(always)]
    fn emit_run(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
        if total == 0 {
            return Ok(());
        }
        if total > CAP as u64 {
            self.big_rows += total;
            if self.big_rows > self.max_len as u64 {
                return Err(ErrorKind::BlockTooLong);
            }
        }
        self.counts[c as usize] += total as u32;
        if self.emit_maximal {
            self.maximal.push(((c as u32) << 24) | (total as u32));
        } else if total <= CAP as u64 {
            self.runs.push(((c as u16) << 8) | (total as u16));
        } else {
            let mut left = total;
            let hi = (c as u16) << 8;
            while left > 0 {
                let len = left.min(CAP as u64);
                self.runs.push(hi | (len as u16));
                left -= len;
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn emit_col(&mut self, c: u8, total: u64) -> Result<(), ErrorKind> {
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
    fn finalize_rows(&mut self) -> Result<(), ErrorKind> {
        let n: u64 = self.counts.iter().map(|&x| x as u64).sum();
        if n > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = n as usize;
        Ok(())
    }

    #[inline(never)]
    fn flush_l2(&mut self, len: usize, is_final: bool) -> Result<(), ErrorKind> {
        self.total_syms += len;
        #[cfg(target_arch = "x86_64")]
        if self.use_avx2 && !self.force_scalar {
            return unsafe {
                if self.route == BlockRoute::Column {
                    self.flush_l2_column_avx2(len, is_final)
                } else if self.emit_maximal {
                    self.flush_l2_maximal_avx2(len, is_final)
                } else {
                    self.flush_l2_runs_avx2(len, is_final)
                }
            };
        }
        self.flush_l2_scalar(len, is_final)
    }

    fn flush_l2_scalar(&mut self, len: usize, is_final: bool) -> Result<(), ErrorKind> {
        let mut list = [0u8; 256];
        list[..32].copy_from_slice(&self.front);
        list[32..].copy_from_slice(&self.tail);
        let mut pi = 0usize;
        let to_col = self.route == BlockRoute::Column;
        for i in 0..len {
            let is_patch = pi < self.patches.len() && self.patches[pi] as usize == i;
            let raw = self.buf.bytes[i];
            if !is_patch && raw <= 1 {
                if self.carry_syms >= MAX_RUN_SYMS {
                    return Err(ErrorKind::RunTooLong);
                }
                self.carry_bits |= (raw as u64) << self.carry_syms;
                self.carry_syms += 1;
                continue;
            }
            if is_patch {
                pi += 1;
            }
            let run_add = self.carry_bits + (1u64 << self.carry_syms) - 1;
            let open_total = if self.has_open { 1 + run_add } else { run_add };
            if open_total > 0 {
                if to_col {
                    self.emit_col(self.open_byte, open_total)?;
                } else {
                    self.emit_run(self.open_byte, open_total)?;
                }
            }
            self.carry_syms = 0;
            self.carry_bits = 0;
            let nn = raw.wrapping_sub(1) as usize;
            let c = list[nn];
            list.copy_within(0..nn, 1);
            list[0] = c;
            self.open_byte = c;
            self.has_open = true;
        }
        if is_final {
            let run_add = self.carry_bits + (1u64 << self.carry_syms) - 1;
            let open_total = if self.has_open { 1 + run_add } else { run_add };
            if open_total > 0 {
                if to_col {
                    self.emit_col(self.open_byte, open_total)?;
                } else {
                    self.emit_run(self.open_byte, open_total)?;
                }
            }
            self.carry_syms = 0;
            self.carry_bits = 0;
            self.finalize_rows()?;
        }
        self.front.copy_from_slice(&list[..32]);
        self.tail.copy_from_slice(&list[32..]);
        self.patches.clear();
        Ok(())
    }

    /// Focused AVX2 L2-buffer sweep for `Runs` (`u16` CAP=127 records) with stack-local `cnt`,
    /// `(f0, f1)` and `out_ptr` kept in registers across all <= 16 tiles, and ZERO inner reserves!
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_l2_runs_avx2(&mut self, len: usize, is_final: bool) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        if self.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }

        let need = len + self.slack + 18;
        if self.runs.capacity() - self.runs.len() < need {
            self.runs.reserve(need);
        }

        let mut f0 = unsafe { _mm_loadu_si128(self.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_loadu_si128(self.front.as_ptr().add(16) as *const __m128i) };
        #[repr(align(64))]
        struct Tail64([u8; 224]);
        let mut t64 = Tail64(self.tail);
        let tail_ptr = t64.0.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();

        // Stack-local `[u32; 256]` (1 KiB, copied ONCE per 64 KiB buffer -> guaranteed `noalias`!)
        let mut cnt = self.counts;
        let mut lit = [0u64; TILE_WORDS];
        let mut one = [0u64; TILE_WORDS];

        let max_len = self.max_len as u64;
        let mut slack = self.slack;
        let mut big_rows = self.big_rows;
        let mut open_byte = self.open_byte;
        let mut has_open = self.has_open;
        let mut carry_syms = self.carry_syms;
        let mut carry_bits = self.carry_bits;

        let out0 = self.runs.as_mut_ptr();
        let mut out_ptr = unsafe { out0.add(self.runs.len()) };

        macro_rules! emit_run_inline {
            ($c:expr, $total:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total <= CAP as u64 {
                    unsafe {
                        *(out_ptr as *mut u8) = total as u8;
                        *(out_ptr as *mut u8).add(1) = c;
                        out_ptr = out_ptr.add(1);
                    }
                    cnt[c as usize] += total as u32;
                } else {
                    let recs = total.div_ceil(CAP as u64) as usize;
                    let more = recs.saturating_sub(1);
                    big_rows += total;
                    if more > slack || big_rows > max_len {
                        unsafe { self.runs.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                    slack -= more;
                    cnt[c as usize] += total as u32;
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

        let mut patch_idx = 0usize;
        let mut tile_off = 0usize;
        while tile_off < len {
            let tlen = (len - tile_off).min(TILE_LEN);
            let tile_ptr = unsafe { self.buf.bytes.as_ptr().add(tile_off) };
            let n_words = unsafe {
                prescan_tile_avx2(
                    tile_ptr,
                    tlen,
                    tile_off,
                    &self.patches,
                    &mut patch_idx,
                    &mut lit,
                    &mut one,
                )
            };

            let mut wi = 0usize;
            let mut w = lit[0];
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

            let q_lead = first_lit.unwrap_or(tlen);
            let total_lead = carry_syms + q_lead;
            if total_lead > MAX_RUN_SYMS {
                unsafe { self.runs.set_len(out_ptr.offset_from(out0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let lead_bits = if q_lead == 0 {
                carry_bits
            } else {
                let b = one[0] & ((1u64 << q_lead) - 1);
                carry_bits | (b << carry_syms)
            };

            let Some(first_pos) = first_lit else {
                carry_syms = total_lead;
                carry_bits = lead_bits;
                tile_off += tlen;
                continue;
            };

            let run_add = lead_bits + (1u64 << total_lead) - 1;
            let prev_total = if has_open { 1 + run_add } else { run_add };
            if prev_total > 0 {
                emit_run_inline!(open_byte, prev_total);
            }

            let litp = lit.as_ptr();
            let onep = one.as_ptr();
            let last_word = n_words - 1;
            let mut tz = first_pos & 63;
            let mut after = one[wi] >> 1;
            let mut spw = unsafe { tile_ptr.add(wi * 64) };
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
                    if total > CAP as u64 && t2 - tz > MAX_RUN_SYMS + 1 {
                        unsafe { self.runs.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    emit_run_inline!(c, total);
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
                                unsafe { self.runs.set_len(out_ptr.offset_from(out0) as usize) };
                                return Err(ErrorKind::RunTooLong);
                            }
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            let total = _bzhi_u64(bits, span as u32);
                            emit_run_inline!(c, total);
                            tz = t;
                            after = unsafe { *onep.add(wi) >> 1 };
                            spw = unsafe { tile_ptr.add(wi * 64) };
                        }
                        None => {
                            last_byte = c;
                            last_pos = q;
                            break;
                        }
                    }
                }
            }

            let tail_syms = tlen - 1 - last_pos;
            if tail_syms > MAX_RUN_SYMS {
                unsafe { self.runs.set_len(out_ptr.offset_from(out0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let tail_bits = if tail_syms == 0 {
                0
            } else {
                let from = last_pos + 1;
                let w_idx = from >> 6;
                let sh = from & 63;
                let lo = one[w_idx] >> sh;
                let comb = if sh + tail_syms > 64 {
                    lo | (one[w_idx + 1] << (64 - sh))
                } else {
                    lo
                };
                comb & ((1u64 << tail_syms) - 1)
            };
            open_byte = last_byte;
            has_open = true;
            carry_syms = tail_syms;
            carry_bits = tail_bits;
            tile_off += tlen;
        }

        if is_final {
            let run_add = carry_bits + (1u64 << carry_syms) - 1;
            let open_total = if has_open { 1 + run_add } else { run_add };
            if open_total > 0 {
                emit_run_inline!(open_byte, open_total);
            }
            carry_syms = 0;
            carry_bits = 0;
        }

        unsafe {
            self.runs.set_len(out_ptr.offset_from(out0) as usize);
            _mm_storeu_si128(self.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_storeu_si128(self.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.tail = t64.0;
        self.counts = cnt;
        self.open_byte = open_byte;
        self.has_open = has_open;
        self.carry_syms = carry_syms;
        self.carry_bits = carry_bits;
        self.big_rows = big_rows;
        self.slack = slack;
        self.patches.clear();

        if is_final {
            self.finalize_rows()?;
        }
        Ok(())
    }

    /// Focused AVX2 L2-buffer sweep for maximal packed `u32` runs (`(c << 24) | w`, zero CAP=127 split).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_l2_maximal_avx2(
        &mut self,
        len: usize,
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        if self.total_syms >= (1 << 24) {
            return Err(ErrorKind::BlockTooLong);
        }

        let need = len + 18;
        if self.maximal.capacity() - self.maximal.len() < need {
            self.maximal.reserve(need);
        }

        let mut f0 = unsafe { _mm_loadu_si128(self.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_loadu_si128(self.front.as_ptr().add(16) as *const __m128i) };
        #[repr(align(64))]
        struct Tail64([u8; 224]);
        let mut t64 = Tail64(self.tail);
        let tail_ptr = t64.0.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();

        let mut cnt = self.counts;
        let mut lit = [0u64; TILE_WORDS];
        let mut one = [0u64; TILE_WORDS];

        let max_len = self.max_len as u64;
        let mut big_rows = self.big_rows;
        let mut open_byte = self.open_byte;
        let mut has_open = self.has_open;
        let mut carry_syms = self.carry_syms;
        let mut carry_bits = self.carry_bits;

        let out0 = self.maximal.as_mut_ptr();
        let mut out_ptr = unsafe { out0.add(self.maximal.len()) };

        macro_rules! emit_max_inline {
            ($c:expr, $total:expr) => {{
                let (c, total): (u8, u64) = ($c, $total);
                if total > CAP as u64 {
                    big_rows += total;
                    if big_rows > max_len {
                        unsafe { self.maximal.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::BlockTooLong);
                    }
                }
                unsafe {
                    *out_ptr = ((c as u32) << 24) | (total as u32);
                    out_ptr = out_ptr.add(1);
                }
                cnt[c as usize] += total as u32;
            }};
        }

        let mut patch_idx = 0usize;
        let mut tile_off = 0usize;
        while tile_off < len {
            let tlen = (len - tile_off).min(TILE_LEN);
            let tile_ptr = unsafe { self.buf.bytes.as_ptr().add(tile_off) };
            let n_words = unsafe {
                prescan_tile_avx2(
                    tile_ptr,
                    tlen,
                    tile_off,
                    &self.patches,
                    &mut patch_idx,
                    &mut lit,
                    &mut one,
                )
            };

            let mut wi = 0usize;
            let mut w = lit[0];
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

            let q_lead = first_lit.unwrap_or(tlen);
            let total_lead = carry_syms + q_lead;
            if total_lead > MAX_RUN_SYMS {
                unsafe { self.maximal.set_len(out_ptr.offset_from(out0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let lead_bits = if q_lead == 0 {
                carry_bits
            } else {
                let b = one[0] & ((1u64 << q_lead) - 1);
                carry_bits | (b << carry_syms)
            };

            let Some(first_pos) = first_lit else {
                carry_syms = total_lead;
                carry_bits = lead_bits;
                tile_off += tlen;
                continue;
            };

            let run_add = lead_bits + (1u64 << total_lead) - 1;
            let prev_total = if has_open { 1 + run_add } else { run_add };
            if prev_total > 0 {
                emit_max_inline!(open_byte, prev_total);
            }

            let litp = lit.as_ptr();
            let onep = one.as_ptr();
            let last_word = n_words - 1;
            let mut tz = first_pos & 63;
            let mut after = one[wi] >> 1;
            let mut spw = unsafe { tile_ptr.add(wi * 64) };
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
                    if total > CAP as u64 && t2 - tz > MAX_RUN_SYMS + 1 {
                        unsafe { self.maximal.set_len(out_ptr.offset_from(out0) as usize) };
                        return Err(ErrorKind::RunTooLong);
                    }
                    emit_max_inline!(c, total);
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
                                unsafe { self.maximal.set_len(out_ptr.offset_from(out0) as usize) };
                                return Err(ErrorKind::RunTooLong);
                            }
                            let from = q + 1;
                            let bits = unsafe {
                                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                                    >> (from & 7)
                            };
                            let total = _bzhi_u64(bits, span as u32);
                            emit_max_inline!(c, total);
                            tz = t;
                            after = unsafe { *onep.add(wi) >> 1 };
                            spw = unsafe { tile_ptr.add(wi * 64) };
                        }
                        None => {
                            last_byte = c;
                            last_pos = q;
                            break;
                        }
                    }
                }
            }

            let tail_syms = tlen - 1 - last_pos;
            if tail_syms > MAX_RUN_SYMS {
                unsafe { self.maximal.set_len(out_ptr.offset_from(out0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let tail_bits = if tail_syms == 0 {
                0
            } else {
                let from = last_pos + 1;
                let w_idx = from >> 6;
                let sh = from & 63;
                let lo = one[w_idx] >> sh;
                let comb = if sh + tail_syms > 64 {
                    lo | (one[w_idx + 1] << (64 - sh))
                } else {
                    lo
                };
                comb & ((1u64 << tail_syms) - 1)
            };
            open_byte = last_byte;
            has_open = true;
            carry_syms = tail_syms;
            carry_bits = tail_bits;
            tile_off += tlen;
        }

        if is_final {
            let run_add = carry_bits + (1u64 << carry_syms) - 1;
            let open_total = if has_open { 1 + run_add } else { run_add };
            if open_total > 0 {
                emit_max_inline!(open_byte, open_total);
            }
            carry_syms = 0;
            carry_bits = 0;
        }

        unsafe {
            self.maximal.set_len(out_ptr.offset_from(out0) as usize);
            _mm_storeu_si128(self.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_storeu_si128(self.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.tail = t64.0;
        self.counts = cnt;
        self.open_byte = open_byte;
        self.has_open = has_open;
        self.carry_syms = carry_syms;
        self.carry_bits = carry_bits;
        self.big_rows = big_rows;
        self.patches.clear();

        if is_final {
            self.finalize_rows()?;
        }
        Ok(())
    }

    /// Focused AVX2 L2-buffer sweep for `Column` (`ll: Vec<u8>`) with stack-local `cnt` and
    /// block-pre-reserved `ll` (ZERO inner reserves or `&mut self` calls!).
    ///
    /// # Safety
    /// Caller guarantees AVX2+BMI1+BMI2+LZCNT+POPCNT.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush_l2_column_avx2(&mut self, len: usize, is_final: bool) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;

        let max_len = self.max_len;
        // The unchecked `ll` writes below are bounded by `max_len`; they need this absolute floor.
        crate::ensure_capacity(&mut self.ll, max_len + 16);

        let mut f0 = unsafe { _mm_loadu_si128(self.front.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_loadu_si128(self.front.as_ptr().add(16) as *const __m128i) };
        #[repr(align(64))]
        struct Tail64([u8; 224]);
        let mut t64 = Tail64(self.tail);
        let tail_ptr = t64.0.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();

        let mut cnt = self.counts;
        let mut lit = [0u64; TILE_WORDS];
        let mut one = [0u64; TILE_WORDS];

        let mut open_byte = self.open_byte;
        let mut has_open = self.has_open;
        let mut carry_syms = self.carry_syms;
        let mut carry_bits = self.carry_bits;

        let ll0 = self.ll.as_mut_ptr();
        let ll_end = unsafe { ll0.add(max_len) };
        let mut ll_ptr = unsafe { ll0.add(self.ll.len()) };

        let mut patch_idx = 0usize;
        let mut tile_off = 0usize;
        while tile_off < len {
            let tlen = (len - tile_off).min(TILE_LEN);
            let tile_ptr = unsafe { self.buf.bytes.as_ptr().add(tile_off) };
            let n_words = unsafe {
                prescan_tile_avx2(
                    tile_ptr,
                    tlen,
                    tile_off,
                    &self.patches,
                    &mut patch_idx,
                    &mut lit,
                    &mut one,
                )
            };

            let mut wi = 0usize;
            let mut w = lit[0];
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

            let q_lead = first_lit.unwrap_or(tlen);
            let total_lead = carry_syms + q_lead;
            if total_lead > MAX_RUN_SYMS {
                unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let lead_bits = if q_lead == 0 {
                carry_bits
            } else {
                let b = one[0] & ((1u64 << q_lead) - 1);
                carry_bits | (b << carry_syms)
            };

            let Some(first_pos) = first_lit else {
                carry_syms = total_lead;
                carry_bits = lead_bits;
                tile_off += tlen;
                continue;
            };

            let run_add = lead_bits + (1u64 << total_lead) - 1;
            let prev_total = (if has_open { 1 + run_add } else { run_add }) as usize;
            if prev_total > 0 {
                let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                if cur + prev_total > max_len {
                    unsafe { self.ll.set_len(cur) };
                    return Err(ErrorKind::BlockTooLong);
                }
                unsafe {
                    std::ptr::write_bytes(ll_ptr, open_byte, prev_total);
                    ll_ptr = ll_ptr.add(prev_total);
                }
                cnt[open_byte as usize] += prev_total as u32;
            }

            let litp = lit.as_ptr();
            let onep = one.as_ptr();
            let last_word = n_words - 1;
            let mut tz = first_pos & 63;
            let mut after = one[wi] >> 1;
            let mut spw = unsafe { tile_ptr.add(wi * 64) };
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
                            unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                            return Err(ErrorKind::BlockTooLong);
                        }
                        unsafe {
                            *ll_ptr = c;
                            ll_ptr = ll_ptr.add(1);
                        }
                        cnt[c as usize] += 1;
                    } else {
                        if span > MAX_RUN_SYMS + 1 {
                            unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                            return Err(ErrorKind::RunTooLong);
                        }
                        let total = (_bzhi_u64(after, t2 as u32) >> tz) as usize;
                        let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                        if cur + total > max_len {
                            unsafe { self.ll.set_len(cur) };
                            return Err(ErrorKind::BlockTooLong);
                        }
                        unsafe {
                            std::ptr::write_bytes(ll_ptr, c, total);
                            ll_ptr = ll_ptr.add(total);
                        }
                        cnt[c as usize] += total as u32;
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
                                    unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                                    return Err(ErrorKind::BlockTooLong);
                                }
                                unsafe {
                                    *ll_ptr = c;
                                    ll_ptr = ll_ptr.add(1);
                                }
                                cnt[c as usize] += 1;
                            } else {
                                if span > MAX_RUN_SYMS + 1 {
                                    unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                                    return Err(ErrorKind::RunTooLong);
                                }
                                let from = q + 1;
                                let bits = unsafe {
                                    ((onep as *const u8).add(from >> 3) as *const u64)
                                        .read_unaligned()
                                        >> (from & 7)
                                };
                                let total = _bzhi_u64(bits, span as u32) as usize;
                                let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                                if cur + total > max_len {
                                    unsafe { self.ll.set_len(cur) };
                                    return Err(ErrorKind::BlockTooLong);
                                }
                                unsafe {
                                    std::ptr::write_bytes(ll_ptr, c, total);
                                    ll_ptr = ll_ptr.add(total);
                                }
                                cnt[c as usize] += total as u32;
                            }
                            tz = t;
                            after = unsafe { *onep.add(wi) >> 1 };
                            spw = unsafe { tile_ptr.add(wi * 64) };
                        }
                        None => {
                            last_byte = c;
                            last_pos = q;
                            break;
                        }
                    }
                }
            }

            let tail_syms = tlen - 1 - last_pos;
            if tail_syms > MAX_RUN_SYMS {
                unsafe { self.ll.set_len(ll_ptr.offset_from(ll0) as usize) };
                return Err(ErrorKind::RunTooLong);
            }
            let tail_bits = if tail_syms == 0 {
                0
            } else {
                let from = last_pos + 1;
                let w_idx = from >> 6;
                let sh = from & 63;
                let lo = one[w_idx] >> sh;
                let comb = if sh + tail_syms > 64 {
                    lo | (one[w_idx + 1] << (64 - sh))
                } else {
                    lo
                };
                comb & ((1u64 << tail_syms) - 1)
            };
            open_byte = last_byte;
            has_open = true;
            carry_syms = tail_syms;
            carry_bits = tail_bits;
            tile_off += tlen;
        }

        if is_final {
            let run_add = carry_bits + (1u64 << carry_syms) - 1;
            let open_total = (if has_open { 1 + run_add } else { run_add }) as usize;
            if open_total > 0 {
                let cur = unsafe { ll_ptr.offset_from(ll0) as usize };
                if cur + open_total > max_len {
                    unsafe { self.ll.set_len(cur) };
                    return Err(ErrorKind::BlockTooLong);
                }
                unsafe {
                    std::ptr::write_bytes(ll_ptr, open_byte, open_total);
                    ll_ptr = ll_ptr.add(open_total);
                }
                cnt[open_byte as usize] += open_total as u32;
            }
            carry_syms = 0;
            carry_bits = 0;
        }

        let new_len = unsafe { ll_ptr.offset_from(ll0) as usize };
        unsafe {
            self.ll.set_len(new_len);
            _mm_storeu_si128(self.front.as_mut_ptr() as *mut __m128i, f0);
            _mm_storeu_si128(self.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        }
        self.tail = t64.0;
        self.counts = cnt;
        self.open_byte = open_byte;
        self.has_open = has_open;
        self.carry_syms = carry_syms;
        self.carry_bits = carry_bits;
        self.patches.clear();

        if is_final {
            self.total_rows = new_len;
        }
        Ok(())
    }
}

/// Variant `V4` using caller-owned `FusedScanScratch` (zero per-block `Box` allocation!).
pub fn read_item_v4_l2_with_scan(
    data: &[u8],
    start_bit: u64,
    level: u32,
    scan: &mut crate::fused_huff::FusedScanScratch,
    st: &mut V4L2Scratch,
) -> Result<FusedItem, ErrorKind> {
    struct L2Adapter<'a> {
        st: &'a mut V4L2Scratch,
        len: usize,
    }
    impl<'a> crate::fused_huff::ChunkSink for L2Adapter<'a> {
        fn begin_block(
            &mut self,
            seq_to_unseq: &[u8; 256],
            _n_in_use: usize,
            max_len: usize,
            n_sel: usize,
        ) {
            self.len = 0;
            self.st.patches.clear();
            self.st.runs.clear();
            self.st.maximal.clear();
            self.st.ll.clear();
            self.st.counts = [0; 256];
            self.st.total_rows = 0;
            self.st.total_syms = 0;
            self.st.front.copy_from_slice(&seq_to_unseq[..32]);
            self.st.tail.copy_from_slice(&seq_to_unseq[32..256]);
            self.st.open_byte = seq_to_unseq[0];
            self.st.has_open = false;
            self.st.carry_syms = 0;
            self.st.carry_bits = 0;
            self.st.big_rows = 0;
            self.st.max_len = max_len;
            self.st.slack = max_len / CAP as usize + 1;
            let est_syms = n_sel.saturating_mul(50);
            self.st.route = match self.st.mode {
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
            if self.st.route == BlockRoute::Column {
                let cap_hint = max_len.saturating_add(16);
                let c = self.st.ll.capacity();
                if c < cap_hint {
                    self.st.ll.reserve(cap_hint - c);
                }
            } else if self.st.emit_maximal {
                let cap_hint = est_syms.min(max_len).saturating_add(128);
                let c = self.st.maximal.capacity();
                if c < cap_hint {
                    self.st.maximal.reserve(cap_hint - c);
                }
            } else {
                let cap_hint = est_syms.min(max_len).saturating_add(self.st.slack + 128);
                let c = self.st.runs.capacity();
                if c < cap_hint {
                    self.st.runs.reserve(cap_hint - c);
                }
            }
        }

        fn flush_chunk(
            &mut self,
            chunk: &[u8; crate::fused_huff::CHUNK_LEN],
            len: usize,
            patches: &[u16],
            is_final: bool,
        ) -> Result<(), ErrorKind> {
            let base = self.len;
            if base + len > L2_STOP && base > 0 {
                self.st.flush_l2(base, false)?;
                self.len = 0;
            }
            let base = self.len;
            self.st.buf.bytes[base..base + len].copy_from_slice(&chunk[..len]);
            for &p in patches {
                self.st.patches.push((base + p as usize) as u32);
            }
            self.len = base + len;
            if is_final || self.len >= L2_STOP {
                let cur = self.len;
                self.len = 0;
                self.st.flush_l2(cur, is_final)?;
            }
            Ok(())
        }
    }

    let mut adapter = L2Adapter { st, len: 0 };
    crate::fused_huff::read_item_fused(data, start_bit, level, scan, &mut adapter)
}
