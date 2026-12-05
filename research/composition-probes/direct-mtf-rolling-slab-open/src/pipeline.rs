#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines combining:
//! - `BlockEngine::FusedStream(cfg)`: either `StreamOpenSink` (`V2MaximalSink -> Slot4`,
//!   when `!cfg.direct_mtf`) or `DirectOpenSink` (`Direct AVX2-MTF -> Slot4` + `ColumnDirect`
//!   zero-replay `text` bailout, when `cfg.direct_mtf`), paired with `OverlaidAos6` and either
//!   `CO-L1RC` (`S=16`), `ZCP-CO` (`S=32/64`), or `ZCP-CFRD` (`S=32/64` rolling drain).
//! - `decode_parallel_sink` (upfront `SafeF4` scan + scoped worker pool) AND
//! - `decode_pipelined_chunked_sink` (M4: overlapped seam-safe chunked `SafeF4` scanner +
//!   equal-core persistent worker pool, `CHUNK_0 = 256 KiB`, `CHUNK = 2 MiB`).

use crate::direct_mtf::{DirectFinished, DirectMtfScratch, DirectOpenSink};
use crate::open_core::{self, HeapBreakdown, OpenConfig, WalkCensus};
use crate::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use fused_scan_mtf::magic::{find_magics, MagicHit, MagicKind};
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{find_all as find_all_safe, FinderVariant};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

pub const DEFAULT_CHUNK0_BYTES: usize = 256 * 1024;
pub const DEFAULT_CHUNK_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicFinder {
    Avx2,
    SafeF4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockEngine {
    FusedStream(OpenConfig),
}

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub finder_ns: u64,
    pub decode_ns: u64,
    pub total_ns: u64,
    pub block_candidates: usize,
    pub end_candidates: usize,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub routes: RouteStats,
    pub peak_heap: HeapBreakdown,
    pub walk_census: WalkCensus,
}

impl PipelineStats {
    fn merge_routes(&mut self, r: &RouteStats) {
        self.routes.blocks_open_streamed += r.blocks_open_streamed;
        self.routes.blocks_open_maxruns += r.blocks_open_maxruns;
        self.routes.blocks_col_initial += r.blocks_col_initial;
        self.routes.blocks_col_early_bailout += r.blocks_col_early_bailout;
        self.routes.blocks_sparse_segmented += r.blocks_sparse_segmented;
        self.routes.blocks_chimeric_fallback += r.blocks_chimeric_fallback;
    }
}

pub struct FusedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    direct: DirectMtfScratch,
    col_fallback: V2MaximalSink,
    open: open_core::Kernel,
    seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for FusedWorker {
    fn default() -> Self {
        Self::new(false)
    }
}

