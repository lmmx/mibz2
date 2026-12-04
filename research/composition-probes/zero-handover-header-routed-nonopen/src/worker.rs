#![forbid(unsafe_code)]
//! Dual-route zero-handover worker (`DualRouteWorker`):
//! - **Mechanism M1 (`header-mass-prehuff-nonopen-route`):**
//!   Classifies each block from its ~100-300 B bzip2 header *before* Huffman decoding or any
//!   `out.resize(bound + INLINE, 0)` allocation:
//!   * `HeaderRoute::NonOpenRuns` -> dispatches directly inside the zero-handover worker to
//!     production `mibz2::block::read_item_with_scratch` (BMI2 10-bit/triple-gate Huffman)
//!     -> `mibz2::runs::front` (AVX2 `vptest` Pass 1) -> `mibz2::bwt::Segmented::invert_runs`
//!     (AVX2 `runs::fill` directly into `TVector` + 32-lane hardware-prefetched
//!     `walk_segments_room`, **zero `ll: Vec<u8>`**, **zero `v2.maximal`**, **zero `Open` scratch**),
//!     or `mibz2::mtf::mtf` -> `Segmented::invert_in_place` when `!runs::takes_runs(&block)`.
//!   * `HeaderRoute::OpenCandidate` / `HeaderRoute::Uncertain` -> enters the fused `#2391`
//!     `V2_a32_k12_{inllong,dual2inl}` `CO-L1RC` Open path (`0 B` `ScanScratch`/`Runs`/`Segmented`
//!     allocated on pure Open workers like real Wikidata).
//! - **Optional zero-memset `OutQ16` (`retain_out_len`):**
//!   When enabled, recycled output buffers keep their initialized length so `stream_parts`'s
//!   `out.resize(bound + INLINE, 0)` zeroes `0..=16` bytes instead of `900,016` bytes (`0 B`
//!   extra heap, `#![forbid(unsafe_code)]`).

use std::sync::Arc;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::open_core::{self, open_cap, OpenConfig, StreamPass};
use denser_anchor_quadspell_cycle_pool::pipeline::DecodedMeta;
use denser_anchor_quadspell_cycle_pool::stream_open::{
    expand_maxruns_to_ll, peek_orig_ptr, RouteStats, StreamFinished, StreamMode,
};
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::{crc, mtf, rle, ErrorKind, Kernels};
use zero_handover_high_concurrency_pipeline::worker::SegGate;

use crate::header_route::{classify_block_header, HeaderRoute, RoutePolicy};

/// Minimum block size that allocates/uses `Segmented` (smaller blocks use zero-bloat `small_lf`).
pub const MIN_SEG: usize = 65_536;

#[derive(Clone, Copy, Debug)]
pub struct DualWorkerConfig {
    pub open_cfg: OpenConfig,
    pub policy: RoutePolicy,
    /// If true, keep recycled `out` length intact for `OutQ16` zero-memset elision (`V6c`).
    pub retain_out_len: bool,
    /// If true, chimeric Open-overflow blocks also recover via `read_item_with_scratch` +
    /// `runs::front` + `Segmented::invert_runs` instead of `V2` + `ll` + `bwt::build`.
    pub chimeric_via_runs: bool,
    /// If true, when `HeaderRoute::NonOpenRuns` fires and `est_syms` suggests `!takes_runs`,
    /// still use `read_item_with_scratch` (exact `mibz2` path). If false, allow `ColumnDirect`
    /// fallback for high-entropy blocks (ablation knob).
    pub nonopen_always_read_item: bool,
}

