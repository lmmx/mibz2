#![deny(unsafe_op_in_unsafe_fn)]
//! Direct zero-`syms` composed Huffman + RLE2 + AVX2 MTF acquisition engines:
//! - `F1`: L1d micro-chunked `u8`-bitmap fused Huffman (`K<=3`, 4 KiB LUT) -> AVX2 MTF -> `Runs`/`ll`
//! - `F2a`: Direct register-fused collective RLE2+literal action LUT (`B=10`, 8 KiB) -> AVX2 MTF -> `Runs`
//! - `F2b<B>`: Pre-bitmapped literal-packed collective LUT (`B=10` 8 KiB / `B=11` 16 KiB, `K<=8`,
//!   `<=3` literals) accumulating `lit_mask`/`one_mask` directly in `u128` registers + sequential
//!   L1d `lits[]` (`0u8` in-band sentinel for `sym==256`) -> Pass 2 AVX2 MTF -> `Runs`/`ll`
//! - `F3`: End-to-end fused Huffman -> RLE2 -> AVX2 MTF -> `OpenCells::FoldSink` (zero `syms`,
//!   zero bitmaps, zero `runs: Vec<u16>`, zero `CAP=127` cut/re-merge)
//!
//! All arms charge full header parsing, selector MTF, Huffman table construction, entropy/RLE2/MTF,
//! and preserve exact `ErrorKind` precedence (including Huffman errors over `RunTooLong`/`BlockTooLong`).

use crate::bits::{Bits, Reg};
use crate::block::{BLOCK_MAGIC, END_MAGIC};
use crate::huff::{Huff, Patches, CHUNK_LEN, CNT_SH, GROUP, LUT_BITS, MAX_ALPHA, SYM1, SYM256};
use crate::runs::Runs;
use crate::ErrorKind;

const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
const CAP: u32 = 127;
const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;

/// Output of a fused block read: either a stream end CRC, or a decoded block whose
/// RLE2+MTF front has already executed into either `Runs` (runs-route) or `ll`+`counts` (column-route).
pub enum FusedItem {
    End(u32),
    Block(FusedBlockMeta),
}

#[derive(Clone, Copy, Debug)]
pub struct FusedBlockMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub max_len: usize,
    pub n: usize,
    pub is_runs: bool,
    pub syms_decoded: usize,
    pub lut_steps: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusedMode {
    F1,
    F2a,
    F2b10,
    F2b11,
}

/// Packed `(c << 24) | width` batch size for `F3` (`OpenCells::FoldSink`).
pub const F3_BATCH_CAP: usize = 1056;

/// Parsed block header shared across all fused arms (exact `block.rs` parity).
pub(crate) struct ParsedHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub max_len: usize,
    pub seq_to_unseq: [u8; 256],
    pub n_in_use: usize,
    pub alpha: usize,
    pub eob: u16,
    pub n_groups: usize,
    pub n_sel: usize,
    pub n_runs: usize,
    pub used_groups: u8,
    pub lens: [[u8; MAX_ALPHA]; MAX_GROUPS],
}

#[inline(always)]
fn cold() {}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

#[inline(always)]
fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    if n_sel <= MAX_SELECTORS && r.pos.saturating_add(n_sel + 8) <= data_len {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        let mut g = mtf_take(&mut mtf, j);
        let mut run = 1usize;
        let mut rem = n_sel - 1;
        while rem > 0 {
            if r.live < 8 {
                r.refill(data);
            }
            let k = r.buf.leading_zeros().min(r.live).min(rem as u32);
            r.skip_short(k);
            run += k as usize;
            rem -= k as usize;
            if rem == 0 || r.live < 8 {
                continue;
            }
            let j = (!r.buf).leading_zeros() as usize;
            if j >= n_groups {
                r.skip_short(n_groups as u32);
                return Err(ErrorKind::BadSelector);
            }
            r.skip_short((j + 1) as u32);
            rem -= 1;
            runs[n_runs] = (g, run as u16);
            n_runs += 1;
            used |= 1u8 << g;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        return Ok((n_runs, used));
    }
    let mut cur_g = 0u8;
    let mut cur_run = 0u16;
    for i in 0..n_sel {
        let mut j = 0usize;
        while r.bit(data) {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
        }
        if r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        let g = mtf_take(&mut mtf, j);
        if i < MAX_SELECTORS {
            if cur_run == 0 {
                cur_g = g;
                cur_run = 1;
                used |= 1u8 << g;
            } else if g == cur_g {
                cur_run += 1;
            } else {
                runs[n_runs] = (cur_g, cur_run);
                n_runs += 1;
                cur_g = g;
                cur_run = 1;
                used |= 1u8 << g;
            }
        }
    }
    if cur_run > 0 {
        runs[n_runs] = (cur_g, cur_run);
        n_runs += 1;
    }
    Ok((n_runs, used))
}

#[derive(Clone, Copy)]
struct MultiDelta {
    offs: [i8; 8],
    count: u8,
    bits: u8,
    min_off: i8,
    max_off: i8,
    net: i8,
}

const fn build_delta_lut() -> [MultiDelta; 256] {
    let mut lut = [MultiDelta {
        offs: [0; 8],
        count: 0,
        bits: 0,
        min_off: 0,
        max_off: 0,
        net: 0,
    }; 256];
    let mut p = 0usize;
    while p < 256 {
        let mut e = MultiDelta {
            offs: [0; 8],
            count: 0,
            bits: 0,
            min_off: 0,
            max_off: 0,
            net: 0,
        };
        let mut bit = 0usize;
        let mut off = 0i8;
        let mut lo = 0i8;
        let mut hi = 0i8;
        while bit < 8 {
            let mut b = bit;
            let mut o = off;
            let mut ended = false;
            while b < 8 {
                let first = (p >> (7 - b)) & 1;
                b += 1;
                if first == 0 {
                    ended = true;
                    break;
                }
                if b == 8 {
                    break;
                }
                let second = (p >> (7 - b)) & 1;
                b += 1;
                o += if second == 1 { -1 } else { 1 };
                if o < lo {
                    lo = o;
                }
                if o > hi {
                    hi = o;
                }
            }
            if !ended {
                break;
            }
            e.offs[e.count as usize] = o;
            e.count += 1;
            e.bits = b as u8;
            e.min_off = lo;
            e.max_off = hi;
            e.net = o;
            bit = b;
            off = o;
        }
        lut[p] = e;
        p += 1;
    }
    lut
}

static DELTA_LUT: [MultiDelta; 256] = build_delta_lut();

#[inline(always)]
fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let data_len = data.len();
    let alpha = lens.len();
    let mut curr = r.bits(data, 5) as i32;
    let mut i = 0usize;
    while i < alpha {
        if r.live < 8 {
            r.refill(data);
        }
        if i + 8 <= alpha && r.pos <= data_len {
            let e = &DELTA_LUT[(r.buf >> 56) as usize];
            if e.count != 0 && curr + e.min_off as i32 >= 1 && curr + e.max_off as i32 <= 20 {
                let base = curr as u8;
                for (d, &o) in lens[i..i + 8].iter_mut().zip(&e.offs) {
                    *d = base.wrapping_add(o as u8);
                }
                curr += e.net as i32;
                r.skip_short(e.bits as u32);
                i += e.count as usize;
                continue;
            }
        }
        if (r.buf >> 63) == 0 && (1..=20).contains(&curr) {
            r.skip_short(1);
            lens[i] = curr as u8;
            i += 1;
            continue;
        }
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if !r.bit(data) {
                break;
            }
            if r.bit(data) {
                curr -= 1;
            } else {
                curr += 1;
            }
            if r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        lens[i] = curr as u8;
        i += 1;
    }
    Ok(())
}

/// Parse magic + block header + selectors + code lengths, identical to `block::read_item_with_scratch`.
pub(crate) fn parse_header<'a>(
    br: &mut Bits<'a>,
    level: u32,
    runs_buf: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<Result<ParsedHeader, u32>, ErrorKind> {
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(Err(br.bits(32)));
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }
    let (data, mut r) = br.parts();
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err(ErrorKind::BadSelectors);
    }
    let (n_runs, used_groups) = match read_selectors(&mut r, data, n_groups, n_sel, runs_buf) {
        Ok(v) => v,
        Err(k) => {
            br.set(r);
            return Err(k);
        }
    };
    let mut lens = [[0u8; MAX_ALPHA]; MAX_GROUPS];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[g][..alpha]) {
            br.set(r);
            return Err(k);
        }
    }
    br.set(r);
    Ok(Ok(ParsedHeader {
        crc,
        orig_ptr,
        max_len,
        seq_to_unseq,
        n_in_use,
        alpha,
        eob: (alpha - 1) as u16,
        n_groups,
        n_sel,
        n_runs,
        used_groups,
        lens,
    }))
}

// ============================================================================
// Shared 2-level AVX2 MTF state (matching src/runs.rs STEPS exactly)
// ============================================================================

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

/// SAFETY: AVX2; `tail` is 64-byte aligned with 224 initialized bytes; `t < 224`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn second_level(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    // SAFETY: `t < 224` and `tail` holds 224 initialized bytes, 64-byte aligned.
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

/// Persistent MTF+RLE2 consumer state across L1d micro-chunks.
/// Keeps `list[0..256]` 64-byte aligned so `f0` (`0..16`), `f1` (`16..32`), and `tail` (`32..256`)
/// reload into XMM registers cleanly at chunk boundaries with zero `vzeroupper` interference in Huffman.
#[repr(C, align(64))]
struct AlignedMtfBuf {
    f0: [u8; 16],
    f1: [u8; 16],
    tail: [u8; 224],
}

pub(crate) struct ChunkMtfState {
    buf: AlignedMtfBuf,
    open_byte: u8,
    open_run: u64,
    run_shift: u32,
    total_rows: u64,
    max_len: usize,
    slack: usize,
    big: u64,
    has_256: bool,
    cnt: [u32; 256],
    column_mode: bool,
    chunks_seen: usize,
    mtf_err: Option<ErrorKind>,
}

impl ChunkMtfState {
    #[inline]
    fn init(&mut self, s2u: &[u8; 256], max_len: usize, force_runs: bool, has_256: bool) {
        self.buf.f0.copy_from_slice(&s2u[0..16]);
        self.buf.f1.copy_from_slice(&s2u[16..32]);
        self.buf.tail.copy_from_slice(&s2u[32..256]);
        self.open_byte = s2u[0];
        self.open_run = 0;
        self.run_shift = 0;
        self.total_rows = 0;
        self.max_len = max_len;
        self.slack = max_len / CAP as usize + 1;
        self.big = 0;
        self.has_256 = has_256;
        self.cnt = [0u32; 256];
        self.column_mode = !force_runs && max_len >= (1 << 24);
        self.chunks_seen = 0;
        self.mtf_err = None;
    }

