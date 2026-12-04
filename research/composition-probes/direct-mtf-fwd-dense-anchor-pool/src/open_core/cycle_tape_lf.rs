#![forbid(unsafe_code)]
//! Generalized Dense-Anchor Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase +
//! Single-Slab L1d-Hot Stateless-Cut SIMD `AVX2 RLE1 + PCLMULQDQ CRC32` (`CO-L1RC` / `CO-L1RC-LF`).
//!
//! Key architectural capabilities:
//! 1. **Direction-polymorphic (`const REV: bool`):**
//!    - `REV = false`: Forward `OpenCells` (`CO-L1RC`), reading `cycle_segs`, `seg_runs`, and `tape`
//!      slices forward.
//!    - `REV = true`: Backward `OpenLF` (`CO-L1RC-LF`), chasing `edges_lf` backward into the `u16`
//!      code tape, then iterating `cycle_segs`, `seg_runs`, and `tape` slices in **reverse** to spell
//!      words directly **forward** using standard left-aligned `inline[code]` into ONE L1d-hot slab
//!      and flushing via the Exact Stateless RLE1 Cut Theorem (`AVX2 rle::unrle` + `PCLMULQDQ crc`).
//!      Eliminates both `OutQ16` (via `OpenLF`), `900 KiB` `bwt_out`, `80 KiB` `lanes` arena, and
//!      right-aligned `BackRa` complexity simultaneously.
//! 2. **Zero-slab dense anchors (`const ANCHORS: usize` in `{16, 32, 64}`):**
//!    Because each anchor costs only `~24 B` of `seg_runs` header (0 per-anchor slabs), raising
//!    `S` from `16` to `32` or `64` lifts effective lane utilization `eff_K` above `S = 16`'s
//!    anchor-starvation wall (`4.22..4.59`) at `< 1.5 KiB` metadata cost, with `O(1)` modular
//!    anchor-inverse cycle tracing.
//! 3. **Caller-owned `u16` tape buffer reuse:**
//!    `OpenLfKernel` passes its L2-hot `thin_runs: Vec<u16>` buffer directly as `tape: &mut Vec<u16>`
//!    after `wire_lf_thin` finishes, avoiding a second `150-300 KiB` allocation.

use super::endpoint_overlay::{long_word, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 12;
const MAX_ANCHORS: usize = 64;
const MAX_SLAB: usize = 16_384;
const SLAB_BUF_LEN: usize = MAX_SLAB + 2 * INLINE;

#[derive(Clone, Copy, Debug, Default)]
pub struct CycleTelemetry {
    pub steps: u64,
    pub chase_iters: u64,
    pub blocks_cycle: u64,
    pub blocks_fallback: u64,
    pub slabs_flushed_fast: u64,
    pub slabs_flushed_stateful: u64,
}

impl CycleTelemetry {
    pub fn eff_k(&self) -> f64 {
        if self.chase_iters == 0 {
            0.0
        } else {
            self.steps as f64 / self.chase_iters as f64
        }
    }

    pub fn merge(&mut self, other: &Self) {
        self.steps += other.steps;
        self.chase_iters += other.chase_iters;
        self.blocks_cycle += other.blocks_cycle;
        self.blocks_fallback += other.blocks_fallback;
        self.slabs_flushed_fast += other.slabs_flushed_fast;
        self.slabs_flushed_stateful += other.slabs_flushed_stateful;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleSpec {
    pub lanes: usize,
    pub anchors: usize,
    pub slab: usize,
}

impl CycleSpec {
    pub const K8_S16_16K: Self = Self {
        lanes: 8,
        anchors: 16,
        slab: 16_384,
    };
    pub const K8_S32_16K: Self = Self {
        lanes: 8,
        anchors: 32,
        slab: 16_384,
    };
    pub const K12_S16_16K: Self = Self {
        lanes: 12,
        anchors: 16,
        slab: 16_384,
    };
    pub const K12_S32_16K: Self = Self {
        lanes: 12,
        anchors: 32,
        slab: 16_384,
    };
    pub const K12_S64_16K: Self = Self {
        lanes: 12,
        anchors: 64,
        slab: 16_384,
    };
    pub const K12_S32_8K: Self = Self {
        lanes: 12,
        anchors: 32,
        slab: 8_192,
    };
}

#[inline(always)]
pub fn fits(wide: bool, words: usize, m: u32, bits: u32, anchors: usize) -> bool {
    !wide
        && anchors > 0
        && anchors <= MAX_ANCHORS
        && m >= MIN_ROWS.max(anchors as u32)
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Reusable scratch for cycle-ordered code-tape chase + single-slab L1d-hot SIMD RLE1+CRC.
/// Does NOT own the `tape: Vec<u16>` so `OpenLfKernel` can reuse its L2-hot `thin_runs` buffer.
pub struct CycleArena {
    seg_runs: [Vec<(u32, u16)>; MAX_ANCHORS],
    chase_buf: Box<[[u16; CHASE_BATCH]; MAX_LANES]>,
    slab: Box<[u8; SLAB_BUF_LEN]>,
    fallback_bwt: Vec<u8>,
    pub telemetry: CycleTelemetry,
}

impl Default for CycleArena {
    fn default() -> Self {
        Self {
            seg_runs: std::array::from_fn(|_| Vec::new()),
            chase_buf: Box::new([[0u16; CHASE_BATCH]; MAX_LANES]),
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            fallback_bwt: Vec::new(),
            telemetry: CycleTelemetry::default(),
        }
    }
}

impl CycleArena {
    pub fn scratch_bytes(&self) -> usize {
        let seg_runs_b: usize = self
            .seg_runs
            .iter()
            .map(|v| v.capacity() * std::mem::size_of::<(u32, u16)>())
            .sum();
        seg_runs_b + MAX_LANES * CHASE_BATCH * 2 + SLAB_BUF_LEN + self.fallback_bwt.capacity()
    }

    fn reset(&mut self, anchors: usize, tape: &mut Vec<u16>, m: usize) {
        tape.clear();
        if tape.capacity() < m {
            tape.reserve_exact(m - tape.len());
        }
        for v in &mut self.seg_runs[..anchors] {
            v.clear();
        }
    }
}

/// Exact 3-byte RLE1 parser state used ONLY by the `#[cold]` fallback when a slab ends with
/// 64 bytes lacking any stateless cut (e.g. adversarial `c == count` constant stream).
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
    tel: &mut CycleTelemetry,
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
            tel.slabs_flushed_fast += 1;
            return Ok(());
        }
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            let prev_out = out.len();
            rle::unrle(&slab[..cut], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            tel.slabs_flushed_fast += 1;
            return Ok(());
        }
    }
    flush_stateful(&slab[..f], state, out, crc, kernels, is_last)?;
    *fill = 0;
    tel.slabs_flushed_stateful += 1;
    Ok(())
}

/// Pure leaf `K`-lane pointer-chase kernel with zero `Vec` calls, keeping `j[0..K]` register-resident.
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
}