impl DualWorkerConfig {
    /// M1 alone: pre-Huffman header routing into `read_item_with_scratch -> runs::front ->
    /// Segmented::invert_runs` + `#2391` `V2_a32_k12_inllong` Open (zero eager `out.resize`
    /// on Non-Open blocks; standard `out.clear()` on recycled slots).
    pub fn v1_hdr_runs_inllong(policy: RoutePolicy) -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            policy,
            retain_out_len: false,
            chimeric_via_runs: true,
            nonopen_always_read_item: true,
        }
    }

    /// M1 + M2: pre-Huffman header routing + `V2_a32_k12_dual2inl` + zero-memset recycled `OutQ16`.
    pub fn v2_hdr_dual_nomemset(policy: RoutePolicy) -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_dual2inl")
                .expect("V2_a32_k12_dual2inl"),
            policy,
            retain_out_len: true,
            chimeric_via_runs: true,
            nonopen_always_read_item: true,
        }
    }

    /// M1 + M2 with `inllong` speller + zero-memset recycled `OutQ16`.
    pub fn v2_hdr_inllong_nomemset(policy: RoutePolicy) -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            policy,
            retain_out_len: true,
            chimeric_via_runs: true,
            nonopen_always_read_item: true,
        }
    }

    /// Control: header routing disabled, matched `#2436` `inllong` behavior inside same driver.
    pub fn ctrl_no_hdr_inllong() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            policy: RoutePolicy::DISABLED,
            retain_out_len: false,
            chimeric_via_runs: false,
            nonopen_always_read_item: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DualHeapStats {
    pub open_bytes: usize,
    pub v2_maximal_bytes: usize,
    pub v2_ll_bytes: usize,
    pub scan_scratch_bytes: usize,
    pub syms_buf_bytes: usize,
    pub runs_buf_bytes: usize,
    pub nonopen_ll_bytes: usize,
    pub seg_allocated: bool,
}

impl DualHeapStats {
    pub fn total_bytes(&self) -> usize {
        self.open_bytes
            + self.v2_maximal_bytes
            + self.v2_ll_bytes
            + self.scan_scratch_bytes
            + self.syms_buf_bytes
            + self.runs_buf_bytes
            + self.nonopen_ll_bytes
    }

    pub fn max_with(&mut self, o: Self) {
        self.open_bytes = self.open_bytes.max(o.open_bytes);
        self.v2_maximal_bytes = self.v2_maximal_bytes.max(o.v2_maximal_bytes);
        self.v2_ll_bytes = self.v2_ll_bytes.max(o.v2_ll_bytes);
        self.scan_scratch_bytes = self.scan_scratch_bytes.max(o.scan_scratch_bytes);
        self.syms_buf_bytes = self.syms_buf_bytes.max(o.syms_buf_bytes);
        self.runs_buf_bytes = self.runs_buf_bytes.max(o.runs_buf_bytes);
        self.nonopen_ll_bytes = self.nonopen_ll_bytes.max(o.nonopen_ll_bytes);
        self.seg_allocated |= o.seg_allocated;
    }
}

#[derive(Clone, Debug, Default)]
pub struct DualRouteAnatomy {
    pub blocks_total: usize,
    pub blocks_hdr_nonopen_runs: usize,
    pub blocks_hdr_nonopen_mtf: usize,
    pub blocks_hdr_nonopen_small: usize,
    pub blocks_hdr_open_streamed: usize,
    pub blocks_hdr_open_maxruns: usize,
    pub blocks_hdr_open_fallback_seg: usize,
    pub blocks_hdr_open_chimeric: usize,
    pub ns_hdr_classify: u64,
    pub ns_nonopen_huff: u64,
    pub ns_nonopen_invert_rle_crc: u64,
    pub ns_open_huff_p1: u64,
    pub ns_open_finish: u64,
}

/// Adaptive streaming sink for `HeaderRoute::OpenCandidate` blocks.
struct OpenCandidateSink<'a> {
    v2: &'a mut V2MaximalSink,
    parts: Option<open_core::StreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    mode: StreamMode,
    bailed_early: bool,
    started_column: bool,
    prefix_rows: usize,
}

impl<'a> OpenCandidateSink<'a> {
    fn new(
        v2: &'a mut V2MaximalSink,
        parts: open_core::StreamParts<'a>,
        orig_ptr: u32,
        cfg: OpenConfig,
    ) -> Self {
        Self {
            v2,
            parts: Some(parts),
            pass: None,
            cfg,
            orig_ptr,
            max_len: 0,
            injective: true,
            mode: StreamMode::ProbePrefix,
            bailed_early: false,
            started_column: false,
            prefix_rows: 0,
        }
    }