impl FusedWorker {
    pub fn new(force_scalar_mtf: bool) -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            direct: DirectMtfScratch::new(force_scalar_mtf),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            open: open_core::Kernel::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }

    pub fn heap_breakdown(&self) -> HeapBreakdown {
        self.open.heap_breakdown(self.bwt_out.capacity())
    }

    pub fn walk_census(&self, cfg: OpenConfig) -> WalkCensus {
        self.open.walk_census(cfg)
    }

    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        if cfg.direct_mtf {
            self.decode_block_direct(data, start_bit, level, cfg, out, routes)
        } else {
            self.decode_block_v2(data, start_bit, level, cfg, out, routes)
        }
    }

    fn decode_block_direct(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let cycle_fused = cfg.is_cycle_fused();
        let (meta, finished, bailed_early, started_col) = {
            let parts = if cycle_fused {
                self.open.stream_parts(out, bound)
            } else {
                self.open.stream_parts(&mut self.bwt_out, bound)
            };
            let mut sink = DirectOpenSink::new(&mut self.direct, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let bailed = sink.bailed_early;
            let started_c = sink.started_column;
            let fin = sink.finish();
            (meta, fin, bailed, started_c)
        };
        debug_assert_eq!(meta.orig_ptr, peek_p);

        let n = self.direct.total_rows;
        if n == 0 {
            out.clear();
            let actual = crc::crc32(&[], self.kernels);
            if actual != meta.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta.crc,
                    computed: actual,
                });
            }
            return Ok(DecodedMeta {
                end_bit: meta.end_bit,
                crc: meta.crc,
            });
        }
        if meta.orig_ptr as usize >= n {
            out.clear();
            return Err(ErrorKind::BadOrigPtr);
        }

        let mut precomputed_crc: Option<u32> = None;

        match finished {
            DirectFinished::OpenPassDone(done) => {
                if cycle_fused {
                    match self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.direct.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )? {
                        Some(actual) => {
                            routes.blocks_open_streamed += 1;
                            precomputed_crc = Some(actual);
                        }
                        None => {
                            out.clear();
                            routes.blocks_chimeric_fallback += 1;
                            self.cold_chimeric_fallback(
                                data,
                                start_bit,
                                level,
                                meta.orig_ptr,
                                out,
                            )?;
                        }
                    }
                } else {
                    out.clear();
                    if self.open.finish_stream(
                        done,
                        n,
                        meta.orig_ptr,
                        self.direct.cap_127_recs,
                        cfg,
                        &mut self.bwt_out,
                    ) {
                        routes.blocks_open_streamed += 1;
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        routes.blocks_chimeric_fallback += 1;
                        self.cold_chimeric_fallback(data, start_bit, level, meta.orig_ptr, out)?;
                    }
                }
            }
            DirectFinished::ColumnReady => {
                out.clear();
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                self.finish_direct_column_into_out(meta.orig_ptr, out)?;
            }
            DirectFinished::MaxRunsReady => {
                if cycle_fused {
                    let opened_crc = if open_cap(
                        self.direct.cap_127_recs,
                        n,
                        meta.orig_ptr,
                        cfg.limit,
                    )
                    .is_some()
                    {
                        self.open.run_from_maxruns_rle_crc(
                            &self.direct.maximal,
                            self.direct.injective,
                            self.direct.cap_127_recs,
                            n,
                            meta.orig_ptr,
                            cfg,
                            out,
                            self.kernels,
                        )?
                    } else {
                        None
                    };
                    if let Some(actual) = opened_crc {
                        routes.blocks_open_maxruns += 1;
                        precomputed_crc = Some(actual);
                    } else {
                        out.clear();
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        expand_maxruns_to_ll(&self.direct.maximal, n, &mut self.direct.ll);
                        self.finish_direct_column_into_out(meta.orig_ptr, out)?;
                    }
                } else {
                    out.clear();
                    let opened = open_cap(self.direct.cap_127_recs, n, meta.orig_ptr, cfg.limit)
                        .is_some()
                        && self.open.run_from_maxruns(
                            &self.direct.maximal,
                            self.direct.injective,
                            self.direct.cap_127_recs,
                            n,
                            meta.orig_ptr,
                            cfg,
                            &mut self.bwt_out,
                        );
                    if opened {
                        routes.blocks_open_maxruns += 1;
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        expand_maxruns_to_ll(&self.direct.maximal, n, &mut self.direct.ll);
                        self.finish_direct_column_into_out(meta.orig_ptr, out)?;
                    }
                }
            }
        }

        let actual = precomputed_crc.unwrap_or_else(|| crc::crc32(out, self.kernels));
        if actual != meta.crc {
            return Err(ErrorKind::BlockCrc {
                stored: meta.crc,
                computed: actual,
            });
        }
        Ok(DecodedMeta {
            end_bit: meta.end_bit,
            crc: meta.crc,
        })
    }

    fn decode_block_v2(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let cycle_fused = cfg.is_cycle_fused();
        let (meta, finished, bailed_early, started_col) = {
            let parts = if cycle_fused {
                self.open.stream_parts(out, bound)
            } else {
                self.open.stream_parts(&mut self.bwt_out, bound)
            };
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let bailed = sink.bailed_early;
            let started_c = sink.started_column;
            let fin = sink.finish();
            (meta, fin, bailed, started_c)
        };
        debug_assert_eq!(meta.orig_ptr, peek_p);

        let n = self.v2.total_rows;
        if n == 0 {
            out.clear();
            let actual = crc::crc32(&[], self.kernels);
            if actual != meta.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta.crc,
                    computed: actual,
                });
            }
            return Ok(DecodedMeta {
                end_bit: meta.end_bit,
                crc: meta.crc,
            });
        }
        if meta.orig_ptr as usize >= n {
            out.clear();
            return Err(ErrorKind::BadOrigPtr);
        }

        let mut precomputed_crc: Option<u32> = None;

        match finished {
            StreamFinished::OpenPassDone(done) => {
                if cycle_fused {
                    match self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )? {
                        Some(actual) => {
                            routes.blocks_open_streamed += 1;
                            precomputed_crc = Some(actual);
                        }
                        None => {
                            out.clear();
                            routes.blocks_chimeric_fallback += 1;
                            self.cold_chimeric_fallback(
                                data,
                                start_bit,
                                level,
                                meta.orig_ptr,
                                out,
                            )?;
                        }
                    }
                } else {
                    out.clear();
                    if self.open.finish_stream(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        &mut self.bwt_out,
                    ) {
                        routes.blocks_open_streamed += 1;
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        routes.blocks_chimeric_fallback += 1;
                        self.cold_chimeric_fallback(data, start_bit, level, meta.orig_ptr, out)?;
                    }
                }
            }
            StreamFinished::ColumnReady => {
                out.clear();
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                self.finish_v2_column_into_out(meta.orig_ptr, out)?;
            }
            StreamFinished::MaxRunsReady => {
                if cycle_fused {
                    let opened_crc =
                        if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some() {
                            self.open.run_from_maxruns_rle_crc(
                                &self.v2.maximal,
                                self.v2.injective,
                                self.v2.cap_127_recs,
                                n,
                                meta.orig_ptr,
                                cfg,
                                out,
                                self.kernels,
                            )?
                        } else {
                            None
                        };
                    if let Some(actual) = opened_crc {
                        routes.blocks_open_maxruns += 1;
                        precomputed_crc = Some(actual);
                    } else {
                        out.clear();
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                        self.finish_v2_column_into_out(meta.orig_ptr, out)?;
                    }
                } else {
                    out.clear();
                    let opened = open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit)
                        .is_some()
                        && self.open.run_from_maxruns(
                            &self.v2.maximal,
                            self.v2.injective,
                            self.v2.cap_127_recs,
                            n,
                            meta.orig_ptr,
                            cfg,
                            &mut self.bwt_out,
                        );
                    if opened {
                        routes.blocks_open_maxruns += 1;
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                        self.finish_v2_column_into_out(meta.orig_ptr, out)?;
                    }
                }
            }
        }

        let actual = precomputed_crc.unwrap_or_else(|| crc::crc32(out, self.kernels));
        if actual != meta.crc {
            return Err(ErrorKind::BlockCrc {
                stored: meta.crc,
                computed: actual,
            });
        }
        Ok(DecodedMeta {
            end_bit: meta.end_bit,
            crc: meta.crc,
        })
    }

    #[inline]
    fn finish_v2_column_into_out(
        &mut self,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        if self
            .seg
            .invert_in_place(&mut self.v2.ll, &self.v2.counts, orig_ptr)
        {
            rle::unrle(&self.v2.ll, out, self.kernels)
        } else {
            self.bwt_out.clear();
            self.seg
                .invert(&self.v2.ll, &self.v2.counts, orig_ptr, &mut self.bwt_out);
            rle::unrle(&self.bwt_out, out, self.kernels)
        }
    }

    #[inline]
    fn finish_direct_column_into_out(
        &mut self,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        if self
            .seg
            .invert_in_place(&mut self.direct.ll, &self.direct.counts, orig_ptr)
        {
            rle::unrle(&self.direct.ll, out, self.kernels)
        } else {
            self.bwt_out.clear();
            self.seg.invert(
                &self.direct.ll,
                &self.direct.counts,
                orig_ptr,
                &mut self.bwt_out,
            );
            rle::unrle(&self.bwt_out, out, self.kernels)
        }
    }

    #[cold]
    #[inline(never)]
    fn cold_chimeric_fallback(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        let _ = read_item_fused(
            data,
            start_bit,
            level,
            &mut self.scan,
            &mut self.col_fallback,
        )?;
        if self.seg.invert_in_place(
            &mut self.col_fallback.ll,
            &self.col_fallback.counts,
            orig_ptr,
        ) {
            rle::unrle(&self.col_fallback.ll, out, self.kernels)
        } else {
            self.bwt_out.clear();
            self.seg.invert(
                &self.col_fallback.ll,
                &self.col_fallback.counts,
                orig_ptr,
                &mut self.bwt_out,
            );
            rle::unrle(&self.bwt_out, out, self.kernels)
        }
    }
}

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    let err = if byte_pos == 0 {
        ErrorKind::NotBz2
    } else {
        ErrorKind::TrailingData
    };
    if byte_pos + 4 > data.len() {
        return Err(err);
    }
    if &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(err);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(err);
    }
    Ok((b - b'0') as u32)
}

