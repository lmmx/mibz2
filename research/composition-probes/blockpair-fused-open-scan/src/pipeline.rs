#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines for `decoder-composition--blockpair-fused-open-scan`:
//! - `Arm::A1StreamFix`: 1-lane `fused_huff` + zero-rescan `Slot4` + direct-Column `text` bailout
//!   + `OverlaidAos6` + `Walk4`.
//! - `Arm::A2BpU32Stream`: L1d-table-gated (`used_tables_a + used_tables_b <= l1_gate`) block-pair
//!   2-lane interleaved safe K=3 `u32` Huffman streaming directly into dual `StreamOpenSinkFast`s.
//! - `Arm::A3BpHybridU16`: `A2` + `!multi` compact `2 KiB` `u16` uniform-table 2-lane/1-lane fast path.
//! - `Arm::A4BpU8Staged`: L2-residency control — same L1d-gated 2-lane interleaved Huffman (`u32` K=3 + `!multi` `u16`) staging into compact `u8` `SymBufU8`, then feeding a single `OpenCore` kernel sequentially (`1.00x` persistent Open heap, zero dual-`OutQ16` L2 contention).

use crate::huff_pair::{
    drive_pair_u16_safe, drive_pair_u32_safe, DecodedBlockEnd, LaneScratch, ParsedHeader, SymBufU8,
};
use crate::open_core::{self, EndpointMode, HeapBreakdown, OpenConfig, WalkMode};
use crate::stream_fix::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSinkFast,
};
use fused_scan_mtf::fused_huff::{read_item_fused, ChunkSink, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use fused_scan_mtf::magic::{find_magics, MagicKind};
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{find_all as find_all_safe, FinderVariant};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicFinder {
    SafeF4,
    Avx2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    A1StreamFix,
    A2BpU32Stream,
    A3BpHybridU16,
    A4BpU8Staged,
}

impl Arm {
    pub fn name(self) -> &'static str {
        match self {
            Arm::A1StreamFix => "A1_stream_fix",
            Arm::A2BpU32Stream => "A2_bp_u32_stream",
            Arm::A3BpHybridU16 => "A3_bp_hybrid_u16",
            Arm::A4BpU8Staged => "A4_bp_u8_staged",
        }
    }

    pub fn uses_blockpair(self) -> bool {
        !matches!(self, Arm::A1StreamFix)
    }

    pub fn enable_u16_uniform(self) -> bool {
        matches!(self, Arm::A3BpHybridU16 | Arm::A4BpU8Staged)
    }

    pub fn uses_u8_staging(self) -> bool {
        matches!(self, Arm::A4BpU8Staged)
    }
}

pub const OPEN_CFG_E2A: OpenConfig = OpenConfig {
    limit: 16,
    slot8: true,
    endpoint: EndpointMode::OverlaidAos6,
    walk: WalkMode::W4,
};

#[derive(Clone, Debug, Default)]
pub struct WorkerHeapReport {
    pub open_a: HeapBreakdown,
    pub open_b: HeapBreakdown,
    pub huff_lanes_bytes: usize,
    pub symbuf_bytes: usize,
    pub bwt_out_bytes: usize,
    pub v2_bytes: usize,
}

impl WorkerHeapReport {
    pub fn total_bytes(&self) -> usize {
        self.open_a.total()
            + self.open_b.total()
            + self.huff_lanes_bytes
            + self.symbuf_bytes
            + self.bwt_out_bytes
            + self.v2_bytes
    }
}

#[derive(Clone, Debug, Default)]
pub struct DecodeStats {
    pub real_blocks: usize,
    pub streams: usize,
    pub pairs_u32: usize,
    pub pairs_u16: usize,
    pub solo_gated: usize,
    pub solo_unpaired: usize,
    pub false_magics_rejected: usize,
    pub sum_used_tables: usize,
    pub blocks_all_single: usize,
    pub routes: RouteStats,
    pub heap: WorkerHeapReport,
}

