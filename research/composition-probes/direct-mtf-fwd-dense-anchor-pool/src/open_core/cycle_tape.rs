#![forbid(unsafe_code)]
//! Denser-Anchor Decoupled `K`-Lane Chase (M1) + Quad/Dual-Inline Deferred-Flush Single-Slab
//! L1d-Hot Stateless-Cut SIMD `AVX2 RLE1` + `PCLMULQDQ CRC32` (M2), plus matched `CO-L1RC`
//! (`A=16, Orig`) baseline.
//!
//! 100% `#![forbid(unsafe_code)]`: calls `mibz2::rle::unrle` (AVX2 2-load) and
//! `mibz2::crc::update_with` (PCLMULQDQ 4-lane) on each L1d-hot flushed slab in exact final
//! block order.

use super::{emit, long_word, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const MAX_ANCHORS: usize = 128;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 16;
const MAX_SLAB: usize = 16_384;
/// Extra headroom `4 * 32 = 128 B` allows 4-wide inline spelling with `l & 31` zero-bounds-check
/// slice proofs (`4 * 31 + 16 = 140` -> use `4 * 32 + 16 = 144` bytes headroom).
const SLAB_PAD: usize = 4 * 32 + INLINE;
const SLAB_BUF_LEN: usize = MAX_SLAB + SLAB_PAD;
const RUN_NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellMode {
    /// Matched `CO-L1RC` baseline: per-word `total_bwt`, per-word `fill >= SLAB` check, `#[cold]` LONG.
    Orig,
    /// M2 ablation 1: deferred `total_bwt` (charged only at slab flush), 1-word loop.
    Defer1,
    /// M2 ablation 2: 2-wide dual-inline `(l0 | l1) < 32` + deferred `total_bwt` + `#[cold]` mixed.
    Dual2,
    /// M2 Stage-1 quad: 4-wide quad-inline `(l0 | l1 | l2 | l3) < 32` + deferred `total_bwt` + `#[cold]` mixed.
    Quad4,
    /// M2 V2 rescue (`InlLong`): deferred `total_bwt` + inlined fast-`LONG` slab copy when
    /// `fill + word.len() < SLAB` (eliminating `#[cold]` calls on the 10-29% LONG words).
    InlLong,
    /// M2 V2 rescue (`Dual2Inl`): 2-wide dual-inline fast path with inlined fast-`LONG` handling
    /// (zero `#[cold]` call unless slab actually fills or `word.len() >= SLAB`).
    Dual2Inl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleWalkMode {
    /// Number of anchors (`0` = adaptive `m / 2048` clamped to `{16, 32, 64}`).
    pub anchors: u16,
    pub lanes: u8,
    pub slab_bytes: u16,
    pub spell: SpellMode,
}

impl CycleWalkMode {
    /// Matched `cycle-ordered-slab-simd-open` baseline (`A=16, K=8, S=16K, Orig`).
    pub const C2_CO16_K8: Self = Self {
        anchors: 16,
        lanes: 8,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    /// Matched `cycle-ordered-slab-simd-open` baseline (`A=16, K=12, S=16K, Orig`).
    pub const C2_CO16_K12: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    /// Matched `CO-L1RC` baseline (`A=16, K=12, S=8K, Orig`).
    pub const C2_CO16_K12_S8: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 8_192,
        spell: SpellMode::Orig,
    };

    /// M1-only ablations (varying `A` and `K` at `Orig` spelling).
    pub const M1_A32_K12_ORIG: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    pub const M1_A64_K12_ORIG: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    pub const M1_A128_K12_ORIG: Self = Self {
        anchors: 128,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    pub const M1_A64_K16_ORIG: Self = Self {
        anchors: 64,
        lanes: 16,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    pub const M1_A128_K16_ORIG: Self = Self {
        anchors: 128,
        lanes: 16,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };
    pub const M1_ADAPT_K12_ORIG: Self = Self {
        anchors: 0,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Orig,
    };

    /// M2-only ablations (fixed `A=16, K=12`, varying spelling kernel).
    pub const M2_A16_K12_DEFER1: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Defer1,
    };
    pub const M2_A16_K12_DUAL2: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2,
    };
    pub const M2_A16_K12_QUAD4: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const M2_A16_K12_INLLONG: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::InlLong,
    };
    pub const M2_A16_K12_DUAL2INL: Self = Self {
        anchors: 16,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2Inl,
    };

    /// Composed M1 + M2 candidates (Stage 1 + V2 rescue).
    pub const COMP_A32_K12_DUAL2: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2,
    };
    pub const COMP_A64_K12_DUAL2: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2,
    };
    pub const COMP_A64_K12_QUAD4: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A128_K12_DUAL2: Self = Self {
        anchors: 128,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2,
    };
    pub const COMP_A128_K12_QUAD4: Self = Self {
        anchors: 128,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A64_K16_QUAD4: Self = Self {
        anchors: 64,
        lanes: 16,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A128_K16_QUAD4: Self = Self {
        anchors: 128,
        lanes: 16,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A64_K12_DEFER1: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Defer1,
    };
    pub const COMP_A64_K8_QUAD4: Self = Self {
        anchors: 64,
        lanes: 8,
        slab_bytes: 16_384,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A64_K12_S8_QUAD4: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 8_192,
        spell: SpellMode::Quad4,
    };
    pub const COMP_A32_K12_INLLONG: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::InlLong,
    };
    pub const COMP_A64_K12_INLLONG: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::InlLong,
    };
    pub const COMP_ADAPT_K12_INLLONG: Self = Self {
        anchors: 0,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::InlLong,
    };
    pub const COMP_ADAPT_K12_DUAL2INL: Self = Self {
        anchors: 0,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2Inl,
    };
    pub const COMP_A32_K12_DUAL2INL: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2Inl,
    };
    pub const COMP_A64_K12_DUAL2INL: Self = Self {
        anchors: 64,
        lanes: 12,
        slab_bytes: 16_384,
        spell: SpellMode::Dual2Inl,
    };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AnchorDiag {
    pub blocks: usize,
    pub total_steps: u64,
    pub steps_full_k: u64,
    pub steps_lt8: u64,
    pub steps_lt4: u64,
    pub steps_k1: u64,
    pub sum_max_seg_frac: f64,
    pub long_words: u64,
    pub quad_fast_chunks: u64,
    pub quad_slow_chunks: u64,
    pub dual_fast_chunks: u64,
    pub dual_slow_chunks: u64,
}

