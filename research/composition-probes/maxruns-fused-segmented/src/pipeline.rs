//! Paid end-to-end decoders composing `V4L2Scratch` (64 KiB L2-tiled zero-`Vec<u16>`,
//! zero-`CAP=127` `Huffman -> AVX2 MTF -> MaxRuns/Column`) with:
//! - `E1_l2_u32`: `fill_from_maxruns_u32_avx2` + 32-lane flat-arena `SegArena` (`u32`)
//! - `E2_l2_u24`: `build_u24_coloc_maxruns_hyb` / `build_u24_coloc_col` + single-base co-located
//!   zero-spill 32-lane flat-arena `SegArena` (`u24`, `-22.6%` LF footprint)
//! - `E0_bailout_2316`: `#2316`-style `V2MaximalSink -> expand_maxruns_to_ll -> scalar build_lf ->
//!   Segmented` control reproducing `#2316`'s `+16..+21%` `text` bailout obstruction
//! - `E3_par2_u32` / `E3_par2_u24`: `t`-thread parallel 48-bit magic-indexed block discovery +
//!   dynamic `AtomicUsize` work stealing with exact bit-end chain & multistream verification.

use crate::coloc_u24::{
    build_u24_coloc_col, build_u24_coloc_maxruns, walk_u24_coloc_flat, ColocU24Layout,
};
use crate::maxruns_u32::{build_u32_col, fill_from_maxruns_u32, walk_u32_flat};
use crate::seg_arena::SegArena;
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch, Reg};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use fused_scan_mtf::l2_fused::{read_item_v4_l2_with_scan, V4L2Scratch};
use fused_scan_mtf::magic::{find_magics, find_magics_scalar, MagicHit, MagicKind};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// `E1_l2_u32`: `V4L2Scratch` -> AVX2 `MaxRuns` `u32` fill -> 32-lane flat-arena walk.
    L2U32,
    /// `E2_l2_u24`: `V4L2Scratch` -> hybrid `MaxRuns`/`Column` co-located `u24` -> 32-lane walk.
    L2U24,
    /// `E0_bailout_2316`: `#2316`-style `V2MaximalSink -> expand_maxruns_to_ll -> Segmented`.
    Bailout2316,
}

pub struct WorkerState {
    pub scan: FusedScanScratch,
    pub l2: V4L2Scratch,
    pub v2: V2MaximalSink,
    pub tt_u32: Vec<u32>,
    pub buf_u24: Vec<u8>,
    pub arena: SegArena,
    pub seg_ctrl: Segmented,
    pub rle_buf: Vec<u8>,
    pub ll_expand: Vec<u8>,
}

impl Default for WorkerState {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            l2: V4L2Scratch::new(RouteMode::Adaptive, true),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            tt_u32: Vec::new(),
            buf_u24: Vec::new(),
            arena: SegArena::default(),
            seg_ctrl: Segmented::default(),
            rle_buf: Vec::new(),
            ll_expand: Vec::new(),
        }
    }
}

impl WorkerState {
    /// Peak BWT table + walk scratch bytes currently held.
    pub fn lf_table_bytes(&self, backend: Backend) -> usize {
        match backend {
            Backend::L2U32 => self.tt_u32.capacity() * 4,
            Backend::L2U24 => self.buf_u24.capacity(),
            Backend::Bailout2316 => self.ll_expand.capacity(),
        }
    }
}

fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    if byte_pos + 4 > data.len() {
        return Err(if byte_pos == 0 {
            ErrorKind::NotBz2
        } else {
            ErrorKind::Truncated
        });
    }
    if &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(ErrorKind::NotBz2);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(ErrorKind::NotBz2);
    }
    Ok((b - b'0') as u32)
}

#[inline]
fn expand_maxruns_to_ll(maxruns: &[u32], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    ll.reserve(n);
    for &rec in maxruns {
        let c = (rec >> 24) as u8;
        let len = (rec & 0x00ff_ffff) as usize;
        ll.resize(ll.len() + len, c);
    }
}

