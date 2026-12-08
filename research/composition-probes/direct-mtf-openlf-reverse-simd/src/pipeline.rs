#![forbid(unsafe_code)]
//! End-to-end 1T (`decode_seq_sink`) and 2T (`decode_parallel_sink`) paid decoder pipelines
//! covering all 12 registered arms:
//! - Controls: `C0_unfused`, `C1_fwd_v2b`, `C2_fwd_col1rc`, `C3_fwd_dmtf_col1rc`
//! - Challengers: `V0_lf_v2_backra`, `V1_lf_dmtf_backra`, `V2..V6` (`DMTF-OpenLF-COL1RC`).

use crate::direct_mtf::{
    DirectLfFinished, DirectMtfScratch, DirectOpenLfSink, DirectSlot4Finished, DirectSlot4Sink,
};
use crate::open_core::{
    open_cap, CycleTelemetry, FwdBackend, FwdStreamPass, LfBackend, OpenFwdKernel,
    OpenHeapBreakdown, OpenLfKernel,
};
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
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
pub enum BlockEngine {
    /// Unfused shipped `mibz2` (`ScanScratch` + `Vec<u16>` + `OpenCells`).
    UnfusedOpen,
    /// Chunk-streamed `V2MaximalSink -> Slot4 OutQ16` + `OverlaidAos6` + (`W4` | Forward `CO-L1RC`).
    FwdV2(FwdBackend),
    /// Direct AVX2-MTF -> `Slot4 OutQ16` + `OverlaidAos6` + Forward `CO-L1RC` (`C3_fwd_dmtf_col1rc`).
    FwdDirect(FwdBackend),
    /// Unfused-MTF (`V2MaximalSink`) -> Backward `OpenLF` + `OverlaidAos6` + `BackRa` (`V0`).
    LfV2(LfBackend),
    /// Direct AVX2-MTF -> thin-only Backward `OpenLF` + `OverlaidAos6` + (`BackRa` | Reverse `CO-L1RC-LF`).
    LfDirect {
        backend: LfBackend,
        force_scalar: bool,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RouteStats {
    pub blocks_open_direct: usize,
    pub blocks_open_maxruns: usize,
    pub blocks_col_initial: usize,
    pub blocks_col_chimeric_merge: usize,
    pub blocks_col_replay: usize,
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
    pub peak_heap: OpenHeapBreakdown,
    pub cycle_tel: CycleTelemetry,
}

impl PipelineStats {
    fn merge_routes(&mut self, r: &RouteStats) {
        self.routes.blocks_open_direct += r.blocks_open_direct;
        self.routes.blocks_open_maxruns += r.blocks_open_maxruns;
        self.routes.blocks_col_initial += r.blocks_col_initial;
        self.routes.blocks_col_chimeric_merge += r.blocks_col_chimeric_merge;
        self.routes.blocks_col_replay += r.blocks_col_replay;
    }
}

#[inline]
pub fn peek_orig_ptr(data: &[u8], start_bit: u64) -> u32 {
    let bit = start_bit.saturating_add(81);
    let end_bit = bit.saturating_add(24);
    let total_bits = (data.len() as u64).saturating_mul(8);
    if end_bit > total_bits {
        return 0;
    }
    let byte = (bit >> 3) as usize;
    let shift = (bit & 7) as u32;
    let mut buf = [0u8; 4];
    let avail = (data.len() - byte).min(4);
    buf[..avail].copy_from_slice(&data[byte..byte + avail]);
    let w = u32::from_be_bytes(buf);
    (w << shift) >> 8
}

#[inline]
fn expand_maxruns_to_ll(maximal: &[u32], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    if ll.capacity() < n {
        ll.reserve(n - ll.capacity());
    }
    for &packed in maximal {
        let c = (packed >> 24) as u8;
        let w = (packed & 0x00FF_FFFF) as usize;
        let cur = ll.len();
        ll.resize(cur + w, c);
    }
}

/// Prefix-probed streaming `V2MaximalSink -> Slot4 OutQ16` sink for `C1_fwd_v2b` and `C2_fwd_col1rc`.
struct FwdV2StreamSink<'a> {
    v2: &'a mut V2MaximalSink,
    parts: Option<crate::open_core::FwdStreamParts<'a>>,
    pass: Option<FwdStreamPass<'a>>,
    orig_ptr: u32,
    max_len: usize,
    mode: u8, // 0=ColumnDirect, 1=ProbePrefix, 2=DirectPass1, 3=KeepMaxRuns
    prefix_rows: usize,
}

impl<'a> FwdV2StreamSink<'a> {
    fn new(
        v2: &'a mut V2MaximalSink,
        parts: crate::open_core::FwdStreamParts<'a>,
        orig_ptr: u32,
    ) -> Self {
        Self {
            v2,
            parts: Some(parts),
            pass: None,
            orig_ptr,
            max_len: 0,
            mode: 1,
            prefix_rows: 0,
        }
    }