fn check_end_magic(data: &[u8], bit: u64, combined_crc: u32) -> Result<Option<usize>, ErrorKind> {
    let mut br = Bits::at(data, bit);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let magic = (hi << 24) | lo;
    if magic == END_MAGIC {
        let stored = br.bits(32);
        if br.overran() {
            return Err(ErrorKind::Truncated);
        }
        if stored != combined_crc {
            return Err(ErrorKind::StreamCrc {
                stored,
                computed: combined_crc,
            });
        }
        Ok(Some(br.bit_pos().div_ceil(8) as usize))
    } else {
        Ok(None)
    }
}

fn run_finder_slice(data: &[u8], finder: MagicFinder) -> Vec<MagicHit> {
    match finder {
        MagicFinder::Avx2 => find_magics(data),
        MagicFinder::SafeF4 => {
            let raw = find_all_safe(FinderVariant::Chunks32Nospill8K, data);
            raw.into_iter()
                .map(|c| MagicHit {
                    bit: c.bit,
                    kind: match c.kind {
                        parallel_bitstream_scan::finder::MagicKind::Block => MagicKind::Block,
                        parallel_bitstream_scan::finder::MagicKind::End => MagicKind::End,
                    },
                })
                .collect()
        }
    }
}

/// Seam-safe chunked magic scan over byte range `[start..end)` with 6-byte left seam overlap.
/// Returns hits strictly in `[start * 8, end * 8)` with global bit coordinates.
fn scan_chunk_hits(data: &[u8], start: usize, end: usize, finder: MagicFinder) -> Vec<MagicHit> {
    let win_lo = start.saturating_sub(6);
    let win_hi = (end + 6).min(data.len());
    if win_lo >= win_hi {
        return Vec::new();
    }
    let raw = run_finder_slice(&data[win_lo..win_hi], finder);
    let bit_lo = (start as u64) * 8;
    let bit_hi = (end as u64) * 8;
    let base_bit = (win_lo as u64) * 8;
    let mut out = Vec::with_capacity(raw.len());
    for h in raw {
        let gbit = base_bit + h.bit;
        if gbit >= bit_lo && gbit < bit_hi {
            out.push(MagicHit {
                bit: gbit,
                kind: h.kind,
            });
        }
    }
    out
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
    stream_starts.dedup_by_key(|x| x.0);

    let mut out = Vec::new();
    let mut si = 0usize;
    for h in hits {
        if h.kind != MagicKind::Block || h.bit < 32 {
            continue;
        }
        while si + 1 < stream_starts.len() && stream_starts[si + 1].0 + 32 <= h.bit {
            si += 1;
        }
        out.push((h.bit, stream_starts[si].1));
    }
    Ok(out)
}

