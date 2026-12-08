#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines comparing:
//! - `C2_2391_defoutq` (`BuildMode::Slot4OutqDeferred`): matched #2391 Forward `Slot4 OutQ16`
//!   with deferred `out.resize` (Non-Open blocks never touch `out`)
//! - `V1_SeqDirect`, `V2_SeqL1Buf`, `V3_Radix16`, `V3b_Radix16_CL64`: Zero-`OutQ16` Forward
//!   construction into exact `#2391 V2` (`A=32/adaptive, K=12, Dual2Inl/InlLong`) walk,
//!   never touching `out` until final RLE1+CRC32 emission.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::open_core::{self, BuildMode, HeapBreakdown, OpenConfig, PreparedOpenBlock};
use crate::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
    StreamPartsKind,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub routes: RouteStats,
    pub peak_heap: HeapBreakdown,
    pub census: open_core::A6bCensus,
    pub open_blocks: u64,
    pub wide_blocks: u64,
    pub total_words: u64,
    pub max_words: usize,
}

impl PipelineStats {
    pub(crate) fn merge_routes(&mut self, r: &RouteStats) {
        self.routes.blocks_open_streamed += r.blocks_open_streamed;
        self.routes.blocks_open_maxruns += r.blocks_open_maxruns;
        self.routes.blocks_col_initial += r.blocks_col_initial;
        self.routes.blocks_col_early_bailout += r.blocks_col_early_bailout;
        self.routes.blocks_sparse_segmented += r.blocks_sparse_segmented;
        self.routes.blocks_chimeric_zero_replay += r.blocks_chimeric_zero_replay;
        self.routes.blocks_chimeric_replay += r.blocks_chimeric_replay;
    }
}

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

pub struct FusedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    col_fallback: V2MaximalSink,
    open: open_core::Kernel,
    seg: Segmented,
    kernels: Kernels,
}

impl Default for FusedWorker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            open: open_core::Kernel::default(),
            seg: Segmented::default(),
            kernels: Kernels::detect(),
        }
    }
}

