#![forbid(unsafe_code)]
//! Stream block parser, handover buffer types, and production reference extractor.

use crate::bits::Reg;
use mibz2::bits::Bits as ProdBits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub const MAX_ALPHA: usize = 258;
pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const GROUP: usize = 50;
pub const PAIR_GATE_SEL: usize = 64;
pub const TRIPLE_GATE_SEL: usize = 1024;
pub const CAP: u32 = 127;

/// Compact `u8` + sparse `pos256` symbol buffer (`C1_u8_handover`).
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
    pub eob: u16,
}

impl SymBuf {
    pub fn clear_keep(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
        self.eob = 0;
    }

    pub fn reserve_block(&mut self, cap: usize) {
        if self.bytes.capacity() < cap {
            self.bytes.reserve(cap - self.bytes.len());
        }
    }

    pub fn handover_bytes(&self) -> usize {
        self.bytes.len() + self.pos256.len() * 4
    }

    pub fn to_u16_vec(&self) -> Vec<u16> {
        let mut out: Vec<u16> = self.bytes.iter().map(|&b| u16::from(b)).collect();
        for &p in &self.pos256 {
            out[p as usize] = 256;
        }
        out.push(self.eob);
        out
    }
}

/// Direct bitmap + dense-literals handover buffer produced by `V1`/`V2`/`V3`.
///
/// Semantics (exact match to `src/runs.rs::front_avx2` Pass 1 output):
/// - `lit[wi]` bit `b` is 1 iff symbol `wi*64 + b < end` is a literal (`2..=256`).
/// - `one[wi]` bit `b` is 1 iff symbol `wi*64 + b < end` is `RUNB` (`1`) or a literal (`2..=256`),
///   OR `wi*64 + b == end` (EOB's own bit is set in `one`, clear in `lit`).
/// - Two trailing zero `u64` words are appended to both `lit` and `one` past `end / 64`.
/// - `dense_lits` stores `(sym - 1) as u8` (`1..=255`) for every set bit in `lit`, in order.
///   Zero `Patches` needed even for `alpha == 258` (`sym == 256 -> 255u8`)!
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct BitmapBuf {
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub dense_lits: Vec<u8>,
    pub end: usize,
}

impl BitmapBuf {
    pub fn clear_keep(&mut self) {
        self.lit.clear();
        self.one.clear();
        self.dense_lits.clear();
        self.end = 0;
    }

    pub fn reserve_block(&mut self, max_syms: usize) {
        let words = max_syms / 64 + 4;
        if self.lit.capacity() < words {
            self.lit.reserve(words - self.lit.len());
        }
        if self.one.capacity() < words {
            self.one.reserve(words - self.one.len());
        }
        if self.dense_lits.capacity() < max_syms + 8 {
            self.dense_lits
                .reserve(max_syms + 8 - self.dense_lits.len());
        }
    }

    pub fn handover_bytes(&self) -> usize {
        self.lit.len() * 8 + self.one.len() * 8 + self.dense_lits.len()
    }

    /// Reconstruct exact `Vec<u16>` (including trailing `eob`) for bit-exact conformance checks.
    pub fn to_u16_vec(&self, eob: u16) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.end + 1);
        let mut lp = 0usize;
        for i in 0..self.end {
            let wi = i >> 6;
            let bit = 1u64 << (i & 63);
            let is_lit = (self.lit[wi] & bit) != 0;
            let is_one = (self.one[wi] & bit) != 0;
            if is_lit {
                assert!(is_one, "literal bit must also be set in `one` at sym {i}");
                let idx = self.dense_lits[lp];
                lp += 1;
                out.push(u16::from(idx) + 1);
            } else {
                out.push(u16::from(is_one));
            }
        }
        assert_eq!(lp, self.dense_lits.len(), "dense_lits count mismatch");
        // Verify EOB bit in `one` and clear in `lit`
        let ewi = self.end >> 6;
        let ebit = 1u64 << (self.end & 63);
        assert_eq!(self.lit[ewi] & ebit, 0, "EOB bit must be 0 in `lit`");
        assert_ne!(self.one[ewi] & ebit, 0, "EOB bit must be 1 in `one`");
        out.push(eob);
        out
    }
}