    fn promote(&mut self) {
        let parts = self.parts.take().expect("parts once");
        let cap_strips = self.max_len / 17 + 2;
        let mut pass = FwdStreamPass::new(parts, self.orig_ptr, self.max_len as u32, cap_strips);
        for sub in self.v2.maximal.chunks(256) {
            pass.push_batch(sub);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
        self.mode = 2;
    }
}

impl ChunkSink for FwdV2StreamSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        self.max_len = max_len;
        self.prefix_rows = 0;
        let est_syms = n_sel.saturating_mul(50);
        if self.v2.route == BlockRoute::Column || max_len > 900_000 {
            self.v2.route = BlockRoute::Column;
            self.mode = 0;
        } else if est_syms * 100 >= max_len * 32 {
            self.mode = 3;
        } else {
            self.mode = 1;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        match self.mode {
            0 | 3 => self.v2.flush_chunk(chunk, len, patches, is_final),
            2 => {
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                if let Some(pass) = self.pass.as_mut() {
                    for sub in self.v2.maximal.chunks(256) {
                        pass.push_batch(sub);
                    }
                }
                self.v2.maximal.clear();
                Ok(())
            }
            _ => {
                let prev_len = self.v2.maximal.len();
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                for &packed in &self.v2.maximal[prev_len..] {
                    self.prefix_rows += (packed & 0x00FF_FFFF) as usize;
                }
                if is_final {
                    self.mode = 3;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    if self.v2.cap_127_recs * 100 >= self.prefix_rows * 28 {
                        self.mode = 3;
                    } else {
                        self.promote();
                    }
                }
                Ok(())
            }
        }
    }
}

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

pub struct UnifiedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    col_fallback: V2MaximalSink,
    direct_scratch: DirectMtfScratch,
    fwd: OpenFwdKernel,
    lf: OpenLfKernel,
    seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for UnifiedWorker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            col_fallback: V2MaximalSink::new(RouteMode::ForceColumn),
            direct_scratch: DirectMtfScratch::default(),
            fwd: OpenFwdKernel::default(),
            lf: OpenLfKernel::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl UnifiedWorker {
    pub fn heap_breakdown(&self, engine: BlockEngine) -> OpenHeapBreakdown {
        match engine {
            BlockEngine::LfV2(_) | BlockEngine::LfDirect { .. } => {
                self.lf.heap_breakdown(self.bwt_out.capacity())
            }
            BlockEngine::FwdV2(_) | BlockEngine::FwdDirect(_) => {
                self.fwd.heap_breakdown(self.bwt_out.capacity(), 0)
            }
            BlockEngine::UnfusedOpen => OpenHeapBreakdown::default(),
        }
    }

    pub fn cycle_telemetry(&self, engine: BlockEngine) -> CycleTelemetry {
        match engine {
            BlockEngine::LfDirect { .. } | BlockEngine::LfV2(_) => self.lf.cycle_telemetry(),
            BlockEngine::FwdV2(_) | BlockEngine::FwdDirect(_) => self.fwd.cycle_telemetry(),
            BlockEngine::UnfusedOpen => CycleTelemetry::default(),
        }
    }

    #[inline]
    fn finish_ll_into_out(
        seg: &mut Segmented,
        ll: &mut Vec<u8>,
        counts: &[u32; 256],
        orig_ptr: u32,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        out.clear();
        if seg.invert_in_place(ll, counts, orig_ptr) {
            rle::unrle(ll, out, kernels)?;
        } else {
            bwt_out.clear();
            seg.invert(ll, counts, orig_ptr, bwt_out);
            rle::unrle(bwt_out, out, kernels)?;
        }
        Ok(crc::crc32(out, kernels))
    }

    #[cold]
    #[inline(never)]
    fn cold_replay_column(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<u32, ErrorKind> {
        let _ = read_item_fused(
            data,
            start_bit,
            level,
            &mut self.scan,
            &mut self.col_fallback,
        )?;
        Self::finish_ll_into_out(
            &mut self.seg,
            &mut self.col_fallback.ll,
            &self.col_fallback.counts,
            orig_ptr,
            &mut self.bwt_out,
            out,
            self.kernels,
        )
    }

    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        engine: BlockEngine,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        match engine {
            BlockEngine::LfDirect {
                backend,
                force_scalar,
            } => {
                let (meta, finished) = {
                    let mut sink =
                        DirectOpenLfSink::new(&mut self.direct_scratch, &mut self.lf, peek_p);
                    sink.force_scalar = force_scalar;
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let (n, actual_crc) = match finished {
                    DirectLfFinished::OpenLfReady {
                        pass,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            (0, crc::crc32(&[], self.kernels))
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if let Some(cap) = open_cap(cap_127_recs, total_rows, meta.orig_ptr)
                        {
                            if pass.m > 0 && pass.m <= cap.m && pass.ns <= cap.strips {
                                routes.blocks_open_direct += 1;
                                let c = self.lf.finish_and_decode(
                                    &pass,
                                    total_rows as u32,
                                    backend,
                                    &mut self.bwt_out,
                                    out,
                                    self.kernels,
                                )?;
                                (total_rows, c)
                            } else {
                                // Zero Huffman re-decode! Reconstruct exact `ll` from `(u16_buf, edges)`.
                                routes.blocks_col_chimeric_merge += 1;
                                OpenLfKernel::reconstruct_ll_prefix(
                                    &pass,
                                    &self.lf.u16_buf,
                                    &self.lf.edges,
                                    &mut self.direct_scratch.ll,
                                    &mut self.direct_scratch.counts,
                                );
                                let c = Self::finish_ll_into_out(
                                    &mut self.seg,
                                    &mut self.direct_scratch.ll,
                                    &self.direct_scratch.counts,
                                    meta.orig_ptr,
                                    &mut self.bwt_out,
                                    out,
                                    self.kernels,
                                )?;
                                (total_rows, c)
                            }
                        } else {
                            // Zero Huffman re-decode! Reconstruct exact `ll` from `(u16_buf, edges)`.
                            routes.blocks_col_chimeric_merge += 1;
                            OpenLfKernel::reconstruct_ll_prefix(
                                &pass,
                                &self.lf.u16_buf,
                                &self.lf.edges,
                                &mut self.direct_scratch.ll,
                                &mut self.direct_scratch.counts,
                            );
                            let c = Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?;
                            (total_rows, c)
                        }
                    }
                    DirectLfFinished::ColumnReady {
                        total_rows,
                        bailed_chimeric,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            (0, crc::crc32(&[], self.kernels))
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            if bailed_chimeric {
                                routes.blocks_col_chimeric_merge += 1;
                            } else {
                                routes.blocks_col_initial += 1;
                            }
                            let c = Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?;
                            (total_rows, c)
                        }
                    }
                };
                let _ = n;
                if actual_crc != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual_crc,
                    });
                }
                Ok(DecodedMeta {
                    end_bit: meta.end_bit,
                    crc: meta.crc,
                })
            }