    fn finish(mut self) -> StreamFinished {
        if let Some(pass) = self.pass.take() {
            StreamFinished::OpenPassDone(pass.finish())
        } else if self.mode == StreamMode::ColumnDirect {
            StreamFinished::ColumnReady
        } else {
            StreamFinished::MaxRunsReady
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut pass = StreamPass::from_parts(
            parts,
            self.orig_ptr,
            self.max_len as u32,
            cap_strips,
            self.cfg,
        );
        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
            256
        } else {
            512
        };
        for sub in self.v2.maximal.chunks(chunk_sz) {
            pass.push_batch(sub, self.injective, None);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
        self.mode = StreamMode::DirectOpenPass1;
    }
}

impl ChunkSink for OpenCandidateSink<'_> {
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
        self.bailed_early = false;

        let mut seen = [0u64; 4];
        let mut inj = cfg!(target_arch = "x86_64");
        if inj {
            for &b in &seq_to_unseq[..n_in_use.min(256)] {
                let word = (b >> 6) as usize;
                let bit = 1u64 << (b & 63);
                if (seen[word] & bit) != 0 {
                    inj = false;
                    break;
                }
                seen[word] |= bit;
            }
        }
        self.injective = inj;

        let est_syms = n_sel.saturating_mul(50);
        if self.v2.route == BlockRoute::Column
            || max_len > 900_000
            || est_syms * 100 >= max_len * 42
        {
            self.v2.route = BlockRoute::Column;
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
        } else if est_syms * 100 >= max_len * 32 {
            self.mode = StreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
        } else {
            self.mode = StreamMode::ProbePrefix;
            self.started_column = false;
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
            StreamMode::ColumnDirect | StreamMode::KeepMaxRuns => {
                self.v2.flush_chunk(chunk, len, patches, is_final)
            }
            StreamMode::DirectOpenPass1 => {
                debug_assert!(self.v2.maximal.is_empty());
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                if let Some(pass) = self.pass.as_mut() {
                    let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
                        256
                    } else {
                        512
                    };
                    for sub in self.v2.maximal.chunks(chunk_sz) {
                        pass.push_batch(sub, self.injective, None);
                    }
                }
                self.v2.maximal.clear();
                Ok(())
            }
            StreamMode::ProbePrefix => {
                let prev_len = self.v2.maximal.len();
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                for &packed in &self.v2.maximal[prev_len..] {
                    self.prefix_rows += (packed & 0x00FF_FFFF) as usize;
                }
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    let cap127 = self.v2.cap_127_recs;
                    if cap127 * 100 >= self.prefix_rows * 28 {
                        self.mode = StreamMode::KeepMaxRuns;
                        self.bailed_early = true;
                    } else {
                        self.promote_prefix_to_open_stream();
                    }
                }
                Ok(())
            }
        }
    }
}

pub struct DualRouteWorker {
    // Open path scratch (lazy: never touched on pure Non-Open workers)
    fused_scan: Option<Box<FusedScanScratch>>,
    v2: Option<Box<V2MaximalSink>>,
    open: Option<Box<open_core::Kernel>>,
    // Non-Open path scratch (lazy: never allocated on pure Open workers like Wikidata)
    prod_scan: Option<Box<ScanScratch>>,
    syms_buf: Vec<u16>,
    runs_buf: Option<Runs>,
    nonopen_ll: Vec<u8>,
    seg: Option<Segmented>,
    kernels: Kernels,
}

impl Default for DualRouteWorker {
    fn default() -> Self {
        Self {
            fused_scan: None,
            v2: None,
            open: None,
            prod_scan: None,
            syms_buf: Vec::new(),
            runs_buf: None,
            nonopen_ll: Vec::new(),
            seg: None,
            kernels: Kernels::detect(),
        }
    }
}

