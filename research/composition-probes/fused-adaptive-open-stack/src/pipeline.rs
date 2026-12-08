#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines composing:
//! - M1 (`adaptive-2lane-chunk-huff`): `TwoLaneGate` paired 2-lane `u32` BMI2 chunk Huffman
//! - M2 (`direct-avx2-mtf-slot4-outq`): `DirectMtfOpenSink` zero-`maximal` AVX2 MTF->Slot4 fusion
//! - M3 (`overlaid-decoupled-batch-open`): zero-heap `OverlaidAos6` + decoupled K-lane walk
//!
//! alongside matched controls `C0_unfused` and `C1_v2b`.

use crate::direct_mtf::{DirectMtfOpenSink, DirectMtfScratch};
use crate::huff_2l::{decode_pair_adaptive, TwoLaneGate, TwoLaneScratch};
use crate::open_core::{self, AuxPassBuf, HeapBreakdown, OpenConfig};
use crate::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use fused_scan_mtf::magic::{find_magics, MagicHit, MagicKind};
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, END_MAGIC};
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::{crc, mtf, rle, runs, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{find_all as find_all_safe, FinderVariant};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicFinder {
    Avx2,
    SafeF4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackConfig {
    pub open: OpenConfig,
    pub direct_mtf: bool,
    pub huff_2l: TwoLaneGate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockEngine {
    UnfusedOpen,
    Stack(StackConfig),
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
    pub pairs_interleaved: usize,
    pub blocks_solo_2l: usize,
    pub routes: RouteStats,
    pub peak_heap: HeapBreakdown,
    pub aux_pass_bytes: usize,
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
    two_lane: TwoLaneScratch,
    v2: V2MaximalSink,
    v2_b: V2MaximalSink,
    dm: DirectMtfScratch,
    dm_b: DirectMtfScratch,
    col_fallback: V2MaximalSink,
    open: open_core::Kernel,
    aux_b: AuxPassBuf,
    seg: Segmented,
    bwt_out: Vec<u8>,
    bwt_out_b: Vec<u8>,
    kernels: Kernels,
    pub force_scalar_dm: bool,
}

impl FusedWorker {
    /// Block pairs this worker decoded through the interleaved 2-lane Huffman loop.
    pub fn pairs_interleaved(&self) -> usize {
        self.two_lane.pairs_interleaved
    }
}

impl Default for FusedWorker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            two_lane: TwoLaneScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            v2_b: V2MaximalSink::new(RouteMode::Adaptive),
            dm: DirectMtfScratch::default(),
            dm_b: DirectMtfScratch::default(),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            open: open_core::Kernel::default(),
            aux_b: AuxPassBuf::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            bwt_out_b: Vec::new(),
            kernels: Kernels::detect(),
            force_scalar_dm: false,
        }
    }
}

