#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines comparing:
//! - Matched controls: `C0_ship` (`mibz2::BzReader`), `C1_v2_base` (`#2391` `V2_a32_k12_dual2inl`
//!   with `fused_scan_mtf`), `C2_v2_inllong` (`#2391` `V2_a32_k12_inllong`).
//! - Challengers: `A1_m1_huff_only`, `V1_m1_m2_dual2inl`, `V2_m1_m2_inllong`,
//!   `V3_m1_m2_direct_outq`, `V4_m1_m2_direct_inllong`.

use crate::rle2_huff::{read_item_rle2, Reg, Rle2Item, Rle2ScanScratch};
use crate::u128_mtf::{MtfStrategy, OpenEmitMode, Rle2MtfScratch, Rle2OpenSink};
use denser_anchor_quadspell_cycle_pool::open_core::{
    self, CycleWalkMode, HeapBreakdown, OpenConfig, SpellMode,
};
use denser_anchor_quadspell_cycle_pool::pipeline::{
    decode_seq_sink as ref_decode_seq_sink, BlockEngine as RefBlockEngine, DecodedMeta,
    PipelineStats,
};
use denser_anchor_quadspell_cycle_pool::stream_open::{
    open_cap, peek_orig_ptr, RouteStats, StreamFinished,
};
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use std::io::Read;
use std::time::Instant;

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

