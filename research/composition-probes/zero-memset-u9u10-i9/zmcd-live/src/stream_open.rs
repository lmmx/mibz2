#![forbid(unsafe_code)]
//! Calibrated prefix-probed streaming `Huffman -> MTF -> Open Pass 1` sink.
//!
//! Routing matches `#2436` (`ColumnDirectPrefetched`):
//! - `est_syms >= 42%` of `max_len` (e.g. `text`, `records`, `random`): routed immediately to
//!   `BlockRoute::Column` (`ColumnDirect`) at bit 0 — zero `v2.maximal` buffering, zero `OutQ16`
//!   allocation or `out` touch.
//! - `32% <= est_syms < 42%`: kept in `KeepMaxRuns` so dense Wikidata Open blocks remain eligible
//!   for `open_cap` without risking chimeric replay.
//! - `est_syms < 32%`: probes chunk 0 (`cap127 >= 28%` bails to `KeepMaxRuns`; otherwise promotes
//!   to `DirectOpenPass1` streaming straight into `OutQ16`).

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, V2MaximalSink};
use mibz2::ErrorKind;

use crate::open_core::{DeferredStreamParts, OpenConfig, StreamPass, StreamPassDone};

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
    pub blocks_chimeric_replay: usize,
}

impl RouteStats {
    pub fn merge(&mut self, other: &Self) {
        self.blocks_open_streamed += other.blocks_open_streamed;
        self.blocks_open_maxruns += other.blocks_open_maxruns;
        self.blocks_col_initial += other.blocks_col_initial;
        self.blocks_col_early_bailout += other.blocks_col_early_bailout;
        self.blocks_sparse_segmented += other.blocks_sparse_segmented;
        self.blocks_chimeric_replay += other.blocks_chimeric_replay;
    }
}

#[allow(clippy::large_enum_variant)]
pub enum StreamFinished {
    OpenStreamDone(StreamPassDone),
    ColumnReady,
    MaxRunsReady,
}

pub struct StreamOpenSink<'a> {
    pub v2: &'a mut V2MaximalSink,
    parts: Option<DeferredStreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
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
        parts: DeferredStreamParts<'a>,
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
            Some(p) => StreamFinished::OpenStreamDone(p.finish()),
            None if self.mode == StreamMode::ColumnDirect => StreamFinished::ColumnReady,
            None => StreamFinished::MaxRunsReady,
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let parts = self
            .parts
            .take()
            .expect("DeferredStreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut pass = parts.start_pass(self.orig_ptr, self.max_len as u32, cap_strips);
        for sub in self.v2.maximal.chunks(256) {
            pass.push_batch(sub, self.injective);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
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
                    for sub in self.v2.maximal.chunks(256) {
                        pass.push_batch(sub, self.injective);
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