impl FusedWorker {
    pub fn heap_breakdown(&self) -> HeapBreakdown {
        self.open.heap_breakdown(0)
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
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let (meta, finished, bailed_early, started_col) = {
            let parts = if cfg.build.is_zero_outq() {
                StreamPartsKind::ZeroOutq(self.open.zero_outq_parts())
            } else if cfg.build.is_private_hot_outq() {
                StreamPartsKind::DeferredSlot4(self.open.deferred_private_outq_parts(bound))
            } else {
                StreamPartsKind::DeferredSlot4(self.open.deferred_stream_parts(out, bound))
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
            StreamFinished::Slot4Done(done) => {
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
            StreamFinished::ZeroOutqDone(done) => {
                let ns = done.ns;
                let total_pos = done.total_pos as usize;
                match self.open.finish_zero_outq_rle_crc(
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
                        // Zero-Huffman-replay O(pos) linear reconstruction for SeqTape!
                        if !cfg.build.uses_radix16()
                            && total_pos == n
                            && self.open.reconstruct_ll_from_seq_tape(
                                ns,
                                n,
                                &mut self.v2.ll,
                                &mut self.v2.counts,
                            )
                        {
                            routes.blocks_chimeric_zero_replay += 1;
                            self.finish_column_into_out(meta.orig_ptr, out)?;
                        } else {
                            routes.blocks_chimeric_replay += 1;
                            self.cold_chimeric_fallback(
                                data,
                                start_bit,
                                level,
                                meta.orig_ptr,
                                out,
                            )?;
                        }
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
                self.finish_column_into_out(meta.orig_ptr, out)?;
            }
            StreamFinished::MaxRunsReady => {
                let opened_crc =
                    if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some() {
                        if cfg.build.is_zero_outq() {
                            self.open.run_from_maxruns_zero_outq_rle_crc(
                                &self.v2.maximal,
                                self.v2.injective,
                                self.v2.cap_127_recs,
                                n,
                                meta.orig_ptr,
                                cfg,
                                out,
                                self.kernels,
                            )?
                        } else if cfg.build.is_private_hot_outq() {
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
                    self.finish_column_into_out(meta.orig_ptr, out)?;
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
    fn finish_column_into_out(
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
        let item = read_item_fused(
            data,
            start_bit,
            level,
            &mut self.scan,
            &mut self.col_fallback,
        )?;
        if !matches!(item, FusedItem::Block(_)) {
            return Err(ErrorKind::BadBlockMagic);
        }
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

    /// Snapshot Open block `edges` after `Pass1 + Induced + Wire` for bit-exact equivalence checks.
    pub fn prepare_block_edges(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
    ) -> Result<(DecodedMeta, Option<PreparedOpenBlock>), ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let (meta, finished) = {
            let parts = if cfg.build.is_zero_outq() {
                StreamPartsKind::ZeroOutq(self.open.zero_outq_parts())
            } else if cfg.build.is_private_hot_outq() {
                StreamPartsKind::DeferredSlot4(self.open.deferred_private_outq_parts(bound))
            } else {
                StreamPartsKind::DeferredSlot4(self.open.deferred_stream_parts(out, bound))
            };
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            (meta, sink.finish())
        };
        let n = self.v2.total_rows;
        let dm = DecodedMeta {
            end_bit: meta.end_bit,
            crc: meta.crc,
        };
        if n == 0 || meta.orig_ptr as usize >= n {
            return Ok((dm, None));
        }
        let prep = match finished {
            StreamFinished::Slot4Done(done) => {
                if cfg.build.is_private_hot_outq() {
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
                        out,
                        meta.crc,
                    )
                }
            }
            StreamFinished::ZeroOutqDone(done) => self.open.prepare_zero_outq_block(
                done,
                n,
                meta.orig_ptr,
                self.v2.cap_127_recs,
                cfg,
                meta.crc,
            ),
            StreamFinished::ColumnReady | StreamFinished::MaxRunsReady => None,
        };
        Ok((dm, prep))
    }
}

pub fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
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
    Ok(u32::from(b - b'0'))
}

pub fn check_end_magic(
    data: &[u8],
    bit_pos: u64,
    combined_crc: u32,
) -> Result<Option<usize>, ErrorKind> {
    let mut br = Bits::at(data, bit_pos);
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

/// 1T sequential end-to-end decoder reusing a single output buffer.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stream_level = parse_stream_header(data, 0)?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut fw = FusedWorker::default();
    let mut buf = Vec::new();
    let mut stats = PipelineStats {
        streams: 1,
        ..PipelineStats::default()
    };

    loop {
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
    }

    stats.peak_heap = fw.heap_breakdown();
    stats.census = fw.open.census;
    stats.open_blocks = fw.open.open_blocks;
    stats.wide_blocks = fw.open.wide_blocks;
    stats.total_words = fw.open.total_words;
    stats.max_words = fw.open.max_words;
    Ok(stats)
}

/// 1T cold-16-slot output-ring stress decoder: rotates across 16 distinct 1 MiB output buffers
/// (simulating 16 in-flight pool slots where `out` arrives cold from L3/DRAM on every block!).
pub fn decode_seq_cold16_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stream_level = parse_stream_header(data, 0)?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut fw = FusedWorker::default();
    let mut ring: Vec<Vec<u8>> = (0..16).map(|_| vec![0u8; 1024 * 1024]).collect();
    for b in &mut ring {
        b.clear();
    }
    let mut slot_idx = 0usize;
    let mut stats = PipelineStats {
        streams: 1,
        ..PipelineStats::default()
    };

    loop {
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
        let buf = &mut ring[slot_idx & 15];
        slot_idx += 1;
        let dm = fw.decode_block(data, cur_bit, stream_level, cfg, buf, &mut stats.routes)?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(buf);
        if !cfg.build.skips_slot_clear() {
            buf.clear();
        }
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    stats.peak_heap = fw.heap_breakdown();
    stats.census = fw.open.census;
    stats.open_blocks = fw.open.open_blocks;
    stats.wide_blocks = fw.open.wide_blocks;
    stats.total_words = fw.open.total_words;
    stats.max_words = fw.open.max_words;
    Ok(stats)
}

/// Verify bit-for-bit identical Forward `edges`, `spelling`, `inline16`, `lens`, `mark`, `bits`
/// across all Zero-`OutQ16` build modes against `Slot4OutqDeferred` on every Open block in `data`.
pub fn verify_edges_exact(data: &[u8]) -> Result<usize, String> {
    let cm = open_core::CycleWalkMode::COMP_A32_K12_DUAL2INL;
    let base_cfg = OpenConfig::with_cycle_walk(cm, BuildMode::Slot4OutqDeferred);
    let modes = [
        BuildMode::SeqDirect,
        BuildMode::SeqL1Buf,
        BuildMode::Radix16,
        BuildMode::Radix16Cl64,
        BuildMode::SeqB4,
        BuildMode::SeqB8,
        BuildMode::SeqB16,
        BuildMode::Radix16B8,
        BuildMode::PrivateHotOutq,
    ];
    let mut base_fw = FusedWorker::default();
    let mut test_fws: Vec<FusedWorker> = modes.iter().map(|_| FusedWorker::default()).collect();
    let mut base_out = Vec::new();
    let mut test_out = Vec::new();

    let mut stream_level = parse_stream_header(data, 0).map_err(|e| format!("{e:?}"))?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut checked_open = 0usize;
    let mut blk_idx = 0usize;

    loop {
        if let Some(byte_pos) =
            check_end_magic(data, cur_bit, combined_crc).map_err(|e| format!("{e:?}"))?
        {
            if byte_pos >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, byte_pos).map_err(|e| format!("{e:?}"))?;
            cur_bit = ((byte_pos as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }
        let (dm, base_prep) = base_fw
            .prepare_block_edges(data, cur_bit, stream_level, base_cfg, &mut base_out)
            .map_err(|e| format!("block {blk_idx} base err: {e:?}"))?;
        if let Some(bp) = base_prep {
            checked_open += 1;
            for (mi, &bm) in modes.iter().enumerate() {
                let cfg = OpenConfig::with_cycle_walk(cm, bm);
                let (_, tp_opt) = test_fws[mi]
                    .prepare_block_edges(data, cur_bit, stream_level, cfg, &mut test_out)
                    .map_err(|e| format!("block {blk_idx} {:?} err: {e:?}", bm))?;
                let tp = tp_opt.ok_or_else(|| format!("block {blk_idx} {:?} returned None", bm))?;
                if tp.edges != bp.edges {
                    let first_diff = tp.edges.iter().zip(&bp.edges).position(|(a, b)| a != b);
                    return Err(format!(
                        "block {blk_idx} {:?} edges mismatch (len {} vs {}, first diff {:?})",
                        bm,
                        tp.edges.len(),
                        bp.edges.len(),
                        first_diff
                    ));
                }
                if tp.mark != bp.mark
                    || tp.bits != bp.bits
                    || tp.inline16 != bp.inline16
                    || tp.lens != bp.lens
                    || tp.spelling != bp.spelling
                {
                    return Err(format!("block {blk_idx} {:?} metadata mismatch", bm));
                }
            }
        }
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        cur_bit = dm.end_bit;
        blk_idx += 1;
    }
    Ok(checked_open)
}

struct CompletedBlock {
    level: u32,
    res: Result<DecodedMeta, ErrorKind>,
    buf: Vec<u8>,
}

struct SharedState {
    jobs: VecDeque<(u64, u32)>,
    inflight: HashSet<u64>,
    done: HashMap<u64, CompletedBlock>,
    free_bufs: Vec<Vec<u8>>,
    live_slots: usize,
    scanned_up_to_bit: u64,
    scan_done: bool,
    workers_done: usize,
    aborted: bool,
}

/// Overlapping zero-handover streaming parallel decoder (matched to `#2391`'s `pool.rs`).
pub fn decode_overlapping_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;
    let n_threads = threads.max(1);
    if n_threads == 1 {
        return decode_seq_sink(data, cfg, sink);
    }

    let max_inflight = (n_threads * 4).max(8);
    let total_bits = (data.len() as u64).saturating_mul(8);
    let shared = Mutex::new(SharedState {
        jobs: VecDeque::with_capacity(max_inflight),
        inflight: HashSet::with_capacity(max_inflight * 2),
        done: HashMap::with_capacity(max_inflight * 2),
        free_bufs: Vec::with_capacity(max_inflight),
        live_slots: 0,
        scanned_up_to_bit: 0,
        scan_done: false,
        workers_done: 0,
        aborted: false,
    });
    let cv_job = Condvar::new();
    let cv_space = Condvar::new();
    let cv_done = Condvar::new();

    let mut stats = PipelineStats {
        streams: 1,
        ..PipelineStats::default()
    };
    let mut thread_routes = vec![RouteStats::default(); n_threads];
    let mut worker_heaps = vec![HeapBreakdown::default(); n_threads];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    let _t0 = Instant::now();
    std::thread::scope(|scope| {
        let shared_ref = &shared;
        let cv_job_ref = &cv_job;
        let cv_space_ref = &cv_space;
        let cv_done_ref = &cv_done;

        scope.spawn(move || {
            let mut cur_level = init_level;
            let mut next_stream_starts: Vec<(u64, u32)> = Vec::new();
            let mut si = 0usize;
            let mut chunk_hits: Vec<SafeHit> = Vec::with_capacity(64);
            let aligned_len = (data.len() + 3) & !3;
            let mut byte_pos = 0usize;
            let mut last_enqueued_bit = 0u64;

            while byte_pos < aligned_len {
                let byte_end = (byte_pos + SCAN_WINDOW_BYTES).min(aligned_len);
                chunk_hits.clear();
                find_range(
                    FinderVariant::Chunks32Nospill8K,
                    data,
                    byte_pos,
                    byte_end,
                    &mut chunk_hits,
                );
                chunk_hits.sort_unstable_by_key(|h| h.bit);

                for h in &chunk_hits {
                    if h.kind == SafeKind::End {
                        let after_crc_bit = h.bit + 48 + 32;
                        let next_byte = after_crc_bit.div_ceil(8) as usize;
                        if next_byte + 4 <= data.len()
                            && &data[next_byte..next_byte + 3] == b"BZh"
                            && (b'1'..=b'9').contains(&data[next_byte + 3])
                        {
                            let lvl = (data[next_byte + 3] - b'0') as u32;
                            let sb = (next_byte as u64) * 8;
                            if next_stream_starts.last().map(|x| x.0) != Some(sb) {
                                next_stream_starts.push((sb, lvl));
                            }
                        }
                    }
                }

                let mut pushed_any = false;
                for h in &chunk_hits {
                    if h.kind != SafeKind::Block || h.bit < 32 {
                        continue;
                    }
                    if h.bit <= last_enqueued_bit && last_enqueued_bit != 0 {
                        continue;
                    }
                    while si < next_stream_starts.len() && next_stream_starts[si].0 + 32 <= h.bit {
                        cur_level = next_stream_starts[si].1;
                        si += 1;
                    }
                    let mut st = shared_ref.lock().unwrap();
                    while st.live_slots >= max_inflight && !st.aborted {
                        st = cv_space_ref.wait(st).unwrap();
                    }
                    if st.aborted {
                        return;
                    }
                    st.jobs.push_back((h.bit, cur_level));
                    st.inflight.insert(h.bit);
                    st.live_slots += 1;
                    st.scanned_up_to_bit = h.bit + 1;
                    last_enqueued_bit = h.bit;
                    pushed_any = true;
                    cv_job_ref.notify_one();
                }

                {
                    let mut st = shared_ref.lock().unwrap();
                    if st.aborted {
                        return;
                    }
                    let safe_bit = (byte_end.saturating_sub(8) as u64) * 8;
                    if safe_bit > st.scanned_up_to_bit {
                        st.scanned_up_to_bit = safe_bit;
                    }
                    if pushed_any {
                        cv_job_ref.notify_all();
                    }
                    cv_done_ref.notify_one();
                }
                byte_pos = byte_end;
            }

            let mut st = shared_ref.lock().unwrap();
            st.scanned_up_to_bit = total_bits + 1;
            st.scan_done = true;
            cv_job_ref.notify_all();
            cv_done_ref.notify_all();
        });

        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            scope.spawn(move || {
                let mut fw = FusedWorker::default();
                loop {
                    let (sb, lvl, mut buf) = {
                        let mut st = shared_ref.lock().unwrap();
                        loop {
                            if st.aborted {
                                st.workers_done += 1;
                                cv_done_ref.notify_all();
                                return;
                            }
                            if let Some(job) = st.jobs.pop_front() {
                                let buf = st.free_bufs.pop().unwrap_or_default();
                                break (job.0, job.1, buf);
                            }
                            if st.scan_done {
                                st.workers_done += 1;
                                *heap_slot = fw.heap_breakdown();
                                cv_done_ref.notify_all();
                                return;
                            }
                            st = cv_job_ref.wait(st).unwrap();
                        }
                    };
                    let res = fw.decode_block(data, sb, lvl, cfg, &mut buf, rt);
                    let mut st = shared_ref.lock().unwrap();
                    st.inflight.remove(&sb);
                    if st.aborted {
                        st.workers_done += 1;
                        cv_done_ref.notify_all();
                        return;
                    }
                    st.done.insert(
                        sb,
                        CompletedBlock {
                            level: lvl,
                            res,
                            buf,
                        },
                    );
                    cv_done_ref.notify_one();
                }
            });
        }

        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_fw = FusedWorker::default();
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                let maybe_slot: Option<CompletedBlock> = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        if !st.done.is_empty() {
                            let stale: Vec<u64> =
                                st.done.keys().copied().filter(|&b| b < cur_bit).collect();
                            if !stale.is_empty() {
                                for k in stale {
                                    if let Some(mut old) = st.done.remove(&k) {
                                        old.buf.clear();
                                        st.free_bufs.push(old.buf);
                                        st.live_slots = st.live_slots.saturating_sub(1);
                                        stats.false_magics_rejected += 1;
                                    }
                                }
                                cv_space_ref.notify_all();
                            }
                        }
                        if let Some(slot) = st.done.remove(&cur_bit) {
                            break Some(slot);
                        }
                        if (st.scanned_up_to_bit > cur_bit || st.scan_done)
                            && !st.inflight.contains(&cur_bit)
                        {
                            break None;
                        }
                        if st.workers_done == n_threads && st.jobs.is_empty() && st.scan_done {
                            break None;
                        }
                        st = cv_done_ref.wait(st).unwrap();
                    }
                };

                if let Some(mut slot) = maybe_slot {
                    if slot.level == stream_level {
                        match slot.res {
                            Ok(dm) => {
                                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                                sink(&slot.buf);
                                stats.real_blocks += 1;
                                cur_bit = dm.end_bit;
                                if !cfg.build.skips_slot_clear() {
                                    slot.buf.clear();
                                }
                                let mut st = shared_ref.lock().unwrap();
                                st.free_bufs.push(slot.buf);
                                st.live_slots = st.live_slots.saturating_sub(1);
                                cv_space_ref.notify_all();
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                cv_space_ref.notify_all();
                                return Err(e);
                            }
                        }
                    } else {
                        if !cfg.build.skips_slot_clear() {
                            slot.buf.clear();
                        }
                        let mut st = shared_ref.lock().unwrap();
                        st.free_bufs.push(slot.buf);
                        st.live_slots = st.live_slots.saturating_sub(1);
                        cv_space_ref.notify_all();
                    }
                }

                match check_end_magic(data, cur_bit, combined_crc) {
                    Ok(Some(byte_pos)) => {
                        if byte_pos >= data.len() {
                            break;
                        }
                        match parse_stream_header(data, byte_pos) {
                            Ok(lvl) => {
                                stream_level = lvl;
                                stats.streams += 1;
                                cur_bit = ((byte_pos as u64) + 4) * 8;
                                combined_crc = 0;
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                cv_space_ref.notify_all();
                                return Err(e);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(e);
                    }
                }

                match fallback_fw.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    cfg,
                    &mut fallback_buf,
                    &mut stats.routes,
                ) {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&fallback_buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                    }
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(e);
                    }
                }
            }
            let mut st = shared_ref.lock().unwrap();
            st.aborted = true;
            cv_job_ref.notify_all();
            cv_space_ref.notify_all();
            Ok(())
        })();
    });

    commit_result?;
    for r in &thread_routes {
        stats.merge_routes(r);
    }
    if let Some(h) = worker_heaps.first() {
        stats.peak_heap = *h;
    }
    Ok(stats)
}
