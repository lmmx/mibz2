#![deny(unsafe_op_in_unsafe_fn)]
//! Unified single-threaded and per-block worker pipeline for
//! `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`.
//!
//! Every research arm shares the exact same `#2391` `V2_a32_k12_dual2inl` + `CO-L1RC` Open backend
//! (`zero_outq_forward_dense_anchor::open_core`) and `mibz2::bwt::Segmented` Non-Open backend
//! (with tiny `< 64 KiB` zero-bloat LF inversion so Open workers never allocate `Segmented`'s
//! multi-MiB scratch), isolating front-end (`S + M + OutQ16 Pass 1`) and L3-pool effects.

use std::io::{Cursor, Read};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da2391;
use fused_scan_mtf::fused_huff::FusedItem;
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::crc;
use mibz2::rle;
use mibz2::{BzReader, ErrorKind, Kernels};
use zero_outq_forward_dense_anchor::open_core::{
    self, open_cap, BuildMode, CycleWalkMode, HeapBreakdown, OpenConfig,
};
use zero_outq_forward_dense_anchor::stream_open::{
    expand_maxruns_to_ll, peek_orig_ptr, RouteStats, StreamFinished,
};

use crate::avx2_rle2_mtf::{M1EmitMode, Rle2Avx2MtfScratch, Rle2Avx2OpenSink};
use crate::bmi2_rle2_huff::{read_item_rle2_bmi2, Rle2Item, Rle2ScanScratch};
use crate::compact_huff::{read_item_compact, CompactScanScratch};
use crate::zvu_mtf::{ZvuMtfScratch, ZvuOpenSink};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    /// Reference only: shipped `mibz2::BzReader`.
    Ship,
    /// Matched physical-i9 control (`#2422`): verbatim `#2391` `V2_a32_k12_dual2inl`.
    C1Orig2391,
    /// Isolates `OutQ16` `memset` fix: `zero-outq-forward-dense-anchor` `C2_defoutq`.
    C2DefOutq,
    /// M1 Vec ablation: BMI2 RLE2-collapsed Huffman + XMM MTF -> `maximal: Vec<u32>` -> `C2_defoutq`.
    M1Rle2Avx2Vec,
    /// M1 full (`0 B` heap): BMI2 RLE2-collapsed Huffman + XMM MTF -> direct L1d `[u32; 512]` ->
    /// `V6c` zero-memset `OutQ16` + zero-replay `ColumnDirect`.
    M1Rle2Avx2Direct,
    /// M1 full (`+934 KiB` Open-only): same as `M1Rle2Avx2Direct` with `V6_priv_hot_outq`.
    M1Rle2Avx2DirectHot,
    /// M2 (`0 B` heap): compact BMI2 `B=10 K=3` Huffman + zero-`vzeroupper` XMM MTF -> direct
    /// L1d `[u32; 512]` -> `V6c` zero-memset `OutQ16` + zero-replay `ColumnDirect`.
    M2K3ZvuDirect0b,
    /// M2 (`+934 KiB` Open-only): same as `M2K3ZvuDirect0b` with `V6_priv_hot_outq`.
    M2K3ZvuDirectHot,
    /// M3: winning front-end (`M2K3ZvuDirect0b` or `M1Rle2Avx2Direct`) inside `#2436` L3-bounded
    /// zero-handover pool (`ready_bytes_cap = 8 MiB`, LIFO buffers, inline SWAR, `SegGate`).
    M3HybridL3Pool,
    /// M3 variant using M1 front-end inside `#2436` L3-bounded zero-handover pool.
    M3HybridL3PoolM1,
    /// M3 variant using M2 + private-hot OutQ inside `#2436` L3-bounded zero-handover pool.
    M3HybridL3PoolM2Hot,
}

pub const ARMS: &[(&str, ArmKind)] = &[
    ("C0_ship", ArmKind::Ship),
    ("C1_2391_base", ArmKind::C1Orig2391),
    ("C2_defoutq_base", ArmKind::C2DefOutq),
    ("M1_rle2_avx2_vec", ArmKind::M1Rle2Avx2Vec),
    ("M1_rle2_avx2_direct", ArmKind::M1Rle2Avx2Direct),
    ("M1_rle2_avx2_direct_hot", ArmKind::M1Rle2Avx2DirectHot),
    ("M2_k3_zvu_direct_0b", ArmKind::M2K3ZvuDirect0b),
    ("M2_k3_zvu_direct_hot", ArmKind::M2K3ZvuDirectHot),
    ("M3_hybrid_l3pool", ArmKind::M3HybridL3Pool),
    ("M3_hybrid_l3pool_m1", ArmKind::M3HybridL3PoolM1),
    ("M3_hybrid_l3pool_m2hot", ArmKind::M3HybridL3PoolM2Hot),
];

