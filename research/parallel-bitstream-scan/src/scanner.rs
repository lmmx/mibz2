#![forbid(unsafe_code)]
//! Exact multi-scanner parallel cross-block bitstream scanner, bit-chain verifier,
//! and fused scan+decode challenger.
//!
//! All speculative scans run zero-copy on `&[u8]` with private per-thread `ScanScratch`
//! and recycled `Vec<u16>`. Exact bit-chain verification walks from stream 0 bit 32,
//! discarding any false-positive 48-bit magics inside compressed payloads, verifying
//! stream headers, block levels, block CRCs, end-of-stream magics, byte alignment,
//! combined stream CRCs, and trailing bytes with exact `mibz2::Error` parity.

use crate::finder::{find_range, max_probe_byte, FinderVariant, MagicHit, MagicKind};
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, Symbols};
use mibz2::bwt::OpenCells;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Error, ErrorKind, Kernels, Scratch};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Compact exact summary of one verified block in the bitstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockMeta {
    pub index: u64,
    pub bit: u64,
    pub end: u64,
    pub stream: u64,
    pub level: u32,
    pub crc: u32,
    pub orig_ptr: u32,
    pub eob: u16,
    pub n_syms: usize,
    pub syms_hash: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ScanStats {
    /// Sum of finder CPU/wall time across all scanner threads (ns).
    pub finder_ns: u64,
    /// Sum of speculative `read_item_with_scratch` time across all scanner threads (ns).
    pub spec_scan_ns: u64,
    /// Bit-chain reconciliation time (ns).
    pub reconcile_ns: u64,
    /// Total magic hits (block + end) found by the finder.
    pub candidates_found: usize,
    /// Block-magic candidates speculatively scanned.
    pub block_candidates: usize,
    /// True blocks accepted directly from speculative results.
    pub blocks_verified: usize,
    /// Speculative scans discarded (false positives inside compressed payloads or past EOF).
    pub false_positives_discarded: usize,
    /// True blocks requiring exact serial fallback (e.g. missed candidate or level switch).
    pub chain_fallback_rescans: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DecodeStats {
    pub scan: ScanStats,
    /// Sum of `decode_block` time across all threads (ns).
    pub decode_ns: u64,
    /// Ordered output assembly time (ns).
    pub assemble_ns: u64,
    /// Total decoded output bytes.
    pub decoded_bytes: usize,
}

/// Deterministic 64-bit FNV-1a hash of a block's decoded MTF/RLE2 symbol stream + metadata,
/// enabling exact symbol-for-symbol verification without retaining all `Vec<u16>` simultaneously.
#[inline]
pub fn hash_symbols(s: &Symbols) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in &s.seq_to_unseq {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    for &sym in &s.syms {
        h ^= sym as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[inline]
fn initial_stream_level(data: &[u8]) -> u32 {
    if data.len() >= 4 && &data[..3] == b"BZh" && (b'1'..=b'9').contains(&data[3]) {
        (data[3] - b'0') as u32
    } else {
        9
    }
}

/// S0: Matched serial baseline using `mibz2::stream::Scanner::new(SliceSource(data))`.
pub fn serial_scan(data: &[u8]) -> Result<(Vec<BlockMeta>, ScanStats), Error> {
    let t0 = Instant::now();
    let mut sc = Scanner::new(SliceSource(data));
    let mut syms = Vec::new();
    let mut out = Vec::new();
    loop {
        match sc.next(syms)? {
            Event::Done => break,
            Event::Block {
                index,
                bit,
                end,
                stream,
                level,
                symbols,
            } => {
                let syms_hash = hash_symbols(&symbols);
                let n_syms = symbols.syms.len();
                out.push(BlockMeta {
                    index,
                    bit,
                    end,
                    stream,
                    level,
                    crc: symbols.crc,
                    orig_ptr: symbols.orig_ptr,
                    eob: symbols.eob,
                    n_syms,
                    syms_hash,
                });
                syms = symbols.syms;
            }
        }
    }
    let stats = ScanStats {
        spec_scan_ns: t0.elapsed().as_nanos() as u64,
        blocks_verified: out.len(),
        ..Default::default()
    };
    Ok((out, stats))
}

struct SpecBlockMeta {
    bit: u64,
    end: u64,
    level: u32,
    crc: u32,
    orig_ptr: u32,
    eob: u16,
    n_syms: usize,
    syms_hash: u64,
}

fn build_stripes(len: usize, parts: usize) -> Vec<(usize, usize)> {
    let qmax = max_probe_byte(len);
    if qmax == 0 || parts == 0 {
        return Vec::new();
    }
    let n_probes = qmax / 4;
    let p = parts.min(n_probes).max(1);
    let mut stripes = Vec::with_capacity(p);
    for i in 0..p {
        let s = (i * n_probes / p) * 4;
        let e = ((i + 1) * n_probes / p) * 4;
        if s < e {
            stripes.push((s, e));
        }
    }
    stripes
}

fn build_chunk_stripes(len: usize, chunk_bytes: usize) -> Vec<(usize, usize)> {
    let qmax = max_probe_byte(len);
    if qmax == 0 {
        return Vec::new();
    }
    let step = (chunk_bytes.max(4096) / 4) * 4;
    let mut stripes = Vec::with_capacity(qmax / step + 1);
    let mut s = 0usize;
    while s < qmax {
        let e = (s + step).min(qmax);
        stripes.push((s, e));
        s = e;
    }
    stripes
}

#[derive(Default)]
struct WorkerScanOut {
    blocks: Vec<SpecBlockMeta>,
    finder_ns: u64,
    spec_scan_ns: u64,
    candidates_found: usize,
    block_candidates: usize,
    failed_spec: usize,
}

#[allow(clippy::too_many_arguments)]
fn run_scan_stripe(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    finder: FinderVariant,
    spec_level: u32,
    hits: &mut Vec<MagicHit>,
    scratch: &mut ScanScratch,
    syms: &mut Vec<u16>,
    acc: &mut WorkerScanOut,
) {
    hits.clear();
    let tf = Instant::now();
    find_range(finder, data, start_byte, end_byte, hits);
    acc.finder_ns += tf.elapsed().as_nanos() as u64;
    acc.candidates_found += hits.len();

    let ts = Instant::now();
    for hit in hits.iter() {
        if hit.kind != MagicKind::Block {
            continue;
        }
        acc.block_candidates += 1;
        let mut br = Bits::at(data, hit.bit);
        let taken = std::mem::take(syms);
        match read_item_with_scratch(&mut br, spec_level, taken, scratch) {
            Ok(Item::Block(s)) => {
                if br.overran() {
                    *syms = s.syms;
                    acc.failed_spec += 1;
                } else {
                    let syms_hash = hash_symbols(&s);
                    let n_syms = s.syms.len();
                    acc.blocks.push(SpecBlockMeta {
                        bit: hit.bit,
                        end: br.bit_pos(),
                        level: spec_level,
                        crc: s.crc,
                        orig_ptr: s.orig_ptr,
                        eob: s.eob,
                        n_syms,
                        syms_hash,
                    });
                    *syms = s.syms;
                }
            }
            Ok(Item::End(_)) => {
                acc.failed_spec += 1;
            }
            Err((_, back)) => {
                *syms = back;
                acc.failed_spec += 1;
            }
        }
    }
    acc.spec_scan_ns += ts.elapsed().as_nanos() as u64;
}

/// Exact bit-chain verification over speculative `SpecBlockMeta` results.
fn reconcile_scan(
    data: &[u8],
    mut specs: Vec<SpecBlockMeta>,
    mut stats: ScanStats,
) -> Result<(Vec<BlockMeta>, ScanStats), Error> {
    let tr = Instant::now();
    specs.sort_unstable_by_key(|b| b.bit);
    let mut out = Vec::with_capacity(specs.len());
    let mut fallback_scratch = ScanScratch::default();
    let mut fallback_syms = Vec::new();

    let mut bit: u64 = 0;
    let mut first = true;
    let mut blocks: u64 = 0;
    let mut streams: u64 = 0;
    let mut cursor: usize = 0;
    let mut used_spec = 0usize;

    loop {
        let byte_pos = (bit / 8) as usize;
        let hdr_err = |kind| Error {
            kind,
            block: None,
            bit: Some(bit),
        };
        if byte_pos >= data.len() {
            if first {
                return Err(hdr_err(ErrorKind::Empty));
            }
            break;
        }
        let rest = &data[byte_pos..];
        let level = match rest {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => {
                return Err(hdr_err(if first {
                    ErrorKind::NotBz2
                } else {
                    ErrorKind::TrailingData
                }))
            }
        };
        first = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let at = bit;
            let index = blocks;
            let blk_err = |kind| Error {
                kind,
                block: Some(index),
                bit: Some(at),
            };

            // Advance pointer in sorted speculative list to >= at.
            while cursor < specs.len() && specs[cursor].bit < at {
                cursor += 1;
            }

            if cursor < specs.len() && specs[cursor].bit == at && specs[cursor].level == level {
                let sp = &specs[cursor];
                combined = combined.rotate_left(1) ^ sp.crc;
                bit = sp.end;
                blocks += 1;
                used_spec += 1;
                out.push(BlockMeta {
                    index,
                    bit: at,
                    end: sp.end,
                    stream: streams,
                    level,
                    crc: sp.crc,
                    orig_ptr: sp.orig_ptr,
                    eob: sp.eob,
                    n_syms: sp.n_syms,
                    syms_hash: sp.syms_hash,
                });
                cursor += 1;
                continue;
            }

            // Either stream end (`END_MAGIC`), malformed item, level mismatch, or missed block.
            // Execute exact serial `read_item_with_scratch` at `at` to guarantee 100% parity.
            let mut br = Bits::at(data, at);
            let taken = std::mem::take(&mut fallback_syms);
            let item = read_item_with_scratch(&mut br, level, taken, &mut fallback_scratch);
            if br.overran() {
                return Err(blk_err(ErrorKind::Truncated));
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::End(stored)) => {
                    if stored != combined {
                        return Err(blk_err(ErrorKind::StreamCrc {
                            stored,
                            computed: combined,
                        }));
                    }
                    bit = end.div_ceil(8) * 8;
                    streams += 1;
                    break;
                }
                Ok(Item::Block(s)) => {
                    stats.chain_fallback_rescans += 1;
                    combined = combined.rotate_left(1) ^ s.crc;
                    let syms_hash = hash_symbols(&s);
                    let n_syms = s.syms.len();
                    out.push(BlockMeta {
                        index,
                        bit: at,
                        end,
                        stream: streams,
                        level,
                        crc: s.crc,
                        orig_ptr: s.orig_ptr,
                        eob: s.eob,
                        n_syms,
                        syms_hash,
                    });
                    fallback_syms = s.syms;
                    bit = end;
                    blocks += 1;
                }
                Err((kind, _)) => return Err(blk_err(kind)),
            }
        }
    }

    stats.blocks_verified = used_spec;
    stats.false_positives_discarded = stats.block_candidates.saturating_sub(used_spec);
    stats.reconcile_ns = tr.elapsed().as_nanos() as u64;
    Ok((out, stats))
}

/// S1: Static-stripe parallel speculative scan + exact bit-chain verification.
pub fn parallel_scan_static(
    data: &[u8],
    threads: usize,
    finder: FinderVariant,
) -> Result<(Vec<BlockMeta>, ScanStats), Error> {
    let t = threads.max(1);
    let stripes = build_stripes(data.len(), t);
    let spec_level = initial_stream_level(data);

    let worker_outs: Vec<WorkerScanOut> = if stripes.len() <= 1 {
        let mut acc = WorkerScanOut::default();
        if let Some(&(s, e)) = stripes.first() {
            let mut hits = Vec::new();
            let mut scratch = ScanScratch::default();
            let mut syms = Vec::new();
            run_scan_stripe(
                data,
                s,
                e,
                finder,
                spec_level,
                &mut hits,
                &mut scratch,
                &mut syms,
                &mut acc,
            );
        }
        vec![acc]
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = stripes
                .into_iter()
                .map(|(s, e)| {
                    scope.spawn(move || {
                        let mut acc = WorkerScanOut::default();
                        let mut hits = Vec::new();
                        let mut scratch = ScanScratch::default();
                        let mut syms = Vec::new();
                        run_scan_stripe(
                            data,
                            s,
                            e,
                            finder,
                            spec_level,
                            &mut hits,
                            &mut scratch,
                            &mut syms,
                            &mut acc,
                        );
                        acc
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        })
    };

    let mut all_blocks = Vec::new();
    let mut stats = ScanStats::default();
    for w in worker_outs {
        stats.finder_ns += w.finder_ns;
        stats.spec_scan_ns += w.spec_scan_ns;
        stats.candidates_found += w.candidates_found;
        stats.block_candidates += w.block_candidates;
        all_blocks.extend(w.blocks);
    }
    reconcile_scan(data, all_blocks, stats)
}

/// S2: Dynamic fine-chunk work-stealing parallel speculative scan + exact bit-chain verification.
pub fn parallel_scan_workstealing(
    data: &[u8],
    threads: usize,
    chunk_bytes: usize,
    finder: FinderVariant,
) -> Result<(Vec<BlockMeta>, ScanStats), Error> {
    let t = threads.max(1);
    let stripes = build_chunk_stripes(data.len(), chunk_bytes);
    let spec_level = initial_stream_level(data);
    let next_idx = AtomicUsize::new(0);

    let worker_outs: Vec<WorkerScanOut> = if t == 1 || stripes.len() <= 1 {
        let mut acc = WorkerScanOut::default();
        let mut hits = Vec::new();
        let mut scratch = ScanScratch::default();
        let mut syms = Vec::new();
        for &(s, e) in &stripes {
            run_scan_stripe(
                data,
                s,
                e,
                finder,
                spec_level,
                &mut hits,
                &mut scratch,
                &mut syms,
                &mut acc,
            );
        }
        vec![acc]
    } else {
        let stripes_ref = &stripes;
        let next_ref = &next_idx;
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..t)
                .map(|_| {
                    scope.spawn(move || {
                        let mut acc = WorkerScanOut::default();
                        let mut hits = Vec::new();
                        let mut scratch = ScanScratch::default();
                        let mut syms = Vec::new();
                        loop {
                            let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                            if idx >= stripes_ref.len() {
                                break;
                            }
                            let (s, e) = stripes_ref[idx];
                            run_scan_stripe(
                                data,
                                s,
                                e,
                                finder,
                                spec_level,
                                &mut hits,
                                &mut scratch,
                                &mut syms,
                                &mut acc,
                            );
                        }
                        acc
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        })
    };

    let mut all_blocks = Vec::new();
    let mut stats = ScanStats::default();
    for w in worker_outs {
        stats.finder_ns += w.finder_ns;
        stats.spec_scan_ns += w.spec_scan_ns;
        stats.candidates_found += w.candidates_found;
        stats.block_candidates += w.block_candidates;
        all_blocks.extend(w.blocks);
    }
    reconcile_scan(data, all_blocks, stats)
}

/// D1: Matched single-thread serial scan + `OpenCells` decode control.
pub fn serial_scan_decode_opencells(data: &[u8]) -> Result<(Vec<u8>, DecodeStats), Error> {
    let mut sc = Scanner::new(SliceSource(data));
    let mut syms = Vec::new();
    let mut scratch = Scratch::<OpenCells>::default();
    let kernels = Kernels::detect();
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let mut stats = DecodeStats::default();

    loop {
        let ts = Instant::now();
        let ev = sc.next(syms)?;
        stats.scan.spec_scan_ns += ts.elapsed().as_nanos() as u64;
        match ev {
            Event::Done => break,
            Event::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                let td = Instant::now();
                decode_block(&symbols, kernels, &mut scratch, &mut out).map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(bit),
                })?;
                stats.decode_ns += td.elapsed().as_nanos() as u64;
                stats.scan.blocks_verified += 1;
                syms = symbols.syms;
            }
        }
    }
    stats.decoded_bytes = out.len();
    Ok((out, stats))
}

struct SpecDecodedBlock {
    bit: u64,
    end: u64,
    level: u32,
    crc: u32,
    result: Result<Vec<u8>, ErrorKind>,
}

#[derive(Default)]
struct WorkerDecodeOut {
    blocks: Vec<SpecDecodedBlock>,
    finder_ns: u64,
    spec_scan_ns: u64,
    decode_ns: u64,
    candidates_found: usize,
    block_candidates: usize,
}

#[allow(clippy::too_many_arguments)]
fn run_fused_stripe(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    finder: FinderVariant,
    spec_level: u32,
    kernels: Kernels,
    hits: &mut Vec<MagicHit>,
    scan_scratch: &mut ScanScratch,
    dec_scratch: &mut Scratch<OpenCells>,
    syms: &mut Vec<u16>,
    acc: &mut WorkerDecodeOut,
) {
    hits.clear();
    let tf = Instant::now();
    find_range(finder, data, start_byte, end_byte, hits);
    acc.finder_ns += tf.elapsed().as_nanos() as u64;
    acc.candidates_found += hits.len();

    for hit in hits.iter() {
        if hit.kind != MagicKind::Block {
            continue;
        }
        acc.block_candidates += 1;
        let ts = Instant::now();
        let mut br = Bits::at(data, hit.bit);
        let taken = std::mem::take(syms);
        let item = read_item_with_scratch(&mut br, spec_level, taken, scan_scratch);
        acc.spec_scan_ns += ts.elapsed().as_nanos() as u64;

        match item {
            Ok(Item::Block(s)) => {
                if br.overran() {
                    *syms = s.syms;
                } else {
                    // Decode immediately on the SAME core while `s.syms` is hot in L2!
                    let td = Instant::now();
                    let mut block_out = Vec::with_capacity(s.syms.len().min(s.max_len));
                    let dec_res = decode_block(&s, kernels, dec_scratch, &mut block_out);
                    acc.decode_ns += td.elapsed().as_nanos() as u64;
                    let res = match dec_res {
                        Ok(_) => Ok(block_out),
                        Err(k) => Err(k),
                    };
                    acc.blocks.push(SpecDecodedBlock {
                        bit: hit.bit,
                        end: br.bit_pos(),
                        level: spec_level,
                        crc: s.crc,
                        result: res,
                    });
                    *syms = s.syms;
                }
            }
            Ok(Item::End(_)) => {}
            Err((_, back)) => {
                *syms = back;
            }
        }
    }
}

/// D2: Fused multi-scanner parallel scan+decode challenger (`#![forbid(unsafe_code)]`).
///
/// Each thread dynamically claims compressed byte chunks, finds magic candidates via `finder`,
/// speculatively scans into a private L2-hot `Vec<u16>`, and immediately runs `OpenCells`
/// decode on the same core (zero cross-core `Symbols` transfer), followed by exact bit-chain
/// verification and parallel ordered output assembly.
pub fn parallel_fused_decode(
    data: &[u8],
    threads: usize,
    chunk_bytes: usize,
    finder: FinderVariant,
) -> Result<(Vec<u8>, DecodeStats), Error> {
    let t = threads.max(1);
    let stripes = build_chunk_stripes(data.len(), chunk_bytes);
    let spec_level = initial_stream_level(data);
    let kernels = Kernels::detect();
    let next_idx = AtomicUsize::new(0);

    let worker_outs: Vec<WorkerDecodeOut> = if t == 1 || stripes.len() <= 1 {
        let mut acc = WorkerDecodeOut::default();
        let mut hits = Vec::new();
        let mut scan_scratch = ScanScratch::default();
        let mut dec_scratch = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        for &(s, e) in &stripes {
            run_fused_stripe(
                data,
                s,
                e,
                finder,
                spec_level,
                kernels,
                &mut hits,
                &mut scan_scratch,
                &mut dec_scratch,
                &mut syms,
                &mut acc,
            );
        }
        vec![acc]
    } else {
        let stripes_ref = &stripes;
        let next_ref = &next_idx;
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..t)
                .map(|_| {
                    scope.spawn(move || {
                        let mut acc = WorkerDecodeOut::default();
                        let mut hits = Vec::new();
                        let mut scan_scratch = ScanScratch::default();
                        let mut dec_scratch = Scratch::<OpenCells>::default();
                        let mut syms = Vec::new();
                        loop {
                            let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                            if idx >= stripes_ref.len() {
                                break;
                            }
                            let (s, e) = stripes_ref[idx];
                            run_fused_stripe(
                                data,
                                s,
                                e,
                                finder,
                                spec_level,
                                kernels,
                                &mut hits,
                                &mut scan_scratch,
                                &mut dec_scratch,
                                &mut syms,
                                &mut acc,
                            );
                        }
                        acc
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        })
    };

    let mut stats = DecodeStats::default();
    let mut specs = Vec::new();
    for w in worker_outs {
        stats.scan.finder_ns += w.finder_ns;
        stats.scan.spec_scan_ns += w.spec_scan_ns;
        stats.decode_ns += w.decode_ns;
        stats.scan.candidates_found += w.candidates_found;
        stats.scan.block_candidates += w.block_candidates;
        specs.extend(w.blocks);
    }

    // Exact bit-chain verification.
    let tr = Instant::now();
    specs.sort_unstable_by_key(|b| b.bit);
    let mut ordered: Vec<Vec<u8>> = Vec::with_capacity(specs.len());
    let mut fallback_scan = ScanScratch::default();
    let mut fallback_dec = Scratch::<OpenCells>::default();
    let mut fallback_syms = Vec::new();

    let mut bit: u64 = 0;
    let mut first = true;
    let mut blocks: u64 = 0;
    let mut cursor: usize = 0;
    let mut used_spec = 0usize;
    let mut total_out = 0usize;

    loop {
        let byte_pos = (bit / 8) as usize;
        let hdr_err = |kind| Error {
            kind,
            block: None,
            bit: Some(bit),
        };
        if byte_pos >= data.len() {
            if first {
                return Err(hdr_err(ErrorKind::Empty));
            }
            break;
        }
        let rest = &data[byte_pos..];
        let level = match rest {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => {
                return Err(hdr_err(if first {
                    ErrorKind::NotBz2
                } else {
                    ErrorKind::TrailingData
                }))
            }
        };
        first = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let at = bit;
            let index = blocks;
            let blk_err = |kind| Error {
                kind,
                block: Some(index),
                bit: Some(at),
            };

            while cursor < specs.len() && specs[cursor].bit < at {
                cursor += 1;
            }

            if cursor < specs.len() && specs[cursor].bit == at && specs[cursor].level == level {
                let sp = &mut specs[cursor];
                match std::mem::replace(&mut sp.result, Ok(Vec::new())) {
                    Ok(bytes) => {
                        total_out += bytes.len();
                        ordered.push(bytes);
                        combined = combined.rotate_left(1) ^ sp.crc;
                        bit = sp.end;
                        blocks += 1;
                        used_spec += 1;
                        cursor += 1;
                        continue;
                    }
                    Err(kind) => return Err(blk_err(kind)),
                }
            }

            // Exact serial fallback for END_MAGIC, level change, missed block, or error parity.
            let mut br = Bits::at(data, at);
            let taken = std::mem::take(&mut fallback_syms);
            let item = read_item_with_scratch(&mut br, level, taken, &mut fallback_scan);
            if br.overran() {
                return Err(blk_err(ErrorKind::Truncated));
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::End(stored)) => {
                    if stored != combined {
                        return Err(blk_err(ErrorKind::StreamCrc {
                            stored,
                            computed: combined,
                        }));
                    }
                    bit = end.div_ceil(8) * 8;
                    break;
                }
                Ok(Item::Block(s)) => {
                    stats.scan.chain_fallback_rescans += 1;
                    let mut block_out = Vec::with_capacity(s.syms.len().min(s.max_len));
                    decode_block(&s, kernels, &mut fallback_dec, &mut block_out)
                        .map_err(blk_err)?;
                    total_out += block_out.len();
                    ordered.push(block_out);
                    combined = combined.rotate_left(1) ^ s.crc;
                    fallback_syms = s.syms;
                    bit = end;
                    blocks += 1;
                }
                Err((kind, _)) => return Err(blk_err(kind)),
            }
        }
    }

    stats.scan.blocks_verified = used_spec;
    stats.scan.false_positives_discarded = stats.scan.block_candidates.saturating_sub(used_spec);
    stats.scan.reconcile_ns = tr.elapsed().as_nanos() as u64;

    // Ordered output assembly (parallel memcpy when threads > 1 and total_out >= 1 MiB).
    let ta = Instant::now();
    let mut out = vec![0u8; total_out];
    if t > 1 && ordered.len() > 1 && total_out >= (1 << 20) {
        let mut offsets = Vec::with_capacity(ordered.len());
        let mut pos = 0usize;
        for b in &ordered {
            offsets.push(pos);
            pos += b.len();
        }
        // Partition ordered blocks into `t` contiguous byte ranges so `split_at_mut` is safe.
        let mut ranges: Vec<(usize, usize, usize)> = Vec::with_capacity(t);
        let mut start_blk = 0usize;
        for part in 0..t {
            let target_end = ((part + 1) * ordered.len()) / t;
            if target_end > start_blk {
                let end_byte = if target_end < ordered.len() {
                    offsets[target_end]
                } else {
                    total_out
                };
                let byte_len = end_byte - offsets[start_blk];
                ranges.push((start_blk, target_end, byte_len));
                start_blk = target_end;
            }
        }
        let ordered_ref = &ordered;
        std::thread::scope(|scope| {
            let mut rem = out.as_mut_slice();
            for (b0, b1, byte_len) in ranges {
                let (dst, tail) = rem.split_at_mut(byte_len);
                rem = tail;
                scope.spawn(move || {
                    let mut p = 0usize;
                    for blk in &ordered_ref[b0..b1] {
                        let n = blk.len();
                        dst[p..p + n].copy_from_slice(blk);
                        p += n;
                    }
                });
            }
        });
    } else {
        let mut pos = 0usize;
        for blk in &ordered {
            let n = blk.len();
            out[pos..pos + n].copy_from_slice(blk);
            pos += n;
        }
    }
    stats.assemble_ns = ta.elapsed().as_nanos() as u64;
    stats.decoded_bytes = total_out;
    Ok((out, stats))
}

/// D3 (streaming sink): Bounded-window fused multi-scanner decode (`#![forbid(unsafe_code)]`).
///
/// Processes compressed input in bounded `window_bytes` batches (each split into `chunk_bytes`
/// work-stealing stripes across `threads` threads), recycling per-block buffers across windows
/// and draining verified blocks in exact order to `sink(&[u8])` with zero double-buffering.
pub fn parallel_fused_decode_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    window_bytes: usize,
    chunk_bytes: usize,
    finder: FinderVariant,
    mut sink: F,
) -> Result<DecodeStats, Error> {
    let t = threads.max(1);
    let qmax = max_probe_byte(data.len());
    let win_step = ((window_bytes.max(chunk_bytes).max(4096)) / 4) * 4;
    let chunk_step = ((chunk_bytes.max(4096)) / 4) * 4;
    let spec_level = initial_stream_level(data);
    let kernels = Kernels::detect();

    let mut stats = DecodeStats::default();
    let mut fallback_scan = ScanScratch::default();
    let mut fallback_dec = Scratch::<OpenCells>::default();
    let mut fallback_syms = Vec::new();
    let mut fallback_out = Vec::new();

    // Persistent stream reconciliation state across bounded windows.
    let mut bit: u64 = 0;
    let mut first = true;
    let mut in_stream: Option<(u32, u32)> = None; // Some((level, combined_crc))
    let mut blocks: u64 = 0;

    let mut win_start = 0usize;
    // Always enter at least one iteration so empty/short/malformed inputs are checked identically.
    loop {
        let win_end = if qmax == 0 {
            0
        } else {
            (win_start + win_step).min(qmax)
        };
        let is_last_window = win_end >= qmax;

        // 1. Run parallel speculative find + scan + OpenCells decode over [win_start, win_end).
        let mut specs: Vec<SpecDecodedBlock> = Vec::new();
        if win_start < win_end {
            let mut stripes = Vec::new();
            let mut s = win_start;
            while s < win_end {
                let e = (s + chunk_step).min(win_end);
                stripes.push((s, e));
                s = e;
            }
            let next_idx = AtomicUsize::new(0);
            let worker_outs: Vec<WorkerDecodeOut> = if t == 1 || stripes.len() <= 1 {
                let mut acc = WorkerDecodeOut::default();
                let mut hits = Vec::new();
                let mut scan_scratch = ScanScratch::default();
                let mut dec_scratch = Scratch::<OpenCells>::default();
                let mut syms = Vec::new();
                for &(cs, ce) in &stripes {
                    run_fused_stripe(
                        data,
                        cs,
                        ce,
                        finder,
                        spec_level,
                        kernels,
                        &mut hits,
                        &mut scan_scratch,
                        &mut dec_scratch,
                        &mut syms,
                        &mut acc,
                    );
                }
                vec![acc]
            } else {
                let stripes_ref = &stripes;
                let next_ref = &next_idx;
                std::thread::scope(|scope| {
                    let handles: Vec<_> = (0..t)
                        .map(|_| {
                            scope.spawn(move || {
                                let mut acc = WorkerDecodeOut::default();
                                let mut hits = Vec::new();
                                let mut scan_scratch = ScanScratch::default();
                                let mut dec_scratch = Scratch::<OpenCells>::default();
                                let mut syms = Vec::new();
                                loop {
                                    let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                                    if idx >= stripes_ref.len() {
                                        break;
                                    }
                                    let (cs, ce) = stripes_ref[idx];
                                    run_fused_stripe(
                                        data,
                                        cs,
                                        ce,
                                        finder,
                                        spec_level,
                                        kernels,
                                        &mut hits,
                                        &mut scan_scratch,
                                        &mut dec_scratch,
                                        &mut syms,
                                        &mut acc,
                                    );
                                }
                                acc
                            })
                        })
                        .collect();
                    handles.into_iter().map(|h| h.join().unwrap()).collect()
                })
            };

            for w in worker_outs {
                stats.scan.finder_ns += w.finder_ns;
                stats.scan.spec_scan_ns += w.spec_scan_ns;
                stats.decode_ns += w.decode_ns;
                stats.scan.candidates_found += w.candidates_found;
                stats.scan.block_candidates += w.block_candidates;
                specs.extend(w.blocks);
            }
        }

        // 2. Reconcile exact bit-chain through all items starting before `win_bit_limit`.
        let tr = Instant::now();
        specs.sort_unstable_by_key(|b| b.bit);
        let win_bit_limit = if is_last_window {
            u64::MAX
        } else {
            (win_end as u64) * 8
        };
        let mut cursor = 0usize;

        loop {
            if let Some((level, combined)) = in_stream {
                if bit >= win_bit_limit {
                    break;
                }
                let at = bit;
                let index = blocks;
                let blk_err = |kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(at),
                };

                while cursor < specs.len() && specs[cursor].bit < at {
                    cursor += 1;
                }

                if cursor < specs.len() && specs[cursor].bit == at && specs[cursor].level == level {
                    let sp = &mut specs[cursor];
                    match std::mem::replace(&mut sp.result, Ok(Vec::new())) {
                        Ok(bytes) => {
                            let ta = Instant::now();
                            sink(&bytes);
                            stats.assemble_ns += ta.elapsed().as_nanos() as u64;
                            stats.decoded_bytes += bytes.len();
                            in_stream = Some((level, combined.rotate_left(1) ^ sp.crc));
                            bit = sp.end;
                            blocks += 1;
                            stats.scan.blocks_verified += 1;
                            cursor += 1;
                            continue;
                        }
                        Err(kind) => return Err(blk_err(kind)),
                    }
                }

                // Exact serial fallback for END_MAGIC, level change, missed block, or error parity.
                let mut br = Bits::at(data, at);
                let taken = std::mem::take(&mut fallback_syms);
                let item = read_item_with_scratch(&mut br, level, taken, &mut fallback_scan);
                if br.overran() {
                    return Err(blk_err(ErrorKind::Truncated));
                }
                let end = br.bit_pos();
                match item {
                    Ok(Item::End(stored)) => {
                        if stored != combined {
                            return Err(blk_err(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            }));
                        }
                        bit = end.div_ceil(8) * 8;
                        in_stream = None;
                    }
                    Ok(Item::Block(s)) => {
                        stats.scan.chain_fallback_rescans += 1;
                        fallback_out.clear();
                        decode_block(&s, kernels, &mut fallback_dec, &mut fallback_out)
                            .map_err(blk_err)?;
                        let ta = Instant::now();
                        sink(&fallback_out);
                        stats.assemble_ns += ta.elapsed().as_nanos() as u64;
                        stats.decoded_bytes += fallback_out.len();
                        in_stream = Some((level, combined.rotate_left(1) ^ s.crc));
                        fallback_syms = s.syms;
                        bit = end;
                        blocks += 1;
                    }
                    Err((kind, _)) => return Err(blk_err(kind)),
                }
            } else {
                if bit >= win_bit_limit {
                    break;
                }
                let byte_pos = (bit / 8) as usize;
                let hdr_err = |kind| Error {
                    kind,
                    block: None,
                    bit: Some(bit),
                };
                if byte_pos >= data.len() {
                    if first {
                        return Err(hdr_err(ErrorKind::Empty));
                    }
                    break;
                }
                let rest = &data[byte_pos..];
                let level = match rest {
                    [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
                    _ => {
                        return Err(hdr_err(if first {
                            ErrorKind::NotBz2
                        } else {
                            ErrorKind::TrailingData
                        }))
                    }
                };
                first = false;
                bit += 32;
                in_stream = Some((level, 0));
            }
        }
        stats.scan.reconcile_ns += tr.elapsed().as_nanos() as u64;

        if is_last_window {
            break;
        }
        win_start = win_end;
    }

    stats.scan.false_positives_discarded = stats
        .scan
        .block_candidates
        .saturating_sub(stats.scan.blocks_verified);
    Ok(stats)
}

