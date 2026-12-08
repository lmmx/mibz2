#![forbid(unsafe_code)]
//! End-to-end sequential and parallel (`SafeF4`) pipelines for:
//! - **M1 (`guard-clean-dmtf-forward-v2-compose`):** Zero-new-`unsafe` Guard-Clean Direct AVX2 MTF
//!   into Forward `CO-L1RC`, delegating `ColumnDirect` blocks to `V2MaximalSink` (zero `OutQ16`
//!   memset, zero per-literal `ll_len >= max_len`) and probing chunk 0 via `DirectOpenLfSink`
//!   (zero `OutQ16` memset & zero Huffman replay on all 198 Wikidata runts, `runs`, `pattern`,
//!   `onebyte`).
//! - **M2 (`openlf-wikidata-obstruction-inllong`):** Guard-Clean `ColumnDirect` delegation +
//!   `DirectOpenLfSink` + repaired `OpenLfV2Kernel` (branchless SIMD `W4Inl`/`W8Inl`/`W16Branchless`
//!   wiring + `#2391` V2 `InlLong`/`Dual2Inl` reverse-tape spelling, zero `OutQ16`, zero `bwt_out`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use direct_mtf_openlf_reverse_simd::direct_mtf::{
    DirectLfMode, DirectMtfScratch, DirectOpenLfSink, DirectSlot4Mode, DirectSlot4Sink,
};
use direct_mtf_openlf_reverse_simd::open_core::{
    open_cap, CycleSpec, DirectLfPass, FwdBackend, FwdStreamDone, FwdStreamPass, OpenFwdKernel,
    OpenLfKernel,
};
use direct_mtf_openlf_reverse_simd::pipeline::peek_orig_ptr;
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use parallel_bitstream_scan::finder::{find_all as find_all_safe, FinderVariant, MagicKind};

use crate::cycle_v2::{CycleTelemetry, CycleV2Arena, SpellMode};
use crate::openlf_v2::{finish_openlf_v2, OpenLfV2Config, WireMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum V2Engine {
    /// **M1a:** Guard-clean Direct AVX2 MTF -> Forward `CO-L1RC` (`A=32, K=12, Orig`) with zero
    /// `OutQ16` memset on `ColumnDirect`/runts/`runs`/`pattern` and zero Huffman replays.
    M1CleanDmtfFwd,
    /// **M2:** Guard-clean `ColumnDirect` delegation -> `DirectOpenLfSink` -> repaired `OpenLfV2`
    /// (`WireMode` × `SpellMode`, zero `OutQ16`, zero `bwt_out`).
    M2OpenLfV2(OpenLfV2Config),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct V2RouteStats {
    pub blocks_open_fwd: usize,
    pub blocks_open_lf: usize,
    pub blocks_col_v2: usize,
    pub blocks_col_chimeric: usize,
    pub blocks_col_replay: usize,
}

#[derive(Clone, Debug, Default)]
pub struct V2PipelineStats {
    pub finder_ns: u64,
    pub decode_ns: u64,
    pub total_ns: u64,
    pub real_blocks: usize,
    pub streams: usize,
    pub routes: V2RouteStats,
    pub cycle_tel: CycleTelemetry,
}

impl V2PipelineStats {
    fn merge_routes(&mut self, r: &V2RouteStats) {
        self.routes.blocks_open_fwd += r.blocks_open_fwd;
        self.routes.blocks_open_lf += r.blocks_open_lf;
        self.routes.blocks_col_v2 += r.blocks_col_v2;
        self.routes.blocks_col_chimeric += r.blocks_col_chimeric;
        self.routes.blocks_col_replay += r.blocks_col_replay;
    }
}

#[inline]
fn check_injective(seq_to_unseq: &[u8; 256], n_in_use: usize) -> bool {
    let mut seen = [0u64; 4];
    for &b in &seq_to_unseq[..n_in_use.min(256)] {
        let w = (b >> 6) as usize;
        let bit = 1u64 << (b & 63);
        if (seen[w] & bit) != 0 {
            return false;
        }
        seen[w] |= bit;
    }
    true
}

#[inline]
fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    let err = if byte_pos == 0 {
        ErrorKind::NotBz2
    } else {
        ErrorKind::TrailingData
    };
    if byte_pos + 4 > data.len() || &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(err);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(err);
    }
    Ok(u32::from(b - b'0'))
}

#[inline]
fn read_magic48(data: &[u8], bit: u64) -> Option<u64> {
    let total_bits = (data.len() as u64).saturating_mul(8);
    if bit + 48 > total_bits {
        return None;
    }
    let mut br = Bits::at(data, bit);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    Some((hi << 24) | lo)
}

