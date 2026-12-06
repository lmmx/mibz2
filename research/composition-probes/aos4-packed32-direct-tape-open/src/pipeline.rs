#![forbid(unsafe_code)]
//! End-to-end paid decoder pipelines:
//! - `FusedWorker` (exact `#2391` `V2MaximalSink` + `StreamOpenSink` + `open_core::Kernel` + `Segmented`)
//! - `decode_seq_sink` (1T warm/COLD64M sequential decoder)
//! - `decode_seq_cold16_sink` (1T 16-slot cold output-ring stress decoder)
//! - `decode_overlapping_2391_sink` (exact `#2391` overlapping pool for `C1_2391` parallel & `VmHWM` control)

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

use crate::open_core::{self, HeapBreakdown, OpenConfig, PreparedOpenBlock};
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

/// Concurrency gate limiting simultaneous large (`n >= 65_536`) `Segmented` walks inside L3-bounded pool.
pub struct SegGate {
    limit: usize,
    active: Mutex<usize>,
    cv: Condvar,
}

impl SegGate {
    pub fn new(limit: usize) -> Self {
        Self {
            limit: limit.max(1),
            active: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    pub fn acquire(&self) -> SegPermit<'_> {
        let mut g = self.active.lock().unwrap();
        while *g >= self.limit {
            g = self.cv.wait(g).unwrap();
        }
        *g += 1;
        SegPermit { gate: self }
    }
}

pub struct SegPermit<'a> {
    gate: &'a SegGate,
}

impl Drop for SegPermit<'_> {
    fn drop(&mut self) {
        let mut g = self.gate.active.lock().unwrap();
        *g = g.saturating_sub(1);
        self.gate.cv.notify_one();
    }
}

#[derive(Clone, Debug, Default)]
pub struct PipelineStats {
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub workers_spawned: usize,
    pub routes: RouteStats,
    pub peak_heap: HeapBreakdown,
}

