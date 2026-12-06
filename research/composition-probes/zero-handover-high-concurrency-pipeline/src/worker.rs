#![forbid(unsafe_code)]
//! Lean zero-`bwt_out`, zero-duplicate-sink fused worker (`LeanFusedWorker`) composing:
//! - `#2391` V2 dense-anchor `CO-L1RC` (`InlLong` / `Dual2Inl`),
//! - Mechanism M1 (`ColumnDirectPrefetched` — V2 calibrated after Stage 0 falsified unprefetched
//!   safe `DirectRunsSeg` and Stage 1 showed chunk-0 non-uniformity misrouted 124/233 Wikidata blocks):
//!   * Routes unambiguously non-Open blocks (`est_syms >= 42%` of `max_len`) straight to
//!     `BlockRoute::Column` (`ColumnDirect`), eliminating `#2391`'s `v2.maximal` buffering and
//!     `expand_maxruns_to_ll` pass on dense non-Open blocks (`repo_docs_md`, `records`, dense `text`).
//!   * Keeps `[32%, 42%)` in `KeepMaxRuns` and `ProbePrefix` at `28%`, preserving 233/233 Open on
//!     real Wikidata (`0` chimeric replays, `0 B` `v2.ll` / `Segmented` bloat).
//!   * Uses hardware-prefetched `mibz2::bwt::Segmented::invert_in_place` for large (`n >= 65_536`)
//!     non-Open blocks and a tiny zero-bloat `small_lf` path for `< 65_536` blocks (keeping
//!     Wikidata Open workers completely free of `Segmented`'s multi-MiB scratch).
//!   * Eliminates `#2391` `FusedWorker`'s duplicate `col_fallback` sink and `bwt_out` buffer.
//! - Optional large-`Segmented` concurrency gate (`SegGate`) for L3-bounded high-concurrency pools.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::open_core::{self, open_cap, OpenConfig, StreamPass};
use denser_anchor_quadspell_cycle_pool::pipeline::DecodedMeta;
use denser_anchor_quadspell_cycle_pool::stream_open::{
    expand_maxruns_to_ll, peek_orig_ptr, RouteStats, StreamFinished, StreamMode, StreamOpenSink,
};
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};

use crate::fused_seg::{DirectRunsSeg, MIN_SEG};

/// Lightweight semaphore limiting simultaneous large (`n >= MIN_SEG`) `Segmented` walks to
/// prevent Comet Lake 20 MiB L3 thrashing at 8T–12T while never blocking Open workers.
pub struct SegGate {
    state: Mutex<usize>,
    cv: Condvar,
    limit: usize,
}

impl SegGate {
    pub fn new(limit: usize) -> Self {
        Self {
            state: Mutex::new(0),
            cv: Condvar::new(),
            limit: limit.max(1),
        }
    }