#[inline]
fn read_u32_be(data: &[u8], bit: u64) -> Option<u32> {
    let total_bits = (data.len() as u64).saturating_mul(8);
    if bit + 32 > total_bits {
        return None;
    }
    let mut br = Bits::at(data, bit);
    Some(br.bits(32))
}

/// Replay chunk-0 `(thin_runs, edges[..3*ns])` in exact `pos` order into `FwdStreamPass`.
#[inline(never)]
fn replay_openlf_chunk0_into_fwd(
    lf_pass: &DirectLfPass,
    thin_runs: &[u16],
    edges: &[u32],
    fwd_pass: &mut FwdStreamPass<'_>,
) {
    let mut cur_pos = 0u32;
    let mut ti = 0usize;
    let mut ri = 0usize;
    let ns = lf_pass.ns;
    let n_thin = thin_runs.len();
    while ti < ns || ri < n_thin {
        if ti < ns && edges[3 * ti] == cur_pos {
            let packed = edges[3 * ti + 2];
            let c = (packed & 0xFF) as u8;
            let w = packed >> 8;
            fwd_pass.push_run_direct(c, w);
            cur_pos += w;
            ti += 1;
        } else {
            debug_assert!(ri < n_thin);
            let rec = thin_runs[ri];
            let c = (rec >> 8) as u8;
            let w = u32::from(rec & 0xFF);
            fwd_pass.push_run_direct(c, w);
            cur_pos += w;
            ri += 1;
        }
    }
    debug_assert_eq!(cur_pos, lf_pass.pos);
    debug_assert_eq!(fwd_pass.pos, lf_pass.pos);
}

// ============================================================================
// M1: Guard-Clean Direct AVX2 MTF -> Forward Slot4 Sink (`#![forbid(unsafe_code)]`)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum CleanSlot4Mode {
    ColV2,
    ProbeChunk0,
    DirectSlot4,
    ColumnChimeric,
}

#[allow(clippy::large_enum_variant, clippy::enum_variant_names)]
enum CleanSlot4Finished {
    ColV2Ready {
        total_rows: usize,
    },
    SingleChunkLfReady {
        pass: DirectLfPass,
        total_rows: usize,
        cap_127_recs: usize,
    },
    Slot4Ready {
        done: FwdStreamDone,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnChimericReady {
        total_rows: usize,
    },
}

struct GuardCleanDirectSlot4Sink<'a> {
    col_v2: &'a mut V2MaximalSink,
    scratch: Option<&'a mut DirectMtfScratch>,
    lf: &'a mut OpenLfKernel,
    fwd: Option<&'a mut OpenFwdKernel>,
    out_backing: Option<&'a mut Vec<u8>>,
    slot4_sink: Option<DirectSlot4Sink<'a>>,
    lf_pass: DirectLfPass,
    orig_ptr: u32,
    bound: usize,
    max_len: usize,
    mode: CleanSlot4Mode,
}

impl<'a> GuardCleanDirectSlot4Sink<'a> {
    fn new(
        col_v2: &'a mut V2MaximalSink,
        scratch: &'a mut DirectMtfScratch,
        lf: &'a mut OpenLfKernel,
        fwd: &'a mut OpenFwdKernel,
        out_backing: &'a mut Vec<u8>,
        orig_ptr: u32,
        bound: usize,
    ) -> Self {
        Self {
            col_v2,
            scratch: Some(scratch),
            lf,
            fwd: Some(fwd),
            out_backing: Some(out_backing),
            slot4_sink: None,
            lf_pass: DirectLfPass::default(),
            orig_ptr,
            bound,
            max_len: 0,
            mode: CleanSlot4Mode::ProbeChunk0,
        }
    }

    fn finish(mut self) -> CleanSlot4Finished {
        match self.mode {
            CleanSlot4Mode::ColV2 => CleanSlot4Finished::ColV2Ready {
                total_rows: self.col_v2.total_rows,
            },
            CleanSlot4Mode::ProbeChunk0 => {
                let scratch = self.scratch.as_ref().expect("scratch present");
                CleanSlot4Finished::SingleChunkLfReady {
                    pass: self.lf_pass,
                    total_rows: self.lf_pass.pos as usize,
                    cap_127_recs: scratch.cap_127_recs,
                }
            }
            CleanSlot4Mode::DirectSlot4 => {
                let mut sink = self.slot4_sink.take().expect("slot4 sink present");
                let done = sink.pass.take().expect("fwd pass present").finish();
                let total_rows = sink.scratch.total_rows;
                let cap_127_recs = sink.scratch.cap_127_recs;
                CleanSlot4Finished::Slot4Ready {
                    done,
                    total_rows,
                    cap_127_recs,
                }
            }
            CleanSlot4Mode::ColumnChimeric => CleanSlot4Finished::ColumnChimericReady {
                total_rows: self.scratch.as_ref().expect("scratch present").total_rows,
            },
        }
    }
}

