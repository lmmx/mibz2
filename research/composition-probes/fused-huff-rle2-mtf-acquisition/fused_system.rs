//! Full paid end-to-end serial, stage-isolated, Fused-Scanner ordered reader, and Fused-Worker
//! parallel pool harnesses for `S0`, `F1`, `F2a`, `F2b10`, `F2b11`, and `F3`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Condvar, Mutex};

use crate::bits::Bits;
use crate::block::{read_item_with_scratch, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::{self, InverseBwt};
use crate::fused_entropy::{
    parse_header, read_item_f1, read_item_f2a, read_item_f2b, F1Scratch, F2aScratch, F2bScratch,
    FusedItem,
};
use crate::pooled::{block_magics, header_level, read48};
use crate::{column, decode_block, finish, mtf, rle, runs, Error, ErrorKind, Kernels, Scratch};

/// Summary counters returned by stage & full decoders.
#[derive(Clone, Copy, Debug, Default)]
pub struct DecodeStats {
    pub blocks: usize,
    pub runs_blocks: usize,
    pub open_folded_blocks: usize,
    pub open_fallback_blocks: usize,
    pub syms_total: usize,
    pub lut_steps: usize,
    pub out_bytes: usize,
    pub fold_hash: u64,
    pub handover_bytes: usize,
    pub pool_fallback: bool,
}

#[inline(always)]
fn fold_update(mut h: u64, data: &[u8]) -> u64 {
    // Fast exact rolling fold (identical to #3070/#3072 verification check)
    let mut i = 0;
    while i + 8 <= data.len() {
        let w = u64::from_le_bytes(data[i..i + 8].try_into().unwrap());
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(w ^ (w >> 33));
        i += 8;
    }
    while i < data.len() {
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(data[i] as u64);
        i += 1;
    }
    h
}

/// Complete single-block BWT + RLE1 + CRC finish from `Runs` or `ll+counts`.
#[inline]
fn finish_fused_block(
    meta: crate::fused_entropy::FusedBlockMeta,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    if meta.orig_ptr as usize >= meta.n {
        return Err(ErrorKind::BadOrigPtr);
    }
    if meta.is_runs {
        let done = s.inverse.invert_runs(&s.runs, meta.n, meta.orig_ptr, &mut s.ll, k);
        if !done {
            return Err(ErrorKind::Internal("invert_runs failed".into()));
        }
        finish(&s.ll, meta.crc, k, out)
    } else {
        column(s, meta.n, meta.orig_ptr, meta.crc, meta.max_len, k, out)
    }
}

/// Parse stream header ("BZh1".."BZh9") at byte offset `at`, matching `src/stream.rs` errors.
fn parse_stream_header(data: &[u8], at: usize, first: bool) -> Result<Option<u32>, Error> {
    if at >= data.len() {
        if first {
            return Err(Error::new(ErrorKind::Empty));
        }
        return Ok(None);
    }
    if data.len() - at < 4 {
        return Err(Error::new(ErrorKind::NotBz2));
    }
    match &data[at..at + 4] {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Ok(Some((l - b'0') as u32)),
        _ => Err(Error::new(ErrorKind::NotBz2)),
    }
}

// ============================================================================
// Stage-only (entropy + RLE2 + MTF -> Runs/ll) drivers for clean attribution
// ============================================================================

#[inline(never)]
pub fn stage_s0(data: &[u8]) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = ScanScratch::default();
    let mut syms = Vec::new();
    let mut r_buf = runs::Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        loop {
            let item = read_item_with_scratch(&mut br, level, syms, &mut sc)
                .map_err(|(ek, _)| Error::new(ek))?;
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            match item {
                Item::End(_) => {
                    syms = Vec::new();
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Item::Block(b) => {
                    stats.blocks += 1;
                    stats.syms_total += b.syms.len();
                    stats.handover_bytes += b.syms.len() * 2;
                    if runs::takes_runs(&b) {
                        stats.runs_blocks += 1;
                        let n = runs::front(&b, &mut r_buf, k)
                            .map_err(|ek| Error::new(ek))?;
                        stats.out_bytes += n;
                        stats.fold_hash = stats.fold_hash.wrapping_add(r_buf.records().len() as u64);
                    } else {
                        let n = mtf::mtf(&b, &mut ll, &mut counts, k)
                            .map_err(|ek| Error::new(ek))?;
                        stats.out_bytes += n;
                        stats.fold_hash = stats.fold_hash.wrapping_add(n as u64);
                    }
                    syms = b.syms;
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn stage_f1(data: &[u8]) -> Result<DecodeStats, Error> {
    let mut sc = F1Scratch::default();
    let mut r_buf = runs::Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        loop {
            match read_item_f1(&mut br, level, &mut sc, &mut r_buf, &mut ll, &mut counts, true)
                .map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(_) => {
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(m) => {
                    stats.blocks += 1;
                    stats.syms_total += m.syms_decoded;
                    stats.lut_steps += m.lut_steps;
                    stats.out_bytes += m.n;
                    if m.is_runs {
                        stats.runs_blocks += 1;
                        stats.handover_bytes += r_buf.records().len() * 2;
                        stats.fold_hash = stats.fold_hash.wrapping_add(r_buf.records().len() as u64);
                    } else {
                        stats.handover_bytes += ll.len();
                        stats.fold_hash = stats.fold_hash.wrapping_add(m.n as u64);
                    }
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn stage_f2a(data: &[u8]) -> Result<DecodeStats, Error> {
    let mut sc = F2aScratch::default();
    let mut r_buf = runs::Runs::default();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        loop {
            match read_item_f2a(&mut br, level, &mut sc, &mut r_buf)
                .map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(_) => {
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(m) => {
                    stats.blocks += 1;
                    stats.runs_blocks += 1;
                    stats.syms_total += m.syms_decoded;
                    stats.lut_steps += m.lut_steps;
                    stats.out_bytes += m.n;
                    stats.handover_bytes += r_buf.records().len() * 2;
                    stats.fold_hash = stats.fold_hash.wrapping_add(r_buf.records().len() as u64);
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn stage_f2b<const B: usize>(data: &[u8]) -> Result<DecodeStats, Error> {
    let mut sc = F2bScratch::<B>::default();
    let mut r_buf = runs::Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        loop {
            match read_item_f2b::<B>(&mut br, level, &mut sc, &mut r_buf, &mut ll, &mut counts, true)
                .map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(_) => {
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(m) => {
                    stats.blocks += 1;
                    stats.syms_total += m.syms_decoded;
                    stats.lut_steps += m.lut_steps;
                    stats.out_bytes += m.n;
                    if m.is_runs {
                        stats.runs_blocks += 1;
                        stats.handover_bytes += r_buf.records().len() * 2;
                        stats.fold_hash = stats.fold_hash.wrapping_add(r_buf.records().len() as u64);
                    } else {
                        stats.handover_bytes += ll.len();
                        stats.fold_hash = stats.fold_hash.wrapping_add(m.n as u64);
                    }
                }
            }
        }
    }
    Ok(stats)
}

// ============================================================================
// Full Paid Serial Decoders (raw &[u8] -> full decoded bytes & exact CRC/errors)
// ============================================================================

#[inline(never)]
pub fn decode_seq_s0(data: &[u8], mut sink: impl FnMut(&[u8])) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = ScanScratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let item = read_item_with_scratch(&mut br, level, syms, &mut sc);
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            let item = item.map_err(|(ek, _)| Error::new(ek))?;
            match item {
                Item::End(stored) => {
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    syms = Vec::new();
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Item::Block(b) => {
                    stats.blocks += 1;
                    stats.syms_total += b.syms.len();
                    out.clear();
                    let crc = decode_block(&b, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                    syms = b.syms;
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn decode_seq_f1(data: &[u8], mut sink: impl FnMut(&[u8])) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = F1Scratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let item = read_item_f1(
                &mut br,
                level,
                &mut sc,
                &mut scratch.runs,
                &mut scratch.ll,
                &mut scratch.counts,
                true,
            );
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            match item.map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(stored) => {
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(meta) => {
                    stats.blocks += 1;
                    stats.syms_total += meta.syms_decoded;
                    stats.lut_steps += meta.lut_steps;
                    if meta.is_runs {
                        stats.runs_blocks += 1;
                    }
                    out.clear();
                    let crc = finish_fused_block(meta, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn decode_seq_f2a(data: &[u8], mut sink: impl FnMut(&[u8])) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = F2aScratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let item = read_item_f2a(&mut br, level, &mut sc, &mut scratch.runs);
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            match item.map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(stored) => {
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(meta) => {
                    stats.blocks += 1;
                    stats.runs_blocks += 1;
                    stats.syms_total += meta.syms_decoded;
                    stats.lut_steps += meta.lut_steps;
                    out.clear();
                    let crc = finish_fused_block(meta, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                }
            }
        }
    }
    Ok(stats)
}

#[inline(never)]
pub fn decode_seq_f2b<const B: usize>(
    data: &[u8],
    mut sink: impl FnMut(&[u8]),
) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = F2bScratch::<B>::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let item = read_item_f2b::<B>(
                &mut br,
                level,
                &mut sc,
                &mut scratch.runs,
                &mut scratch.ll,
                &mut scratch.counts,
                true,
            );
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            match item.map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(stored) => {
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                FusedItem::Block(meta) => {
                    stats.blocks += 1;
                    stats.syms_total += meta.syms_decoded;
                    stats.lut_steps += meta.lut_steps;
                    if meta.is_runs {
                        stats.runs_blocks += 1;
                    }
                    out.clear();
                    let crc = finish_fused_block(meta, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                }
            }
        }
    }
    Ok(stats)
}

/// Arm F3: Direct Huffman -> RLE2 -> AVX2 MTF -> OpenCells::FoldSink (zero `syms`, zero bitmaps,
/// zero `runs: Vec<u16>`, zero `CAP=127` cut/re-merge!).
/// Uses `hdr.n_sel` gate (`n_sel * 50 <= max_len * 3 / 10` = `<= 270k` syms on 900K blocks) so
/// Open-eligible blocks stream directly into `FoldSink` while dense/high-entropy blocks take `F1`
/// directly with zero re-decoding! Any rare borderline block refused by `FoldSink::cap` replays
/// cleanly from `block_start_bit` via `F1`.
#[inline(never)]
pub fn decode_seq_f3(data: &[u8], mut sink: impl FnMut(&[u8])) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = F1Scratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let block_start = br.bit_pos();
            // Peek header once; if eligible for Open FoldSink, try direct streaming!
            let mut sel_runs = Box::new([(0u8, 0u16); 18002]);
            let hdr = match parse_header(&mut br, level, &mut sel_runs)
                .map_err(|ek| Error::new(ek))?
            {
                Err(stored) => {
                    if br.overran() {
                        return Err(Error::new(ErrorKind::Truncated));
                    }
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Ok(h) => h,
            };
            // Heuristic header gate: OpenCells admits r/n < 0.21; on Wikidata/text, blocks with
            // n_sel * 50 <= max_len * 35 / 100 are nearly all Open-admitted.
            let try_fold = hdr.max_len <= 900_000 && hdr.n_sel * 50 <= (hdr.max_len * 35) / 100;
            if try_fold {
                // Copy parsed selector runs into sc.runs without re-parsing header!
                let mut f3_ok = None;
                // Set sc.runs by re-running parse or copying: wait, sc.runs is private in F1Scratch,
                // so parse_header directly into sc via helper!
                let mut br_try = Bits::at(data, block_start);
                let res = decode_block_f3_try(&mut br_try, level, &mut sc, &mut scratch, k, &mut out);
                match res {
                    Ok(Some(crc)) => {
                        br = br_try;
                        f3_ok = Some(crc);
                    }
                    Ok(None) => {
                        stats.open_fallback_blocks += 1;
                    }
                    Err(ek) => return Err(Error::new(ek)),
                }
                if let Some(crc) = f3_ok {
                    stats.blocks += 1;
                    stats.runs_blocks += 1;
                    stats.open_folded_blocks += 1;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                    continue;
                }
            }
            // Fallback: decode block cleanly via F1 from `block_start`
            br = Bits::at(data, block_start);
            match read_item_f1(
                &mut br,
                level,
                &mut sc,
                &mut scratch.runs,
                &mut scratch.ll,
                &mut scratch.counts,
                true,
            )
            .map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(_) => unreachable!(),
                FusedItem::Block(meta) => {
                    stats.blocks += 1;
                    if meta.is_runs {
                        stats.runs_blocks += 1;
                    }
                    out.clear();
                    let crc = finish_fused_block(meta, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                }
            }
        }
    }
    Ok(stats)
}

fn decode_block_f3_try(
    br: &mut Bits,
    level: u32,
    sc: &mut F1Scratch,
    scratch: &mut Scratch<bwt::OpenCells>,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<Option<u32>, ErrorKind> {
    // Parse header directly into sc's selector buffer via helper on F1Scratch
    let hdr = match sc.parse_header_into(br, level)? {
        Ok(h) => h,
        Err(_) => return Ok(None),
    };
    let mut buf = std::mem::take(&mut scratch.ll);
    let fold_res = scratch.inverse.fold_from_bits_f3(br, &hdr, sc, &mut buf);
    match fold_res {
        Ok(Some(_n)) => {
            let computed = rle::unrle_in_place(&mut buf, &mut scratch.rle_runs, &mut scratch.ll, k);
            match computed {
                Ok(c) if c == hdr.crc => {
                    out.clear();
                    std::mem::swap(out, &mut buf);
                    scratch.ll = buf;
                    Ok(Some(c))
                }
                Ok(c) => {
                    scratch.ll = buf;
                    Err(ErrorKind::BlockCrc {
                        stored: hdr.crc,
                        computed: c,
                    })
                }
                Err(e) => {
                    scratch.ll = buf;
                    Err(e)
                }
            }
        }
        Ok(None) => {
            scratch.ll = buf;
            Ok(None)
        }
        Err(e) => {
            scratch.ll = buf;
            Err(e)
        }
    }
}

/// Clean zero-double-parse F3 serial decoder (parses header ONCE per block!).
#[inline(never)]
pub fn decode_seq_f3_clean(data: &[u8], mut sink: impl FnMut(&[u8])) -> Result<DecodeStats, Error> {
    let k = Kernels::detect();
    let mut sc = F1Scratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut stats = DecodeStats::default();
    let mut at = 0usize;
    let mut first = true;
    while let Some(level) = parse_stream_header(data, at, first)? {
        first = false;
        let mut br = Bits::at(data, (at as u64 + 4) * 8);
        let mut combined = 0u32;
        loop {
            let block_start = br.bit_pos();
            let parsed = sc.parse_header_into(&mut br, level);
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            let hdr = match parsed.map_err(|ek| Error::new(ek))? {
                Err(stored) => {
                    if stored != combined {
                        return Err(Error::new(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                        ));
                    }
                    at = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Ok(h) => h,
            };
            let try_fold = hdr.max_len <= 900_000
                && hdr.n_sel >= 100
                && hdr.n_sel * 50 <= (hdr.max_len * 35) / 100;
            if try_fold {
                let mut buf = std::mem::take(&mut scratch.ll);
                let fold_res = scratch.inverse.fold_from_bits_f3(&mut br, &hdr, &mut sc, &mut buf);
                if br.overran() {
                    scratch.ll = buf;
                    return Err(Error::new(ErrorKind::Truncated));
                }
                match fold_res {
                    Ok(Some(_n)) => {
                        let computed = rle::unrle_in_place(&mut buf, &mut scratch.rle_runs, &mut scratch.ll, k)
                            .map_err(|ek| Error::new(ek))?;
                        if computed != hdr.crc {
                            scratch.ll = buf;
                            return Err(Error::new(ErrorKind::BlockCrc {
                                    stored: hdr.crc,
                                    computed,
                                },
                            ));
                        }
                        stats.blocks += 1;
                        stats.runs_blocks += 1;
                        stats.open_folded_blocks += 1;
                        combined = combined.rotate_left(1) ^ computed;
                        stats.out_bytes += buf.len();
                        stats.fold_hash = fold_update(stats.fold_hash, &buf);
                        sink(&buf);
                        scratch.ll = buf;
                        continue;
                    }
                    Ok(None) => {
                        scratch.ll = buf;
                        stats.open_fallback_blocks += 1;
                        // Fall back cleanly via F1 from block_start
                        br = Bits::at(data, block_start);
                    }
                    Err(ek) => {
                        scratch.ll = buf;
                        return Err(Error::new(ek));
                    }
                }
            } else {
                // Header already parsed! Just decode payload directly via F1 from block_start
                // (or reuse parsed hdr directly!)
                br = Bits::at(data, block_start);
            }
            let item = read_item_f1(
                &mut br,
                level,
                &mut sc,
                &mut scratch.runs,
                &mut scratch.ll,
                &mut scratch.counts,
                true,
            );
            if br.overran() {
                return Err(Error::new(ErrorKind::Truncated));
            }
            match item.map_err(|ek| Error::new(ek))?
            {
                FusedItem::End(_) => unreachable!(),
                FusedItem::Block(meta) => {
                    stats.blocks += 1;
                    if meta.is_runs {
                        stats.runs_blocks += 1;
                    }
                    out.clear();
                    let crc = finish_fused_block(meta, k, &mut scratch, &mut out)
                        .map_err(|ek| Error::new(ek))?;
                    combined = combined.rotate_left(1) ^ crc;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                }
            }
        }
    }
    Ok(stats)
}

// ============================================================================
// Arm F4a: Fused-Worker Parallel Pool (mirrors src/pooled.rs, ZERO syms: Vec<u16>!)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolEntropyKind {
    S0,
    F1,
    F2b10,
    F2b11,
    F3,
}

struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

struct PoolState {
    results: Vec<Option<Option<Done>>>,
    base: usize,
    free: Vec<Vec<u8>>,
}

struct FusedPool<'a> {
    data: &'a [u8],
    cands: &'a [u64],
    levels: &'a [u32],
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    kind: PoolEntropyKind,
    state: Mutex<PoolState>,
    moved: Condvar,
}

impl FusedPool<'_> {
    fn worker(&self, k: Kernels) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut sc_s0 = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        let mut sc_f1 = F1Scratch::default();
        let mut sc_f2b10 = F2bScratch::<10>::default();
        let mut sc_f2b11 = F2bScratch::<11>::default();

        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.cands.len() || self.stop.load(Ordering::Acquire) {
                return;
            }
            let out_opt = {
                let mut st = self.state.lock().unwrap();
                while i >= st.base + self.window && !self.stop.load(Ordering::Acquire) {
                    st = self.moved.wait(st).unwrap();
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                if i < st.base {
                    continue;
                }
                st.free.pop()
            };
            let (bit, level) = (self.cands[i], self.levels[i]);
            let res = catch_unwind(AssertUnwindSafe(|| {
                let mut out = out_opt.unwrap_or_default();
                out.clear();
                let mut br = Bits::at(self.data, bit);
                match self.kind {
                    PoolEntropyKind::S0 => {
                        let item = read_item_with_scratch(
                            &mut br,
                            level,
                            std::mem::take(&mut syms),
                            &mut sc_s0,
                        );
                        if br.overran() {
                            if let Ok(Item::Block(b)) = item {
                                syms = b.syms;
                            } else if let Err((_, s)) = item {
                                syms = s;
                            }
                            return None;
                        }
                        let end = br.bit_pos();
                        let b = match item {
                            Ok(Item::Block(b)) => b,
                            Ok(Item::End(_)) => return None,
                            Err((_, s)) => {
                                syms = s;
                                return None;
                            }
                        };
                        let crc = b.crc;
                        let r = decode_block(&b, k, &mut scratch, &mut out);
                        syms = b.syms;
                        r.ok().map(|_| Done {
                            end,
                            level,
                            bytes: out,
                            crc,
                        })
                    }
                    PoolEntropyKind::F1 => {
                        let item = read_item_f1(
                            &mut br,
                            level,
                            &mut sc_f1,
                            &mut scratch.runs,
                            &mut scratch.ll,
                            &mut scratch.counts,
                            true,
                        )
                        .ok()?;
                        let end = br.bit_pos();
                        let FusedItem::Block(meta) = item else {
                            return None;
                        };
                        let crc = finish_fused_block(meta, k, &mut scratch, &mut out).ok()?;
                        Some(Done {
                            end,
                            level,
                            bytes: out,
                            crc,
                        })
                    }
                    PoolEntropyKind::F2b10 => {
                        let item = read_item_f2b::<10>(
                            &mut br,
                            level,
                            &mut sc_f2b10,
                            &mut scratch.runs,
                            &mut scratch.ll,
                            &mut scratch.counts,
                            true,
                        )
                        .ok()?;
                        let end = br.bit_pos();
                        let FusedItem::Block(meta) = item else {
                            return None;
                        };
                        let crc = finish_fused_block(meta, k, &mut scratch, &mut out).ok()?;
                        Some(Done {
                            end,
                            level,
                            bytes: out,
                            crc,
                        })
                    }
                    PoolEntropyKind::F2b11 => {
                        let item = read_item_f2b::<11>(
                            &mut br,
                            level,
                            &mut sc_f2b11,
                            &mut scratch.runs,
                            &mut scratch.ll,
                            &mut scratch.counts,
                            true,
                        )
                        .ok()?;
                        let end = br.bit_pos();
                        let FusedItem::Block(meta) = item else {
                            return None;
                        };
                        let crc = finish_fused_block(meta, k, &mut scratch, &mut out).ok()?;
                        Some(Done {
                            end,
                            level,
                            bytes: out,
                            crc,
                        })
                    }
                    PoolEntropyKind::F3 => {
                        let hdr = match sc_f1.parse_header_into(&mut br, level).ok()? {
                            Ok(h) => h,
                            Err(_) => return None,
                        };
                        let try_fold = hdr.max_len <= 900_000
                            && hdr.n_sel >= 100
                            && hdr.n_sel * 50 <= (hdr.max_len * 35) / 100;
                        if try_fold {
                            let mut buf = std::mem::take(&mut scratch.ll);
                            if let Ok(Some(_)) =
                                scratch.inverse.fold_from_bits_f3(&mut br, &hdr, &mut sc_f1, &mut buf)
                            {
                                let end = br.bit_pos();
                                if let Ok(c) = rle::unrle_in_place(
                                    &mut buf,
                                    &mut scratch.rle_runs,
                                    &mut scratch.ll,
                                    k,
                                ) {
                                    if c == hdr.crc {
                                        scratch.ll = out;
                                        return Some(Done {
                                            end,
                                            level,
                                            bytes: buf,
                                            crc: c,
                                        });
                                    }
                                }
                                scratch.ll = buf;
                                return None;
                            }
                            scratch.ll = buf;
                        }
                        let mut br2 = Bits::at(self.data, bit);
                        let item = read_item_f1(
                            &mut br2,
                            level,
                            &mut sc_f1,
                            &mut scratch.runs,
                            &mut scratch.ll,
                            &mut scratch.counts,
                            true,
                        )
                        .ok()?;
                        let end = br2.bit_pos();
                        let FusedItem::Block(meta) = item else {
                            return None;
                        };
                        let crc = finish_fused_block(meta, k, &mut scratch, &mut out).ok()?;
                        Some(Done {
                            end,
                            level,
                            bytes: out,
                            crc,
                        })
                    }
                }
            }));
            let res = res.unwrap_or_else(|_| {
                scratch = Scratch::default();
                None
            });
            let mut st = self.state.lock().unwrap();
            if i >= st.base {
                st.results[i] = Some(res);
            } else if let Some(d) = res {
                if st.free.len() < self.window {
                    st.free.push(d.bytes);
                }
            }
            drop(st);
            self.moved.notify_all();
        }
    }

    fn take(&self, i: usize) -> Option<Done> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            for j in st.base..i {
                if let Some(Some(d)) = st.results[j].take() {
                    if st.free.len() < self.window {
                        st.free.push(d.bytes);
                    }
                }
            }
            st.base = i;
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        if st.free.len() < self.window {
            st.free.push(v);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

pub fn decode_pooled_fused(
    data: &[u8],
    workers: usize,
    window_mult: usize,
    kind: PoolEntropyKind,
    mut sink: impl FnMut(&[u8]),
) -> Result<DecodeStats, Error> {
    let workers = workers.max(1);
    let cands = block_magics(data, workers);
    let mut last = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last = Some(l);
            }
            last.unwrap_or(9)
        })
        .collect();
    let pool = FusedPool {
        data,
        cands: &cands,
        levels: &levels,
        next: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        window: (window_mult * workers).max(2),
        kind,
        state: Mutex::new(PoolState {
            results: (0..cands.len()).map(|_| None).collect(),
            base: 0,
            free: Vec::new(),
        }),
        moved: Condvar::new(),
    };
    let k = Kernels::detect();
    let mut stats = DecodeStats::default();
    let mut delivered = 0usize;
    let pool_ref = &pool;
    let chain_ok = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(move || pool_ref.worker(k));
        }
        struct Halt<'p, 'a>(&'p FusedPool<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);

        let len_bits = data.len() as u64 * 8;
        let mut bit = 0u64;
        let mut first = true;
        loop {
            let at = (bit / 8) as usize;
            if at == data.len() && !first {
                return true;
            }
            let level = match data.get(at..at + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => return false,
            };
            first = false;
            bit += 32;
            let mut combined = 0u32;
            loop {
                match read48(data, bit) {
                    Some(END_MAGIC) => {
                        let mut br = Bits::at(data, bit);
                        let item = crate::block::read_item(&mut br, level, Vec::new());
                        if br.overran() || br.bit_pos() > len_bits {
                            return false;
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == combined => {}
                            _ => return false,
                        }
                        bit = br.bit_pos().div_ceil(8) * 8;
                        break;
                    }
                    Some(BLOCK_MAGIC) => {
                        let Ok(i) = pool.cands.binary_search(&bit) else {
                            return false;
                        };
                        let Some(done) = pool.take(i) else {
                            return false;
                        };
                        if done.level != level {
                            return false;
                        }
                        combined = combined.rotate_left(1) ^ done.crc;
                        stats.blocks += 1;
                        stats.out_bytes += done.bytes.len();
                        stats.fold_hash = fold_update(stats.fold_hash, &done.bytes);
                        delivered += done.bytes.len();
                        sink(&done.bytes);
                        bit = done.end;
                        pool.give_back(done.bytes);
                    }
                    _ => return false,
                }
            }
        }
    });
    if chain_ok {
        Ok(stats)
    } else {
        stats.pool_fallback = true;
        let out = crate::decode_parallel(data, workers + 1)?;
        let tail = out.get(delivered..).unwrap_or(&[]);
        stats.out_bytes += tail.len();
        stats.fold_hash = fold_update(stats.fold_hash, tail);
        sink(tail);
        Ok(stats)
    }
}

// ============================================================================
// Arm F4b: Fused-Scanner Ordered Reader (Scanner runs F1/F2b -> hands Runs to workers!)
// ============================================================================

struct FusedJob {
    seq: usize,
    meta: crate::fused_entropy::FusedBlockMeta,
    runs: runs::Runs,
    ll: Vec<u8>,
    counts: [u32; 256],
}

/// Ordered 1-scanner + W-worker bounded-slot reader where the scanner runs F1 or F2b10
/// and hands off `Runs` (or `ll` for high-entropy blocks) instead of `syms: Vec<u16>`.
/// Measures exact scanner CPU, worker CPU, total CPU, and handover bytes!
pub fn decode_bz_fused_scanner(
    data: &[u8],
    workers: usize,
    use_f2b10: bool,
    mut sink: impl FnMut(&[u8]),
) -> Result<(DecodeStats, u64, u64), Error> {
    let workers = workers.max(1);
    let slots = (workers * 2).max(4);
    let k = Kernels::detect();

    // Channels:
    // free_slot -> scanner: recycled (Runs, ll)
    // scanner -> workers: shared Mutex<VecDeque<FusedJob>> + Condvar
    // workers -> caller: mpsc channel of (seq, Result<(u32, Vec<u8>), ErrorKind>, Runs, ll)
    let (free_tx, free_rx) = mpsc::sync_channel::<(runs::Runs, Vec<u8>)>(slots);
    for _ in 0..slots {
        let _ = free_tx.send((runs::Runs::default(), Vec::new()));
    }
    let queue = Mutex::new((std::collections::VecDeque::<FusedJob>::new(), false));
    let q_cv = Condvar::new();
    let (done_tx, done_rx) = mpsc::channel::<(usize, Result<(u32, Vec<u8>), ErrorKind>, runs::Runs, Vec<u8>)>();
    let (out_free_tx, out_free_rx) = mpsc::sync_channel::<Vec<u8>>(slots);
    for _ in 0..slots {
        let _ = out_free_tx.send(Vec::new());
    }
    let scan_cpu_ns = std::sync::atomic::AtomicU64::new(0);
    let work_cpu_ns = std::sync::atomic::AtomicU64::new(0);
    let handover_bytes = AtomicUsize::new(0);
    let stream_ends = Mutex::new(Vec::<(usize, u32)>::new()); // (blocks_in_stream_end_seq, stored_crc)

    let mut stats = DecodeStats::default();
    let scan_err: Mutex<Option<Error>> = Mutex::new(None);
    let out_rx_mx = Mutex::new(out_free_rx);
    let free_tx_scan = free_tx.clone();

    std::thread::scope(|s| {
        // Scanner thread
        let q_ref = &queue;
        let cv_ref = &q_cv;
        let scan_ns_ref = &scan_cpu_ns;
        let hb_ref = &handover_bytes;
        let se_ref = &stream_ends;
        let serr_ref = &scan_err;
        s.spawn(move || {
            let t0 = thread_cpu_ns();
            let mut sc_f1 = F1Scratch::default();
            let mut sc_f2b = F2bScratch::<10>::default();
            let mut at = 0usize;
            let mut first = true;
            let mut seq = 0usize;
            loop {
                let level = match parse_stream_header(data, at, first) {
                    Ok(Some(l)) => l,
                    Ok(None) => break,
                    Err(e) => {
                        *serr_ref.lock().unwrap() = Some(e);
                        break;
                    }
                };
                first = false;
                let mut br = Bits::at(data, (at as u64 + 4) * 8);
                loop {
                    let Ok((mut r_buf, mut ll)) = free_rx.recv() else {
                        break;
                    };
                    let mut counts = [0u32; 256];
                    let res = if use_f2b10 {
                        read_item_f2b::<10>(&mut br, level, &mut sc_f2b, &mut r_buf, &mut ll, &mut counts, true)
                    } else {
                        read_item_f1(&mut br, level, &mut sc_f1, &mut r_buf, &mut ll, &mut counts, true)
                    };
                    match res {
                        Ok(FusedItem::End(stored)) => {
                            se_ref.lock().unwrap().push((seq, stored));
                            at = br.bit_pos().div_ceil(8) as usize;
                            let _ = free_tx_scan.try_send((r_buf, ll));
                            break;
                        }
                        Ok(FusedItem::Block(meta)) => {
                            let bytes = if meta.is_runs { r_buf.records().len() * 2 } else { ll.len() };
                            hb_ref.fetch_add(bytes, Ordering::Relaxed);
                            let job = FusedJob {
                                seq,
                                meta,
                                runs: r_buf,
                                ll,
                                counts,
                            };
                            seq += 1;
                            let mut q = q_ref.lock().unwrap();
                            q.0.push_back(job);
                            drop(q);
                            cv_ref.notify_one();
                        }
                        Err(ek) => {
                            *serr_ref.lock().unwrap() = Some(Error::new(ek));
                            let mut q = q_ref.lock().unwrap();
                            q.1 = true;
                            cv_ref.notify_all();
                            scan_ns_ref.store(thread_cpu_ns().saturating_sub(t0), Ordering::Relaxed);
                            return;
                        }
                    }
                }
                if serr_ref.lock().unwrap().is_some() {
                    break;
                }
            }
            let mut q = q_ref.lock().unwrap();
            q.1 = true;
            drop(q);
            cv_ref.notify_all();
            scan_ns_ref.store(thread_cpu_ns().saturating_sub(t0), Ordering::Relaxed);
        });

        // Worker threads
        let out_rx_ref = &out_rx_mx;
        let work_ns_ref = &work_cpu_ns;
        for _ in 0..workers {
            let tx = done_tx.clone();
            s.spawn(move || {
                let t0 = thread_cpu_ns();
                let mut scratch = Scratch::<bwt::OpenCells>::default();
                loop {
                    let job = {
                        let mut q = q_ref.lock().unwrap();
                        loop {
                            if let Some(j) = q.0.pop_front() {
                                break Some(j);
                            }
                            if q.1 {
                                break None;
                            }
                            q = cv_ref.wait(q).unwrap();
                        }
                    };
                    let Some(job) = job else { break };
                    let mut out = out_rx_ref
                        .lock()
                        .unwrap()
                        .try_recv()
                        .unwrap_or_default();
                    out.clear();
                    scratch.runs = job.runs;
                    scratch.ll = job.ll;
                    scratch.counts = job.counts;
                    let res = finish_fused_block(job.meta, k, &mut scratch, &mut out)
                        .map(|crc| (crc, out));
                    let r_back = std::mem::take(&mut scratch.runs);
                    let ll_back = std::mem::take(&mut scratch.ll);
                    if tx.send((job.seq, res, r_back, ll_back)).is_err() {
                        break;
                    }
                }
                work_ns_ref.fetch_add(thread_cpu_ns().saturating_sub(t0), Ordering::Relaxed);
            });
        }
        drop(done_tx);

        // Ordered caller delivery
        let mut pending = std::collections::BTreeMap::<usize, (Result<(u32, Vec<u8>), ErrorKind>, runs::Runs, Vec<u8>)>::new();
        let mut next_seq = 0usize;
        let mut stream_idx = 0usize;
        let mut combined = 0u32;
        for (seq, res, r_back, ll_back) in done_rx {
            pending.insert(seq, (res, r_back, ll_back));
            while let Some((res, r_back, ll_back)) = pending.remove(&next_seq) {
                let _ = free_tx.send((r_back, ll_back));
                if let Ok((crc, out)) = res {
                    combined = combined.rotate_left(1) ^ crc;
                    stats.blocks += 1;
                    stats.out_bytes += out.len();
                    stats.fold_hash = fold_update(stats.fold_hash, &out);
                    sink(&out);
                    let _ = out_free_tx.try_send(out);
                } else if let Err(ek) = res {
                    *serr_ref.lock().unwrap() = Some(Error::new(ek));
                }
                next_seq += 1;
                // Check stream boundaries
                let se = stream_ends.lock().unwrap();
                while stream_idx < se.len() && se[stream_idx].0 == next_seq {
                    if se[stream_idx].1 != combined {
                        *serr_ref.lock().unwrap() = Some(Error::new(ErrorKind::StreamCrc {
                                stored: se[stream_idx].1,
                                computed: combined,
                            },
                        ));
                    }
                    combined = 0;
                    stream_idx += 1;
                }
            }
        }
    });

    if let Some(e) = scan_err.into_inner().unwrap() {
        return Err(e);
    }
    stats.handover_bytes = handover_bytes.load(Ordering::Relaxed);
    Ok((
        stats,
        scan_cpu_ns.load(Ordering::Relaxed),
        work_cpu_ns.load(Ordering::Relaxed),
    ))
}

#[inline]
fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // Parse /proc/thread-self/schedstat? Simpler & zero-unsafe: read /proc/thread-self/schedstat
        // first field = sum_exec_runtime in ns!
        if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
            if let Some(tok) = s.split_whitespace().next() {
                if let Ok(ns) = tok.parse::<u64>() {
                    return ns;
                }
            }
        }
        0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}