pub fn check_end_magic(data: &[u8], cur_bit: u64) -> Option<(u32, u64)> {
    let mut r = Reg::from_bit(data, cur_bit);
    let magic = r.take_u48(data).ok()?;
    if magic != END_MAGIC {
        return None;
    }
    let crc = r.take(data, 32).ok()?;
    Some((crc, r.bit_pos()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rle2Config {
    pub open_cfg: OpenConfig,
    pub strategy: MtfStrategy,
    pub emit_mode: OpenEmitMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    /// Shipped `mibz2::BzReader`.
    Shipped,
    /// Matched `#2391` reference (`fused_scan_mtf` + `#2391` `open_core::Kernel`).
    Ref2391(OpenConfig),
    /// Our RLE2-collapsed Huffman + zero-RLE2-branch `u128` MTF + `#2391` `open_core::Kernel`.
    Rle2Composed(Rle2Config),
}

pub const V2_DUAL2INL_CFG: OpenConfig = OpenConfig::with_cycle_walk(CycleWalkMode {
    anchors: 32,
    lanes: 12,
    slab_bytes: 16_384,
    spell: SpellMode::Dual2Inl,
});
pub const V2_INLLONG_CFG: OpenConfig = OpenConfig::with_cycle_walk(CycleWalkMode {
    anchors: 32,
    lanes: 12,
    slab_bytes: 16_384,
    spell: SpellMode::InlLong,
});

pub const REGISTERED_ARMS: &[(&str, ArmKind)] = &[
    ("C0_ship", ArmKind::Shipped),
    ("C1_v2_base", ArmKind::Ref2391(V2_DUAL2INL_CFG)),
    ("C2_v2_inllong", ArmKind::Ref2391(V2_INLLONG_CFG)),
    (
        "A1_m1_huff_only",
        ArmKind::Rle2Composed(Rle2Config {
            open_cfg: V2_DUAL2INL_CFG,
            strategy: MtfStrategy::FlatOnly,
            emit_mode: OpenEmitMode::BufferedBatch,
        }),
    ),
    (
        "V1_m1_m2_dual2inl",
        ArmKind::Rle2Composed(Rle2Config {
            open_cfg: V2_DUAL2INL_CFG,
            strategy: MtfStrategy::U128Adaptive,
            emit_mode: OpenEmitMode::BufferedBatch,
        }),
    ),
    (
        "V2_m1_m2_inllong",
        ArmKind::Rle2Composed(Rle2Config {
            open_cfg: V2_INLLONG_CFG,
            strategy: MtfStrategy::U128Adaptive,
            emit_mode: OpenEmitMode::BufferedBatch,
        }),
    ),
    (
        "V3_m1_m2_direct_outq",
        ArmKind::Rle2Composed(Rle2Config {
            open_cfg: V2_DUAL2INL_CFG,
            strategy: MtfStrategy::U128Adaptive,
            emit_mode: OpenEmitMode::DirectStream,
        }),
    ),
    (
        "V4_m1_m2_direct_inllong",
        ArmKind::Rle2Composed(Rle2Config {
            open_cfg: V2_INLLONG_CFG,
            strategy: MtfStrategy::U128Adaptive,
            emit_mode: OpenEmitMode::DirectStream,
        }),
    ),
];

pub fn lookup_arm(name: &str) -> Option<ArmKind> {
    REGISTERED_ARMS
        .iter()
        .find(|&&(n, _)| n == name)
        .map(|&(_, a)| a)
}

pub struct Rle2Worker {
    scan: Rle2ScanScratch,
    mtf: Rle2MtfScratch,
    col_fallback: Rle2MtfScratch,
    open: open_core::Kernel,
    seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for Rle2Worker {
    fn default() -> Self {
        Self {
            scan: Rle2ScanScratch::default(),
            mtf: Rle2MtfScratch::default(),
            col_fallback: Rle2MtfScratch::default(),
            open: open_core::Kernel::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl Rle2Worker {
    pub fn heap_breakdown(&self) -> HeapBreakdown {
        self.open.heap_breakdown(self.bwt_out.capacity())
    }

    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: Rle2Config,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let max_len = (level as usize) * 100_000;
        let orig_ptr_peek = peek_orig_ptr(data, start_bit);
        let cycle_fused = cfg.open_cfg.cycle_walk.is_some();

        let (item, finished, bailed_early, started_col) = {
            let parts = self.open.stream_parts(out, max_len);
            let mut sink = Rle2OpenSink::new(
                &mut self.mtf,
                Some(parts),
                orig_ptr_peek,
                cfg.open_cfg,
                cfg.strategy,
                cfg.emit_mode,
                false,
            );
            let item = read_item_rle2(data, start_bit, level, &mut self.scan, &mut sink)?;
            let bailed = sink.bailed_early;
            let started = sink.started_column;
            let fin = sink.finish();
            (item, fin, bailed, started)
        };

        let meta = match item {
            Rle2Item::Block(m) => m,
            Rle2Item::End { .. } => {
                out.clear();
                return Err(ErrorKind::BadBlockMagic);
            }
        };

        let n = self.mtf.total_rows;
        if n == 0 {
            out.clear();
            let actual = crc::crc32(out, self.kernels);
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
                        self.mtf.cap127_recs,
                        cfg.open_cfg,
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
                                cfg,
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
                        self.mtf.cap127_recs,
                        cfg.open_cfg,
                        &mut self.bwt_out,
                    ) {
                        routes.blocks_open_streamed += 1;
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        routes.blocks_chimeric_fallback += 1;
                        self.cold_chimeric_fallback(
                            data,
                            start_bit,
                            level,
                            cfg,
                            meta.orig_ptr,
                            out,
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
                self.finish_column_into_out(meta.orig_ptr, out)?;
            }
            StreamFinished::MaxRunsReady => {
                if cycle_fused {
                    let opened_crc =
                        if open_cap(self.mtf.cap127_recs, n, meta.orig_ptr, cfg.open_cfg.limit)
                            .is_some()
                        {
                            self.open.run_from_maxruns_rle_crc(
                                &self.mtf.maximal,
                                true,
                                self.mtf.cap127_recs,
                                n,
                                meta.orig_ptr,
                                cfg.open_cfg,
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
                        expand_maxruns_to_ll_and_counts(
                            &self.mtf.maximal,
                            n,
                            &mut self.mtf.ll,
                            &mut self.mtf.counts,
                        );
                        self.finish_column_into_out(meta.orig_ptr, out)?;
                    }
                } else {
                    out.clear();
                    let opened =
                        open_cap(self.mtf.cap127_recs, n, meta.orig_ptr, cfg.open_cfg.limit)
                            .is_some()
                            && self.open.run_from_maxruns(
                                &self.mtf.maximal,
                                true,
                                self.mtf.cap127_recs,
                                n,
                                meta.orig_ptr,
                                cfg.open_cfg,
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
                        expand_maxruns_to_ll_and_counts(
                            &self.mtf.maximal,
                            n,
                            &mut self.mtf.ll,
                            &mut self.mtf.counts,
                        );
                        self.finish_column_into_out(meta.orig_ptr, out)?;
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
    fn finish_column_into_out(
        &mut self,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        if self
            .seg
            .invert_in_place(&mut self.mtf.ll, &self.mtf.counts, orig_ptr)
        {
            rle::unrle(&self.mtf.ll, out, self.kernels)?;
        } else {
            self.bwt_out.clear();
            self.seg
                .invert(&self.mtf.ll, &self.mtf.counts, orig_ptr, &mut self.bwt_out);
            rle::unrle(&self.bwt_out, out, self.kernels)?;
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
        cfg: Rle2Config,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), ErrorKind> {
        let mut sink = Rle2OpenSink::new(
            &mut self.col_fallback,
            None,
            orig_ptr,
            cfg.open_cfg,
            cfg.strategy,
            cfg.emit_mode,
            true,
        );
        let _ = read_item_rle2(data, start_bit, level, &mut self.scan, &mut sink)?;
        let _ = sink.finish();
        if self.seg.invert_in_place(
            &mut self.col_fallback.ll,
            &self.col_fallback.counts,
            orig_ptr,
        ) {
            rle::unrle(&self.col_fallback.ll, out, self.kernels)?;
        } else {
            self.bwt_out.clear();
            self.seg.invert(
                &self.col_fallback.ll,
                &self.col_fallback.counts,
                orig_ptr,
                &mut self.bwt_out,
            );
            rle::unrle(&self.bwt_out, out, self.kernels)?;
        }
        Ok(())
    }
}

#[inline]
fn expand_maxruns_to_ll_and_counts(
    maximal: &[u32],
    n: usize,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) {
    ll.clear();
    if ll.capacity() < n {
        ll.reserve(n - ll.capacity());
    }
    *counts = [0u32; 256];
    for &packed in maximal {
        let c = (packed >> 24) as u8;
        let w = (packed & 0x00FF_FFFF) as usize;
        counts[c as usize] += w as u32;
        let cur = ll.len();
        ll.resize(cur + w, c);
    }
}

/// Sequential end-to-end decoder delivering exact uncompressed bytes into `sink`.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    arm: ArmKind,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    match arm {
        ArmKind::Shipped => {
            let t0 = Instant::now();
            let mut rdr = mibz2::BzReader::new(data);
            let mut buf = [0u8; 64 * 1024];
            loop {
                match rdr.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => sink(&buf[..n]),
                    Err(e) => {
                        if let Some(inner) =
                            e.get_ref().and_then(|e| e.downcast_ref::<mibz2::Error>())
                        {
                            return Err(inner.kind.clone());
                        }
                        return Err(ErrorKind::Truncated);
                    }
                }
            }
            let ns = t0.elapsed().as_nanos() as u64;
            Ok(PipelineStats {
                decode_ns: ns,
                total_ns: ns,
                streams: 1,
                ..PipelineStats::default()
            })
        }
        ArmKind::Ref2391(cfg) => ref_decode_seq_sink(data, RefBlockEngine::FusedStream(cfg), sink),
        ArmKind::Rle2Composed(cfg) => decode_rle2_seq_sink(data, cfg, sink),
    }
}

pub fn decode_rle2_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: Rle2Config,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut level = parse_stream_header(data, 0)?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut worker = Rle2Worker::default();
    let mut out = Vec::new();
    let mut stats = PipelineStats {
        streams: 1,
        ..PipelineStats::default()
    };

    loop {
        if let Some((stored_crc, end_bit)) = check_end_magic(data, cur_bit) {
            if stored_crc != combined_crc {
                return Err(ErrorKind::StreamCrc {
                    stored: stored_crc,
                    computed: combined_crc,
                });
            }
            let next_byte = end_bit.div_ceil(8) as usize;
            if next_byte >= data.len() {
                break;
            }
            if data[next_byte..].starts_with(b"BZh") {
                level = parse_stream_header(data, next_byte)?;
                cur_bit = (next_byte as u64) * 8 + 32;
                combined_crc = 0;
                stats.streams += 1;
                continue;
            }
            return Err(ErrorKind::TrailingData);
        }

        let dm = worker.decode_block(data, cur_bit, level, cfg, &mut out, &mut stats.routes)?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&out);
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    stats.peak_heap = worker.heap_breakdown();
    let ns = t_total.elapsed().as_nanos() as u64;
    stats.decode_ns = ns;
    stats.total_ns = ns;
    Ok(stats)
}