/// Decode one block at `(start_bit, level)` into `out_block`, verifying block CRC32.
fn decode_one_block_into(
    data: &[u8],
    start_bit: u64,
    level: u32,
    backend: Backend,
    ws: &mut WorkerState,
    kernels: Kernels,
    out_block: &mut Vec<u8>,
) -> Result<(u64, u32), ErrorKind> {
    match backend {
        Backend::L2U32 | Backend::L2U24 => {
            let meta = match read_item_v4_l2_with_scan(
                data,
                start_bit,
                level,
                &mut ws.scan,
                &mut ws.l2,
            )? {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let n = ws.l2.total_rows;
            if n == 0 {
                let actual_crc = crc::crc32(&[], kernels);
                if actual_crc != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual_crc,
                    });
                }
                return Ok((meta.end_bit, meta.crc));
            }
            if meta.orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            match backend {
                Backend::L2U32 => {
                    if ws.l2.route == BlockRoute::Column {
                        build_u32_col(&ws.l2.ll, &ws.l2.counts, &mut ws.tt_u32);
                    } else {
                        fill_from_maxruns_u32(
                            &ws.l2.maximal,
                            &ws.l2.counts,
                            n,
                            false,
                            &mut ws.tt_u32,
                        );
                    }
                    walk_u32_flat(
                        &mut ws.tt_u32,
                        n,
                        meta.orig_ptr,
                        &mut ws.arena,
                        &mut ws.rle_buf,
                    );
                }
                Backend::L2U24 => {
                    let layout: ColocU24Layout = if ws.l2.route == BlockRoute::Column {
                        build_u24_coloc_col(&ws.l2.ll, &ws.l2.counts, &mut ws.buf_u24)
                    } else {
                        build_u24_coloc_maxruns(
                            &ws.l2.maximal,
                            &ws.l2.counts,
                            false,
                            &mut ws.buf_u24,
                        )
                    };
                    walk_u24_coloc_flat::<8>(
                        &mut ws.buf_u24,
                        n,
                        meta.orig_ptr,
                        &ws.l2.counts,
                        &layout,
                        &mut ws.arena,
                        &mut ws.rle_buf,
                    );
                }
                Backend::Bailout2316 => unreachable!(),
            }
            let prev_len = out_block.len();
            rle::unrle(&ws.rle_buf, out_block, kernels)?;
            let actual_crc = crc::crc32(&out_block[prev_len..], kernels);
            if actual_crc != meta.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta.crc,
                    computed: actual_crc,
                });
            }
            Ok((meta.end_bit, meta.crc))
        }
        Backend::Bailout2316 => {
            let meta = match read_item_fused(data, start_bit, level, &mut ws.scan, &mut ws.v2)? {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let n = ws.v2.total_rows;
            if n == 0 {
                let actual_crc = crc::crc32(&[], kernels);
                if actual_crc != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual_crc,
                    });
                }
                return Ok((meta.end_bit, meta.crc));
            }
            if meta.orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if ws.v2.route == BlockRoute::Column {
                if ws
                    .seg_ctrl
                    .invert_in_place(&mut ws.v2.ll, &ws.v2.counts, meta.orig_ptr)
                {
                    let prev_len = out_block.len();
                    rle::unrle(&ws.v2.ll, out_block, kernels)?;
                    let actual_crc = crc::crc32(&out_block[prev_len..], kernels);
                    if actual_crc != meta.crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: meta.crc,
                            computed: actual_crc,
                        });
                    }
                    return Ok((meta.end_bit, meta.crc));
                }
                ws.rle_buf.clear();
                ws.seg_ctrl
                    .invert(&ws.v2.ll, &ws.v2.counts, meta.orig_ptr, &mut ws.rle_buf);
            } else {
                // Reproduces #2316's text bailout path: expand maximal runs back to ll -> Segmented.
                expand_maxruns_to_ll(&ws.v2.maximal, n, &mut ws.ll_expand);
                if ws
                    .seg_ctrl
                    .invert_in_place(&mut ws.ll_expand, &ws.v2.counts, meta.orig_ptr)
                {
                    let prev_len = out_block.len();
                    rle::unrle(&ws.ll_expand, out_block, kernels)?;
                    let actual_crc = crc::crc32(&out_block[prev_len..], kernels);
                    if actual_crc != meta.crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: meta.crc,
                            computed: actual_crc,
                        });
                    }
                    return Ok((meta.end_bit, meta.crc));
                }
                ws.rle_buf.clear();
                ws.seg_ctrl
                    .invert(&ws.ll_expand, &ws.v2.counts, meta.orig_ptr, &mut ws.rle_buf);
            }
            let prev_len = out_block.len();
            rle::unrle(&ws.rle_buf, out_block, kernels)?;
            let actual_crc = crc::crc32(&out_block[prev_len..], kernels);
            if actual_crc != meta.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta.crc,
                    computed: actual_crc,
                });
            }
            Ok((meta.end_bit, meta.crc))
        }
    }
}