pub fn decode_seq(data: &[u8], engine: BlockEngine) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_seq_sink(data, engine, false, |chunk| out.extend_from_slice(chunk))?;
    Ok((out, stats))
}

pub fn decode_seq_scalar(
    data: &[u8],
    engine: BlockEngine,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_seq_sink(data, engine, true, |chunk| out.extend_from_slice(chunk))?;
    Ok((out, stats))
}

pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    engine: BlockEngine,
    force_scalar_mtf: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let BlockEngine::FusedStream(cfg) = engine;
    let mut stats = PipelineStats::default();
    let mut fw = FusedWorker::new(force_scalar_mtf);
    let mut block_buf = Vec::new();

    let mut byte_pos = 0usize;
    while byte_pos < data.len() {
        let level = parse_stream_header(data, byte_pos)?;
        stats.streams += 1;
        let mut bit = ((byte_pos as u64) + 4) * 8;
        let mut combined_crc = 0u32;

        loop {
            if let Some(next_byte) = check_end_magic(data, bit, combined_crc)? {
                byte_pos = next_byte;
                break;
            }
            let dm = fw.decode_block(data, bit, level, cfg, &mut block_buf, &mut stats.routes)?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&block_buf);
            stats.real_blocks += 1;
            bit = dm.end_bit;
        }
    }
    stats.peak_heap = fw.heap_breakdown();
    stats.walk_census = fw.walk_census(cfg);
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok(stats)
}

