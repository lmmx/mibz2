#![forbid(unsafe_code)]
//! Stream block parser & production reference extractor using `mibz2::block::read_item`.
//!
//! Extracts exact block bit offsets, selector runs, and per-group Huffman code lengths
//! for every block in a (possibly multi-stream) `.bz2` file, and records production
//! `mibz2::block::read_item`'s exact `Vec<u16>` symbol stream and end bit position for
//! 100% bit-exact conformance checks.

use crate::bits::Reg;
use mibz2::bits::Bits as ProdBits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub const MAX_ALPHA: usize = 258;
pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const GROUP: usize = 50;
pub const PAIR_GATE_SEL: usize = 64;
pub const TRIPLE_GATE_SEL: usize = 1024;

/// Compact `u8` + sparse `pos256` symbol buffer (matching `u8-syms-handover` representation).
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
    }

    pub fn reserve_block(&mut self, cap: usize) {
        if self.bytes.capacity() < cap {
            self.bytes.reserve(cap - self.bytes.len());
        }
    }

    /// Convert to production `Vec<u16>` (including trailing `eob`) for exactness checks.
    pub fn to_u16_vec(&self) -> Vec<u16> {
        let mut out: Vec<u16> = self.bytes.iter().map(|&b| u16::from(b)).collect();
        for &p in &self.pos256 {
            out[p as usize] = 256;
        }
        out.push(self.eob);
        out
    }
}

/// Output sink supporting both direct `SymBuf` (`u8 + pos256`) and production `Vec<u16>`.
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

/// Extracted metadata for one bzip2 block in a corpus slice.
#[derive(Clone)]
pub struct ParsedBlock {
    pub block_idx: usize,
    /// Bit offset of the 48-bit `BLOCK_MAGIC`
    #[allow(dead_code)]
    pub start_bit: u64,
    /// Bit offset immediately after the Huffman length tables (start of A3 symbol payload)
    pub payload_bit: u64,
    /// Exact bit offset immediately after EOB (from production `mibz2::block::read_item`)
    pub end_bit: u64,
    pub alpha: usize,
    pub eob: u16,
    pub n_groups: usize,
    pub n_sel: usize,
    pub used_groups: u8,
    pub runs: Vec<(u8, u16)>,
    pub lens: Vec<Vec<u8>>,
    /// Reference symbol stream from production `mibz2::block::read_item`
    pub ref_syms: Vec<u16>,
}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

/// Parse one block's header + selector runs + code lengths from `data` starting at `start_bit`.
/// Returns `(alpha, n_groups, n_sel, used_groups, runs, lens, r_after_header)`.
#[allow(clippy::type_complexity)]
pub fn parse_block_header(
    data: &[u8],
    start_bit: u64,
) -> Result<(usize, usize, usize, u8, Vec<(u8, u16)>, Vec<Vec<u8>>, Reg), ErrorKind> {
    let mut r = Reg::at(data, start_bit);
    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let _crc = r.bits(data, 32);
    if r.bit(data) {
        return Err(ErrorKind::Randomised);
    }
    let _orig_ptr = r.bits(data, 24);
    let in_use16 = r.bits(data, 16) as u16;
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let w = r.bits(data, 16) as u16;
            n_in_use += w.count_ones() as usize;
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
    Ok((alpha, n_groups, n_sel, used_groups, runs, lens, r))
}

/// Parse all blocks in a (possibly concatenated multi-stream) `.bz2` buffer and collect
/// production `mibz2::block::read_item` reference symbols + exact bit bounds.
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
        let mut br = ProdBits::at(data, (byte_pos as u64 + 4) * 8);
        loop {
            let start_bit = br.bit_pos();
            // Peek magic first to distinguish END_MAGIC vs BLOCK_MAGIC
            let mut peek_r = Reg::at(data, start_bit);
            let magic = (peek_r.bits(data, 24) as u64) << 24 | peek_r.bits(data, 24) as u64;
            if magic == END_MAGIC {
                let item = read_item(&mut br, level, Vec::new()).expect("prod read_item end");
                assert!(matches!(item, Item::End(_)));
                let end_bit = br.bit_pos();
                byte_pos = end_bit.div_ceil(8) as usize;
                break;
            }
            let (alpha, n_groups, n_sel, used_groups, runs, lens, r_hdr) =
                parse_block_header(data, start_bit).expect("parse_block_header");
            let payload_bit = r_hdr.bit_pos();
            let item = read_item(&mut br, level, Vec::new()).expect("prod read_item block");
            let end_bit = br.bit_pos();
            let syms = match item {
                Item::Block(s) => s.syms,
                Item::End(_) => unreachable!(),
            };
            blocks.push(ParsedBlock {
                block_idx: blocks.len(),
                start_bit,
                payload_bit,
                end_bit,
                alpha,
                eob: (alpha - 1) as u16,
                n_groups,
                n_sel,
                used_groups,
                runs,
                lens,
                ref_syms: syms,
            });
        }
    }
    blocks
}