/// Output sink supporting `C0` (`Vec<u16>`) and `C1` (`SymBuf`).
pub enum OutSink<'a> {
    U8(&'a mut SymBuf),
    U16(&'a mut Vec<u16>),
}

impl<'a> OutSink<'a> {
    #[inline(always)]
    pub fn flush_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        match self {
            OutSink::U8(sb) => {
                let base = sb.bytes.len() as u32;
                sb.bytes.extend_from_slice(chunk);
                for &p in pos {
                    sb.pos256.push(base + p as u32);
                }
            }
            OutSink::U16(syms) => {
                let base = syms.len();
                syms.extend(chunk.iter().map(|&b| u16::from(b)));
                for &p in pos {
                    syms[base + p as usize] = 256;
                }
            }
        }
    }

    #[inline(always)]
    pub fn push_eob(&mut self, eob: u16) {
        match self {
            OutSink::U8(sb) => sb.eob = eob,
            OutSink::U16(syms) => syms.push(eob),
        }
    }
}

/// Extracted metadata and production reference outputs for one bzip2 block.
#[derive(Clone)]
pub struct ParsedBlock {
    pub block_idx: usize,
    #[allow(dead_code)]
    pub start_bit: u64,
    pub payload_bit: u64,
    pub end_bit: u64,
    pub alpha: usize,
    pub eob: u16,
    #[allow(dead_code)]
    pub n_groups: usize,
    pub n_sel: usize,
    pub used_groups: u8,
    pub runs: Vec<(u8, u16)>,
    pub lens: Vec<Vec<u8>>,
    pub seq_to_unseq: [u8; 256],
    pub max_len: usize,
    #[allow(dead_code)]
    pub orig_ptr: u32,
    #[allow(dead_code)]
    pub crc: u32,
    pub takes_runs: bool,
    pub ref_syms: Vec<u16>,
    pub ref_n: usize,
}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

/// Exact production `takes_runs_slice` decision.
pub fn takes_runs_u16(max_len: usize, syms: &[u16]) -> bool {
    const WINDOW: usize = 64;
    const WINDOWS: usize = 64;
    const RUN_SHARE: usize = 32;
    const WIDENED_RUN_SHARE: usize = 8;
    let len = syms.len();
    if max_len >= (1 << 24) || 4 * len > 3 * max_len {
        return false;
    }
    let share = if 2 * len <= max_len {
        RUN_SHARE
    } else {
        WIDENED_RUN_SHARE
    };
    if len <= WINDOW * WINDOWS {
        let need = len.div_ceil(share);
        let mut runs = 0usize;
        for &s in syms {
            runs += usize::from(s <= 1);
        }
        runs >= need
    } else {
        let need = (WINDOW * WINDOWS) / share;
        let step = len / WINDOWS;
        let mut runs = 0usize;
        for i in 0..WINDOWS {
            let w = &syms[i * step..i * step + WINDOW];
            runs += w.iter().map(|&s| usize::from(s <= 1)).sum::<usize>();
            if runs >= need {
                return true;
            }
            if runs + (WINDOWS - 1 - i) * WINDOW < need {
                return false;
            }
        }
        runs >= need
    }
}

/// O(1) `takes_runs` decision directly from `BitmapBuf` (`end`, `dense_lits.len()`, `max_len`).
#[inline(always)]
pub fn takes_runs_bitmap(max_len: usize, bmp: &BitmapBuf) -> bool {
    let len = bmp.end + 1; // matches `syms.len()` including EOB
    if max_len >= (1 << 24) || 4 * len > 3 * max_len {
        return false;
    }
    let run_syms = bmp.end - bmp.dense_lits.len();
    let share = if 2 * len <= max_len { 32 } else { 8 };
    share * run_syms >= len
}

/// Parse one block's header + selector runs + code lengths from `data` starting at `start_bit`.
#[allow(clippy::type_complexity)]
pub fn parse_block_header(
    data: &[u8],
    start_bit: u64,
) -> Result<
    (
        usize,
        usize,
        usize,
        u8,
        Vec<(u8, u16)>,
        Vec<Vec<u8>>,
        [u8; 256],
        u32,
        u32,
        Reg,
    ),
    ErrorKind,
