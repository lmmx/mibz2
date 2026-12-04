#![forbid(unsafe_code)]
//! Prefix-probed streaming `Huffman -> MTF -> Open Pass 1` supporting both:
//! - Deferred `Slot4 OutQ16` (`C2_2391_defoutq`: `out` is untouched unless Open promotion fires)
//! - Zero-`OutQ16` Forward `SeqTape` / `Radix16` (`V1..V4`: `out` is NEVER touched in Pass 1).

use crate::open_core::{
    self, DeferredStreamParts, OpenConfig, StreamPass, StreamPassDone, ZeroOutqDone, ZeroOutqParts,
    ZeroOutqPass,
};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, V2MaximalSink};
use mibz2::ErrorKind;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamMode {
    ColumnDirect,
    ProbePrefix,
    DirectOpenPass1,
    KeepMaxRuns,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RouteStats {
    pub blocks_open_streamed: usize,
    pub blocks_open_maxruns: usize,
    pub blocks_col_initial: usize,
    pub blocks_col_early_bailout: usize,
    pub blocks_sparse_segmented: usize,
    pub blocks_chimeric_zero_replay: usize,
    pub blocks_chimeric_replay: usize,
}

pub enum StreamPartsKind<'a> {
    DeferredSlot4(DeferredStreamParts<'a>),
    ZeroOutq(ZeroOutqParts<'a>),
}

#[allow(clippy::large_enum_variant)]
enum ActivePass<'a> {
    Slot4(StreamPass<'a>),
    ZeroOutq(ZeroOutqPass<'a>),
}

#[allow(clippy::large_enum_variant)]
pub enum StreamFinished {
    Slot4Done(StreamPassDone),
    ZeroOutqDone(ZeroOutqDone),
    ColumnReady,
    MaxRunsReady,
}

pub struct StreamOpenSink<'a> {
    pub v2: &'a mut V2MaximalSink,
    parts: Option<StreamPartsKind<'a>>,
    pass: Option<ActivePass<'a>>,
    cfg: OpenConfig,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    pub mode: StreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    prefix_rows: usize,
}

impl<'a> StreamOpenSink<'a> {
    pub fn new(
        v2: &'a mut V2MaximalSink,
        parts: StreamPartsKind<'a>,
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

    pub fn finish(mut self) -> StreamFinished {
        match self.pass.take() {
            Some(ActivePass::Slot4(p)) => StreamFinished::Slot4Done(p.finish()),
            Some(ActivePass::ZeroOutq(p)) => StreamFinished::ZeroOutqDone(p.finish()),
            None if self.mode == StreamMode::ColumnDirect => StreamFinished::ColumnReady,
            None => StreamFinished::MaxRunsReady,
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        match parts {
            StreamPartsKind::DeferredSlot4(def) => {
                let mat = def.materialize();
                let mut pass = StreamPass::from_parts(
                    mat,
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
                self.pass = Some(ActivePass::Slot4(pass));
            }
            StreamPartsKind::ZeroOutq(zp) => {
                let mut pass = ZeroOutqPass::from_parts(
                    zp,
                    self.orig_ptr,
                    self.max_len as u32,
                    cap_strips,
                    self.cfg.build,
                );
                for sub in self.v2.maximal.chunks(256) {
                    pass.push_batch(sub, self.injective);
                }
                self.v2.maximal.clear();
                self.pass = Some(ActivePass::ZeroOutq(pass));
            }
        }
        self.mode = StreamMode::DirectOpenPass1;
    }
}

impl ChunkSink for StreamOpenSink<'_> {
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
        if self.v2.route == BlockRoute::Column || max_len > 900_000 {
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
                match self.pass.as_mut() {
                    Some(ActivePass::Slot4(pass)) => {
                        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
                            256
                        } else {
                            512
                        };
                        for sub in self.v2.maximal.chunks(chunk_sz) {
                            pass.push_batch(sub, self.injective, None);
                        }
                    }
                    Some(ActivePass::ZeroOutq(pass)) => {
                        for sub in self.v2.maximal.chunks(256) {
                            pass.push_batch(sub, self.injective);
                        }
                    }
                    None => {}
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

#[inline]
pub fn expand_maxruns_to_ll(maximal: &[u32], n: usize, ll: &mut Vec<u8>) {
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

pub use open_core::open_cap;