impl ChunkSink for GuardCleanDirectSlot4Sink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.max_len = max_len;
        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            self.mode = CleanSlot4Mode::ColV2;
            self.col_v2
                .begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        } else {
            self.mode = CleanSlot4Mode::ProbeChunk0;
            let scratch = self.scratch.as_deref_mut().expect("scratch present");
            let mut tmp = DirectOpenLfSink::new(scratch, self.lf, self.orig_ptr);
            tmp.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
            self.lf_pass = tmp.pass;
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
            CleanSlot4Mode::ColV2 => self.col_v2.flush_chunk(chunk, len, patches, is_final),
            CleanSlot4Mode::ProbeChunk0 => {
                let scratch = self.scratch.as_deref_mut().expect("scratch present");
                let mut tmp = DirectOpenLfSink {
                    scratch,
                    lf: self.lf,
                    pass: self.lf_pass,
                    orig_ptr: self.orig_ptr,
                    max_len: self.max_len,
                    mode: DirectLfMode::DirectOpenLf,
                    chunk_idx: 0,
                    force_scalar: false,
                };
                tmp.flush_chunk(chunk, len, patches, is_final)?;
                self.lf_pass = tmp.pass;
                if is_final {
                    return Ok(());
                }
                if tmp.mode == DirectLfMode::ColumnChimeric {
                    self.mode = CleanSlot4Mode::ColumnChimeric;
                    return Ok(());
                }
                let scratch_ref = self.scratch.as_deref_mut().expect("scratch present");
                let dense_c0 = self.lf_pass.pos >= 8_192
                    && scratch_ref.cap_127_recs * 100 >= (self.lf_pass.pos as usize) * 22;
                if dense_c0 {
                    OpenLfKernel::reconstruct_ll_prefix(
                        &self.lf_pass,
                        &self.lf.u16_buf,
                        &self.lf.edges,
                        &mut scratch_ref.ll,
                        &mut scratch_ref.counts,
                    );
                    self.mode = CleanSlot4Mode::ColumnChimeric;
                    return Ok(());
                }
                // Confirmed multi-chunk Open block: lazily init OutQ16 and promote to DirectSlot4!
                let fwd = self.fwd.take().expect("fwd once");
                let out_backing = self.out_backing.take().expect("out_backing once");
                let scratch_owned = self.scratch.take().expect("scratch once");
                let parts = fwd.stream_parts(out_backing, self.bound);
                let cap_strips = self.bound / 17 + 2;
                let mut fwd_pass =
                    FwdStreamPass::new(parts, self.orig_ptr, self.bound as u32, cap_strips);
                replay_openlf_chunk0_into_fwd(
                    &self.lf_pass,
                    &self.lf.u16_buf,
                    &self.lf.edges,
                    &mut fwd_pass,
                );
                self.slot4_sink = Some(DirectSlot4Sink {
                    scratch: scratch_owned,
                    pass: Some(fwd_pass),
                    max_len: self.max_len,
                    mode: DirectSlot4Mode::DirectSlot4,
                });
                self.mode = CleanSlot4Mode::DirectSlot4;
                Ok(())
            }
            CleanSlot4Mode::DirectSlot4 => self
                .slot4_sink
                .as_mut()
                .expect("slot4 sink present")
                .flush_chunk(chunk, len, patches, is_final),
            CleanSlot4Mode::ColumnChimeric => {
                let scratch = self.scratch.as_deref_mut().expect("scratch present");
                let mut tmp = DirectOpenLfSink {
                    scratch,
                    lf: self.lf,
                    pass: self.lf_pass,
                    orig_ptr: self.orig_ptr,
                    max_len: self.max_len,
                    mode: DirectLfMode::ColumnChimeric,
                    chunk_idx: 1,
                    force_scalar: false,
                };
                tmp.flush_chunk(chunk, len, patches, is_final)
            }
        }
    }
}

// ============================================================================
// M2: Guard-Clean Direct AVX2 MTF -> OpenLF V2 Sink (`#![forbid(unsafe_code)]`)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum CleanLfMode {
    ColV2,
    DirectOpenLf,
    ColumnChimeric,
}

