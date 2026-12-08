#![forbid(unsafe_code)]
//! Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase + Single-Slab L1d-Hot Stateless-Cut
//! SIMD `AVX2 RLE1` + `PCLMULQDQ CRC32` (`CO-L1RC`), plus a `D8Stitch` pure-MLP ablation control.
//!
//! 100% `#![forbid(unsafe_code)]`: calls `mibz2::rle::unrle` (AVX2 2-load) and
//! `mibz2::crc::update_with` (PCLMULQDQ 4-lane) on each L1d-hot flushed slab in exact final
//! block order.

use super::{emit, long_word, repeat, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const ANCHORS: usize = 16;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 12;
const MAX_SLAB: usize = 16_384;
const SLAB_BUF_LEN: usize = MAX_SLAB + 2 * INLINE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleWalkMode {
    /// Decoupled K=8 chase + interleaved 4 KiB slabs + stitch (Track A pure-MLP ablation).
    D8Stitch,
    /// Cycle-ordered K=4 chase + single 8 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK4S8,
    /// Cycle-ordered K=8 chase + single 4 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK8S4,
    /// Cycle-ordered K=8 chase + single 8 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK8S8,
    /// Cycle-ordered K=8 chase + single 16 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK8S16,
    /// Cycle-ordered K=12 chase + single 8 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK12S8,
    /// Cycle-ordered K=12 chase + single 16 KiB L1d-hot slab SIMD RLE1+CRC.
    CoK12S16,
}

impl CycleWalkMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::D8Stitch => "D8ST",
            Self::CoK4S8 => "CO4_S8",
            Self::CoK8S4 => "CO8_S4",
            Self::CoK8S8 => "CO8_S8",
            Self::CoK8S16 => "CO8_S16",
            Self::CoK12S8 => "CO12_S8",
            Self::CoK12S16 => "CO12_S16",
        }
    }

    #[inline]
    pub fn is_cycle_fused(self) -> bool {
        !matches!(self, Self::D8Stitch)
    }

    #[inline]
    pub fn lanes(self) -> usize {
        match self {
            Self::CoK4S8 => 4,
            Self::D8Stitch | Self::CoK8S4 | Self::CoK8S8 | Self::CoK8S16 => 8,
            Self::CoK12S8 | Self::CoK12S16 => 12,
        }
    }

    #[inline]
    pub fn slab_bytes(self) -> usize {
        match self {
            Self::D8Stitch | Self::CoK8S4 => 4096,
            Self::CoK4S8 | Self::CoK8S8 | Self::CoK12S8 => 8192,
            Self::CoK8S16 | Self::CoK12S16 => 16_384,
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

/// Reusable scratch for cycle-ordered code-tape chase + single-slab L1d-hot SIMD RLE1+CRC.
pub(super) struct TapeArena {
    /// Flat per-block `u16` code tape (`2 * m` bytes, L2-resident on Wikidata).
    tape: Vec<u16>,
    /// Per-segment list of `(start_in_tape, len)` slices in forward segment order.
    seg_runs: [Vec<(u32, u16)>; ANCHORS],
    /// Persistent L1d-hot chase staging buffer (`12 * 256 * 2 B = 6 KiB`, zero per-call memset).
    chase_buf: Box<[[u16; CHASE_BATCH]; MAX_LANES]>,
    /// Single L1d-hot scratch slab for Phase B spelling (`<= 16 KiB`).
    slab: Box<[u8; SLAB_BUF_LEN]>,
    /// Scratch for `D8Stitch` ablation only (4 KiB slabs, allocated lazily only if D8Stitch runs).
    #[allow(clippy::vec_box)]
    stitch_slabs: Vec<Box<[u8; 4096]>>,
    stitch_chunk_seg: Vec<u8>,
    stitch_tails: Vec<u8>,
    stitch_order: Vec<u16>,
    stitch_visited: Vec<bool>,
    /// Fallback raw buffer used only when corrupt/non-fitting edges trigger `emit` fallback.
    fallback_bwt: Vec<u8>,
    pub(super) census: super::rolling_tape::WalkCensus,
}

impl Default for TapeArena {
    fn default() -> Self {
        Self {
            tape: Vec::new(),
            seg_runs: std::array::from_fn(|_| Vec::new()),
            chase_buf: Box::new([[0u16; CHASE_BATCH]; MAX_LANES]),
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            stitch_slabs: Vec::new(),
            stitch_chunk_seg: Vec::new(),
            stitch_tails: Vec::new(),
            stitch_order: Vec::new(),
            stitch_visited: Vec::new(),
            fallback_bwt: Vec::new(),
            census: super::rolling_tape::WalkCensus::default(),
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
            + SLAB_BUF_LEN
            + self.stitch_slabs.len() * 4096
            + self.stitch_chunk_seg.capacity()
            + self.stitch_tails.capacity()
            + self.stitch_order.capacity() * 2
            + self.stitch_visited.capacity()
            + self.fallback_bwt.capacity()
    }

    pub(super) fn tape_bytes(&self) -> usize {
        self.tape.capacity() * 2
    }

    fn reset_tape(&mut self, m: usize) {
        self.tape.clear();
        if self.tape.capacity() < m {
            self.tape.reserve_exact(m - self.tape.len());
        }
        for v in &mut self.seg_runs {
            v.clear();
        }
    }

    fn reset_stitch(&mut self) {
        self.stitch_chunk_seg.clear();
        self.stitch_tails.clear();
        self.stitch_order.clear();
        self.stitch_visited.clear();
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
///
/// At such `cut`, `unrle(slab[0..fill]) == unrle(slab[0..cut]) ++ unrle(slab[cut..fill])`
/// identically, and `slab[cut..fill]` starts from a clean RLE1 boundary.
#[inline(always)]
fn find_stateless_cut(slab: &[u8]) -> Option<usize> {
    let fill = slab.len();
    if fill < 3 {
        return None;
    }
    let lo = fill.saturating_sub(64).max(2);
    let mut cut = fill - 1;
    // Fast path: 99%+ of non-constant slabs succeed on the very first check (`cut == fill - 1`).
    while cut >= lo {
        let mid = slab[cut - 1];
        if slab[cut - 2] != mid && mid != slab[cut] {
            return Some(cut);
        }
        cut -= 1;
    }
    None
}

/// `#[cold]` exact stateful RLE1 + CRC32 flusher for slabs without a trailing stateless cut
/// (e.g. adversarial `c == count` homogeneous runs). Restores `state.is_clean()` whenever a run
/// finishes at a slab boundary so fast-path AVX2 resumes on subsequent slabs.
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

/// Flush L1d-hot `slab[..*fill]` through `mibz2::rle::unrle` (AVX2) directly into `out`,
/// then immediately update `crc` via `mibz2::crc::update_with` (PCLMULQDQ) while newly written
/// bytes remain L1d/L2-hot.
///
/// Kept `#[cold] #[inline(never)]` so `spell_cycle_fused`'s hot word-copy loop stays
/// register-resident with zero inline spills (fires only once per `SLAB` bytes).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_slab_simd(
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

/// Phase A pure-chase state across `ANCHORS = 16` segments.
struct Chase<'a> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
    m: usize,
    steps: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    seg_steps: [usize; ANCHORS],
    next: usize,
    bad: bool,
    arena: &'a mut TapeArena,
}

#[derive(Clone, Copy)]
struct ChaseLane {
    j: u32,
    seg: u8,
}

impl Chase<'_> {
    #[inline(always)]
    fn push_seg_code(&mut self, seg: u8, code: u16) {
        let s = usize::from(seg);
        let start = self.arena.tape.len() as u32;
        self.arena.tape.push(code);
        self.arena.seg_runs[s].push((start, 1));
        self.seg_steps[s] += 1;
    }

    fn start(&mut self, lane: &mut ChaseLane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            let seg = self.next as u8;
            lane.seg = seg;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(seg)] as usize] & !TAG;
            let code = (edge >> self.bits) as u16;
            lane.j = edge & self.mask;
            self.push_seg_code(seg, code);
            self.steps += 1;
            self.arena.census.chase_ticks += 1;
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

    /// Lockstep `K`-lane pure pointer chase via register-resident `chase_batch::<K>` into
    /// persistent L1d-hot `arena.chase_buf` (zero stack memset), then bulk-flushed sequentially
    /// into `self.arena.tape`.
    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> bool {
        let lanes = &mut lanes[..K];
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut hit = false;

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
                self.arena.census.chase_ticks += p as u64;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    let start = self.arena.tape.len() as u32;
                    self.arena
                        .tape
                        .extend_from_slice(&self.arena.chase_buf[i][..p]);
                    self.arena.seg_runs[s].push((start, p as u16));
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
        hit || (0..K).any(|i| self.edges[j[i] as usize] & TAG != 0)
    }
}

/// Phase A (`K`-lane pure chase into `u16` tape) + Cycle trace + Phase B (single-slab L1d-hot
/// cycle-ordered spelling + exact stateless-cut AVX2 `rle::unrle` + PCLMULQDQ `crc::update_with`).
///
/// Writes the final RLE1-expanded bytes ONCE into `out` and returns `Ok(crc32)`.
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
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset_tape(m);

    let max_lanes = mode.lanes();
    let (bad, ends, seg_steps, total_steps) = {
        let mut c = Chase {
            edges,
            bits,
            mask: (1 << bits) - 1,
            m,
            steps: 0,
            anchors,
            ends: [u32::MAX; ANCHORS],
            seg_steps: [0usize; ANCHORS],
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
            let ok = match lanes.len() {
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
        (c.bad, c.ends, c.seg_steps, c.steps)
    };
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    let tape_bytes = arena.tape.len() * 2;
    arena.census.blocks += 1;
    arena.census.total_steps += total_steps as u64;
    arena.census.peak_live_tape_bytes = arena.census.peak_live_tape_bytes.max(tape_bytes);
    arena.census.sum_peak_live_tape_bytes += tape_bytes as u64;
    arena.census.sum_full_tape_bytes += (m * 2) as u64;

    if bad {
        return fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    // Trace exact marked cycle over the 16 anchor segments.
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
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

    // Phase B: Single-slab L1d-hot cycle-ordered spelling + stateless-cut SIMD RLE1 + CRC32.
    match mode.slab_bytes() {
        4096 => spell_cycle_fused::<4096>(
            &cycle_segs[..num_cycle],
            cycle_steps < m,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        8192 => spell_cycle_fused::<8192>(
            &cycle_segs[..num_cycle],
            cycle_steps < m,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
        _ => spell_cycle_fused::<16384>(
            &cycle_segs[..num_cycle],
            cycle_steps < m,
            spelling,
            inline,
            lens,
            n,
            arena,
            out,
            kernels,
        ),
    }
    .or_else(|e| match e {
        PhaseBErr::CorruptLen => fallback_emit_rle_crc(
            edges, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        PhaseBErr::Rle(ek) => Err(ek),
    })
}

enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_fused<const SLAB: usize>(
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
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + INLINE];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut total_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        // Common path (99.99% of blocks): exact single cycle of length `n`.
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
        if total_bwt == 0 || total_bwt > n {
            return Err(PhaseBErr::CorruptLen);
        }
        // Rare case: `cycle_steps == m` yet `total_bwt < n` (corrupt edges).
        if total_bwt < n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        // Periodic multi-cycle block (`cycle_steps < m`, e.g. `pattern`, `onebyte`):
        // replay the marked cycle until exactly `n` BWT bytes are emitted (matches `repeat(n)`).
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

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab<const SLAB: usize>(
    mut word: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), ErrorKind> {
    while !word.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(slab, fill, state, out, crc, kernels, false)?;
            continue;
        }
        let take = word.len().min(space);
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

/// Track A pure-MLP ablation control (`D8Stitch`): decoupled `K=8` chase into `CHASE_BATCH=128`
/// mini-batches flushed into interleaved `4 KiB` slabs, followed by `lanes.rs`-identical in-place
/// chunk permutation + tail insertion into `bwt_out` (caller then runs whole-block `unrle` + `crc32`).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_d8_stitch(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    bwt_out: &mut Vec<u8>,
) {
    const SLAB: usize = 4096;
    const KMAX: usize = 8;
    const MAX_TAILS: usize = ANCHORS * SLAB;

    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset_stitch();
    bwt_out.clear();
    if bwt_out.capacity() < n {
        bwt_out.reserve_exact(n - bwt_out.len());
    }

    struct StLane {
        slab: Box<[u8; SLAB]>,
        j: u32,
        off: u16,
        seg: u8,
    }

    let take_slab = |arena: &mut TapeArena| -> Box<[u8; SLAB]> {
        arena
            .stitch_slabs
            .pop()
            .unwrap_or_else(|| Box::new([0u8; SLAB]))
    };

    let mut bad = false;
    let mut steps = 0usize;
    let mut next_seg = 0usize;
    let mut ends = [u32::MAX; ANCHORS];
    let mut tail_span = [(0u32, 0u16); ANCHORS];
    let mask = (1u32 << bits) - 1;
    let nw = lens.len().min(inline.len());
    let lens_s = &lens[..nw];
    let inline_s = &inline[..nw];

    let flush_full = |lane: &mut StLane,
                      bwt_out: &mut Vec<u8>,
                      chunk_seg: &mut Vec<u8>,
                      bad: &mut bool|
     -> bool {
        if bwt_out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
            *bad = true;
            lane.off = 0;
            return false;
        }
        bwt_out.extend_from_slice(&*lane.slab);
        chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    };

    let spill_word = |lane: &mut StLane,
                      code: usize,
                      len: u8,
                      bwt_out: &mut Vec<u8>,
                      chunk_seg: &mut Vec<u8>,
                      bad: &mut bool| {
        let mut word = if len == LONG {
            long_word(&inline_s[code], spelling)
        } else {
            &inline_s[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !flush_full(lane, bwt_out, chunk_seg, bad) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    };

    let hit_fn = |lane: &mut StLane,
                  edges: &[u32],
                  bwt_out: &mut Vec<u8>,
                  arena: &mut TapeArena,
                  ends: &mut [u32; ANCHORS],
                  tail_span: &mut [(u32, u16); ANCHORS],
                  bad: &mut bool|
     -> bool {
        if edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            flush_full(lane, bwt_out, &mut arena.stitch_chunk_seg, bad);
        } else if off > 0 {
            let start = arena.stitch_tails.len();
            if start + off > MAX_TAILS {
                *bad = true;
            } else {
                arena.stitch_tails.extend_from_slice(&lane.slab[..off]);
                tail_span[seg] = (start as u32, off as u16);
            }
            lane.off = 0;
        }
        true
    };

    let mut start_fn = |lane: &mut StLane,
                        edges: &[u32],
                        bwt_out: &mut Vec<u8>,
                        arena: &mut TapeArena,
                        ends: &mut [u32; ANCHORS],
                        tail_span: &mut [(u32, u16); ANCHORS],
                        steps: &mut usize,
                        bad: &mut bool|
     -> bool {
        loop {
            if next_seg == ANCHORS || *bad || *steps >= m {
                *bad |= next_seg < ANCHORS;
                return false;
            }
            lane.seg = next_seg as u8;
            lane.off = 0;
            next_seg += 1;
            let edge = edges[anchors[usize::from(lane.seg)] as usize] & !TAG;
            let code = (edge >> bits) as usize;
            lane.j = edge & mask;
            let len = lens_s[code];
            if len != LONG {
                lane.slab[..INLINE].copy_from_slice(&inline_s[code]);
                lane.off = u16::from(len);
            } else {
                spill_word(lane, code, len, bwt_out, &mut arena.stitch_chunk_seg, bad);
            }
            *steps += 1;
            if !hit_fn(lane, edges, bwt_out, arena, ends, tail_span, bad) {
                return !*bad;
            }
        }
    };

    let mut lanes: Vec<StLane> = Vec::with_capacity(KMAX);
    for _ in 0..KMAX {
        let mut lane = StLane {
            slab: take_slab(arena),
            j: 0,
            off: 0,
            seg: 0,
        };
        if start_fn(
            &mut lane,
            edges,
            bwt_out,
            arena,
            &mut ends,
            &mut tail_span,
            &mut steps,
            &mut bad,
        ) {
            lanes.push(lane);
        } else {
            arena.stitch_slabs.push(lane.slab);
        }
    }

    let mut cbuf: [[u16; CHASE_BATCH]; KMAX] = [[0u16; CHASE_BATCH]; KMAX];
    while !lanes.is_empty() && !bad {
        let k = lanes.len();
        let mut hit = false;
        let mut j_arr = [0u32; KMAX];
        for i in 0..k {
            j_arr[i] = lanes[i].j;
        }
        loop {
            let rem_iters = (m - steps) / k;
            if rem_iters == 0 {
                break;
            }
            let batch = rem_iters.min(CHASE_BATCH);
            let mut p = 0usize;
            if k == 8 {
                while p < batch {
                    let e: [u32; 8] = std::array::from_fn(|i| edges[j_arr[i] as usize]);
                    if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                        hit = true;
                        break;
                    }
                    for i in 0..8 {
                        cbuf[i][p] = (e[i] >> bits) as u16;
                        j_arr[i] = e[i] & mask;
                    }
                    p += 1;
                }
            } else {
                while p < batch {
                    let mut acc = 0u32;
                    let mut e = [0u32; KMAX];
                    for i in 0..k {
                        e[i] = edges[j_arr[i] as usize];
                        acc |= e[i];
                    }
                    if (acc as i32) < 0 {
                        hit = true;
                        break;
                    }
                    for i in 0..k {
                        cbuf[i][p] = (e[i] >> bits) as u16;
                        j_arr[i] = e[i] & mask;
                    }
                    p += 1;
                }
            }
            if p > 0 {
                steps += k * p;
                for (i, lane) in lanes.iter_mut().enumerate() {
                    let mut o = usize::from(lane.off);
                    for &c16 in &cbuf[i][..p] {
                        let code = usize::from(c16);
                        let len = lens_s[code];
                        if len != LONG && o <= SLAB - INLINE {
                            lane.slab[o..o + INLINE].copy_from_slice(&inline_s[code]);
                            o += usize::from(len);
                        } else {
                            lane.off = o as u16;
                            spill_word(
                                lane,
                                code,
                                len,
                                bwt_out,
                                &mut arena.stitch_chunk_seg,
                                &mut bad,
                            );
                            o = usize::from(lane.off);
                            if bad {
                                break;
                            }
                        }
                    }
                    lane.off = o as u16;
                    if bad {
                        break;
                    }
                }
            }
            if hit || bad {
                break;
            }
        }
        for i in 0..k {
            lanes[i].j = j_arr[i];
        }
        let ok = !bad && (hit || (0..k).any(|i| edges[lanes[i].j as usize] & TAG != 0));
        if !ok {
            bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if hit_fn(
                &mut lanes[i],
                edges,
                bwt_out,
                arena,
                &mut ends,
                &mut tail_span,
                &mut bad,
            ) && !start_fn(
                &mut lanes[i],
                edges,
                bwt_out,
                arena,
                &mut ends,
                &mut tail_span,
                &mut steps,
                &mut bad,
            ) {
                let retired = lanes.swap_remove(i);
                arena.stitch_slabs.push(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        arena.stitch_slabs.push(lane.slab);
    }
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, bwt_out);
        return;
    }

    // Identical cycle stitch to `lanes.rs`.
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let f = arena.stitch_chunk_seg.len();
    let mut seg_chunks = [0usize; ANCHORS];
    arena.stitch_order.clear();
    arena.stitch_order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.stitch_chunk_seg.iter().enumerate() {
            if owner == s {
                arena.stitch_order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.stitch_order.len();
    for (chunk_id, &owner) in arena.stitch_chunk_seg.iter().enumerate() {
        if !in_cycle[usize::from(owner)] {
            arena.stitch_order.push(chunk_id as u16);
        }
    }
    if f > 1 {
        arena.stitch_visited.clear();
        arena.stitch_visited.resize(f, false);
        let tmp = arena.stitch_slabs[0].as_mut_slice();
        for start in 0..f {
            if arena.stitch_visited[start] || usize::from(arena.stitch_order[start]) == start {
                arena.stitch_visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&bwt_out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.stitch_visited[cur] = true;
                let next = usize::from(arena.stitch_order[cur]);
                if next == start {
                    bwt_out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                bwt_out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }
    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, bwt_out);
        return;
    }
    let mut src = on_cycle_chunks * SLAB;
    bwt_out.truncate(src);
    bwt_out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            bwt_out[dst..dst + t_len]
                .copy_from_slice(&arena.stitch_tails[t_start..t_start + t_len]);
        }
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                bwt_out.copy_within(src..src + full_bytes, dst);
            }
        }
    }
    repeat(n, bwt_out);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream_via_slab(
        input: &[u8],
        slab_sz: usize,
        kernels: Kernels,
    ) -> Result<(Vec<u8>, u32), ErrorKind> {
        let mut slab = vec![0u8; slab_sz + 32];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut out = Vec::new();
        let mut crc = !0u32;
        for &b in input {
            slab[fill] = b;
            fill += 1;
            if fill >= slab_sz {
                flush_slab_simd(
                    &mut slab, &mut fill, &mut state, &mut out, &mut crc, kernels, false,
                )?;
            }
        }
        flush_slab_simd(
            &mut slab, &mut fill, &mut state, &mut out, &mut crc, kernels, true,
        )?;
        Ok((out, !crc))
    }

    fn oracle(input: &[u8], kernels: Kernels) -> Result<(Vec<u8>, u32), ErrorKind> {
        let mut out = Vec::new();
        rle::unrle_scalar(input, &mut out, 0)?;
        let c = crc::crc32(&out, kernels);
        Ok((out, c))
    }

    #[test]
    fn exhaustive_ternary_stateless_cut_proof() {
        let kernels = Kernels::detect();
        // All 3^9 = 19,683 ternary strings over {0, 1, 2} (count bytes 0, 1, 2 included!)
        let mut s = [0u8; 9];
        for mut code in 0..19_683u32 {
            for slot in &mut s {
                *slot = (code % 3) as u8;
                code /= 3;
            }
            let want = oracle(&s, kernels);
            for slab_sz in [4, 5, 6] {
                let got = stream_via_slab(&s, slab_sz, kernels);
                assert_eq!(got, want, "ternary mismatch for {s:?} slab_sz={slab_sz}");
            }
        }
    }

    #[test]
    fn exhaustive_binary_stateless_cut_proof() {
        let kernels = Kernels::detect();
        // All 2^14 = 16,384 binary strings over {0, 1}
        let mut s = [0u8; 14];
        for mask in 0..16_384u32 {
            for (i, slot) in s.iter_mut().enumerate() {
                *slot = ((mask >> i) & 1) as u8;
            }
            let want = oracle(&s, kernels);
            for slab_sz in [5, 7, 10] {
                let got = stream_via_slab(&s, slab_sz, kernels);
                assert_eq!(got, want, "binary mismatch for {s:?} slab_sz={slab_sz}");
            }
        }
    }

    #[test]
    fn adversarial_homogeneous_and_count_equals_byte_streams() {
        let kernels = Kernels::detect();
        // Constant-byte streams including c == count (0x00, 0x04, 0x61, 0xFF) across slab boundaries.
        for c in [0x00u8, 0x01, 0x04, 0x61, 0xFF] {
            for len in 1..=512usize {
                let s = vec![c; len];
                let want = oracle(&s, kernels);
                for slab_sz in [16, 64, 128] {
                    let got = stream_via_slab(&s, slab_sz, kernels);
                    assert_eq!(got, want, "const c={c:#x} len={len} slab={slab_sz}");
                }
            }
        }
        // 10,000 seeded adversarial run/count boundary strings (lengths up to 500 bytes).
        let mut rng = 0x517cc1b7_27220a95u64;
        let next = |r: &mut u64| -> u64 {
            *r ^= *r << 13;
            *r ^= *r >> 7;
            *r ^= *r << 17;
            *r
        };
        let alphabet = [0u8, 1, 2, 3, 4, 0x61, 0x62, 0xFE, 0xFF];
        for case in 0..10_000 {
            let len = (next(&mut rng) as usize % 256) + 1;
            let mut s = Vec::with_capacity(len);
            while s.len() < len {
                if next(&mut rng) % 3 == 0 && s.len() + 5 <= len {
                    let c = alphabet[next(&mut rng) as usize % alphabet.len()];
                    let cnt = if next(&mut rng) % 2 == 0 {
                        c // adversarial c == count!
                    } else {
                        (next(&mut rng) % 16) as u8
                    };
                    s.extend_from_slice(&[c, c, c, c, cnt]);
                } else {
                    s.push(alphabet[next(&mut rng) as usize % alphabet.len()]);
                }
            }
            let want = oracle(&s, kernels);
            for slab_sz in [16, 64] {
                let got = stream_via_slab(&s, slab_sz, kernels);
                assert_eq!(got, want, "seeded case={case} slab={slab_sz}");
            }
        }
    }
}