/// D3 (`Vec<u8>` output): Bounded-window fused multi-scanner decode appending verified windows
/// into a single `Vec::with_capacity` without zero-filling or holding all blocks simultaneously.
pub fn parallel_fused_decode_windowed(
    data: &[u8],
    threads: usize,
    window_bytes: usize,
    chunk_bytes: usize,
    finder: FinderVariant,
) -> Result<(Vec<u8>, DecodeStats), Error> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats =
        parallel_fused_decode_sink(data, threads, window_bytes, chunk_bytes, finder, |blk| {
            out.extend_from_slice(blk)
        })?;
    Ok((out, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn bz2_compress(data: &[u8], level: u32) -> Vec<u8> {
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    fn make_structured(len: usize, seed: u64) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut x = seed;
        let words = [
            b"{\"id\":\"Q" as &[u8],
            b"\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"",
            b"permutation_band_anchor_interval",
            b"\"}},\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\"}}]}}\n",
            b"aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb",
        ];
        while out.len() < len {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let w = words[(x as usize) % words.len()];
            out.extend_from_slice(w);
            let num = (x % 99991).to_string();
            out.extend_from_slice(num.as_bytes());
        }
        out.truncate(len);
        out
    }

    fn assert_full_parity(bz: &[u8], label: &str) {
        let ref_scan = serial_scan(bz);
        let ref_dec = mibz2::decode_parallel(bz, 2);

        for &v in &FinderVariant::ALL[1..] {
            for threads in [1usize, 2, 4] {
                let got_static = parallel_scan_static(bz, threads, v);
                match (&ref_scan, &got_static) {
                    (Ok((rm, _)), Ok((gm, _))) => {
                        assert_eq!(gm, rm, "{label}: static S={threads} {} mismatch", v.name())
                    }
                    (Err(re), Err(ge)) => {
                        assert_eq!(
                            ge,
                            re,
                            "{label}: static S={threads} {} error mismatch",
                            v.name()
                        )
                    }
                    (r, g) => panic!(
                        "{label}: static S={threads} {} ok/err mismatch: ref={r:?} got={g:?}",
                        v.name()
                    ),
                }

                let got_ws = parallel_scan_workstealing(bz, threads, 4096, v);
                match (&ref_scan, &got_ws) {
                    (Ok((rm, _)), Ok((gm, _))) => {
                        assert_eq!(gm, rm, "{label}: ws S={threads} {} mismatch", v.name())
                    }
                    (Err(re), Err(ge)) => {
                        assert_eq!(
                            ge,
                            re,
                            "{label}: ws S={threads} {} error mismatch",
                            v.name()
                        )
                    }
                    (r, g) => panic!(
                        "{label}: ws S={threads} {} ok/err mismatch: ref={r:?} got={g:?}",
                        v.name()
                    ),
                }

                let got_dec = parallel_fused_decode(bz, threads, 4096, v);
                match (&ref_dec, &got_dec) {
                    (Ok(ro), Ok((go, _))) => {
                        assert_eq!(
                            go,
                            ro,
                            "{label}: fused D2 T={threads} {} bytes mismatch",
                            v.name()
                        )
                    }
                    (Err(re), Err(ge)) => {
                        assert_eq!(
                            ge.kind,
                            re.kind,
                            "{label}: fused D2 T={threads} {} err kind mismatch",
                            v.name()
                        );
                        assert_eq!(
                            ge.block,
                            re.block,
                            "{label}: fused D2 T={threads} {} err block mismatch",
                            v.name()
                        );
                        assert_eq!(
                            ge.bit,
                            re.bit,
                            "{label}: fused D2 T={threads} {} err bit mismatch",
                            v.name()
                        );
                    }
                    (r, g) => panic!(
                        "{label}: fused D2 T={threads} {} ok/err mismatch: ref={r:?} got={g:?}",
                        v.name()
                    ),
                }

                let got_win = parallel_fused_decode_windowed(bz, threads, 8192, 4096, v);
                match (&ref_dec, &got_win) {
                    (Ok(ro), Ok((go, _))) => {
                        assert_eq!(
                            go,
                            ro,
                            "{label}: windowed D3 T={threads} {} bytes mismatch",
                            v.name()
                        )
                    }
                    (Err(re), Err(ge)) => {
                        assert_eq!(
                            ge.kind,
                            re.kind,
                            "{label}: windowed D3 T={threads} {} err kind mismatch",
                            v.name()
                        );
                        assert_eq!(
                            ge.block,
                            re.block,
                            "{label}: windowed D3 T={threads} {} err block mismatch",
                            v.name()
                        );
                        assert_eq!(
                            ge.bit,
                            re.bit,
                            "{label}: windowed D3 T={threads} {} err bit mismatch",
                            v.name()
                        );
                    }
                    (r, g) => panic!(
                        "{label}: windowed D3 T={threads} {} ok/err mismatch: ref={r:?} got={g:?}",
                        v.name()
                    ),
                }
            }
        }
    }

    #[test]
    fn levels_1_through_9_and_mixed_multistream_exact() {
        let payload = make_structured(350_000, 0x1234_5678_9abc_def0);
        for level in 1..=9 {
            let bz = bz2_compress(&payload, level);
            assert_full_parity(&bz, &format!("single-L{level}"));
            let (_, stats) =
                parallel_scan_workstealing(&bz, 2, 4096, FinderVariant::Stride4U64).unwrap();
            assert_eq!(
                stats.chain_fallback_rescans, 0,
                "L{level} had fallback rescan"
            );
        }

        // Mixed-level concatenated multi-stream (L1 + empty L5 + L9 + L3).
        let mut multi = Vec::new();
        multi.extend_from_slice(&bz2_compress(&payload[..140_000], 1));
        multi.extend_from_slice(&bz2_compress(&[], 5));
        multi.extend_from_slice(&bz2_compress(&payload, 9));
        multi.extend_from_slice(&bz2_compress(&payload[..220_000], 3));
        assert_full_parity(&multi, "mixed-multistream-with-empty");
    }

    #[test]
    fn seam_straddling_magics_every_cut_exact() {
        let payload = make_structured(280_000, 0xfeed_face_cafe_babe);
        let bz = bz2_compress(&payload, 1); // 3 blocks (~100 KB each)
        let (ref_meta, _) = serial_scan(&bz).unwrap();
        assert!(ref_meta.len() >= 3);
        let second_block_byte = (ref_meta[1].bit / 8) as usize;
        // Force a chunk cut right across every 4-byte aligned position around the 2nd block magic.
        for delta in [0usize, 4, 8, 12] {
            let chunk = second_block_byte.saturating_sub(delta).max(4096);
            let (got, stats) =
                parallel_scan_workstealing(&bz, 2, chunk, FinderVariant::Stride4U64).unwrap();
            assert_eq!(got, ref_meta, "seam mismatch at chunk={chunk}");
            assert_eq!(stats.chain_fallback_rescans, 0);
        }
    }

    #[test]
    fn adversarial_injected_false_positive_magics_inside_payload() {
        // Construct a payload containing raw and bit-shifted BLOCK_MAGIC and END_MAGIC patterns
        // PLUS a nested valid .bz2 stream inside an incompressible/stored-like region.
        let mut raw = Vec::new();
        let inner_bz = bz2_compress(b"nested valid bzip2 stream inside payload!", 1);
        for shift in 0..8u32 {
            let bm = (mibz2::block::BLOCK_MAGIC << (16 - shift)).to_be_bytes();
            let em = (mibz2::block::END_MAGIC << (16 - shift)).to_be_bytes();
            raw.extend_from_slice(&bm);
            raw.extend_from_slice(&em);
            raw.extend_from_slice(&inner_bz);
        }
        // Repeat with pseudo-random bytes so blocks stay nontrivial.
        let mut x = 0xdead_beef_1234_5678u64;
        for _ in 0..50_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            raw.push(x as u8);
        }
        let bz = bz2_compress(&raw, 1);
        assert_full_parity(&bz, "adversarial-fp-magic");

        // Also test a crafted bitstream where a genuine valid 48-bit BLOCK_MAGIC + valid nested block
        // is embedded in a fake trailing-like context or corrupt/extra bytes after stream end.
        let mut with_trailing_magic = bz.clone();
        with_trailing_magic.extend_from_slice(&mibz2::block::BLOCK_MAGIC.to_be_bytes()[2..]);
        assert_full_parity(&with_trailing_magic, "trailing-block-magic");
    }

    #[test]
    fn malformed_truncated_corrupt_error_parity() {
        let payload = make_structured(120_000, 0x0123_4567_89ab_cdef);
        let bz = bz2_compress(&payload, 1);

        assert_full_parity(&[], "empty");
        assert_full_parity(b"BZh", "short-header");
        assert_full_parity(b"BZh0", "bad-level-0");
        assert_full_parity(b"NOTBZ2DATA", "not-bz2");

        // Truncated at various offsets (inside header, inside block 1, inside block 2, before CRC).
        for frac in [
            5usize,
            15,
            bz.len() / 3,
            bz.len() / 2,
            bz.len() - 6,
            bz.len() - 1,
        ] {
            assert_full_parity(&bz[..frac], &format!("truncated-{frac}"));
        }

        // Bit-flipped block CRC, bit-flipped stream CRC, bit-flipped Huffman body.
        for &pos in &[12usize, 25, bz.len() / 2, bz.len() - 2] {
            let mut bad = bz.clone();
            bad[pos] ^= 0x55;
            assert_full_parity(&bad, &format!("corrupt-byte-{pos}"));
        }

        // Trailing garbage after valid stream.
        let mut trail = bz.clone();
        trail.extend_from_slice(b"junk");
        assert_full_parity(&trail, "trailing-junk");
    }

    #[test]
    fn adversarial_synthetic_false_positive_in_spec_table() {
        let payload = make_structured(250_000, 0xaaaa_bbbb_cccc_dddd);
        let bz = bz2_compress(&payload, 1); // >= 2 blocks
        let (ref_meta, _) = serial_scan(&bz).unwrap();
        assert!(ref_meta.len() >= 2);

        // Start from real speculative metas and inject two bogus false-positive entries
        // strictly inside blocks 0 and 1.
        let mut specs: Vec<SpecBlockMeta> = ref_meta
            .iter()
            .map(|m| SpecBlockMeta {
                bit: m.bit,
                end: m.end,
                level: m.level,
                crc: m.crc,
                orig_ptr: m.orig_ptr,
                eob: m.eob,
                n_syms: m.n_syms,
                syms_hash: m.syms_hash,
            })
            .collect();
        specs.push(SpecBlockMeta {
            bit: ref_meta[0].bit + 17,
            end: ref_meta[0].bit + 500,
            level: ref_meta[0].level,
            crc: 0xDEAD_BEEF,
            orig_ptr: 0,
            eob: 3,
            n_syms: 99,
            syms_hash: 0x1234,
        });
        specs.push(SpecBlockMeta {
            bit: ref_meta[1].bit + 48,
            end: ref_meta[1].bit + 900,
            level: ref_meta[1].level,
            crc: 0xCAFE_BABE,
            orig_ptr: 0,
            eob: 3,
            n_syms: 77,
            syms_hash: 0x5678,
        });
        let init = ScanStats {
            block_candidates: specs.len(),
            ..Default::default()
        };
        let (got, stats) = reconcile_scan(&bz, specs, init).unwrap();
        assert_eq!(got, ref_meta);
        assert_eq!(stats.false_positives_discarded, 2);
        assert_eq!(stats.chain_fallback_rescans, 0);
    }

    /// Craft a 100% valid bzip2 stream whose compressed Huffman bitstream literally contains
    /// the exact 48-bit `BLOCK_MAGIC` and `END_MAGIC` patterns inside the block payload.
    #[test]
    fn adversarial_literal_magic_bits_inside_compressed_bitstream() {
        struct BitWriter {
            buf: Vec<u8>,
            cur: u8,
            nbits: u8,
        }
        impl BitWriter {
            fn new() -> Self {
                Self {
                    buf: Vec::new(),
                    cur: 0,
                    nbits: 0,
                }
            }
            fn put(&mut self, val: u64, n: u32) {
                for i in (0..n).rev() {
                    let b = ((val >> i) & 1) as u8;
                    self.cur = (self.cur << 1) | b;
                    self.nbits += 1;
                    if self.nbits == 8 {
                        self.buf.push(self.cur);
                        self.cur = 0;
                        self.nbits = 0;
                    }
                }
            }
            fn flush_zero(&mut self) {
                if self.nbits > 0 {
                    self.buf.push(self.cur << (8 - self.nbits));
                    self.cur = 0;
                    self.nbits = 0;
                }
            }
        }

        // 1-symbol in-use alphabet: byte 'A' (0x41).
        // alpha = 1 + 2 = 3 symbols: 0 = RUNA, 1 = RUNB, 2 = EOB.
        // Code lengths: len(0)=1 -> code '0', len(1)=2 -> code '10', len(2)=2 -> code '11'.
        // Wait: with 2 symbols in use ('A','B'), alpha=4:
        // len(0)=1 ('0'), len(1)=2 ('10'), len(2)=3 ('110'), len(3)=3 ('111') cannot emit "111"
        // without EOB. Instead use 3 symbols in use ('A','B','C'), alpha=5:
        // len(0)=2 ('00'), len(1)=2 ('01'), len(2)=2 ('10'), len(3)=3 ('110'), len(4=EOB)=3 ('111').
        // Even simpler: 4 symbols in use ('A','B','C','D'), alpha=6, wait:
        // With 2 groups, Group 0 has len(0)=1 ('0'), len(1)=2 ('10') ... no, we want arbitrary bit
        // strings containing runs of 1s! Use 4 symbols in use -> alpha = 6:
        // Canonical codes for lengths [2, 2, 2, 3, 3, 4?] -> better: lengths [2,2,3,3,3,3]?
        // Sum 2^-l = 1/4+1/4+1/8+1/8+1/8+1/8 = 1!
        // Canonical codes:
        //   sym 0 (RUNA): len 2 -> 00
        //   sym 1 (RUNB): len 2 -> 01
        //   sym 2 (mtf1): len 3 -> 100
        //   sym 3 (mtf2): len 3 -> 101
        //   sym 4 (mtf3): len 3 -> 110
        //   sym 5 (EOB):  len 3 -> 111
        // Wait: BLOCK_MAGIC = 0x3141_5926_5359 in binary:
        // 0011 0001 0100 0001 0101 1001 0010 0110 0101 0011 0101 1001
        // Notice: max consecutive 1s is ONLY TWO ('11')!
        // With alpha = 5 (3 bytes in use: A, B, C; EOB = sym 4):
        // lengths [2, 2, 2, 3, 3]: 1/4+1/4+1/4+1/8+1/8 = 1!
        //   sym 0 (RUNA): 00
        //   sym 1 (RUNB): 01
        //   sym 2 (mtf1): 10
        //   sym 3 (mtf2): 110
        //   sym 4 (EOB):  111
        // Any bitstring with no "111" is uniquely parsable into {00, 01, 10, 110}!!
        // Check BLOCK_MAGIC = 00110001_01000001_01011001_00100110_01010011_01011001:
        // Zero occurrences of "111"! And END_MAGIC = 0x1772_4538_5090 = 0001_0111_0111... has "111",
        // so we can parse BLOCK_MAGIC directly into {00, 01, 10, 110} (followed by a single 0 if needed)!
        let target_bits: Vec<u8> = (0..48)
            .rev()
            .map(|i| ((mibz2::block::BLOCK_MAGIC >> i) & 1) as u8)
            .collect();
        // Parse `target_bits` (plus a trailing 0 guard bit) greedily into {00, 01, 10, 110}.
        let mut padded = target_bits.clone();
        padded.push(0);
        padded.push(0);
        let mut syms: Vec<(u64, u32)> = Vec::new();
        let mut i = 0;
        while i < 48 {
            if padded[i] == 0 && padded[i + 1] == 0 {
                syms.push((0b00, 2));
                i += 2;
            } else if padded[i] == 0 && padded[i + 1] == 1 {
                syms.push((0b01, 2));
                i += 2;
            } else if padded[i] == 1 && padded[i + 1] == 0 {
                syms.push((0b10, 2));
                i += 2;
            } else {
                assert_eq!((padded[i], padded[i + 1], padded[i + 2]), (1, 1, 0));
                syms.push((0b110, 3));
                i += 3;
            }
        }
        // Emit a literal symbol (mtf1 = 10) after BLOCK_MAGIC so the block cannot end in a bare
        // run or empty state, then EOB = 111.
        syms.push((0b10, 2));
        syms.push((0b111, 3));

        // Build stream twice: first with placeholder CRC=0 to compute the exact decoded CRC,
        // then with the real block CRC and stream CRC so `mibz2::decode_parallel` accepts it!
        let build_stream = |blk_crc: u32| -> Vec<u8> {
            let mut w = BitWriter::new();
            w.put(u64::from_be_bytes([0, 0, 0, 0, b'B', b'Z', b'h', b'1']), 32);
            w.put(mibz2::block::BLOCK_MAGIC, 48);
            w.put(blk_crc as u64, 32);
            w.put(0, 1); // not randomised
            w.put(0, 24); // orig_ptr = 0
                          // in_use16: group 4 (bytes 64..80) -> bit 4 from MSB = 0x0800
            w.put(0x0800, 16);
            // bytes 65 ('A'), 66 ('B'), 67 ('C') -> bits 1, 2, 3 from MSB = 0x7000
            w.put(0x7000, 16);
            // n_groups = 2 (minimum legal)
            w.put(2, 3);
            // n_sel = 1 (up to 50 symbols; we have <= 26)
            w.put(1, 15);
            // selector 0 = MTF 0 -> unary '0'
            w.put(0, 1);
            // Group 0 and Group 1 code lengths: [2, 2, 2, 3, 3]
            for _ in 0..2 {
                w.put(2, 5); // start len = 2
                w.put(0, 1); // sym 0: 2 (done)
                w.put(0, 1); // sym 1: 2 (done)
                w.put(0, 1); // sym 2: 2 (done)
                w.put(1, 1); // sym 3: change
                w.put(0, 1); // +1 -> 3
                w.put(0, 1); // sym 3: done
                w.put(0, 1); // sym 4: 3 (done)
            }
            for &(code, len) in &syms {
                w.put(code, len);
            }
            w.put(mibz2::block::END_MAGIC, 48);
            w.put(blk_crc as u64, 32); // 1 block -> combined CRC == blk_crc
            w.flush_zero();
            w.buf
        };

        let probe_stream = build_stream(0);
        let real_crc = match mibz2::decode(&probe_stream) {
            Err(Error {
                kind: ErrorKind::BlockCrc { computed, .. },
                ..
            }) => computed,
            other => panic!("expected BlockCrc to extract exact CRC, got {other:?}"),
        };
        let valid_stream = build_stream(real_crc);

        // Verify the finder ACTUALLY discovers >= 2 BLOCK_MAGIC hits (1 real + 1 false positive inside payload)!
        let hits = crate::finder::find_all(FinderVariant::Stride4U64, &valid_stream);
        let blk_hits = hits.iter().filter(|h| h.kind == MagicKind::Block).count();
        assert!(
            blk_hits >= 2,
            "expected >= 2 BLOCK_MAGIC hits (real + payload FP), got {blk_hits}: {hits:?}"
        );

        // Verify exact scan and fused decode parity, and that the false positive was cleanly discarded!
        assert_full_parity(&valid_stream, "literal-compressed-payload-BLOCK_MAGIC");
        let (meta, stats) =
            parallel_scan_workstealing(&valid_stream, 2, 4096, FinderVariant::Stride4U64).unwrap();
        assert_eq!(meta.len(), 1);
        assert!(
            stats.false_positives_discarded >= 1,
            "expected >= 1 false positive discarded, got {:?}",
            stats
        );
        assert_eq!(stats.chain_fallback_rescans, 0);
    }
}