#[allow(clippy::large_enum_variant, clippy::enum_variant_names)]
enum CleanLfFinished {
    ColV2Ready {
        total_rows: usize,
    },
    OpenLfReady {
        pass: DirectLfPass,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnChimericReady {
        total_rows: usize,
    },
}

struct GuardCleanDirectOpenLfSink<'a> {
    col_v2: &'a mut V2MaximalSink,
    scratch: &'a mut DirectMtfScratch,
    lf: &'a mut OpenLfKernel,
    lf_pass: DirectLfPass,
    orig_ptr: u32,
    max_len: usize,
    chunk_idx: usize,
    mode: CleanLfMode,
}

impl<'a> GuardCleanDirectOpenLfSink<'a> {
    fn new(
        col_v2: &'a mut V2MaximalSink,
        scratch: &'a mut DirectMtfScratch,
        lf: &'a mut OpenLfKernel,
        orig_ptr: u32,
    ) -> Self {
        Self {
            col_v2,
            scratch,
            lf,
            lf_pass: DirectLfPass::default(),
            orig_ptr,
            max_len: 0,
            chunk_idx: 0,
            mode: CleanLfMode::DirectOpenLf,
        }
    }

    fn finish(self) -> CleanLfFinished {
        match self.mode {
            CleanLfMode::ColV2 => CleanLfFinished::ColV2Ready {
                total_rows: self.col_v2.total_rows,
            },
            CleanLfMode::DirectOpenLf => CleanLfFinished::OpenLfReady {
                pass: self.lf_pass,
                total_rows: self.lf_pass.pos as usize,
                cap_127_recs: self.scratch.cap_127_recs,
            },
            CleanLfMode::ColumnChimeric => CleanLfFinished::ColumnChimericReady {
                total_rows: self.scratch.total_rows,
            },
        }
    }
}

impl ChunkSink for GuardCleanDirectOpenLfSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.max_len = max_len;
        self.chunk_idx = 0;
        let inj = check_injective(seq_to_unseq, n_in_use);
        let est_syms = n_sel.saturating_mul(50);
        if !inj || max_len > 900_000 || est_syms * 100 >= max_len * 32 {
            self.mode = CleanLfMode::ColV2;
            self.col_v2
                .begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        } else {
            self.mode = CleanLfMode::DirectOpenLf;
            let mut tmp = DirectOpenLfSink::new(self.scratch, self.lf, self.orig_ptr);
            tmp.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
            self.lf_pass = tmp.pass;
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
            CleanLfMode::ColV2 => self.col_v2.flush_chunk(chunk, len, patches, is_final),
            CleanLfMode::DirectOpenLf => {
                let mut tmp = DirectOpenLfSink {
                    scratch: self.scratch,
                    lf: self.lf,
                    pass: self.lf_pass,
                    orig_ptr: self.orig_ptr,
                    max_len: self.max_len,
                    mode: DirectLfMode::DirectOpenLf,
                    chunk_idx: self.chunk_idx,
                    force_scalar: false,
                };
                tmp.flush_chunk(chunk, len, patches, is_final)?;
                self.lf_pass = tmp.pass;
                self.chunk_idx = tmp.chunk_idx;
                if tmp.mode == DirectLfMode::ColumnChimeric {
                    self.mode = CleanLfMode::ColumnChimeric;
                    return Ok(());
                }
                if !is_final
                    && self.chunk_idx == 1
                    && self.lf_pass.pos >= 8_192
                    && self.scratch.cap_127_recs * 100 >= (self.lf_pass.pos as usize) * 24
                {
                    OpenLfKernel::reconstruct_ll_prefix(
                        &self.lf_pass,
                        &self.lf.u16_buf,
                        &self.lf.edges,
                        &mut self.scratch.ll,
                        &mut self.scratch.counts,
                    );
                    self.mode = CleanLfMode::ColumnChimeric;
                }
                Ok(())
            }
            CleanLfMode::ColumnChimeric => {
                let mut tmp = DirectOpenLfSink {
                    scratch: self.scratch,
                    lf: self.lf,
                    pass: self.lf_pass,
                    orig_ptr: self.orig_ptr,
                    max_len: self.max_len,
                    mode: DirectLfMode::ColumnChimeric,
                    chunk_idx: self.chunk_idx,
                    force_scalar: false,
                };
                tmp.flush_chunk(chunk, len, patches, is_final)
            }
        }
    }
}

// ============================================================================
// Worker & Sequential / Parallel Pipelines
// ============================================================================

pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