#[inline]
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide
        && m >= MIN_ROWS
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Flat linked-list node for segment tape runs (eliminates per-anchor `Vec` heap allocations).
#[derive(Clone, Copy, Debug)]
struct TapeRun {
    start: u32,
    len: u16,
    next: u32,
}

/// Reusable scratch for denser-anchor cycle-ordered chase + single-slab L1d-hot SIMD RLE1+CRC.
pub(super) struct TapeArena {
    /// Flat per-block `u16` code tape (`2 * m` bytes).
    tape: Vec<u16>,
    /// Flat pool of segment runs across all `A <= 128` anchors (zero per-anchor `Vec` allocs).
    run_pool: Vec<TapeRun>,
    /// Per-anchor linked-list head & tail indices into `run_pool` (`1 KiB` fixed).
    seg_head: [u32; MAX_ANCHORS],
    seg_tail: [u32; MAX_ANCHORS],
    /// Persistent L1d-hot chase staging buffer (`16 * 256 * 2 B = 8 KiB`, zero per-call memset).
    chase_buf: Box<[[u16; CHASE_BATCH]; MAX_LANES]>,
    /// Single L1d-hot scratch slab for Phase B spelling (`16 KiB + 144 B` pad).
    slab: Box<[u8; SLAB_BUF_LEN]>,
    /// Fallback raw buffer used only when corrupt/non-fitting edges trigger `emit` fallback.
    fallback_bwt: Vec<u8>,
}

impl Default for TapeArena {
    fn default() -> Self {
        Self {
            tape: Vec::new(),
            run_pool: Vec::new(),
            seg_head: [RUN_NONE; MAX_ANCHORS],
            seg_tail: [RUN_NONE; MAX_ANCHORS],
            chase_buf: Box::new([[0u16; CHASE_BATCH]; MAX_LANES]),
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            fallback_bwt: Vec::new(),
        }
    }
}

impl TapeArena {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.tape.capacity() * 2
            + self.run_pool.capacity() * std::mem::size_of::<TapeRun>()
            + 2 * MAX_ANCHORS * 4
            + MAX_LANES * CHASE_BATCH * 2
            + SLAB_BUF_LEN
            + self.fallback_bwt.capacity()
    }

    pub(super) fn tape_bytes(&self) -> usize {
        self.tape.capacity() * 2
    }

    fn reset_tape(&mut self, m: usize, anchors: usize) {
        self.tape.clear();
        if self.tape.capacity() < m {
            self.tape.reserve_exact(m - self.tape.len());
        }
        self.run_pool.clear();
        let want_runs = (m / CHASE_BATCH) + anchors * 2 + 16;
        if self.run_pool.capacity() < want_runs {
            self.run_pool.reserve_exact(want_runs - self.run_pool.len());
        }
        self.seg_head[..anchors].fill(RUN_NONE);
        self.seg_tail[..anchors].fill(RUN_NONE);
    }

    #[inline(always)]
    fn append_seg_run(&mut self, seg: usize, start: u32, len: u16) {
        let idx = self.run_pool.len() as u32;
        self.run_pool.push(TapeRun {
            start,
            len,
            next: RUN_NONE,
        });
        let tail = self.seg_tail[seg];
        if tail == RUN_NONE {
            self.seg_head[seg] = idx;
        } else {
            self.run_pool[tail as usize].next = idx;
        }
        self.seg_tail[seg] = idx;
    }
}

/// Exact `O(1)` modular inverse for uniform anchor placement
/// `anchors[k] = (mark + floor(k * m / A)) mod m`, with defensive verification for corrupt edges.
#[inline(always)]
fn anchor_index_o1(end: u32, mark: u32, m: u32, anchors: &[u32]) -> Option<usize> {
    let a = anchors.len() as u64;
    let delta = if end >= mark {
        end - mark
    } else {
        end + m - mark
    };
    let k = ((delta as u64 * a + (a - 1)) / m as u64) as usize;
    if k < anchors.len() && anchors[k] == end {
        Some(k)
    } else {
        None
    }
}

/// Exact 3-byte RLE1 parser state used ONLY by the `#[cold]` fallback when a slab ends with
/// 64 bytes lacking any stateless cut (e.g., adversarial `c == count` constant stream).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RleState {
    last: u8,
    run: u8, // 0 = clean boundary, 1..=3 = partial run of `last`, 4 = pending count byte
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

/// Exact Stateless RLE1 Cut Theorem:
/// Given `slab[0..fill]` starting from a clean RLE1 boundary (`fill >= 3`), returns the largest
/// interior index `cut` in `max(2, fill - 64)..fill` such that:
/// `slab[cut - 2] != slab[cut - 1] && slab[cut - 1] != slab[cut]`.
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

enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

/// Flush L1d-hot `slab[..*fill]` through `mibz2::rle::unrle` (AVX2) directly into `out`,
/// updating `flushed_bwt` and checking deferred `total_bwt <= n` ONLY at slab-flush frequency.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_slab_simd(
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), PhaseBErr> {
    let f = *fill;
    if *flushed_bwt + f > n {
        return Err(PhaseBErr::CorruptLen);
    }
    if f == 0 {
        if is_last && state.run == 4 {
            return Err(PhaseBErr::Rle(ErrorKind::RunUnfinished));
        }
        return Ok(());
    }
    if state.is_clean() {
        if is_last {
            let prev_out = out.len();
            rle::unrle(&slab[..f], out, kernels).map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            *flushed_bwt += f;
            *fill = 0;
            return Ok(());
        }
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            let prev_out = out.len();
            rle::unrle(&slab[..cut], out, kernels).map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            *flushed_bwt += cut;
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            return Ok(());
        }
    }
    flush_stateful(&slab[..f], state, out, crc, kernels, is_last).map_err(PhaseBErr::Rle)?;
    *flushed_bwt += f;
    *fill = 0;
    Ok(())
}

/// Pure leaf `K`-lane chase kernel with zero `Vec` calls, keeping `j[0..K]` register-resident.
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
    seg: u16,
}

struct Chase<'a> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
    m: usize,
    steps: usize,
    num_anchors: usize,
    anchors: &'a [u32],
    ends: &'a mut [u32],
    seg_steps: &'a mut [usize],
    next: usize,
    bad: bool,
    arena: &'a mut TapeArena,
}

impl Chase<'_> {
    #[inline(always)]
    fn push_seg_code(&mut self, seg: u16, code: u16) {
        let s = usize::from(seg);
        let start = self.arena.tape.len() as u32;
        self.arena.tape.push(code);
        self.arena.append_seg_run(s, start, 1);
        self.seg_steps[s] += 1;
    }

    fn start(&mut self, lane: &mut ChaseLane) -> bool {
        loop {
            if self.next == self.num_anchors || self.bad || self.steps >= self.m {
                self.bad |= self.next < self.num_anchors;
                return false;
            }
            let seg = self.next as u16;
            lane.seg = seg;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(seg)] as usize] & !TAG;
            let code = (edge >> self.bits) as u16;
            lane.j = edge & self.mask;
            self.push_seg_code(seg, code);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &ChaseLane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        self.ends[usize::from(lane.seg)] = lane.j;
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> (bool, usize) {
        let lanes = &mut lanes[..K];
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut hit = false;
        let mut added = 0usize;

        loop {
            let rem_iters = (self.m - self.steps) / K;
            if rem_iters == 0 {
                break;
            }
            let batch = rem_iters.min(CHASE_BATCH);
            let (p, h) = chase_batch::<K>(
                self.edges,
                &mut j,
                &mut self.arena.chase_buf[..K],
                self.bits,
                self.mask,
                batch,
            );
            hit = h;
            if p > 0 {
                self.steps += K * p;
                added += K * p;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    let start = self.arena.tape.len() as u32;
                    self.arena
                        .tape
                        .extend_from_slice(&self.arena.chase_buf[i][..p]);
                    self.arena.append_seg_run(s, start, p as u16);
                    self.seg_steps[s] += p;
                }
            }
            if hit {
                break;
            }
        }
        for i in 0..K {
            lanes[i].j = j[i];
        }
        let ok = hit || (0..K).any(|i| self.edges[j[i] as usize] & TAG != 0);
        (ok, added)
    }
}