            BlockEngine::LfV2(backend) => {
                let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut self.v2)?;
                let meta = match item {
                    FusedItem::Block(m) => m,
                    FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                };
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
                let actual = if self.v2.route == BlockRoute::Column {
                    routes.blocks_col_initial += 1;
                    Self::finish_ll_into_out(
                        &mut self.seg,
                        &mut self.v2.ll,
                        &self.v2.counts,
                        meta.orig_ptr,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                    )?
                } else if let Some(cap) = open_cap(self.v2.cap_127_recs, n, meta.orig_ptr) {
                    if let Some(pass) =
                        self.lf
                            .pass1_from_maxruns(&self.v2.maximal, meta.orig_ptr, 16, cap)
                    {
                        routes.blocks_open_maxruns += 1;
                        self.lf.finish_and_decode(
                            &pass,
                            n as u32,
                            backend,
                            &mut self.bwt_out,
                            out,
                            self.kernels,
                        )?
                    } else {
                        routes.blocks_col_chimeric_merge += 1;
                        expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                        Self::finish_ll_into_out(
                            &mut self.seg,
                            &mut self.v2.ll,
                            &self.v2.counts,
                            meta.orig_ptr,
                            &mut self.bwt_out,
                            out,
                            self.kernels,
                        )?
                    }
                } else {
                    routes.blocks_col_chimeric_merge += 1;
                    expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                    Self::finish_ll_into_out(
                        &mut self.seg,
                        &mut self.v2.ll,
                        &self.v2.counts,
                        meta.orig_ptr,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                    )?
                };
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

