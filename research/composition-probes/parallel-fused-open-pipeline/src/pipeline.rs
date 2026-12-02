#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines uniting:
//! - Parallel 48-bit magic finding (`Avx2` 5.4 GB/s or `SafeF4` 3.5 GB/s) + exact bit-chain verifier
//! - `C1_par_unfused`: parallel magic-indexed scan + unfused `mibz2` (`Vec<u16>` + `OpenCells`)
//! - `P1_maxruns_open`: zero-`Vec<u16>` `V2MaximalSink` -> direct maximal-run `OpenKernel` / `Segmented`
//! - `P2_stream_open_bailout`: zero-`Vec<u16>`, zero-`CAP=127`, zero-`Vec<u32>` (post-prefix)
//!   `StreamOpenSink` -> `OutQ16` + 4-lane forward walk with 32 KiB prefix-probed zero-replay
//!   bailout to `DirectColumn -> Segmented` (+ exact cold chimeric fallback)
//! - `P3_par_fused_open_vec` & `P3_par_fused_open_sink`: bounded-window parallel multi-scanner
//!   with recycled per-worker scratch and recycled block buffers.

use crate::open_core;
use crate::stream_open::{
    expand_maxruns_to_ll, open_cap, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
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
    /// 5.4 GB/s AVX2 bit-unaligned 48-bit finder (`fused_scan_mtf::magic::find_magics`).
    Avx2,
    /// 3.5 GB/s `#![forbid(unsafe_code)]` stride-4 finder (`parallel_bitstream_scan::finder`).
    SafeF4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockEngine {
    /// Unfused `mibz2` (`read_item_with_scratch` -> `Vec<u16>` -> `OpenCells`).
    UnfusedOpen,
    /// `P1`: zero-`Vec<u16>` `V2MaximalSink` (`Vec<u32>` maximal runs) -> `open_core::Kernel` / `FastSeg`.
    P1MaxRunsOpen,
    /// `P2`: zero-`Vec<u16>`, zero-`Vec<u32>` (Open) `StreamOpenSink` + `FastSeg` on non-Open runs.
    P2StreamOpenBailout,
}

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub finder_ns: u64,
    pub decode_ns: u64,
    pub join_ns: u64,
    pub total_ns: u64,
    pub block_candidates: usize,
    pub end_candidates: usize,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub routes: RouteStats,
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

/// Reusable per-worker scratch for `P1` and `P2`. Zero per-block heap allocations after warmup.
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

/// Reusable per-worker scratch for `C1_par_unfused` control.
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
    /// Decode one block using `P1_maxruns_open` into `out` (cleared and overwritten).
    pub fn decode_block_p1(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let meta = match read_item_fused(data, start_bit, level, &mut self.scan, &mut self.v2)? {
            FusedItem::Block(m) => m,
            FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
        };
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
            return Ok(DecodedMeta {
                end_bit: meta.end_bit,
                crc: meta.crc,
            });
        }
        if meta.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        if self.v2.route == BlockRoute::Column {
            routes.blocks_col_initial += 1;
            self.finish_column_into_out(meta.orig_ptr, out)?;
        } else {
            let opened = self.open.run_from_maxruns(
                &self.v2.maximal,
                self.v2.injective,
                self.v2.cap_127_recs,
                n,
                meta.orig_ptr,
                &mut self.bwt_out,
            );
            if opened {
                routes.blocks_open_maxruns += 1;
                rle::unrle(&self.bwt_out, out, self.kernels)?;
            } else {
                routes.blocks_sparse_segmented += 1;
                expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                self.finish_column_into_out(meta.orig_ptr, out)?;
            }
        }

        let actual = crc::crc32(out, self.kernels);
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

    /// Decode one block using `P2_stream_open_bailout` into `out` (cleared and overwritten).
    pub fn decode_block_p2(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let (meta, finished, bailed_early, started_col) = {
            let parts = self.open.stream_parts(&mut self.bwt_out, bound);
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p);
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
            return Ok(DecodedMeta {
                end_bit: meta.end_bit,
                crc: meta.crc,
            });
        }
        if meta.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        match finished {
            StreamFinished::OpenPassDone(done) => {
                if self.open.finish_stream(
                    done,
                    n,
                    meta.orig_ptr,
                    self.v2.cap_127_recs,
                    &mut self.bwt_out,
                ) {
                    routes.blocks_open_streamed += 1;
                    rle::unrle(&self.bwt_out, out, self.kernels)?;
                } else {
                    // Rare chimeric block: entered DirectOpenPass1 but overflowed `OpenCells::cap`.
                    // Exact cold fallback: re-decode this single block directly into `ForceColumn`.
                    routes.blocks_chimeric_fallback += 1;
                    self.cold_chimeric_fallback(data, start_bit, level, meta.orig_ptr, out)?;
                }
            }
            StreamFinished::ColumnReady => {
                if bailed_early {
                    routes.blocks_col_early_bailout += 1;
                } else if started_col {
                    routes.blocks_col_initial += 1;
                }
                self.finish_column_into_out(meta.orig_ptr, out)?;
            }
            StreamFinished::MaxRunsReady => {
                let opened = open_cap(self.v2.cap_127_recs, n, meta.orig_ptr).is_some()
                    && self.open.run_from_maxruns(
                        &self.v2.maximal,
                        self.v2.injective,
                        self.v2.cap_127_recs,
                        n,
                        meta.orig_ptr,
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
                    self.finish_column_into_out(meta.orig_ptr, out)?;
                }
            }
        }

        let actual = crc::crc32(out, self.kernels);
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
    fn finish_column_into_out(&mut self, orig_ptr: u32, out: &mut Vec<u8>) -> Result<(), ErrorKind> {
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
        let _ = read_item_fused(data, start_bit, level, &mut self.scan, &mut self.col_fallback)?;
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

impl UnfusedWorker {
    /// Decode one block using shipped unfused `mibz2` (`read_item_with_scratch` + `OpenCells`).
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

/// Sequential single-thread decode (`P1_maxruns_open` or `P2_stream_open_bailout`) with zero
/// magic finder overhead — isolates pure cross-stage fusion gain at `t = 1`.
pub fn decode_seq(
    data: &[u8],
    engine: BlockEngine,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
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
                BlockEngine::P1MaxRunsOpen => {
                    fw.decode_block_p1(data, bit, level, &mut block_buf, &mut stats.routes)?
                }
                BlockEngine::P2StreamOpenBailout => {
                    fw.decode_block_p2(data, bit, level, &mut block_buf, &mut stats.routes)?
                }
            };
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            out.extend_from_slice(&block_buf);
            stats.real_blocks += 1;
            bit = dm.end_bit;
        }
    }
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok((out, stats))
}