/// Upfront `SafeF4` scan + scoped parallel worker pool (control for M4).
pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    finder: MagicFinder,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let BlockEngine::FusedStream(cfg) = engine;
    let _ = parse_stream_header(data, 0)?;

    let t_find = Instant::now();
    let hits = run_finder_slice(data, finder);
    let finder_ns = t_find.elapsed().as_nanos() as u64;

    let end_candidates = hits.iter().filter(|h| h.kind == MagicKind::End).count();
    let candidates = assign_candidate_levels(data, &hits)?;
    let block_candidates = candidates.len();

    let n_threads = threads.max(1);
    let window_size = (n_threads * 8).max(16);

    let mut stats = PipelineStats {
        finder_ns,
        block_candidates,
        end_candidates,
        ..PipelineStats::default()
    };

    struct Slot {
        start_bit: u64,
        level: u32,
        res: Result<DecodedMeta, ErrorKind>,
        buf: Vec<u8>,
    }

    let slots: Vec<Mutex<Slot>> = (0..window_size)
        .map(|_| {
            Mutex::new(Slot {
                start_bit: 0,
                level: 9,
                res: Err(ErrorKind::BadBlockMagic),
                buf: Vec::new(),
            })
        })
        .collect();

    let mut fused_workers: Vec<FusedWorker> =
        (0..n_threads).map(|_| FusedWorker::default()).collect();

    let mut cand_cursor = 0usize;
    let mut stream_level = parse_stream_header(data, 0)?;
    stats.streams = 1;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;

    let mut fallback_fw = FusedWorker::default();
    let mut fallback_buf = Vec::new();

    let mut win_map: HashMap<u64, usize> = HashMap::with_capacity(window_size * 2);
    let mut win_starts: Vec<u64> = vec![0; window_size];
    let mut win_len = 0usize;
    let mut win_end_bit = 0u64;

    let t_dec = Instant::now();
    loop {
        if (win_len == 0 || cur_bit > win_end_bit) && cand_cursor < candidates.len() {
            while cand_cursor < candidates.len() && candidates[cand_cursor].0 < cur_bit {
                stats.false_magics_rejected += 1;
                cand_cursor += 1;
            }
            if cand_cursor < candidates.len() {
                win_len = (candidates.len() - cand_cursor).min(window_size);
                win_map.clear();
                for (i, slot_m) in slots.iter().take(win_len).enumerate() {
                    let (sb, lvl) = candidates[cand_cursor + i];
                    let mut slot = slot_m.lock().unwrap();
                    slot.start_bit = sb;
                    slot.level = lvl;
                    win_starts[i] = sb;
                    win_map.insert(sb, i);
                }
                win_end_bit = win_starts[win_len - 1];
                cand_cursor += win_len;

                let active_slots = &slots[..win_len];
                if n_threads == 1 || win_len == 1 {
                    let mut r = RouteStats::default();
                    for slot_m in active_slots {
                        let mut slot = slot_m.lock().unwrap();
                        let (sb, lvl) = (slot.start_bit, slot.level);
                        slot.res = fused_workers[0].decode_block(
                            data,
                            sb,
                            lvl,
                            cfg,
                            &mut slot.buf,
                            &mut r,
                        );
                    }
                    stats.merge_routes(&r);
                } else {
                    let next_idx = AtomicUsize::new(0);
                    let mut thread_routes = vec![RouteStats::default(); n_threads];
                    std::thread::scope(|s| {
                        for (fw, rt) in fused_workers.iter_mut().zip(thread_routes.iter_mut()) {
                            let next_ref = &next_idx;
                            s.spawn(move || loop {
                                let i = next_ref.fetch_add(1, Ordering::Relaxed);
                                if i >= win_len {
                                    break;
                                }
                                let mut slot = active_slots[i].lock().unwrap();
                                let (sb, lvl) = (slot.start_bit, slot.level);
                                slot.res = fw.decode_block(data, sb, lvl, cfg, &mut slot.buf, rt);
                            });
                        }
                    });
                    for r in &thread_routes {
                        stats.merge_routes(r);
                    }
                }
            }
        }

        if let Some(&idx) = win_map.get(&cur_bit) {
            let slot = slots[idx].lock().unwrap();
            if slot.level == stream_level {
                match &slot.res {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&slot.buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                        drop(slot);
                        let mut k = idx + 1;
                        while k < win_len && win_starts[k] < cur_bit {
                            stats.false_magics_rejected += 1;
                            k += 1;
                        }
                        continue;
                    }
                    Err(e) => return Err(e.clone()),
                }
            }
        }

        if let Some(byte_pos) = check_end_magic(data, cur_bit, combined_crc)? {
            if byte_pos >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, byte_pos)?;
            stats.streams += 1;
            cur_bit = ((byte_pos as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }

        let dm = fallback_fw.decode_block(
            data,
            cur_bit,
            stream_level,
            cfg,
            &mut fallback_buf,
            &mut stats.routes,
        )?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&fallback_buf);
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    while cand_cursor < candidates.len() {
        stats.false_magics_rejected += 1;
        cand_cursor += 1;
    }

    if let Some(w) = fused_workers.first() {
        stats.peak_heap = w.heap_breakdown();
    }
    for w in &fused_workers {
        stats.walk_census.merge(&w.walk_census(cfg));
    }
    stats.walk_census.merge(&fallback_fw.walk_census(cfg));
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}