pub struct UnfusedWorker {
    scan: ScanScratch,
    syms: Vec<u16>,
    runs: runs::Runs,
    ll: Vec<u8>,
    counts: [u32; 256],
    open: OpenCells,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for UnfusedWorker {
    fn default() -> Self {
        Self {
            scan: ScanScratch::default(),
            syms: Vec::new(),
            runs: runs::Runs::default(),
            ll: Vec::new(),
            counts: [0; 256],
            open: OpenCells::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

impl FusedWorker {
    pub fn heap_breakdown(&self) -> HeapBreakdown {
        self.open.heap_breakdown()
    }

    pub fn aux_pass_bytes(&self) -> usize {
        self.aux_b.scratch_bytes()
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_decoded_block(
        open: &mut open_core::Kernel,
        seg: &mut Segmented,
        v2: &mut V2MaximalSink,
        col_fallback: &mut V2MaximalSink,
        scan: &mut FusedScanScratch,
        bwt_out: &mut Vec<u8>,
        kernels: Kernels,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        meta_crc: u32,
        meta_orig_ptr: u32,
        meta_end_bit: u64,
        finished: StreamFinished,
        n: usize,
        cap127: usize,
        bailed_early: bool,
        started_col: bool,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        out.clear();
        if n == 0 {
            let actual = crc::crc32(&[], kernels);
            if actual != meta_crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta_crc,
                    computed: actual,
                });
            }
            return Ok(DecodedMeta {
                end_bit: meta_end_bit,
                crc: meta_crc,
            });
        }
        if meta_orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        match finished {
            StreamFinished::OpenPassDone(done) => {
                if open.finish_stream(done, n, meta_orig_ptr, cap127, cfg, bwt_out) {
                    routes.blocks_open_streamed += 1;
                    rle::unrle(bwt_out, out, kernels)?;
                } else {
                    routes.blocks_chimeric_fallback += 1;
                    Self::cold_chimeric_fallback_raw(
                        seg,
                        col_fallback,
                        scan,
                        bwt_out,
                        kernels,
                        data,
                        start_bit,
                        level,
                        meta_orig_ptr,
                        out,
                    )?;
                }
            }
            StreamFinished::ColumnReady => {
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                Self::finish_column_raw(seg, v2, bwt_out, kernels, meta_orig_ptr, out)?;
            }
            StreamFinished::MaxRunsReady => {
                let opened = open_cap(cap127, n, meta_orig_ptr, cfg.limit).is_some()
                    && open.run_from_maxruns(
                        &v2.maximal,
                        v2.injective,
                        cap127,
                        n,
                        meta_orig_ptr,
                        cfg,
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
                    if v2.counts.iter().map(|&x| x as usize).sum::<usize>() != n {
                        v2.counts = [0u32; 256];
                        for &packed in &v2.maximal {
                            v2.counts[(packed >> 24) as usize] += packed & 0x00FF_FFFF;
                        }
                    }
                    Self::finish_column_raw(seg, v2, bwt_out, kernels, meta_orig_ptr, out)?;
                }
            }
        }

        let actual = crc::crc32(out, kernels);
        if actual != meta_crc {
            return Err(ErrorKind::BlockCrc {
                stored: meta_crc,
                computed: actual,
            });
        }
        Ok(DecodedMeta {
            end_bit: meta_end_bit,
            crc: meta_crc,
        })
    }

    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        scfg: StackConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let cfg = scfg.open;

        if scfg.direct_mtf {
            let (meta, finished, n, cap127, bailed_early, started_col) = {
                let parts = self.open.stream_parts(&mut self.bwt_out, bound);
                let mut sink = DirectMtfOpenSink::new(
                    &mut self.v2,
                    &mut self.dm,
                    parts,
                    peek_p,
                    cfg,
                    self.force_scalar_dm,
                );
                let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                let meta = match item {
                    FusedItem::Block(m) => m,
                    FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                };
                let bailed = sink.bailed_early;
                let started_c = sink.started_column;
                let (fin, n, cap127) = sink.finish();
                (meta, fin, n, cap127, bailed, started_c)
            };
            debug_assert_eq!(meta.orig_ptr, peek_p);
            Self::finish_decoded_block(
                &mut self.open,
                &mut self.seg,
                &mut self.v2,
                &mut self.col_fallback,
                &mut self.scan,
                &mut self.bwt_out,
                self.kernels,
                data,
                start_bit,
                level,
                cfg,
                meta.crc,
                meta.orig_ptr,
                meta.end_bit,
                finished,
                n,
                cap127,
                bailed_early,
                started_col,
                out,
                routes,
            )
        } else {
            let (meta, finished, bailed_early, started_col) = {
                let parts = self.open.stream_parts(&mut self.bwt_out, bound);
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
            let cap127 = self.v2.cap_127_recs;
            Self::finish_decoded_block(
                &mut self.open,
                &mut self.seg,
                &mut self.v2,
                &mut self.col_fallback,
                &mut self.scan,
                &mut self.bwt_out,
                self.kernels,
                data,
                start_bit,
                level,
                cfg,
                meta.crc,
                meta.orig_ptr,
                meta.end_bit,
                finished,
                n,
                cap127,
                bailed_early,
                started_col,
                out,
                routes,
            )
        }
    }

    /// Decode two adjacent candidate blocks concurrently via adaptive 2-lane chunk Huffman.
    /// Falls back cleanly to solo decoding if either candidate fails header/Huffman decode.
    #[allow(clippy::too_many_arguments)]
    pub fn decode_pair_blocks(
        &mut self,
        data: &[u8],
        sb_a: u64,
        lvl_a: u32,
        sb_b: u64,
        lvl_b: u32,
        scfg: StackConfig,
        out_a: &mut Vec<u8>,
        out_b: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> (Result<DecodedMeta, ErrorKind>, Result<DecodedMeta, ErrorKind>) {
        if lvl_a != lvl_b {
            let ra = self.decode_block(data, sb_a, lvl_a, scfg, out_a, routes);
            let rb = self.decode_block(data, sb_b, lvl_b, scfg, out_b, routes);
            return (ra, rb);
        }
        let bound = 100_000 * lvl_a as usize;
        let peek_a = peek_orig_ptr(data, sb_a);
        let peek_b = peek_orig_ptr(data, sb_b);
        let cfg = scfg.open;

        if scfg.direct_mtf {
            let pair_res = {
                let parts_a = self.open.stream_parts(&mut self.bwt_out, bound);
                let parts_b = self.aux_b.stream_parts(&mut self.bwt_out_b, bound);
                let mut sink_a = DirectMtfOpenSink::new(
                    &mut self.v2,
                    &mut self.dm,
                    parts_a,
                    peek_a,
                    cfg,
                    self.force_scalar_dm,
                );
                let mut sink_b = DirectMtfOpenSink::new(
                    &mut self.v2_b,
                    &mut self.dm_b,
                    parts_b,
                    peek_b,
                    cfg,
                    self.force_scalar_dm,
                );
                match decode_pair_adaptive(
                    data,
                    sb_a,
                    sb_b,
                    lvl_a,
                    scfg.huff_2l,
                    &mut self.two_lane,
                    &mut sink_a,
                    &mut sink_b,
                ) {
                    Ok((ma, mb)) => {
                        let ba = sink_a.bailed_early;
                        let sa = sink_a.started_column;
                        let bb = sink_b.bailed_early;
                        let sb_col = sink_b.started_column;
                        let (fa, na, ca) = sink_a.finish();
                        let (fb, nb, cb) = sink_b.finish();
                        Ok((ma, fa, na, ca, ba, sa, mb, fb, nb, cb, bb, sb_col))
                    }
                    Err(e) => Err(e),
                }
            };
            match pair_res {
                Ok((ma, fa, na, ca, ba, sa, mb, fb, nb, cb, bb, sb_col)) => {
                    let ra = Self::finish_decoded_block(
                        &mut self.open,
                        &mut self.seg,
                        &mut self.v2,
                        &mut self.col_fallback,
                        &mut self.scan,
                        &mut self.bwt_out,
                        self.kernels,
                        data,
                        sb_a,
                        lvl_a,
                        cfg,
                        ma.crc,
                        ma.orig_ptr,
                        ma.end_bit,
                        fa,
                        na,
                        ca,
                        ba,
                        sa,
                        out_a,
                        routes,
                    );
                    self.open.swap_aux(&mut self.aux_b);
                    let rb = Self::finish_decoded_block(
                        &mut self.open,
                        &mut self.seg,
                        &mut self.v2_b,
                        &mut self.col_fallback,
                        &mut self.scan,
                        &mut self.bwt_out_b,
                        self.kernels,
                        data,
                        sb_b,
                        lvl_b,
                        cfg,
                        mb.crc,
                        mb.orig_ptr,
                        mb.end_bit,
                        fb,
                        nb,
                        cb,
                        bb,
                        sb_col,
                        out_b,
                        routes,
                    );
                    self.open.swap_aux(&mut self.aux_b);
                    (ra, rb)
                }
                Err(_) => {
                    let ra = self.decode_block(data, sb_a, lvl_a, scfg, out_a, routes);
                    let rb = self.decode_block(data, sb_b, lvl_b, scfg, out_b, routes);
                    (ra, rb)
                }
            }
        } else {
            let pair_res = {
                let parts_a = self.open.stream_parts(&mut self.bwt_out, bound);
                let parts_b = self.aux_b.stream_parts(&mut self.bwt_out_b, bound);
                let mut sink_a = StreamOpenSink::new(&mut self.v2, parts_a, peek_a, cfg);
                let mut sink_b = StreamOpenSink::new(&mut self.v2_b, parts_b, peek_b, cfg);
                match decode_pair_adaptive(
                    data,
                    sb_a,
                    sb_b,
                    lvl_a,
                    scfg.huff_2l,
                    &mut self.two_lane,
                    &mut sink_a,
                    &mut sink_b,
                ) {
                    Ok((ma, mb)) => {
                        let ba = sink_a.bailed_early;
                        let sa = sink_a.started_column;
                        let bb = sink_b.bailed_early;
                        let sb_col = sink_b.started_column;
                        let fa = sink_a.finish();
                        let fb = sink_b.finish();
                        Ok((ma, fa, ba, sa, mb, fb, bb, sb_col))
                    }
                    Err(e) => Err(e),
                }
            };
            match pair_res {
                Ok((ma, fa, ba, sa, mb, fb, bb, sb_col)) => {
                    let na = self.v2.total_rows;
                    let ca = self.v2.cap_127_recs;
                    let nb = self.v2_b.total_rows;
                    let cb = self.v2_b.cap_127_recs;
                    let ra = Self::finish_decoded_block(
                        &mut self.open,
                        &mut self.seg,
                        &mut self.v2,
                        &mut self.col_fallback,
                        &mut self.scan,
                        &mut self.bwt_out,
                        self.kernels,
                        data,
                        sb_a,
                        lvl_a,
                        cfg,
                        ma.crc,
                        ma.orig_ptr,
                        ma.end_bit,
                        fa,
                        na,
                        ca,
                        ba,
                        sa,
                        out_a,
                        routes,
                    );
                    self.open.swap_aux(&mut self.aux_b);
                    let rb = Self::finish_decoded_block(
                        &mut self.open,
                        &mut self.seg,
                        &mut self.v2_b,
                        &mut self.col_fallback,
                        &mut self.scan,
                        &mut self.bwt_out_b,
                        self.kernels,
                        data,
                        sb_b,
                        lvl_b,
                        cfg,
                        mb.crc,
                        mb.orig_ptr,
                        mb.end_bit,
                        fb,
                        nb,
                        cb,
                        bb,
                        sb_col,
                        out_b,
                        routes,
                    );
                    self.open.swap_aux(&mut self.aux_b);
                    (ra, rb)
                }
                Err(_) => {
                    let ra = self.decode_block(data, sb_a, lvl_a, scfg, out_a, routes);
                    let rb = self.decode_block(data, sb_b, lvl_b, scfg, out_b, routes);
                    (ra, rb)
                }
            }
        }
    }

    #[inline]
    fn finish_column_raw(
        seg: &mut Segmented,
        v2: &mut V2MaximalSink,
        bwt_out: &mut Vec<u8>,
        kernels: Kernels,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        if seg.invert_in_place(&mut v2.ll, &v2.counts, orig_ptr) {
            rle::unrle(&v2.ll, out, kernels)
        } else {
            bwt_out.clear();
            seg.invert(&v2.ll, &v2.counts, orig_ptr, bwt_out);
            rle::unrle(bwt_out, out, kernels)
        }
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn cold_chimeric_fallback_raw(
        seg: &mut Segmented,
        col_fallback: &mut V2MaximalSink,
        scan: &mut FusedScanScratch,
        bwt_out: &mut Vec<u8>,
        kernels: Kernels,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        let _ = read_item_fused(data, start_bit, level, scan, col_fallback)?;
        if seg.invert_in_place(&mut col_fallback.ll, &col_fallback.counts, orig_ptr) {
            rle::unrle(&col_fallback.ll, out, kernels)
        } else {
            bwt_out.clear();
            seg.invert(&col_fallback.ll, &col_fallback.counts, orig_ptr, bwt_out);
            rle::unrle(bwt_out, out, kernels)
        }
    }
}

impl UnfusedWorker {
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        out: &mut Vec<u8>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let mut br = Bits::at(data, start_bit);
        let syms = std::mem::take(&mut self.syms);
        let block = match read_item_with_scratch(&mut br, level, syms, &mut self.scan) {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return Err(ErrorKind::BadBlockMagic),
            Err((e, s)) => {
                self.syms = s;
                return Err(e);
            }
        };
        let end_bit = br.bit_pos();
        let stored_crc = block.crc;
        let orig_ptr = block.orig_ptr;
        out.clear();

        if runs::takes_runs(&block) {
            let n = runs::front(&block, &mut self.runs, self.kernels)?;
            self.syms = block.syms;
            if n == 0 {
                let actual = crc::crc32(&[], self.kernels);
                if actual != stored_crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: stored_crc,
                        computed: actual,
                    });
                }
                return Ok(DecodedMeta {
                    end_bit,
                    crc: stored_crc,
                });
            }
            if orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            self.bwt_out.clear();
            let used_runs =
                self.open
                    .invert_runs(&self.runs, n, orig_ptr, &mut self.bwt_out, self.kernels);
            debug_assert!(used_runs);
            rle::unrle(&self.bwt_out, out, self.kernels)?;
        } else {
            self.ll.clear();
            mtf::mtf(&block, &mut self.ll, &mut self.counts, self.kernels)?;
            self.syms = block.syms;
            let n = self.ll.len();
            if n == 0 {
                let actual = crc::crc32(&[], self.kernels);
                if actual != stored_crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: stored_crc,
                        computed: actual,
                    });
                }
                return Ok(DecodedMeta {
                    end_bit,
                    crc: stored_crc,
                });
            }
            if orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if self.open.invert_in_place(&mut self.ll, &self.counts, orig_ptr) {
                rle::unrle(&self.ll, out, self.kernels)?;
            } else {
                self.bwt_out.clear();
                self.open
                    .invert(&self.ll, &self.counts, orig_ptr, &mut self.bwt_out);
                rle::unrle(&self.bwt_out, out, self.kernels)?;
            }
        }

        let actual = crc::crc32(out, self.kernels);
        if actual != stored_crc {
            return Err(ErrorKind::BlockCrc {
                stored: stored_crc,
                computed: actual,
            });
        }
        Ok(DecodedMeta {
            end_bit,
            crc: stored_crc,
        })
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