/// Single-thread paid end-to-end decoder supporting concatenated multistreams and exact `ErrorKind`
/// parity against `mibz2::decode`.
pub fn decode_1t(
    data: &[u8],
    backend: Backend,
    ws: &mut WorkerState,
) -> Result<Vec<u8>, ErrorKind> {
    let kernels = Kernels::detect();
    let mut out = Vec::new();
    let mut byte_pos = 0usize;
    let total_bits = (data.len() as u64) * 8;

    loop {
        let level = parse_stream_header(data, byte_pos)?;
        let mut bit = (byte_pos as u64 + 4) * 8;
        let mut combined_crc = 0u32;

        loop {
            if bit + 48 > total_bits {
                return Err(ErrorKind::Truncated);
            }
            let mut r = Reg::at(data, bit);
            let hi = r.bits(data, 24) as u64;
            let lo = r.bits(data, 24) as u64;
            let magic = (hi << 24) | lo;
            if magic == mibz2::block::BLOCK_MAGIC {
                let (end_bit, bcrc) =
                    decode_one_block_into(data, bit, level, backend, ws, kernels, &mut out)?;
                combined_crc = combined_crc.rotate_left(1) ^ bcrc;
                bit = end_bit;
            } else if magic == mibz2::block::END_MAGIC {
                if bit + 48 + 32 > total_bits {
                    return Err(ErrorKind::Truncated);
                }
                let stored = r.bits(data, 32);
                if stored != combined_crc {
                    return Err(ErrorKind::StreamCrc {
                        stored,
                        computed: combined_crc,
                    });
                }
                bit += 48 + 32;
                let next_byte = bit.div_ceil(8) as usize;
                byte_pos = next_byte;
                break;
            } else {
                return Err(ErrorKind::BadBlockMagic);
            }
        }

        if byte_pos >= data.len() {
            return Ok(out);
        }
        // Check for concatenated stream vs trailing garbage (matching libbzip2 / mibz2::decode).
        if byte_pos + 4 > data.len()
            || &data[byte_pos..byte_pos + 3] != b"BZh"
            || !(b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            return Err(ErrorKind::TrailingData);
        }
    }
}

fn assign_candidate_levels(data: &[u8], hits: &[MagicHit]) -> Result<Vec<(u64, u32)>, ErrorKind> {
    let level0 = parse_stream_header(data, 0)?;
    let mut stream_starts: Vec<(u64, u32)> = vec![(0, level0)];
    for h in hits {
        if h.kind == MagicKind::End {
            let after_crc_bit = h.bit + 48 + 32;
            let next_byte = after_crc_bit.div_ceil(8) as usize;
            if next_byte + 4 <= data.len()
                && &data[next_byte..next_byte + 3] == b"BZh"
                && (b'1'..=b'9').contains(&data[next_byte + 3])
            {
                let lvl = (data[next_byte + 3] - b'0') as u32;
                stream_starts.push(((next_byte as u64) * 8, lvl));
            }
        }
    }
    stream_starts.sort_unstable_by_key(|&(b, _)| b);
    stream_starts.dedup_by_key(|&mut (b, _)| b);

    let mut block_jobs = Vec::new();
    let mut si = 0usize;
    for h in hits {
        if h.kind != MagicKind::Block || h.bit < 32 {
            continue;
        }
        while si + 1 < stream_starts.len() && stream_starts[si + 1].0 + 32 <= h.bit {
            si += 1;
        }
        block_jobs.push((h.bit, stream_starts[si].1));
    }
    Ok(block_jobs)
}

