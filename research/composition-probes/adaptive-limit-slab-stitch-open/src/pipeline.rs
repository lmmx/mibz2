#![forbid(unsafe_code)]
//! End-to-end paid 1T decoder pipelines comparing:
//! - `BlockEngine::ShippedOpen`: shipped `mibz2::decode_with::<OpenCells>` (unfused `Vec<u16>` + `Runs`)
//! - `BlockEngine::FusedStream(cfg)`: chunk-streamed `Huffman -> L1d MTF -> Slot4 OutQ16(LimitPolicy)`
//!   + zero-heap `OverlaidAos6` endpoint + `W4` walk (`StandardStitch` or `FusedSlabRleCrc`).

use crate::open_core::{
    self, compute_adaptive_limits, BlockCensus, HeapBreakdown, LimitPolicy, OpenConfig,
    ResolvedLimits,
};
use crate::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum BlockEngine {
    ShippedOpen,
    FusedStream(OpenConfig),
}

#[derive(Clone, Debug, Default)]
pub struct DecodeStats {
    pub blocks: usize,
    pub decoded_bytes: usize,
    pub routes: RouteStats,
    pub peak_heap: HeapBreakdown,
    pub census: Vec<BlockCensus>,
}

pub struct FusedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    col_fallback: V2MaximalSink,
    open: open_core::Kernel,
    seg: Segmented,
    bwt_out: Vec<u8>,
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
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl FusedWorker {
    pub fn heap_breakdown(&self) -> HeapBreakdown {
        self.open.heap_breakdown()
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
        census_out: Option<&mut BlockCensus>,
    ) -> Result<(u64, u32), ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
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
        out.clear();
        if n == 0 {
            let actual = crc::crc32(&[], self.kernels);
            if actual != meta.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: meta.crc,
                    computed: actual,
                });
            }
            return Ok((meta.end_bit, meta.crc));
        }
        if meta.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        let actual = match finished {
            StreamFinished::OpenPassDone(done) => {
                if let Some(block_crc) = self.open.finish_stream_emit(
                    done,
                    n,
                    meta.orig_ptr,
                    self.v2.cap_127_recs,
                    cfg.emit,
                    &mut self.bwt_out,
                    out,
                    self.kernels,
                    census_out,
                )? {
                    routes.blocks_open_streamed += 1;
                    block_crc
                } else {
                    routes.blocks_chimeric_fallback += 1;
                    self.cold_chimeric_fallback(data, start_bit, level, meta.orig_ptr, out)?;
                    crc::crc32(out, self.kernels)
                }
            }
            StreamFinished::ColumnReady => {
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                self.finish_column_into_out(meta.orig_ptr, out)?;
                crc::crc32(out, self.kernels)
            }
            StreamFinished::MaxRunsReady => {
                let resolved = match cfg.limit_policy {
                    LimitPolicy::Uniform(l) => ResolvedLimits::Uniform(l),
                    LimitPolicy::PerByte(t) => ResolvedLimits::PerByte(t),
                    LimitPolicy::AdaptiveChunk0(rule) => {
                        ResolvedLimits::PerByte(compute_adaptive_limits(&self.v2.maximal, rule))
                    }
                };
                let maybe_crc = if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr).is_some() {
                    self.open.run_from_maxruns_emit(
                        &self.v2.maximal,
                        self.v2.injective,
                        self.v2.cap_127_recs,
                        n,
                        meta.orig_ptr,
                        resolved,
                        cfg.emit,
                        &mut self.bwt_out,
                        out,
                        self.kernels,
                        census_out,
                    )?
                } else {
                    None
                };
                if let Some(block_crc) = maybe_crc {
                    routes.blocks_open_maxruns += 1;
                    block_crc
                } else {
                    if bailed_early {
                        routes.blocks_col_early_bailout += 1;
                    } else {
                        routes.blocks_sparse_segmented += 1;
                    }
                    expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                    self.finish_column_into_out(meta.orig_ptr, out)?;
                    crc::crc32(out, self.kernels)
                }
            }
        };

        if actual != meta.crc {
            return Err(ErrorKind::BlockCrc {
                stored: meta.crc,
                computed: actual,
            });
        }
        Ok((meta.end_bit, meta.crc))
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
            rle::unrle(&self.v2.ll, out, self.kernels)
        } else {
            self.bwt_out.clear();
            self.seg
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

/// Decode a complete multi-stream `.bz2` buffer block-by-block into a sink callback
/// (zero full-corpus output Vec allocation, matching `BzReader` streaming memory discipline).
pub fn decode_stream_sink(
    data: &[u8],
    engine: BlockEngine,
    collect_census: bool,
    mut sink: impl FnMut(&[u8]),
) -> Result<DecodeStats, ErrorKind> {
    match engine {
        BlockEngine::ShippedOpen => {
            use mibz2::stream::{Event, Scanner, SliceSource};
            use mibz2::{decode_block, Scratch};
            let k = Kernels::detect();
            let mut sc = Scanner::new(SliceSource(data));
            let mut syms = Vec::new();
            let mut scratch = Scratch::<OpenCells>::default();
            let mut out = Vec::new();
            let mut stats = DecodeStats::default();
            loop {
                match sc.next(syms).map_err(|e| e.kind)? {
                    Event::Block { symbols, .. } => {
                        out.clear();
                        decode_block(&symbols, k, &mut scratch, &mut out)?;
                        sink(&out);
                        stats.blocks += 1;
                        stats.decoded_bytes += out.len();
                        syms = symbols.syms;
                    }
                    Event::Done => return Ok(stats),
                }
            }
        }
        BlockEngine::FusedStream(cfg) => {
            let mut worker = FusedWorker::default();
            let mut out = Vec::new();
            let mut stats = DecodeStats::default();
            let mut pos_bytes = 0usize;
            if data.is_empty() {
                return Err(ErrorKind::Empty);
            }
            while pos_bytes < data.len() {
                if pos_bytes + 4 > data.len() {
                    return Err(if pos_bytes == 0 {
                        ErrorKind::NotBz2
                    } else {
                        ErrorKind::TrailingData
                    });
                }
                let hdr = &data[pos_bytes..pos_bytes + 4];
                if &hdr[..3] != b"BZh" || !(b'1'..=b'9').contains(&hdr[3]) {
                    return Err(if pos_bytes == 0 {
                        ErrorKind::NotBz2
                    } else {
                        ErrorKind::TrailingData
                    });
                }
                let level = (hdr[3] - b'0') as u32;
                let mut bit = ((pos_bytes + 4) as u64) * 8;
                let mut combined = 0u32;
                loop {
                    if bit + 48 > (data.len() as u64) * 8 {
                        return Err(ErrorKind::Truncated);
                    }
                    let mut br = Bits::at(data, bit);
                    let magic = ((br.bits(24) as u64) << 24) | (br.bits(24) as u64);
                    if magic == mibz2::block::END_MAGIC {
                        if bit + 80 > (data.len() as u64) * 8 {
                            return Err(ErrorKind::Truncated);
                        }
                        let stored = br.bits(32);
                        if stored != combined {
                            return Err(ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            });
                        }
                        let end_bit = bit + 80;
                        pos_bytes = end_bit.div_ceil(8) as usize;
                        break;
                    }
                    if magic != mibz2::block::BLOCK_MAGIC {
                        return Err(ErrorKind::BadBlockMagic);
                    }
                    let mut c_slot = BlockCensus::default();
                    let (end_bit, block_crc) = worker.decode_block(
                        data,
                        bit,
                        level,
                        cfg,
                        &mut out,
                        &mut stats.routes,
                        if collect_census {
                            Some(&mut c_slot)
                        } else {
                            None
                        },
                    )?;
                    sink(&out);
                    stats.blocks += 1;
                    stats.decoded_bytes += out.len();
                    if collect_census && c_slot.n > 0 {
                        stats.census.push(c_slot);
                    }
                    combined = combined.rotate_left(1) ^ block_crc;
                    bit = end_bit;
                }
            }
            stats.peak_heap = worker.heap_breakdown();
            Ok(stats)
        }
    }
}

/// Decode a complete `.bz2` buffer into a single `Vec<u8>` (for parity & unit tests).
pub fn decode_stream_vec(
    data: &[u8],
    engine: BlockEngine,
) -> Result<(Vec<u8>, DecodeStats), ErrorKind> {
    let mut all = Vec::new();
    let stats = decode_stream_sink(data, engine, false, |chunk| all.extend_from_slice(chunk))?;
    Ok((all, stats))
}