impl PipelineStats {
    pub(crate) fn merge_routes(&mut self, r: &RouteStats) {
        self.routes.blocks_open_streamed += r.blocks_open_streamed;
        self.routes.blocks_open_maxruns += r.blocks_open_maxruns;
        self.routes.blocks_col_initial += r.blocks_col_initial;
        self.routes.blocks_col_early_bailout += r.blocks_col_early_bailout;
        self.routes.blocks_sparse_segmented += r.blocks_sparse_segmented;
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

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let (meta, finished, bailed_early, started_col) = {
            let parts = if cfg.build.is_priv_outq() {
                StreamPartsKind::Deferred(self.open.deferred_private_outq_parts(bound))
            } else if cfg.build.is_deferred() {
                StreamPartsKind::Deferred(self.open.deferred_stream_parts(
                    out,
                    bound,
                    cfg.build.is_smart_outq_floor(),
                ))
            } else {
                StreamPartsKind::Eager(self.open.stream_parts(out, bound))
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
                let res = if cfg.build.is_priv_outq() {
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
                        self.cold_chimeric_fallback(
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
                self.finish_column_into_out(meta.orig_ptr, out, seg_gate)?;
            }
            StreamFinished::MaxRunsReady => {
                let opened_crc =
                    if open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some() {
                        if cfg.build.is_priv_outq() {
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
                    self.finish_column_into_out(meta.orig_ptr, out, seg_gate)?;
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
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<(), ErrorKind> {
        let _permit = if self.v2.ll.len() >= 65_536 {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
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
        seg_gate: Option<&Arc<SegGate>>,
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
        let _permit = if self.col_fallback.ll.len() >= 65_536 {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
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

    /// Snapshot Open block `edges` + word table after `Pass1 + Induced + Wire` for bit-exact unit tests.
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
            let parts =
                StreamPartsKind::Deferred(self.open.deferred_stream_parts(out, bound, false));
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            (meta, sink.finish())
        };
        let n = self.v2.total_rows;
        let prepared = match finished {
            StreamFinished::Slot4Done(done) => self.open.prepare_stream_block(
                done,
                n,
                meta.orig_ptr,
                self.v2.cap_127_recs,
                cfg,
                &out[..],
                meta.crc,
            ),
            _ => None,
        };
        Ok((
            DecodedMeta {
                end_bit: meta.end_bit,
                crc: meta.crc,
            },
            prepared,
        ))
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

/// 1T sequential decoder (single reusable output buffer; skips `.clear()` when `NoClearOutq`).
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
        workers_spawned: 1,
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
            None,
        )?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(&buf);
        if !cfg.build.skips_slot_clear() {
            buf.clear();
        }
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    stats.peak_heap = fw.heap_breakdown();
    Ok(stats)
}

/// 1T cold-16-slot output-ring stress decoder: rotates across 16 distinct 1 MiB output buffers
/// simulating 16 in-flight pool slots where `out` arrives cold from L3/DRAM on every block.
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
        workers_spawned: 1,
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
        let dm = fw.decode_block(
            data,
            cur_bit,
            stream_level,
            cfg,
            buf,
            &mut stats.routes,
            None,
        )?;
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        sink(buf);
        if !cfg.build.skips_slot_clear() {
            buf.clear();
        }
        stats.real_blocks += 1;
        cur_bit = dm.end_bit;
    }

    stats.peak_heap = fw.heap_breakdown();
    Ok(stats)
}

struct Completed2391 {
    level: u32,
    res: Result<DecodedMeta, ErrorKind>,
    buf: Vec<u8>,
}

struct Shared2391 {
    jobs: VecDeque<(u64, u32)>,
    inflight: HashSet<u64>,
    done: HashMap<u64, Completed2391>,
    free_bufs: Vec<Vec<u8>>,
    live_slots: usize,
    scanned_up_to_bit: u64,
    scan_done: bool,
    workers_done: usize,
    aborted: bool,
}

/// Exact `#2391` overlapping pool (dedicated scanner thread, `max_inflight = (t*4).max(8)`,
/// uncapped ready bytes, no `SegGate`) used as the `C1_2391` parallel & `VmHWM` control.
pub fn decode_overlapping_2391_sink<F: FnMut(&[u8])>(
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
    let skip_clear = cfg.build.skips_slot_clear();

    let shared = Mutex::new(Shared2391 {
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
        workers_spawned: n_threads,
        ..PipelineStats::default()
    };
    let mut thread_routes = vec![RouteStats::default(); n_threads];
    let mut worker_heaps = vec![HeapBreakdown::default(); n_threads];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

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
                    if h.bit > st.scanned_up_to_bit {
                        st.scanned_up_to_bit = h.bit;
                        cv_done_ref.notify_one();
                    }
                    while st.live_slots >= max_inflight && !st.aborted {
                        st = cv_space_ref.wait(st).unwrap();
                    }
                    if st.aborted {
                        return;
                    }
                    st.jobs.push_back((h.bit, cur_level));
                    st.inflight.insert(h.bit);
                    st.live_slots += 1;
                    last_enqueued_bit = h.bit;
                    cv_job_ref.notify_one();
                }

                let safe_bit = (byte_end.saturating_sub(8) as u64) * 8;
                {
                    let mut st = shared_ref.lock().unwrap();
                    if st.aborted {
                        return;
                    }
                    if safe_bit > st.scanned_up_to_bit {
                        st.scanned_up_to_bit = safe_bit;
                        cv_done_ref.notify_one();
                    }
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
                                *heap_slot = fw.heap_breakdown();
                                cv_done_ref.notify_all();
                                return;
                            }
                            if let Some((sb, lvl)) = st.jobs.pop_front() {
                                let buf = st.free_bufs.pop().unwrap_or_default();
                                break (sb, lvl, buf);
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

                    let res = fw.decode_block(data, sb, lvl, cfg, &mut buf, rt, None);

                    let mut st = shared_ref.lock().unwrap();
                    st.inflight.remove(&sb);
                    if st.aborted {
                        st.workers_done += 1;
                        *heap_slot = fw.heap_breakdown();
                        cv_done_ref.notify_all();
                        return;
                    }
                    st.done.insert(
                        sb,
                        Completed2391 {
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
                let maybe_slot = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        let stale_keys: Vec<u64> =
                            st.done.keys().copied().filter(|&k| k < cur_bit).collect();
                        for k in stale_keys {
                            if let Some(mut old) = st.done.remove(&k) {
                                if !skip_clear {
                                    old.buf.clear();
                                }
                                st.free_bufs.push(old.buf);
                                st.live_slots = st.live_slots.saturating_sub(1);
                                stats.false_magics_rejected += 1;
                            }
                        }
                        if st.live_slots < max_inflight {
                            cv_space_ref.notify_all();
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
                                if !skip_clear {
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
                        if !skip_clear {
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
                    None,
                ) {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&fallback_buf);
                        if !skip_clear {
                            fallback_buf.clear();
                        }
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
    for rt in &thread_routes {
        stats.merge_routes(rt);
    }
    for h in &worker_heaps {
        if h.total() > stats.peak_heap.total() {
            stats.peak_heap = *h;
        }
    }
    Ok(stats)
}