/// M4: Overlapped seam-safe chunked `SafeF4` scanner + equal-core persistent worker pool.
///
/// Chunk 0 (`chunk0_bytes`, default `256 KiB`) is scanned first so helper workers wake up and
/// begin decoding immediately while subsequent `chunk_bytes` (`2 MiB`) windows are scanned.
/// Once scanning completes, the scanner thread immediately joins the worker pool (equal-core
/// utilization, zero dedicated scanner core).
pub fn decode_pipelined_chunked_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    finder: MagicFinder,
    chunk0_bytes: usize,
    chunk_bytes: usize,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let BlockEngine::FusedStream(cfg) = engine;
    let level0 = parse_stream_header(data, 0)?;

    let n_threads = threads.max(1);
    let c0 = chunk0_bytes.max(16);
    let cn = chunk_bytes.max(16);

    // Build chunk boundaries `[start, end)`.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let first_end = data.len().min(c0);
    ranges.push((0, first_end));
    let mut pos = first_end;
    while pos < data.len() {
        let next_end = (pos + cn).min(data.len());
        ranges.push((pos, next_end));
        pos = next_end;
    }

    struct JobResult {
        start_bit: u64,
        level: u32,
        res: Result<DecodedMeta, ErrorKind>,
        buf: Vec<u8>,
    }

    struct PipeQueue {
        jobs: Vec<(u64, u32)>,
        next_job: usize,
        scan_done: bool,
    }

    if n_threads == 1 {
        // Single-thread chunked path: exact chunked SafeF4 scan (measures M4 1T overhead).
        let t_find = Instant::now();
        let mut all_hits: Vec<MagicHit> = Vec::new();
        for &(lo, hi) in &ranges {
            all_hits.extend(scan_chunk_hits(data, lo, hi, finder));
        }
        let finder_ns = t_find.elapsed().as_nanos() as u64;
        let end_candidates = all_hits.iter().filter(|h| h.kind == MagicKind::End).count();
        let candidates = assign_candidate_levels(data, &all_hits)?;

        let mut stats = PipelineStats {
            finder_ns,
            block_candidates: candidates.len(),
            end_candidates,
            streams: 1,
            ..PipelineStats::default()
        };
        let mut fw = FusedWorker::default();
        let mut buf = Vec::new();
        let mut stream_level = level0;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut ci = 0usize;

        let t_dec = Instant::now();
        loop {
            while ci < candidates.len() && candidates[ci].0 < cur_bit {
                stats.false_magics_rejected += 1;
                ci += 1;
            }
            if let Some(byte_pos) = check_end_magic(data, cur_bit, combined_crc)? {
                if byte_pos >= data.len() {
                    break;
                }
                stream_level = parse_stream_header(data, byte_pos)?;
                stats.streams += 1;
                cur_bit = ((byte_pos as u64) + 4) * 8;
                combined_crc = 0;
                continue;
            }
            let dm = fw.decode_block(
                data,
                cur_bit,
                stream_level,
                cfg,
                &mut buf,
                &mut stats.routes,
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&buf);
            stats.real_blocks += 1;
            cur_bit = dm.end_bit;
            if ci < candidates.len() && candidates[ci].0 == cur_bit {
                // next iteration consumes it
            }
        }
        while ci < candidates.len() {
            stats.false_magics_rejected += 1;
            ci += 1;
        }
        stats.peak_heap = fw.heap_breakdown();
        stats.walk_census = fw.walk_census(cfg);
        stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
        stats.total_ns = t_total.elapsed().as_nanos() as u64;
        return Ok(stats);
    }

    // Multi-thread overlapped chunked scanner + equal-core worker pool.
    let pq = Mutex::new(PipeQueue {
        jobs: Vec::with_capacity(64),
        next_job: 0,
        scan_done: false,
    });
    let cvar = Condvar::new();
    let results: Mutex<Vec<JobResult>> = Mutex::new(Vec::with_capacity(64));

    let mut stats = PipelineStats::default();
    let mut helper_workers: Vec<FusedWorker> =
        (0..n_threads - 1).map(|_| FusedWorker::default()).collect();
    let mut main_worker = FusedWorker::default();
    let mut helper_routes = vec![RouteStats::default(); n_threads - 1];
    let mut main_routes = RouteStats::default();

    let t_dec = Instant::now();
    let mut finder_ns = 0u64;
    let mut end_candidates = 0usize;
    let mut total_candidates = 0usize;

    std::thread::scope(|s| {
        for (fw, rt) in helper_workers.iter_mut().zip(helper_routes.iter_mut()) {
            let pq_ref = &pq;
            let cv_ref = &cvar;
            let res_ref = &results;
            s.spawn(move || loop {
                let job = {
                    let mut q = pq_ref.lock().unwrap();
                    while q.next_job >= q.jobs.len() && !q.scan_done {
                        q = cv_ref.wait(q).unwrap();
                    }
                    if q.next_job < q.jobs.len() {
                        let idx = q.next_job;
                        q.next_job += 1;
                        Some(q.jobs[idx])
                    } else {
                        None
                    }
                };
                let Some((sb, lvl)) = job else {
                    break;
                };
                let mut buf = Vec::new();
                let res = fw.decode_block(data, sb, lvl, cfg, &mut buf, rt);
                res_ref.lock().unwrap().push(JobResult {
                    start_bit: sb,
                    level: lvl,
                    res,
                    buf,
                });
            });
        }

        // Thread 0: incrementally scan chunks with SafeF4, dispatching immediately after each chunk.
        let t_f = Instant::now();
        let mut cur_level = level0;
        let mut stream_starts: Vec<(u64, u32)> = vec![(0, level0)];
        for &(lo, hi) in &ranges {
            let hits = scan_chunk_hits(data, lo, hi, finder);
            let mut batch: Vec<(u64, u32)> = Vec::new();
            for h in hits {
                if h.kind == MagicKind::End {
                    end_candidates += 1;
                    let after_crc_bit = h.bit + 48 + 32;
                    let next_byte = after_crc_bit.div_ceil(8) as usize;
                    if next_byte + 4 <= data.len()
                        && &data[next_byte..next_byte + 3] == b"BZh"
                        && (b'1'..=b'9').contains(&data[next_byte + 3])
                    {
                        let lvl = (data[next_byte + 3] - b'0') as u32;
                        stream_starts.push(((next_byte as u64) * 8, lvl));
                        cur_level = lvl;
                    }
                } else if h.bit >= 32 {
                    // Use most recent stream header preceding h.bit.
                    let mut lvl = cur_level;
                    for &(sbit, slvl) in stream_starts.iter().rev() {
                        if sbit + 32 <= h.bit {
                            lvl = slvl;
                            break;
                        }
                    }
                    batch.push((h.bit, lvl));
                }
            }
            if !batch.is_empty() {
                total_candidates += batch.len();
                let mut q = pq.lock().unwrap();
                q.jobs.extend_from_slice(&batch);
                cvar.notify_all();
            }
        }
        finder_ns = t_f.elapsed().as_nanos() as u64;
        {
            let mut q = pq.lock().unwrap();
            q.scan_done = true;
            cvar.notify_all();
        }

        // Thread 0 immediately joins the worker pool (equal-core pool!).
        loop {
            let job = {
                let mut q = pq.lock().unwrap();
                if q.next_job < q.jobs.len() {
                    let idx = q.next_job;
                    q.next_job += 1;
                    Some(q.jobs[idx])
                } else {
                    None
                }
            };
            let Some((sb, lvl)) = job else {
                break;
            };
            let mut buf = Vec::new();
            let res = main_worker.decode_block(data, sb, lvl, cfg, &mut buf, &mut main_routes);
            results.lock().unwrap().push(JobResult {
                start_bit: sb,
                level: lvl,
                res,
                buf,
            });
        }
    });

    stats.finder_ns = finder_ns;
    stats.end_candidates = end_candidates;
    stats.block_candidates = total_candidates;
    stats.merge_routes(&main_routes);
    for r in &helper_routes {
        stats.merge_routes(r);
    }

    let mut decoded = results.into_inner().unwrap();
    decoded.sort_unstable_by_key(|r| r.start_bit);
    let mut by_bit: HashMap<u64, usize> = HashMap::with_capacity(decoded.len() * 2);
    for (i, r) in decoded.iter().enumerate() {
        by_bit.insert(r.start_bit, i);
    }

    let mut stream_level = level0;
    stats.streams = 1;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut fallback_buf = Vec::new();
    let mut used = vec![false; decoded.len()];

    loop {
        if let Some(&idx) = by_bit.get(&cur_bit) {
            let slot = &decoded[idx];
            if slot.level == stream_level {
                match &slot.res {
                    Ok(dm) => {
                        used[idx] = true;
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&slot.buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                        continue;
                    }
                    Err(e) => return Err(e.clone()),
                }
            }
        }

        if let Some(byte_pos) = check_end_magic(data, cur_bit, combined_crc)? {
            if byte_pos >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, byte_pos)?;
            stats.streams += 1;
            cur_bit = ((byte_pos as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }

        let dm = main_worker.decode_block(
            data,
            cur_bit,
            stream_level,
            cfg,
            &mut fallback_buf,
            &mut stats.routes,
        )?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&fallback_buf);
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    stats.false_magics_rejected = used.iter().filter(|&&u| !u).count();
    stats.peak_heap = main_worker.heap_breakdown();
    stats.walk_census.merge(&main_worker.walk_census(cfg));
    for w in &helper_workers {
        stats.walk_census.merge(&w.walk_census(cfg));
    }
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}