pub fn find_arm(name: &str) -> Option<ArmKind> {
    ARMS.iter().find(|&&(n, _)| n == name).map(|&(_, a)| a)
}

impl ArmKind {
    pub fn open_cfg(self) -> OpenConfig {
        let build = match self {
            ArmKind::M1Rle2Avx2Direct
            | ArmKind::M2K3ZvuDirect0b
            | ArmKind::M3HybridL3Pool
            | ArmKind::M3HybridL3PoolM1 => BuildMode::Slot4OutqNoClear,
            ArmKind::M1Rle2Avx2DirectHot
            | ArmKind::M2K3ZvuDirectHot
            | ArmKind::M3HybridL3PoolM2Hot => BuildMode::PrivateHotOutq,
            _ => BuildMode::Slot4OutqDeferred,
        };
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A32_K12_DUAL2INL, build)
    }

    pub fn uses_m1(self) -> bool {
        matches!(
            self,
            ArmKind::M1Rle2Avx2Vec
                | ArmKind::M1Rle2Avx2Direct
                | ArmKind::M1Rle2Avx2DirectHot
                | ArmKind::M3HybridL3PoolM1
        )
    }

    pub fn uses_m2(self) -> bool {
        matches!(
            self,
            ArmKind::M2K3ZvuDirect0b
                | ArmKind::M2K3ZvuDirectHot
                | ArmKind::M3HybridL3Pool
                | ArmKind::M3HybridL3PoolM2Hot
        )
    }
}

/// Concurrency cap for large (`n >= 65_536`) `Segmented` walks inside L3-bounded parallel pools.
pub struct SegGate {
    limit: usize,
    state: Mutex<usize>,
    cv: Condvar,
}

impl SegGate {
    pub fn new(limit: usize) -> Self {
        Self {
            limit: limit.max(1),
            state: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    pub fn acquire(&self) -> SegPermit<'_> {
        let mut active = self.state.lock().unwrap();
        while *active >= self.limit {
            active = self.cv.wait(active).unwrap();
        }
        *active += 1;
        SegPermit { gate: self }
    }
}

pub struct SegPermit<'a> {
    gate: &'a SegGate,
}

impl Drop for SegPermit<'_> {
    fn drop(&mut self) {
        let mut active = self.gate.state.lock().unwrap();
        *active = active.saturating_sub(1);
        self.gate.cv.notify_one();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub total_ns: u64,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub routes: RouteStats,
    pub open_heap: HeapBreakdown,
    pub front_heap_bytes: usize,
}

pub struct ProbeWorker {
    rle2_scan: Rle2ScanScratch,
    rle2_mtf: Rle2Avx2MtfScratch,
    compact_scan: CompactScanScratch,
    zvu_mtf: ZvuMtfScratch,
    open: open_core::Kernel,
    seg: Option<Segmented>,
    small_t: Vec<u32>,
    small_bwt: Vec<u8>,
    kernels: Kernels,
}

