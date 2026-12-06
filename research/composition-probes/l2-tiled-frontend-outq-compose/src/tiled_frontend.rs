#![forbid(unsafe_code)]
//! L2-tiled phase-decoupled `Huffman -> AVX2 MTF -> Slot4 OutQ16` front-end.
//!
//! Separates the 32 KiB L1d working sets of:
//! - `fused_huff` (4..6 x 4 KiB Huffman LUTs = 16-24 KiB + 4 KiB chunk)
//! - `V2MaximalSink` (AVX2 bitmap prescan + k<32 MTF)
//! - `StreamPass` (256 active Slot4 OutQ16 byte-bucket lines = ~20 KiB)
//!
//! Supports matched 4 KiB coupled (`Coupled4K`), 2-phase L2-tiled (`TwoPhaseSub`),
//! 3-phase L2-tiled (`ThreePhaseBatch`), and direct `V4L2Scratch` whole-block
//! (`V4L2Whole`) schedules with calibrated upfront `ColumnDirect` bailout.

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use mibz2::ErrorKind;
use zero_outq_forward_dense_anchor::open_core::{
    DeferredStreamParts, OpenConfig, StreamPass, StreamPassDone,
};

/// 64-byte aligned 4 KiB chunk slot so AVX2 prescans run zero-copy directly on staged tiles.
#[repr(C, align(64))]
#[derive(Clone)]
pub struct TileSlot {
    pub bytes: [u8; CHUNK_LEN],
}

impl Default for TileSlot {
    fn default() -> Self {
        Self {
            bytes: [0u8; CHUNK_LEN],
        }
    }
}

/// Reusable per-worker L2 tile staging arena (allocated lazily only for Open-promoted blocks).
#[derive(Default)]
pub struct TileArena {
    pub slots: Vec<TileSlot>,
    pub lens: Vec<u16>,
    pub patch_starts: Vec<u32>,
    pub patch_pos: Vec<u16>,
    pub peak_slots: usize,
    pub peak_patches: usize,
    pub peak_maximal: usize,
}

impl TileArena {
    #[inline]
    pub fn reset_block(&mut self) {
        self.lens.clear();
        self.patch_starts.clear();
        self.patch_pos.clear();
    }

    #[inline]
    pub fn clear_tile(&mut self) {
        self.lens.clear();
        self.patch_starts.clear();
        self.patch_pos.clear();
    }

    pub fn peak_bytes(&self) -> usize {
        self.peak_slots * core::mem::size_of::<TileSlot>()
            + self.peak_slots * (core::mem::size_of::<u16>() + core::mem::size_of::<u32>())
            + self.peak_patches * core::mem::size_of::<u16>()
            + self.peak_maximal * core::mem::size_of::<u32>()
    }

    pub fn current_cap_bytes(&self) -> usize {
        self.slots.capacity() * core::mem::size_of::<TileSlot>()
            + self.lens.capacity() * core::mem::size_of::<u16>()
            + self.patch_starts.capacity() * core::mem::size_of::<u32>()
            + self.patch_pos.capacity() * core::mem::size_of::<u16>()
    }

