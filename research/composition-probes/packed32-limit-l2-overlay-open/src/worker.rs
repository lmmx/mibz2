#![forbid(unsafe_code)]
//! Single-block worker composing our `open_core::Kernel` (M1 direct PackedWord32 + adaptive LIMIT,
//! M2 lifetime-overlaid zero-memset OutQ16/tape, M3 bounds-free masked chase) with `#2436`'s
//! calibrated `ColumnDirect` + `DirectRunsSeg` (tiny blocks `n < 65_536`) + `SegGate`-bounded
//! `mibz2::Segmented` (`n >= 65_536`).

use std::sync::Arc;
use std::time::Instant;

use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use zero_handover_high_concurrency_pipeline::fused_seg::{DirectRunsSeg, MIN_SEG};
pub use zero_handover_high_concurrency_pipeline::worker::SegGate;

use crate::open_core::{self, open_cap, OpenAnatomy, OpenConfig, OpenHeapBreakdown};
use crate::stream_open::{
    expand_maxruns_to_ll, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};

#[derive(Clone, Copy, Debug)]
pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerHeapStats {
    pub open: OpenHeapBreakdown,
    pub v2_ll_bytes: usize,
    pub v2_maximal_bytes: usize,
    pub bwt_out_bytes: usize,
    pub total_tracked_bytes: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FullAnatomy {
    pub open: OpenAnatomy,
    pub routes: RouteStats,
    pub scan_p1_open_ns: u64,
    pub scan_p1_nonopen_ns: u64,
    pub nonopen_finish_ns: u64,
}

impl FullAnatomy {
    pub fn merge(&mut self, other: &Self) {
        self.open.merge(&other.open);
        self.routes.merge(&other.routes);
        self.scan_p1_open_ns += other.scan_p1_open_ns;
        self.scan_p1_nonopen_ns += other.scan_p1_nonopen_ns;
        self.nonopen_finish_ns += other.nonopen_finish_ns;
    }
}

pub struct OpenWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    open: open_core::Kernel,
    direct_seg: DirectRunsSeg,
    legacy_seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for OpenWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenWorker {
    pub fn new() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            open: open_core::Kernel::default(),
            direct_seg: DirectRunsSeg::default(),
            legacy_seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }

    pub fn heap_stats(&self) -> WorkerHeapStats {
        let open = self.open.heap_breakdown();
        let v2_ll_bytes = self.v2.ll.capacity();
        let v2_maximal_bytes = self.v2.maximal.capacity() * 4;
        let bwt_out_bytes = self.bwt_out.capacity();
        let total_tracked_bytes = open.total_bytes + v2_ll_bytes + v2_maximal_bytes + bwt_out_bytes;
        WorkerHeapStats {
            open,
            v2_ll_bytes,
            v2_maximal_bytes,
            bwt_out_bytes,
            total_tracked_bytes,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        mut anatomy: Option<&mut FullAnatomy>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let peek_p = peek_orig_ptr(data, start_bit);
        let t0 = if cfg.collect_anatomy {
            Some(Instant::now())
        } else {
            None
        };

        let (meta, finished, bailed_early, started_col) = {
            let parts = self.open.prepare_deferred(out, cfg);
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

        let t_scan = t0.map(|s| s.elapsed().as_nanos() as u64);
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

        let t1 = if cfg.collect_anatomy {
            Some(Instant::now())
        } else {
            None
        };

        let precomputed_crc: Option<u32>;
        let mut took_open = false;

        match finished {
            StreamFinished::OpenStreamDone(done) => {
                match self.open.finish_stream_rle_crc(
                    done,
                    n,
                    meta.orig_ptr,
                    self.v2.cap_127_recs,
                    cfg,
                    out,
                    self.kernels,
                    anatomy.as_deref_mut().map(|a| &mut a.open),
                )? {
                    Some(actual) => {
                        routes.blocks_open_streamed += 1;
                        precomputed_crc = Some(actual);
                        took_open = true;
                    }
                    None => {
                        out.clear();
                        routes.blocks_chimeric_replay += 1;
                        precomputed_crc = self.cold_chimeric_fallback(
                            data,
                            start_bit,
                            level,
                            meta.orig_ptr,
                            out,
                            seg_gate,
                        )?;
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
                precomputed_crc = self.finish_column(meta.orig_ptr, out, seg_gate)?;
            }
            StreamFinished::MaxRunsReady => {
                let can_open =
                    open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some();
                let opened_crc = if can_open {
                    self.open.run_from_maxruns_rle_crc(
                        &self.v2.maximal,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                        anatomy.as_deref_mut().map(|a| &mut a.open),
                    )?
                } else {
                    None
                };
                if let Some(actual) = opened_crc {
                    routes.blocks_open_maxruns += 1;
                    precomputed_crc = Some(actual);
                    took_open = true;
                } else {
                    out.clear();
                    if bailed_early {
                        routes.blocks_col_early_bailout += 1;
                    } else {
                        routes.blocks_sparse_segmented += 1;
                    }
                    precomputed_crc = self.finish_maxruns(n, meta.orig_ptr, out, seg_gate)?;
                }
            }
        }

        let actual = precomputed_crc.unwrap_or_else(|| crc::crc32(out, self.kernels));
        if let (Some(a), Some(scan_ns), Some(s1)) = (anatomy, t_scan, t1) {
            if took_open {
                a.scan_p1_open_ns += scan_ns;
            } else {
                a.scan_p1_nonopen_ns += scan_ns;
                a.nonopen_finish_ns += s1.elapsed().as_nanos() as u64;
            }
        }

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
    fn finish_maxruns(
        &mut self,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let _permit = if n >= MIN_SEG {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
        if n < MIN_SEG {
            let c = self.direct_seg.invert_maxruns_rle_crc(
                &self.v2.maximal,
                &self.v2.counts,
                n,
                orig_ptr,
                out,
                self.kernels,
            )?;
            Ok(Some(c))
        } else {
            expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
            self.finish_column_legacy(orig_ptr, out)?;
            Ok(None)
        }
    }

    #[inline]
    fn finish_column(
        &mut self,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let n = self.v2.ll.len();
        let _permit = if n >= MIN_SEG {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
        if n < MIN_SEG {
            let c = self.direct_seg.invert_column_rle_crc(
                &self.v2.ll,
                &self.v2.counts,
                orig_ptr,
                out,
                self.kernels,
            )?;
            Ok(Some(c))
        } else {
            self.finish_column_legacy(orig_ptr, out)?;
            Ok(None)
        }
    }

    #[inline]
    fn finish_column_legacy(&mut self, orig_ptr: u32, out: &mut Vec<u8>) -> Result<(), ErrorKind> {
        if self
            .legacy_seg
            .invert_in_place(&mut self.v2.ll, &self.v2.counts, orig_ptr)
        {
            rle::unrle(&self.v2.ll, out, self.kernels)
        } else {
            self.bwt_out.clear();
            self.legacy_seg
                .invert(&self.v2.ll, &self.v2.counts, orig_ptr, &mut self.bwt_out);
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
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let prev_mode = self.v2.mode;
        self.v2.mode = RouteMode::ForceColumn;
        let res = read_item_fused(data, start_bit, level, &mut self.scan, &mut self.v2);
        self.v2.mode = prev_mode;
        let _ = res?;
        self.finish_column(orig_ptr, out, seg_gate)
    }
}
