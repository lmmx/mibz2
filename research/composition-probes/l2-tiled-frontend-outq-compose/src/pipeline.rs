#![forbid(unsafe_code)]
//! Paid sequential and L3-bounded overlapping zero-handover parallel pipelines
//! comparing matched 4 KiB coupled front-ends against L2-tiled 2-phase / 3-phase / V4L2
//! front-end schedules into `#2391 V2` (`A=32, K=12, Dual2Inl/InlLong`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Condvar, Mutex};

use crate::tiled_frontend::{
    FrontendStats, OutqStorage, TileArena, TileSchedule, TiledFinished, TiledOpenSink,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use fused_scan_mtf::l2_fused::{read_item_v4_l2_with_scan, V4L2Scratch};
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};
use zero_outq_forward_dense_anchor::open_core::{
    self, BuildMode, CycleWalkMode, HeapBreakdown, OpenConfig, PreparedOpenBlock, StreamPass,
};
use zero_outq_forward_dense_anchor::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats,
};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const SMALL_STREAM_BYTES: usize = 64 * 1024;
const READY_BYTES_CAP: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TiledConfig {
    pub schedule: TileSchedule,
    pub outq: OutqStorage,
    pub walk: CycleWalkMode,
    /// Upfront ColumnDirect threshold in % of `max_len` (0 = disabled, 42 = calibrated text guard).
    pub col_direct_pct: usize,
}

impl TiledConfig {
    pub fn open_config(self) -> OpenConfig {
        let build = match self.outq {
            OutqStorage::DeferredOut => BuildMode::Slot4OutqDeferred,
            OutqStorage::PrivateHotOutq => BuildMode::PrivateHotOutq,
            OutqStorage::RecycledNoMemset => BuildMode::Slot4OutqNoClear,
        };
        OpenConfig::with_cycle_walk(self.walk, build)
    }

    pub fn skips_slot_clear(self) -> bool {
        self.outq == OutqStorage::RecycledNoMemset
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerHeapStats {
    pub open_core: HeapBreakdown,
    pub tile_arena_bytes: usize,
    pub v2_maximal_bytes: usize,
    pub v4_scratch_bytes: usize,
}

impl WorkerHeapStats {
    pub fn total_bytes(self) -> usize {
        self.open_core.total()
            + self.tile_arena_bytes
            + self.v2_maximal_bytes
            + self.v4_scratch_bytes
    }

    pub fn merge_max(&mut self, other: Self) {
        self.open_core.edges_bytes = self.open_core.edges_bytes.max(other.open_core.edges_bytes);
        self.open_core.bands_bytes = self.open_core.bands_bytes.max(other.open_core.bands_bytes);
        self.open_core.spelling_bytes = self
            .open_core
            .spelling_bytes
            .max(other.open_core.spelling_bytes);
        self.open_core.inline_bytes = self
            .open_core
            .inline_bytes
            .max(other.open_core.inline_bytes);
        self.open_core.extra_bytes = self.open_core.extra_bytes.max(other.open_core.extra_bytes);
        self.open_core.spill_bytes = self.open_core.spill_bytes.max(other.open_core.spill_bytes);
        self.open_core.outq_buf_bytes = self
            .open_core
            .outq_buf_bytes
            .max(other.open_core.outq_buf_bytes);
        self.open_core.radix_bytes = self.open_core.radix_bytes.max(other.open_core.radix_bytes);
        self.open_core.endpoint_bytes = self
            .open_core
            .endpoint_bytes
            .max(other.open_core.endpoint_bytes);
        self.open_core.lanes_bytes = self.open_core.lanes_bytes.max(other.open_core.lanes_bytes);
        self.open_core.tape_arena_bytes = self
            .open_core
            .tape_arena_bytes
            .max(other.open_core.tape_arena_bytes);
        self.open_core.tape_only_bytes = self
            .open_core
            .tape_only_bytes
            .max(other.open_core.tape_only_bytes);
        self.open_core.bwt_out_bytes = self
            .open_core
            .bwt_out_bytes
            .max(other.open_core.bwt_out_bytes);
        self.tile_arena_bytes = self.tile_arena_bytes.max(other.tile_arena_bytes);
        self.v2_maximal_bytes = self.v2_maximal_bytes.max(other.v2_maximal_bytes);
        self.v4_scratch_bytes = self.v4_scratch_bytes.max(other.v4_scratch_bytes);
    }
}

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub routes: RouteStats,
    pub frontend: FrontendStats,
    pub peak_heap: WorkerHeapStats,
}

impl PipelineStats {
    fn merge_routes(&mut self, r: &RouteStats) {
        self.routes.blocks_open_streamed += r.blocks_open_streamed;
        self.routes.blocks_open_maxruns += r.blocks_open_maxruns;
        self.routes.blocks_col_initial += r.blocks_col_initial;
        self.routes.blocks_col_early_bailout += r.blocks_col_early_bailout;
        self.routes.blocks_sparse_segmented += r.blocks_sparse_segmented;
        self.routes.blocks_chimeric_zero_replay += r.blocks_chimeric_zero_replay;
        self.routes.blocks_chimeric_replay += r.blocks_chimeric_replay;
    }