fn run_finder(data: &[u8], finder: MagicFinder) -> Vec<MagicHit> {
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

pub fn decode_seq(
    data: &[u8],
    engine: BlockEngine,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_seq_sink(data, engine, |chunk| out.extend_from_slice(chunk))?;
    Ok((out, stats))
}

pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    engine: BlockEngine,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    // When adaptive 2-lane Huffman is active at t = 1, route through the exact paid SafeF4
    // paired-window decoder (`threads = 1`) so finder cost and false-magic validation are fully paid.
    if let BlockEngine::Stack(scfg) = engine {
        if scfg.huff_2l.t_max > 0 || scfg.huff_2l.allow_uniform {
            return decode_parallel_sink(data, 1, engine, MagicFinder::SafeF4, sink);
        }
    }

    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stats = PipelineStats::default();
    let mut fw = FusedWorker::default();
    let mut uw = UnfusedWorker::default();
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
            let dm = match engine {
                BlockEngine::UnfusedOpen => uw.decode_block(data, bit, level, &mut block_buf)?,
                BlockEngine::Stack(scfg) => {
                    fw.decode_block(data, bit, level, scfg, &mut block_buf, &mut stats.routes)?
                }
            };
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&block_buf);
            stats.real_blocks += 1;
            bit = dm.end_bit;
        }
    }
    stats.peak_heap = fw.heap_breakdown();
    stats.aux_pass_bytes = fw.aux_pass_bytes();
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok(stats)
}