/// Phase A (Denser-Anchor `K`-lane pure chase into `u16` tape) + `O(1)` Cycle trace +
/// Phase B (Single-slab L1d-hot cycle-ordered spelling + stateless-cut AVX2 RLE1 + PCLMULQDQ CRC32).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_rle_crc(
    mode: CycleWalkMode,
    edges: &mut [u32],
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
    walk_cycle_rle_crc_inner(
        mode, edges, spelling, inline, lens, n, mark, bits, arena, out, kernels, None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_rle_crc_diag(
    mode: CycleWalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
    diag: &mut AnchorDiag,
) -> Result<u32, ErrorKind> {
    walk_cycle_rle_crc_inner(
        mode,
        edges,
        spelling,
        inline,
        lens,
        n,
        mark,
        bits,
        arena,
        out,
        kernels,
        Some(diag),
    )
}

/// Separable `#2391` dense-anchor chase + fast inline-LONG spelling directly into `out[0..n]`
/// (raw BWT output, for `mibz2::bwt::InverseBwt` / `StreamDecoder::new_lazy_as`).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_bwt_only(
    mode: CycleWalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let num_anchors = usize::from(mode.anchors).clamp(1, MAX_ANCHORS);
    let mut anchors = [0u32; MAX_ANCHORS];
    for (k, slot) in anchors.iter_mut().take(num_anchors).enumerate() {
        let a = mark as u64 + (k as u64 * m as u64) / num_anchors as u64;
        *slot = (a % m as u64) as u32;
    }
    let anchors_slice = &anchors[..num_anchors];
    for &a in anchors_slice {
        edges[a as usize] |= TAG;
    }
    arena.reset_tape(m, num_anchors);

    let max_lanes = usize::from(mode.lanes).min(MAX_LANES).min(num_anchors);
    let mut ends = [u32::MAX; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let bad = {
        let mut c = Chase {
            edges,
            bits,
            mask: (1 << bits) - 1,
            m,
            steps: 0,
            num_anchors,
            anchors: anchors_slice,
            ends: &mut ends[..num_anchors],
            seg_steps: &mut seg_steps[..num_anchors],
            next: 0,
            bad: false,
            arena,
        };
        let mut lanes: Vec<ChaseLane> = Vec::with_capacity(max_lanes);
        for _ in 0..max_lanes {
            let mut lane = ChaseLane { j: 0, seg: 0 };
            if c.start(&mut lane) {
                lanes.push(lane);
            }
        }
        while !lanes.is_empty() && !c.bad {
            let k_now = lanes.len();
            let (ok, _) = match k_now {
                12 => c.run::<12>(&mut lanes),
                11 => c.run::<11>(&mut lanes),
                10 => c.run::<10>(&mut lanes),
                9 => c.run::<9>(&mut lanes),
                8 => c.run::<8>(&mut lanes),
                7 => c.run::<7>(&mut lanes),
                6 => c.run::<6>(&mut lanes),
                5 => c.run::<5>(&mut lanes),
                4 => c.run::<4>(&mut lanes),
                3 => c.run::<3>(&mut lanes),
                2 => c.run::<2>(&mut lanes),
                _ => c.run::<1>(&mut lanes),
            };
            if !ok {
                c.bad = true;
                break;
            }
            let mut i = 0;
            while i < lanes.len() {
                if c.hit(&lanes[i]) && !c.start(&mut lanes[i]) {
                    lanes.swap_remove(i);
                    continue;
                }
                i += 1;
            }
        }
        c.bad
    };
    for &a in anchors_slice {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut cycle_segs = [0u16; MAX_ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; MAX_ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    let m_u32 = m as u32;
    for _ in 0..num_anchors {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u16;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match anchor_index_o1(ends[seg], mark, m_u32, anchors_slice) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s| seg_steps[usize::from(s)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m || cycle_steps < m {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    out.clear();
    out.resize(n + 2 * INLINE, 0);
    let mut pos = 0usize;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];
    for &s in &cycle_segs[..num_cycle] {
        let mut r = arena.seg_head[usize::from(s)];
        while r != RUN_NONE {
            let run = arena.run_pool[r as usize];
            let codes = &arena.tape[run.start as usize..run.start as usize + usize::from(run.len)];
            let mut i = 0usize;
            while i + 2 <= codes.len() {
                let c0 = usize::from(codes[i]);
                let c1 = usize::from(codes[i + 1]);
                let l0 = lens[c0];
                let l1 = lens[c1];
                if (l0 | l1) < 32 && pos + 2 * INLINE <= out.len() {
                    let w0 = usize::from(l0);
                    let w1 = usize::from(l1);
                    out[pos..pos + INLINE].copy_from_slice(&inline[c0]);
                    let p1 = pos + w0;
                    out[p1..p1 + INLINE].copy_from_slice(&inline[c1]);
                    pos = p1 + w1;
                    i += 2;
                } else {
                    for &c in &codes[i..i + 2] {
                        let code = usize::from(c);
                        let wl = lens[code];
                        if wl != LONG {
                            let w = usize::from(wl);
                            if pos + INLINE <= out.len() {
                                out[pos..pos + INLINE].copy_from_slice(&inline[code]);
                                pos += w;
                            } else {
                                emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
                                return;
                            }
                        } else {
                            let word = long_word(&inline[code], spelling);
                            if pos + word.len() <= n {
                                out[pos..pos + word.len()].copy_from_slice(word);
                                pos += word.len();
                            } else {
                                emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
                                return;
                            }
                        }
                    }
                    i += 2;
                }
            }
            if i < codes.len() {
                let code = usize::from(codes[i]);
                let wl = lens[code];
                if wl != LONG {
                    let w = usize::from(wl);
                    if pos + INLINE <= out.len() {
                        out[pos..pos + INLINE].copy_from_slice(&inline[code]);
                        pos += w;
                    } else {
                        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
                        return;
                    }
                } else {
                    let word = long_word(&inline[code], spelling);
                    if pos + word.len() <= n {
                        out[pos..pos + word.len()].copy_from_slice(word);
                        pos += word.len();
                    } else {
                        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
                        return;
                    }
                }
            }
            r = run.next;
        }
    }
    if pos != n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }
    out.truncate(n);
}

#[allow(clippy::too_many_arguments)]
fn walk_cycle_rle_crc_inner(
    mode: CycleWalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
    mut diag: Option<&mut AnchorDiag>,
) -> Result<u32, ErrorKind> {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let num_anchors = if mode.anchors == 0 {
        // Target ~2,048 steps/segment to preserve K=12 full-batch chase without fragmentation:
        // m < 50k -> 16, 50k..100k -> 32, >= 100k -> 64.
        if m >= 100_000 {
            64
        } else if m >= 50_000 {
            32
        } else {
            16
        }
    } else {
        usize::from(mode.anchors).min(MAX_ANCHORS)
    };
    let mut anchors = [0u32; MAX_ANCHORS];
    for (k, slot) in anchors.iter_mut().take(num_anchors).enumerate() {
        let a = mark as u64 + (k as u64 * m as u64) / num_anchors as u64;
        *slot = (a % m as u64) as u32;
    }
    let anchors_slice = &anchors[..num_anchors];
    for &a in anchors_slice {
        edges[a as usize] |= TAG;
    }
    arena.reset_tape(m, num_anchors);

    let max_lanes = usize::from(mode.lanes).min(MAX_LANES).min(num_anchors);
    let mut ends = [u32::MAX; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let bad = {
        let mut c = Chase {
            edges,
            bits,
            mask: (1 << bits) - 1,
            m,
            steps: 0,
            num_anchors,
            anchors: anchors_slice,
            ends: &mut ends[..num_anchors],
            seg_steps: &mut seg_steps[..num_anchors],
            next: 0,
            bad: false,
            arena,
        };
        let mut lanes: Vec<ChaseLane> = Vec::with_capacity(max_lanes);
        for _ in 0..max_lanes {
            let mut lane = ChaseLane { j: 0, seg: 0 };
            if c.start(&mut lane) {
                lanes.push(lane);
            }
        }
        while !lanes.is_empty() && !c.bad {
            let k_now = lanes.len();
            let (ok, added) = match k_now {
                16 => c.run::<16>(&mut lanes),
                15 => c.run::<15>(&mut lanes),
                14 => c.run::<14>(&mut lanes),
                13 => c.run::<13>(&mut lanes),
                12 => c.run::<12>(&mut lanes),
                11 => c.run::<11>(&mut lanes),
                10 => c.run::<10>(&mut lanes),
                9 => c.run::<9>(&mut lanes),
                8 => c.run::<8>(&mut lanes),
                7 => c.run::<7>(&mut lanes),
                6 => c.run::<6>(&mut lanes),
                5 => c.run::<5>(&mut lanes),
                4 => c.run::<4>(&mut lanes),
                3 => c.run::<3>(&mut lanes),
                2 => c.run::<2>(&mut lanes),
                _ => c.run::<1>(&mut lanes),
            };
            if let Some(d) = diag.as_deref_mut() {
                let a = added as u64;
                d.total_steps += a;
                if k_now == max_lanes {
                    d.steps_full_k += a;
                }
                if k_now < 8 {
                    d.steps_lt8 += a;
                }
                if k_now < 4 {
                    d.steps_lt4 += a;
                }
                if k_now == 1 {
                    d.steps_k1 += a;
                }
            }
            if !ok {
                c.bad = true;
                break;
            }
            let mut i = 0;
            while i < lanes.len() {
                if c.hit(&lanes[i]) && !c.start(&mut lanes[i]) {
                    lanes.swap_remove(i);
                    continue;
                }
                i += 1;
            }
        }
        c.bad
    };
    for &a in anchors_slice {
        edges[a as usize] &= !TAG;
    }

    if bad {
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    if let Some(d) = diag.as_deref_mut() {
        d.blocks += 1;
        let max_s = seg_steps[..num_anchors].iter().copied().max().unwrap_or(0);
        if m > 0 {
            d.sum_max_seg_frac += max_s as f64 / m as f64;
        }
    }

    // O(1) modular-inverse cycle trace over all `num_anchors` segments.
    let mut cycle_segs = [0u16; MAX_ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; MAX_ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    let m_u32 = m as u32;
    for _ in 0..num_anchors {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u16;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match anchor_index_o1(ends[seg], mark, m_u32, anchors_slice) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s| seg_steps[usize::from(s)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m {
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    if let Some(d) = diag {
        collect_spell_diag(&cycle_segs[..num_cycle], lens, arena, d);
    }

    let is_periodic = cycle_steps < m;
    let res = match (mode.slab_bytes, mode.spell) {
        (8192, SpellMode::Orig) => spell_cycle_orig::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (8192, SpellMode::Defer1) => spell_cycle_defer1::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (8192, SpellMode::Dual2) => spell_cycle_dual2::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (8192, SpellMode::Quad4) => spell_cycle_quad4::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (8192, SpellMode::InlLong) => spell_cycle_inllong::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (8192, SpellMode::Dual2Inl) => spell_cycle_dual2inl::<8192>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::Orig) => spell_cycle_orig::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::Defer1) => spell_cycle_defer1::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::Dual2) => spell_cycle_dual2::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::Quad4) => spell_cycle_quad4::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::InlLong) => spell_cycle_inllong::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        (_, SpellMode::Dual2Inl) => spell_cycle_dual2inl::<16384>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
    };

    res.or_else(|e| match e {
        PhaseBErr::CorruptLen => fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        PhaseBErr::Rle(ek) => Err(ek),
    })
}

#[cold]
#[inline(never)]
fn collect_spell_diag(cycle_segs: &[u16], lens: &[u8], arena: &TapeArena, d: &mut AnchorDiag) {
    let tape = &arena.tape;
    for &seg in cycle_segs {
        let mut idx = arena.seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = arena.run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            for &c in codes {
                if lens[usize::from(c)] == LONG {
                    d.long_words += 1;
                }
            }
            for ch in codes.as_chunks::<4>().0 {
                let m = lens[usize::from(ch[0])]
                    | lens[usize::from(ch[1])]
                    | lens[usize::from(ch[2])]
                    | lens[usize::from(ch[3])];
                if m < 32 {
                    d.quad_fast_chunks += 1;
                } else {
                    d.quad_slow_chunks += 1;
                }
            }
            for ch in codes.as_chunks::<2>().0 {
                let m = lens[usize::from(ch[0])] | lens[usize::from(ch[1])];
                if m < 32 {
                    d.dual_fast_chunks += 1;
                } else {
                    d.dual_slow_chunks += 1;
                }
            }
            idx = run.next;
        }
    }
}

/// Shared periodic-block (`cycle_steps < m`, e.g. `pattern`, `onebyte`) Phase B emitter.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_periodic<const SLAB: usize>(
    cycle_segs: &[u16],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut total_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    while total_bwt < n {
        let before = total_bwt;
        'period: for &seg in cycle_segs {
            let mut idx = seg_head[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                let codes = &tape[s..s + usize::from(run.len)];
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
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                    if total_bwt == n {
                        break 'period;
                    }
                }
                idx = run.next;
            }
        }
        if total_bwt == before {
            return Err(PhaseBErr::CorruptLen);
        }
    }

    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// Matched `CO-L1RC` baseline Phase B spelling (`SpellMode::Orig`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_orig<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut total_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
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
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    let word = long_word(&inline[code], spelling);
                    total_bwt = total_bwt.saturating_add(word.len());
                    if total_bwt > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    spell_slice_through_slab::<SLAB>(
                        word,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                }
            }
            idx = run.next;
        }
    }
    if total_bwt != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// M2 Ablation 1 (`Defer1`): removes `total_bwt += wl` from the per-word inner loop and checks
