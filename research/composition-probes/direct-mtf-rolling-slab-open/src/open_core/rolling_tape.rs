#![forbid(unsafe_code)]
//! Zero-Copy Pooled-Chunk Dense-Anchor `CO-L1RC` (`ZCP-CO`) and Online Cycle-Front
//! Rolling-Drain (`ZCP-CFRD`) Open-block walk + single-slab L1d-hot Stateless-Cut SIMD
//! `AVX2 RLE1 + PCLMULQDQ CRC32` backend.
//!
//! 100% `#![forbid(unsafe_code)]`:
//! - Uses a single contiguous `Vec<[Cell<u16>; CHUNK]>` pool (`512 B` chunks) so `K` lanes write
//!   codes directly into their final chunk with zero `chase_buf` and zero `extend_from_slice`.
//! - Supports dense anchors `S in {32, 64}` (`< 2 KiB` metadata, zero per-anchor output slabs)
//!   with exact `O(1)` arithmetic anchor lookup (`anchor_idx`).
//! - In Rolling-Drain mode (`ROLLING = true`), prioritizes `cur_head` (cycle origin `0` onward)
//!   and immediately spells finished cycle-front segments into the `8 KiB` L1d-hot slab +
//!   stateless-cut SIMD RLE1+CRC32 while recycling their `512 B` tape chunks back to `free_list`.
//! - Removes `total_bwt += wl` from the Phase-B hot loop by tracking `flushed_bwt` inside
//!   `#[cold] flush_slab_simd`.

use super::{emit, long_word, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};
use std::cell::Cell;

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const CHUNK: usize = 256; // 256 x u16 = 512 B per zero-copy tape chunk
const MAX_ANCHORS: usize = 64;
const MAX_LANES: usize = 12;
const SLAB: usize = 8192;
const SLAB_BUF_LEN: usize = SLAB + 2 * INLINE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollingWalkMode {
    /// V1: Batch-all zero-copy pooled `S=32, K=8, SLAB=8 KiB` (direct Cell<u16> pool chase).
    ZcpS32K8,
    /// V1: Batch-all zero-copy pooled `S=64, K=8, SLAB=8 KiB`.
    ZcpS64K8,
    /// V1: Batch-all zero-copy pooled `S=64, K=12, SLAB=8 KiB`.
    ZcpS64K12,
    /// V1: Online Cycle-Front Rolling Drain `S=32, K=8, SLAB=8 KiB` (direct Cell<u16> pool chase).
    RdS32K8,
    /// V1: Online Cycle-Front Rolling Drain `S=64, K=8, SLAB=8 KiB`.
    RdS64K8,
    /// V1: Online Cycle-Front Rolling Drain `S=64, K=12, SLAB=8 KiB`.
    RdS64K12,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + dense anchors `S=32, K=8` + 204-insn speller.
    CoDenseS32K8,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + dense anchors `S=64, K=8` + 204-insn speller.
    CoDenseS64K8,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + dense anchors `S=64, K=12` + 204-insn speller.
    CoDenseS64K12,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + dense anchors `S=32, K=12` + 204-insn speller.
    CoDenseS32K12,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + Online Rolling Drain `S=32, K=8`.
    RdDenseS32K8,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + Online Rolling Drain `S=64, K=8`.
    RdDenseS64K8,
    /// V2 Rescue: Register-resident 1-base `chase_batch` + Online Rolling Drain `S=64, K=12`.
    RdDenseS64K12,
}

impl RollingWalkMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::ZcpS32K8 => "ZCP32_K8",
            Self::ZcpS64K8 => "ZCP64_K8",
            Self::ZcpS64K12 => "ZCP64_K12",
            Self::RdS32K8 => "RD32_K8",
            Self::RdS64K8 => "RD64_K8",
            Self::RdS64K12 => "RD64_K12",
            Self::CoDenseS32K8 => "COD32_K8",
            Self::CoDenseS64K8 => "COD64_K8",
            Self::CoDenseS32K12 => "COD32_K12",
            Self::CoDenseS64K12 => "COD64_K12",
            Self::RdDenseS32K8 => "RDD32_K8",
            Self::RdDenseS64K8 => "RDD64_K8",
            Self::RdDenseS64K12 => "RDD64_K12",
        }
    }

    #[inline]
    pub fn anchors(self) -> usize {
        match self {
            Self::ZcpS32K8
            | Self::RdS32K8
            | Self::CoDenseS32K8
            | Self::CoDenseS32K12
            | Self::RdDenseS32K8 => 32,
            Self::ZcpS64K8
            | Self::ZcpS64K12
            | Self::RdS64K8
            | Self::RdS64K12
            | Self::CoDenseS64K8
            | Self::CoDenseS64K12
            | Self::RdDenseS64K8
            | Self::RdDenseS64K12 => 64,
        }
    }

    #[inline]
    pub fn lanes(self) -> usize {
        match self {
            Self::ZcpS32K8
            | Self::ZcpS64K8
            | Self::RdS32K8
            | Self::RdS64K8
            | Self::CoDenseS32K8
            | Self::CoDenseS64K8
            | Self::RdDenseS32K8
            | Self::RdDenseS64K8 => 8,
            Self::ZcpS64K12
            | Self::RdS64K12
            | Self::CoDenseS32K12
            | Self::CoDenseS64K12
            | Self::RdDenseS64K12 => 12,
        }
    }

    #[inline]
    pub fn is_rolling(self) -> bool {
        matches!(
            self,
            Self::RdS32K8
                | Self::RdS64K8
                | Self::RdS64K12
                | Self::RdDenseS32K8
                | Self::RdDenseS64K8
                | Self::RdDenseS64K12
        )
    }
}

/// Exact telemetry accumulated across blocks for census (eff_K, peak tape bytes, flushes).
#[derive(Clone, Copy, Debug, Default)]
pub struct WalkCensus {
    pub blocks: u64,
    pub total_steps: u64,
    pub chase_ticks: u64,
    pub peak_live_tape_bytes: usize,
    pub sum_peak_live_tape_bytes: u64,
    pub sum_full_tape_bytes: u64,
    pub slab_flushes: u64,
    pub rolling_drains: u64,
    pub fallbacks: u64,
}