impl DualRouteWorker {
    pub fn heap_stats(&self) -> DualHeapStats {
        let open_bytes = self
            .open
            .as_ref()
            .map_or(0, |o| o.heap_breakdown(0).total());
        let (v2_maximal_bytes, v2_ll_bytes) = self
            .v2
            .as_ref()
            .map_or((0, 0), |v| (v.maximal.capacity() * 4, v.ll.capacity()));
        let scan_scratch_bytes = if self.prod_scan.is_some() {
            std::mem::size_of::<ScanScratch>()
        } else {
            0
        };
        let runs_buf_bytes = self
            .runs_buf
            .as_ref()
            .map_or(0, |r| r.buffers().iter().map(|b| b.bytes).sum());
        DualHeapStats {
            open_bytes,
            v2_maximal_bytes,
            v2_ll_bytes,
            scan_scratch_bytes,
            syms_buf_bytes: self.syms_buf.capacity() * 2,
            runs_buf_bytes,
            nonopen_ll_bytes: self.nonopen_ll.capacity(),
            seg_allocated: self.seg.is_some(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        wcfg: DualWorkerConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
        mut anatomy: Option<&mut DualRouteAnatomy>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let t_cls = anatomy.as_ref().map(|_| Instant::now());
        let hdr_route = classify_block_header(data, start_bit, level, wcfg.policy);
        if let (Some(a), Some(ts)) = (anatomy.as_deref_mut(), t_cls) {
            a.ns_hdr_classify += ts.elapsed().as_nanos() as u64;
            a.blocks_total += 1;
        }

        if hdr_route == HeaderRoute::NonOpenRuns {
            return self.decode_block_nonopen_direct(
                data,
                start_bit,
                level,
                out,
                routes,
                seg_gate,
                anatomy,
            );
        }

        self.decode_block_open_candidate(
            data,
            start_bit,
            level,
            wcfg,
            out,
            routes,
            seg_gate,
            anatomy,
        )
    }

    /// Direct Non-Open path: `read_item_with_scratch` -> `runs::front` -> `Segmented::invert_runs`
    /// (zero `ll`, zero `v2.maximal`, zero `out.resize(900_016, 0)`), or `mtf` -> `invert_in_place`
    /// when `!runs::takes_runs(&block)`.
    #[allow(clippy::too_many_arguments)]
    fn decode_block_nonopen_direct(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
        mut anatomy: Option<&mut DualRouteAnatomy>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let t0 = anatomy.as_ref().map(|_| Instant::now());
        let mut br = Bits::at(data, start_bit);
        let syms_in = std::mem::take(&mut self.syms_buf);
        let scan = self
            .prod_scan
            .get_or_insert_with(|| Box::new(ScanScratch::default()));
        let block = match block::read_item_with_scratch(&mut br, level, syms_in, scan) {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return Err(ErrorKind::BadBlockMagic),
            Err((err, returned)) => {
                self.syms_buf = returned;
                return Err(err);
            }
        };
        let end_bit = br.bit_pos();
        let stored_crc = block.crc;
        let orig_ptr = block.orig_ptr;
        if let (Some(a), Some(ts)) = (anatomy.as_deref_mut(), t0) {
            a.ns_nonopen_huff += ts.elapsed().as_nanos() as u64;
        }

        let t1 = anatomy.as_ref().map(|_| Instant::now());
        out.clear();

        if runs::takes_runs(&block) {
            let runs_buf = self.runs_buf.get_or_insert_with(Runs::default);
            let n = match runs::front(&block, runs_buf, self.kernels) {
                Ok(n) => {
                    self.syms_buf = block.syms;
                    n
                }
                Err(err) => {
                    self.syms_buf = block.syms;
                    return Err(err);
                }
            };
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
            if n < MIN_SEG {
                // Zero-bloat small-block path without instantiating `Segmented`.
                self.nonopen_ll.clear();
                expand_runs_to_ll(runs_buf.records(), n, &mut self.nonopen_ll);
                let mut counts = [0u32; 256];
                for &b in &self.nonopen_ll {
                    counts[usize::from(b)] += 1;
                }
                small_lf_invert(&self.nonopen_ll, &counts, orig_ptr, out);
                rle::unrle_in_place(out, self.kernels)?;
                if let Some(a) = anatomy.as_deref_mut() {
                    a.blocks_hdr_nonopen_small += 1;
                }
            } else {
                let _permit = seg_gate.map(|g| g.acquire());
                let seg = self.seg.get_or_insert_with(Segmented::default);
                let ok = seg.invert_runs(runs_buf, n, orig_ptr, out, self.kernels);
                debug_assert!(ok, "Segmented::invert_runs must accept valid Runs");
                rle::unrle_in_place(out, self.kernels)?;
                if let Some(a) = anatomy.as_deref_mut() {
                    a.blocks_hdr_nonopen_runs += 1;
                }
            }
            routes.blocks_sparse_segmented += 1;
        } else {
            let mut counts = [0u32; 256];
            let n = match mtf::mtf(&block, &mut self.nonopen_ll, &mut counts, self.kernels) {
                Ok(n) => {
                    self.syms_buf = block.syms;
                    n
                }
                Err(err) => {
                    self.syms_buf = block.syms;
                    return Err(err);
                }
            };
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
            if n < MIN_SEG {
                small_lf_invert(&self.nonopen_ll, &counts, orig_ptr, out);
                rle::unrle_in_place(out, self.kernels)?;
                if let Some(a) = anatomy.as_deref_mut() {
                    a.blocks_hdr_nonopen_small += 1;
                }
            } else {
                let _permit = seg_gate.map(|g| g.acquire());
                let seg = self.seg.get_or_insert_with(Segmented::default);
                let in_place = seg.invert_in_place(&mut self.nonopen_ll, &counts, orig_ptr);
                debug_assert!(in_place, "Segmented::invert_in_place must return true");
                rle::unrle(&self.nonopen_ll, out, self.kernels)?;
                if let Some(a) = anatomy.as_deref_mut() {
                    a.blocks_hdr_nonopen_mtf += 1;
                }
            }
            routes.blocks_col_initial += 1;
        }

        let actual = crc::crc32(out, self.kernels);
        if let (Some(a), Some(ts)) = (anatomy.as_deref_mut(), t1) {
            a.ns_nonopen_invert_rle_crc += ts.elapsed().as_nanos() as u64;
        }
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

    #[allow(clippy::too_many_arguments)]
    fn decode_block_open_candidate(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        wcfg: DualWorkerConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
        mut anatomy: Option<&mut DualRouteAnatomy>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let cfg = wcfg.open_cfg;
        debug_assert!(cfg.is_cycle_fused(), "DualRouteWorker targets cycle-fused CO-L1RC Open");

        let t0 = anatomy.as_ref().map(|_| Instant::now());
        let scan = self
            .fused_scan
            .get_or_insert_with(|| Box::new(FusedScanScratch::default()));
        let v2 = self
            .v2
            .get_or_insert_with(|| Box::new(V2MaximalSink::new(RouteMode::Adaptive)));
        let open = self
            .open
            .get_or_insert_with(|| Box::new(open_core::Kernel::default()));

        if !wcfg.retain_out_len {
            out.clear();
        }
        let parts = open.stream_parts(out, bound);
        let mut sink = OpenCandidateSink::new(v2, parts, peek_p, cfg);
        let item = read_item_fused(data, start_bit, level, scan, &mut sink)?;
        let meta = match item {
            FusedItem::Block(m) => m,
            FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
        };
        let bailed_early = sink.bailed_early;
        let started_col = sink.started_column;
        let finished = sink.finish();
        if let (Some(a), Some(ts)) = (anatomy.as_deref_mut(), t0) {
            a.ns_open_huff_p1 += ts.elapsed().as_nanos() as u64;
        }

        let n = v2.total_rows;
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

        let t1 = anatomy.as_ref().map(|_| Instant::now());
        let mut precomputed_crc: Option<u32> = None;

        match finished {
            StreamFinished::OpenPassDone(done) => {
                match open.finish_stream_rle_crc(
                    done,
                    n,
                    meta.orig_ptr,
                    v2.cap_127_recs,
                    cfg,
                    out,
                    self.kernels,
                )? {
                    Some(actual) => {
                        routes.blocks_open_streamed += 1;
                        precomputed_crc = Some(actual);
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_hdr_open_streamed += 1;
                        }
                    }
                    None => {
                        out.clear();
                        routes.blocks_chimeric_fallback += 1;
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_hdr_open_chimeric += 1;
                        }
                        if wcfg.chimeric_via_runs {
                            return self.decode_block_nonopen_direct(
                                data,
                                start_bit,
                                level,
                                out,
                                routes,
                                seg_gate,
                                anatomy,
                            );
                        }
                        self.cold_chimeric_v2_fallback(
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
                if let Some(a) = anatomy.as_deref_mut() {
                    a.blocks_hdr_open_fallback_seg += 1;
                }
                self.finish_v2_column(meta.orig_ptr, out, seg_gate)?;
            }
            StreamFinished::MaxRunsReady => {
                let can_open = open_cap(v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some();
                let opened_crc = if can_open {
                    open.run_from_maxruns_rle_crc(
                        &v2.maximal,
                        v2.injective,
                        v2.cap_127_recs,
                        n,
                        meta.orig_ptr,
                        cfg,
                        out,
                        self.kernels,
                    )?
                } else {
                    None
                };
                if let Some(actual) = opened_crc {
                    routes.blocks_open_maxruns += 1;
                    precomputed_crc = Some(actual);
                    if let Some(a) = anatomy.as_deref_mut() {
                        a.blocks_hdr_open_maxruns += 1;
                    }
                } else {
                    out.clear();
                    if bailed_early {
                        routes.blocks_col_early_bailout += 1;
                    } else {
                        routes.blocks_sparse_segmented += 1;
                    }
                    if let Some(a) = anatomy.as_deref_mut() {
                        a.blocks_hdr_open_fallback_seg += 1;
                    }
                    self.finish_v2_maxruns(n, meta.orig_ptr, out, seg_gate)?;
                }
            }
        }

        let actual = precomputed_crc.unwrap_or_else(|| crc::crc32(out, self.kernels));
        if let (Some(a), Some(ts)) = (anatomy.as_deref_mut(), t1) {
            a.ns_open_finish += ts.elapsed().as_nanos() as u64;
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

    fn finish_v2_column(
        &mut self,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<(), ErrorKind> {
        let v2 = self.v2.as_mut().expect("v2 initialized");
        let n = v2.ll.len();
        if n < MIN_SEG {
            small_lf_invert(&v2.ll, &v2.counts, orig_ptr, out);
            rle::unrle_in_place(out, self.kernels)?;
            return Ok(());
        }
        let _permit = seg_gate.map(|g| g.acquire());
        let seg = self.seg.get_or_insert_with(Segmented::default);
        let in_place = seg.invert_in_place(&mut v2.ll, &v2.counts, orig_ptr);
        debug_assert!(in_place);
        rle::unrle(&v2.ll, out, self.kernels)?;
        Ok(())
    }

    fn finish_v2_maxruns(
        &mut self,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<(), ErrorKind> {
        let v2 = self.v2.as_mut().expect("v2 initialized");
        expand_maxruns_to_ll(&v2.maximal, n, &mut v2.ll);
        if n < MIN_SEG {
            small_lf_invert(&v2.ll, &v2.counts, orig_ptr, out);
            rle::unrle_in_place(out, self.kernels)?;
            return Ok(());
        }
        let _permit = seg_gate.map(|g| g.acquire());
        let seg = self.seg.get_or_insert_with(Segmented::default);
        let in_place = seg.invert_in_place(&mut v2.ll, &v2.counts, orig_ptr);
        debug_assert!(in_place);
        rle::unrle(&v2.ll, out, self.kernels)?;
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn cold_chimeric_v2_fallback(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<(), ErrorKind> {
        let scan = self
            .fused_scan
            .get_or_insert_with(|| Box::new(FusedScanScratch::default()));
        let v2 = self
            .v2
            .get_or_insert_with(|| Box::new(V2MaximalSink::new(RouteMode::Column)));
        v2.route = BlockRoute::Column;
        let _ = read_item_fused(data, start_bit, level, scan, v2.as_mut())?;
        self.finish_v2_column(orig_ptr, out, seg_gate)
    }
}

/// Expand `Runs` packed u16 records (`(byte << 8) | count`, 1..=127 per record) into `ll`.
fn expand_runs_to_ll(records: &[u16], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    ll.reserve(n);
    for &rec in records {
        let byte = (rec >> 8) as u8;
        let count = (rec & 0xFF) as usize;
        ll.resize(ll.len() + count, byte);
    }
    debug_assert_eq!(ll.len(), n);
}

/// Zero-bloat inverse BWT for small (`n < MIN_SEG`) non-Open blocks.
fn small_lf_invert(ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
    let n = ll.len();
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for i in 0..256 {
        base[i] = sum;
        sum += counts[i];
    }
    let mut lf = vec![0u32; n];
    for (pos, &b) in ll.iter().enumerate() {
        let idx = usize::from(b);
        lf[pos] = base[idx];
        base[idx] += 1;
    }
    out.resize(n, 0);
    let mut p = orig_ptr as usize;
    for i in (0..n).rev() {
        out[i] = ll[p];
        p = lf[p] as usize;
    }
}