    #[inline(always)]
    fn emit_run_into_runs(
        &mut self,
        c: u8,
        total: u64,
        runs_vec: &mut Vec<u16>,
    ) -> Result<(), ErrorKind> {
        let new_rows = self.total_rows + total;
        if new_rows > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = new_rows;
        self.cnt[c as usize] += total as u32;
        if total <= CAP as u64 {
            runs_vec.push(((c as u16) << 8) | (total as u16));
        } else {
            let mut left = total;
            while left > 0 {
                let take = left.min(CAP as u64);
                runs_vec.push(((c as u16) << 8) | (take as u16));
                left -= take;
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn emit_run_into_ll(
        &mut self,
        c: u8,
        total: u64,
        ll: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        let new_rows = self.total_rows + total;
        if new_rows > self.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        self.total_rows = new_rows;
        self.cnt[c as usize] += total as u32;
        ll.resize(new_rows as usize, c);
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn switch_runs_to_column(&mut self, runs_vec: &mut Vec<u16>, ll: &mut Vec<u8>) {
        let mut total = 0u64;
        for &rec in runs_vec.iter() {
            total += (rec & 0xff) as u64;
        }
        if total > self.max_len as u64 {
            self.mtf_err = Some(ErrorKind::BlockTooLong);
            return;
        }
        self.total_rows = total;
        ll.clear();
        ll.reserve(self.max_len);
        for &rec in runs_vec.iter() {
            let c = (rec >> 8) as u8;
            let len = (rec & 0xff) as usize;
            ll.resize(ll.len() + len, c);
        }
        runs_vec.clear();
        self.column_mode = true;
    }

    #[cold]
    #[inline(never)]
    fn check_chunk0_column(
        &mut self,
        lit: &[u64; 20],
        len: usize,
        runs_vec: &mut Vec<u16>,
        ll: &mut Vec<u8>,
    ) {
        let last = len / 64;
        let mut lit_cnt = 0usize;
        for wi in 0..=last {
            lit_cnt += lit[wi].count_ones() as usize;
        }
        let run_syms = len.saturating_sub(lit_cnt);
        if run_syms * 32 < len {
            self.switch_runs_to_column(runs_vec, ll);
        }
    }

    #[cold]
    #[inline(never)]
    fn reserve_runs_cold(&mut self, runs_vec: &mut Vec<u16>, need: usize) {
        if runs_vec.capacity() - runs_vec.len() < need {
            runs_vec.reserve(need);
        }
    }

    /// Consume precomputed L1d bitmaps `lit[..n_words]` / `one[..n_words]` + literal source
    /// (`chunk` indexed by symbol position when `SEQ_LITS == false`, or sequential `lits[]` when
    /// `SEQ_LITS == true`).
    ///
    /// Invariant: bit `len` of `one` MUST be set to 1, and 2 trailing zero words exist past `len/64`.
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn drain_bitmaps_avx2<const SEQ_LITS: bool>(
        &mut self,
        lit: &[u64; 20],
        one: &[u64; 20],
        lits_or_chunk: &[u8],
        len: usize,
        is_eob: bool,
        allow_column_switch: bool,
        runs_vec: &mut Vec<u16>,
        ll: &mut Vec<u8>,
    ) {
        if self.mtf_err.is_some() {
            return;
        }
        if allow_column_switch && !self.column_mode && self.chunks_seen == 0 && !is_eob && len >= 256 {
            self.check_chunk0_column(lit, len, runs_vec, ll);
        }
        self.chunks_seen += 1;

        if !self.column_mode {
            // Ensure `runs_vec` has enough room for this chunk + all remaining long-run slack.
            // Pre-reserved once per block in `read_item_f1`/`read_item_f2b`, so cold path never fires.
            let need = len + self.slack + 4;
            if runs_vec.capacity() - runs_vec.len() < need {
                self.reserve_runs_cold(runs_vec, need);
            }
            if !self.has_256 {
                unsafe {
                    self.drain_bitmaps_runs_avx2::<SEQ_LITS, false>(
                        lit,
                        one,
                        lits_or_chunk,
                        len,
                        is_eob,
                        runs_vec,
                    );
                }
            } else {
                unsafe {
                    self.drain_bitmaps_runs_avx2::<SEQ_LITS, true>(
                        lit,
                        one,
                        lits_or_chunk,
                        len,
                        is_eob,
                        runs_vec,
                    );
                }
            }
            if allow_column_switch && !is_eob && self.mtf_err.is_none() && 4 * runs_vec.len() > 3 * self.max_len {
                self.switch_runs_to_column(runs_vec, ll);
            }
        } else {
            unsafe {
                self.drain_bitmaps_col_avx2::<SEQ_LITS>(lit, one, lits_or_chunk, len, is_eob, ll);
            }
        }
    }

    /// Zero-`vzeroupper`, zero-call Runs-mode AVX2 MTF chunk drainer matching `src/runs.rs::front_avx2`.
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available; `runs_vec` has at least
    /// `len + self.slack + 4` spare slots reserved.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn drain_bitmaps_runs_avx2<const SEQ_LITS: bool, const HAS_256: bool>(
        &mut self,
        lit: &[u64; 20],
        one: &[u64; 20],
        lits_or_chunk: &[u8],
        len: usize,
        is_eob: bool,
        runs_vec: &mut Vec<u16>,
    ) {
        use std::arch::x86_64::*;

        let out_base = runs_vec.as_mut_ptr();
        let mut out = unsafe { out_base.add(runs_vec.len()) };
        let max_len = self.max_len as u64;
        let mut slack = self.slack;
        let mut big = self.big;
        let cnt = &mut self.cnt;

        macro_rules! long_rec {
            ($c:expr, $total:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                big += total;
                if more > slack || big > max_len {
                    self.mtf_err = Some(ErrorKind::BlockTooLong);
                    self.slack = slack;
                    self.big = big;
                    unsafe {
                        runs_vec.set_len(out.offset_from(out_base) as usize);
                    }
                    return;
                }
                slack -= more;
                cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let take = left.min(CAP as u64);
                    unsafe {
                        *out = ((c << 8) | take) as u16;
                        out = out.add(1);
                    }
                    left -= take;
                }
            }};
        }

        macro_rules! emit_rec {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                if total > CAP as u64 {
                    if $span > 22 {
                        self.mtf_err = Some(ErrorKind::RunTooLong);
                        self.slack = slack;
                        self.big = big;
                        unsafe {
                            runs_vec.set_len(out.offset_from(out_base) as usize);
                        }
                        return;
                    }
                    long_rec!(c, total);
                } else {
                    unsafe {
                        *(out as *mut u8) = total as u8;
                        *(out as *mut u8).add(1) = c as u8;
                        out = out.add(1);
                    }
                    cnt[c as usize] += total as u32;
                }
            }};
        }

        if len == 0 {
            if is_eob && self.open_run > 0 {
                let c = self.open_byte as u64;
                let total = self.open_run;
                if total <= CAP as u64 {
                    unsafe {
                        *(out as *mut u8) = total as u8;
                        *(out as *mut u8).add(1) = c as u8;
                        out = out.add(1);
                    }
                    cnt[c as usize] += total as u32;
                } else {
                    long_rec!(c, total);
                }
                self.open_run = 0;
                self.run_shift = 0;
                self.slack = slack;
                self.big = big;
                unsafe {
                    runs_vec.set_len(out.offset_from(out_base) as usize);
                }
            }
            return;
        }

        let last = len / 64;
        let litp = lit.as_ptr();
        let onep = one.as_ptr();
        let srcp = lits_or_chunk.as_ptr();
        let mut seq_i = 0usize;