impl WalkCensus {
    pub fn merge(&mut self, other: &Self) {
        self.blocks += other.blocks;
        self.total_steps += other.total_steps;
        self.chase_ticks += other.chase_ticks;
        self.peak_live_tape_bytes = self.peak_live_tape_bytes.max(other.peak_live_tape_bytes);
        self.sum_peak_live_tape_bytes += other.sum_peak_live_tape_bytes;
        self.sum_full_tape_bytes += other.sum_full_tape_bytes;
        self.slab_flushes += other.slab_flushes;
        self.rolling_drains += other.rolling_drains;
        self.fallbacks += other.fallbacks;
    }

    pub fn eff_k(&self) -> f64 {
        if self.chase_ticks == 0 {
            0.0
        } else {
            self.total_steps as f64 / self.chase_ticks as f64
        }
    }
}

#[inline]
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide
        && m >= MIN_ROWS
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Exact `O(1)` arithmetic inverse of `a_k = (mark + floor(k * m / S)) % m` for `m >= S`.
#[inline(always)]
pub fn anchor_idx<const S: usize>(j: u32, mark: u32, m: usize) -> usize {
    let d = if j >= mark {
        (j - mark) as u64
    } else {
        (j as u64) + (m as u64) - (mark as u64)
    };
    ((d * (S as u64) + (S as u64 - 1)) / (m as u64)) as usize
}

/// Reusable zero-copy pooled-chunk + register-resident dense-anchor tape arena (`#![forbid(unsafe_code)]`).
pub(super) struct RollingArena {
    /// V1: Contiguous flat pool of `512 B` `[Cell<u16>; 256]` tape chunks.
    pool: Vec<[Cell<u16>; CHUNK]>,
    /// V1: Stack of available chunk indices in `pool`.
    free_list: Vec<u32>,
    /// V2: Persistent L1d-hot 1-base-register chase staging buffer (`12 * 256 * 2 B = 6 KiB`).
    chase_buf: Box<[[u16; CHUNK]; MAX_LANES]>,
    /// V2 batch-all: Contiguous flat `u16` tape (`2 * m` bytes, zero fragmentation).
    flat_tape: Vec<u16>,
    /// V2 rolling-drain: Contiguous flat pool of `512 B` `[u16; 256]` chunks (zero `Cell`).
    u16_pool: Vec<[u16; CHUNK]>,
    u16_free_list: Vec<u32>,
    /// Per-segment list of `(start_or_chunk_id, len)` handles.
    seg_chunks: [Vec<(u32, u16)>; MAX_ANCHORS],
    /// Single L1d-hot scratch slab for Phase-B spelling (`8 KiB + 32 B` overrun).
    slab: Box<[u8; SLAB_BUF_LEN]>,
    /// Fallback raw buffer used only on corrupt/periodic fallback.
    fallback_bwt: Vec<u8>,
    /// Live chunk accounting for census.
    live_chunks: usize,
    peak_live_chunks: usize,
    pub census: WalkCensus,
}

impl Default for RollingArena {
    fn default() -> Self {
        Self {
            pool: Vec::new(),
            free_list: Vec::new(),
            chase_buf: Box::new([[0u16; CHUNK]; MAX_LANES]),
            flat_tape: Vec::new(),
            u16_pool: Vec::new(),
            u16_free_list: Vec::new(),
            seg_chunks: std::array::from_fn(|_| Vec::new()),
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            fallback_bwt: Vec::new(),
            live_chunks: 0,
            peak_live_chunks: 0,
            census: WalkCensus::default(),
        }
    }
}

impl RollingArena {
    pub(super) fn scratch_bytes(&self) -> usize {
        let seg_b: usize = self
            .seg_chunks
            .iter()
            .map(|v| v.capacity() * std::mem::size_of::<(u32, u16)>())
            .sum();
        self.pool.capacity() * CHUNK * 2
            + self.free_list.capacity() * 4
            + self.flat_tape.capacity() * 2
            + self.u16_pool.capacity() * CHUNK * 2
            + self.u16_free_list.capacity() * 4
            + MAX_LANES * CHUNK * 2
            + seg_b
            + SLAB_BUF_LEN
            + self.fallback_bwt.capacity()
    }

    pub(super) fn tape_pool_bytes(&self) -> usize {
        self.pool.capacity() * CHUNK * 2
            + self.flat_tape.capacity() * 2
            + self.u16_pool.capacity() * CHUNK * 2
    }

    fn begin_flat_block(&mut self, s: usize, m: usize) {
        self.flat_tape.clear();
        if self.flat_tape.capacity() < m {
            self.flat_tape.reserve_exact(m - self.flat_tape.len());
        }
        for seg in &mut self.seg_chunks[..s] {
            seg.clear();
        }
    }

    fn begin_u16_pool_block(&mut self, s: usize) {
        for seg in &mut self.seg_chunks[..s] {
            for &(cid, _) in seg.iter() {
                self.u16_free_list.push(cid);
            }
            seg.clear();
        }
        if self.live_chunks != 0 || self.u16_free_list.len() != self.u16_pool.len() {
            self.u16_free_list.clear();
            for i in (0..self.u16_pool.len() as u32).rev() {
                self.u16_free_list.push(i);
            }
        }
        self.live_chunks = 0;
        self.peak_live_chunks = 0;
    }

    #[inline(always)]
    fn alloc_u16_chunk(&mut self) -> u32 {
        self.live_chunks += 1;
        if self.live_chunks > self.peak_live_chunks {
            self.peak_live_chunks = self.live_chunks;
        }
        if let Some(id) = self.u16_free_list.pop() {
            id
        } else {
            let id = self.u16_pool.len() as u32;
            self.u16_pool.push([0u16; CHUNK]);
            id
        }
    }

    fn recycle_u16_segment(&mut self, seg: usize) {
        while let Some((cid, _)) = self.seg_chunks[seg].pop() {
            self.u16_free_list.push(cid);
            self.live_chunks = self.live_chunks.saturating_sub(1);
        }
    }

    fn recycle_u16_all(&mut self, s: usize) {
        for seg in 0..s {
            self.recycle_u16_segment(seg);
        }
    }

    fn begin_block(&mut self, s: usize) {
        // Ensure any leftover chunks (e.g. after early abort) are returned to free_list.
        for seg in &mut self.seg_chunks[..s] {
            for &(cid, _) in seg.iter() {
                self.free_list.push(cid);
            }
            seg.clear();
        }
        // Rebuild exact free_list if live_chunks != 0 (defensive invariant).
        if self.live_chunks != 0 || self.free_list.len() != self.pool.len() {
            self.free_list.clear();
            for i in (0..self.pool.len() as u32).rev() {
                self.free_list.push(i);
            }
        }
        self.live_chunks = 0;
        self.peak_live_chunks = 0;
    }