> {
    let mut r = Reg::at(data, start_bit);
    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = r.bits(data, 32);
    if r.bit(data) {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let w = r.bits(data, 16) as u16;
            for j in 0..16 {
                if w & (0x8000 >> j) != 0 {
                    seq_to_unseq[n_in_use] = (i * 16 + j) as u8;
                    n_in_use += 1;
                }
            }
        }
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        return Err(ErrorKind::BadSelectors);
    }

    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut runs: Vec<(u8, u16)> = Vec::new();
    let mut used_groups = 0u8;
    let mut prev_g = 255u8;
    let mut prev_run = 0u16;
    for s_idx in 0..n_sel {
        let mut j = 0usize;
        while r.bit(data) {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
        }
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        let g = mtf_take(&mut mtf, j);
        if s_idx < MAX_SELECTORS {
            if g == prev_g {
                prev_run += 1;
            } else {
                if prev_run > 0 {
                    runs.push((prev_g, prev_run));
                }
                prev_g = g;
                prev_run = 1;
                used_groups |= 1u8 << g;
            }
        }
    }
    if prev_run > 0 {
        runs.push((prev_g, prev_run));
    }

    let mut lens = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let mut cur = r.bits(data, 5) as i32;
        let mut tl = vec![0u8; alpha];
        for slot in &mut tl {
            loop {
                if !(1..=20).contains(&cur) {
                    return Err(ErrorKind::BadCodeLength);
                }
                if !r.bit(data) {
                    break;
                }
                if r.bit(data) {
                    cur -= 1;
                } else {
                    cur += 1;
                }
                if r.overran(data) {
                    return Err(ErrorKind::Truncated);
                }
            }
            *slot = cur as u8;
        }
        lens.push(tl);
    }
    Ok((
        alpha,
        n_groups,
        n_sel,
        used_groups,
        runs,
        lens,
        seq_to_unseq,
        orig_ptr,
        crc,
        r,
    ))
}

/// Parse all blocks in a (possibly multi-stream) `.bz2` buffer and collect production
/// `mibz2::block::read_item` reference symbols + exact bit bounds.
pub fn parse_corpus(data: &[u8]) -> Vec<ParsedBlock> {
    let mut blocks = Vec::new();
    let mut byte_pos = 0usize;
    while byte_pos < data.len() {
        assert!(
            byte_pos + 4 <= data.len() && &data[byte_pos..byte_pos + 3] == b"BZh",
            "expected BZh header at byte {byte_pos}"
        );
        let level = (data[byte_pos + 3] - b'0') as u32;
        assert!((1..=9).contains(&level));
        let max_len = (level as usize) * 100_000;
        let mut br = ProdBits::at(data, (byte_pos as u64 + 4) * 8);
        loop {
            let start_bit = br.bit_pos();
            let mut peek_r = Reg::at(data, start_bit);
            let magic = (peek_r.bits(data, 24) as u64) << 24 | peek_r.bits(data, 24) as u64;
            if magic == END_MAGIC {
                let item = read_item(&mut br, level, Vec::new()).expect("prod read_item end");
                assert!(matches!(item, Item::End(_)));
                let end_bit = br.bit_pos();
                byte_pos = end_bit.div_ceil(8) as usize;
                break;
            }
            let (
                alpha,
                n_groups,
                n_sel,
                used_groups,
                runs,
                lens,
                seq_to_unseq,
                orig_ptr,
                crc,
                r_hdr,
            ) = parse_block_header(data, start_bit).expect("parse_block_header");
            let payload_bit = r_hdr.bit_pos();
            let item = read_item(&mut br, level, Vec::new()).expect("prod read_item block");
            let end_bit = br.bit_pos();
            let sym_struct: Symbols = match item {
                Item::Block(b) => b,
                Item::End(_) => panic!("unexpected end"),
            };
            assert_eq!(sym_struct.seq_to_unseq, seq_to_unseq);
            assert_eq!(sym_struct.orig_ptr, orig_ptr);
            assert_eq!(sym_struct.crc, crc);
            assert_eq!(sym_struct.max_len, max_len);
            let tr = takes_runs_u16(max_len, &sym_struct.syms);
            // Compute reference decoded block length `n` via scalar MTF count
            let mut n_ref = 0usize;
            let mut run = 0u32;
            let mut weight = 1u32;
            for &s in &sym_struct.syms {
                if s <= 1 {
                    run += (s as u32 + 1) * weight;
                    weight <<= 1;
                } else {
                    n_ref += run as usize;
                    run = 0;
                    weight = 1;
                    if s == sym_struct.eob {
                        break;
                    }
                    n_ref += 1;
                }
            }
            blocks.push(ParsedBlock {
                block_idx: blocks.len(),
                start_bit,
                payload_bit,
                end_bit,
                alpha,
                eob: sym_struct.eob,
                n_groups,
                n_sel,
                used_groups,
                runs,
                lens,
                seq_to_unseq,
                max_len,
                orig_ptr,
                crc,
                takes_runs: tr,
                ref_syms: sym_struct.syms,
                ref_n: n_ref,
            });
        }
    }
    blocks
}