/// Multi-thread paid end-to-end parallel magic-indexed decoder (`E3_par2_u32`, `E3_par2_u24`) with
/// dynamic 1-block `AtomicUsize` work stealing and exact bit-end chain verification.
pub fn decode_parallel_magic(
    data: &[u8],
    threads: usize,
    backend: Backend,
    use_scalar_finder: bool,
) -> Result<Vec<u8>, ErrorKind> {
    let threads = threads.max(1);
    if threads == 1 {
        let mut ws = WorkerState::default();
        return decode_1t(data, backend, &mut ws);
    }
    let hits = if use_scalar_finder {
        find_magics_scalar(data)
    } else {
        find_magics(data)
    };
    let jobs = assign_candidate_levels(data, &hits)?;
    if jobs.is_empty() {
        let mut ws = WorkerState::default();
        return decode_1t(data, backend, &mut ws);
    }

    let kernels = Kernels::detect();
    let next_idx = AtomicUsize::new(0);
    let n_jobs = jobs.len();
    let n_workers = threads.min(n_jobs);

    type BlockResult = Result<(u64, u32, Vec<u8>), ErrorKind>;
    // Each worker dynamically steals 1 block at a time and keeps its own decoded results.
    let worker_results: Vec<Vec<(u64, BlockResult)>> = std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(n_workers);
        for _ in 0..n_workers {
            let jobs_ref = &jobs;
            let next_ref = &next_idx;
            handles.push(s.spawn(move || {
                let mut ws = WorkerState::default();
                let mut local = Vec::new();
                loop {
                    let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= n_jobs {
                        break;
                    }
                    let (start_bit, level) = jobs_ref[idx];
                    let mut blk = Vec::new();
                    let res = decode_one_block_into(
                        data, start_bit, level, backend, &mut ws, kernels, &mut blk,
                    )
                    .map(|(end_bit, crc)| (end_bit, crc, blk));
                    local.push((start_bit, res));
                }
                local
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut map: HashMap<u64, BlockResult> = HashMap::with_capacity(n_jobs);
    for bucket in worker_results {
        for (start_bit, res) in bucket {
            map.insert(start_bit, res);
        }
    }

    // Walk exact bit-end chain from bit 32 across all concatenated streams.
    let total_bits = (data.len() as u64) * 8;
    let mut byte_pos = 0usize;
    let mut out = Vec::new();
    let mut fallback_ws: Option<WorkerState> = None;

    loop {
        let level = parse_stream_header(data, byte_pos)?;
        let mut bit = (byte_pos as u64 + 4) * 8;
        let mut combined_crc = 0u32;

        loop {
            if bit + 48 > total_bits {
                return Err(ErrorKind::Truncated);
            }
            let mut r = Reg::at(data, bit);
            let hi = r.bits(data, 24) as u64;
            let lo = r.bits(data, 24) as u64;
            let magic = (hi << 24) | lo;
            if magic == mibz2::block::BLOCK_MAGIC {
                let (end_bit, bcrc, blk) = match map.remove(&bit) {
                    Some(Ok(v)) => v,
                    Some(Err(e)) => return Err(e),
                    None => {
                        let ws = fallback_ws.get_or_insert_with(WorkerState::default);
                        let mut b = Vec::new();
                        let (eb, c) =
                            decode_one_block_into(data, bit, level, backend, ws, kernels, &mut b)?;
                        (eb, c, b)
                    }
                };
                out.extend_from_slice(&blk);
                combined_crc = combined_crc.rotate_left(1) ^ bcrc;
                bit = end_bit;
            } else if magic == mibz2::block::END_MAGIC {
                if bit + 48 + 32 > total_bits {
                    return Err(ErrorKind::Truncated);
                }
                let stored = r.bits(data, 32);
                if stored != combined_crc {
                    return Err(ErrorKind::StreamCrc {
                        stored,
                        computed: combined_crc,
                    });
                }
                bit += 48 + 32;
                byte_pos = bit.div_ceil(8) as usize;
                break;
            } else {
                return Err(ErrorKind::BadBlockMagic);
            }
        }

        if byte_pos >= data.len() {
            return Ok(out);
        }
        if byte_pos + 4 > data.len()
            || &data[byte_pos..byte_pos + 3] != b"BZh"
            || !(b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            return Err(ErrorKind::TrailingData);
        }
    }
}