    #[inline(always)]
    fn alloc_chunk(&mut self) -> u32 {
        self.live_chunks += 1;
        if self.live_chunks > self.peak_live_chunks {
            self.peak_live_chunks = self.live_chunks;
        }
        if let Some(id) = self.free_list.pop() {
            id
        } else {
            let id = self.pool.len() as u32;
            self.pool.push(std::array::from_fn(|_| Cell::new(0)));
            id
        }
    }

    #[inline(always)]
    fn free_chunk(&mut self, id: u32) {
        self.free_list.push(id);
        self.live_chunks = self.live_chunks.saturating_sub(1);
    }

    fn recycle_segment(&mut self, seg: usize) {
        while let Some((cid, _)) = self.seg_chunks[seg].pop() {
            self.free_list.push(cid);
            self.live_chunks = self.live_chunks.saturating_sub(1);
        }
    }

    fn recycle_all(&mut self, s: usize, lanes: &mut Vec<PoolLane>) {
        for lane in lanes.drain(..) {
            self.free_chunk(lane.blk);
        }
        for seg in 0..s {
            self.recycle_segment(seg);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RleState {
    last: u8,
    run: u8,
}

impl RleState {
    #[inline(always)]
    const fn clean() -> Self {
        Self { last: 0, run: 0 }
    }

    #[inline(always)]
    const fn is_clean(self) -> bool {
        self.run == 0
    }
}

/// Exact Stateless RLE1 Cut Theorem: `slab[cut - 2] != slab[cut - 1] != slab[cut]`.
#[inline(always)]
fn find_stateless_cut(slab: &[u8]) -> Option<usize> {
    let fill = slab.len();
    if fill < 3 {
        return None;
    }
    let lo = fill.saturating_sub(64).max(2);
    let mut cut = fill - 1;
    while cut >= lo {
        let mid = slab[cut - 1];
        if slab[cut - 2] != mid && mid != slab[cut] {
            return Some(cut);
        }
        cut -= 1;
    }
    None
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_stateful(
    chunk: &[u8],
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), ErrorKind> {
    let prev_out = out.len();
    let mut i = 0usize;
    let n = chunk.len();
    while i < n && !state.is_clean() {
        let b = chunk[i];
        i += 1;
        if state.run == 4 {
            let extra = usize::from(b);
            if extra > 0 {
                out.resize(out.len() + extra, state.last);
            }
            *state = RleState::clean();
        } else if b == state.last {
            out.push(b);
            state.run += 1;
        } else {
            out.push(b);
            state.last = b;
            state.run = 1;
        }
    }
    if i < n && state.is_clean() && is_last {
        rle::unrle(&chunk[i..], out, kernels)?;
        *crc = crc::update_with(*crc, &out[prev_out..], kernels);
        return Ok(());
    }
    while i < n {
        let b = chunk[i];
        i += 1;
        if state.run == 4 {
            let extra = usize::from(b);
            if extra > 0 {
                out.resize(out.len() + extra, state.last);
            }
            *state = RleState::clean();
        } else if state.run == 0 {
            out.push(b);
            state.last = b;
            state.run = 1;
        } else if b == state.last {
            out.push(b);
            state.run += 1;
        } else {
            out.push(b);
            state.last = b;
            state.run = 1;
        }
    }
    if is_last && state.run == 4 {
        return Err(ErrorKind::RunUnfinished);
    }
    *crc = crc::update_with(*crc, &out[prev_out..], kernels);
    Ok(())
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_slab_simd(
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
    flushes: &mut u64,
) -> Result<(), ErrorKind> {
    let f = *fill;
    if f == 0 {
        if is_last && state.run == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        return Ok(());
    }
    *flushes += 1;
    if state.is_clean() {
        if is_last {
            let prev_out = out.len();
            rle::unrle(&slab[..f], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            *flushed_bwt += f;
            *fill = 0;
            return Ok(());
        }
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            let prev_out = out.len();
            rle::unrle(&slab[..cut], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            *flushed_bwt += cut;
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            return Ok(());
        }
    }
    flush_stateful(&slab[..f], state, out, crc, kernels, is_last)?;
    *flushed_bwt += f;
    *fill = 0;
    Ok(())
}

enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab(
    mut word: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    flushes: &mut u64,
) -> Result<(), ErrorKind> {
    while !word.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(
                slab,
                fill,
                flushed_bwt,
                state,
                out,
                crc,
                kernels,
                false,
                flushes,
            )?;
            continue;
        }
        let take = word.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB {
            flush_slab_simd(
                slab,
                fill,
                flushed_bwt,
                state,
                out,
                crc,
                kernels,
                false,
                flushes,
            )?;
        }
    }
    Ok(())
}

/// Zero-`total_bwt`-per-word slab speller over a slice of `Cell<u16>` codes.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_codes_into_slab(
    codes: &[Cell<u16>],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    flushes: &mut u64,
) -> Result<(), PhaseBErr> {
    let mut f = *fill;
    for cell in codes {
        let code = usize::from(cell.get());
        let wlen = lens[code];
        if wlen != LONG {
            let wl = usize::from(wlen);
            slab[f..f + INLINE].copy_from_slice(&inline[code]);
            f += wl;
            if f >= SLAB {
                if *flushed_bwt + f > n {
                    *fill = f;
                    return Err(PhaseBErr::CorruptLen);
                }
                *fill = f;
                flush_slab_simd(
                    slab,
                    fill,
                    flushed_bwt,
                    state,
                    out,
                    crc,
                    kernels,
                    false,
                    flushes,
                )
                .map_err(PhaseBErr::Rle)?;
                f = *fill;
            }
        } else {
            let word = long_word(&inline[code], spelling);
            if *flushed_bwt + f + word.len() > n {
                *fill = f;
                return Err(PhaseBErr::CorruptLen);
            }
            *fill = f;
            spell_slice_through_slab(
                word,
                slab,
                fill,
                flushed_bwt,
                state,
                out,
                crc,
                kernels,
                flushes,
            )
            .map_err(PhaseBErr::Rle)?;
            f = *fill;
        }
    }
    *fill = f;
    Ok(())
}

/// Pure leaf zero-copy `K`-lane chase directly into `K` pooled `[Cell<u16>; 256]` arrays.
/// Uses thin 8-byte pointers (`&[Cell<u16>; CHUNK]`) and power-of-2 mask indexing so the hot
/// chase loop has zero per-iteration slice bounds checks.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn chase_batch_pool<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    pool: &[[Cell<u16>; CHUNK]],
    blks: [u32; K],
    offs: [usize; K],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    let dsts: [&[Cell<u16>; CHUNK]; K] = std::array::from_fn(|i| &pool[blks[i] as usize]);
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| edges[jj[i] as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            dsts[i][(offs[i] + p) & (CHUNK - 1)].set((e[i] >> bits) as u16);
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

#[derive(Clone, Copy)]
struct PoolLane {
    j: u32,
    seg: u8,
    blk: u32,
    off: u16,
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn fallback_emit_rle_crc(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut RollingArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    arena.census.fallbacks += 1;
    arena.fallback_bwt.clear();
    emit(
        edges,
        &[],
        spelling,
        inline,
        lens,
        n,
        mark,
        bits,
        &mut arena.fallback_bwt,
    );
    out.clear();
    rle::unrle(&arena.fallback_bwt, out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

/// Core generic implementation parameterized by anchor count `S` (`32 | 64`), max lanes `MAX_K`
/// (`8 | 12`), and `ROLLING` (`false = ZCP-CO batch-all`, `true = ZCP-CFRD rolling drain`).
#[allow(clippy::too_many_arguments)]
fn walk_rolling_impl<const S: usize, const MAX_K: usize, const ROLLING: bool>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut RollingArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m && S <= MAX_ANCHORS);

    let anchors: [u32; S] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / (S as u64);
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    arena.begin_block(S);
    let mask = (1u32 << bits) - 1;
    let nw = lens.len().min(inline.len());
    let lens_s = &lens[..nw];
    let inline_s = &inline[..nw];

    // Segment state: 0 = unstarted, 1 = running, 2 = finished (tape ready), 3 = spelled & recycled.
    let mut seg_state = [0u8; S];
    let mut seg_next = [u8::MAX; S];
    let mut seg_steps = [0usize; S];
    let mut cur_head = 0usize;
    let mut next_scan = 0usize;
    let mut steps = 0usize;
    let mut chase_ticks = 0u64;
    let mut bad = false;

    // Rolling-drain spelling state (active only when ROLLING == true).
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut rle_state = RleState::clean();
    let mut crc = !0u32;
    let mut flushes = 0u64;
    let mut rolling_drains = 0u64;
    let mut spelled_steps = 0usize;
    let mut cycle_closed = false;
    let mut rle_err: Option<ErrorKind> = None;

    if ROLLING {
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
    }

    // Helper closure-style macro to drain ready cycle-front segments in Rolling mode.
    macro_rules! drain_ready_head {
        () => {
            if ROLLING && !bad && !cycle_closed {
                while seg_state[cur_head] == 2 {
                    let s_idx = cur_head;
                    let n_chunks = arena.seg_chunks[s_idx].len();
                    let slab = &mut arena.slab[..SLAB + INLINE];
                    let mut idx_c = 0usize;
                    while idx_c < n_chunks {
                        let (cid, clen) = arena.seg_chunks[s_idx][idx_c];
                        let codes = &arena.pool[cid as usize][..usize::from(clen)];
                        match spell_codes_into_slab(
                            codes,
                            spelling,
                            inline_s,
                            lens_s,
                            n,
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            &mut rle_state,
                            out,
                            &mut crc,
                            kernels,
                            &mut flushes,
                        ) {
                            Ok(()) => {}
                            Err(PhaseBErr::CorruptLen) => {
                                bad = true;
                                break;
                            }
                            Err(PhaseBErr::Rle(ek)) => {
                                rle_err = Some(ek);
                                bad = true;
                                break;
                            }
                        }
                        idx_c += 1;
                    }
                    arena.recycle_segment(s_idx);
                    if bad {
                        break;
                    }
                    seg_state[s_idx] = 3;
                    spelled_steps += seg_steps[s_idx];
                    rolling_drains += 1;
                    let nxt = usize::from(seg_next[s_idx]);
                    if nxt == 0 {
                        cycle_closed = true;
                        break;
                    }
                    if nxt >= S || seg_state[nxt] == 3 {
                        bad = true;
                        break;
                    }
                    cur_head = nxt;
                }
            }
        };
    }

    // Helper macro: pick next unstarted segment (prioritizing `cur_head` in Rolling mode) and take
    // its first step out of the anchor node.
    macro_rules! start_lane {
        ($lane:expr) => {{
            let mut started = false;
            loop {
                if bad || steps >= m || (ROLLING && cycle_closed) {
                    break;
                }
                let picked = if ROLLING && seg_state[cur_head] == 0 {
                    Some(cur_head)
                } else {
                    while next_scan < S && seg_state[next_scan] != 0 {
                        next_scan += 1;
                    }
                    if next_scan < S {
                        let s_id = next_scan;
                        next_scan += 1;
                        Some(s_id)
                    } else {
                        None
                    }
                };
                let Some(s_id) = picked else {
                    break;
                };
                seg_state[s_id] = 1;
                let edge = edges[anchors[s_id] as usize] & !TAG;
                let code = (edge >> bits) as u16;
                let j_next = edge & mask;
                let blk = arena.alloc_chunk();
                arena.pool[blk as usize][0].set(code);
                steps += 1;
                chase_ticks += 1;
                seg_steps[s_id] = 1;
                if edges[j_next as usize] & TAG != 0 {
                    // 1-step segment immediately hits an anchor.
                    let k = anchor_idx::<S>(j_next, mark, m);
                    if k >= S || anchors[k] != j_next {
                        arena.free_chunk(blk);
                        bad = true;
                        break;
                    }
                    arena.seg_chunks[s_id].push((blk, 1));
                    seg_next[s_id] = k as u8;
                    seg_state[s_id] = 2;
                    drain_ready_head!();
                    continue;
                }
                $lane = PoolLane {
                    j: j_next,
                    seg: s_id as u8,
                    blk,
                    off: 1,
                };
                started = true;
                break;
            }
            started
        }};
    }

    let mut lanes: Vec<PoolLane> = Vec::with_capacity(MAX_K);
    for _ in 0..MAX_K {
        let mut lane = PoolLane {
            j: 0,
            seg: 0,
            blk: 0,
            off: 0,
        };
        if start_lane!(lane) {
            lanes.push(lane);
        }
    }

    macro_rules! run_k {
        ($K:expr) => {{
            let mut j: [u32; $K] = std::array::from_fn(|i| lanes[i].j);
            let mut blks: [u32; $K] = std::array::from_fn(|i| lanes[i].blk);
            let mut offs: [usize; $K] = std::array::from_fn(|i| usize::from(lanes[i].off));
            let mut hit = false;
            loop {
                let rem_iters = (m - steps) / $K;
                if rem_iters == 0 {
                    break;
                }
                let mut min_space = CHUNK;
                for &o in &offs {
                    let sp = CHUNK - o;
                    if sp < min_space {
                        min_space = sp;
                    }
                }
                let batch = rem_iters.min(min_space);
                let (p, h) = chase_batch_pool::<$K>(
                    edges,
                    &mut j,
                    &arena.pool,
                    blks,
                    offs,
                    bits,
                    mask,
                    batch,
                );
                hit = h;
                if p > 0 {
                    steps += $K * p;
                    chase_ticks += p as u64;
                    for i in 0..$K {
                        let s_id = usize::from(lanes[i].seg);
                        seg_steps[s_id] += p;
                        offs[i] += p;
                        if offs[i] == CHUNK {
                            arena.seg_chunks[s_id].push((blks[i], CHUNK as u16));
                            blks[i] = arena.alloc_chunk();
                            offs[i] = 0;
                        }
                    }
                }
                if hit {
                    break;
                }
            }
            for i in 0..$K {
                lanes[i].j = j[i];
                lanes[i].blk = blks[i];
                lanes[i].off = offs[i] as u16;
            }
            hit || (0..$K).any(|i| edges[j[i] as usize] & TAG != 0)
        }};
    }

    while !lanes.is_empty() && !bad && !(ROLLING && cycle_closed) {
        let ok = match lanes.len() {
            12 => run_k!(12),
            11 => run_k!(11),
            10 => run_k!(10),
            9 => run_k!(9),
            8 => run_k!(8),
            7 => run_k!(7),
            6 => run_k!(6),
            5 => run_k!(5),
            4 => run_k!(4),
            3 => run_k!(3),
            2 => run_k!(2),
            _ => run_k!(1),
        };
        if !ok {
            bad = true;
            break;
        }
        let mut i = 0usize;
        while i < lanes.len() {
            let j_cur = lanes[i].j;
            if edges[j_cur as usize] & TAG != 0 {
                let s_id = usize::from(lanes[i].seg);
                let k = anchor_idx::<S>(j_cur, mark, m);
                if k >= S || anchors[k] != j_cur {
                    bad = true;
                    break;
                }
                if lanes[i].off > 0 {
                    arena.seg_chunks[s_id].push((lanes[i].blk, lanes[i].off));
                } else {
                    arena.free_chunk(lanes[i].blk);
                }
                seg_next[s_id] = k as u8;
                seg_state[s_id] = 2;
                drain_ready_head!();
                if bad || (ROLLING && cycle_closed) {
                    lanes.swap_remove(i);
                    break;
                }
                let mut replacement = PoolLane {
                    j: 0,
                    seg: 0,
                    blk: 0,
                    off: 0,
                };
                if start_lane!(replacement) {
                    lanes[i] = replacement;
                    i += 1;
                } else {
                    lanes.swap_remove(i);
                }
            } else {
                i += 1;
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    let peak_live_bytes = arena.peak_live_chunks * CHUNK * 2;
    arena.census.blocks += 1;
    arena.census.total_steps += steps as u64;
    arena.census.chase_ticks += chase_ticks;
    arena.census.peak_live_tape_bytes = arena.census.peak_live_tape_bytes.max(peak_live_bytes);
    arena.census.sum_peak_live_tape_bytes += peak_live_bytes as u64;
    arena.census.sum_full_tape_bytes += (m * 2) as u64;
    arena.census.rolling_drains += rolling_drains;

    if let Some(ek) = rle_err {
        arena.recycle_all(S, &mut lanes);
        return Err(ek);
    }

    if ROLLING {
        // Free any lanes left alive if periodic/corrupt aborted early.
        arena.recycle_all(S, &mut lanes);
        if !bad && cycle_closed && spelled_steps == m && flushed_bwt + fill == n {
            let slab = &mut arena.slab[..SLAB + INLINE];
            flush_slab_simd(
                slab,
                &mut fill,
                &mut flushed_bwt,
                &mut rle_state,
                out,
                &mut crc,
                kernels,
                true,
                &mut flushes,
            )?;
            arena.census.slab_flushes += flushes;
            return Ok(!crc);
        }
        // Periodic multi-cycle block (`spelled_steps < m`) or corrupt graph: exact fallback.
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    // Batch-all mode (`ROLLING == false`): trace marked cycle in O(S) using `seg_next` (O(1) per hop).
    if bad {
        arena.recycle_all(S, &mut lanes);
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    let mut cycle_segs = [0u8; S];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; S];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..S {
        if in_cycle[seg] || seg_state[seg] != 2 {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        let nxt = usize::from(seg_next[seg]);
        if nxt == 0 {
            closed = true;
            break;
        }
        if nxt >= S {
            break;
        }
        seg = nxt;
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s_id| seg_steps[usize::from(s_id)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m {
        arena.recycle_all(S, &mut lanes);
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    // Phase B: Single-slab L1d-hot cycle-ordered spelling + stateless-cut SIMD RLE1 + CRC32.
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let is_periodic = cycle_steps < m;
    let slab = &mut arena.slab[..SLAB + INLINE];
    let mut phase_b_res: Result<(), PhaseBErr> = Ok(());

    if !is_periodic {
        'outer: for &s_id in &cycle_segs[..num_cycle] {
            for &(cid, clen) in &arena.seg_chunks[usize::from(s_id)] {
                let codes = &arena.pool[cid as usize][..usize::from(clen)];
                if let Err(e) = spell_codes_into_slab(
                    codes,
                    spelling,
                    inline_s,
                    lens_s,
                    n,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    &mut rle_state,
                    out,
                    &mut crc,
                    kernels,
                    &mut flushes,
                ) {
                    phase_b_res = Err(e);
                    break 'outer;
                }
            }
        }
        if phase_b_res.is_ok() && flushed_bwt + fill != n {
            phase_b_res = Err(PhaseBErr::CorruptLen);
        }
    } else {
        while flushed_bwt + fill < n && phase_b_res.is_ok() {
            let before = flushed_bwt + fill;
            'period: for &s_id in &cycle_segs[..num_cycle] {
                for &(cid, clen) in &arena.seg_chunks[usize::from(s_id)] {
                    let codes = &arena.pool[cid as usize][..usize::from(clen)];
                    for cell in codes {
                        let code = usize::from(cell.get());
                        let wlen = lens_s[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline_s[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline_s[code], spelling)
                        };
                        let rem = n - (flushed_bwt + fill);
                        let take = word.len().min(rem);
                        if let Err(ek) = spell_slice_through_slab(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            &mut rle_state,
                            out,
                            &mut crc,
                            kernels,
                            &mut flushes,
                        ) {
                            phase_b_res = Err(PhaseBErr::Rle(ek));
                            break 'period;
                        }
                        if flushed_bwt + fill == n {
                            break 'period;
                        }
                    }
                }
            }
            if flushed_bwt + fill == before {
                phase_b_res = Err(PhaseBErr::CorruptLen);
                break;
            }
        }
    }

    if phase_b_res.is_ok() {
        if let Err(ek) = flush_slab_simd(
            slab,
            &mut fill,
            &mut flushed_bwt,
            &mut rle_state,
            out,
            &mut crc,
            kernels,
            true,
            &mut flushes,
        ) {
            phase_b_res = Err(PhaseBErr::Rle(ek));
        }
    }
    arena.census.slab_flushes += flushes;
    arena.recycle_all(S, &mut lanes);

    match phase_b_res {
        Ok(()) => Ok(!crc),
        Err(PhaseBErr::CorruptLen) => fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        Err(PhaseBErr::Rle(ek)) => Err(ek),
    }
}

/// V2 pure leaf register-resident `K`-lane chase (`1` base register for `chase_buf`, `j[0..K]`
/// in registers, zero `Cell` / zero per-lane pointer spills).
#[inline(never)]
fn chase_batch_reg<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHUNK]],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    let buf = &mut buf[..K];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| edges[jj[i] as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            buf[i][p] = (e[i] >> bits) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

/// Zero-`total_bwt`-per-word slab speller over a plain `&[u16]` slice (inlined into Phase B so
/// `fill`, `flushed_bwt`, `crc`, `state`, and `slab` stay register-resident across chunks).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn spell_u16_into_slab(
    codes: &[u16],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    flushes: &mut u64,
) -> Result<(), PhaseBErr> {
    let mut f = *fill;
    for &c16 in codes {
        let code = usize::from(c16);
        let wlen = lens[code];
        if wlen != LONG {
            let wl = usize::from(wlen);
            slab[f..f + INLINE].copy_from_slice(&inline[code]);
            f += wl;
            if f >= SLAB {
                if *flushed_bwt + f > n {
                    *fill = f;
                    return Err(PhaseBErr::CorruptLen);
                }
                *fill = f;
                flush_slab_simd(
                    slab,
                    fill,
                    flushed_bwt,
                    state,
                    out,
                    crc,
                    kernels,
                    false,
                    flushes,
                )
                .map_err(PhaseBErr::Rle)?;
                f = *fill;
            }
        } else {
            let word = long_word(&inline[code], spelling);
            if *flushed_bwt + f + word.len() > n {
                *fill = f;
                return Err(PhaseBErr::CorruptLen);
            }
            *fill = f;
            spell_slice_through_slab(
                word,
                slab,
                fill,
                flushed_bwt,
                state,
                out,
                crc,
                kernels,
                flushes,
            )
            .map_err(PhaseBErr::Rle)?;
            f = *fill;
        }
    }
    *fill = f;
    Ok(())
}

#[derive(Clone, Copy)]
struct RegLane {
    j: u32,
    seg: u8,
}

/// V2 Register-Resident Dense-Anchor `CO-L1RC` (`ROLLING = false`) and Online Cycle-Front
/// Rolling Drain (`ROLLING = true`). Keeps 1-base-register `chase_batch_reg::<K>` (`~208 insns`)
/// while unlocking `S in {32, 64}` dense anchors, `O(1)` arithmetic `anchor_idx`, and
/// `204`-insn zero-`total_bwt` `spell_u16_into_slab`.
#[allow(clippy::too_many_arguments)]
fn walk_dense_reg_impl<const S: usize, const MAX_K: usize, const ROLLING: bool>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut RollingArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m && S <= MAX_ANCHORS);

    let anchors: [u32; S] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / (S as u64);
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    if ROLLING {
        arena.begin_u16_pool_block(S);
    } else {
        arena.begin_flat_block(S, m);
    }

    let mask = (1u32 << bits) - 1;
    let nw = lens.len().min(inline.len());
    let lens_s = &lens[..nw];
    let inline_s = &inline[..nw];

    let mut seg_state = [0u8; S];
    let mut seg_next = [u8::MAX; S];
    let mut seg_steps = [0usize; S];
    let mut cur_head = 0usize;
    let mut next_scan = 0usize;
    let mut steps = 0usize;
    let mut chase_ticks = 0u64;
    let mut bad = false;

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut rle_state = RleState::clean();
    let mut crc = !0u32;
    let mut flushes = 0u64;
    let mut rolling_drains = 0u64;
    let mut spelled_steps = 0usize;
    let mut cycle_closed = false;
    let mut rle_err: Option<ErrorKind> = None;

    if ROLLING {
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
    }

    macro_rules! push_reg_slice {
        ($s_id:expr, $src:expr) => {{
            let src: &[u16] = $src;
            if !ROLLING {
                let start = arena.flat_tape.len() as u32;
                arena.flat_tape.extend_from_slice(src);
                arena.seg_chunks[$s_id].push((start, src.len() as u16));
            } else {
                // Append into tail chunk of seg_chunks[s_id] if space remains, else allocate new 512 B chunk.
                let mut rem = src;
                while !rem.is_empty() {
                    let need_new = match arena.seg_chunks[$s_id].last() {
                        Some(&(_, cur_len)) => (cur_len as usize) >= CHUNK,
                        None => true,
                    };
                    if need_new {
                        let cid = arena.alloc_u16_chunk();
                        let take = rem.len().min(CHUNK);
                        arena.u16_pool[cid as usize][..take].copy_from_slice(&rem[..take]);
                        arena.seg_chunks[$s_id].push((cid, take as u16));
                        rem = &rem[take..];
                    } else {
                        let (cid, cur_len) = *arena.seg_chunks[$s_id].last().unwrap();
                        let off = cur_len as usize;
                        let take = rem.len().min(CHUNK - off);
                        arena.u16_pool[cid as usize][off..off + take]
                            .copy_from_slice(&rem[..take]);
                        arena.seg_chunks[$s_id].last_mut().unwrap().1 = (off + take) as u16;
                        rem = &rem[take..];
                    }
                }
            }
        }};
    }

    macro_rules! drain_reg_head {
        () => {
            if ROLLING && !bad && !cycle_closed {
                while seg_state[cur_head] == 2 {
                    let s_idx = cur_head;
                    let n_chunks = arena.seg_chunks[s_idx].len();
                    let slab = &mut arena.slab[..SLAB + INLINE];
                    for idx_c in 0..n_chunks {
                        let (cid, clen) = arena.seg_chunks[s_idx][idx_c];
                        let codes = &arena.u16_pool[cid as usize][..usize::from(clen)];
                        match spell_u16_into_slab(
                            codes,
                            spelling,
                            inline_s,
                            lens_s,
                            n,
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            &mut rle_state,
                            out,
                            &mut crc,
                            kernels,
                            &mut flushes,
                        ) {
                            Ok(()) => {}
                            Err(PhaseBErr::CorruptLen) => {
                                bad = true;
                                break;
                            }
                            Err(PhaseBErr::Rle(ek)) => {
                                rle_err = Some(ek);
                                bad = true;
                                break;
                            }
                        }
                    }
                    arena.recycle_u16_segment(s_idx);
                    if bad {
                        break;
                    }
                    seg_state[s_idx] = 3;
                    spelled_steps += seg_steps[s_idx];
                    rolling_drains += 1;
                    let nxt = usize::from(seg_next[s_idx]);
                    if nxt == 0 {
                        cycle_closed = true;
                        break;
                    }
                    if nxt >= S || seg_state[nxt] == 3 {
                        bad = true;
                        break;
                    }
                    cur_head = nxt;
                }
            }
        };
    }

    macro_rules! start_reg_lane {
        ($lane:expr) => {{
            let mut started = false;
            loop {
                if bad || steps >= m || (ROLLING && cycle_closed) {
                    break;
                }
                let picked = if ROLLING && seg_state[cur_head] == 0 {
                    Some(cur_head)
                } else {
                    while next_scan < S && seg_state[next_scan] != 0 {
                        next_scan += 1;
                    }
                    if next_scan < S {
                        let s_id = next_scan;
                        next_scan += 1;
                        Some(s_id)
                    } else {
                        None
                    }
                };
                let Some(s_id) = picked else {
                    break;
                };
                seg_state[s_id] = 1;
                let edge = edges[anchors[s_id] as usize] & !TAG;
                let code = (edge >> bits) as u16;
                let j_next = edge & mask;
                push_reg_slice!(s_id, &[code]);
                steps += 1;
                chase_ticks += 1;
                seg_steps[s_id] = 1;
                if edges[j_next as usize] & TAG != 0 {
                    let k = anchor_idx::<S>(j_next, mark, m);
                    if k >= S || anchors[k] != j_next {
                        bad = true;
                        break;
                    }
                    seg_next[s_id] = k as u8;
                    seg_state[s_id] = 2;
                    drain_reg_head!();
                    continue;
                }
                $lane = RegLane {
                    j: j_next,
                    seg: s_id as u8,
                };
                started = true;
                break;
            }
            started
        }};
    }

    let mut lanes: Vec<RegLane> = Vec::with_capacity(MAX_K);
    for _ in 0..MAX_K {
        let mut lane = RegLane { j: 0, seg: 0 };
        if start_reg_lane!(lane) {
            lanes.push(lane);
        }
    }

    macro_rules! run_reg_k {
        ($K:expr) => {{
            let mut j: [u32; $K] = std::array::from_fn(|i| lanes[i].j);
            let mut hit = false;
            loop {
                let rem_iters = (m - steps) / $K;
                if rem_iters == 0 {
                    break;
                }
                let batch = rem_iters.min(CHUNK);
                let (p, h) = chase_batch_reg::<$K>(
                    edges,
                    &mut j,
                    &mut arena.chase_buf[..$K],
                    bits,
                    mask,
                    batch,
                );
                hit = h;
                if p > 0 {
                    steps += $K * p;
                    chase_ticks += p as u64;
                    for i in 0..$K {
                        let s_id = usize::from(lanes[i].seg);
                        seg_steps[s_id] += p;
                        if !ROLLING {
                            let start = arena.flat_tape.len() as u32;
                            arena.flat_tape.extend_from_slice(&arena.chase_buf[i][..p]);
                            arena.seg_chunks[s_id].push((start, p as u16));
                        } else {
                            let mut rem_off = 0usize;
                            while rem_off < p {
                                let need_new = match arena.seg_chunks[s_id].last() {
                                    Some(&(_, cur_len)) => (cur_len as usize) >= CHUNK,
                                    None => true,
                                };
                                if need_new {
                                    let cid = arena.alloc_u16_chunk();
                                    let take = (p - rem_off).min(CHUNK);
                                    arena.u16_pool[cid as usize][..take].copy_from_slice(
                                        &arena.chase_buf[i][rem_off..rem_off + take],
                                    );
                                    arena.seg_chunks[s_id].push((cid, take as u16));
                                    rem_off += take;
                                } else {
                                    let (cid, cur_len) = *arena.seg_chunks[s_id].last().unwrap();
                                    let off = cur_len as usize;
                                    let take = (p - rem_off).min(CHUNK - off);
                                    arena.u16_pool[cid as usize][off..off + take].copy_from_slice(
                                        &arena.chase_buf[i][rem_off..rem_off + take],
                                    );
                                    arena.seg_chunks[s_id].last_mut().unwrap().1 =
                                        (off + take) as u16;
                                    rem_off += take;
                                }
                            }
                        }
                    }
                }
                if hit {
                    break;
                }
            }
            for i in 0..$K {
                lanes[i].j = j[i];
            }
            hit || (0..$K).any(|i| edges[j[i] as usize] & TAG != 0)
        }};
    }

    while !lanes.is_empty() && !bad && !(ROLLING && cycle_closed) {
        let ok = match lanes.len() {
            12 => run_reg_k!(12),
            11 => run_reg_k!(11),
            10 => run_reg_k!(10),
            9 => run_reg_k!(9),
            8 => run_reg_k!(8),
            7 => run_reg_k!(7),
            6 => run_reg_k!(6),
            5 => run_reg_k!(5),
            4 => run_reg_k!(4),
            3 => run_reg_k!(3),
            2 => run_reg_k!(2),
            _ => run_reg_k!(1),
        };
        if !ok {
            bad = true;
            break;
        }
        let mut i = 0usize;
        while i < lanes.len() {
            let j_cur = lanes[i].j;
            if edges[j_cur as usize] & TAG != 0 {
                let s_id = usize::from(lanes[i].seg);
                let k = anchor_idx::<S>(j_cur, mark, m);
                if k >= S || anchors[k] != j_cur {
                    bad = true;
                    break;
                }
                seg_next[s_id] = k as u8;
                seg_state[s_id] = 2;
                drain_reg_head!();
                if bad || (ROLLING && cycle_closed) {
                    lanes.swap_remove(i);
                    break;
                }
                let mut rep = RegLane { j: 0, seg: 0 };
                if start_reg_lane!(rep) {
                    lanes[i] = rep;
                    i += 1;
                } else {
                    lanes.swap_remove(i);
                }
            } else {
                i += 1;
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    let peak_live_bytes = if ROLLING {
        arena.peak_live_chunks * CHUNK * 2
    } else {
        arena.flat_tape.len() * 2
    };
    arena.census.blocks += 1;
    arena.census.total_steps += steps as u64;
    arena.census.chase_ticks += chase_ticks;
    arena.census.peak_live_tape_bytes = arena.census.peak_live_tape_bytes.max(peak_live_bytes);
    arena.census.sum_peak_live_tape_bytes += peak_live_bytes as u64;
    arena.census.sum_full_tape_bytes += (m * 2) as u64;
    arena.census.rolling_drains += rolling_drains;

    if let Some(ek) = rle_err {
        if ROLLING {
            arena.recycle_u16_all(S);
        }
        return Err(ek);
    }

    if ROLLING {
        arena.recycle_u16_all(S);
        if !bad && cycle_closed && spelled_steps == m && flushed_bwt + fill == n {
            let slab = &mut arena.slab[..SLAB + INLINE];
            flush_slab_simd(
                slab,
                &mut fill,
                &mut flushed_bwt,
                &mut rle_state,
                out,
                &mut crc,
                kernels,
                true,
                &mut flushes,
            )?;
            arena.census.slab_flushes += flushes;
            return Ok(!crc);
        }
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    if bad {
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    let mut cycle_segs = [0u8; S];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; S];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..S {
        if in_cycle[seg] || seg_state[seg] != 2 {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        let nxt = usize::from(seg_next[seg]);
        if nxt == 0 {
            closed = true;
            break;
        }
        if nxt >= S {
            break;
        }
        seg = nxt;
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s_id| seg_steps[usize::from(s_id)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m {
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let is_periodic = cycle_steps < m;
    let slab = &mut arena.slab[..SLAB + INLINE];
    let mut phase_b_res: Result<(), PhaseBErr> = Ok(());

    if !is_periodic {
        'outer: for &s_id in &cycle_segs[..num_cycle] {
            for &(start, clen) in &arena.seg_chunks[usize::from(s_id)] {
                let s = start as usize;
                let codes = &arena.flat_tape[s..s + usize::from(clen)];
                if let Err(e) = spell_u16_into_slab(
                    codes,
                    spelling,
                    inline_s,
                    lens_s,
                    n,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    &mut rle_state,
                    out,
                    &mut crc,
                    kernels,
                    &mut flushes,
                ) {
                    phase_b_res = Err(e);
                    break 'outer;
                }
            }
        }
        if phase_b_res.is_ok() && flushed_bwt + fill != n {
            phase_b_res = Err(PhaseBErr::CorruptLen);
        }
    } else {
        while flushed_bwt + fill < n && phase_b_res.is_ok() {
            let before = flushed_bwt + fill;
            'period: for &s_id in &cycle_segs[..num_cycle] {
                for &(start, clen) in &arena.seg_chunks[usize::from(s_id)] {
                    let s = start as usize;
                    let codes = &arena.flat_tape[s..s + usize::from(clen)];
                    for &c16 in codes {
                        let code = usize::from(c16);
                        let wlen = lens_s[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline_s[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline_s[code], spelling)
                        };
                        let rem = n - (flushed_bwt + fill);
                        let take = word.len().min(rem);
                        if let Err(ek) = spell_slice_through_slab(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            &mut rle_state,
                            out,
                            &mut crc,
                            kernels,
                            &mut flushes,
                        ) {
                            phase_b_res = Err(PhaseBErr::Rle(ek));
                            break 'period;
                        }
                        if flushed_bwt + fill == n {
                            break 'period;
                        }
                    }
                }
            }
            if flushed_bwt + fill == before {
                phase_b_res = Err(PhaseBErr::CorruptLen);
                break;
            }
        }
    }

    if phase_b_res.is_ok() {
        if let Err(ek) = flush_slab_simd(
            slab,
            &mut fill,
            &mut flushed_bwt,
            &mut rle_state,
            out,
            &mut crc,
            kernels,
            true,
            &mut flushes,
        ) {
            phase_b_res = Err(PhaseBErr::Rle(ek));
        }
    }
    arena.census.slab_flushes += flushes;

    match phase_b_res {
        Ok(()) => Ok(!crc),
        Err(PhaseBErr::CorruptLen) => fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        Err(PhaseBErr::Rle(ek)) => Err(ek),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_rolling_rle_crc(
    mode: RollingWalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut RollingArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    match mode {
        RollingWalkMode::ZcpS32K8 => walk_rolling_impl::<32, 8, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::ZcpS64K8 => walk_rolling_impl::<64, 8, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::ZcpS64K12 => walk_rolling_impl::<64, 12, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdS32K8 => walk_rolling_impl::<32, 8, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdS64K8 => walk_rolling_impl::<64, 8, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdS64K12 => walk_rolling_impl::<64, 12, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::CoDenseS32K8 => walk_dense_reg_impl::<32, 8, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::CoDenseS64K8 => walk_dense_reg_impl::<64, 8, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::CoDenseS32K12 => walk_dense_reg_impl::<32, 12, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::CoDenseS64K12 => walk_dense_reg_impl::<64, 12, false>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdDenseS32K8 => walk_dense_reg_impl::<32, 8, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdDenseS64K8 => walk_dense_reg_impl::<64, 8, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        RollingWalkMode::RdDenseS64K12 => walk_dense_reg_impl::<64, 12, true>(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
    }
}