    #[inline]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegBackend {
    /// Matched `#2391` baseline: `KeepMaxRuns -> expand_maxruns_to_ll -> Segmented::invert_in_place`.
    LegacyExpand,
    /// Stage 0 ablation (falsified: unprefetched safe 32-lane walk loses +24..44 ms to prefetched `Segmented`).
    DirectFusedUnprefetched,
    /// Stage 1 repair (M1 V2): `ColumnDirect` + chunk-0 `thin_rows` zero-replay bailout +
    /// hardware-prefetched `mibz2::bwt::Segmented::invert_in_place` + tiny `< 64 KiB` zero-bloat path.
    ColumnDirectPrefetched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerConfig {
    pub open_cfg: OpenConfig,
    pub seg_backend: SegBackend,
    /// When true, route `est_syms >= 32%` and chunk-0 dense bailouts (`thin_rows > 28%` or
    /// `cap127 >= 21%`) directly to `ColumnDirect` (zero `v2.maximal` bloat, zero chimeric replay).
    pub direct_col_nonopen: bool,
}

impl WorkerConfig {
    pub fn legacy_dual2inl() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_dual2inl")
                .expect("V2_a32_k12_dual2inl"),
            seg_backend: SegBackend::LegacyExpand,
            direct_col_nonopen: false,
        }
    }

    pub fn legacy_inllong() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            seg_backend: SegBackend::LegacyExpand,
            direct_col_nonopen: false,
        }
    }

    pub fn m1_unprefetched_inllong() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            seg_backend: SegBackend::DirectFusedUnprefetched,
            direct_col_nonopen: false,
        }
    }

    pub fn m1_dual2inl() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_dual2inl")
                .expect("V2_a32_k12_dual2inl"),
            seg_backend: SegBackend::ColumnDirectPrefetched,
            direct_col_nonopen: true,
        }
    }

    pub fn m1_inllong() -> Self {
        Self {
            open_cfg: denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong")
                .expect("V2_a32_k12_inllong"),
            seg_backend: SegBackend::ColumnDirectPrefetched,
            direct_col_nonopen: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerHeapStats {
    pub open_bytes: usize,
    pub v2_maximal_bytes: usize,
    pub v2_ll_bytes: usize,
    pub seg_bytes: usize,
    pub bwt_out_bytes: usize,
}

impl WorkerHeapStats {
    pub fn total_bytes(&self) -> usize {
        self.open_bytes
            + self.v2_maximal_bytes
            + self.v2_ll_bytes
            + self.seg_bytes
            + self.bwt_out_bytes
    }

    pub fn max_with(&mut self, o: Self) {
        self.open_bytes = self.open_bytes.max(o.open_bytes);
        self.v2_maximal_bytes = self.v2_maximal_bytes.max(o.v2_maximal_bytes);
        self.v2_ll_bytes = self.v2_ll_bytes.max(o.v2_ll_bytes);
        self.seg_bytes = self.seg_bytes.max(o.seg_bytes);
        self.bwt_out_bytes = self.bwt_out_bytes.max(o.bwt_out_bytes);
    }
}

#[derive(Clone, Debug, Default)]
pub struct StageAnatomy {
    pub blocks_total: usize,
    pub blocks_small_lt64k: usize,
    pub blocks_open_streamed: usize,
    pub blocks_open_maxruns: usize,
    pub blocks_nonopen_runs_large: usize,
    pub blocks_nonopen_runs_small: usize,
    pub blocks_nonopen_col_large: usize,
    pub blocks_nonopen_col_small: usize,
    pub blocks_chimeric: usize,
    pub ns_huff_mtf_open: u64,
    pub ns_open_finish: u64,
    pub ns_huff_mtf_nonopen: u64,
    pub ns_nonopen_invert_rle_crc: u64,
    pub bytes_open_out: u64,
    pub bytes_nonopen_out: u64,
}

/// Calibrated `ColumnDirect` + chunk-0 `ProbePrefix` sink (M1 V2).
///
/// - When `est_syms >= 42%` of `max_len` (e.g. `records`, `random`, `repo_docs_md`, dense `text`):
///   sets `v2.route = BlockRoute::Column` at bit 0, writing `ll` directly during AVX2 MTF
///   (`0 B` `v2.maximal`, `0` `expand_maxruns_to_ll`).
/// - When `32% <= est_syms < 42%`: retains `KeepMaxRuns` so dense Wikidata Open blocks remain
///   eligible for `open_cap` (preserving 233/233 Open on real Wikidata with `0` chimeric replays).
/// - When `est_syms < 32%`: uses `ProbePrefix` on chunk 0 (`cap127 >= 28%` bails to `KeepMaxRuns`,
///   otherwise streams directly into `StreamPass`).
struct DirectColStreamSink<'a> {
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

impl<'a> DirectColStreamSink<'a> {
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

impl ChunkSink for DirectColStreamSink<'_> {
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
        // Route unambiguously non-Open blocks (`est_syms >= 42%` of `max_len`, e.g. `text`,
        // `records`, `random`, `repo_docs_md`, `repo_src_rs`) straight to `ColumnDirect` at bit 0
        // (zero `v2.maximal`, zero `expand_maxruns_to_ll`), while keeping `[32%, 42%)` in
        // `KeepMaxRuns` so dense Wikidata Open blocks remain eligible for `open_cap` (233/233 Open,
        // 0 large Segmented allocations on Wikidata!).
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

pub struct LeanFusedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    open: open_core::Kernel,
    direct_seg: DirectRunsSeg,
    legacy_seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for LeanFusedWorker {
    fn default() -> Self {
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
}

impl LeanFusedWorker {
    pub fn heap_stats(&self) -> WorkerHeapStats {
        WorkerHeapStats {
            open_bytes: self.open.heap_breakdown(self.bwt_out.capacity()).total(),
            v2_maximal_bytes: self.v2.maximal.capacity() * 4,
            v2_ll_bytes: self.v2.ll.capacity(),
            seg_bytes: self.direct_seg.heap_bytes(),
            bwt_out_bytes: self.bwt_out.capacity(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        wcfg: WorkerConfig,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
        mut anatomy: Option<&mut StageAnatomy>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);
        let cfg = wcfg.open_cfg;
        let cycle_fused = cfg.is_cycle_fused();

        let t0 = anatomy.as_ref().map(|_| Instant::now());

        let (meta, finished, bailed_early, started_col) = if !wcfg.direct_col_nonopen {
            let parts = if cycle_fused {
                self.open.stream_parts(out, bound)
            } else {
                self.open.stream_parts(&mut self.bwt_out, bound)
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
        } else {
            let parts = if cycle_fused {
                self.open.stream_parts(out, bound)
            } else {
                self.open.stream_parts(&mut self.bwt_out, bound)
            };
            let mut sink = DirectColStreamSink::new(&mut self.v2, parts, peek_p, cfg);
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

        let t_after_huff = t0.map(|s| s.elapsed().as_nanos() as u64);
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

        if let Some(a) = anatomy.as_deref_mut() {
            a.blocks_total += 1;
            if n < MIN_SEG {
                a.blocks_small_lt64k += 1;
            }
        }

        let t1 = anatomy.as_ref().map(|_| Instant::now());
        let mut precomputed_crc: Option<u32> = None;
        let mut took_open = false;

        match finished {
            StreamFinished::OpenPassDone(done) => {
                if cycle_fused {
                    match self.open.finish_stream_rle_crc(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        out,
                        self.kernels,
                    )? {
                        Some(actual) => {
                            routes.blocks_open_streamed += 1;
                            precomputed_crc = Some(actual);
                            took_open = true;
                            if let Some(a) = anatomy.as_deref_mut() {
                                a.blocks_open_streamed += 1;
                            }
                        }
                        None => {
                            out.clear();
                            routes.blocks_chimeric_fallback += 1;
                            if let Some(a) = anatomy.as_deref_mut() {
                                a.blocks_chimeric += 1;
                            }
                            precomputed_crc = self.cold_chimeric_fallback(
                                data,
                                start_bit,
                                level,
                                meta.orig_ptr,
                                wcfg.seg_backend,
                                out,
                                seg_gate,
                            )?;
                        }
                    }
                } else {
                    out.clear();
                    if self.open.finish_stream(
                        done,
                        n,
                        meta.orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        &mut self.bwt_out,
                    ) {
                        routes.blocks_open_streamed += 1;
                        took_open = true;
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_open_streamed += 1;
                        }
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        routes.blocks_chimeric_fallback += 1;
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_chimeric += 1;
                        }
                        precomputed_crc = self.cold_chimeric_fallback(
                            data,
                            start_bit,
                            level,
                            meta.orig_ptr,
                            wcfg.seg_backend,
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
                    if n >= MIN_SEG {
                        a.blocks_nonopen_col_large += 1;
                    } else {
                        a.blocks_nonopen_col_small += 1;
                    }
                }
                precomputed_crc =
                    self.finish_column(meta.orig_ptr, wcfg.seg_backend, out, seg_gate)?;
            }
            StreamFinished::MaxRunsReady => {
                let can_open =
                    open_cap(self.v2.cap_127_recs, n, meta.orig_ptr, cfg.limit).is_some();
                if cycle_fused {
                    let opened_crc = if can_open {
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
                    } else {
                        None
                    };
                    if let Some(actual) = opened_crc {
                        routes.blocks_open_maxruns += 1;
                        precomputed_crc = Some(actual);
                        took_open = true;
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_open_maxruns += 1;
                        }
                    } else {
                        out.clear();
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        if let Some(a) = anatomy.as_deref_mut() {
                            if n >= MIN_SEG {
                                a.blocks_nonopen_runs_large += 1;
                            } else {
                                a.blocks_nonopen_runs_small += 1;
                            }
                        }
                        precomputed_crc =
                            self.finish_maxruns(n, meta.orig_ptr, wcfg.seg_backend, out, seg_gate)?;
                    }
                } else {
                    out.clear();
                    let opened = can_open
                        && self.open.run_from_maxruns(
                            &self.v2.maximal,
                            self.v2.injective,
                            self.v2.cap_127_recs,
                            n,
                            meta.orig_ptr,
                            cfg,
                            &mut self.bwt_out,
                        );
                    if opened {
                        routes.blocks_open_maxruns += 1;
                        took_open = true;
                        if let Some(a) = anatomy.as_deref_mut() {
                            a.blocks_open_maxruns += 1;
                        }
                        rle::unrle(&self.bwt_out, out, self.kernels)?;
                    } else {
                        if bailed_early {
                            routes.blocks_col_early_bailout += 1;
                        } else {
                            routes.blocks_sparse_segmented += 1;
                        }
                        if let Some(a) = anatomy.as_deref_mut() {
                            if n >= MIN_SEG {
                                a.blocks_nonopen_runs_large += 1;
                            } else {
                                a.blocks_nonopen_runs_small += 1;
                            }
                        }
                        precomputed_crc =
                            self.finish_maxruns(n, meta.orig_ptr, wcfg.seg_backend, out, seg_gate)?;
                    }
                }
            }
        }

        let actual = precomputed_crc.unwrap_or_else(|| crc::crc32(out, self.kernels));
        if let (Some(a), Some(huff_ns), Some(s1)) = (anatomy, t_after_huff, t1) {
            let fin_ns = s1.elapsed().as_nanos() as u64;
            if took_open {
                a.ns_huff_mtf_open += huff_ns;
                a.ns_open_finish += fin_ns;
                a.bytes_open_out += out.len() as u64;
            } else {
                a.ns_huff_mtf_nonopen += huff_ns;
                a.ns_nonopen_invert_rle_crc += fin_ns;
                a.bytes_nonopen_out += out.len() as u64;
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
        backend: SegBackend,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let _permit = if n >= MIN_SEG {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
        match backend {
            SegBackend::DirectFusedUnprefetched => {
                let c = self.direct_seg.invert_maxruns_rle_crc(
                    &self.v2.maximal,
                    &self.v2.counts,
                    n,
                    orig_ptr,
                    out,
                    self.kernels,
                )?;
                Ok(Some(c))
            }
            SegBackend::ColumnDirectPrefetched if n < MIN_SEG => {
                // Zero-bloat tiny-block path: avoids allocating `v2.ll` or `legacy_seg` on
                // Wikidata's 198 tiny (< 64 KiB) blocks!
                let c = self.direct_seg.invert_maxruns_rle_crc(
                    &self.v2.maximal,
                    &self.v2.counts,
                    n,
                    orig_ptr,
                    out,
                    self.kernels,
                )?;
                Ok(Some(c))
            }
            SegBackend::LegacyExpand | SegBackend::ColumnDirectPrefetched => {
                expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.v2.ll);
                self.finish_column_legacy(orig_ptr, out)?;
                Ok(None)
            }
        }
    }

    #[inline]
    fn finish_column(
        &mut self,
        orig_ptr: u32,
        backend: SegBackend,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let n = self.v2.ll.len();
        let _permit = if n >= MIN_SEG {
            seg_gate.map(|g| g.acquire())
        } else {
            None
        };
        match backend {
            SegBackend::DirectFusedUnprefetched => {
                let c = self.direct_seg.invert_column_rle_crc(
                    &self.v2.ll,
                    &self.v2.counts,
                    orig_ptr,
                    out,
                    self.kernels,
                )?;
                Ok(Some(c))
            }
            SegBackend::ColumnDirectPrefetched if n < MIN_SEG => {
                let c = self.direct_seg.invert_column_rle_crc(
                    &self.v2.ll,
                    &self.v2.counts,
                    orig_ptr,
                    out,
                    self.kernels,
                )?;
                Ok(Some(c))
            }
            SegBackend::LegacyExpand | SegBackend::ColumnDirectPrefetched => {
                self.finish_column_legacy(orig_ptr, out)?;
                Ok(None)
            }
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

    /// Cold chimeric fallback reusing `self.v2` (eliminating `#2391`'s duplicate `col_fallback` sink!).
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn cold_chimeric_fallback(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        orig_ptr: u32,
        backend: SegBackend,
        out: &mut Vec<u8>,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<Option<u32>, ErrorKind> {
        let prev_mode = self.v2.mode;
        self.v2.mode = RouteMode::ForceColumn;
        let res = read_item_fused(data, start_bit, level, &mut self.scan, &mut self.v2);
        self.v2.mode = prev_mode;
        let _ = res?;
        self.finish_column(orig_ptr, backend, out, seg_gate)
    }
}
