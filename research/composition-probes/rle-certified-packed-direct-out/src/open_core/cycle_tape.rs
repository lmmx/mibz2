#![forbid(unsafe_code)]
//! Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase (`S ∈ {16, 32, 64}` dense anchors at `0 B`
//! extra slab memory) + two new capabilities:
//!
//! 1. **`PackedWord16 + BatchSpell4`** (`packed-word16-zero-lens-batch4-spell`):
//!    Eliminates `lens: Vec<u8>` completely (`0 B` heap, `-50%` table cache lines) by storing
//!    length `1..=15` (or `LONG = 0xFF`) in byte 15 of `[u8; 16]`, paired with 4-wide unrolled
//!    Phase-B spelling (4 independent loads, single `(l0|l1|l2|l3) < 16` check, single hoisted
//!    64-byte slice headroom check per 4 codes, zero per-code `total_bwt` updates).
//! 2. **`DirectOutSlab`** (`direct-out-zerocopy-quadfree-slab-rle-crc`):
//!    Spells directly into `8–16 KiB` L1d-hot windows of `out`, applies the exact 2-line Stateless
//!    RLE1 Cut Theorem, scans the window with auto-vectorized `find_first_quad`, and on quad-free
//!    windows skips `rle::unrle` and tail `copy_within` completely to run `mibz2::crc::update_with`
//!    (PCLMULQDQ) directly in-place on `out[win_start..win_start+cut]`.