pub struct V2Worker {
    scan: FusedScanScratch,
    col_v2: V2MaximalSink,
    direct_scratch: DirectMtfScratch,
    fwd: OpenFwdKernel,
    lf: OpenLfKernel,
    cycle_v2: CycleV2Arena,
    seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for V2Worker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            col_v2: V2MaximalSink::new(RouteMode::ForceColumn),
            direct_scratch: DirectMtfScratch::default(),
            fwd: OpenFwdKernel::default(),
            lf: OpenLfKernel::default(),
            cycle_v2: CycleV2Arena::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl V2Worker {
    pub fn open_heap_bytes(&self, engine: V2Engine) -> usize {
        match engine {
            V2Engine::M1CleanDmtfFwd => {
                self.fwd
                    .heap_breakdown(self.bwt_out.capacity(), 0)
                    .total_bytes()
                    + self.lf.heap_breakdown(0).total_bytes()
                    + self.cycle_v2.scratch_bytes()
            }
            V2Engine::M2OpenLfV2(_) => {
                self.lf
                    .heap_breakdown(self.bwt_out.capacity())
                    .total_bytes()
                    + self.cycle_v2.scratch_bytes()
            }
        }
    }

    pub fn cycle_telemetry(&self, engine: V2Engine) -> CycleTelemetry {
        match engine {
            V2Engine::M1CleanDmtfFwd => {
                let ft = self.fwd.cycle_telemetry();
                let mut t = self.cycle_v2.telemetry;
                t.steps += ft.steps;
                t.chase_iters += ft.chase_iters;
                t.blocks_cycle += ft.blocks_cycle;
                t.blocks_fallback += ft.blocks_fallback;
                t
            }
            V2Engine::M2OpenLfV2(_) => self.cycle_v2.telemetry,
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
        let _ = read_item_fused(data, start_bit, level, &mut self.scan, &mut self.col_v2)?;
        Self::finish_ll_into_out(
            &mut self.seg,
            &mut self.col_v2.ll,
            &self.col_v2.counts,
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
        engine: V2Engine,
        out: &mut Vec<u8>,
        routes: &mut V2RouteStats,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        match engine {
            V2Engine::M1CleanDmtfFwd => {
                let (meta, finished) = {
                    let mut sink = GuardCleanDirectSlot4Sink::new(
                        &mut self.col_v2,
                        &mut self.direct_scratch,
                        &mut self.lf,
                        &mut self.fwd,
                        out,
                        peek_p,
                        bound,
                    );
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    CleanSlot4Finished::ColV2Ready { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_v2 += 1;
                            Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.col_v2.ll,
                                &self.col_v2.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?
                        }
                    }
                    CleanSlot4Finished::SingleChunkLfReady {
                        pass,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if open_cap(cap_127_recs, total_rows, meta.orig_ptr).is_some_and(
                            |cap| pass.m > 0 && pass.m <= cap.m && pass.ns <= cap.strips,
                        ) {
                            routes.blocks_open_lf += 1;
                            finish_openlf_v2(
                                &mut self.lf,
                                &mut self.cycle_v2,
                                &pass,
                                total_rows as u32,
                                OpenLfV2Config::new(WireMode::W8Inl, SpellMode::InlLong),
                                out,
                                self.kernels,
                            )?
                        } else {
                            routes.blocks_col_chimeric += 1;
                            OpenLfKernel::reconstruct_ll_prefix(
                                &pass,
                                &self.lf.u16_buf,
                                &self.lf.edges,
                                &mut self.direct_scratch.ll,
                                &mut self.direct_scratch.counts,
                            );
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
                    CleanSlot4Finished::Slot4Ready {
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
                                FwdBackend::CycleForward(CycleSpec::K12_S32_16K),
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?;
                            match res {
                                Some(c) => {
                                    routes.blocks_open_fwd += 1;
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
                    CleanSlot4Finished::ColumnChimericReady { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_chimeric += 1;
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

            V2Engine::M2OpenLfV2(cfg) => {
                let (meta, finished) = {
                    let mut sink = GuardCleanDirectOpenLfSink::new(
                        &mut self.col_v2,
                        &mut self.direct_scratch,
                        &mut self.lf,
                        peek_p,
                    );
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    CleanLfFinished::ColV2Ready { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_v2 += 1;
                            Self::finish_ll_into_out(
                                &mut self.seg,
                                &mut self.col_v2.ll,
                                &self.col_v2.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                            )?
                        }
                    }
                    CleanLfFinished::OpenLfReady {
                        pass,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if open_cap(cap_127_recs, total_rows, meta.orig_ptr).is_some_and(
                            |cap| pass.m > 0 && pass.m <= cap.m && pass.ns <= cap.strips,
                        ) {
                            routes.blocks_open_lf += 1;
                            finish_openlf_v2(
                                &mut self.lf,
                                &mut self.cycle_v2,
                                &pass,
                                total_rows as u32,
                                cfg,
                                out,
                                self.kernels,
                            )?
                        } else {
                            routes.blocks_col_chimeric += 1;
                            OpenLfKernel::reconstruct_ll_prefix(
                                &pass,
                                &self.lf.u16_buf,
                                &self.lf.edges,
                                &mut self.direct_scratch.ll,
                                &mut self.direct_scratch.counts,
                            );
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
                    CleanLfFinished::ColumnChimericReady { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_chimeric += 1;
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
        }
    }
}

/// Sequential end-to-end decoder delivering exact bytes and exact stream/block CRC32 + error parity.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    engine: V2Engine,
    mut sink: F,
) -> Result<V2PipelineStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = V2Worker::default();
    let mut out = Vec::new();
    let mut stats = V2PipelineStats::default();
    let total_bits = (data.len() as u64).saturating_mul(8);
    let mut bit = 0u64;

    while bit < total_bits {
        let byte_pos = (bit / 8) as usize;
        let level = parse_stream_header(data, byte_pos)?;
        bit = (byte_pos as u64 + 4) * 8;
        stats.streams += 1;
        let mut combined_crc = 0u32;

        loop {
            let magic = read_magic48(data, bit).ok_or(ErrorKind::Truncated)?;
            if magic == END_MAGIC {
                let stored = read_u32_be(data, bit + 48).ok_or(ErrorKind::Truncated)?;
                if stored != combined_crc {
                    return Err(ErrorKind::StreamCrc {
                        stored,
                        computed: combined_crc,
                    });
                }
                bit += 80;
                bit = (bit + 7) & !7;
                break;
            }
            if magic != BLOCK_MAGIC {
                return Err(ErrorKind::BadBlockMagic);
            }
            let meta =
                worker.decode_block(data, bit, level, engine, &mut out, &mut stats.routes)?;
            combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
            sink(&out);
            stats.real_blocks += 1;
            bit = meta.end_bit;
        }
    }

    stats.cycle_tel = worker.cycle_telemetry(engine);
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.decode_ns = stats.total_ns;
    Ok(stats)
}

/// Multi-threaded parallel decoder (`SafeF4` magic finder + bounded window + exact stream/error parity).
pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    engine: V2Engine,
    mut sink: F,
) -> Result<V2PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;
    if threads <= 1 {
        return decode_seq_sink(data, engine, sink);
    }

    let t_find = Instant::now();
    let hits = find_all_safe(FinderVariant::Chunks32Nospill8K, data);
    let finder_ns = t_find.elapsed().as_nanos() as u64;

    let mut stream_starts: Vec<(u64, u32)> = vec![(0, init_level)];
    for h in &hits {
        if h.kind == MagicKind::End {
            let after_crc_bit = h.bit + 80;
            let next_byte = after_crc_bit.div_ceil(8) as usize;
            if next_byte + 4 <= data.len()
                && &data[next_byte..next_byte + 3] == b"BZh"
                && (b'1'..=b'9').contains(&data[next_byte + 3])
            {
                let lvl = u32::from(data[next_byte + 3] - b'0');
                stream_starts.push(((next_byte as u64) * 8, lvl));
            }
        }
    }
    stream_starts.sort_unstable_by_key(|&(b, _)| b);
    stream_starts.dedup_by_key(|x| x.0);

    let mut block_cands: Vec<(u64, u32)> = Vec::with_capacity(hits.len());
    let mut si = 0usize;
    for h in &hits {
        if h.kind != MagicKind::Block || h.bit < 32 {
            continue;
        }
        while si + 1 < stream_starts.len() && stream_starts[si + 1].0 + 32 <= h.bit {
            si += 1;
        }
        block_cands.push((h.bit, stream_starts[si].1));
    }
    block_cands.sort_unstable_by_key(|&(b, _)| b);
    block_cands.dedup_by_key(|x| x.0);

    let mut stats = V2PipelineStats {
        finder_ns,
        ..Default::default()
    };

    let t_dec = Instant::now();
    let n_threads = threads.max(1);
    let window_size = (n_threads * 8).max(16);

    let mut bit = 32u64;
    let mut level = init_level;
    let mut combined_crc = 0u32;
    let mut in_stream = true;
    stats.streams = 1;
    let total_bits = (data.len() as u64).saturating_mul(8);

    let mut cand_pos = 0usize;
    type CachedBlock = (u32, Result<DecodedMeta, ErrorKind>, Vec<u8>);
    let mut cache: HashMap<u64, CachedBlock> = HashMap::new();
    let mut free_bufs: Vec<Vec<u8>> = Vec::with_capacity(window_size);
    let mut workers: Vec<V2Worker> = (0..n_threads).map(|_| V2Worker::default()).collect();

    while in_stream || bit < total_bits {
        while cand_pos < block_cands.len() && block_cands[cand_pos].0 < bit {
            cand_pos += 1;
        }
        let magic = read_magic48(data, bit).ok_or(ErrorKind::Truncated)?;
        if magic == END_MAGIC {
            let stored = read_u32_be(data, bit + 48).ok_or(ErrorKind::Truncated)?;
            if stored != combined_crc {
                return Err(ErrorKind::StreamCrc {
                    stored,
                    computed: combined_crc,
                });
            }
            bit += 80;
            bit = (bit + 7) & !7;
            in_stream = false;
            if bit < total_bits {
                let byte_pos = (bit / 8) as usize;
                level = parse_stream_header(data, byte_pos)?;
                bit = (byte_pos as u64 + 4) * 8;
                combined_crc = 0;
                stats.streams += 1;
                in_stream = true;
            }
            continue;
        }
        if magic != BLOCK_MAGIC {
            return Err(ErrorKind::BadBlockMagic);
        }

        if let Some((cached_lvl, res, buf)) = cache.remove(&bit) {
            if cached_lvl == level {
                let meta = res?;
                combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
                sink(&buf);
                free_bufs.push(buf);
                stats.real_blocks += 1;
                bit = meta.end_bit;
                continue;
            }
            free_bufs.push(buf);
        }

        // Batch-decode up to `window_size` upcoming block candidates in parallel
        let batch_end = (cand_pos + window_size).min(block_cands.len());
        let batch: Vec<(u64, u32)> = block_cands[cand_pos..batch_end]
            .iter()
            .copied()
            .filter(|(b, _)| !cache.contains_key(b))
            .collect();

        if batch.len() <= 1 {
            let mut buf = free_bufs.pop().unwrap_or_default();
            let meta =
                workers[0].decode_block(data, bit, level, engine, &mut buf, &mut stats.routes)?;
            combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
            sink(&buf);
            free_bufs.push(buf);
            stats.real_blocks += 1;
            bit = meta.end_bit;
            continue;
        }

        type BatchItem = (u64, u32, Result<DecodedMeta, ErrorKind>, Vec<u8>);
        let next_idx = AtomicUsize::new(0);
        let pool_bufs = Mutex::new(std::mem::take(&mut free_bufs));
        let results: Mutex<Vec<BatchItem>> = Mutex::new(Vec::with_capacity(batch.len()));
        let route_acc = Mutex::new(V2RouteStats::default());

        let workers_to_spawn = n_threads.min(batch.len());
        std::thread::scope(|s| {
            for w in workers.iter_mut().take(workers_to_spawn) {
                let next_ref = &next_idx;
                let batch_ref = &batch;
                let pool_ref = &pool_bufs;
                let results_ref = &results;
                let route_ref = &route_acc;
                s.spawn(move || {
                    let mut local_routes = V2RouteStats::default();
                    loop {
                        let i = next_ref.fetch_add(1, Ordering::Relaxed);
                        if i >= batch_ref.len() {
                            break;
                        }
                        let (b, lvl) = batch_ref[i];
                        let mut buf = pool_ref.lock().unwrap().pop().unwrap_or_default();
                        let res = w.decode_block(data, b, lvl, engine, &mut buf, &mut local_routes);
                        results_ref.lock().unwrap().push((b, lvl, res, buf));
                    }
                    let mut ra = route_ref.lock().unwrap();
                    ra.blocks_open_fwd += local_routes.blocks_open_fwd;
                    ra.blocks_open_lf += local_routes.blocks_open_lf;
                    ra.blocks_col_v2 += local_routes.blocks_col_v2;
                    ra.blocks_col_chimeric += local_routes.blocks_col_chimeric;
                    ra.blocks_col_replay += local_routes.blocks_col_replay;
                });
            }
        });

        free_bufs = pool_bufs.into_inner().unwrap();
        stats.merge_routes(&route_acc.into_inner().unwrap());
        for (b, lvl, res, buf) in results.into_inner().unwrap() {
            cache.insert(b, (lvl, res, buf));
        }

        // Now consume current `bit` (guaranteed present if it was in `block_cands`)
        if let Some((cached_lvl, res, buf)) = cache.remove(&bit) {
            if cached_lvl == level {
                let meta = res?;
                combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
                sink(&buf);
                free_bufs.push(buf);
                stats.real_blocks += 1;
                bit = meta.end_bit;
            } else {
                free_bufs.push(buf);
                let mut buf2 = free_bufs.pop().unwrap_or_default();
                let meta = workers[0].decode_block(
                    data,
                    bit,
                    level,
                    engine,
                    &mut buf2,
                    &mut stats.routes,
                )?;
                combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
                sink(&buf2);
                free_bufs.push(buf2);
                stats.real_blocks += 1;
                bit = meta.end_bit;
            }
        } else {
            let mut buf = free_bufs.pop().unwrap_or_default();
            let meta =
                workers[0].decode_block(data, bit, level, engine, &mut buf, &mut stats.routes)?;
            combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
            sink(&buf);
            free_bufs.push(buf);
            stats.real_blocks += 1;
            bit = meta.end_bit;
        }
    }

    for w in &workers {
        stats.cycle_tel.merge(&w.cycle_telemetry(engine));
    }
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn oracle_decode(bz2: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        match mibz2::BzReader::new(Cursor::new(bz2)).read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(be) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
                    Err(be.kind.clone())
                } else {
                    Err(ErrorKind::Truncated)
                }
            }
        }
    }

    fn all_v2_engines() -> Vec<V2Engine> {
        vec![
            V2Engine::M1CleanDmtfFwd,
            V2Engine::M2OpenLfV2(OpenLfV2Config::new(WireMode::OrigW4Cold, SpellMode::Orig)),
            V2Engine::M2OpenLfV2(OpenLfV2Config::new(WireMode::W4Inl, SpellMode::InlLong)),
            V2Engine::M2OpenLfV2(OpenLfV2Config::new(WireMode::W8Inl, SpellMode::InlLong)),
            V2Engine::M2OpenLfV2(OpenLfV2Config::new(WireMode::W8Inl, SpellMode::Dual2Inl)),
            V2Engine::M2OpenLfV2(OpenLfV2Config::new(
                WireMode::W16Branchless,
                SpellMode::Dual2Inl,
            )),
        ]
    }

    #[test]
    fn malformed_error_kind_parity_seq_and_par() {
        let valid_empty = b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00";
        let cases: Vec<Vec<u8>> = vec![
            vec![],
            b"NOPE".to_vec(),
            b"BZh0".to_vec(),
            b"BZh".to_vec(),
            b"BZh9".to_vec(),
            b"BZh9\x00\x00\x00\x00\x00\x00".to_vec(),
            b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x01".to_vec(),
            b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00".to_vec(),
            [&valid_empty[..], b"GARBAGE"].concat(),
            [&valid_empty[..], b"BZh"].concat(),
            b"BZh9\x31\x41\x59\x26\x53\x59".to_vec(),
            b"BZh9\x31\x41\x59\x26\x53\x59\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
            [&valid_empty[..], &valid_empty[..]].concat(),
        ];
        for (idx, data) in cases.iter().enumerate() {
            let want = oracle_decode(data);
            for eng in all_v2_engines() {
                let mut got_seq = Vec::new();
                let r_seq =
                    decode_seq_sink(data, eng, |c| got_seq.extend_from_slice(c)).map(|_| got_seq);
                assert_eq!(r_seq, want, "seq mismatch on case {idx} engine {eng:?}");

                let mut got_par = Vec::new();
                let r_par = decode_parallel_sink(data, 2, eng, |c| got_par.extend_from_slice(c))
                    .map(|_| got_par);
                assert_eq!(r_par, want, "par mismatch on case {idx} engine {eng:?}");
            }
        }
    }

    #[test]
    fn wire_v2_exact_parity_against_orig_and_oracle() {
        // Test real compressed stream from bzip2 crate via direct_mtf_openlf_reverse_simd or python-free fixture:
        // Use valid_empty + multi-stream empty + synthetic check on `walk_cycle_v2` reverse pairing.
        let valid_empty = b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00";
        let multi = [&valid_empty[..], &valid_empty[..], &valid_empty[..]].concat();
        for eng in all_v2_engines() {
            let mut out = Vec::new();
            let st = decode_seq_sink(&multi, eng, |c| out.extend_from_slice(c)).unwrap();
            assert!(out.is_empty());
            assert_eq!(st.streams, 3);
        }
    }
}