/// Sequential streaming sink decode (`P1` or `P2`), recycling a single output buffer across blocks.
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
                BlockEngine::P1MaxRunsOpen => {
                    fw.decode_block_p1(data, bit, level, &mut block_buf, &mut stats.routes)?
                }
                BlockEngine::P2StreamOpenBailout => {
                    fw.decode_block_p2(data, bit, level, &mut block_buf, &mut stats.routes)?
                }
            };
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&block_buf);
            stats.real_blocks += 1;
            bit = dm.end_bit;
        }
    }
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok(stats)
}

/// Bounded-window parallel multi-scanner decoder (`C1_par_unfused` or `P3_par_fused_open_sink`)
/// with recycled per-window buffers (eliminating `Vec::drop` and whole-file `Vec` realloc storms),
/// exact `O(blocks)` bit-chain reconciliation, false-magic rejection, and exact `ErrorKind` parity.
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

    // Bounded window pool with dynamic 1-block work stealing (`AtomicUsize` + uncontended
    // per-slot `Mutex`, 100% `#![forbid(unsafe_code)]`), eliminating static `4 vs 3` straggler
    // imbalance while recycling `Vec<u8>` buffers across windows (bounded RSS).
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

    // Persistent worker states reused across ALL windows!
    let mut fused_workers: Vec<FusedWorker> =
        (0..n_threads).map(|_| FusedWorker::default()).collect();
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
                    for slot_m in active_slots {
                        let mut slot = slot_m.lock().unwrap();
                        let (sb, lvl) = (slot.start_bit, slot.level);
                        slot.res = match engine {
                            BlockEngine::UnfusedOpen => {
                                unfused_workers[0].decode_block(data, sb, lvl, &mut slot.buf)
                            }
                            BlockEngine::P1MaxRunsOpen => {
                                fused_workers[0].decode_block_p1(data, sb, lvl, &mut slot.buf, &mut r)
                            }
                            BlockEngine::P2StreamOpenBailout => {
                                fused_workers[0].decode_block_p2(data, sb, lvl, &mut slot.buf, &mut r)
                            }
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
                                    if i >= win_len {
                                        break;
                                    }
                                    let mut slot = active_slots[i].lock().unwrap();
                                    let (sb, lvl) = (slot.start_bit, slot.level);
                                    slot.res = uw.decode_block(data, sb, lvl, &mut slot.buf);
                                });
                            }
                        }
                        BlockEngine::P1MaxRunsOpen => {
                            for (fw, rt) in
                                fused_workers.iter_mut().zip(thread_routes.iter_mut())
                            {
                                let next_ref = &next_idx;
                                s.spawn(move || loop {
                                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                                    if i >= win_len {
                                        break;
                                    }
                                    let mut slot = active_slots[i].lock().unwrap();
                                    let (sb, lvl) = (slot.start_bit, slot.level);
                                    slot.res = fw.decode_block_p1(data, sb, lvl, &mut slot.buf, rt);
                                });
                            }
                        }
                        BlockEngine::P2StreamOpenBailout => {
                            for (fw, rt) in
                                fused_workers.iter_mut().zip(thread_routes.iter_mut())
                            {
                                let next_ref = &next_idx;
                                s.spawn(move || loop {
                                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                                    if i >= win_len {
                                        break;
                                    }
                                    let mut slot = active_slots[i].lock().unwrap();
                                    let (sb, lvl) = (slot.start_bit, slot.level);
                                    slot.res = fw.decode_block_p2(data, sb, lvl, &mut slot.buf, rt);
                                });
                            }
                        }
                    });
                    for r in &thread_routes {
                        stats.merge_routes(r);
                    }
                }
            }
        }

        // Exact bit-chain verification at `cur_bit`.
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

        // Not in pre-decoded window: either END_MAGIC, stream transition, level mismatch, or error.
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

        // Genuine block (e.g. level changed after false END_MAGIC guess) or malformed header.
        let dm = match engine {
            BlockEngine::UnfusedOpen => {
                fallback_uw.decode_block(data, cur_bit, stream_level, &mut fallback_buf)?
            }
            BlockEngine::P1MaxRunsOpen => fallback_fw.decode_block_p1(
                data,
                cur_bit,
                stream_level,
                &mut fallback_buf,
                &mut stats.routes,
            )?,
            BlockEngine::P2StreamOpenBailout => fallback_fw.decode_block_p2(
                data,
                cur_bit,
                stream_level,
                &mut fallback_buf,
                &mut stats.routes,
            )?,
        };
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&fallback_buf);
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    // Account for any trailing unconsumed false candidates past final stream end.
    while cand_cursor < candidates.len() {
        stats.false_magics_rejected += 1;
        cand_cursor += 1;
    }

    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    let _ = Ordering::Relaxed;
    Ok(stats)
}

/// Bounded-window parallel multi-scanner returning `Vec<u8>` (matched against `mibz2::decode_parallel`).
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