    #[inline]
    fn push_chunk(&mut self, chunk: &[u8; CHUNK_LEN], len: usize, patches: &[u16]) {
        let idx = self.lens.len();
        if idx >= self.slots.len() {
            self.slots.push(TileSlot::default());
        }
        let dst = &mut self.slots[idx].bytes;
        // Copy payload + 32-byte AVX2 tail zero-padding (matches CHUNK_LEN >= len + 32).
        dst[..len].copy_from_slice(&chunk[..len]);
        let pad_end = (len + 32).min(CHUNK_LEN);
        dst[len..pad_end].fill(0);

        self.patch_starts.push(self.patch_pos.len() as u32);
        self.patch_pos.extend_from_slice(patches);
        self.lens.push(len as u16);
        if self.lens.len() > self.peak_slots {
            self.peak_slots = self.lens.len();
        }
        if self.patch_pos.len() > self.peak_patches {
            self.peak_patches = self.patch_pos.len();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSchedule {
    /// Matched #2391 / C2_defoutq 4 KiB coupled callback.
    Coupled4K,
    /// M1: Huffman fills `max_slots` x 4 KiB tile; drain runs 4 KiB sub-tile MTF -> OutQ16.
    TwoPhaseSub { max_slots: usize },
    /// M2: Huffman fills `max_slots` x 4 KiB tile; drain runs all AVX2 MTF first, then one
    /// uninterrupted 256-way Slot4 OutQ16 scatter over the tile's `maximal` runs.
    ThreePhaseBatch { max_slots: usize },
    /// M2_v4l2_3ph: direct `V4L2Scratch` (register-pinned 16x4 KiB tile AVX2 MTF) -> OutQ16.
    V4L2Whole,
    /// Stage-2 Callgrind-driven refinement: `V4L2Scratch` with exact `lo..=hi` `open_cap` sandwich
    /// (eliminating the `v4.maximal` post-scan on ~99% of blocks) + header `n_selectors` peek for
    /// upfront `col_direct_pct` zero-replay `ColumnDirect` routing.
    V4L2Opt,
}

impl TileSchedule {
    pub fn name(self) -> &'static str {
        match self {
            Self::Coupled4K => "coupled4k",
            Self::TwoPhaseSub { max_slots: 4 } => "m1_t16_sub",
            Self::TwoPhaseSub { max_slots: 8 } => "m1_t32_sub",
            Self::TwoPhaseSub { max_slots: 16 } => "m1_t64_sub",
            Self::TwoPhaseSub { max_slots: 32 } => "m1_t128_sub",
            Self::TwoPhaseSub { .. } => "m1_whole_sub",
            Self::ThreePhaseBatch { max_slots: 4 } => "m2_t16_3ph",
            Self::ThreePhaseBatch { max_slots: 8 } => "m2_t32_3ph",
            Self::ThreePhaseBatch { max_slots: 16 } => "m2_t64_3ph",
            Self::ThreePhaseBatch { max_slots: 32 } => "m2_t128_3ph",
            Self::ThreePhaseBatch { .. } => "m2_whole_3ph",
            Self::V4L2Whole => "m2_v4l2_3ph",
            Self::V4L2Opt => "m2_v4l2_opt",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutqStorage {
    /// Deferred `out` reuse (C2_defoutq: 0 B extra heap).
    DeferredOut,
    /// Persistent worker-private hot `OutQ16` buffer (V6_priv_hot_outq: zero per-block memset).
    PrivateHotOutq,
    /// Zero-extra-heap recycled `out` slot without per-block `clear()` (V6c_out_nomemset).
    RecycledNoMemset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiledStreamMode {
    ColumnDirect,
    ProbePrefix,
    DirectOpenPass1,
    KeepMaxRuns,
}

#[allow(clippy::large_enum_variant)]
pub enum TiledFinished {
    Slot4Done(StreamPassDone),
    ColumnReady,
    MaxRunsReady,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrontendStats {
    pub tiles_flushed: u64,
    pub chunks_staged: u64,
    pub huff_callbacks: u64,
}

pub struct TiledOpenSink<'a> {
    pub v2: &'a mut V2MaximalSink,
    pub tile: &'a mut TileArena,
    parts: Option<DeferredStreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    schedule: TileSchedule,
    col_direct_pct: usize,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    pub mode: TiledStreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    prefix_rows: usize,
    pub stats: FrontendStats,
}

impl<'a> TiledOpenSink<'a> {
    pub fn new(
        v2: &'a mut V2MaximalSink,
        tile: &'a mut TileArena,
        parts: DeferredStreamParts<'a>,
        orig_ptr: u32,
        cfg: OpenConfig,
        schedule: TileSchedule,
        col_direct_pct: usize,
    ) -> Self {
        Self {
            v2,
            tile,
            parts: Some(parts),
            pass: None,
            cfg,
            schedule,
            col_direct_pct,
            orig_ptr,
            max_len: 0,
            injective: true,
            mode: TiledStreamMode::ProbePrefix,
            bailed_early: false,
            started_column: false,
            prefix_rows: 0,
            stats: FrontendStats::default(),
        }
    }

    pub fn finish(mut self) -> TiledFinished {
        match self.pass.take() {
            Some(p) => TiledFinished::Slot4Done(p.finish()),
            None if self.mode == TiledStreamMode::ColumnDirect => TiledFinished::ColumnReady,
            None => TiledFinished::MaxRunsReady,
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let def = self
            .parts
            .take()
            .expect("DeferredStreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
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
        if self.v2.maximal.len() > self.tile.peak_maximal {
            self.tile.peak_maximal = self.v2.maximal.len();
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
        self.mode = TiledStreamMode::DirectOpenPass1;
    }

    #[inline(never)]
    fn drain_tile_two_phase(&mut self, final_chunk_is_eof: bool) -> Result<(), ErrorKind> {
        let count = self.tile.lens.len();
        if count == 0 {
            return Ok(());
        }
        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
            256
        } else {
            512
        };
        let pass = self.pass.as_mut().expect("StreamPass active");
        for i in 0..count {
            let len = self.tile.lens[i] as usize;
            let p_start = self.tile.patch_starts[i] as usize;
            let p_end = if i + 1 < count {
                self.tile.patch_starts[i + 1] as usize
            } else {
                self.tile.patch_pos.len()
            };
            let is_last = final_chunk_is_eof && (i + 1 == count);
            debug_assert!(self.v2.maximal.is_empty());
            self.v2.flush_chunk(
                &self.tile.slots[i].bytes,
                len,
                &self.tile.patch_pos[p_start..p_end],
                is_last,
            )?;
            if self.v2.maximal.len() > self.tile.peak_maximal {
                self.tile.peak_maximal = self.v2.maximal.len();
            }
            for sub in self.v2.maximal.chunks(chunk_sz) {
                pass.push_batch(sub, self.injective, None);
            }
            self.v2.maximal.clear();
        }
        self.tile.clear_tile();
        self.stats.tiles_flushed += 1;
        Ok(())
    }

    #[inline(never)]
    fn drain_tile_three_phase(&mut self, final_chunk_is_eof: bool) -> Result<(), ErrorKind> {
        let count = self.tile.lens.len();
        if count == 0 {
            return Ok(());
        }
        debug_assert!(self.v2.maximal.is_empty());
        // Phase 2a: Uninterrupted AVX2 MTF across all sub-tiles of this L2 tile.
        for i in 0..count {
            let len = self.tile.lens[i] as usize;
            let p_start = self.tile.patch_starts[i] as usize;
            let p_end = if i + 1 < count {
                self.tile.patch_starts[i + 1] as usize
            } else {
                self.tile.patch_pos.len()
            };
            let is_last = final_chunk_is_eof && (i + 1 == count);
            self.v2.flush_chunk(
                &self.tile.slots[i].bytes,
                len,
                &self.tile.patch_pos[p_start..p_end],
                is_last,
            )?;
        }
        if self.v2.maximal.len() > self.tile.peak_maximal {
            self.tile.peak_maximal = self.v2.maximal.len();
        }
        // Phase 2b: Uninterrupted 256-way Slot4 OutQ16 scatter over tile's maximal runs.
        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
            256
        } else {
            512
        };
        let pass = self.pass.as_mut().expect("StreamPass active");
        for sub in self.v2.maximal.chunks(chunk_sz) {
            pass.push_batch(sub, self.injective, None);
        }
        self.v2.maximal.clear();
        self.tile.clear_tile();
        self.stats.tiles_flushed += 1;
        Ok(())
    }
}

impl ChunkSink for TiledOpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        let est_syms = n_sel.saturating_mul(50);
        let force_col = max_len > 900_000
            || max_len >= (1 << 24)
            || 4 * est_syms > 3 * max_len
            || (self.col_direct_pct > 0 && est_syms * 100 >= max_len * self.col_direct_pct);
        self.v2.mode = if force_col {
            RouteMode::ForceColumn
        } else {
            RouteMode::Adaptive
        };
        self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        self.tile.reset_block();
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

        if self.v2.route == BlockRoute::Column || force_col {
            self.v2.route = BlockRoute::Column;
            self.mode = TiledStreamMode::ColumnDirect;
            self.started_column = true;
        } else if est_syms * 100 >= max_len * 32 {
            self.mode = TiledStreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
        } else {
            self.mode = TiledStreamMode::ProbePrefix;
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
        self.stats.huff_callbacks += 1;
        match self.mode {
            TiledStreamMode::ColumnDirect | TiledStreamMode::KeepMaxRuns => {
                self.v2.flush_chunk(chunk, len, patches, is_final)
            }
            TiledStreamMode::DirectOpenPass1 => match self.schedule {
                TileSchedule::Coupled4K => {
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
                TileSchedule::TwoPhaseSub { max_slots } => {
                    self.tile.push_chunk(chunk, len, patches);
                    self.stats.chunks_staged += 1;
                    if is_final || self.tile.lens.len() >= max_slots {
                        self.drain_tile_two_phase(is_final)?;
                    }
                    Ok(())
                }
                TileSchedule::ThreePhaseBatch { max_slots } => {
                    self.tile.push_chunk(chunk, len, patches);
                    self.stats.chunks_staged += 1;
                    if is_final || self.tile.lens.len() >= max_slots {
                        self.drain_tile_three_phase(is_final)?;
                    }
                    Ok(())
                }
                TileSchedule::V4L2Whole | TileSchedule::V4L2Opt => {
                    unreachable!("V4L2Whole/V4L2Opt uses read_item_v4_l2_with_scan directly")
                }
            },
            TiledStreamMode::ProbePrefix => {
                let prev_len = self.v2.maximal.len();
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                for &packed in &self.v2.maximal[prev_len..] {
                    self.prefix_rows += (packed & 0x00FF_FFFF) as usize;
                }
                if is_final {
                    self.mode = TiledStreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    let cap127 = self.v2.cap_127_recs;
                    if cap127 * 100 >= self.prefix_rows * 28 {
                        self.mode = TiledStreamMode::KeepMaxRuns;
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