        let (mut wi, mut w) = (0usize, unsafe { *litp });
        macro_rules! seek {
            () => {{
                loop {
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = unsafe { *litp.add(wi) };
                }
            }};
        }
        macro_rules! count_between {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = unsafe {
                    ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                        >> (from & 7)
                };
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        // Step 1: leading run digits before first literal in this chunk
        let first = seek!();
        let q_lead = first.map_or(len, |t| wi * 64 + t);
        if q_lead > 0 {
            if self.run_shift + q_lead as u32 > 21 {
                self.mtf_err = Some(ErrorKind::RunTooLong);
                return;
            }
            let add_digits = _bzhi_u64(unsafe { *onep }, q_lead as u32 + 1) - 1;
            self.open_run += add_digits << self.run_shift;
            self.run_shift += q_lead as u32;
        }
        let Some(mut tz) = first else {
            if is_eob && self.open_run > 0 {
                let c = self.open_byte as u64;
                let total = self.open_run;
                if total <= CAP as u64 {
                    unsafe {
                        *(out as *mut u8) = total as u8;
                        *(out as *mut u8).add(1) = c as u8;
                        out = out.add(1);
                    }
                    cnt[c as usize] += total as u32;
                } else {
                    long_rec!(c, total);
                }
                self.open_run = 0;
                self.run_shift = 0;
                self.slack = slack;
                self.big = big;
                unsafe {
                    runs_vec.set_len(out.offset_from(out_base) as usize);
                }
            }
            return;
        };

        // First literal closes any previous open run (inline, zero non-AVX2 calls!)
        if self.open_run > 0 {
            let c = self.open_byte as u64;
            let total = self.open_run;
            if total <= CAP as u64 {
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            } else {
                long_rec!(c, total);
            }
            self.open_run = 0;
            self.run_shift = 0;
        }

        // Load persistent MTF state into XMM registers (zero calls from here to exit!)
        let mut f0 = unsafe { _mm_load_si128(self.buf.f0.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(self.buf.f1.as_ptr() as *const __m128i) };
        let tail = self.buf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let mut after = unsafe { *onep.add(wi) } >> 1;
        let mut spw = unsafe { srcp.add(wi * 64) };

        loop {
            let s = if SEQ_LITS {
                let b = unsafe { *srcp.add(seq_i) } as usize;
                seq_i += 1;
                b
            } else {
                unsafe { *spw.add(tz) as usize }
            };
            let is_fast = if HAS_256 {
                (s as u8).wrapping_sub(2) < 31
            } else {
                s < 33
            };
            if is_fast {
                unsafe {
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                let nn = if HAS_256 && s == 0 { 255usize } else { s - 1 };
                let v = unsafe { second_level(tail, nn - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit_rec!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        if q2 - q > 22 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            self.slack = slack;
                            self.big = big;
                            unsafe {
                                runs_vec.set_len(out.offset_from(out_base) as usize);
                                _mm_store_si128(self.buf.f0.as_mut_ptr() as *mut __m128i, f0);
                                _mm_store_si128(self.buf.f1.as_mut_ptr() as *mut __m128i, f1);
                            }
                            return;
                        }
                        emit_rec!(c, count_between!(q, q2), q2 - q);
                        tz = t;
                        after = unsafe { *onep.add(wi) } >> 1;
                        if !SEQ_LITS {
                            spw = unsafe { srcp.add(wi * 64) };
                        }
                    }
                    None => {
                        let tail_digits = len - 1 - q;
                        if tail_digits > 21 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            self.slack = slack;
                            self.big = big;
                            unsafe {
                                runs_vec.set_len(out.offset_from(out_base) as usize);
                                _mm_store_si128(self.buf.f0.as_mut_ptr() as *mut __m128i, f0);
                                _mm_store_si128(self.buf.f1.as_mut_ptr() as *mut __m128i, f1);
                            }
                            return;
                        }
                        let total = count_between!(q, len);
                        if is_eob {
                            emit_rec!(c, total, tail_digits + 1);
                            self.open_run = 0;
                            self.run_shift = 0;
                        } else {
                            self.open_byte = c as u8;
                            self.open_run = total;
                            self.run_shift = tail_digits as u32;
                        }
                        break;
                    }
                }
            }
        }
        self.slack = slack;
        self.big = big;
        unsafe {
            runs_vec.set_len(out.offset_from(out_base) as usize);
            _mm_store_si128(self.buf.f0.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(self.buf.f1.as_mut_ptr() as *mut __m128i, f1);
        }
    }

    /// Cold Column-mode AVX2 MTF chunk drainer (for high-entropy blocks like `random.bz2`).
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[cold]
    #[inline(never)]
    unsafe fn drain_bitmaps_col_avx2<const SEQ_LITS: bool>(
        &mut self,
        lit: &[u64; 20],
        one: &[u64; 20],
        lits_or_chunk: &[u8],
        len: usize,
        is_eob: bool,
        ll: &mut Vec<u8>,
    ) {
        use std::arch::x86_64::*;
        if len == 0 {
            if is_eob && self.open_run > 0 {
                if let Err(e) = self.emit_run_into_ll(self.open_byte, self.open_run, ll) {
                    self.mtf_err = Some(e);
                }
                self.open_run = 0;
                self.run_shift = 0;
            }
            return;
        }
        let last = len / 64;
        let litp = lit.as_ptr();
        let onep = one.as_ptr();
        let srcp = lits_or_chunk.as_ptr();
        let mut seq_i = 0usize;

        let (mut wi, mut w) = (0usize, lit[0]);
        macro_rules! seek {
            () => {{
                loop {
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = unsafe { *litp.add(wi) };
                }
            }};
        }
        macro_rules! count_between {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = unsafe {
                    ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                        >> (from & 7)
                };
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        let first = seek!();
        let q_lead = first.map_or(len, |t| wi * 64 + t);
        if q_lead > 0 {
            if self.run_shift + q_lead as u32 > 21 {
                self.mtf_err = Some(ErrorKind::RunTooLong);
                return;
            }
            let add_digits = _bzhi_u64(one[0], q_lead as u32 + 1) - 1;
            self.open_run += add_digits << self.run_shift;
            self.run_shift += q_lead as u32;
        }
        let Some(mut tz) = first else {
            if is_eob && self.open_run > 0 {
                if let Err(e) = self.emit_run_into_ll(self.open_byte, self.open_run, ll) {
                    self.mtf_err = Some(e);
                }
                self.open_run = 0;
                self.run_shift = 0;
            }
            return;
        };
        if self.open_run > 0 {
            if let Err(e) = self.emit_run_into_ll(self.open_byte, self.open_run, ll) {
                self.mtf_err = Some(e);
                return;
            }
            self.open_run = 0;
            self.run_shift = 0;
        }
        if ll.capacity() < self.max_len {
            ll.reserve(self.max_len - ll.len());
        }
        let mut f0 = unsafe { _mm_load_si128(self.buf.f0.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(self.buf.f1.as_ptr() as *const __m128i) };
        let tail = self.buf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let ll_base = ll.as_mut_ptr();
        let mut n = self.total_rows as usize;
        let max_len = self.max_len;
        let cnt = &mut self.cnt;
        let mut after = unsafe { *onep.add(wi) } >> 1;
        let mut spw = unsafe { srcp.add(wi * 64) };

        macro_rules! emit_ll {
            ($c:expr, $total:expr) => {{
                let (c, total): (u8, usize) = ($c as u8, $total as usize);
                if n + total > max_len {
                    self.mtf_err = Some(ErrorKind::BlockTooLong);
                    return;
                }
                cnt[c as usize] += total as u32;
                if total == 1 {
                    unsafe { *ll_base.add(n) = c };
                } else if total <= 64 && n + 64 <= max_len {
                    let v = _mm256_set1_epi8(c as i8);
                    unsafe {
                        _mm256_storeu_si256(ll_base.add(n) as *mut __m256i, v);
                        _mm256_storeu_si256(ll_base.add(n + 32) as *mut __m256i, v);
                    }
                } else {
                    unsafe { std::ptr::write_bytes(ll_base.add(n), c, total) };
                }
                n += total;
            }};
        }

        loop {
            let s_u8 = if SEQ_LITS {
                let b = unsafe { *srcp.add(seq_i) };
                seq_i += 1;
                b
            } else {
                unsafe { *spw.add(tz) }
            };
            if s_u8.wrapping_sub(2) < 31 {
                let s = s_u8 as usize;
                unsafe {
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                let nn = if s_u8 == 0 { 255usize } else { (s_u8 as usize) - 1 };
                let v = unsafe { second_level(tail, nn - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                if t2 - tz > 22 {
                    self.mtf_err = Some(ErrorKind::RunTooLong);
                    return;
                }
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit_ll!(c, total);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        if q2 - q > 22 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            return;
                        }
                        let total = count_between!(q, q2);
                        emit_ll!(c, total);
                        tz = t;
                        after = unsafe { *onep.add(wi) } >> 1;
                        if !SEQ_LITS {
                            spw = unsafe { srcp.add(wi * 64) };
                        }
                    }
                    None => {
                        let tail_digits = len - 1 - q;
                        if tail_digits > 21 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            return;
                        }
                        let total = count_between!(q, len);
                        if is_eob {
                            emit_ll!(c, total);
                            self.open_run = 0;
                            self.run_shift = 0;
                        } else {
                            self.open_byte = c;
                            self.open_run = total;
                            self.run_shift = tail_digits as u32;
                        }
                        break;
                    }
                }
            }
        }
        self.total_rows = n as u64;
        unsafe {
            ll.set_len(n);
            _mm_store_si128(self.buf.f0.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(self.buf.f1.as_mut_ptr() as *mut __m128i, f1);
        }
    }

    /// Arm `F1` chunk consumer: L1d `u8` AVX2 bitmap extraction (`2 loads / 64 syms`, zero EOB check)
    /// -> immediately calls `drain_bitmaps_avx2::<false>`.
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn drain_u8_chunk_f1(
        &mut self,
        chunk: &[u8],
        patches: &mut Patches,
        is_eob: bool,
        allow_column_switch: bool,
        runs_vec: &mut Vec<u16>,
        ll: &mut Vec<u8>,
    ) {
        use std::arch::x86_64::*;
        if self.mtf_err.is_some() {
            patches.clear();
            return;
        }
        let len = chunk.len();
        let mut lit = [0u64; 20];
        let mut one = [0u64; 20];
        let p = chunk.as_ptr();
        let v0 = _mm256_setzero_si256();
        let vfe = _mm256_set1_epi8(0xfeu8 as i8);
        let full = len >> 6;
        for wi in 0..full {
            // SAFETY: `wi * 64 + 64 <= len`.
            let (x0, x1) = unsafe {
                (
                    _mm256_loadu_si256(p.add(wi * 64) as *const __m256i),
                    _mm256_loadu_si256(p.add(wi * 64 + 32) as *const __m256i),
                )
            };
            let runa0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let runa1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            let run0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x0, vfe), v0)) as u32;
            let run1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x1, vfe), v0)) as u32;
            lit[wi] = !((run0 as u64) | ((run1 as u64) << 32));
            one[wi] = !((runa0 as u64) | ((runa1 as u64) << 32));
        }
        let rem = len & 63;
        if rem > 0 {
            let mut l64 = 0u64;
            let mut o64 = 0u64;
            let base = full * 64;
            for t in 0..rem {
                let s = chunk[base + t];
                if s != 0 {
                    o64 |= 1u64 << t;
                    if s > 1 {
                        l64 |= 1u64 << t;
                    }
                }
            }
            lit[full] = l64;
            one[full] = o64;
        }
        // Apply rare sym==256 patches directly to bitmaps (`chunk[pos]` is already `0u8`!).
        let patch_positions = patches.positions();
        if !patch_positions.is_empty() {
            cold();
            for &pos in patch_positions {
                let pp = pos as usize;
                if pp < len {
                    lit[pp >> 6] |= 1u64 << (pp & 63);
                    one[pp >> 6] |= 1u64 << (pp & 63);
                }
            }
        }
        patches.clear();
        // Sentinel bit at `len` in `one` so trailing `count_between!(q, len)` and leading `q_lead` work identically.
        one[len >> 6] |= 1u64 << (len & 63);
        unsafe {
            self.drain_bitmaps_avx2::<false>(
                &lit,
                &one,
                chunk,
                len,
                is_eob,
                allow_column_switch,
                runs_vec,
                ll,
            );
        }
    }
}

// ============================================================================
// Arm F1: L1d Micro-Chunked Fused Huffman -> u8 AVX2 Bitmap -> MTF -> Runs/ll
// ============================================================================

const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;
const BATCH_SYMS: usize = 12;
const SINGLE_STEPS: usize = 5;

/// Reusable scratch for F1 (zero `syms: Vec<u16>`, zero heap bitmaps!).
pub struct F1Scratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
    mtf: ChunkMtfState,
}

impl Default for F1Scratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
            mtf: ChunkMtfState {
                buf: AlignedMtfBuf {
                    f0: [0; 16],
                    f1: [0; 16],
                    tail: [0; 224],
                },
                open_byte: 0,
                open_run: 0,
                run_shift: 0,
                total_rows: 0,
                max_len: 0,
                slack: 0,
                big: 0,
                has_256: false,
                cnt: [0; 256],
                column_mode: false,
                chunks_seen: 0,
                mtf_err: None,
            },
        }
    }
}

impl F1Scratch {
    #[inline]
    pub(crate) fn parse_header_into<'a>(
        &mut self,
        br: &mut Bits<'a>,
        level: u32,
    ) -> Result<Result<ParsedHeader, u32>, ErrorKind> {
        parse_header(br, level, &mut self.runs)
    }
}