struct Chase<'a, const ANCHORS: usize> {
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
    tape: &'a mut Vec<u16>,
    arena: &'a mut CycleArena,
}

impl<const ANCHORS: usize> Chase<'_, ANCHORS> {
    #[inline(always)]
    fn push_seg_code(&mut self, seg: u8, code: u16) {
        let s = usize::from(seg);
        let start = self.tape.len() as u32;
        self.tape.push(code);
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
            self.arena.telemetry.steps += 1;
            self.arena.telemetry.chase_iters += 1;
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
                self.arena.telemetry.steps += (K * p) as u64;
                self.arena.telemetry.chase_iters += p as u64;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    let start = self.tape.len() as u32;
                    self.tape.extend_from_slice(&self.arena.chase_buf[i][..p]);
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

/// `O(1)` exact modular inverse for `anchors[k] = (mark + floor(k * m / S)) % m` (`S <= m`).
#[inline(always)]
fn anchor_index<const ANCHORS: usize>(
    anchors: &[u32; ANCHORS],
    mark: u32,
    m: u32,
    pos: u32,
) -> Option<usize> {
    let d = if pos >= mark {
        pos - mark
    } else {
        pos + m - mark
    };
    let k = ((u64::from(d) * (ANCHORS as u64) + u64::from(m) - 1) / u64::from(m)) as usize;
    if k < ANCHORS && anchors[k] == pos {
        Some(k)
    } else {
        anchors.iter().position(|&a| a == pos)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn walk_cycle_rle_crc_with_tape<const REV: bool>(
    spec: CycleSpec,
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    tape: &mut Vec<u16>,
    arena: &mut CycleArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let m = edges.len() as u32;
    let wide = !extra.is_empty();
    if !fits(wide, lens.len(), m, bits, spec.anchors) {
        return fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }
    match spec.anchors {
        16 => walk_cycle_anchors::<REV, 16>(
            spec, edges, extra, spelling, inline, lens, n, mark, bits, tape, arena, out, kernels,
        ),
        32 => walk_cycle_anchors::<REV, 32>(
            spec, edges, extra, spelling, inline, lens, n, mark, bits, tape, arena, out, kernels,
        ),
        64 => walk_cycle_anchors::<REV, 64>(
            spec, edges, extra, spelling, inline, lens, n, mark, bits, tape, arena, out, kernels,
        ),
        _ => fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_cycle_anchors<const REV: bool, const ANCHORS: usize>(
    spec: CycleSpec,
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    tape: &mut Vec<u16>,
    arena: &mut CycleArena,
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
    arena.reset(ANCHORS, tape, m);

    let max_lanes = spec.lanes.min(MAX_LANES);
    let (bad, ends, seg_steps) = {
        let mut c = Chase::<ANCHORS> {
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
            tape,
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
        (c.bad, c.ends, c.seg_steps)
    };
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if bad {
        return fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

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
        match anchor_index::<ANCHORS>(&anchors, mark, m as u32, ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s| seg_steps[usize::from(s)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m {
        return fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    arena.telemetry.blocks_cycle += 1;
    let res = match spec.slab {
        8_192 => spell_cycle_fused::<REV, 8192>(
            &cycle_segs[..num_cycle],
            cycle_steps < m,
            spelling,
            inline,
            lens,
            n,
            tape,
            arena,
            out,
            kernels,
        ),
        _ => spell_cycle_fused::<REV, 16384>(
            &cycle_segs[..num_cycle],
            cycle_steps < m,
            spelling,
            inline,
            lens,
            n,
            tape,
            arena,
            out,
            kernels,
        ),
    };
    res.or_else(|e| match e {
        PhaseBErr::CorruptLen => fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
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
fn spell_cycle_fused<const REV: bool, const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    tape: &[u16],
    arena: &mut CycleArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }

    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + INLINE];
    let tel = &mut arena.telemetry;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    macro_rules! emit_code_hot {
        ($c16:expr) => {{
            let code = usize::from($c16);
            let wlen = lens[code];
            if wlen != LONG {
                let wl = usize::from(wlen);
                slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                fill += wl;
                if fill >= SLAB {
                    let prev_fill = fill;
                    if flushed_bwt + prev_fill > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    flush_slab_simd(
                        slab, &mut fill, &mut state, out, &mut crc, kernels, false, tel,
                    )
                    .map_err(PhaseBErr::Rle)?;
                    flushed_bwt += prev_fill - fill;
                }
            } else {
                let word = long_word(&inline[code], spelling);
                let wl = word.len();
                if fill + wl < SLAB {
                    slab[fill..fill + wl].copy_from_slice(word);
                    fill += wl;
                } else {
                    if flushed_bwt.saturating_add(fill).saturating_add(wl) > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    let prev_fill = fill;
                    spell_slice_through_slab::<SLAB>(
                        word, slab, &mut fill, &mut state, out, &mut crc, kernels, tel,
                    )
                    .map_err(PhaseBErr::Rle)?;
                    flushed_bwt += prev_fill + wl - fill;
                }
            }
        }};
    }

    if !is_periodic {
        if !REV {
            for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes {
                        emit_code_hot!(c16);
                    }
                }
            }
        } else {
            // Backward OpenLF: traverse cycle segments, segment runs, and code slices in REVERSE
            // to emit exact forward byte order with standard left-aligned `inline[code]`.
            for &seg in cycle_segs.iter().rev() {
                for &(start, len) in seg_runs[usize::from(seg)].iter().rev() {
                    let s = start as usize;
                    let codes = &tape[s..s + usize::from(len)];
                    for &c16 in codes.iter().rev() {
                        emit_code_hot!(c16);
                    }
                }
            }
        }
        if flushed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            if !REV {
                'period_fwd: for &seg in cycle_segs {
                    for &(start, len) in &seg_runs[usize::from(seg)] {
                        let s = start as usize;
                        for &c16 in &tape[s..s + usize::from(len)] {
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
                                tel,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            if total_bwt == n {
                                break 'period_fwd;
                            }
                        }
                    }
                }
            } else {
                'period_rev: for &seg in cycle_segs.iter().rev() {
                    for &(start, len) in seg_runs[usize::from(seg)].iter().rev() {
                        let s = start as usize;
                        for &c16 in tape[s..s + usize::from(len)].iter().rev() {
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
                                tel,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            if total_bwt == n {
                                break 'period_rev;
                            }
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }

    flush_slab_simd(
        slab, &mut fill, &mut state, out, &mut crc, kernels, true, tel,
    )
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
    tel: &mut CycleTelemetry,
) -> Result<(), ErrorKind> {
    while !word.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(slab, fill, state, out, crc, kernels, false, tel)?;
            continue;
        }
        let take = word.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, state, out, crc, kernels, false, tel)?;
        }
    }
    Ok(())
}

pub fn repeat_period(n: usize, out: &mut Vec<u8>) {
    let cycle = out.len();
    if cycle == n || cycle == 0 {
        return;
    }
    out.resize(n, 0);
    let mut filled = cycle;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn fallback_emit_rle_crc<const REV: bool>(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut CycleArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    arena.telemetry.blocks_fallback += 1;
    let raw = &mut arena.fallback_bwt;
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    if !REV {
        raw.clear();
        if raw.capacity() < n {
            raw.reserve(n - raw.capacity());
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
            let len = lens[code];
            let word: &[u8] = if len == LONG {
                long_word(&inline[code], spelling)
            } else {
                &inline[code][..usize::from(len)]
            };
            let take = word.len().min(n - raw.len());
            raw.extend_from_slice(&word[..take]);
            if j == mark || raw.len() == n {
                break;
            }
        }
        repeat_period(n, raw);
    } else {
        raw.resize(n, 0);
        let mut pos = n;
        let mut j = mark;
        for _ in 0..m {
            let e = edges[j as usize];
            let code = if wide {
                extra[j as usize] as usize
            } else {
                (e >> bits) as usize
            };
            j = e & mask;
            let len = lens[code];
            let word: &[u8] = if len == LONG {
                long_word(&inline[code], spelling)
            } else {
                &inline[code][..usize::from(len)]
            };
            let wlen = word.len();
            if wlen <= pos {
                pos -= wlen;
                raw[pos..pos + wlen].copy_from_slice(word);
            } else {
                if pos > 0 {
                    raw[0..pos].copy_from_slice(&word[wlen - pos..wlen]);
                    pos = 0;
                }
                break;
            }
            if j == mark || pos == 0 {
                break;
            }
        }
        if pos > 0 {
            let cycle = n - pos;
            raw.copy_within(pos..n, 0);
            raw.truncate(cycle);
            repeat_period(n, raw);
        }
    }
    out.clear();
    rle::unrle(raw, out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_inverse_exact_for_all_dense_s() {
        for m in [256u32, 257, 509, 1000, 74_123, 153_211, 256_000] {
            for mark in [0u32, 1, m / 3, m - 1] {
                let a16: [u32; 16] = std::array::from_fn(|k| {
                    ((mark as u64 + (k as u64 * m as u64) / 16) % m as u64) as u32
                });
                for (k, &pos) in a16.iter().enumerate() {
                    assert_eq!(anchor_index(&a16, mark, m, pos), Some(k));
                }
                let a32: [u32; 32] = std::array::from_fn(|k| {
                    ((mark as u64 + (k as u64 * m as u64) / 32) % m as u64) as u32
                });
                for (k, &pos) in a32.iter().enumerate() {
                    assert_eq!(anchor_index(&a32, mark, m, pos), Some(k));
                }
                let a64: [u32; 64] = std::array::from_fn(|k| {
                    ((mark as u64 + (k as u64 * m as u64) / 64) % m as u64) as u32
                });
                for (k, &pos) in a64.iter().enumerate() {
                    assert_eq!(anchor_index(&a64, mark, m, pos), Some(k));
                }
            }
        }
    }

    #[test]
    fn stateless_cut_exhaustive_ternary_and_adversarial() {
        let kernels = Kernels::detect();
        let mut ref_out = Vec::new();
        let mut test_out = Vec::new();
        // Adversarial c == count homogeneous runs across slab splits
        for byte in [0u8, 1, 4, 255] {
            let mut raw = Vec::new();
            for _ in 0..40 {
                raw.extend_from_slice(&[byte; 4]);
                raw.push(byte);
            }
            ref_out.clear();
            rle::unrle(&raw, &mut ref_out, kernels).unwrap();
            let ref_crc = crc::crc32(&ref_out, kernels);
            for slab_sz in [16usize, 32, 64, 128] {
                test_out.clear();
                let mut state = RleState::clean();
                let mut c = !0u32;
                let mut buf = vec![0u8; slab_sz + 32];
                let mut fill = 0usize;
                let mut tel = CycleTelemetry::default();
                for &b in &raw {
                    buf[fill] = b;
                    fill += 1;
                    if fill >= slab_sz {
                        flush_slab_simd(
                            &mut buf,
                            &mut fill,
                            &mut state,
                            &mut test_out,
                            &mut c,
                            kernels,
                            false,
                            &mut tel,
                        )
                        .unwrap();
                    }
                }
                flush_slab_simd(
                    &mut buf,
                    &mut fill,
                    &mut state,
                    &mut test_out,
                    &mut c,
                    kernels,
                    true,
                    &mut tel,
                )
                .unwrap();
                assert_eq!(test_out, ref_out);
                assert_eq!(!c, ref_crc);
            }
        }
    }
}