pub fn decode_parallel_vec(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    finder: MagicFinder,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_parallel_sink(data, threads, engine, finder, |chunk| {
        out.extend_from_slice(chunk);
    })?;
    Ok((out, stats))
}

pub fn decode_pipelined_chunked_vec(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    finder: MagicFinder,
    chunk0_bytes: usize,
    chunk_bytes: usize,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_pipelined_chunked_sink(
        data,
        threads,
        engine,
        finder,
        chunk0_bytes,
        chunk_bytes,
        |chunk| out.extend_from_slice(chunk),
    )?;
    Ok((out, stats))
}

/// Track A helper: prepares identical Open-admitted blocks right after `finish_induced`.
pub fn prepare_open_blocks(data: &[u8]) -> Result<Vec<open_core::PreparedOpenBlock>, ErrorKind> {
    let cfg = OpenConfig::P1_V2B_W4;
    let mut fw = FusedWorker::default();
    let mut blocks = Vec::new();
    let mut stream_level = parse_stream_header(data, 0)?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;

    loop {
        if let Some(byte_pos) = check_end_magic(data, cur_bit, combined_crc)? {
            if byte_pos >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, byte_pos)?;
            cur_bit = ((byte_pos as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }
        let bound = 100_000 * stream_level as usize;
        let peek_p = peek_orig_ptr(data, cur_bit);
        let (meta, finished) = {
            let parts = fw.open.stream_parts(&mut fw.bwt_out, bound);
            let mut sink = StreamOpenSink::new(&mut fw.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, cur_bit, stream_level, &mut fw.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            (meta, sink.finish())
        };
        let n = fw.v2.total_rows;
        if let StreamFinished::OpenPassDone(done) = finished {
            if n > 0 && (meta.orig_ptr as usize) < n {
                if let Some(blk) = fw.open.prepare_stream_block(
                    done,
                    n,
                    meta.orig_ptr,
                    fw.v2.cap_127_recs,
                    cfg,
                    &fw.bwt_out,
                    meta.crc,
                ) {
                    blocks.push(blk);
                }
            }
        }
        combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
        cur_bit = meta.end_bit;
    }
    Ok(blocks)
}