/// SAFETY: BMI2 + AVX2 + BMI1 + LZCNT + POPCNT available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_run_f1(
    t: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    mtf: &mut ChunkMtfState,
    runs_vec: &mut Vec<u16>,
    ll: &mut Vec<u8>,
    target: usize,
    allow_column_switch: bool,
    syms_count: &mut usize,
    _steps_count: &mut usize,
) -> Result<bool, ErrorKind> {
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = t.eob_sym();
    let mut rem_syms = target;

    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push_pos($at);
                $place = 0;
            } else {
                let (s, after) = t.decode_entry_slow_pub($e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                let at = $at;
                if s == eob {
                    *syms_count += at + 1;
                    unsafe {
                        mtf.drain_u8_chunk_f1(
                            &chunk[..at],
                            patches,
                            true,
                            allow_column_switch,
                            runs_vec,
                            ll,
                        );
                    }
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push_pos(at);
                }
                $place = s as u8;
            }
        }};
    }

    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = t.lut[r.peek_live(LUT_BITS) as usize];
            if $refill {
                r.refill(data);
            }
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = $bk & 15;
                if $wide {
                    $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                } else {
                    $batch[idx] = (e >> SYM1) as u8;
                }
                $bk += c;
            } else {
                cold();
                slow!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }

    macro_rules! batches {
        ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
            while rem_syms >= $most {
                let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut $bk = 0usize;
                    $body
                    ck += $bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    *syms_count += ck;
                    unsafe {
                        mtf.drain_u8_chunk_f1(
                            &chunk[..ck],
                            patches,
                            false,
                            allow_column_switch,
                            runs_vec,
                            ll,
                        );
                    }
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if t.is_multi() {
        batches!(BATCH_SYMS, |batch, bk| {
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, true, true);
        });
    } else {
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            r.refill(data);
        });
    }

    while rem_syms >= 3 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = t.lut[r.peek_live(LUT_BITS) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
            ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = t.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(t.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CHUNK_STOP {
        *syms_count += ck;
        unsafe {
            mtf.drain_u8_chunk_f1(
                &chunk[..ck],
                patches,
                false,
                allow_column_switch,
                runs_vec,
                ll,
            );
        }
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

/// Read and fuse-MTF one block via Arm `F1` directly into `runs_out` (or `ll` + `counts_out` for
/// high-entropy Column blocks). Zero `syms: Vec<u16>`, zero heap bitmaps!
pub fn read_item_f1(
    br: &mut Bits,
    level: u32,
    sc: &mut F1Scratch,
    runs_out: &mut Runs,
    ll_out: &mut Vec<u8>,
    counts_out: &mut [u32; 256],
    allow_column_switch: bool,
) -> Result<FusedItem, ErrorKind> {
    let hdr = match parse_header(br, level, &mut sc.runs)? {
        Ok(h) => h,
        Err(crc) => return Ok(FusedItem::End(crc)),
    };
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_pairs, build_triples);
        }
    }
    sc.mtf.init(&hdr.seq_to_unseq, hdr.max_len, !allow_column_switch, hdr.alpha == 258);
    sc.patches.clear();
    let runs_vec = runs_out.prepare_fused();
    let cap_need = hdr.n_sel * GROUP + sc.mtf.slack + 64;
    if runs_vec.capacity() < cap_need {
        runs_vec.reserve(cap_need);
    }
    if sc.mtf.column_mode {
        ll_out.clear();
    }

    let (data, mut r) = br.parts();
    let data_len = data.len();
    let mut ck = 0usize;
    let mut syms_count = 0usize;
    let mut steps_count = 0usize;
    let mut hit_eob = false;

    for &(g, n_grp) in &sc.runs[..hdr.n_runs] {
        let mut rem = n_grp as usize;
        let t = &sc.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            // SAFETY: x86_64 host with AVX2/BMI1/BMI2/LZCNT/POPCNT (checked via Kernels / cfg).
            let done = unsafe {
                decode_run_f1(
                    t,
                    &mut r,
                    data,
                    &mut sc.chunk,
                    &mut sc.patches,
                    &mut ck,
                    &mut sc.mtf,
                    runs_vec,
                    ll_out,
                    take * GROUP,
                    allow_column_switch,
                    &mut syms_count,
                    &mut steps_count,
                )
            };
            match done {
                Ok(true) => {
                    hit_eob = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => {
                    br.set(r);
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                br.set(r);
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
        if hit_eob {
            break;
        }
    }
    br.set(r);
    if !hit_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if let Some(err) = sc.mtf.mtf_err.take() {
        return Err(err);
    }
    let is_runs = !sc.mtf.column_mode;
    let n = if is_runs {
        let sum: u64 = sc.mtf.cnt.iter().map(|&x| x as u64).sum();
        if sum > hdr.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        let n = sum as usize;
        runs_out.finish_fused(sc.mtf.cnt, n);
        n
    } else {
        *counts_out = sc.mtf.cnt;
        sc.mtf.total_rows as usize
    };
    Ok(FusedItem::Block(FusedBlockMeta {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        max_len: hdr.max_len,
        n,
        is_runs,
        syms_decoded: syms_count,
        lut_steps: steps_count,
    }))
}

// ============================================================================
// Arm F2b<B>: Pre-Bitmapped Literal-Packed Collective LUT (B=10 8 KiB / B=11 16 KiB)
// ============================================================================
// Entry layout (u64):
//   bits  0..=3  : bits_used (1..=11)
//   bits  4..=7  : sym_cnt (1..=8; 0 => slow/EOB/SYM256/BAD)
//   bits  8..=9  : lit_cnt (0..=3)
//   bits 10..=17 : lit_mask (8 bits: bit i = 1 iff sym[i] >= 2)
//   bits 18..=25 : one_mask (8 bits: bit i = 1 iff sym[i] != 0)
//   bits 26..=49 : lit0 | (lit1 << 8) | (lit2 << 16) (ONLY literals packed contiguously!)
//   When sym_cnt == 0:
//     bit 50: PB_SYM256 (low 6 bits = code_len)
//     bit 51: PB_EOB_FAST (low 6 bits = code_len)
//     bit 52: PB_BAD
//     bit 53: PB_SUB (bits 8..23 = sub_off, bits 24..27 = d_w; bits 0..7 = 0)

const PB_SYM256: u64 = 1 << 50;
const PB_EOB_FAST: u64 = 1 << 51;
const PB_BAD: u64 = 1 << 52;
const PB_SUB: u64 = 1 << 53;
const PB_SUB_CAP: usize = 1024;
const PB_SUB_BAD: u16 = 0xffff;
const PB_MAX_K: usize = 8;

/// Pre-bitmapped literal-packed Huffman table for `B`-bit root LUT (`B = 10` or `B = 11`).
pub(crate) struct PbHuff<const B: usize> {
    lut: Vec<u64>,
    /// Single-symbol fallback LUT for `rem_syms < 8` tail: `(len << 9) | sym` (`0` = slow)
    lut1: Vec<u16>,
    sub_lut: [u16; PB_SUB_CAP],
    limit: [i32; 23],
    base: [i32; 23],
    perm: [u16; MAX_ALPHA],
    min_len: u32,
    alpha: i32,
    eob: u16,
}

impl<const B: usize> Default for PbHuff<B> {
    fn default() -> Self {
        Self {
            lut: vec![0u64; 1 << B],
            lut1: vec![0u16; 1 << B],
            sub_lut: [0u16; PB_SUB_CAP],
            limit: [0; 23],
            base: [0; 23],
            perm: [0; MAX_ALPHA],
            min_len: 1,
            alpha: 0,
            eob: 0,
        }
    }
}

impl<const B: usize> PbHuff<B> {
    fn build_into(&mut self, lens: &[u8], build_multi: bool) {
        let lut_len = 1usize << B;
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        self.alpha = alpha as i32;
        self.eob = eob;

        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        self.min_len = min_l as u32;

        // Canonical base/limit/perm (exact libbzip2 / src/huff.rs layout)
        let mut pp = 0usize;
        for l in min_l..=max_l {
            for (s, &sl) in lens.iter().enumerate() {
                if sl as usize == l {
                    self.perm[pp] = s as u16;
                    pp += 1;
                }
            }
        }
        self.base = [0; 23];
        self.limit = [-1; 23];
        for &l in lens {
            self.base[l as usize + 1] += 1;
        }
        for i in 1..23 {
            self.base[i] += self.base[i - 1];
        }
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += self.base[i + 1] - self.base[i];
            self.limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in (min_l + 1)..=max_l {
            self.base[i] = ((self.limit[i - 1] + 1) << 1) - self.base[i];
        }

        // Fill single-symbol lut1 and base lut
        self.lut1.fill(0);
        self.lut.fill(0);

        let mut code = 0u32;
        for l in min_l..=max_l.min(B) {
            let shift = B - l;
            let span = 1usize << shift;
            let count = (self.limit[l] - ((code as i32) - 1)).max(0) as usize;
            let _ = count;
            for (s, &sl) in lens.iter().enumerate() {
                if sl as usize == l {
                    let start = (code as usize) << shift;
                    if start < lut_len {
                        let end = (start + span).min(lut_len);
                        let s_u16 = s as u16;
                        if s_u16 == eob {
                            let e = PB_EOB_FAST | (l as u64);
                            self.lut[start..end].fill(e);
                        } else if s_u16 > 255 {
                            let e = PB_SYM256 | (l as u64);
                            self.lut[start..end].fill(e);
                        } else {
                            let is_lit = u64::from(s_u16 >= 2);
                            let is_one = u64::from(s_u16 != 0);
                            let lit_bits = if s_u16 >= 2 { (s_u16 as u64) << 26 } else { 0 };
                            let e = (l as u64)
                                | (1u64 << 4)
                                | (is_lit << 8)
                                | (is_lit << 10)
                                | (is_one << 18)
                                | lit_bits;
                            self.lut[start..end].fill(e);
                            let e1 = ((l as u16) << 9) | s_u16;
                            self.lut1[start..end].fill(e1);
                        }
                    }
                    code += 1;
                }
            }
            code <<= 1;
        }

        // Mark invalid / oversubscribed prefixes and build SubLut for > B-bit codes
        // Any unfilled slot (`lut[idx] == 0`) is either > B-bit valid prefix or BAD.
        let mut sub_used = 0usize;
        if max_l > B {
            // Compute per-B-bit-prefix max code length for SubLut
            let mut pref_max = vec![0u8; lut_len];
            let mut c_long = 0u32;
            for l in min_l..=max_l {
                for &sl in lens {
                    if sl as usize == l {
                        if l > B {
                            let pref = (c_long >> (l - B)) as usize;
                            if pref < lut_len && (l as u8) > pref_max[pref] {
                                pref_max[pref] = l as u8;
                            }
                        }
                        c_long += 1;
                    }
                }
                c_long <<= 1;
            }
            // Allocate SubLut ranges
            for pref in 0..lut_len {
                let ml = pref_max[pref] as usize;
                if ml > B && self.lut[pref] == 0 {
                    let dw = ml - B;
                    let sz = 1usize << dw;
                    if sub_used + sz <= PB_SUB_CAP {
                        let off = sub_used;
                        self.sub_lut[off..off + sz].fill(PB_SUB_BAD);
                        self.lut[pref] = PB_SUB | ((dw as u64) << 24) | ((off as u64) << 8);
                        sub_used += sz;
                    }
                }
            }
            // Populate SubLut entries
            let mut c_long = 0u32;
            for l in min_l..=max_l {
                for (s, &sl) in lens.iter().enumerate() {
                    if sl as usize == l {
                        if l > B {
                            let pref = (c_long >> (l - B)) as usize;
                            if pref < lut_len {
                                let e = self.lut[pref];
                                if (e & PB_SUB) != 0 {
                                    let dw = ((e >> 24) & 15) as usize;
                                    let off = ((e >> 8) & 0xffff) as usize;
                                    let rem_bits = l - B;
                                    let sub_code = (c_long & ((1u32 << rem_bits) - 1)) as usize;
                                    let fill_shift = dw - rem_bits;
                                    let st = off + (sub_code << fill_shift);
                                    let en = st + (1usize << fill_shift);
                                    let val = ((rem_bits as u16) << 9) | (s as u16);
                                    self.sub_lut[st..en].fill(val);
                                }
                            }
                        }
                        c_long += 1;
                    }
                }
                c_long <<= 1;
            }
            // Mark remaining empty slots past limit[max_l] as BAD
            for pref in 0..lut_len {
                if self.lut[pref] == 0 && pref_max[pref] == 0 {
                    self.lut[pref] = PB_BAD;
                }
            }
        } else {
            for slot in &mut self.lut {
                if *slot == 0 {
                    *slot = PB_BAD;
                }
            }
        }

        // Collective multi-symbol pre-bitmapped extension: up to PB_MAX_K=8 symbols & <=3 literals!
        if build_multi && 2 * min_l <= B {
            let mask = lut_len - 1;
            for idx in 0..lut_len {
                let e0 = self.lut[idx];
                let sc0 = ((e0 >> 4) & 15) as usize;
                if sc0 == 0 {
                    continue;
                }
                let mut bits = (e0 & 15) as usize;
                let mut sc = 1usize;
                let mut lc = ((e0 >> 8) & 3) as usize;
                let mut lm = (e0 >> 10) & 0xff;
                let mut om = (e0 >> 18) & 0xff;
                let mut lits = (e0 >> 26) & 0xff_ffff;
                while bits + min_l <= B && sc < PB_MAX_K {
                    let suf = (idx << bits) & mask;
                    let e1 = self.lut1[suf];
                    if e1 == 0 {
                        break;
                    }
                    let l_next = (e1 >> 9) as usize;
                    if bits + l_next > B {
                        break;
                    }
                    let s_next = e1 & 0x1ff;
                    let is_lit = usize::from(s_next >= 2);
                    if lc + is_lit > 3 {
                        break;
                    }
                    if is_lit != 0 {
                        lm |= 1u64 << sc;
                        lits |= (s_next as u64) << (lc * 8);
                        lc += 1;
                    }
                    if s_next != 0 {
                        om |= 1u64 << sc;
                    }
                    bits += l_next;
                    sc += 1;
                }
                if sc > 1 {
                    self.lut[idx] = (bits as u64)
                        | ((sc as u64) << 4)
                        | ((lc as u64) << 8)
                        | (lm << 10)
                        | (om << 18)
                        | (lits << 26);
                }
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, e: u64, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & PB_EOB_FAST) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        }
        if (e & PB_SYM256) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        }
        if (e & PB_SUB) != 0 {
            let dw = ((e >> 24) & 15) as u32;
            let off = ((e >> 8) & 0xffff) as usize;
            let total_peek = B as u32 + dw;
            if r.live < total_peek {
                r.refill(data);
            }
            let sub_idx = ((r.buf >> (64 - total_peek)) & ((1u64 << dw) - 1)) as usize;
            let sv = self.sub_lut[off + sub_idx];
            if sv == PB_SUB_BAD {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            let rem_bits = (sv >> 9) as u32;
            r.skip_short(B as u32 + rem_bits);
            r.refill(data);
            return (Ok(sv & 0x1ff), r);
        }
        if (e & PB_BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        // Fallback canonical bit-by-bit (>B bits when SubLut filled)
        let mut zn = self.min_len as usize;
        let mut zvec = r.bits(data, zn as u32) as i32;
        while zvec > self.limit[zn] {
            zn += 1;
            if zn > 20 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zvec = (zvec << 1) | (r.bits(data, 1) as i32);
        }
        let idx = zvec - self.base[zn];
        if idx < 0 || idx >= self.alpha {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        r.refill(data);
        (Ok(self.perm[idx as usize]), r)
    }
}

pub struct F2bScratch<const B: usize> {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[PbHuff<B>; MAX_GROUPS]>,
    mtf: ChunkMtfState,
}

impl<const B: usize> Default for F2bScratch<B> {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| PbHuff::<B>::default())),
            mtf: ChunkMtfState {
                buf: AlignedMtfBuf {
                    f0: [0; 16],
                    f1: [0; 16],
                    tail: [0; 224],
                },
                open_byte: 0,
                open_run: 0,
                run_shift: 0,
                total_rows: 0,
                max_len: 0,
                slack: 0,
                big: 0,
                has_256: false,
                cnt: [0; 256],
                column_mode: false,
                chunks_seen: 0,
                mtf_err: None,
            },
        }
    }
}

struct PbAcc {
    lit_words: [u64; 20],
    one_words: [u64; 20],
    lits: [u8; 1120],
    lit_acc: u128,
    one_acc: u128,
    wi: usize,
    bit_pos: u32,
    lp: usize,
}

impl PbAcc {
    #[inline]
    fn new() -> Self {
        Self {
            lit_words: [0; 20],
            one_words: [0; 20],
            lits: [0; 1120],
            lit_acc: 0,
            one_acc: 0,
            wi: 0,
            bit_pos: 0,
            lp: 0,
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn flush(
        &mut self,
        is_eob: bool,
        mtf: &mut ChunkMtfState,
        allow_column_switch: bool,
        runs_vec: &mut Vec<u16>,
        ll: &mut Vec<u8>,
        syms_count: &mut usize,
    ) {
        let len = self.wi * 64 + self.bit_pos as usize;
        *syms_count += len + usize::from(is_eob);
        self.lit_words[self.wi] = self.lit_acc as u64;
        self.one_words[self.wi] = self.one_acc as u64;
        self.lit_words[self.wi + 1] = (self.lit_acc >> 64) as u64;
        self.one_words[self.wi + 1] = (self.one_acc >> 64) as u64;
        self.lit_words[self.wi + 2] = 0;
        self.one_words[self.wi + 2] = 0;
        self.lit_words[self.wi + 3] = 0;
        self.one_words[self.wi + 3] = 0;
        // Set sentinel bit at `len` in `one_words`
        self.one_words[len >> 6] |= 1u64 << (len & 63);
        unsafe {
            mtf.drain_bitmaps_avx2::<true>(
                &self.lit_words,
                &self.one_words,
                &self.lits[..self.lp],
                len,
                is_eob,
                allow_column_switch,
                runs_vec,
                ll,
            );
        }
        self.wi = 0;
        self.bit_pos = 0;
        self.lit_acc = 0;
        self.one_acc = 0;
        self.lp = 0;
    }
}

/// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn decode_run_f2b<const B: usize>(
    t: &PbHuff<B>,
    r_out: &mut Reg,
    data: &[u8],
    acc: &mut PbAcc,
    mtf: &mut ChunkMtfState,
    runs_vec: &mut Vec<u16>,
    ll: &mut Vec<u8>,
    target: usize,
    allow_column_switch: bool,
    syms_count: &mut usize,
    steps_count: &mut usize,
) -> Result<bool, ErrorKind> {
    let mut r = *r_out;
    let eob = t.eob;
    let lut = t.lut.as_slice();
    let lut1 = t.lut1.as_slice();
    let mut rem_syms = target;
    let mut lit_acc = acc.lit_acc;
    let mut one_acc = acc.one_acc;
    let mut bit_pos = acc.bit_pos;
    let mut wi = acc.wi;
    let mut lp = acc.lp;

    macro_rules! push_slow_sym {
        ($s:expr) => {{
            let s = $s;
            if s == eob {
                acc.lit_acc = lit_acc;
                acc.one_acc = one_acc;
                acc.bit_pos = bit_pos;
                acc.wi = wi;
                acc.lp = lp;
                unsafe {
                    acc.flush(true, mtf, allow_column_switch, runs_vec, ll, syms_count);
                }
                *r_out = r;
                return Ok(true);
            }
            if s != 0 {
                one_acc |= 1u128 << bit_pos;
                if s >= 2 {
                    lit_acc |= 1u128 << bit_pos;
                    acc.lits[lp] = if s == 256 { 0 } else { s as u8 };
                    lp += 1;
                }
            }
            bit_pos += 1;
        }};
    }

    macro_rules! step_pb {
        ($refill:expr) => {{
            *steps_count += 1;
            let e = lut[r.peek_live(B as u32) as usize];
            if $refill {
                r.refill(data);
            }
            let sc = ((e >> 4) & 15) as u32;
            if sc != 0 {
                r.skip_short((e & 15) as u32);
                lit_acc |= (((e >> 10) & 0xff) as u128) << bit_pos;
                one_acc |= (((e >> 18) & 0xff) as u128) << bit_pos;
                bit_pos += sc;
                let lit_bytes = ((e >> 26) as u32).to_le_bytes();
                acc.lits[lp..lp + 4].copy_from_slice(&lit_bytes);
                lp += ((e >> 8) & 3) as usize;
                sc as usize
            } else {
                cold();
                if (e & PB_SYM256) != 0 {
                    r.skip_short((e & 63) as u32);
                    one_acc |= 1u128 << bit_pos;
                    lit_acc |= 1u128 << bit_pos;
                    acc.lits[lp] = 0;
                    lp += 1;
                    bit_pos += 1;
                } else {
                    let (s, after) = t.decode_slow(e, r, data);
                    r = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *r_out = r;
                            return Err(err);
                        }
                    };
                    push_slow_sym!(s);
                }
                1usize
            }
        }};
    }

    r.refill(data);
    // 4-step unrolled batches: 4 * 11 = 44 <= 45 (56 - 11), so 4 steps/refill is exact for BOTH B=10 and B=11!
    // Max symbols per batch = 4 * PB_MAX_K = 32.
    while rem_syms >= 32 {
        let mut taken = 0usize;
        taken += step_pb!(false);
        taken += step_pb!(false);
        taken += step_pb!(false);
        taken += step_pb!(true);
        rem_syms -= taken;
        if bit_pos >= 64 {
            acc.lit_words[wi] = lit_acc as u64;
            acc.one_words[wi] = one_acc as u64;
            lit_acc >>= 64;
            one_acc >>= 64;
            wi += 1;
            bit_pos -= 64;
            if wi >= 16 {
                acc.lit_acc = lit_acc;
                acc.one_acc = one_acc;
                acc.bit_pos = bit_pos;
                acc.wi = wi;
                acc.lp = lp;
                unsafe {
                    acc.flush(false, mtf, allow_column_switch, runs_vec, ll, syms_count);
                }
                lit_acc = 0;
                one_acc = 0;
                bit_pos = 0;
                wi = 0;
                lp = 0;
            }
        }
    }

    while rem_syms >= PB_MAX_K {
        if r.live < B as u32 {
            r.refill(data);
        }
        let taken = step_pb!(false);
        rem_syms -= taken;
        if bit_pos >= 64 {
            acc.lit_words[wi] = lit_acc as u64;
            acc.one_words[wi] = one_acc as u64;
            lit_acc >>= 64;
            one_acc >>= 64;
            wi += 1;
            bit_pos -= 64;
            if wi >= 16 {
                acc.lit_acc = lit_acc;
                acc.one_acc = one_acc;
                acc.bit_pos = bit_pos;
                acc.wi = wi;
                acc.lp = lp;
                unsafe {
                    acc.flush(false, mtf, allow_column_switch, runs_vec, ll, syms_count);
                }
                lit_acc = 0;
                one_acc = 0;
                bit_pos = 0;
                wi = 0;
                lp = 0;
            }
        }
    }

    // Final 1..=7 symbols of selector run: use single-symbol lut1
    while rem_syms > 0 {
        *steps_count += 1;
        let idx = r.peek(data, B as u32) as usize;
        let e1 = lut1[idx];
        if e1 != 0 {
            let l = (e1 >> 9) as u32;
            let s = e1 & 0x1ff;
            r.skip_short(l);
            if s != 0 {
                one_acc |= 1u128 << bit_pos;
                if s >= 2 {
                    lit_acc |= 1u128 << bit_pos;
                    acc.lits[lp] = s as u8;
                    lp += 1;
                }
            }
            bit_pos += 1;
        } else {
            let e = lut[idx];
            let (s, after) = t.decode_slow(e, r, data);
            r = after;
            let s = match s {
                Ok(s) => s,
                Err(err) => {
                    *r_out = r;
                    return Err(err);
                }
            };
            push_slow_sym!(s);
        }
        rem_syms -= 1;
        if bit_pos >= 64 {
            acc.lit_words[wi] = lit_acc as u64;
            acc.one_words[wi] = one_acc as u64;
            lit_acc >>= 64;
            one_acc >>= 64;
            wi += 1;
            bit_pos -= 64;
            if wi >= 16 {
                acc.lit_acc = lit_acc;
                acc.one_acc = one_acc;
                acc.bit_pos = bit_pos;
                acc.wi = wi;
                acc.lp = lp;
                unsafe {
                    acc.flush(false, mtf, allow_column_switch, runs_vec, ll, syms_count);
                }
                lit_acc = 0;
                one_acc = 0;
                bit_pos = 0;
                wi = 0;
                lp = 0;
            }
        }
    }

    acc.lit_acc = lit_acc;
    acc.one_acc = one_acc;
    acc.bit_pos = bit_pos;
    acc.wi = wi;
    acc.lp = lp;
    *r_out = r;
    Ok(false)
}