impl DecodeStats {
    fn merge(&mut self, other: &DecodeStats) {
        self.real_blocks += other.real_blocks;
        self.pairs_u32 += other.pairs_u32;
        self.pairs_u16 += other.pairs_u16;
        self.solo_gated += other.solo_gated;
        self.solo_unpaired += other.solo_unpaired;
        self.false_magics_rejected += other.false_magics_rejected;
        self.sum_used_tables += other.sum_used_tables;
        self.blocks_all_single += other.blocks_all_single;
        self.routes.blocks_open_streamed += other.routes.blocks_open_streamed;
        self.routes.blocks_open_maxruns += other.routes.blocks_open_maxruns;
        self.routes.blocks_col_initial += other.routes.blocks_col_initial;
        self.routes.blocks_col_early_bailout += other.routes.blocks_col_early_bailout;
        self.routes.blocks_sparse_segmented += other.routes.blocks_sparse_segmented;
        self.routes.blocks_chimeric_fallback += other.routes.blocks_chimeric_fallback;
        if other.heap.total_bytes() > self.heap.total_bytes() {
            self.heap = other.heap.clone();
        }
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
    let level_b = data[byte_pos + 3];
    if !b"123456789".contains(&level_b) {
        return Err(err);
    }
    Ok((level_b - b'0') as u32)
}

fn discover_block_magics(data: &[u8], finder: MagicFinder) -> Vec<u64> {
    let mut blocks = Vec::new();
    match finder {
        MagicFinder::SafeF4 => {
            for h in find_all_safe(FinderVariant::Chunks32Nospill8K, data) {
                if matches!(h.kind, parallel_bitstream_scan::finder::MagicKind::Block) {
                    blocks.push(h.bit);
                }
            }
        }
        MagicFinder::Avx2 => {
            for h in find_magics(data) {
                if h.kind == MagicKind::Block {
                    blocks.push(h.bit);
                }
            }
        }
    }
    blocks
}

fn discover_all_magics(data: &[u8], finder: MagicFinder) -> (Vec<u64>, Vec<u64>) {
    let mut blocks = Vec::new();
    let mut ends = Vec::new();
    match finder {
        MagicFinder::SafeF4 => {
            for h in find_all_safe(FinderVariant::Chunks32Nospill8K, data) {
                match h.kind {
                    parallel_bitstream_scan::finder::MagicKind::Block => blocks.push(h.bit),
                    parallel_bitstream_scan::finder::MagicKind::End => ends.push(h.bit),
                }
            }
        }
        MagicFinder::Avx2 => {
            for h in find_magics(data) {
                match h.kind {
                    MagicKind::Block => blocks.push(h.bit),
                    MagicKind::End => ends.push(h.bit),
                }
            }
        }
    }
    (blocks, ends)
}

pub struct PairWorker {
    scan_solo: FusedScanScratch,
    lane_a: LaneScratch,
    lane_b: LaneScratch,
    sym_a: SymBufU8,
    sym_b: SymBufU8,
    v2_a: V2MaximalSink,
    v2_b: V2MaximalSink,
    col_fallback: V2MaximalSink,
    open_a: open_core::Kernel,
    open_b: open_core::Kernel,
    seg: Segmented,
    bwt_out_a: Vec<u8>,
    bwt_out_b: Vec<u8>,
    kernels: Kernels,
}

impl Default for PairWorker {
    fn default() -> Self {
        Self {
            scan_solo: FusedScanScratch::default(),
            lane_a: LaneScratch::default(),
            lane_b: LaneScratch::default(),
            sym_a: SymBufU8::default(),
            sym_b: SymBufU8::default(),
            v2_a: V2MaximalSink::new(RouteMode::Adaptive),
            v2_b: V2MaximalSink::new(RouteMode::Adaptive),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            open_a: open_core::Kernel::default(),
            open_b: open_core::Kernel::default(),
            seg: Segmented::default(),
            bwt_out_a: Vec::new(),
            bwt_out_b: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl PairWorker {
    pub fn heap_report(&self, arm: Arm) -> WorkerHeapReport {
        let huff_lanes_bytes = if arm.uses_blockpair() {
            self.lane_a.heap_bytes() + self.lane_b.heap_bytes()
        } else {
            std::mem::size_of::<FusedScanScratch>()
        };
        let symbuf_bytes = if arm.uses_u8_staging() {
            self.sym_a.heap_bytes() + self.sym_b.heap_bytes()
        } else {
            0
        };
        let v2_bytes = self.v2_a.maximal.capacity() * 4
            + self.v2_a.ll.capacity()
            + self.v2_b.maximal.capacity() * 4
            + self.v2_b.ll.capacity()
            + self.col_fallback.ll.capacity();
        WorkerHeapReport {
            open_a: self.open_a.heap_breakdown(),
            open_b: self.open_b.heap_breakdown(),
            huff_lanes_bytes,
            symbuf_bytes,
            bwt_out_bytes: self.bwt_out_a.capacity() + self.bwt_out_b.capacity(),
            v2_bytes,
        }
    }

    #[inline]
    fn finish_column_into_out(
        seg: &mut Segmented,
        ll: &mut Vec<u8>,
        counts: &[u32; 256],
        orig_ptr: u32,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<(), ErrorKind> {
        if seg.invert_in_place(ll, counts, orig_ptr) {
            rle::unrle(ll, out, kernels)
        } else {
            bwt_out.clear();
            seg.invert(ll, counts, orig_ptr, bwt_out);
            rle::unrle(bwt_out, out, kernels)
        }
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn cold_chimeric_fallback(
        scan_solo: &mut FusedScanScratch,
        col_fallback: &mut V2MaximalSink,
        seg: &mut Segmented,
        bwt_out: &mut Vec<u8>,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<(), ErrorKind> {
        let _ = read_item_fused(data, start_bit, level, scan_solo, col_fallback)?;
        Self::finish_column_into_out(
            seg,
            &mut col_fallback.ll,
            &col_fallback.counts,
            orig_ptr,
            bwt_out,
            out,
            kernels,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_stream_block(
        v2: &mut V2MaximalSink,
        open: &mut open_core::Kernel,
        bwt_out: &mut Vec<u8>,
        seg: &mut Segmented,
        scan_solo: &mut FusedScanScratch,
        col_fallback: &mut V2MaximalSink,
        kernels: Kernels,
        finished: StreamFinished,
        bailed_early: bool,
        started_col: bool,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        stored_crc: u32,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<(), ErrorKind> {
        let n = v2.total_rows;
        out.clear();
        if n == 0 {
            let actual = crc::crc32(&[], kernels);
            if actual != stored_crc {
                return Err(ErrorKind::BlockCrc {
                    stored: stored_crc,
                    computed: actual,
                });
            }
            return Ok(());
        }
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        match finished {
            StreamFinished::OpenPassDone(done) => {
                if open.finish_stream(done, n, orig_ptr, v2.cap_127_recs, OPEN_CFG_E2A, bwt_out) {
                    routes.blocks_open_streamed += 1;
                    rle::unrle(bwt_out, out, kernels)?;
                } else {
                    routes.blocks_chimeric_fallback += 1;
                    Self::cold_chimeric_fallback(
                        scan_solo,
                        col_fallback,
                        seg,
                        bwt_out,
                        data,
                        start_bit,
                        level,
                        orig_ptr,
                        out,
                        kernels,
                    )?;
                }
            }
            StreamFinished::ColumnReady => {
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                Self::finish_column_into_out(
                    seg, &mut v2.ll, &v2.counts, orig_ptr, bwt_out, out, kernels,
                )?;
            }
            StreamFinished::MaxRunsReady => {
                let opened = open_cap(v2.cap_127_recs, n, orig_ptr, OPEN_CFG_E2A.limit).is_some()
                    && open.run_from_maxruns(
                        &v2.maximal,
                        v2.injective,
                        v2.cap_127_recs,
                        n,
                        orig_ptr,
                        OPEN_CFG_E2A,
                        bwt_out,
                    );
                if opened {
                    routes.blocks_open_maxruns += 1;
                    rle::unrle(bwt_out, out, kernels)?;
                } else {
                    if bailed_early {
                        routes.blocks_col_early_bailout += 1;
                    } else {
                        routes.blocks_sparse_segmented += 1;
                    }
                    expand_maxruns_to_ll(&v2.maximal, n, &mut v2.ll);
                    Self::finish_column_into_out(
                        seg, &mut v2.ll, &v2.counts, orig_ptr, bwt_out, out, kernels,
                    )?;
                }
            }
        }

        let actual = crc::crc32(out, kernels);
        if actual != stored_crc {
            return Err(ErrorKind::BlockCrc {
                stored: stored_crc,
                computed: actual,
            });
        }
        Ok(())
    }

    /// Decode a single block via `A1_stream_fix` (1-lane `fused_huff` + `StreamOpenSinkFast`).
    pub fn decode_one_a1(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<FusedItem, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let (item, finished, bailed_early, started_col) = {
            let parts = self.open_a.stream_parts(&mut self.bwt_out_a, bound);
            let mut sink = StreamOpenSinkFast::new(&mut self.v2_a, parts, peek_p, OPEN_CFG_E2A);
            let item = read_item_fused(data, start_bit, level, &mut self.scan_solo, &mut sink)?;
            let bailed = sink.bailed_early;
            let started = sink.started_column;
            let fin = sink.finish();
            (item, fin, bailed, started)
        };
        let meta = match item {
            FusedItem::End { .. } => return Ok(item),
            FusedItem::Block(m) => m,
        };
        Self::finalize_stream_block(
            &mut self.v2_a,
            &mut self.open_a,
            &mut self.bwt_out_a,
            &mut self.seg,
            &mut self.scan_solo,
            &mut self.col_fallback,
            self.kernels,
            finished,
            bailed_early,
            started_col,
            data,
            start_bit,
            level,
            meta.orig_ptr,
            meta.crc,
            out,
            routes,
        )?;
        Ok(FusedItem::Block(meta))
    }

    /// Replay a `SymBufU8` into the single `open_a` / `v2_a` kernel and finish BWT+RLE1+CRC.
    #[allow(clippy::too_many_arguments)]
    fn finish_u8_staged_block(
        sym: &SymBufU8,
        v2: &mut V2MaximalSink,
        open: &mut open_core::Kernel,
        bwt_out: &mut Vec<u8>,
        seg: &mut Segmented,
        scan_solo: &mut FusedScanScratch,
        col_fallback: &mut V2MaximalSink,
        kernels: Kernels,
        data: &[u8],
        start_bit: u64,
        level: u32,
        end: DecodedBlockEnd,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<(), ErrorKind> {
        let bound = 100_000 * level as usize;
        let (finished, bailed_early, started_col) = {
            let parts = open.stream_parts(bwt_out, bound);
            let mut sink = StreamOpenSinkFast::new(v2, parts, end.orig_ptr, OPEN_CFG_E2A);
            sym.replay_into(&mut sink)?;
            let bailed = sink.bailed_early;
            let started = sink.started_column;
            let fin = sink.finish();
            (fin, bailed, started)
        };
        Self::finalize_stream_block(
            v2,
            open,
            bwt_out,
            seg,
            scan_solo,
            col_fallback,
            kernels,
            finished,
            bailed_early,
            started_col,
            data,
            start_bit,
            level,
            end.orig_ptr,
            end.crc,
            out,
            routes,
        )
    }

    /// Decode a pair of candidate blocks `(start_a, cand_b)` under `A2`/`A3` (dual live
    /// `StreamOpenSinkFast`) or `A4` (`SymBufU8` staging + single live `OpenCore`).
    /// Returns `(end_a, optional_b_result)` where `optional_b_result` is `Some` iff `cand_b`
    /// matched `end_a` exactly and was decoded.
    #[allow(clippy::too_many_arguments)]
    pub fn decode_step_blockpair(
        &mut self,
        data: &[u8],
        start_a: u64,
        cand_b: Option<u64>,
        level: u32,
        arm: Arm,
        l1_gate: u8,
        out_a: &mut Vec<u8>,
        out_b: &mut Vec<u8>,
        stats: &mut DecodeStats,
    ) -> Result<StepOutcome, ErrorKind> {
        let enable_u16 = arm.enable_u16_uniform();
        let hdr_a = self.lane_a.parse_header(data, start_a, level, enable_u16)?;
        let ma = match hdr_a {
            ParsedHeader::End {
                combined_crc,
                end_bit,
            } => {
                return Ok(StepOutcome::End {
                    combined_crc,
                    end_bit,
                });
            }
            ParsedHeader::Block(m) => m,
        };
        stats.sum_used_tables += ma.used_tables as usize;
        if ma.all_single {
            stats.blocks_all_single += 1;
        }

        // Fast early gate: if lane A alone cannot possibly pair under l1_gate (e.g. 6-table multi
        // text where 6 + >=2 > 8 when l1_gate == 8), skip parsing candidate B completely!
        let can_try_pair =
            cand_b.is_some() && ((enable_u16 && ma.any_u16) || ma.used_tables + 2 <= l1_gate);

        let parsed_b = if can_try_pair {
            let sb = cand_b.unwrap();
            match self.lane_b.parse_header(data, sb, level, enable_u16) {
                Ok(ParsedHeader::Block(mb)) => Some((sb, mb)),
                _ => None,
            }
        } else {
            None
        };

        let pair_mode = match parsed_b {
            Some((_, mb)) if enable_u16 && ma.any_u16 && mb.any_u16 => PairMode::U16,
            Some((_, mb))
                if !ma.any_u16 && !mb.any_u16 && ma.used_tables + mb.used_tables <= l1_gate =>
            {
                PairMode::U32
            }
            _ => PairMode::Solo,
        };

        if pair_mode == PairMode::Solo {
            if cand_b.is_some() && (parsed_b.is_some() || !can_try_pair) {
                stats.solo_gated += 1;
            } else {
                stats.solo_unpaired += 1;
            }
            let bound = 100_000 * level as usize;
            let (end_a, finished, bailed, started) = {
                let parts = self.open_a.stream_parts(&mut self.bwt_out_a, bound);
                let mut sink =
                    StreamOpenSinkFast::new(&mut self.v2_a, parts, ma.orig_ptr, OPEN_CFG_E2A);
                sink.begin_block(&self.lane_a.seq_to_unseq, ma.n_in_use, ma.max_len, ma.n_sel);
                let end_a = self.lane_a.decode_solo(data, &mut sink)?;
                let bailed = sink.bailed_early;
                let started = sink.started_column;
                let fin = sink.finish();
                (end_a, fin, bailed, started)
            };
            Self::finalize_stream_block(
                &mut self.v2_a,
                &mut self.open_a,
                &mut self.bwt_out_a,
                &mut self.seg,
                &mut self.scan_solo,
                &mut self.col_fallback,
                self.kernels,
                finished,
                bailed,
                started,
                data,
                start_a,
                level,
                end_a.orig_ptr,
                end_a.crc,
                out_a,
                &mut stats.routes,
            )?;
            stats.real_blocks += 1;
            return Ok(StepOutcome::One { end_a });
        }

        let (start_b, mb) = parsed_b.unwrap();
        match pair_mode {
            PairMode::U16 => stats.pairs_u16 += 1,
            PairMode::U32 => stats.pairs_u32 += 1,
            PairMode::Solo => unreachable!(),
        }

        if arm.uses_u8_staging() {
            // A4: stage both lanes into compact u8 SymBufU8 during 2-lane Huffman, then finish
            // A and (if bit-chain matches) B sequentially through ONE OpenCore kernel.
            self.sym_a
                .begin_block(&self.lane_a.seq_to_unseq, ma.n_in_use, ma.max_len, ma.n_sel);
            self.sym_b
                .begin_block(&self.lane_b.seq_to_unseq, mb.n_in_use, mb.max_len, mb.n_sel);
            match pair_mode {
                PairMode::U16 => {
                    drive_pair_u16_safe(
                        &mut self.lane_a,
                        &mut self.lane_b,
                        data,
                        &mut self.sym_a,
                        &mut self.sym_b,
                    )?;
                }
                PairMode::U32 => {
                    drive_pair_u32_safe(
                        &mut self.lane_a,
                        &mut self.lane_b,
                        data,
                        &mut self.sym_a,
                        &mut self.sym_b,
                    )?;
                }
                PairMode::Solo => unreachable!(),
            }
            let end_a = self.lane_a.decode_solo(data, &mut self.sym_a)?;
            Self::finish_u8_staged_block(
                &self.sym_a,
                &mut self.v2_a,
                &mut self.open_a,
                &mut self.bwt_out_a,
                &mut self.seg,
                &mut self.scan_solo,
                &mut self.col_fallback,
                self.kernels,
                data,
                start_a,
                level,
                end_a,
                out_a,
                &mut stats.routes,
            )?;
            stats.real_blocks += 1;

            if end_a.end_bit != start_b {
                stats.false_magics_rejected += 1;
                return Ok(StepOutcome::One { end_a });
            }

            stats.sum_used_tables += mb.used_tables as usize;
            if mb.all_single {
                stats.blocks_all_single += 1;
            }
            if let Some(err) = self.lane_b.failed.take() {
                return Ok(StepOutcome::OneThenErr { end_a, err_b: err });
            }
            let end_b = match self.lane_b.decode_solo(data, &mut self.sym_b) {
                Ok(e) => e,
                Err(err) => return Ok(StepOutcome::OneThenErr { end_a, err_b: err }),
            };
            if let Err(err) = Self::finish_u8_staged_block(
                &self.sym_b,
                &mut self.v2_a,
                &mut self.open_a,
                &mut self.bwt_out_a,
                &mut self.seg,
                &mut self.scan_solo,
                &mut self.col_fallback,
                self.kernels,
                data,
                start_b,
                level,
                end_b,
                out_b,
                &mut stats.routes,
            ) {
                return Ok(StepOutcome::OneThenErr { end_a, err_b: err });
            }
            stats.real_blocks += 1;
            Ok(StepOutcome::Two { end_a, end_b })
        } else {
            // A2 / A3: stream BOTH lanes directly into dual StreamOpenSinkFast instances.
            let bound = 100_000 * level as usize;
            let (end_a, fin_a, bailed_a, started_a, b_res) = {
                let parts_a = self.open_a.stream_parts(&mut self.bwt_out_a, bound);
                let parts_b = self.open_b.stream_parts(&mut self.bwt_out_b, bound);
                let mut sink_a =
                    StreamOpenSinkFast::new(&mut self.v2_a, parts_a, ma.orig_ptr, OPEN_CFG_E2A);
                let mut sink_b =
                    StreamOpenSinkFast::new(&mut self.v2_b, parts_b, mb.orig_ptr, OPEN_CFG_E2A);
                sink_a.begin_block(&self.lane_a.seq_to_unseq, ma.n_in_use, ma.max_len, ma.n_sel);
                sink_b.begin_block(&self.lane_b.seq_to_unseq, mb.n_in_use, mb.max_len, mb.n_sel);

                match pair_mode {
                    PairMode::U16 => {
                        drive_pair_u16_safe(
                            &mut self.lane_a,
                            &mut self.lane_b,
                            data,
                            &mut sink_a,
                            &mut sink_b,
                        )?;
                    }
                    PairMode::U32 => {
                        drive_pair_u32_safe(
                            &mut self.lane_a,
                            &mut self.lane_b,
                            data,
                            &mut sink_a,
                            &mut sink_b,
                        )?;
                    }
                    PairMode::Solo => unreachable!(),
                }

                let end_a = self.lane_a.decode_solo(data, &mut sink_a)?;
                let bailed_a = sink_a.bailed_early;
                let started_a = sink_a.started_column;
                let fin_a = sink_a.finish();

                let b_res = if end_a.end_bit == start_b {
                    if let Some(err) = self.lane_b.failed.take() {
                        Some(Err(err))
                    } else {
                        match self.lane_b.decode_solo(data, &mut sink_b) {
                            Ok(end_b) => {
                                let bailed_b = sink_b.bailed_early;
                                let started_b = sink_b.started_column;
                                let fin_b = sink_b.finish();
                                Some(Ok((end_b, fin_b, bailed_b, started_b)))
                            }
                            Err(e) => Some(Err(e)),
                        }
                    }
                } else {
                    None
                };
                (end_a, fin_a, bailed_a, started_a, b_res)
            };

            Self::finalize_stream_block(
                &mut self.v2_a,
                &mut self.open_a,
                &mut self.bwt_out_a,
                &mut self.seg,
                &mut self.scan_solo,
                &mut self.col_fallback,
                self.kernels,
                fin_a,
                bailed_a,
                started_a,
                data,
                start_a,
                level,
                end_a.orig_ptr,
                end_a.crc,
                out_a,
                &mut stats.routes,
            )?;
            stats.real_blocks += 1;

            let Some(b_outcome) = b_res else {
                stats.false_magics_rejected += 1;
                return Ok(StepOutcome::One { end_a });
            };
            stats.sum_used_tables += mb.used_tables as usize;
            if mb.all_single {
                stats.blocks_all_single += 1;
            }
            let (end_b, fin_b, bailed_b, started_b) = match b_outcome {
                Ok(v) => v,
                Err(err) => return Ok(StepOutcome::OneThenErr { end_a, err_b: err }),
            };
            if let Err(err) = Self::finalize_stream_block(
                &mut self.v2_b,
                &mut self.open_b,
                &mut self.bwt_out_b,
                &mut self.seg,
                &mut self.scan_solo,
                &mut self.col_fallback,
                self.kernels,
                fin_b,
                bailed_b,
                started_b,
                data,
                start_b,
                level,
                end_b.orig_ptr,
                end_b.crc,
                out_b,
                &mut stats.routes,
            ) {
                return Ok(StepOutcome::OneThenErr { end_a, err_b: err });
            }
            stats.real_blocks += 1;
            Ok(StepOutcome::Two { end_a, end_b })
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PairMode {
    Solo,
    U32,
    U16,
}

pub enum StepOutcome {
    End {
        combined_crc: u32,
        end_bit: u64,
    },
    One {
        end_a: DecodedBlockEnd,
    },
    OneThenErr {
        end_a: DecodedBlockEnd,
        err_b: ErrorKind,
    },
    Two {
        end_a: DecodedBlockEnd,
        end_b: DecodedBlockEnd,
    },
}

/// Paid single-thread (`t = 1`) full-stream decoder for any arm, emitting decoded blocks to `on_block`.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    arm: Arm,
    l1_gate: u8,
    finder: MagicFinder,
    mut on_block: F,
) -> Result<DecodeStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stats = DecodeStats::default();
    let block_cands = if arm.uses_blockpair() {
        discover_block_magics(data, finder)
    } else {
        Vec::new()
    };
    let mut cand_idx = 0usize;

    let mut worker = PairWorker::default();
    let mut out_a = Vec::new();
    let mut out_b = Vec::new();
    let mut byte_pos = 0usize;

    while byte_pos < data.len() {
        let level = parse_stream_header(data, byte_pos)?;
        stats.streams += 1;
        let mut cur_bit = (byte_pos as u64 + 4) * 8;
        let mut stream_crc: u32 = 0;

        loop {
            if !arm.uses_blockpair() {
                let item =
                    worker.decode_one_a1(data, cur_bit, level, &mut out_a, &mut stats.routes)?;
                match item {
                    FusedItem::End {
                        combined_crc,
                        end_bit,
                    } => {
                        if stream_crc != combined_crc {
                            return Err(ErrorKind::StreamCrc {
                                stored: combined_crc,
                                computed: stream_crc,
                            });
                        }
                        byte_pos = ((end_bit + 7) >> 3) as usize;
                        break;
                    }
                    FusedItem::Block(meta) => {
                        stream_crc = stream_crc.rotate_left(1) ^ meta.crc;
                        stats.real_blocks += 1;
                        on_block(&out_a);
                        cur_bit = meta.end_bit;
                    }
                }
            } else {
                // Find the next candidate block strictly after cur_bit + 80 bits.
                let min_next = cur_bit.saturating_add(80);
                while cand_idx < block_cands.len() && block_cands[cand_idx] < min_next {
                    cand_idx += 1;
                }
                let cand_b = block_cands.get(cand_idx).copied();
                match worker.decode_step_blockpair(
                    data, cur_bit, cand_b, level, arm, l1_gate, &mut out_a, &mut out_b, &mut stats,
                )? {
                    StepOutcome::End {
                        combined_crc,
                        end_bit,
                    } => {
                        if stream_crc != combined_crc {
                            return Err(ErrorKind::StreamCrc {
                                stored: combined_crc,
                                computed: stream_crc,
                            });
                        }
                        byte_pos = ((end_bit + 7) >> 3) as usize;
                        break;
                    }
                    StepOutcome::One { end_a } => {
                        stream_crc = stream_crc.rotate_left(1) ^ end_a.crc;
                        on_block(&out_a);
                        cur_bit = end_a.end_bit;
                    }
                    StepOutcome::OneThenErr { end_a, err_b } => {
                        let _ = stream_crc.rotate_left(1) ^ end_a.crc;
                        on_block(&out_a);
                        return Err(err_b);
                    }
                    StepOutcome::Two { end_a, end_b } => {
                        stream_crc = stream_crc.rotate_left(1) ^ end_a.crc;
                        on_block(&out_a);
                        stream_crc = stream_crc.rotate_left(1) ^ end_b.crc;
                        on_block(&out_b);
                        cur_bit = end_b.end_bit;
                    }
                }
            }
        }
    }

    stats.heap = worker.heap_report(arm);
    Ok(stats)
}

/// Paid parallel (`threads >= 2`) block-pair work-stealing decoder with exact bit-chain
/// reconciliation, emitting blocks in stream order to `on_block`.
pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    arm: Arm,
    l1_gate: u8,
    finder: MagicFinder,
    mut on_block: F,
) -> Result<DecodeStats, ErrorKind> {
    if threads <= 1 || data.len() < 8192 {
        return decode_seq_sink(data, arm, l1_gate, finder, on_block);
    }
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }

    // Verify first stream header before magic discovery.
    let first_level = parse_stream_header(data, 0)?;
    let (block_hits, end_hits) = discover_all_magics(data, finder);

    // If multi-stream (more than one END_MAGIC or bytes after the first END_MAGIC) or < 2 blocks,
    // use the exact sequential multistream state machine so multistream boundaries are exact.
    if block_hits.len() < 2 || end_hits.len() != 1 {
        return decode_seq_sink(data, arm, l1_gate, finder, on_block);
    }
    let end_bit_guess = end_hits[0];
    let after_end_byte = ((end_bit_guess + 80 + 7) >> 3) as usize;
    if after_end_byte < data.len() {
        return decode_seq_sink(data, arm, l1_gate, finder, on_block);
    }

    // Partition candidate blocks into pairs `(2*p, 2*p+1)` for dynamic work-stealing across threads.
    let n_cands = block_hits.len();
    let n_tasks = n_cands.div_ceil(2);
    let next_task = AtomicUsize::new(0);
    type BlockResultMap = HashMap<u64, Result<(u64, u32, Vec<u8>), ErrorKind>>;
    let results: Mutex<BlockResultMap> = Mutex::new(HashMap::with_capacity(n_cands));
    let merged_stats = Mutex::new(DecodeStats {
        streams: 1,
        ..DecodeStats::default()
    });

    std::thread::scope(|s| {
        for _ in 0..threads {
            let next_task = &next_task;
            let block_hits = &block_hits;
            let results = &results;
            let merged_stats = &merged_stats;
            s.spawn(move || {
                let mut worker = PairWorker::default();
                let mut local_stats = DecodeStats::default();
                loop {
                    let task = next_task.fetch_add(1, Ordering::Relaxed);
                    if task >= n_tasks {
                        break;
                    }
                    let ia = task * 2;
                    let start_a = block_hits[ia];
                    let cand_b = block_hits.get(ia + 1).copied();
                    let mut out_a = Vec::new();
                    let mut out_b = Vec::new();

                    if !arm.uses_blockpair() {
                        for &sb in [Some(start_a), cand_b].iter().flatten() {
                            let mut out = Vec::new();
                            let r = worker.decode_one_a1(
                                data,
                                sb,
                                first_level,
                                &mut out,
                                &mut local_stats.routes,
                            );
                            let entry = match r {
                                Ok(FusedItem::Block(m)) => {
                                    local_stats.real_blocks += 1;
                                    Ok((m.end_bit, m.crc, out))
                                }
                                Ok(FusedItem::End { .. }) => Err(ErrorKind::BadBlockMagic),
                                Err(e) => Err(e),
                            };
                            results.lock().unwrap().insert(sb, entry);
                        }
                    } else {
                        match worker.decode_step_blockpair(
                            data,
                            start_a,
                            cand_b,
                            first_level,
                            arm,
                            l1_gate,
                            &mut out_a,
                            &mut out_b,
                            &mut local_stats,
                        ) {
                            Ok(StepOutcome::Two { end_a, end_b }) => {
                                let mut map = results.lock().unwrap();
                                map.insert(start_a, Ok((end_a.end_bit, end_a.crc, out_a)));
                                map.insert(cand_b.unwrap(), Ok((end_b.end_bit, end_b.crc, out_b)));
                            }
                            Ok(StepOutcome::One { end_a }) => {
                                results
                                    .lock()
                                    .unwrap()
                                    .insert(start_a, Ok((end_a.end_bit, end_a.crc, out_a)));
                                // If cand_b was not paired (e.g. solo_gated or false magic),
                                // still decode cand_b independently if it's a real block later.
                                if let Some(sb) = cand_b {
                                    let mut ob = Vec::new();
                                    let r = worker.decode_step_blockpair(
                                        data,
                                        sb,
                                        None,
                                        first_level,
                                        arm,
                                        l1_gate,
                                        &mut ob,
                                        &mut out_b,
                                        &mut local_stats,
                                    );
                                    if let Ok(StepOutcome::One { end_a: eb }) = r {
                                        results
                                            .lock()
                                            .unwrap()
                                            .insert(sb, Ok((eb.end_bit, eb.crc, ob)));
                                    } else if let Err(e) = r {
                                        results.lock().unwrap().insert(sb, Err(e));
                                    }
                                }
                            }
                            Ok(StepOutcome::OneThenErr { end_a, err_b }) => {
                                let mut map = results.lock().unwrap();
                                map.insert(start_a, Ok((end_a.end_bit, end_a.crc, out_a)));
                                if let Some(sb) = cand_b {
                                    map.insert(sb, Err(err_b));
                                }
                            }
                            Ok(StepOutcome::End { .. }) => {
                                results
                                    .lock()
                                    .unwrap()
                                    .insert(start_a, Err(ErrorKind::BadBlockMagic));
                            }
                            Err(e) => {
                                results.lock().unwrap().insert(start_a, Err(e));
                            }
                        }
                    }
                }
                local_stats.heap = worker.heap_report(arm);
                merged_stats.lock().unwrap().merge(&local_stats);
            });
        }
    });

    // Exact bit-chain reconciliation from bit 32 to END_MAGIC.
    let mut map = results.into_inner().unwrap();
    let mut stats = merged_stats.into_inner().unwrap();
    let mut cur_bit = 32u64;
    let mut stream_crc: u32 = 0;
    let mut fallback_worker: Option<PairWorker> = None;

    loop {
        if let Some(entry) = map.remove(&cur_bit) {
            let (end_bit, crc_val, bytes) = entry?;
            stream_crc = stream_crc.rotate_left(1) ^ crc_val;
            on_block(&bytes);
            cur_bit = end_bit;
            continue;
        }
        // Check if cur_bit is END_MAGIC (or a block missed by speculative pairing).
        let mut r = crate::huff_pair::Reg::at(data, cur_bit);
        let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        if magic == END_MAGIC {
            let combined_crc = r.bits(data, 32);
            if r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            if stream_crc != combined_crc {
                return Err(ErrorKind::StreamCrc {
                    stored: combined_crc,
                    computed: stream_crc,
                });
            }
            let end_byte = ((r.bit_pos() + 7) >> 3) as usize;
            if end_byte < data.len() {
                return Err(ErrorKind::TrailingData);
            }
            break;
        }
        let w = fallback_worker.get_or_insert_with(PairWorker::default);
        let mut out = Vec::new();
        match w.decode_one_a1(data, cur_bit, first_level, &mut out, &mut stats.routes)? {
            FusedItem::Block(m) => {
                stream_crc = stream_crc.rotate_left(1) ^ m.crc;
                on_block(&out);
                cur_bit = m.end_bit;
            }
            FusedItem::End {
                combined_crc,
                end_bit,
            } => {
                if stream_crc != combined_crc {
                    return Err(ErrorKind::StreamCrc {
                        stored: combined_crc,
                        computed: stream_crc,
                    });
                }
                let end_byte = ((end_bit + 7) >> 3) as usize;
                if end_byte < data.len() {
                    return Err(ErrorKind::TrailingData);
                }
                break;
            }
        }
    }

    // Any remaining unconsumed map entries were false magics.
    stats.false_magics_rejected += map.len();
    Ok(stats)
}

/// Census all blocks of `data` (exact table counts, `!multi` uniform counts, and symbol totals).
#[derive(Clone, Debug, Default)]
pub struct CorpusCensus {
    pub blocks: usize,
    pub total_syms: usize,
    pub sum_used_tables: usize,
    pub max_used_tables: u8,
    pub blocks_le4_tables: usize,
    pub blocks_all_single: usize,
    pub pairs_total: usize,
    pub pairs_le8_u32: usize,
    pub pairs_u16: usize,
}

pub fn census_stream(data: &[u8]) -> Result<CorpusCensus, ErrorKind> {
    let mut c = CorpusCensus::default();
    let mut lane = LaneScratch::default();
    let mut sink = SymBufU8::default();
    let mut byte_pos = 0usize;
    let mut per_block: Vec<(u8, bool)> = Vec::new();

    while byte_pos < data.len() {
        let level = parse_stream_header(data, byte_pos)?;
        let mut cur_bit = (byte_pos as u64 + 4) * 8;
        loop {
            match lane.parse_header(data, cur_bit, level, true)? {
                ParsedHeader::End { end_bit, .. } => {
                    byte_pos = ((end_bit + 7) >> 3) as usize;
                    break;
                }
                ParsedHeader::Block(m) => {
                    sink.begin_block(&lane.seq_to_unseq, m.n_in_use, m.max_len, m.n_sel);
                    let end = lane.decode_solo(data, &mut sink)?;
                    c.blocks += 1;
                    c.total_syms += sink.syms.len();
                    c.sum_used_tables += m.used_tables as usize;
                    if m.used_tables > c.max_used_tables {
                        c.max_used_tables = m.used_tables;
                    }
                    if m.used_tables <= 4 {
                        c.blocks_le4_tables += 1;
                    }
                    if m.all_single {
                        c.blocks_all_single += 1;
                    }
                    per_block.push((m.used_tables, m.any_u16));
                    cur_bit = end.end_bit;
                }
            }
        }
    }
    for &[a, b] in per_block.as_chunks::<2>().0 {
        c.pairs_total += 1;
        let (ua, s16a) = a;
        let (ub, s16b) = b;
        if s16a && s16b {
            c.pairs_u16 += 1;
        } else if !s16a && !s16b && ua + ub <= 8 {
            c.pairs_le8_u32 += 1;
        }
    }
    Ok(c)
}