use super::{emit, long_word, repeat, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const MAX_ANCHORS: usize = 64;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 12;
const MAX_SLAB: usize = 16_384;
pub(super) const SLAB_PAD: usize = 64;
const SLAB_BUF_LEN: usize = MAX_SLAB + SLAB_PAD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleWalkMode {
    /// `#2378` / `#2391` C2 control: `K=12, S=16, SLAB=8 KiB`, separate `inline16+lens`.
    CoK12S16Slab8,
    /// `#2391` physical-i9-transferring SOTA (`C3_v2_dual2inl`): `K=12` single-tier, `S=32`,
    /// separate `inline16+lens`, 2-wide `Dual2Inl` + `16 KiB` slab + `unrle`.
    V2Dual2InlS32,
    /// `#2396` SOTA (`C4_p3_packed_slab`): `K=12->4` two-tier, `S=32`, `PackedWord16`,
    /// 1-wide `spell_packed_leaf` + `16 KiB` slab + `unrle`.
    FullK12S32W16,
    /// Stage 2 V2A: Zero-load 1-byte literal (`c < 256`) inside `PackedWord16` `16 KiB` slab leaf.
    V2AZeroLoadLitSlab,
    /// Stage 2 V2B: RLE-certified `PackedWord16` direct-to-`out` with zero-load 1-byte literal leaf.
    V2BRleCertDirectLitLeaf,
    /// Stage 2 V2C: RLE-certified `PackedWord16` branchless window-dirty direct-to-`out` leaf.
    V2CRleCertDirectBranchless,
    /// Stage 2 V2D: Zero-`memset` pure 10-insn `PackedWord16` direct-to-`out` (`has_quad_fast` + in-place CRC).
    V2DDirectZeroMemset,
    /// Stage 3 V3A: `PackedWord16` + zero-`memcpy` inline 32B-chunk `LONG` inside leaf (`SLAB=16 KiB`).
    V3APacked16ChunkLongS16,
    /// Stage 3 V3B: `PackedWord32` (`[u8; 32]` covering `1..=31 B`) + inline 32B-chunk `LONG` (`SLAB=16 KiB`).
    V3BPacked32ChunkLongS16,
    /// Stage 3 V3C: `PackedWord32` (`[u8; 32]`) + inline 32B-chunk `LONG` (`SLAB=8 KiB` for 32 KiB L1d fit).
    V3CPacked32ChunkLongS8,
    /// Stage 3 V3D: `PackedWord32` 2-wide `(t0|t1)<32` + inline 32B-chunk `LONG` (`SLAB=16 KiB`).
    V3DPacked32Dual2S16,
}

impl CycleWalkMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::CoK12S16Slab8 => "C2_co16_k12",
            Self::V2Dual2InlS32 => "C3_v2_dual2inl",
            Self::FullK12S32W16 => "C4_p3_packed_slab",
            Self::V2AZeroLoadLitSlab => "V2A_zeroload_lit_slab",
            Self::V2BRleCertDirectLitLeaf => "V2B_rlecert_direct_litleaf",
            Self::V2CRleCertDirectBranchless => "V2C_rlecert_direct_branchless",
            Self::V2DDirectZeroMemset => "V2D_direct_zeromemset",
            Self::V3APacked16ChunkLongS16 => "V3A_p16_chunklong_s16",
            Self::V3BPacked32ChunkLongS16 => "V3B_p32_chunklong_s16",
            Self::V3CPacked32ChunkLongS8 => "V3C_p32_chunklong_s8",
            Self::V3DPacked32Dual2S16 => "V3D_p32_dual2_s16",
        }
    }

    #[inline]
    pub const fn is_packed(self) -> bool {
        matches!(
            self,
            Self::FullK12S32W16
                | Self::V2AZeroLoadLitSlab
                | Self::V2BRleCertDirectLitLeaf
                | Self::V2CRleCertDirectBranchless
                | Self::V2DDirectZeroMemset
                | Self::V3APacked16ChunkLongS16
                | Self::V3BPacked32ChunkLongS16
                | Self::V3CPacked32ChunkLongS8
                | Self::V3DPacked32Dual2S16
        )
    }

    #[inline]
    pub const fn is_rle_certified(self) -> bool {
        matches!(
            self,
            Self::V2BRleCertDirectLitLeaf | Self::V2CRleCertDirectBranchless
        )
    }

    #[inline]
    pub const fn anchors(self) -> usize {
        match self {
            Self::CoK12S16Slab8 => 16,
            _ => 32,
        }
    }

    #[inline]
    pub const fn lanes(self) -> usize {
        12
    }

    #[inline]
    pub const fn slab_bytes(self) -> usize {
        match self {
            Self::CoK12S16Slab8 | Self::V3CPacked32ChunkLongS8 => 8_192,
            _ => 16_384,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CycleTelemetry {
    pub chase_steps: u64,
    pub chase_iters: u64,
    pub blocks_cycle: u64,
    pub blocks_fallback: u64,
    pub words_total: u64,
    pub words_len16_spill: u64,
    pub words_long: u64,
    pub windows_total: u64,
    pub windows_quad_free: u64,
    pub windows_quad_hit: u64,
    pub windows_stateful: u64,
}

impl CycleTelemetry {
    pub fn eff_k(&self) -> f64 {
        if self.chase_iters == 0 {
            0.0
        } else {
            self.chase_steps as f64 / self.chase_iters as f64
        }
    }

    pub fn merge(&mut self, o: &Self) {
        self.chase_steps += o.chase_steps;
        self.chase_iters += o.chase_iters;
        self.blocks_cycle += o.blocks_cycle;
        self.blocks_fallback += o.blocks_fallback;
        self.words_total += o.words_total;
        self.words_len16_spill += o.words_len16_spill;
        self.words_long += o.words_long;
        self.windows_total += o.windows_total;
        self.windows_quad_free += o.windows_quad_free;
        self.windows_quad_hit += o.windows_quad_hit;
        self.windows_stateful += o.windows_stateful;
    }
}

#[inline]
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32, anchors: usize) -> bool {
    !wide
        && anchors > 0
        && anchors <= MAX_ANCHORS
        && m >= MIN_ROWS.max(anchors as u32)
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Reusable scratch for cycle-ordered code-tape chase + L1d-hot slab/direct-out spelling.
pub(super) struct TapeArena {
    pub(super) tape: Vec<u16>,
    pub(super) seg_runs: [Vec<(u32, u16)>; MAX_ANCHORS],
    chase_buf: Box<[[u16; CHASE_BATCH]; MAX_LANES]>,
    /// Used only by slab-based arms; allocated lazily so DirectOut pays 0 B.
    pub(super) slab: Vec<u8>,
    /// Small `<= SLAB + 64` scratch used only on quad-containing/stateful DirectOut windows.
    rle_tmp: Vec<u8>,
    /// Fallback raw buffer used only when corrupt/non-fitting edges trigger `emit` fallback.
    fallback_bwt: Vec<u8>,
    /// Reusable `PackedWord32` (`[u8; 32]`) table for Stage 3 `V3B`/`V3C`/`V3D` arms.
    pub(super) words32: Vec<[u8; 32]>,
    pub telemetry: CycleTelemetry,
}

impl Default for TapeArena {
    fn default() -> Self {
        Self {
            tape: Vec::new(),
            seg_runs: std::array::from_fn(|_| Vec::new()),
            chase_buf: Box::new([[0u16; CHASE_BATCH]; MAX_LANES]),
            slab: Vec::new(),
            rle_tmp: Vec::new(),
            fallback_bwt: Vec::new(),
            words32: Vec::new(),
            telemetry: CycleTelemetry::default(),
        }
    }
}

impl TapeArena {
    pub(super) fn scratch_bytes(&self) -> usize {
        let seg_runs_b: usize = self
            .seg_runs
            .iter()
            .map(|v| v.capacity() * std::mem::size_of::<(u32, u16)>())
            .sum();
        self.tape.capacity() * 2
            + seg_runs_b
            + MAX_LANES * CHASE_BATCH * 2
            + self.slab.capacity()
            + self.rle_tmp.capacity()
            + self.fallback_bwt.capacity()
            + self.words32.capacity() * 32
    }

    pub(super) fn tape_bytes(&self) -> usize {
        self.tape.capacity() * 2
    }

    fn reset_tape(&mut self, m: usize, anchors: usize) {
        self.tape.clear();
        if self.tape.capacity() < m {
            self.tape.reserve_exact(m - self.tape.len());
        }
        for v in &mut self.seg_runs[..anchors] {
            v.clear();
        }
    }

    pub(super) fn ensure_slab(&mut self) {
        if self.slab.len() < SLAB_BUF_LEN {
            self.slab.resize(SLAB_BUF_LEN, 0);
        }
    }
}

/// Exact 2-byte RLE1 parser state for the `#[cold]` stateful fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RleState {
    pub(crate) last: u8,
    pub(crate) run: u8, // 0 = clean, 1..=3 = partial run of `last`, 4 = pending count byte
}

impl RleState {
    #[inline(always)]
    pub(crate) const fn clean() -> Self {
        Self { last: 0, run: 0 }
    }

    #[inline(always)]
    pub(crate) const fn is_clean(self) -> bool {
        self.run == 0
    }
}

/// Exact Stateless RLE1 Cut Theorem:
/// Returns largest `cut` in `max(2, fill - 64)..fill` with
/// `buf[cut - 2] != buf[cut - 1] && buf[cut - 1] != buf[cut]`.
#[inline(always)]
pub(crate) fn find_stateless_cut(buf: &[u8]) -> Option<usize> {
    let fill = buf.len();
    if fill < 3 {
        return None;
    }
    let lo = fill.saturating_sub(64).max(2);
    let mut cut = fill - 1;
    while cut >= lo {
        let mid = buf[cut - 1];
        if buf[cut - 2] != mid && mid != buf[cut] {
            return Some(cut);
        }
        cut -= 1;
    }
    None
}

/// Auto-vectorized (`#![forbid(unsafe_code)]`) first 4-identical-byte quad detector.
/// Returns `Some(q)` for the smallest `q` with `buf[q] == buf[q+1] == buf[q+2] == buf[q+3]`,
/// or `None` if `buf` is completely RLE1-quad-free.
#[inline(never)]
pub(crate) fn find_first_quad(buf: &[u8]) -> Option<usize> {
    let len = buf.len();
    if len < 4 {
        return None;
    }
    let end = len - 3;
    let mut i = 0usize;
    while i + 32 <= end {
        let b0: &[u8; 32] = buf[i..i + 32].try_into().unwrap();
        let b1: &[u8; 32] = buf[i + 1..i + 33].try_into().unwrap();
        let b2: &[u8; 32] = buf[i + 2..i + 34].try_into().unwrap();
        let b3: &[u8; 32] = buf[i + 3..i + 35].try_into().unwrap();
        let mut hit = 0u8;
        for k in 0..32 {
            let eq = (b0[k] == b1[k]) & (b1[k] == b2[k]) & (b2[k] == b3[k]);
            hit |= u8::from(eq);
        }
        if hit != 0 {
            for k in 0..32 {
                if b0[k] == b1[k] && b1[k] == b2[k] && b2[k] == b3[k] {
                    return Some(i + k);
                }
            }
        }
        i += 32;
    }
    while i < end {
        if buf[i] == buf[i + 1] && buf[i + 1] == buf[i + 2] && buf[i + 2] == buf[i + 3] {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cold]
#[inline(never)]
pub(crate) fn flush_stateful(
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

/// Traditional `arena.slab` flusher (`Co*` and `Pw16*` arms).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn flush_slab_simd(
    slab: &mut [u8],
    fill: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), ErrorKind> {
    let f = *fill;
    if f == 0 {
        if is_last && state.run == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        return Ok(());
    }
    if state.is_clean() {
        if is_last {
            let prev_out = out.len();
            rle::unrle(&slab[..f], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            *fill = 0;
            return Ok(());
        }
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            let prev_out = out.len();
            rle::unrle(&slab[..cut], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            return Ok(());
        }
    }
    flush_stateful(&slab[..f], state, out, crc, kernels, is_last)?;
    *fill = 0;
    Ok(())
}

/// Mechanism 2 (`DirectOutSlab`): flushes L1d-hot raw BWT bytes already written in-place at
/// `out[win_start .. win_start + fill]`.
///
/// - On quad-free windows (`find_first_quad == None`, ~88–95% of real windows): ZERO copy,
///   ZERO `rle::unrle`, ZERO overhang `copy_within` — updates `crc` in-place on `out[win_start..win_start+cut]`
///   and advances `win_start += cut`.
/// - On quad-containing windows (`Some(q)`): keeps `0..q` in-place, expands only `q..cut` via
///   `rle_tmp` + `rle::unrle` straight onto `out`, updates `crc`, and restores the `<= 64 B` overhang.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn flush_direct_out_window<const SLAB: usize>(
    out: &mut Vec<u8>,
    win_start: &mut usize,
    fill: &mut usize,
    committed_bwt: &mut usize,
    state: &mut RleState,
    crc: &mut u32,
    rle_tmp: &mut Vec<u8>,
    tel: &mut CycleTelemetry,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), ErrorKind> {
    let f = *fill;
    let ws = *win_start;
    if f == 0 {
        if is_last {
            out.truncate(ws);
            if state.run == 4 {
                return Err(ErrorKind::RunUnfinished);
            }
        }
        return Ok(());
    }
    tel.windows_total += 1;
    if state.is_clean() {
        if is_last {
            *committed_bwt += f;
            match find_first_quad(&out[ws..ws + f]) {
                None => {
                    tel.windows_quad_free += 1;
                    *crc = crc::update_with(*crc, &out[ws..ws + f], kernels);
                    out.truncate(ws + f);
                    *win_start = ws + f;
                    *fill = 0;
                    return Ok(());
                }
                Some(q) => {
                    tel.windows_quad_hit += 1;
                    rle_tmp.clear();
                    rle_tmp.extend_from_slice(&out[ws + q..ws + f]);
                    out.truncate(ws + q);
                    rle::unrle(rle_tmp, out, kernels)?;
                    *crc = crc::update_with(*crc, &out[ws..], kernels);
                    *win_start = out.len();
                    *fill = 0;
                    return Ok(());
                }
            }
        }
        if let Some(cut) = find_stateless_cut(&out[ws..ws + f]) {
            *committed_bwt += cut;
            let rem = f - cut;
            match find_first_quad(&out[ws..ws + cut]) {
                None => {
                    tel.windows_quad_free += 1;
                    *crc = crc::update_with(*crc, &out[ws..ws + cut], kernels);
                    let next_ws = ws + cut;
                    *win_start = next_ws;
                    *fill = rem;
                    let need = next_ws + SLAB.max(rem) + SLAB_PAD;
                    if out.len() < need {
                        out.resize(need, 0);
                    }
                    return Ok(());
                }
                Some(q) => {
                    tel.windows_quad_hit += 1;
                    // `cut >= f - 64`, so `rem <= 64` always.
                    let mut overhang = [0u8; 64];
                    overhang[..rem].copy_from_slice(&out[ws + cut..ws + f]);
                    rle_tmp.clear();
                    rle_tmp.extend_from_slice(&out[ws + q..ws + cut]);
                    out.truncate(ws + q);
                    rle::unrle(rle_tmp, out, kernels)?;
                    *crc = crc::update_with(*crc, &out[ws..], kernels);
                    let next_ws = out.len();
                    out.extend_from_slice(&overhang[..rem]);
                    *win_start = next_ws;
                    *fill = rem;
                    let need = next_ws + SLAB.max(rem) + SLAB_PAD;
                    if out.len() < need {
                        out.resize(need, 0);
                    }
                    return Ok(());
                }
            }
        }
    }
    tel.windows_stateful += 1;
    rle_tmp.clear();
    rle_tmp.extend_from_slice(&out[ws..ws + f]);
    out.truncate(ws);
    flush_stateful(rle_tmp, state, out, crc, kernels, is_last)?;
    *committed_bwt += f;
    let next_ws = out.len();
    *win_start = next_ws;
    *fill = 0;
    if !is_last {
        let need = next_ws + SLAB + SLAB_PAD;
        if out.len() < need {
            out.resize(need, 0);
        }
    }
    Ok(())
}

/// Pure leaf `K`-lane chase kernel with zero `Vec` calls.
#[inline(never)]
fn chase_batch<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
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

#[derive(Clone, Copy)]
struct ChaseLane {
    j: u32,
    seg: u8,
    done: bool,
}

/// Phase A pure-chase across `S` dense anchors (`S ∈ {16, 32, 64}`) at `0 B` extra slab memory.
struct Chase<'a, const S: usize> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
    m: usize,
    steps: usize,
    iters: usize,
    anchors: [u32; S],
    ends: [u32; S],
    seg_steps: [usize; S],
    next: usize,
    bad: bool,
    arena: &'a mut TapeArena,
}

impl<'a, const S: usize> Chase<'a, S> {
    #[inline(always)]
    fn push_seg_slice(&mut self, seg: usize, codes: &[u16]) {
        if codes.is_empty() {
            return;
        }
        let start = self.arena.tape.len() as u32;
        self.arena.tape.extend_from_slice(codes);
        self.arena.seg_runs[seg].push((start, codes.len() as u16));
    }

    fn take(&mut self, lane: &mut ChaseLane) {
        if self.next == S {
            lane.done = true;
            return;
        }
        let seg = self.next;
        self.next += 1;
        lane.seg = seg as u8;
        lane.j = self.anchors[seg];
        lane.done = false;
        self.first_step(lane);
    }

    fn first_step(&mut self, lane: &mut ChaseLane) {
        let e = self.edges[lane.j as usize] & !TAG;
        let code = (e >> self.bits) as u16;
        let next = e & self.mask;
        let seg = usize::from(lane.seg);
        let start = self.arena.tape.len() as u32;
        self.arena.tape.push(code);
        self.arena.seg_runs[seg].push((start, 1));
        self.seg_steps[seg] += 1;
        self.steps += 1;
        self.iters += 1;
        lane.j = next;
        if (self.edges[next as usize] & TAG) != 0 {
            self.ends[seg] = next;
            self.take(lane);
        }
    }

    fn run<const K: usize, const TWO_TIER: bool>(&mut self) {
        let mut lanes = [ChaseLane {
            j: 0,
            seg: 0,
            done: true,
        }; K];
        for lane in &mut lanes {
            self.take(lane);
        }

        while !self.bad && self.steps <= self.m {
            let mut active = 0usize;
            for l in &lanes {
                active += usize::from(!l.done);
            }
            if active == 0 {
                break;
            }
            let budget = self.m.saturating_sub(self.steps) + 1;
            if active == K && budget >= K {
                let batch = (budget / K).min(CHASE_BATCH);
                let mut jj: [u32; K] = std::array::from_fn(|i| lanes[i].j);
                let (p, hit) = chase_batch::<K>(
                    self.edges,
                    &mut jj,
                    &mut self.arena.chase_buf[..],
                    self.bits,
                    self.mask,
                    batch,
                );
                if p > 0 {
                    for (i, lane) in lanes.iter_mut().enumerate() {
                        let seg = usize::from(lane.seg);
                        let start = self.arena.tape.len() as u32;
                        self.arena
                            .tape
                            .extend_from_slice(&self.arena.chase_buf[i][..p]);
                        self.arena.seg_runs[seg].push((start, p as u16));
                        self.seg_steps[seg] += p;
                        lane.j = jj[i];
                    }
                    self.steps += p * K;
                    self.iters += p;
                }
                if hit {
                    for lane in &mut lanes {
                        if !lane.done && (self.edges[lane.j as usize] & TAG) != 0 {
                            self.ends[usize::from(lane.seg)] = lane.j;
                            self.take(lane);
                        }
                    }
                }
            } else {
                let mut active_idx = [0usize; K];
                let mut n_act = 0usize;
                for (i, l) in lanes.iter().enumerate() {
                    if !l.done {
                        active_idx[n_act] = i;
                        n_act += 1;
                    }
                }
                if n_act == 0 {
                    break;
                }
                if TWO_TIER && n_act >= 4 && budget >= 4 {
                    let batch = (budget / 4).min(CHASE_BATCH);
                    let i0 = active_idx[0];
                    let i1 = active_idx[1];
                    let i2 = active_idx[2];
                    let i3 = active_idx[3];
                    let mut jj = [lanes[i0].j, lanes[i1].j, lanes[i2].j, lanes[i3].j];
                    let (p, hit) = chase_batch::<4>(
                        self.edges,
                        &mut jj,
                        &mut self.arena.chase_buf[..],
                        self.bits,
                        self.mask,
                        batch,
                    );
                    if p > 0 {
                        for (slot, &i) in [i0, i1, i2, i3].iter().enumerate() {
                            let seg = usize::from(lanes[i].seg);
                            let start = self.arena.tape.len() as u32;
                            self.arena
                                .tape
                                .extend_from_slice(&self.arena.chase_buf[slot][..p]);
                            self.arena.seg_runs[seg].push((start, p as u16));
                            self.seg_steps[seg] += p;
                            lanes[i].j = jj[slot];
                        }
                        self.steps += p * 4;
                        self.iters += p;
                    }
                    if hit {
                        for &i in &[i0, i1, i2, i3] {
                            if !lanes[i].done && (self.edges[lanes[i].j as usize] & TAG) != 0 {
                                self.ends[usize::from(lanes[i].seg)] = lanes[i].j;
                                self.take(&mut lanes[i]);
                            }
                        }
                    }
                    continue;
                }
                let batch = (budget / n_act).clamp(1, CHASE_BATCH);
                let mut p = 0usize;
                while p < batch {
                    let mut hit = false;
                    for &i in active_idx.iter().take(n_act) {
                        if (self.edges[lanes[i].j as usize] & TAG) != 0 {
                            hit = true;
                        }
                    }
                    if hit {
                        break;
                    }
                    for (slot, &i) in active_idx.iter().enumerate().take(n_act) {
                        let e = self.edges[lanes[i].j as usize];
                        self.arena.chase_buf[slot][p] = (e >> self.bits) as u16;
                        lanes[i].j = e & self.mask;
                    }
                    p += 1;
                }
                if p > 0 {
                    for (slot, &i) in active_idx.iter().enumerate().take(n_act) {
                        let seg = usize::from(lanes[i].seg);
                        let start = self.arena.tape.len() as u32;
                        self.arena
                            .tape
                            .extend_from_slice(&self.arena.chase_buf[slot][..p]);
                        self.arena.seg_runs[seg].push((start, p as u16));
                        self.seg_steps[seg] += p;
                    }
                    self.steps += p * n_act;
                    self.iters += p;
                }
                for &i in active_idx.iter().take(n_act) {
                    if !lanes[i].done && (self.edges[lanes[i].j as usize] & TAG) != 0 {
                        self.ends[usize::from(lanes[i].seg)] = lanes[i].j;
                        self.take(&mut lanes[i]);
                    }
                }
            }
        }
        if self.steps > self.m {
            self.bad = true;
        }
    }
}

fn phase_a_chase<const K: usize, const S: usize, const TWO_TIER: bool>(
    edges: &mut [u32],
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
) -> Option<([u8; S], usize, bool)> {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let mut anchors = [0u32; S];
    anchors[0] = mark;
    let step = m / S;
    let mut at = 0usize;
    for slot in &mut anchors[1..] {
        at += step;
        if at as u32 == mark {
            at += 1;
            if at >= m {
                at = 0;
            }
        }
        *slot = at as u32;
    }
    // Verify anchors are distinct and tag them.
    for &a in &anchors {
        if (edges[a as usize] & TAG) != 0 {
            for &b in &anchors {
                edges[b as usize] &= !TAG;
            }
            return None;
        }
        edges[a as usize] |= TAG;
    }

    arena.reset_tape(m, S);
    let mut chase = Chase::<S> {
        edges,
        bits,
        mask,
        m,
        steps: 0,
        iters: 0,
        anchors,
        ends: [u32::MAX; S],
        seg_steps: [0; S],
        next: 0,
        bad: false,
        arena,
    };
    chase.run::<K, TWO_TIER>();
    let bad = chase.bad;
    let ends = chase.ends;
    let seg_steps = chase.seg_steps;
    let total_steps = chase.steps;
    let total_iters = chase.iters;

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        return None;
    }

    arena.telemetry.chase_steps += total_steps as u64;
    arena.telemetry.chase_iters += total_iters as u64;

    // Reconstruct the unique cycle starting at `anchors[0] = mark`.
    let mut cycle = [0u8; S];
    let mut cycle_len = 0usize;
    let mut seen = [false; S];
    let mut cur = 0usize;
    let mut cycle_steps = 0usize;
    loop {
        if seen[cur] {
            return None;
        }
        seen[cur] = true;
        cycle[cycle_len] = cur as u8;
        cycle_len += 1;
        cycle_steps += seg_steps[cur];
        let target = ends[cur];
        if target == u32::MAX {
            return None;
        }
        let next_seg = anchors.iter().position(|&a| a == target)?;
        if next_seg == 0 {
            break;
        }
        cur = next_seg;
    }
    if cycle_steps == 0 || cycle_steps > m {
        return None;
    }
    let is_periodic = cycle_steps < m;
    Some((cycle, cycle_len, is_periodic))
}

#[derive(Debug)]
pub(super) enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_slice_through_slab<const SLAB: usize>(
    mut word: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), ErrorKind> {
    while !word.is_empty() {
        let room = SLAB.saturating_sub(*fill);
        if room == 0 {
            flush_slab_simd(slab, fill, state, out, crc, kernels, false)?;
            continue;
        }
        let take = word.len().min(room);
        slab[*fill..*fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, state, out, crc, kernels, false)?;
        }
    }
    Ok(())
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_direct_out<const SLAB: usize>(
    mut word: &[u8],
    out: &mut Vec<u8>,
    win_start: &mut usize,
    fill: &mut usize,
    committed_bwt: &mut usize,
    state: &mut RleState,
    crc: &mut u32,
    rle_tmp: &mut Vec<u8>,
    tel: &mut CycleTelemetry,
    kernels: Kernels,
) -> Result<(), ErrorKind> {
    while !word.is_empty() {
        let room = SLAB.saturating_sub(*fill);
        if room == 0 {
            flush_direct_out_window::<SLAB>(
                out,
                win_start,
                fill,
                committed_bwt,
                state,
                crc,
                rle_tmp,
                tel,
                kernels,
                false,
            )?;
            continue;
        }
        let take = word.len().min(room);
        let ws = *win_start;
        out[ws + *fill..ws + *fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB {
            flush_direct_out_window::<SLAB>(
                out,
                win_start,
                fill,
                committed_bwt,
                state,
                crc,
                rle_tmp,
                tel,
                kernels,
                false,
            )?;
        }
    }
    Ok(())
}

/// Control Phase B (`#2378` exact): separate `inline16` + `lens` into `arena.slab`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_unpacked_slab<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut total_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let codes = &tape[s..s + usize::from(len)];
                for &c16 in codes {
                    let code = usize::from(c16);
                    let wlen = lens[code];
                    if wlen != LONG {
                        let wl = usize::from(wlen);
                        slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                        fill += wl;
                        total_bwt += wl;
                        if fill >= SLAB {
                            if total_bwt > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            flush_slab_simd(
                                slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        total_bwt = total_bwt.saturating_add(word.len());
                        if total_bwt > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        spell_slice_through_slab::<SLAB>(
                            word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                    }
                }
            }
        }
        if total_bwt != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        let code = usize::from(c16);
                        let wlen = lens[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline[code], spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_through_slab::<SLAB>(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Mechanism 1 isolated (`A2_pw16_b4_slab`): `PackedWord16` (zero `lens`) + `BatchSpell4` into `arena.slab`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_packed_batch4_slab<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let codes = &tape[s..s + usize::from(len)];
                let mut i = 0usize;
                let clen = codes.len();
                while i + 4 <= clen {
                    let w0 = words[usize::from(codes[i])];
                    let w1 = words[usize::from(codes[i + 1])];
                    let w2 = words[usize::from(codes[i + 2])];
                    let w3 = words[usize::from(codes[i + 3])];
                    let l0 = w0[15];
                    let l1 = w1[15];
                    let l2 = w2[15];
                    let l3 = w3[15];
                    if (l0 | l1 | l2 | l3) < 16 {
                        let o1 = usize::from(l0 & 15);
                        let o2 = o1 + usize::from(l1 & 15);
                        let o3 = o2 + usize::from(l2 & 15);
                        let adv = o3 + usize::from(l3 & 15);
                        let dst: &mut [u8; 64] = (&mut slab[fill..fill + 64]).try_into().unwrap();
                        dst[0..16].copy_from_slice(&w0);
                        dst[o1..o1 + 16].copy_from_slice(&w1);
                        dst[o2..o2 + 16].copy_from_slice(&w2);
                        dst[o3..o3 + 16].copy_from_slice(&w3);
                        fill += adv;
                        if fill >= SLAB {
                            if committed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            flush_slab_simd(
                                slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            committed_bwt += before - fill;
                        }
                        i += 4;
                    } else {
                        for &c16 in &codes[i..i + 4] {
                            let w = words[usize::from(c16)];
                            let wl = w[15];
                            if wl < 16 {
                                slab[fill..fill + INLINE].copy_from_slice(&w);
                                fill += usize::from(wl);
                                if fill >= SLAB {
                                    if committed_bwt + fill > n {
                                        return Err(PhaseBErr::CorruptLen);
                                    }
                                    let before = fill;
                                    flush_slab_simd(
                                        slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                                    )
                                    .map_err(PhaseBErr::Rle)?;
                                    committed_bwt += before - fill;
                                }
                            } else {
                                let word = long_word(&w, spelling);
                                if committed_bwt
                                    .saturating_add(fill)
                                    .saturating_add(word.len())
                                    > n
                                {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                let before = fill;
                                spell_slice_through_slab::<SLAB>(
                                    word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                                )
                                .map_err(PhaseBErr::Rle)?;
                                committed_bwt += before + word.len() - fill;
                            }
                        }
                        i += 4;
                    }
                }
                while i < clen {
                    let w = words[usize::from(codes[i])];
                    let wl = w[15];
                    if wl < 16 {
                        slab[fill..fill + INLINE].copy_from_slice(&w);
                        fill += usize::from(wl);
                        if fill >= SLAB {
                            if committed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            flush_slab_simd(
                                slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            committed_bwt += before - fill;
                        }
                    } else {
                        let word = long_word(&w, spelling);
                        if committed_bwt
                            .saturating_add(fill)
                            .saturating_add(word.len())
                            > n
                        {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        spell_slice_through_slab::<SLAB>(
                            word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before + word.len() - fill;
                    }
                    i += 1;
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        let w = words[usize::from(c16)];
                        let wl = w[15];
                        let word: &[u8] = if wl < 16 {
                            &w[..usize::from(wl)]
                        } else {
                            long_word(&w, spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_through_slab::<SLAB>(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Mechanism 2 isolated (`A3_direct_out_s16`): separate `inline16 + lens` spelled directly into `out`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_unpacked_direct_out<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    let cap_want = n + SLAB + SLAB_PAD + 512;
    if out.capacity() < cap_want {
        out.reserve_exact(cap_want - out.len());
    }
    if out.len() < SLAB + SLAB_PAD {
        out.resize(SLAB + SLAB_PAD, 0);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let rle_tmp = &mut arena.rle_tmp;
    let tel = &mut arena.telemetry;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut win_start = 0usize;
    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let codes = &tape[s..s + usize::from(len)];
                for &c16 in codes {
                    let code = usize::from(c16);
                    let wlen = lens[code];
                    if wlen != LONG {
                        let wl = usize::from(wlen);
                        let pos = win_start + fill;
                        out[pos..pos + INLINE].copy_from_slice(&inline[code]);
                        fill += wl;
                        if fill >= SLAB {
                            if committed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            flush_direct_out_window::<SLAB>(
                                out,
                                &mut win_start,
                                &mut fill,
                                &mut committed_bwt,
                                &mut state,
                                &mut crc,
                                rle_tmp,
                                tel,
                                kernels,
                                false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        if committed_bwt
                            .saturating_add(fill)
                            .saturating_add(word.len())
                            > n
                        {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        spell_slice_direct_out::<SLAB>(
                            word,
                            out,
                            &mut win_start,
                            &mut fill,
                            &mut committed_bwt,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            tel,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                    }
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        let code = usize::from(c16);
                        let wlen = lens[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline[code], spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_direct_out::<SLAB>(
                            &word[..take],
                            out,
                            &mut win_start,
                            &mut fill,
                            &mut committed_bwt,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            tel,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_direct_out_window::<SLAB>(
        out,
        &mut win_start,
        &mut fill,
        &mut committed_bwt,
        &mut state,
        &mut crc,
        rle_tmp,
        tel,
        kernels,
        true,
    )
    .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Full Composition (`P1..P4`): `PackedWord16` (zero `lens`) + `BatchSpell4` + `DirectOutSlab`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_packed_batch4_direct_out<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    let cap_want = n + SLAB + SLAB_PAD + 512;
    if out.capacity() < cap_want {
        out.reserve_exact(cap_want - out.len());
    }
    if out.len() < SLAB + SLAB_PAD {
        out.resize(SLAB + SLAB_PAD, 0);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let rle_tmp = &mut arena.rle_tmp;
    let tel = &mut arena.telemetry;

    let mut win_start = 0usize;
    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let codes = &tape[s..s + usize::from(len)];
                let mut i = 0usize;
                let clen = codes.len();
                while i + 4 <= clen {
                    let w0 = words[usize::from(codes[i])];
                    let w1 = words[usize::from(codes[i + 1])];
                    let w2 = words[usize::from(codes[i + 2])];
                    let w3 = words[usize::from(codes[i + 3])];
                    let l0 = w0[15];
                    let l1 = w1[15];
                    let l2 = w2[15];
                    let l3 = w3[15];
                    if (l0 | l1 | l2 | l3) < 16 {
                        let o1 = usize::from(l0 & 15);
                        let o2 = o1 + usize::from(l1 & 15);
                        let o3 = o2 + usize::from(l2 & 15);
                        let adv = o3 + usize::from(l3 & 15);
                        let pos = win_start + fill;
                        let dst: &mut [u8; 64] = (&mut out[pos..pos + 64]).try_into().unwrap();
                        dst[0..16].copy_from_slice(&w0);
                        dst[o1..o1 + 16].copy_from_slice(&w1);
                        dst[o2..o2 + 16].copy_from_slice(&w2);
                        dst[o3..o3 + 16].copy_from_slice(&w3);
                        fill += adv;
                        if fill >= SLAB {
                            if committed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            flush_direct_out_window::<SLAB>(
                                out,
                                &mut win_start,
                                &mut fill,
                                &mut committed_bwt,
                                &mut state,
                                &mut crc,
                                rle_tmp,
                                tel,
                                kernels,
                                false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                        }
                        i += 4;
                    } else {
                        for &c16 in &codes[i..i + 4] {
                            let w = words[usize::from(c16)];
                            let wl = w[15];
                            if wl < 16 {
                                let pos = win_start + fill;
                                out[pos..pos + INLINE].copy_from_slice(&w);
                                fill += usize::from(wl);
                                if fill >= SLAB {
                                    if committed_bwt + fill > n {
                                        return Err(PhaseBErr::CorruptLen);
                                    }
                                    flush_direct_out_window::<SLAB>(
                                        out,
                                        &mut win_start,
                                        &mut fill,
                                        &mut committed_bwt,
                                        &mut state,
                                        &mut crc,
                                        rle_tmp,
                                        tel,
                                        kernels,
                                        false,
                                    )
                                    .map_err(PhaseBErr::Rle)?;
                                }
                            } else {
                                let word = long_word(&w, spelling);
                                if committed_bwt
                                    .saturating_add(fill)
                                    .saturating_add(word.len())
                                    > n
                                {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                spell_slice_direct_out::<SLAB>(
                                    word,
                                    out,
                                    &mut win_start,
                                    &mut fill,
                                    &mut committed_bwt,
                                    &mut state,
                                    &mut crc,
                                    rle_tmp,
                                    tel,
                                    kernels,
                                )
                                .map_err(PhaseBErr::Rle)?;
                            }
                        }
                        i += 4;
                    }
                }
                while i < clen {
                    let w = words[usize::from(codes[i])];
                    let wl = w[15];
                    if wl < 16 {
                        let pos = win_start + fill;
                        out[pos..pos + INLINE].copy_from_slice(&w);
                        fill += usize::from(wl);
                        if fill >= SLAB {
                            if committed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            flush_direct_out_window::<SLAB>(
                                out,
                                &mut win_start,
                                &mut fill,
                                &mut committed_bwt,
                                &mut state,
                                &mut crc,
                                rle_tmp,
                                tel,
                                kernels,
                                false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                        }
                    } else {
                        let word = long_word(&w, spelling);
                        if committed_bwt
                            .saturating_add(fill)
                            .saturating_add(word.len())
                            > n
                        {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        spell_slice_direct_out::<SLAB>(
                            word,
                            out,
                            &mut win_start,
                            &mut fill,
                            &mut committed_bwt,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            tel,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                    }
                    i += 1;
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        let w = words[usize::from(c16)];
                        let wl = w[15];
                        let word: &[u8] = if wl < 16 {
                            &w[..usize::from(wl)]
                        } else {
                            long_word(&w, spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_direct_out::<SLAB>(
                            &word[..take],
                            out,
                            &mut win_start,
                            &mut fill,
                            &mut committed_bwt,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            tel,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_direct_out_window::<SLAB>(
        out,
        &mut win_start,
        &mut fill,
        &mut committed_bwt,
        &mut state,
        &mut crc,
        rle_tmp,
        tel,
        kernels,
        true,
    )
    .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Single-lane fallback for `PackedWord16` (used only on small/wide/corrupt blocks).
#[allow(clippy::too_many_arguments)]
fn emit_packed_fallback(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    out.clear();
    if out.capacity() < n + INLINE {
        out.reserve_exact(n + INLINE - out.len());
    }
    let mut j = mark;
    for _ in 0..m {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let w = words[code];
        let wl = w[15];
        let word: &[u8] = if (wl & 0x80) == 0 {
            &w[..usize::from(wl & 0x0F)]
        } else {
            long_word(&w, spelling)
        };
        let take = word.len().min(n - out.len());
        out.extend_from_slice(&word[..take]);
        if j == mark || out.len() == n {
            break;
        }
    }
    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
fn fallback_emit_rle_crc(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    packed: bool,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    arena.telemetry.blocks_fallback += 1;
    if packed {
        emit_packed_fallback(
            edges,
            extra,
            spelling,
            inline,
            n,
            mark,
            bits,
            &mut arena.fallback_bwt,
        );
    } else {
        emit(
            edges,
            extra,
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            &mut arena.fallback_bwt,
        );
    }
    out.clear();
    rle::unrle(&arena.fallback_bwt, out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

/// Pure zero-spill leaf Phase-B speller for `PackedWord16` (`[u8; 16]` with byte 15 = `len` in
/// `1..=15` or `LONG = 0xFF`). Zero `lens` array, zero per-code `total_bwt`, zero stack copy of
/// `[u8; 16]`, zero `flush`/`LONG` code inside the hot loop.
#[inline(never)]
fn spell_packed_leaf<const SLAB: usize>(
    codes: &[u16],
    words: &[[u8; INLINE]],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + INLINE);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i < clen && f < SLAB {
        let w = &words[usize::from(codes[i])];
        let wl = w[15];
        if wl >= 16 {
            break;
        }
        slab[f..f + INLINE].copy_from_slice(w);
        f += usize::from(wl);
        i += 1;
    }
    *fill = f;
    i
}

/// V2 Rescued `PackedWord16` Phase-B speller: pure zero-spill `spell_packed_leaf` + inline
/// non-crossing `LONG` fast path + L1d-pinned `arena.slab` AVX2 `rle::unrle` + PCLMULQDQ `crc`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_packed_slab_v2<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let mut rem = &tape[s..s + usize::from(len)];
                while !rem.is_empty() {
                    let done = spell_packed_leaf::<SLAB>(rem, words, slab, &mut fill);
                    rem = &rem[done..];
                    if fill >= SLAB {
                        if committed_bwt + fill > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, false)
                            .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before - fill;
                    } else if let Some(&c16) = rem.first() {
                        // Leaf stopped on a `LONG` word (`w[15] == LONG`).
                        let w = &words[usize::from(c16)];
                        let word = long_word(w, spelling);
                        let wlen = word.len();
                        rem = &rem[1..];
                        if wlen <= SLAB - fill {
                            // Fast non-crossing LONG copy (99% of LONG words): zero call overhead!
                            slab[fill..fill + wlen].copy_from_slice(word);
                            fill += wlen;
                            if fill >= SLAB {
                                if committed_bwt + fill > n {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                let before = fill;
                                flush_slab_simd(
                                    slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                                )
                                .map_err(PhaseBErr::Rle)?;
                                committed_bwt += before - fill;
                            }
                        } else {
                            if committed_bwt.saturating_add(fill).saturating_add(wlen) > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            spell_slice_through_slab::<SLAB>(
                                word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            committed_bwt += before + wlen - fill;
                        }
                    }
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        let w = &words[usize::from(c16)];
                        let wl = w[15];
                        let word: &[u8] = if wl < 16 {
                            &w[..usize::from(wl)]
                        } else {
                            long_word(w, spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_through_slab::<SLAB>(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Top-level Cycle-Ordered Fused Walk + RLE1 + CRC32 dispatcher.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_fused(
    mode: CycleWalkMode,
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let packed = mode.is_packed();
    let anchors = mode.anchors();
    let words = if packed { inline.len() } else { lens.len() };
    let wide = !extra.is_empty();
    let m = edges.len() as u32;

    if !fits(wide, words, m, bits, anchors) {
        return fallback_emit_rle_crc(
            edges, extra, spelling, inline, lens, packed, n, mark, bits, arena, out, kernels,
        );
    }

    let res = match mode {
        CycleWalkMode::CoK12S16Slab8 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 16, false>(edges, mark, bits, arena)
            {
                spell_unpacked_slab::<8192>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    lens,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V2Dual2InlS32 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, false>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_unpacked_dual2inl::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    lens,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::FullK12S32W16 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                spell_packed_slab_v2::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V2AZeroLoadLitSlab => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v2a_zeroload_lit_slab::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V2BRleCertDirectLitLeaf => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v2b_rlecert_direct_litleaf::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V2CRleCertDirectBranchless => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v2c_rlecert_direct_branchless::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V2DDirectZeroMemset => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v2d_direct_zeromemset::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V3APacked16ChunkLongS16 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v3a_packed16_chunklong::<16384>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V3BPacked32ChunkLongS16 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v3_packed32::<16384, false>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V3CPacked32ChunkLongS8 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v3_packed32::<8192, false>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
        CycleWalkMode::V3DPacked32Dual2S16 => {
            if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena)
            {
                super::rle_cert::spell_v3_packed32::<16384, true>(
                    &cyc[..clen],
                    per,
                    spelling,
                    inline,
                    n,
                    arena,
                    out,
                    kernels,
                )
            } else {
                Err(PhaseBErr::CorruptLen)
            }
        }
    };

    match res {
        Ok(c) => {
            arena.telemetry.blocks_cycle += 1;
            Ok(c)
        }
        Err(PhaseBErr::Rle(e)) => Err(e),
        Err(PhaseBErr::CorruptLen) => fallback_emit_rle_crc(
            edges, extra, spelling, inline, lens, packed, n, mark, bits, arena, out, kernels,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_census(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    census: &mut super::rle_cert::RleCertCensus,
) {
    let wide = !extra.is_empty();
    let m = edges.len() as u32;
    if !fits(wide, inline.len(), m, bits, 32) {
        return;
    }
    if let Some((cyc, clen, per)) = phase_a_chase::<12, 32, true>(edges, mark, bits, arena) {
        super::rle_cert::measure_block_census(
            &cyc[..clen],
            per,
            spelling,
            inline,
            n,
            arena,
            census,
        );
    }
}