    fn merge_frontend(&mut self, f: &FrontendStats) {
        self.frontend.tiles_flushed += f.tiles_flushed;
        self.frontend.chunks_staged += f.chunks_staged;
        self.frontend.huff_callbacks += f.huff_callbacks;
    }
}

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

pub struct TiledWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    col_fallback: V2MaximalSink,
    v4: Option<V4L2Scratch>,
    tile: TileArena,
    open: open_core::Kernel,
    seg: Segmented,
    kernels: Kernels,
}

impl Default for TiledWorker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            v4: None,
            tile: TileArena::default(),
            open: open_core::Kernel::default(),
            seg: Segmented::default(),
            kernels: Kernels::detect(),
        }
    }
}

impl TiledWorker {
    pub fn heap_stats(&self) -> WorkerHeapStats {
        let v4_bytes = self.v4.as_ref().map_or(0, |v| v.peak_buf_bytes() + 65_664);
        WorkerHeapStats {
            open_core: self.open.heap_breakdown(0),
            tile_arena_bytes: self.tile.current_cap_bytes(),
            v2_maximal_bytes: self.v2.maximal.capacity() * core::mem::size_of::<u32>(),
            v4_scratch_bytes: v4_bytes,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        tcfg: TiledConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        fstats: &mut FrontendStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        if matches!(
            tcfg.schedule,
            TileSchedule::V4L2Whole | TileSchedule::V4L2Opt
        ) {
            return self.decode_block_v4l2(data, start_bit, level, tcfg, out, routes, fstats);
        }

        let cfg = tcfg.open_config();
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        let (meta, finished, bailed_early, started_col, sink_stats) = {
            let parts = if cfg.build.is_private_hot_outq() {
                self.open.deferred_private_outq_parts(bound)
            } else {
                self.open.deferred_stream_parts(out, bound)
            };
            let mut sink = TiledOpenSink::new(
                &mut self.v2,
                &mut self.tile,
                parts,
                peek_p,
                cfg,
                tcfg.schedule,
                tcfg.col_direct_pct,
            );
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let bailed = sink.bailed_early;
            let started_c = sink.started_column;
            let st = sink.stats;
            let fin = sink.finish();
            (meta, fin, bailed, started_c, st)
        };
        fstats.tiles_flushed += sink_stats.tiles_flushed;
        fstats.chunks_staged += sink_stats.chunks_staged;
        fstats.huff_callbacks += sink_stats.huff_callbacks;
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
            TiledFinished::Slot4Done(done) => {
                let res = if cfg.build.is_private_hot_outq() {
                    self.open.finish_private_outq_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )?
                } else {
                    self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )?
                };
                match res {
                    Some(actual) => {
                        routes.blocks_open_streamed += 1;
                        precomputed_crc = Some(actual);
                    }
                    None => {
                        out.clear();
                        routes.blocks_chimeric_replay += 1;
                        self.cold_chimeric_fallback(data, start_bit, level, meta.orig_ptr, out)?;
                    }
                }
            }
            TiledFinished::ColumnReady => {
                out.clear();
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                self.finish_v2_column_into_out(meta.orig_ptr, out)?;
            }
            TiledFinished::MaxRunsReady => {
                let opened_crc =
                    if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some() {
                        if cfg.build.is_private_hot_outq() {
                            self.open.run_from_maxruns_private_outq_rle_crc(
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
                        }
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

    #[allow(clippy::too_many_arguments)]
    fn decode_block_v4l2(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        tcfg: TiledConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        fstats: &mut FrontendStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let cfg = tcfg.open_config();
        let is_opt = tcfg.schedule == TileSchedule::V4L2Opt;
        let bound = 100_000 * level as usize;
        let v4 = self
            .v4
            .get_or_insert_with(|| V4L2Scratch::new(RouteMode::Adaptive, true));
        v4.mode = if is_opt && tcfg.col_direct_pct > 0 {
            if let Some(n_sel) = peek_n_selectors(data, start_bit) {
                let est_syms = n_sel.saturating_mul(50);
                if bound > 900_000
                    || bound >= (1 << 24)
                    || 4 * est_syms > 3 * bound
                    || est_syms * 100 >= bound * tcfg.col_direct_pct
                {
                    RouteMode::ForceColumn
                } else {
                    RouteMode::Adaptive
                }
            } else {
                RouteMode::Adaptive
            }
        } else {
            RouteMode::Adaptive
        };
        v4.emit_maximal = true;

        let item = read_item_v4_l2_with_scan(data, start_bit, level, &mut self.scan, v4)?;
        let meta = match item {
            FusedItem::Block(m) => m,
            FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
        };
        fstats.tiles_flushed += 1;

        let n = v4.total_rows;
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

        if v4.route == BlockRoute::Column {
            out.clear();
            routes.blocks_col_initial += 1;
            if self
                .seg
                .invert_in_place(&mut v4.ll, &v4.counts, meta.orig_ptr)
            {
                rle::unrle(&v4.ll, out, self.kernels)?;
            } else {
                let mut bwt_tmp = Vec::new();
                self.seg
                    .invert(&v4.ll, &v4.counts, meta.orig_ptr, &mut bwt_tmp);
                rle::unrle(&bwt_tmp, out, self.kernels)?;
            }
        } else {
            let cap127 = if is_opt {
                // Exact mathematical sandwich: lo <= cap127 <= lo + (n - lo) / 127.
                // When open_cap(lo) == open_cap(hi), the admission decision and Cap are
                // provably identical without scanning v4.maximal (~99% of blocks).
                let lo = v4.maximal.len();
                let hi = lo + n.saturating_sub(lo) / 127;
                if open_cap(lo, n, meta.orig_ptr, cfg.limit)
                    == open_cap(hi, n, meta.orig_ptr, cfg.limit)
                {
                    lo
                } else {
                    let mut c = lo;
                    for &packed in &v4.maximal {
                        let w = (packed & 0x00FF_FFFF) as usize;
                        if w > 127 {
                            c += (w - 1) / 127;
                        }
                    }
                    c
                }
            } else {
                let mut c = v4.maximal.len();
                for &packed in &v4.maximal {
                    let w = (packed & 0x00FF_FFFF) as usize;
                    if w > 127 {
                        c += (w - 1) / 127;
                    }
                }
                c
            };
            let inj = cfg!(target_arch = "x86_64");
            let opened_crc = if open_cap(cap127, n, meta.orig_ptr, cfg.limit).is_some() {
                if cfg.build.is_private_hot_outq() {
                    self.open.run_from_maxruns_private_outq_rle_crc(
                        &v4.maximal,
                        inj,
                        cap127,
                        n,
                        meta.orig_ptr,
                        cfg,
                        out,
                        self.kernels,
                    )?
                } else {
                    self.open.run_from_maxruns_rle_crc(
                        &v4.maximal,
                        inj,
                        cap127,
                        n,
                        meta.orig_ptr,
                        cfg,
                        out,
                        self.kernels,
                    )?
                }
            } else {
                None
            };
            if let Some(actual) = opened_crc {
                routes.blocks_open_maxruns += 1;
                precomputed_crc = Some(actual);
            } else {
                out.clear();
                routes.blocks_sparse_segmented += 1;
                expand_maxruns_to_ll(&v4.maximal, n, &mut v4.ll);
                if self
                    .seg
                    .invert_in_place(&mut v4.ll, &v4.counts, meta.orig_ptr)
                {
                    rle::unrle(&v4.ll, out, self.kernels)?;
                } else {
                    let mut bwt_tmp = Vec::new();
                    self.seg
                        .invert(&v4.ll, &v4.counts, meta.orig_ptr, &mut bwt_tmp);
                    rle::unrle(&bwt_tmp, out, self.kernels)?;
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
            rle::unrle(&self.v2.ll, out, self.kernels)?;
        } else {
            let mut bwt_tmp = Vec::new();
            self.seg
                .invert(&self.v2.ll, &self.v2.counts, orig_ptr, &mut bwt_tmp);
            rle::unrle(&bwt_tmp, out, self.kernels)?;
        }
        Ok(())
    }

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
            rle::unrle(&self.col_fallback.ll, out, self.kernels)?;
        } else {
            let mut bwt_tmp = Vec::new();
            self.seg.invert(
                &self.col_fallback.ll,
                &self.col_fallback.counts,
                orig_ptr,
                &mut bwt_tmp,
            );
            rle::unrle(&bwt_tmp, out, self.kernels)?;
        }
        Ok(())
    }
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
    let lv = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&lv) {
        return Err(err);
    }
    Ok(u32::from(lv - b'0'))
}

fn read_u64_at_bit(data: &[u8], bit: u64, nbits: u32) -> Result<u64, ErrorKind> {
    let total_bits = (data.len() as u64) * 8;
    if bit + u64::from(nbits) > total_bits {
        return Err(ErrorKind::Truncated);
    }
    let mut b = Bits::at(data, bit);
    let mut rem = nbits;
    let mut acc = 0u64;
    while rem > 0 {
        let take = rem.min(24);
        acc = (acc << take) | u64::from(b.bits(take));
        if b.overran() {
            return Err(ErrorKind::Truncated);
        }
        rem -= take;
    }
    Ok(acc)
}

/// Safe pre-Huffman peek of the 15-bit `n_selectors` field in a bzip2 block header.
/// Returns `None` if the block header is truncated/malformed so the main decoder handles errors.
#[inline]
fn peek_n_selectors(data: &[u8], start_bit: u64) -> Option<usize> {
    // 48 magic + 32 crc + 1 randomised + 24 orig_ptr = 105 bits.
    let mut b = Bits::at(data, start_bit.checked_add(105)?);
    let in_use_16 = b.bits(16);
    if b.overran() {
        return None;
    }
    let groups16 = in_use_16.count_ones();
    // Skip 16 * groups16 bits of in_use bitmap + 3 bits of n_groups.
    let skip_bits = groups16 * 16 + 3;
    let next_bit = start_bit.checked_add(105 + 16 + u64::from(skip_bits))?;
    let mut b2 = Bits::at(data, next_bit);
    let n_sel = b2.bits(15) as usize;
    if b2.overran() {
        return None;
    }
    Some(n_sel)
}

/// Sequential end-to-end decoder (single stream or multistream) matching `mibz2::BzReader`.
pub fn decode_stream_seq(
    data: &[u8],
    tcfg: TiledConfig,
    worker: &mut TiledWorker,
    out: &mut Vec<u8>,
) -> Result<PipelineStats, ErrorKind> {
    let mut stats = PipelineStats::default();
    let mut pos = 0usize;
    let mut block_buf = Vec::new();
    let skip_clear = tcfg.skips_slot_clear();
    out.clear();

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }

    while pos < data.len() {
        let level = parse_stream_header(data, pos)?;
        stats.streams += 1;
        let mut bit = ((pos + 4) as u64) * 8;
        let mut combined = 0u32;

        loop {
            let magic = read_u64_at_bit(data, bit, 48)?;
            if magic == END_MAGIC {
                let stored = read_u64_at_bit(data, bit + 48, 32)? as u32;
                if stored != combined {
                    return Err(ErrorKind::StreamCrc {
                        stored,
                        computed: combined,
                    });
                }
                let end_bit = bit + 80;
                pos = end_bit.div_ceil(8) as usize;
                break;
            }
            if !skip_clear {
                block_buf.clear();
            }
            let meta = worker.decode_block(
                data,
                bit,
                level,
                tcfg,
                &mut block_buf,
                &mut stats.routes,
                &mut stats.frontend,
            )?;
            combined = combined.rotate_left(1) ^ meta.crc;
            out.extend_from_slice(&block_buf);
            stats.real_blocks += 1;
            stats.peak_heap.merge_max(worker.heap_stats());
            bit = meta.end_bit;
        }
    }

    Ok(stats)
}

impl TiledWorker {
    fn prepare_open_block_oracle(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        tcfg: TiledConfig,
        out_scratch: &mut Vec<u8>,
    ) -> Result<([u32; 256], Option<PreparedOpenBlock>), ErrorKind> {
        let cfg = tcfg.open_config();
        let bound = 100_000 * level as usize;
        if matches!(
            tcfg.schedule,
            TileSchedule::V4L2Whole | TileSchedule::V4L2Opt
        ) {
            let v4 = self
                .v4
                .get_or_insert_with(|| V4L2Scratch::new(RouteMode::Adaptive, true));
            v4.mode = RouteMode::Adaptive;
            v4.emit_maximal = true;
            let item = read_item_v4_l2_with_scan(data, start_bit, level, &mut self.scan, v4)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let counts = v4.counts;
            if v4.route == BlockRoute::Column || v4.total_rows == 0 {
                return Ok((counts, None));
            }
            let n = v4.total_rows;
            let mut cap127 = v4.maximal.len();
            for &packed in &v4.maximal {
                let w = (packed & 0x00FF_FFFF) as usize;
                if w > 127 {
                    cap127 += (w - 1) / 127;
                }
            }
            if open_cap(cap127, n, meta.orig_ptr, cfg.limit).is_none() {
                return Ok((counts, None));
            }
            let cap_strips = n / (cfg.limit as usize + 1) + 2;
            let done = {
                let parts = if cfg.build.is_private_hot_outq() {
                    self.open.deferred_private_outq_parts(bound).materialize()
                } else {
                    self.open
                        .deferred_stream_parts(out_scratch, bound)
                        .materialize()
                };
                let mut pass =
                    StreamPass::from_parts(parts, meta.orig_ptr, n as u32, cap_strips, cfg);
                let inj = cfg!(target_arch = "x86_64");
                for sub in v4.maximal.chunks(512) {
                    pass.push_batch(sub, inj, None);
                }
                pass.finish()
            };
            let prep = if cfg.build.is_private_hot_outq() {
                self.open
                    .prepare_private_outq_block(done, n, meta.orig_ptr, cap127, cfg, meta.crc)
            } else {
                self.open.prepare_stream_block(
                    done,
                    n,
                    meta.orig_ptr,
                    cap127,
                    cfg,
                    out_scratch,
                    meta.crc,
                )
            };
            return Ok((counts, prep));
        }

        let peek_p = peek_orig_ptr(data, start_bit);
        let (meta, finished) = {
            let parts = if cfg.build.is_private_hot_outq() {
                self.open.deferred_private_outq_parts(bound)
            } else {
                self.open.deferred_stream_parts(out_scratch, bound)
            };
            let mut sink = TiledOpenSink::new(
                &mut self.v2,
                &mut self.tile,
                parts,
                peek_p,
                cfg,
                tcfg.schedule,
                tcfg.col_direct_pct,
            );
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            (meta, sink.finish())
        };
        let counts = self.v2.counts;
        let n = self.v2.total_rows;
        let done = match finished {
            TiledFinished::Slot4Done(d) => d,
            TiledFinished::MaxRunsReady => {
                if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_none() {
                    return Ok((counts, None));
                }
                let cap_strips = n / (cfg.limit as usize + 1) + 2;
                let parts = if cfg.build.is_private_hot_outq() {
                    self.open.deferred_private_outq_parts(bound).materialize()
                } else {
                    self.open
                        .deferred_stream_parts(out_scratch, bound)
                        .materialize()
                };
                let mut pass =
                    StreamPass::from_parts(parts, meta.orig_ptr, n as u32, cap_strips, cfg);
                for sub in self.v2.maximal.chunks(512) {
                    pass.push_batch(sub, self.v2.injective, None);
                }
                pass.finish()
            }
            TiledFinished::ColumnReady => return Ok((counts, None)),
        };
        let prep = if cfg.build.is_private_hot_outq() {
            self.open.prepare_private_outq_block(
                done,
                n,
                meta.orig_ptr,
                self.v2.cap_127_recs,
                cfg,
                meta.crc,
            )
        } else {
            self.open.prepare_stream_block(
                done,
                n,
                meta.orig_ptr,
                self.v2.cap_127_recs,
                cfg,
                out_scratch,
                meta.crc,
            )
        };
        Ok((counts, prep))
    }
}

/// Exact per-block Open `edges[..m]` and `counts` oracle comparing `cand` vs `Coupled4K` (`C2_defoutq`).
pub fn verify_open_edges_parity(data: &[u8], tcfg: TiledConfig) -> Result<usize, String> {
    let base_cfg = TiledConfig {
        schedule: TileSchedule::Coupled4K,
        outq: OutqStorage::DeferredOut,
        walk: tcfg.walk,
        col_direct_pct: 0,
    };
    let mut w_base = TiledWorker::default();
    let mut w_cand = TiledWorker::default();
    let mut out_b = Vec::new();
    let mut out_c = Vec::new();
    let mut r_b = RouteStats::default();
    let mut r_c = RouteStats::default();
    let mut f_b = FrontendStats::default();
    let mut f_c = FrontendStats::default();

    let mut pos = 0usize;
    let mut open_checked = 0usize;
    let mut blk_idx = 0usize;

    while pos < data.len() {
        let level = parse_stream_header(data, pos).map_err(|e| format!("{e:?}"))?;
        let mut bit = ((pos + 4) as u64) * 8;
        loop {
            let magic = read_u64_at_bit(data, bit, 48).map_err(|e| format!("{e:?}"))?;
            if magic == END_MAGIC {
                pos = (bit + 80).div_ceil(8) as usize;
                break;
            }
            out_b.clear();
            out_c.clear();
            let prev_open = r_b.blocks_open_streamed + r_b.blocks_open_maxruns;
            let mb = w_base
                .decode_block(data, bit, level, base_cfg, &mut out_b, &mut r_b, &mut f_b)
                .map_err(|e| format!("base block {blk_idx}: {e:?}"))?;
            let mc = w_cand
                .decode_block(data, bit, level, tcfg, &mut out_c, &mut r_c, &mut f_c)
                .map_err(|e| format!("cand block {blk_idx}: {e:?}"))?;
            if mb.end_bit != mc.end_bit || mb.crc != mc.crc || out_b != out_c {
                return Err(format!(
                    "block {blk_idx} output/meta mismatch: base({},{:#x},{}) vs cand({},{:#x},{})",
                    mb.end_bit,
                    mb.crc,
                    out_b.len(),
                    mc.end_bit,
                    mc.crc,
                    out_c.len()
                ));
            }
            let now_open = r_b.blocks_open_streamed + r_b.blocks_open_maxruns;
            if now_open > prev_open {
                let cand_open = r_c.blocks_open_streamed + r_c.blocks_open_maxruns;
                if cand_open != now_open {
                    return Err(format!(
                        "block {blk_idx} Open route mismatch: base_open={now_open} cand_open={cand_open}"
                    ));
                }
                let mut sb = Vec::new();
                let mut sc = Vec::new();
                let (cb, pb) = w_base
                    .prepare_open_block_oracle(data, bit, level, base_cfg, &mut sb)
                    .map_err(|e| format!("base prep block {blk_idx}: {e:?}"))?;
                let (cc, pc) = w_cand
                    .prepare_open_block_oracle(data, bit, level, tcfg, &mut sc)
                    .map_err(|e| format!("cand prep block {blk_idx}: {e:?}"))?;
                if cb != cc {
                    return Err(format!("block {blk_idx} counts mismatch"));
                }
                match (pb, pc) {
                    (Some(b), Some(c)) => {
                        if b.edges != c.edges {
                            return Err(format!(
                                "block {blk_idx} edges[..m] mismatch: base_len={} cand_len={}",
                                b.edges.len(),
                                c.edges.len()
                            ));
                        }
                        if b.spelling != c.spelling || b.inline16 != c.inline16 || b.lens != c.lens
                        {
                            return Err(format!("block {blk_idx} word table mismatch"));
                        }
                    }
                    (None, None) => {}
                    (b, c) => {
                        return Err(format!(
                            "block {blk_idx} prepare_open_block parity mismatch: base={} cand={}",
                            b.is_some(),
                            c.is_some()
                        ));
                    }
                }
                open_checked += 1;
            }
            bit = mb.end_bit;
            blk_idx += 1;
        }
    }
    Ok(open_checked)
}

// ============================================================================
// L3-bounded overlapping zero-handover parallel pool (workers+1 threads,
// ready_bytes_cap = 8 MiB, LIFO hot-buffer reuse, inline <=64 KiB small-stream)
// ============================================================================

struct Job {
    start_bit: u64,
    level: u32,
}

enum SlotResult {
    Block {
        end_bit: u64,
        crc: u32,
        buf: Vec<u8>,
    },
    Failed(ErrorKind),
}

struct PoolShared {
    queue: VecDeque<Job>,
    results: HashMap<u64, SlotResult>,
    free_bufs: Vec<Vec<u8>>,
    in_flight: usize,
    ready_bytes: usize,
    closed: bool,
    fatal: Option<ErrorKind>,
}

/// L3-bounded overlapping zero-handover parallel decoder (`workers` worker threads + caller).
pub fn decode_stream_l3_pool(
    data: &[u8],
    workers: usize,
    tcfg: TiledConfig,
    out: &mut Vec<u8>,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let workers = workers.max(1);
    if workers == 1 || data.len() <= SMALL_STREAM_BYTES {
        let mut w = TiledWorker::default();
        return decode_stream_seq(data, tcfg, &mut w, out);
    }

    out.clear();
    let max_inflight = (workers + 6).clamp(6, 18);
    let skip_clear = tcfg.skips_slot_clear();

    let shared = Mutex::new(PoolShared {
        queue: VecDeque::with_capacity(max_inflight),
        results: HashMap::with_capacity(max_inflight),
        free_bufs: Vec::with_capacity(max_inflight),
        in_flight: 0,
        ready_bytes: 0,
        closed: false,
        fatal: None,
    });
    let cv_work = Condvar::new();
    let cv_done = Condvar::new();
    let worker_stats: Mutex<Vec<(RouteStats, FrontendStats, WorkerHeapStats)>> =
        Mutex::new(Vec::with_capacity(workers));

    let mut total_stats = PipelineStats::default();

    std::thread::scope(|s| -> Result<(), ErrorKind> {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let shared_ref = &shared;
            let cv_w = &cv_work;
            let cv_d = &cv_done;
            let ws_ref = &worker_stats;
            handles.push(s.spawn(move || {
                let mut w = TiledWorker::default();
                let mut routes = RouteStats::default();
                let mut fstats = FrontendStats::default();
                let mut peak = WorkerHeapStats::default();
                loop {
                    let (job, mut buf) = {
                        let mut g = shared_ref.lock().expect("pool mutex");
                        loop {
                            if let Some(j) = g.queue.pop_front() {
                                let b = g.free_bufs.pop().unwrap_or_default();
                                break (j, b);
                            }
                            if g.closed || g.fatal.is_some() {
                                drop(g);
                                ws_ref.lock().expect("ws").push((routes, fstats, peak));
                                return;
                            }
                            g = cv_w.wait(g).expect("cv_work");
                        }
                    };
                    if !skip_clear {
                        buf.clear();
                    }
                    let res = w.decode_block(
                        data,
                        job.start_bit,
                        job.level,
                        tcfg,
                        &mut buf,
                        &mut routes,
                        &mut fstats,
                    );
                    peak.merge_max(w.heap_stats());

                    let mut g = shared_ref.lock().expect("pool mutex");
                    match res {
                        Ok(meta) => {
                            g.ready_bytes += buf.len();
                            g.results.insert(
                                job.start_bit,
                                SlotResult::Block {
                                    end_bit: meta.end_bit,
                                    crc: meta.crc,
                                    buf,
                                },
                            );
                        }
                        Err(e) => {
                            buf.clear();
                            if g.free_bufs.len() < max_inflight {
                                g.free_bufs.push(buf);
                            }
                            g.results.insert(job.start_bit, SlotResult::Failed(e));
                        }
                    }
                    cv_d.notify_one();
                }
            }));
        }

        let main_res: Result<(), ErrorKind> = (|| {
            let mut pos = 0usize;
            let mut hits_buf: Vec<SafeHit> = Vec::new();
            let mut pending_hits: VecDeque<SafeHit> = VecDeque::new();
            let mut dispatched: HashSet<u64> = HashSet::new();

            while pos < data.len() {
                let level = parse_stream_header(data, pos)?;
                total_stats.streams += 1;
                let stream_start_bit = ((pos + 4) as u64) * 8;
                let mut expected_bit = stream_start_bit;
                let mut combined = 0u32;
                let mut scan_byte = pos + 4;
                let mut scan_eof = false;
                pending_hits.clear();
                dispatched.clear();

                // Always enqueue the first real block (or detect empty stream) immediately.
                loop {
                    let first_magic = read_u64_at_bit(data, expected_bit, 48)?;
                    if first_magic == END_MAGIC {
                        let stored = read_u64_at_bit(data, expected_bit + 48, 32)? as u32;
                        if stored != combined {
                            return Err(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            });
                        }
                        pos = (expected_bit + 80).div_ceil(8) as usize;
                        break;
                    }

                    // Ensure expected_bit is dispatched.
                    {
                        let mut g = shared.lock().expect("pool mutex");
                        if !dispatched.contains(&expected_bit) {
                            dispatched.insert(expected_bit);
                            g.queue.push_back(Job {
                                start_bit: expected_bit,
                                level,
                            });
                            g.in_flight += 1;
                            cv_work.notify_one();
                        }
                    }

                    // Demand-driven lookahead SWAR scan bounded by max_inflight and READY_BYTES_CAP.
                    loop {
                        let room = {
                            let g = shared.lock().expect("pool mutex");
                            g.in_flight < max_inflight && g.ready_bytes < READY_BYTES_CAP
                        };
                        if !room {
                            break;
                        }
                        while pending_hits.is_empty() && !scan_eof {
                            if scan_byte >= data.len() {
                                scan_eof = true;
                                break;
                            }
                            let win_end = (scan_byte + SCAN_WINDOW_BYTES).min(data.len());
                            hits_buf.clear();
                            find_range(
                                FinderVariant::Chunks32Nospill8K,
                                data,
                                scan_byte,
                                win_end,
                                &mut hits_buf,
                            );
                            for &h in &hits_buf {
                                if h.bit >= expected_bit {
                                    pending_hits.push_back(h);
                                }
                            }
                            if win_end == data.len() {
                                scan_eof = true;
                            } else {
                                scan_byte = win_end.saturating_sub(6);
                            }
                        }
                        let Some(h) = pending_hits.pop_front() else {
                            break;
                        };
                        if h.kind == SafeKind::End {
                            // Stop lookahead at stream end; keep remaining hits for next stream if needed.
                            scan_eof = true;
                            break;
                        }
                        if h.bit <= expected_bit || dispatched.contains(&h.bit) {
                            continue;
                        }
                        let mut g = shared.lock().expect("pool mutex");
                        dispatched.insert(h.bit);
                        g.queue.push_back(Job {
                            start_bit: h.bit,
                            level,
                        });
                        g.in_flight += 1;
                        cv_work.notify_one();
                    }

                    // Wait for expected_bit result and consume in-order.
                    let slot_res = {
                        let mut g = shared.lock().expect("pool mutex");
                        loop {
                            if let Some(r) = g.results.remove(&expected_bit) {
                                g.in_flight = g.in_flight.saturating_sub(1);
                                break r;
                            }
                            g = cv_done.wait(g).expect("cv_done");
                        }
                    };

                    match slot_res {
                        SlotResult::Block {
                            end_bit,
                            crc,
                            mut buf,
                        } => {
                            out.extend_from_slice(&buf);
                            let released_len = buf.len();
                            {
                                let mut g = shared.lock().expect("pool mutex");
                                g.ready_bytes = g.ready_bytes.saturating_sub(released_len);
                                if !skip_clear {
                                    buf.clear();
                                }
                                if g.free_bufs.len() < max_inflight {
                                    g.free_bufs.push(buf);
                                }
                                // Drop stale speculative false-magic results that fell strictly inside [expected_bit, end_bit).
                                let stale_keys: Vec<u64> = g
                                    .results
                                    .keys()
                                    .copied()
                                    .filter(|&k| k > expected_bit && k < end_bit)
                                    .collect();
                                for k in stale_keys {
                                    if let Some(SlotResult::Block { mut buf, .. }) =
                                        g.results.remove(&k)
                                    {
                                        g.ready_bytes = g.ready_bytes.saturating_sub(buf.len());
                                        if !skip_clear {
                                            buf.clear();
                                        }
                                        if g.free_bufs.len() < max_inflight {
                                            g.free_bufs.push(buf);
                                        }
                                    }
                                    g.in_flight = g.in_flight.saturating_sub(1);
                                    total_stats.false_magics_rejected += 1;
                                }
                            }
                            combined = combined.rotate_left(1) ^ crc;
                            total_stats.real_blocks += 1;
                            expected_bit = end_bit;
                        }
                        SlotResult::Failed(e) => {
                            return Err(e);
                        }
                    }
                }

                // Drain any remaining speculative jobs from this stream before advancing to next stream.
                let mut g = shared.lock().expect("pool mutex");
                g.queue.clear();
                let drained: Vec<_> = g.results.drain().collect();
                for (_, r) in drained {
                    if let SlotResult::Block { mut buf, .. } = r {
                        g.ready_bytes = g.ready_bytes.saturating_sub(buf.len());
                        if !skip_clear {
                            buf.clear();
                        }
                        if g.free_bufs.len() < max_inflight {
                            g.free_bufs.push(buf);
                        }
                    }
                    total_stats.false_magics_rejected += 1;
                }
                g.in_flight = 0;
            }
            Ok(())
        })();

        {
            let mut g = shared.lock().expect("pool mutex");
            if let Err(ref e) = main_res {
                g.fatal = Some(e.clone());
            }
            g.closed = true;
            g.queue.clear();
            cv_work.notify_all();
        }
        for h in handles {
            let _ = h.join();
        }
        main_res
    })?;

    for (r, f, p) in worker_stats.into_inner().expect("ws") {
        total_stats.merge_routes(&r);
        total_stats.merge_frontend(&f);
        total_stats.peak_heap.merge_max(p);
    }

    Ok(total_stats)
}