            BlockEngine::FwdDirect(backend) => {
                let cycle_fused = backend.is_cycle_fused();
                let (meta, finished) = {
                    let parts = if cycle_fused {
                        self.fwd.stream_parts(out, bound)
                    } else {
                        self.fwd.stream_parts(&mut self.bwt_out, bound)
                    };
                    let cap_strips = bound / 17 + 2;
                    let pass = FwdStreamPass::new(parts, peek_p, bound as u32, cap_strips);
                    let mut sink = DirectSlot4Sink::new(&mut self.direct_scratch, pass);
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    DirectSlot4Finished::Slot4Ready {
                        done,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            let res = self.fwd.finish_stream(
                                done,
                                total_rows,
                                meta.orig_ptr,
                                cap_127_recs,
                                backend,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?;
                            match res {
                                Some(c) => {
                                    routes.blocks_open_direct += 1;
                                    c
                                }
                                None => {
                                    routes.blocks_col_replay += 1;
                                    self.cold_replay_column(
                                        data,
                                        start_bit,
                                        level,
                                        meta.orig_ptr,
                                        out,
                                    )?
                                }
                            }
                        }
                    }
                    DirectSlot4Finished::ColumnReady { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_initial += 1;
                            Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?
                        }
                    }
                };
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

            BlockEngine::FwdV2(backend) => {
                let cycle_fused = backend.is_cycle_fused();
                let (meta, mode, done_opt) = {
                    let parts = if cycle_fused {
                        self.fwd.stream_parts(out, bound)
                    } else {
                        self.fwd.stream_parts(&mut self.bwt_out, bound)
                    };
                    let mut sink = FwdV2StreamSink::new(&mut self.v2, parts, peek_p);
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    let mode = sink.mode;
                    let done = sink.pass.take().map(|p| p.finish());
                    (meta, mode, done)
                };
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

                let actual = if let Some(done) = done_opt {
                    let res = self.fwd.finish_stream(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        backend,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                    )?;
                    match res {
                        Some(c) => {
                            routes.blocks_open_direct += 1;
                            c
                        }
                        None => {
                            routes.blocks_col_replay += 1;
                            self.cold_replay_column(data, start_bit, level, meta.orig_ptr, out)?
                        }
                    }
                } else if mode == 0 {
                    routes.blocks_col_initial += 1;
                    Self::finish_ll_into_out(
                        &mut self.seg,
                        &mut self.v2.ll,
                        &self.v2.counts,
                        meta.orig_ptr,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                    )?
                } else {
                    let res = self.fwd.run_from_maxruns(
                        &self.v2.maximal,
                        self.v2.cap_127_recs,
                        n,
                        meta.orig_ptr,
                        backend,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                    )?;
                    match res {
                        Some(c) => {
                            routes.blocks_open_maxruns += 1;
                            c
                        }
                        None => {
                            routes.blocks_col_chimeric_merge += 1;
                            expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                            Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.v2.ll,
                                &self.v2.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?
                        }
                    }
                };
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

            BlockEngine::UnfusedOpen => unreachable!("handled by UnfusedWorker"),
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
            let used =
                self.open
                    .invert_runs(&self.runs, n, orig_ptr, &mut self.bwt_out, self.kernels);
            debug_assert!(used);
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
            if self
                .open
                .invert_in_place(&mut self.ll, &self.counts, orig_ptr)
            {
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

pub fn decode_seq(data: &[u8], engine: BlockEngine) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_seq_sink(data, engine, |chunk| out.extend_from_slice(chunk))?;
    Ok((out, stats))
}

pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    engine: BlockEngine,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stats = PipelineStats::default();
    let mut fw = UnifiedWorker::default();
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
                _ => {
                    fw.decode_block(data, bit, level, engine, &mut block_buf, &mut stats.routes)?
                }
            };
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&block_buf);
            stats.real_blocks += 1;
            bit = dm.end_bit;
        }
    }
    stats.peak_heap = fw.heap_breakdown(engine);
    stats.cycle_tel = fw.cycle_telemetry(engine);
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok(stats)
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

    let mut fused_workers: Vec<UnifiedWorker> =
        (0..n_threads).map(|_| UnifiedWorker::default()).collect();
    let mut unfused_workers: Vec<UnfusedWorker> = if engine == BlockEngine::UnfusedOpen {
        (0..n_threads).map(|_| UnfusedWorker::default()).collect()
    } else {
        Vec::new()
    };

    let mut cand_cursor = 0usize;
    let mut stream_level = parse_stream_header(data, 0)?;
    stats.streams = 1;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;

    let mut fallback_fw = UnifiedWorker::default();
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
                    for slot_m in active_slots {
                        let mut slot = slot_m.lock().unwrap();
                        let (sb, lvl) = (slot.start_bit, slot.level);
                        slot.res = match engine {
                            BlockEngine::UnfusedOpen => {
                                unfused_workers[0].decode_block(data, sb, lvl, &mut slot.buf)
                            }
                            _ => fused_workers[0].decode_block(
                                data,
                                sb,
                                lvl,
                                engine,
                                &mut slot.buf,
                                &mut r,
                            ),
                        };
                    }
                    stats.merge_routes(&r);
                } else {
                    let next_idx = AtomicUsize::new(0);
                    let mut thread_routes = vec![RouteStats::default(); n_threads];
                    std::thread::scope(|s| match engine {
                        BlockEngine::UnfusedOpen => {
                            for uw in unfused_workers.iter_mut() {
                                let next_ref = &next_idx;
                                s.spawn(move || loop {
                                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                                    if i >= active_slots.len() {
                                        break;
                                    }
                                    let mut slot = active_slots[i].lock().unwrap();
                                    let (sb, lvl) = (slot.start_bit, slot.level);
                                    slot.res = uw.decode_block(data, sb, lvl, &mut slot.buf);
                                });
                            }
                        }
                        _ => {
                            for (fw, rt) in fused_workers.iter_mut().zip(thread_routes.iter_mut()) {
                                let next_ref = &next_idx;
                                s.spawn(move || loop {
                                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                                    if i >= active_slots.len() {
                                        break;
                                    }
                                    let mut slot = active_slots[i].lock().unwrap();
                                    let (sb, lvl) = (slot.start_bit, slot.level);
                                    slot.res =
                                        fw.decode_block(data, sb, lvl, engine, &mut slot.buf, rt);
                                });
                            }
                        }
                    });
                    for r in &thread_routes {
                        stats.merge_routes(r);
                    }
                }
            } else {
                win_len = 0;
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

        if let Some(&slot_idx) = win_map.get(&cur_bit) {
            let slot = slots[slot_idx].lock().unwrap();
            if slot.level == stream_level {
                match &slot.res {
                    Ok(dm) => {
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

        let dm = match engine {
            BlockEngine::UnfusedOpen => {
                fallback_uw.decode_block(data, cur_bit, stream_level, &mut fallback_buf)?
            }
            _ => fallback_fw.decode_block(
                data,
                cur_bit,
                stream_level,
                engine,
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
        stats.peak_heap.max_with(fw.heap_breakdown(engine));
        stats.cycle_tel.merge(&fw.cycle_telemetry(engine));
    }
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}