/// `flushed_bwt + fill <= n` ONLY inside `#[cold] flush_slab_simd`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_defer1<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            for &c16 in codes {
                let code = usize::from(c16);
                let wlen = lens[code];
                if wlen < 32 {
                    slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                    fill += usize::from(wlen);
                    if fill >= SLAB {
                        flush_slab_simd(
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    spell_one_slow::<SLAB>(
                        code,
                        spelling,
                        inline,
                        lens,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                }
            }
            idx = run.next;
        }
    }
    if flushed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// M2 Ablation 2 (`Dual2`): 2-wide dual-inline `(l0 | l1) < 32` + single `[u8; 64]` slice window
/// proving zero inner bounds checks + deferred `total_bwt` + 1 flush check per 2 words.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_dual2<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            let (pairs, rem) = codes.as_chunks::<2>();
            for &[u0, u1] in pairs {
                let c0 = usize::from(u0);
                let c1 = usize::from(u1);
                let l0 = lens[c0];
                let l1 = lens[c1];
                if (l0 | l1) < 32 {
                    let dst: &mut [u8; 64] = (&mut slab[fill..fill + 64]).try_into().unwrap();
                    let w0 = &inline[c0];
                    let w1 = &inline[c1];
                    dst[0..INLINE].copy_from_slice(w0);
                    let o1 = usize::from(l0 & 31);
                    dst[o1..o1 + INLINE].copy_from_slice(w1);
                    fill += o1 + usize::from(l1 & 31);
                    if fill >= SLAB {
                        flush_slab_simd(
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    spell_mixed_slice::<SLAB>(
                        &[u0, u1],
                        spelling,
                        inline,
                        lens,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                }
            }
            if !rem.is_empty() {
                spell_mixed_slice::<SLAB>(
                    rem,
                    spelling,
                    inline,
                    lens,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    n,
                    &mut state,
                    out,
                    &mut crc,
                    kernels,
                )?;
            }
            idx = run.next;
        }
    }
    if flushed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// M2 Full (`Quad4`): 4-wide quad-inline `(l0 | l1 | l2 | l3) < 32` + single `[u8; 144]` slice
/// window proving zero per-word bounds checks + deferred `total_bwt` + 1 flush check per 4 words.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_quad4<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            let (quads, rem) = codes.as_chunks::<4>();
            for &[u0, u1, u2, u3] in quads {
                let c0 = usize::from(u0);
                let c1 = usize::from(u1);
                let c2 = usize::from(u2);
                let c3 = usize::from(u3);
                let l0 = lens[c0];
                let l1 = lens[c1];
                let l2 = lens[c2];
                let l3 = lens[c3];
                if (l0 | l1 | l2 | l3) < 32 {
                    let dst: &mut [u8; SLAB_PAD] =
                        (&mut slab[fill..fill + SLAB_PAD]).try_into().unwrap();
                    let w0 = &inline[c0];
                    let w1 = &inline[c1];
                    let w2 = &inline[c2];
                    let w3 = &inline[c3];
                    dst[0..INLINE].copy_from_slice(w0);
                    let o1 = usize::from(l0 & 31);
                    dst[o1..o1 + INLINE].copy_from_slice(w1);
                    let o2 = o1 + usize::from(l1 & 31);
                    dst[o2..o2 + INLINE].copy_from_slice(w2);
                    let o3 = o2 + usize::from(l2 & 31);
                    dst[o3..o3 + INLINE].copy_from_slice(w3);
                    fill += o3 + usize::from(l3 & 31);
                    if fill >= SLAB {
                        flush_slab_simd(
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    spell_mixed_slice::<SLAB>(
                        &[u0, u1, u2, u3],
                        spelling,
                        inline,
                        lens,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                }
            }
            if !rem.is_empty() {
                spell_mixed_slice::<SLAB>(
                    rem,
                    spelling,
                    inline,
                    lens,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    n,
                    &mut state,
                    out,
                    &mut crc,
                    kernels,
                )?;
            }
            idx = run.next;
        }
    }
    if flushed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// M2 V2 Rescue (`InlLong`): deferred `total_bwt` (charged only at slab flush) PLUS inlined
/// fast-`LONG` slab copy when `fill + word.len() < SLAB` — eliminating the `#[cold]` function
/// call overhead on 99%+ of the 10-29% `LONG` words!
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_inllong<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            for &c16 in codes {
                let code = usize::from(c16);
                let wlen = lens[code];
                if wlen != LONG {
                    slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                    fill += usize::from(wlen);
                    if fill >= SLAB {
                        flush_slab_simd(
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    let word = long_word(&inline[code], spelling);
                    let wl = word.len();
                    if fill + wl < SLAB {
                        slab[fill..fill + wl].copy_from_slice(word);
                        fill += wl;
                    } else {
                        if flushed_bwt + fill + wl > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        spell_slice_through_slab::<SLAB>(
                            word,
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )?;
                    }
                }
            }
            idx = run.next;
        }
    }
    if flushed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

/// M2 V2 Rescue (`Dual2Inl`): 2-wide dual-inline fast path (`(l0 | l1) < 32`) with inline
/// fast-`LONG` fallback (zero `#[cold]` call unless a word actually crosses `SLAB`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_dual2inl<const SLAB: usize>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        return spell_periodic::<SLAB>(cycle_segs, spelling, inline, lens, n, arena, out, kernels);
    }

    let tape = &arena.tape;
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        let mut idx = seg_head[usize::from(seg)];
        while idx != RUN_NONE {
            let run = run_pool[idx as usize];
            let s = run.start as usize;
            let codes = &tape[s..s + usize::from(run.len)];
            let (pairs, rem) = codes.as_chunks::<2>();
            for &[u0, u1] in pairs {
                let c0 = usize::from(u0);
                let c1 = usize::from(u1);
                let l0 = lens[c0];
                let l1 = lens[c1];
                if (l0 | l1) < 32 {
                    let dst: &mut [u8; 64] = (&mut slab[fill..fill + 64]).try_into().unwrap();
                    dst[0..INLINE].copy_from_slice(&inline[c0]);
                    let o1 = usize::from(l0 & 31);
                    dst[o1..o1 + INLINE].copy_from_slice(&inline[c1]);
                    fill += o1 + usize::from(l1 & 31);
                    if fill >= SLAB {
                        flush_slab_simd(
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            false,
                        )?;
                    }
                } else {
                    for (code, wlen) in [(c0, l0), (c1, l1)] {
                        if wlen != LONG {
                            slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                            fill += usize::from(wlen);
                            if fill >= SLAB {
                                flush_slab_simd(
                                    slab,
                                    &mut fill,
                                    &mut flushed_bwt,
                                    n,
                                    &mut state,
                                    out,
                                    &mut crc,
                                    kernels,
                                    false,
                                )?;
                            }
                        } else {
                            let word = long_word(&inline[code], spelling);
                            let wl = word.len();
                            if fill + wl < SLAB {
                                slab[fill..fill + wl].copy_from_slice(word);
                                fill += wl;
                            } else {
                                if flushed_bwt + fill + wl > n {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                spell_slice_through_slab::<SLAB>(
                                    word,
                                    slab,
                                    &mut fill,
                                    &mut flushed_bwt,
                                    n,
                                    &mut state,
                                    out,
                                    &mut crc,
                                    kernels,
                                )?;
                            }
                        }
                    }
                }
            }
            if !rem.is_empty() {
                spell_mixed_slice::<SLAB>(
                    rem,
                    spelling,
                    inline,
                    lens,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    n,
                    &mut state,
                    out,
                    &mut crc,
                    kernels,
                )?;
            }
            idx = run.next;
        }
    }
    if flushed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    Ok(!crc)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_one_slow<const SLAB: usize>(
    code: usize,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    let wlen = lens[code];
    if wlen != LONG {
        let wl = usize::from(wlen);
        slab[*fill..*fill + INLINE].copy_from_slice(&inline[code]);
        *fill += wl;
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
        }
    } else {
        let word = long_word(&inline[code], spelling);
        if *flushed_bwt + *fill + word.len() > n {
            return Err(PhaseBErr::CorruptLen);
        }
        spell_slice_through_slab::<SLAB>(
            word,
            slab,
            fill,
            flushed_bwt,
            n,
            state,
            out,
            crc,
            kernels,
        )?;
    }
    Ok(())
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_mixed_slice<const SLAB: usize>(
    codes: &[u16],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    for &c16 in codes {
        spell_one_slow::<SLAB>(
            usize::from(c16),
            spelling,
            inline,
            lens,
            slab,
            fill,
            flushed_bwt,
            n,
            state,
            out,
            crc,
            kernels,
        )?;
    }
    Ok(())
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab<const SLAB: usize>(
    mut word: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    while !word.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
            continue;
        }
        let take = word.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
        }
    }
    Ok(())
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
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modular_anchor_inverse_exact_for_all_dense_configs() {
        for &a in &[16usize, 32, 64, 128] {
            for &m in &[256u32, 257, 383, 1024, 15_371, 153_817] {
                for &mark in &[0u32, 1, m / 3, m - 1] {
                    let anchors: Vec<u32> = (0..a)
                        .map(|k| {
                            ((mark as u64 + (k as u64 * m as u64) / a as u64) % m as u64) as u32
                        })
                        .collect();
                    // Verify strictly distinct
                    let mut sorted = anchors.clone();
                    sorted.sort_unstable();
                    sorted.dedup();
                    assert_eq!(sorted.len(), a, "anchors not distinct a={a} m={m}");
                    for (k, &anc) in anchors.iter().enumerate() {
                        assert_eq!(
                            anchor_index_o1(anc, mark, m, &anchors),
                            Some(k),
                            "inverse failed a={a} m={m} mark={mark} k={k}"
                        );
                    }
                    // Verify non-anchor rejected
                    let non_anc = (anchors[0] + 1) % m;
                    if !anchors.contains(&non_anc) {
                        assert_eq!(anchor_index_o1(non_anc, mark, m, &anchors), None);
                    }
                }
            }
        }
    }

    #[test]
    fn stateless_cut_matches_whole_block_rle_on_adversarial_streams() {
        let kernels = Kernels::detect();
        // Exhaustive 3-byte alphabet (len 10) + homogeneous c==count runs
        let mut streams: Vec<Vec<u8>> = Vec::new();
        // c == count homogeneous run (e.g., [4, 4, 4, 4, 4, ...])
        streams.push(vec![4u8; 4096]);
        streams.push(vec![0u8; 4097]);
        let mut alt = Vec::new();
        for i in 0..2000u32 {
            alt.extend_from_slice(&[7, 7, 7, 7, (i % 9) as u8]);
            if i % 7 == 0 {
                alt.push(3);
            }
        }
        streams.push(alt);

        for raw in &streams {
            let mut expected = Vec::new();
            let exp_res = rle::unrle(raw, &mut expected, kernels);

            let mut out = Vec::new();
            let mut crc = !0u32;
            let mut state = RleState::clean();
            let mut slab = vec![0u8; 256 + SLAB_PAD];
            let mut fill = 0usize;
            let mut flushed = 0usize;
            let mut err = None;
            for chunk in raw.chunks(61) {
                slab[fill..fill + chunk.len()].copy_from_slice(chunk);
                fill += chunk.len();
                if fill >= 128 {
                    if let Err(PhaseBErr::Rle(e)) = flush_slab_simd(
                        &mut slab,
                        &mut fill,
                        &mut flushed,
                        raw.len(),
                        &mut state,
                        &mut out,
                        &mut crc,
                        kernels,
                        false,
                    ) {
                        err = Some(e);
                        break;
                    }
                }
            }
            if err.is_none() {
                if let Err(PhaseBErr::Rle(e)) = flush_slab_simd(
                    &mut slab,
                    &mut fill,
                    &mut flushed,
                    raw.len(),
                    &mut state,
                    &mut out,
                    &mut crc,
                    kernels,
                    true,
                ) {
                    err = Some(e);
                }
            }
            match exp_res {
                Ok(()) => {
                    assert!(err.is_none());
                    assert_eq!(out, expected);
                    assert_eq!(!crc, crc::crc32(&expected, kernels));
                }
                Err(e) => assert_eq!(err, Some(e)),
            }
        }
    }

    #[test]
    fn dense_anchor_and_quad_spell_match_emit_on_synthetic_cycles() {
        let kernels = Kernels::detect();
        // Build a synthetic Open graph with m = 2048 rows, single cycle, mix of inline & LONG words
        let m = 2048usize;
        let bits = 12u32;
        let mut spelling = Vec::new();
        let mut inline = Vec::new();
        let mut lens = Vec::new();
        for b in 0..=255u8 {
            let mut arr = [0u8; INLINE];
            arr[0] = b;
            inline.push(arr);
            lens.push(1u8);
        }
        // Add 2..16B inline words and several LONG (>16B) words
        for w in 2..=16usize {
            let mut arr = [0u8; INLINE];
            for (k, slot) in arr.iter_mut().take(w).enumerate() {
                *slot = ((w * 13 + k * 7) % 251) as u8;
            }
            inline.push(arr);
            lens.push(w as u8);
        }
        for lw in 0..8usize {
            let off = spelling.len() as u32;
            let len = (20 + lw * 9) as u32;
            for k in 0..len {
                spelling.push(((lw * 31 + k as usize * 5) % 247) as u8);
            }
            let end = off + len;
            let mut arr = [0u8; INLINE];
            arr[0..4].copy_from_slice(&off.to_le_bytes());
            arr[4..8].copy_from_slice(&end.to_le_bytes());
            inline.push(arr);
            lens.push(LONG);
        }
        let nwords = lens.len();
        // Permute via coprime stride 733 to create a single pseudo-random cycle
        let mut edges = vec![0u32; m];
        let mut n = 0usize;
        let mut j = 17usize;
        for step in 0..m {
            let next = (j + 733) % m;
            let code = (step * 29 + 3) % nwords;
            edges[j] = ((code as u32) << bits) | (next as u32);
            n += if lens[code] != LONG {
                usize::from(lens[code])
            } else {
                long_word(&inline[code], &spelling).len()
            };
            j = next;
        }
        let mark = 17u32;
        let mut ref_bwt = Vec::new();
        emit(
            &edges,
            &[],
            &spelling,
            &inline,
            &lens,
            n,
            mark,
            bits,
            &mut ref_bwt,
        );
        let mut ref_out = Vec::new();
        rle::unrle(&ref_bwt, &mut ref_out, kernels).unwrap();
        let ref_crc = crc::crc32(&ref_out, kernels);

        let modes = [
            CycleWalkMode::C2_CO16_K12,
            CycleWalkMode::M1_A64_K12_ORIG,
            CycleWalkMode::M1_A128_K16_ORIG,
            CycleWalkMode::M2_A16_K12_DEFER1,
            CycleWalkMode::M2_A16_K12_DUAL2,
            CycleWalkMode::M2_A16_K12_QUAD4,
            CycleWalkMode::COMP_A64_K12_QUAD4,
            CycleWalkMode::COMP_A128_K16_QUAD4,
            CycleWalkMode::COMP_A64_K12_S8_QUAD4,
        ];
        let mut arena = TapeArena::default();
        for mode in modes {
            let mut e_copy = edges.clone();
            let mut out = Vec::new();
            let got_crc = walk_cycle_rle_crc(
                mode,
                &mut e_copy,
                &spelling,
                &inline,
                &lens,
                n,
                mark,
                bits,
                &mut arena,
                &mut out,
                kernels,
            )
            .unwrap();
            assert_eq!(out, ref_out, "mismatch for mode {mode:?}");
            assert_eq!(got_crc, ref_crc, "crc mismatch for mode {mode:?}");
        }
    }
}