pub fn decode_parallel(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    finder: MagicFinder,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_parallel_sink(data, threads, engine, finder, |chunk| {
        out.extend_from_slice(chunk)
    })?;
    Ok((out, stats))
}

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
    let _ = parse_stream_header(data, 0)?;

    let t_find = Instant::now();
    let hits = run_finder(data, finder);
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
    let mut unfused_workers: Vec<UnfusedWorker> = if engine == BlockEngine::UnfusedOpen {
        (0..n_threads).map(|_| UnfusedWorker::default()).collect()
    } else {
        Vec::new()
    };

    let use_2l = matches!(
        engine,
        BlockEngine::Stack(scfg) if scfg.huff_2l.t_max > 0 || scfg.huff_2l.allow_uniform
    );

    let mut cand_cursor = 0usize;
    let mut stream_level = parse_stream_header(data, 0)?;
    stats.streams = 1;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;

    let mut fallback_fw = FusedWorker::default();
    let mut fallback_uw = UnfusedWorker::default();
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
                    if use_2l {
                        if let BlockEngine::Stack(scfg) = engine {
                            let mut idx = 0usize;
                            while idx + 1 < win_len {
                                let mut s0 = active_slots[idx].lock().unwrap();
                                let mut s1 = active_slots[idx + 1].lock().unwrap();
                                let (sb0, l0) = (s0.start_bit, s0.level);
                                let (sb1, l1) = (s1.start_bit, s1.level);
                                let (r0, r1) = fused_workers[0].decode_pair_blocks(
                                    data, sb0, l0, sb1, l1, scfg, &mut s0.buf, &mut s1.buf, &mut r,
                                );
                                s0.res = r0;
                                s1.res = r1;
                                idx += 2;
                            }
                            if idx < win_len {
                                let mut s = active_slots[idx].lock().unwrap();
                                let (sb, l) = (s.start_bit, s.level);
                                s.res = fused_workers[0]
                                    .decode_block(data, sb, l, scfg, &mut s.buf, &mut r);
                            }
                        }
                    } else {
                        for slot_m in active_slots {
                            let mut slot = slot_m.lock().unwrap();
                            let (sb, lvl) = (slot.start_bit, slot.level);
                            slot.res = match engine {
                                BlockEngine::UnfusedOpen => {
                                    unfused_workers[0].decode_block(data, sb, lvl, &mut slot.buf)
                                }
                                BlockEngine::Stack(scfg) => fused_workers[0]
                                    .decode_block(data, sb, lvl, scfg, &mut slot.buf, &mut r),
                            };
                        }
                    }
                    stats.merge_routes(&r);
                } else {
                    let next_idx = AtomicUsize::new(0);
                    let worker_routes: Vec<Mutex<RouteStats>> =
                        (0..n_threads).map(|_| Mutex::new(RouteStats::default())).collect();
                    std::thread::scope(|scope| {
                        match engine {
                            BlockEngine::UnfusedOpen => {
                                for (wi, uw) in unfused_workers.iter_mut().enumerate() {
                                    let next_ref = &next_idx;
                                    let slots_ref = active_slots;
                                    let _ = wi;
                                    scope.spawn(move || loop {
                                        let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                                        if idx >= slots_ref.len() {
                                            break;
                                        }
                                        let mut slot = slots_ref[idx].lock().unwrap();
                                        let (sb, lvl) = (slot.start_bit, slot.level);
                                        slot.res = uw.decode_block(data, sb, lvl, &mut slot.buf);
                                    });
                                }
                            }
                            BlockEngine::Stack(scfg) => {
                                for (wi, fw) in fused_workers.iter_mut().enumerate() {
                                    let next_ref = &next_idx;
                                    let slots_ref = active_slots;
                                    let wr = &worker_routes[wi];
                                    scope.spawn(move || {
                                        let mut r = RouteStats::default();
                                        if use_2l {
                                            loop {
                                                let idx = next_ref.fetch_add(2, Ordering::Relaxed);
                                                if idx >= slots_ref.len() {
                                                    break;
                                                }
                                                if idx + 1 < slots_ref.len() {
                                                    let mut s0 = slots_ref[idx].lock().unwrap();
                                                    let mut s1 =
                                                        slots_ref[idx + 1].lock().unwrap();
                                                    let (sb0, l0) = (s0.start_bit, s0.level);
                                                    let (sb1, l1) = (s1.start_bit, s1.level);
                                                    let (r0, r1) = fw.decode_pair_blocks(
                                                        data,
                                                        sb0,
                                                        l0,
                                                        sb1,
                                                        l1,
                                                        scfg,
                                                        &mut s0.buf,
                                                        &mut s1.buf,
                                                        &mut r,
                                                    );
                                                    s0.res = r0;
                                                    s1.res = r1;
                                                } else {
                                                    let mut s = slots_ref[idx].lock().unwrap();
                                                    let (sb, l) = (s.start_bit, s.level);
                                                    s.res = fw.decode_block(
                                                        data, sb, l, scfg, &mut s.buf, &mut r,
                                                    );
                                                }
                                            }
                                        } else {
                                            loop {
                                                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                                                if idx >= slots_ref.len() {
                                                    break;
                                                }
                                                let mut slot = slots_ref[idx].lock().unwrap();
                                                let (sb, lvl) = (slot.start_bit, slot.level);
                                                slot.res = fw.decode_block(
                                                    data,
                                                    sb,
                                                    lvl,
                                                    scfg,
                                                    &mut slot.buf,
                                                    &mut r,
                                                );
                                            }
                                        }
                                        *wr.lock().unwrap() = r;
                                    });
                                }
                            }
                        }
                    });
                    for wr in worker_routes {
                        stats.merge_routes(&wr.into_inner().unwrap());
                    }
                }
            }
        }

        if let Some(next_byte) = check_end_magic(data, cur_bit, combined_crc)? {
            if next_byte >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, next_byte)?;
            stats.streams += 1;
            cur_bit = ((next_byte as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }

        if let Some(&slot_i) = win_map.get(&cur_bit) {
            let slot = slots[slot_i].lock().unwrap();
            if slot.level == stream_level {
                let dm = match &slot.res {
                    Ok(dm) => DecodedMeta {
                        end_bit: dm.end_bit,
                        crc: dm.crc,
                    },
                    Err(e) => return Err(e.clone()),
                };
                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                sink(&slot.buf);
                stats.real_blocks += 1;
                cur_bit = dm.end_bit;
                continue;
            }
        }

        // Exact fallback if a block wasn't pre-decoded in the current window.
        let dm = match engine {
            BlockEngine::UnfusedOpen => {
                fallback_uw.decode_block(data, cur_bit, stream_level, &mut fallback_buf)?
            }
            BlockEngine::Stack(scfg) => fallback_fw.decode_block(
                data,
                cur_bit,
                stream_level,
                scfg,
                &mut fallback_buf,
                &mut stats.routes,
            )?,
        };
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&fallback_buf);
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    for fw in &fused_workers {
        let hb = fw.heap_breakdown();
        if hb.total() > stats.peak_heap.total() {
            stats.peak_heap = hb;
        }
        stats.aux_pass_bytes = stats.aux_pass_bytes.max(fw.aux_pass_bytes());
        stats.pairs_interleaved += fw.two_lane.pairs_interleaved;
        stats.blocks_solo_2l += fw.two_lane.blocks_solo;
    }
    stats.false_magics_rejected = block_candidates.saturating_sub(stats.real_blocks);
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}