pub fn read_item_f2b<const B: usize>(
    br: &mut Bits,
    level: u32,
    sc: &mut F2bScratch<B>,
    runs_out: &mut Runs,
    ll_out: &mut Vec<u8>,
    counts_out: &mut [u32; 256],
    allow_column_switch: bool,
) -> Result<FusedItem, ErrorKind> {
    let hdr = match parse_header(br, level, &mut sc.runs)? {
        Ok(h) => h,
        Err(crc) => return Ok(FusedItem::End(crc)),
    };
    let build_multi = hdr.n_sel >= PAIR_GATE_SEL;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_multi);
        }
    }
    sc.mtf.init(&hdr.seq_to_unseq, hdr.max_len, !allow_column_switch, hdr.alpha == 258);
    let runs_vec = runs_out.prepare_fused();
    let cap_need = hdr.n_sel * GROUP + sc.mtf.slack + 64;
    if runs_vec.capacity() < cap_need {
        runs_vec.reserve(cap_need);
    }
    if sc.mtf.column_mode {
        ll_out.clear();
    }

    let (data, mut r) = br.parts();
    let data_len = data.len();
    let mut acc = PbAcc::new();
    let mut syms_count = 0usize;
    let mut steps_count = 0usize;
    let mut hit_eob = false;

    for &(g, n_grp) in &sc.runs[..hdr.n_runs] {
        let mut rem = n_grp as usize;
        let t = &sc.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let done = unsafe {
                decode_run_f2b::<B>(
                    t,
                    &mut r,
                    data,
                    &mut acc,
                    &mut sc.mtf,
                    runs_vec,
                    ll_out,
                    take * GROUP,
                    allow_column_switch,
                    &mut syms_count,
                    &mut steps_count,
                )
            };
            match done {
                Ok(true) => {
                    hit_eob = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => {
                    br.set(r);
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                br.set(r);
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
        if hit_eob {
            break;
        }
    }
    br.set(r);
    if !hit_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if let Some(err) = sc.mtf.mtf_err.take() {
        return Err(err);
    }
    let is_runs = !sc.mtf.column_mode;
    let n = if is_runs {
        let sum: u64 = sc.mtf.cnt.iter().map(|&x| x as u64).sum();
        if sum > hdr.max_len as u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        let n = sum as usize;
        runs_out.finish_fused(sc.mtf.cnt, n);
        n
    } else {
        *counts_out = sc.mtf.cnt;
        sc.mtf.total_rows as usize
    };
    Ok(FusedItem::Block(FusedBlockMeta {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        max_len: hdr.max_len,
        n,
        is_runs,
        syms_decoded: syms_count,
        lut_steps: steps_count,
    }))
}

// ============================================================================
// Arm F2a: Direct Register-Fused Collective Action LUT (B=10, 8 KiB) -> MTF
// ============================================================================
// Tests ILP overlap (scalar Huffman LUT load shadow vs SIMD MTF shuffle) against
// action-kind branch misprediction on the 50% 1-lit / 38% 2-lit / 9% pure-run mix.
//
// Entry layout (u64):
//   bits 62..=63 : kind (0 = pure_run, 1 = 1_lit, 2 = 2_lit, 3 = slow)
//   bits  0..=3  : bits_used (1..=10)
//   bits  4..=7  : sym_cnt (1..=10)
//   kind 0 (pure_run, 1..=10 run digits):
//     bits  8..=18 : add_val (1..=2046 = sum_{i=0}^{k-1} (d_i+1)*2^i)
//   kind 1 (1_lit + pre/post runs):
//     bits  8..=11 : pre_k (0..=9)
//     bits 12..=21 : pre_add (0..=1022)
//     bits 22..=29 : lit1 (2..=255)
//     bits 30..=33 : post_k (0..=9)
//     bits 34..=43 : post_add (0..=1022)
//   kind 2 (2_lits + pre/mid/post runs):
//     bits  8..=10 : pre_k (0..=7)
//     bits 11..=18 : pre_add (0..=254)
//     bits 19..=26 : lit1 (2..=255)
//     bits 27..=34 : mid_run (1..=255 = 1 + run digits between lit1 and lit2)
//     bits 35..=42 : lit2 (2..=255)
//     bits 43..=45 : post_k (0..=7)
//     bits 46..=53 : post_add (0..=254)
//   kind 3 (slow): delegates to PbHuff<10> slow flags in bits 50..53 + bits 0..19.

const ACT_KIND_SH: u32 = 62;
const ACT_MAX_K: usize = 10;

pub(crate) struct ActHuff {
    pb: PbHuff<10>,
    act: [u64; 1024],
}

impl Default for ActHuff {
    fn default() -> Self {
        Self {
            pb: PbHuff::<10>::default(),
            act: [0; 1024],
        }
    }
}

impl ActHuff {
    fn build_into(&mut self, lens: &[u8], build_multi: bool) {
        self.pb.build_into(lens, false);
        let mask = 1023usize;
        let min_l = self.pb.min_len as usize;
        for idx in 0..1024 {
            let e1 = self.pb.lut1[idx];
            if e1 == 0 {
                // Slow / EOB / SYM256 / BAD
                self.act[idx] = (3u64 << ACT_KIND_SH) | (self.pb.lut[idx] & ((1u64 << 62) - 1));
                continue;
            }
            if !build_multi {
                let l = (e1 >> 9) as u64;
                let s = (e1 & 0x1ff) as u64;
                if s <= 1 {
                    let add = s + 1;
                    self.act[idx] = l | (1u64 << 4) | (add << 8);
                } else {
                    self.act[idx] = (1u64 << ACT_KIND_SH) | l | (1u64 << 4) | (s << 22);
                }
                continue;
            }
            // Greedily collect symbols up to 10 bits and <= 2 literals (with mid_run <= 255)
            let mut bits = 0usize;
            let mut sc = 0usize;
            let mut n_lits = 0usize;
            let mut pre_k = 0usize;
            let mut pre_add = 0u64;
            let mut lit1 = 0u64;
            let mut mid_k = 0usize;
            let mut mid_add = 0u64;
            let mut lit2 = 0u64;
            let mut post_k = 0usize;
            let mut post_add = 0u64;

            while bits + min_l <= 10 && sc < ACT_MAX_K {
                let suf = (idx << bits) & mask;
                let e_next = self.pb.lut1[suf];
                if e_next == 0 {
                    break;
                }
                let l_next = (e_next >> 9) as usize;
                if bits + l_next > 10 {
                    break;
                }
                let s = (e_next & 0x1ff) as u64;
                if s <= 1 {
                    let d = s + 1;
                    if n_lits == 0 {
                        if pre_k >= 7 && bits + l_next + min_l <= 10 {
                            // Still safe as pure_run up to 10 digits
                        }
                        pre_add += d << pre_k;
                        pre_k += 1;
                    } else if n_lits == 1 {
                        post_add += d << post_k;
                        post_k += 1;
                    } else {
                        if post_k >= 7 {
                            break;
                        }
                        post_add += d << post_k;
                        post_k += 1;
                    }
                } else {
                    if n_lits == 0 {
                        if pre_k > 7 {
                            break;
                        }
                        lit1 = s;
                        n_lits = 1;
                    } else if n_lits == 1 {
                        if post_k > 7 || (1 + post_add) > 255 {
                            break;
                        }
                        mid_k = post_k;
                        mid_add = post_add;
                        post_k = 0;
                        post_add = 0;
                        lit2 = s;
                        n_lits = 2;
                    } else {
                        break;
                    }
                }
                bits += l_next;
                sc += 1;
            }
            let _ = mid_k;
            if n_lits == 0 {
                self.act[idx] = (bits as u64) | ((sc as u64) << 4) | (pre_add << 8);
            } else if n_lits == 1 {
                self.act[idx] = (1u64 << ACT_KIND_SH)
                    | (bits as u64)
                    | ((sc as u64) << 4)
                    | ((pre_k as u64) << 8)
                    | (pre_add << 12)
                    | (lit1 << 22)
                    | ((post_k as u64) << 30)
                    | (post_add << 34);
            } else {
                let mid_run = 1 + mid_add;
                self.act[idx] = (2u64 << ACT_KIND_SH)
                    | (bits as u64)
                    | ((sc as u64) << 4)
                    | ((pre_k as u64) << 8)
                    | (pre_add << 11)
                    | (lit1 << 19)
                    | (mid_run << 27)
                    | (lit2 << 35)
                    | ((post_k as u64) << 43)
                    | (post_add << 46);
            }
        }
    }
}

pub struct F2aScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[ActHuff; MAX_GROUPS]>,
    mtf: ChunkMtfState,
}

impl Default for F2aScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| ActHuff::default())),
            mtf: ChunkMtfState {
                buf: AlignedMtfBuf {
                    f0: [0; 16],
                    f1: [0; 16],
                    tail: [0; 224],
                },
                open_byte: 0,
                open_run: 0,
                run_shift: 0,
                total_rows: 0,
                max_len: 0,
                slack: 0,
                big: 0,
                has_256: false,
                cnt: [0; 256],
                column_mode: false,
                chunks_seen: 0,
                mtf_err: None,
            },
        }
    }
}

/// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn decode_run_f2a(
    t: &ActHuff,
    r_out: &mut Reg,
    data: &[u8],
    mtf: &mut ChunkMtfState,
    runs_vec: &mut Vec<u16>,
    target: usize,
    syms_count: &mut usize,
    steps_count: &mut usize,
) -> Result<bool, ErrorKind> {
    use std::arch::x86_64::*;
    let mut r = *r_out;
    let eob = t.pb.eob;
    let act = &t.act;
    let lut1 = t.pb.lut1.as_slice();
    let mut rem_syms = target;

    let mut f0 = unsafe { _mm_load_si128(mtf.buf.f0.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_load_si128(mtf.buf.f1.as_ptr() as *const __m128i) };
    let tail = mtf.buf.tail.as_mut_ptr();
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let mut open_byte = mtf.open_byte;
    let mut open_run = mtf.open_run;
    let mut run_shift = mtf.run_shift;
    let mut total_rows = mtf.total_rows;
    let max_len = mtf.max_len as u64;
    let mut mtf_err = mtf.mtf_err.take();

    macro_rules! save_state {
        () => {{
            mtf.open_byte = open_byte;
            mtf.open_run = open_run;
            mtf.run_shift = run_shift;
            mtf.total_rows = total_rows;
            mtf.mtf_err = mtf_err;
            unsafe {
                _mm_store_si128(mtf.buf.f0.as_mut_ptr() as *mut __m128i, f0);
                _mm_store_si128(mtf.buf.f1.as_mut_ptr() as *mut __m128i, f1);
            }
        }};
    }

    macro_rules! emit_r {
        ($c:expr, $total:expr) => {{
            if mtf_err.is_none() {
                let (c, total): (u8, u64) = ($c, $total);
                total_rows += total;
                if total_rows > max_len {
                    mtf_err = Some(ErrorKind::BlockTooLong);
                } else {
                    mtf.cnt[c as usize] += total as u32;
                    if total <= CAP as u64 {
                        runs_vec.push(((c as u16) << 8) | (total as u16));
                    } else {
                        let mut left = total;
                        while left > 0 {
                            let take = left.min(CAP as u64);
                            runs_vec.push(((c as u16) << 8) | (take as u16));
                            left -= take;
                        }
                    }
                }
            }
        }};
    }

    macro_rules! mtf_move {
        ($s:expr) => {{
            let s = $s as usize;
            if s < 33 {
                unsafe {
                    let st = steps.add(s - 1);
                    let a = _mm_load_si128((*st).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*st).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*st).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*st).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                let v = unsafe { second_level(tail, (s - 1).min(255) - 32, f1, idx_v) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            _mm_cvtsi128_si32(f0) as u8
        }};
    }

    macro_rules! apply_single {
        ($s:expr) => {{
            let s = $s;
            *syms_count += 1;
            if s == eob {
                if open_run > 0 {
                    emit_r!(open_byte, open_run);
                    open_run = 0;
                    run_shift = 0;
                }
                save_state!();
                *r_out = r;
                return Ok(true);
            }
            if s <= 1 {
                if run_shift >= 21 {
                    if mtf_err.is_none() {
                        mtf_err = Some(ErrorKind::RunTooLong);
                    }
                } else {
                    open_run += ((s as u64) + 1) << run_shift;
                    run_shift += 1;
                }
            } else {
                if open_run > 0 {
                    emit_r!(open_byte, open_run);
                }
                open_byte = mtf_move!(s);
                open_run = 1;
                run_shift = 0;
            }
        }};
    }

    r.refill(data);
    while rem_syms >= ACT_MAX_K {
        if r.live < 10 {
            r.refill(data);
        }
        *steps_count += 1;
        let e = act[r.peek_live(10) as usize];
        let kind = e >> ACT_KIND_SH;
        if kind == 1 {
            // 1 literal + optional pre/post runs (~50% of steps)
            r.skip_short((e & 15) as u32);
            let sc = ((e >> 4) & 15) as usize;
            *syms_count += sc;
            rem_syms -= sc;
            let pre_k = ((e >> 8) & 15) as u32;
            if pre_k > 0 {
                if run_shift + pre_k > 21 {
                    if mtf_err.is_none() {
                        mtf_err = Some(ErrorKind::RunTooLong);
                    }
                } else {
                    open_run += ((e >> 12) & 0x3ff) << run_shift;
                }
            }
            if open_run > 0 {
                emit_r!(open_byte, open_run);
            }
            open_byte = mtf_move!((e >> 22) & 0xff);
            open_run = 1 + ((e >> 34) & 0x3ff);
            run_shift = ((e >> 30) & 15) as u32;
        } else if kind == 2 {
            // 2 literals + pre/mid/post runs (~38% of steps)
            r.skip_short((e & 15) as u32);
            let sc = ((e >> 4) & 15) as usize;
            *syms_count += sc;
            rem_syms -= sc;
            let pre_k = ((e >> 8) & 7) as u32;
            if pre_k > 0 {
                if run_shift + pre_k > 21 {
                    if mtf_err.is_none() {
                        mtf_err = Some(ErrorKind::RunTooLong);
                    }
                } else {
                    open_run += ((e >> 11) & 0xff) << run_shift;
                }
            }
            if open_run > 0 {
                emit_r!(open_byte, open_run);
            }
            let c1 = mtf_move!((e >> 19) & 0xff);
            let mid_run = (e >> 27) & 0xff;
            emit_r!(c1, mid_run);
            open_byte = mtf_move!((e >> 35) & 0xff);
            open_run = 1 + ((e >> 46) & 0xff);
            run_shift = ((e >> 43) & 7) as u32;
        } else if kind == 0 {
            // Pure run streak (1..=10 run digits, ~9% of steps)
            r.skip_short((e & 15) as u32);
            let sc = ((e >> 4) & 15) as u32;
            *syms_count += sc as usize;
            rem_syms -= sc as usize;
            if run_shift + sc > 21 {
                if mtf_err.is_none() {
                    mtf_err = Some(ErrorKind::RunTooLong);
                }
            } else {
                open_run += ((e >> 8) & 0x7ff) << run_shift;
                run_shift += sc;
            }
        } else {
            cold();
            let (s, after) = t.pb.decode_slow(e & ((1u64 << 62) - 1), r, data);
            r = after;
            let s = match s {
                Ok(s) => s,
                Err(err) => {
                    save_state!();
                    *r_out = r;
                    return Err(err);
                }
            };
            apply_single!(s);
            rem_syms -= 1;
        }
    }

    while rem_syms > 0 {
        *steps_count += 1;
        let idx = r.peek(data, 10) as usize;
        let e1 = lut1[idx];
        let s = if e1 != 0 {
            r.skip_short((e1 >> 9) as u32);
            e1 & 0x1ff
        } else {
            let (s, after) = t.pb.decode_slow(t.pb.lut[idx], r, data);
            r = after;
            match s {
                Ok(s) => s,
                Err(err) => {
                    save_state!();
                    *r_out = r;
                    return Err(err);
                }
            }
        };
        apply_single!(s);
        rem_syms -= 1;
    }

    save_state!();
    *r_out = r;
    Ok(false)
}

pub fn read_item_f2a(
    br: &mut Bits,
    level: u32,
    sc: &mut F2aScratch,
    runs_out: &mut Runs,
) -> Result<FusedItem, ErrorKind> {
    let hdr = match parse_header(br, level, &mut sc.runs)? {
        Ok(h) => h,
        Err(crc) => return Ok(FusedItem::End(crc)),
    };
    let build_multi = hdr.n_sel >= PAIR_GATE_SEL;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_multi);
        }
    }
    sc.mtf.init(&hdr.seq_to_unseq, hdr.max_len, true, hdr.alpha == 258);
    let runs_vec = runs_out.prepare_fused();
    runs_vec.reserve(hdr.max_len.min(262_144));

    let (data, mut r) = br.parts();
    let data_len = data.len();
    let mut syms_count = 0usize;
    let mut steps_count = 0usize;
    let mut hit_eob = false;

    for &(g, n_grp) in &sc.runs[..hdr.n_runs] {
        let mut rem = n_grp as usize;
        let t = &sc.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let done = unsafe {
                decode_run_f2a(
                    t,
                    &mut r,
                    data,
                    &mut sc.mtf,
                    runs_vec,
                    take * GROUP,
                    &mut syms_count,
                    &mut steps_count,
                )
            };
            match done {
                Ok(true) => {
                    hit_eob = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => {
                    br.set(r);
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                br.set(r);
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
        if hit_eob {
            break;
        }
    }
    br.set(r);
    if !hit_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if let Some(err) = sc.mtf.mtf_err.take() {
        return Err(err);
    }
    let n = sc.mtf.total_rows as usize;
    runs_out.finish_fused(sc.mtf.cnt, n);
    Ok(FusedItem::Block(FusedBlockMeta {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        max_len: hdr.max_len,
        n,
        is_runs: true,
        syms_decoded: syms_count,
        lut_steps: steps_count,
    }))
}

// ============================================================================
// Arm F3: Direct Huffman -> RLE2 -> AVX2 MTF -> OpenCells::FoldSink (zero runs: Vec<u16>!)
// ============================================================================
// Streams packed `(c << 24) | width` in L1d batches of up to 512 runs directly into
// `crate::runs::fold::Sink` (i.e. `OpenCells`'s `FoldSink`), eliminating `syms: Vec<u16>`,
// heap bitmaps, `runs: Vec<u16>`, `CAP=127` splitting, AND `open::maximal()` re-merging!

#[cfg(feature = "mtf-fold")]
impl ChunkMtfState {
    /// Drain L1d bitmaps straight into a `runs::fold::Sink` (`OpenCells::FoldSink`), counting
    /// equivalent 127-capped `records` for exact `OpenCells::cap` admission parity.
    ///
    /// Arm `F3`: stream precomputed L1d bitmaps directly into `OpenCells::FoldSink` (`sink.batch`).
    /// Splits pure AVX2 MTF batch filling (`fill_f3_batch_avx2`, zero `vzeroupper`s / zero calls)
    /// from the single post-chunk `sink.batch(&batch[..bi], injective)` call.
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn drain_bitmaps_to_sink<const SEQ_LITS: bool, S: crate::runs::fold::Sink>(
        &mut self,
        lit: &[u64; 20],
        one: &[u64; 20],
        lits_or_chunk: &[u8],
        len: usize,
        is_eob: bool,
        injective: bool,
        refused_records: usize,
        sink: &mut S,
        records_out: &mut usize,
        bailed: &mut bool,
    ) {
        if self.mtf_err.is_some() || *bailed {
            return;
        }
        let mut batch = [0u32; F3_BATCH_CAP];
        let (bi, extra_recs) = if !self.has_256 {
            unsafe {
                self.fill_f3_batch_avx2::<SEQ_LITS, false>(
                    lit,
                    one,
                    lits_or_chunk,
                    len,
                    is_eob,
                    &mut batch,
                )
            }
        } else {
            unsafe {
                self.fill_f3_batch_avx2::<SEQ_LITS, true>(
                    lit,
                    one,
                    lits_or_chunk,
                    len,
                    is_eob,
                    &mut batch,
                )
            }
        };
        if self.mtf_err.is_some() {
            return;
        }
        if self.total_rows > self.max_len as u64 {
            self.mtf_err = Some(ErrorKind::BlockTooLong);
            return;
        }
        let new_records = *records_out + bi + extra_recs;
        *records_out = new_records;
        if new_records > refused_records {
            *bailed = true;
            return;
        }
        if bi > 0 {
            sink.batch(&batch[..bi], injective);
        }
    }

    /// Pure zero-call, zero-`vzeroupper` AVX2 MTF drainer filling `batch[..bi]` with packed
    /// `(byte << 24) | total` maximal runs for one L1d chunk (`len <= 1042`, `bi <= 1043 < F3_BATCH_CAP`).
    ///
    /// SAFETY: AVX2, BMI1, BMI2, LZCNT, POPCNT available.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn fill_f3_batch_avx2<const SEQ_LITS: bool, const HAS_256: bool>(
        &mut self,
        lit: &[u64; 20],
        one: &[u64; 20],
        lits_or_chunk: &[u8],
        len: usize,
        is_eob: bool,
        batch: &mut [u32; F3_BATCH_CAP],
    ) -> (usize, usize) {
        use std::arch::x86_64::*;

        let batch_ptr = batch.as_mut_ptr();
        let mut bi = 0usize;
        let mut extra_recs = 0usize;
        let mut total_rows = self.total_rows;

        if len == 0 {
            if is_eob && self.open_run > 0 {
                let total = self.open_run;
                total_rows += total;
                if total > CAP as u64 {
                    extra_recs += (total as usize).div_ceil(CAP as usize) - 1;
                }
                unsafe {
                    *batch_ptr = ((self.open_byte as u32) << 24) | (total as u32);
                }
                bi = 1;
                self.open_run = 0;
                self.run_shift = 0;
                self.total_rows = total_rows;
            }
            return (bi, extra_recs);
        }

        let last = len / 64;
        let litp = lit.as_ptr();
        let onep = one.as_ptr();
        let srcp = lits_or_chunk.as_ptr();
        let mut seq_i = 0usize;

        let (mut wi, mut w) = (0usize, unsafe { *litp });
        macro_rules! seek {
            () => {{
                loop {
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = unsafe { *litp.add(wi) };
                }
            }};
        }
        macro_rules! count_between {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = unsafe {
                    ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                        >> (from & 7)
                };
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        let first = seek!();
        let q_lead = first.map_or(len, |t| wi * 64 + t);
        if q_lead > 0 {
            if self.run_shift + q_lead as u32 > 21 {
                self.mtf_err = Some(ErrorKind::RunTooLong);
                return (0, 0);
            }
            let add_digits = _bzhi_u64(unsafe { *onep }, q_lead as u32 + 1) - 1;
            self.open_run += add_digits << self.run_shift;
            self.run_shift += q_lead as u32;
        }
        let Some(mut tz) = first else {
            if is_eob && self.open_run > 0 {
                let total = self.open_run;
                total_rows += total;
                if total > CAP as u64 {
                    extra_recs += (total as usize).div_ceil(CAP as usize) - 1;
                }
                unsafe {
                    *batch_ptr = ((self.open_byte as u32) << 24) | (total as u32);
                }
                bi = 1;
                self.open_run = 0;
                self.run_shift = 0;
                self.total_rows = total_rows;
            }
            return (bi, extra_recs);
        };

        if self.open_run > 0 {
            let total = self.open_run;
            total_rows += total;
            if total > CAP as u64 {
                extra_recs += (total as usize).div_ceil(CAP as usize) - 1;
            }
            unsafe {
                *batch_ptr = ((self.open_byte as u32) << 24) | (total as u32);
            }
            bi = 1;
            self.open_run = 0;
            self.run_shift = 0;
        }

        let mut f0 = unsafe { _mm_load_si128(self.buf.f0.as_ptr() as *const __m128i) };
        let mut f1 = unsafe { _mm_load_si128(self.buf.f1.as_ptr() as *const __m128i) };
        let tail = self.buf.tail.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let mut after = unsafe { *onep.add(wi) } >> 1;
        let mut spw = unsafe { srcp.add(wi * 64) };

        macro_rules! push_packed {
            ($c:expr, $total:expr, $span:expr) => {{
                let (c, total): (u32, u64) = ($c as u32, $total);
                if total > CAP as u64 {
                    if $span > 22 {
                        self.mtf_err = Some(ErrorKind::RunTooLong);
                        return (0, 0);
                    }
                    extra_recs += (total as usize).div_ceil(CAP as usize) - 1;
                }
                total_rows += total;
                unsafe {
                    *batch_ptr.add(bi) = (c << 24) | (total as u32);
                }
                bi += 1;
            }};
        }

        loop {
            let s = if SEQ_LITS {
                let b = unsafe { *srcp.add(seq_i) } as usize;
                seq_i += 1;
                b
            } else {
                unsafe { *spw.add(tz) as usize }
            };
            let is_fast = if HAS_256 {
                (s as u8).wrapping_sub(2) < 31
            } else {
                s < 33
            };
            if is_fast {
                unsafe {
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                }
            } else {
                let nn = if HAS_256 && s == 0 { 255usize } else { s - 1 };
                let v = unsafe { second_level(tail, nn - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                push_packed!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        if q2 - q > 22 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            return (0, 0);
                        }
                        push_packed!(c, count_between!(q, q2), q2 - q);
                        tz = t;
                        after = unsafe { *onep.add(wi) } >> 1;
                        if !SEQ_LITS {
                            spw = unsafe { srcp.add(wi * 64) };
                        }
                    }
                    None => {
                        let tail_digits = len - 1 - q;
                        if tail_digits > 21 {
                            self.mtf_err = Some(ErrorKind::RunTooLong);
                            return (0, 0);
                        }
                        let total = count_between!(q, len);
                        if is_eob {
                            push_packed!(c, total, tail_digits + 1);
                            self.open_run = 0;
                            self.run_shift = 0;
                        } else {
                            self.open_byte = c;
                            self.open_run = total;
                            self.run_shift = tail_digits as u32;
                        }
                        break;
                    }
                }
            }
        }
        self.total_rows = total_rows;
        unsafe {
            _mm_store_si128(self.buf.f0.as_mut_ptr() as *mut __m128i, f0);
            _mm_store_si128(self.buf.f1.as_mut_ptr() as *mut __m128i, f1);
        }
        (bi, extra_recs)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn drain_u8_chunk_f3<S: crate::runs::fold::Sink>(
        &mut self,
        chunk: &[u8],
        patches: &mut Patches,
        is_eob: bool,
        injective: bool,
        refused_records: usize,
        sink: &mut S,
        records_out: &mut usize,
        bailed: &mut bool,
    ) {
        use std::arch::x86_64::*;
        if self.mtf_err.is_some() || *bailed {
            patches.clear();
            return;
        }
        let len = chunk.len();
        let mut lit = [0u64; 20];
        let mut one = [0u64; 20];
        let p = chunk.as_ptr();
        let v0 = _mm256_setzero_si256();
        let vfe = _mm256_set1_epi8(0xfeu8 as i8);
        let full = len >> 6;
        for wi in 0..full {
            let (x0, x1) = unsafe {
                (
                    _mm256_loadu_si256(p.add(wi * 64) as *const __m256i),
                    _mm256_loadu_si256(p.add(wi * 64 + 32) as *const __m256i),
                )
            };
            let runa0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let runa1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            let run0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x0, vfe), v0)) as u32;
            let run1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x1, vfe), v0)) as u32;
            lit[wi] = !((run0 as u64) | ((run1 as u64) << 32));
            one[wi] = !((runa0 as u64) | ((runa1 as u64) << 32));
        }
        let rem = len & 63;
        if rem > 0 {
            let mut l64 = 0u64;
            let mut o64 = 0u64;
            let base = full * 64;
            for t in 0..rem {
                let s = chunk[base + t];
                if s != 0 {
                    o64 |= 1u64 << t;
                    if s > 1 {
                        l64 |= 1u64 << t;
                    }
                }
            }
            lit[full] = l64;
            one[full] = o64;
        }
        let patch_positions = patches.positions();
        if !patch_positions.is_empty() {
            cold();
            for &pos in patch_positions {
                let pp = pos as usize;
                if pp < len {
                    lit[pp >> 6] |= 1u64 << (pp & 63);
                    one[pp >> 6] |= 1u64 << (pp & 63);
                }
            }
        }
        patches.clear();
        one[len >> 6] |= 1u64 << (len & 63);
        unsafe {
            self.drain_bitmaps_to_sink::<false, S>(
                &lit,
                &one,
                chunk,
                len,
                is_eob,
                injective,
                refused_records,
                sink,
                records_out,
                bailed,
            );
        }
    }
}