impl Default for ProbeWorker {
    fn default() -> Self {
        Self {
            rle2_scan: Rle2ScanScratch::default(),
            rle2_mtf: Rle2Avx2MtfScratch::default(),
            compact_scan: CompactScanScratch::default(),
            zvu_mtf: ZvuMtfScratch::default(),
            open: open_core::Kernel::default(),
            seg: None,
            small_t: Vec::new(),
            small_bwt: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl ProbeWorker {
    pub fn set_force_scalar(&mut self, force: bool) {
        self.rle2_scan.force_scalar = force;
        self.rle2_mtf.force_scalar = force;
        self.compact_scan.force_scalar = force;
        self.zvu_mtf.force_scalar = force;
    }

    pub fn heap_breakdown(&self) -> (HeapBreakdown, usize) {
        let open_h = self.open.heap_breakdown(0);
        let front_h = self.rle2_mtf.heap_bytes()
            + self.zvu_mtf.heap_bytes()
            + self.small_t.capacity() * std::mem::size_of::<u32>()
            + self.small_bwt.capacity();
        (open_h, front_h)
    }

    /// Tiny zero-bloat LF inversion for `< 64 KiB` non-Open blocks (keeps Wikidata Open workers
    /// completely free of `Segmented`'s multi-MiB scratch).
    #[inline]
    fn invert_small_lf(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        let n = ll.len();
        self.small_t.clear();
        self.small_t.resize(n, 0);
        let mut cftab = [0u32; 256];
        let mut sum = 0u32;
        for b in 0..256 {
            cftab[b] = sum;
            sum += counts[b];
        }
        for (i, &b) in ll.iter().enumerate() {
            let pos = cftab[b as usize] as usize;
            cftab[b as usize] = (pos + 1) as u32;
            self.small_t[pos] = ((i as u32) << 8) | (b as u32);
        }
        self.small_bwt.clear();
        self.small_bwt.reserve(n);
        let mut idx = orig_ptr as usize;
        for _ in 0..n {
            let entry = self.small_t[idx];
            self.small_bwt.push(entry as u8);
            idx = (entry >> 8) as usize;
        }
        rle::unrle(&self.small_bwt, out, self.kernels)?;
        Ok(())
    }

    fn finish_column_into_out(
        &mut self,
        ll: &mut Vec<u8>,
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&SegGate>,
    ) -> Result<(), ErrorKind> {
        if ll.len() < 65_536 {
            return self.invert_small_lf(ll, counts, orig_ptr, out);
        }
        let _permit = seg_gate.map(|g| g.acquire());
        let seg = self.seg.get_or_insert_with(Segmented::default);
        if seg.invert_in_place(ll, counts, orig_ptr) {
            rle::unrle(ll, out, self.kernels)?;
        } else {
            let mut bwt_tmp = Vec::new();
            seg.invert(ll, counts, orig_ptr, &mut bwt_tmp);
            rle::unrle(&bwt_tmp, out, self.kernels)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        arm: ArmKind,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&SegGate>,
    ) -> Result<DecodedMeta, ErrorKind> {
        if arm.uses_m1() {
            self.decode_block_m1(data, start_bit, level, arm, out, routes, seg_gate)
        } else {
            self.decode_block_m2(data, start_bit, level, arm, out, routes, seg_gate)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_block_m1(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        arm: ArmKind,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&SegGate>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let cfg = arm.open_cfg();
        let emit_mode = if arm == ArmKind::M1Rle2Avx2Vec {
            M1EmitMode::VecBuffered
        } else {
            M1EmitMode::DirectL1Batch
        };
        let direct_col = arm != ArmKind::M1Rle2Avx2Vec;
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        let (meta, finished, bailed_early, started_col) = {
            let parts = if cfg.build.is_private_hot_outq() {
                self.open.deferred_private_outq_parts(bound)
            } else {
                self.open.deferred_stream_parts(out, bound)
            };
            let mut sink = Rle2Avx2OpenSink::new(
                &mut self.rle2_mtf,
                Some(parts),
                peek_p,
                cfg,
                emit_mode,
                direct_col,
                false,
            );
            let item = read_item_rle2_bmi2(data, start_bit, level, &mut self.rle2_scan, &mut sink)?;
            let meta = match item {
                Rle2Item::Block(m) => m,
                Rle2Item::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let bailed = sink.bailed_early;
            let started_c = sink.started_column;
            let fin = sink.finish();
            (meta, fin, bailed, started_c)
        };
        debug_assert_eq!(meta.orig_ptr, peek_p);

        let n = self.rle2_mtf.total_rows;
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
                        self.rle2_mtf.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )?
                } else {
                    self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.rle2_mtf.cap_127_recs,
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
                        self.cold_chimeric_m1(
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
            StreamFinished::ZeroOutqDone(_) => {
                unreachable!("M1 uses Slot4 Deferred/NoClear/PrivHot")
            }
            StreamFinished::ColumnReady => {
                out.clear();
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                let mut ll = std::mem::take(&mut self.rle2_mtf.ll);
                let counts = self.rle2_mtf.counts;
                let res =
                    self.finish_column_into_out(&mut ll, &counts, meta.orig_ptr, out, seg_gate);
                self.rle2_mtf.ll = ll;
                res?;
            }
            StreamFinished::MaxRunsReady => {
                let opened_crc = if open_cap(
                    self.rle2_mtf.cap_127_recs,
                    n,
                    meta.orig_ptr,
                    cfg.limit,
                )
                .is_some()
                {
                    if cfg.build.is_private_hot_outq() {
                        self.open.run_from_maxruns_private_outq_rle_crc(
                            &self.rle2_mtf.maximal,
                            true,
                            self.rle2_mtf.cap_127_recs,
                            n,
                            meta.orig_ptr,
                            cfg,
                            out,
                            self.kernels,
                        )?
                    } else {
                        self.open.run_from_maxruns_rle_crc(
                            &self.rle2_mtf.maximal,
                            true,
                            self.rle2_mtf.cap_127_recs,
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
                    expand_maxruns_to_ll(&self.rle2_mtf.maximal, n, &mut self.rle2_mtf.ll);
                    let mut ll = std::mem::take(&mut self.rle2_mtf.ll);
                    let counts = self.rle2_mtf.counts;
                    let res =
                        self.finish_column_into_out(&mut ll, &counts, meta.orig_ptr, out, seg_gate);
                    self.rle2_mtf.ll = ll;
                    res?;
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

    #[cold]
    #[inline(never)]
    fn cold_chimeric_m1(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&SegGate>,
    ) -> Result<(), ErrorKind> {
        let cfg = ArmKind::M1Rle2Avx2Direct.open_cfg();
        let mut sink = Rle2Avx2OpenSink::new(
            &mut self.rle2_mtf,
            None,
            orig_ptr,
            cfg,
            M1EmitMode::VecBuffered,
            true,
            true,
        );
        let item = read_item_rle2_bmi2(data, start_bit, level, &mut self.rle2_scan, &mut sink)?;
        if !matches!(item, Rle2Item::Block(_)) {
            return Err(ErrorKind::BadBlockMagic);
        }
        let _ = sink.finish();
        let mut ll = std::mem::take(&mut self.rle2_mtf.ll);
        let counts = self.rle2_mtf.counts;
        let res = self.finish_column_into_out(&mut ll, &counts, orig_ptr, out, seg_gate);
        self.rle2_mtf.ll = ll;
        res
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_block_m2(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        arm: ArmKind,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&SegGate>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let cfg = arm.open_cfg();
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        let (meta, finished, bailed_early, started_col) = {
            let parts = if cfg.build.is_private_hot_outq() {
                self.open.deferred_private_outq_parts(bound)
            } else {
                self.open.deferred_stream_parts(out, bound)
            };
            let mut sink = ZvuOpenSink::new(&mut self.zvu_mtf, Some(parts), peek_p, cfg, false);
            let item =
                read_item_compact(data, start_bit, level, &mut self.compact_scan, &mut sink)?;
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

        let n = self.zvu_mtf.total_rows;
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
                        self.zvu_mtf.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )?
                } else {
                    self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.zvu_mtf.cap_127_recs,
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
                        self.cold_chimeric_m2(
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
            StreamFinished::ZeroOutqDone(_) => unreachable!("M2 uses Slot4 NoClear/PrivHot"),
            StreamFinished::ColumnReady => {
                out.clear();
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                let mut ll = std::mem::take(&mut self.zvu_mtf.ll);
                let counts = self.zvu_mtf.counts;
                let res =
                    self.finish_column_into_out(&mut ll, &counts, meta.orig_ptr, out, seg_gate);
                self.zvu_mtf.ll = ll;
                res?;
            }
            StreamFinished::MaxRunsReady => {
                let opened_crc =
                    if open_cap(self.zvu_mtf.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some() {
                        if cfg.build.is_private_hot_outq() {
                            self.open.run_from_maxruns_private_outq_rle_crc(
                                &self.zvu_mtf.maximal,
                                true,
                                self.zvu_mtf.cap_127_recs,
                                n,
                                meta.orig_ptr,
                                cfg,
                                out,
                                self.kernels,
                            )?
                        } else {
                            self.open.run_from_maxruns_rle_crc(
                                &self.zvu_mtf.maximal,
                                true,
                                self.zvu_mtf.cap_127_recs,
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
                    expand_maxruns_to_ll(&self.zvu_mtf.maximal, n, &mut self.zvu_mtf.ll);
                    let mut ll = std::mem::take(&mut self.zvu_mtf.ll);
                    let counts = self.zvu_mtf.counts;
                    let res =
                        self.finish_column_into_out(&mut ll, &counts, meta.orig_ptr, out, seg_gate);
                    self.zvu_mtf.ll = ll;
                    res?;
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

    #[cold]
    #[inline(never)]
    fn cold_chimeric_m2(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&SegGate>,
    ) -> Result<(), ErrorKind> {
        let cfg = ArmKind::M2K3ZvuDirect0b.open_cfg();
        let mut sink = ZvuOpenSink::new(&mut self.zvu_mtf, None, orig_ptr, cfg, true);
        let item = read_item_compact(data, start_bit, level, &mut self.compact_scan, &mut sink)?;
        if !matches!(item, FusedItem::Block(_)) {
            return Err(ErrorKind::BadBlockMagic);
        }
        let _ = sink.finish();
        let mut ll = std::mem::take(&mut self.zvu_mtf.ll);
        let counts = self.zvu_mtf.counts;
        let res = self.finish_column_into_out(&mut ll, &counts, orig_ptr, out, seg_gate);
        self.zvu_mtf.ll = ll;
        res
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
    Ok((b - b'0') as u32)
}

pub fn check_end_magic(
    data: &[u8],
    bit_pos: u64,
    expected_combined_crc: u32,
) -> Result<Option<usize>, ErrorKind> {
    let mut br = Bits::at(data, bit_pos);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let magic = (hi << 24) | lo;
    if magic != END_MAGIC {
        return Ok(None);
    }
    let stored_crc = br.bits(32);
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if stored_crc != expected_combined_crc {
        return Err(ErrorKind::StreamCrc {
            stored: stored_crc,
            computed: expected_combined_crc,
        });
    }
    let next_byte = br.bit_pos().div_ceil(8) as usize;
    Ok(Some(next_byte))
}

/// Sequential 1T decoder for any registered arm.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    arm: ArmKind,
    force_scalar: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t0 = Instant::now();
    match arm {
        ArmKind::Ship => {
            let mut rdr = BzReader::new(Cursor::new(data));
            let mut buf = Vec::new();
            if let Err(e) = rdr.read_to_end(&mut buf) {
                if let Some(inner) = e.get_ref().and_then(|e| e.downcast_ref::<mibz2::Error>()) {
                    return Err(inner.kind.clone());
                }
                return Err(ErrorKind::Truncated);
            }
            sink(&buf);
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                ..Default::default()
            });
        }
        ArmKind::C1Orig2391 => {
            let cfg = da2391::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            let st = da2391::pipeline::decode_seq_sink(data, eng, sink)?;
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                real_blocks: st.real_blocks,
                streams: st.streams,
                ..Default::default()
            });
        }
        ArmKind::C2DefOutq => {
            let cfg = OpenConfig::with_cycle_walk(
                CycleWalkMode::COMP_A32_K12_DUAL2INL,
                BuildMode::Slot4OutqDeferred,
            );
            let st = zero_outq_forward_dense_anchor::pipeline::decode_seq_sink(data, cfg, sink)?;
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                real_blocks: st.real_blocks,
                streams: st.streams,
                routes: st.routes,
                open_heap: st.peak_heap,
                ..Default::default()
            });
        }
        _ => {}
    }

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = ProbeWorker::default();
    worker.set_force_scalar(force_scalar);
    let mut out = Vec::new();
    let mut stats = PipelineStats::default();
    let mut byte_pos = 0usize;

    while byte_pos < data.len() {
        let level = parse_stream_header(data, byte_pos)?;
        stats.streams += 1;
        let mut bit_pos = ((byte_pos as u64) + 4) * 8;
        let mut combined_crc = 0u32;

        loop {
            if let Some(next_byte) = check_end_magic(data, bit_pos, combined_crc)? {
                byte_pos = next_byte;
                break;
            }
            let dm = worker.decode_block(
                data,
                bit_pos,
                level,
                arm,
                &mut out,
                &mut stats.routes,
                None,
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            stats.real_blocks += 1;
            sink(&out);
            bit_pos = dm.end_bit;
        }
    }

    let (open_h, front_h) = worker.heap_breakdown();
    stats.open_heap = open_h;
    stats.front_heap_bytes = front_h;
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    Ok(stats)
}