/// F3 entry point: runs `F1` directly into `OpenCells::FoldSink` (zero `syms`, zero bitmaps,
/// zero `runs: Vec<u16>`, zero `CAP=127` cut/re-merge!). Returns `Ok(Some((n, records)))` if the
/// whole block streamed into `sink` without bailing, `Ok(None)` if it bailed early (caller falls
/// back to `F1` -> `Runs`/`Column` from `block_start_bit`), or `Err(ErrorKind)` on bitstream/MTF error.
#[cfg(feature = "mtf-fold")]
pub(crate) fn stream_f1_into_sink<S: crate::runs::fold::Sink>(
    br: &mut Bits,
    hdr: &ParsedHeader,
    sc: &mut F1Scratch,
    sink: &mut S,
    refused_records: usize,
) -> Result<Option<(usize, usize)>, ErrorKind> {
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_pairs, build_triples);
        }
    }
    sc.mtf.init(&hdr.seq_to_unseq, hdr.max_len, true, hdr.alpha == 258);
    sc.patches.clear();
    let (data, mut r) = br.parts();
    let data_len = data.len();
    let mut ck = 0usize;
    let mut records = 0usize;
    let mut bailed = false;
    let mut hit_eob = false;
    // `seq_to_unseq` from a valid bzip2 bitmap header is strictly ascending => strictly injective!
    let injective = true;

    for &(g, n_grp) in &sc.runs[..hdr.n_runs] {
        let mut rem = n_grp as usize;
        let t = &sc.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let done = unsafe {
                decode_run_f3(
                    t,
                    &mut r,
                    data,
                    &mut sc.chunk,
                    &mut sc.patches,
                    &mut ck,
                    &mut sc.mtf,
                    injective,
                    refused_records,
                    sink,
                    &mut records,
                    &mut bailed,
                    take * GROUP,
                )
            };
            if bailed {
                return Ok(None);
            }
            match done {
                Ok(true) => {
                    hit_eob = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => {
                    br.set(r);
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                br.set(r);
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
        if hit_eob {
            break;
        }
    }
    br.set(r);
    if !hit_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if let Some(err) = sc.mtf.mtf_err.take() {
        return Err(err);
    }
    Ok(Some((sc.mtf.total_rows as usize, records)))
}

#[cfg(all(feature = "mtf-fold", target_arch = "x86_64"))]
#[target_feature(enable = "bmi2")]
unsafe fn decode_run_f3<S: crate::runs::fold::Sink>(
    t: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    mtf: &mut ChunkMtfState,
    injective: bool,
    refused_records: usize,
    sink: &mut S,
    records_out: &mut usize,
    bailed: &mut bool,
    target: usize,
) -> Result<bool, ErrorKind> {
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = t.eob_sym();
    let mut rem_syms = target;

    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push_pos($at);
                $place = 0;
            } else {
                let (s, after) = t.decode_entry_slow_pub($e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                let at = $at;
                if s == eob {
                    unsafe {
                        mtf.drain_u8_chunk_f3(
                            &chunk[..at],
                            patches,
                            true,
                            injective,
                            refused_records,
                            sink,
                            records_out,
                            bailed,
                        );
                    }
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push_pos(at);
                }
                $place = s as u8;
            }
        }};
    }

    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = t.lut[r.peek_live(LUT_BITS) as usize];
            if $refill {
                r.refill(data);
            }
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = $bk & 15;
                if $wide {
                    $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                } else {
                    $batch[idx] = (e >> SYM1) as u8;
                }
                $bk += c;
            } else {
                cold();
                slow!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }

    macro_rules! batches {
        ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
            while rem_syms >= $most {
                let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut $bk = 0usize;
                    $body
                    ck += $bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    unsafe {
                        mtf.drain_u8_chunk_f3(
                            &chunk[..ck],
                            patches,
                            false,
                            injective,
                            refused_records,
                            sink,
                            records_out,
                            bailed,
                        );
                    }
                    if *bailed {
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(false);
                    }
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if t.is_multi() {
        batches!(BATCH_SYMS, |batch, bk| {
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, true, true);
        });
    } else {
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            r.refill(data);
        });
    }

    while rem_syms >= 3 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = t.lut[r.peek_live(LUT_BITS) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
            ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = t.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(t.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CHUNK_STOP {
        unsafe {
            mtf.drain_u8_chunk_f3(
                &chunk[..ck],
                patches,
                false,
                injective,
                refused_records,
                sink,
                records_out,
                bailed,
            );
        }
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}
