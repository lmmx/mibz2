#![forbid(unsafe_code)]
//! Generalized Dense-Anchor Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase +
//! Single-Slab L1d-Hot Stateless-Cut SIMD RLE1+CRC32 (`CO-L1RC` / `CO-L1RC-LF`)
//! combining `#2392`'s `REV: bool` reverse-tape `u16_buf` reuse with `#2391`'s V2
//! `InlLong` and `Dual2Inl` spelling breakthroughs (deferred `total_bwt` + inlined fast-`LONG`
//! slab copy + flat `run_pool`).

use direct_mtf_openlf_reverse_simd::open_core::endpoint_overlay::{long_word, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 12;
const MAX_ANCHORS: usize = 64;
const SLAB_BYTES: usize = 16_384;
const SLAB_PAD: usize = 64;
const SLAB_BUF_LEN: usize = SLAB_BYTES + SLAB_PAD;
const RUN_NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellMode {
    /// Original per-code `total_bwt` + `#[cold] spell_slice_through_slab` on every `LONG`.
    Orig,
    /// `#2391` V2 `InlLong`: deferred `total_bwt` + inlined fast-`LONG` slab copy.
    InlLong,
    /// `#2391` V2 `Dual2Inl`: 2-wide `(l0 | l1) < 32` dual-inline + inlined fast-`LONG` fallback.
    Dual2Inl,
}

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

    pub fn merge(&mut self, o: &Self) {
        self.steps += o.steps;
        self.chase_iters += o.chase_iters;
        self.blocks_cycle += o.blocks_cycle;
        self.blocks_fallback += o.blocks_fallback;
        self.slabs_flushed_fast += o.slabs_flushed_fast;
        self.slabs_flushed_stateful += o.slabs_flushed_stateful;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct RunNode {
    start: u32,
    len: u16,
    next: u32,
    prev: u32,
}

/// Reusable scratch for generalized `REV: bool` cycle-ordered chase + V2 spelling.
/// Does NOT own `tape: Vec<u16>` so `OpenLfV2Kernel` reuses its L2-hot `thin_runs` buffer.
pub struct CycleV2Arena {
    run_pool: Vec<RunNode>,
    seg_head: [u32; MAX_ANCHORS],
    seg_tail: [u32; MAX_ANCHORS],
    chase_buf: Box<[[u16; CHASE_BATCH]; MAX_LANES]>,
    slab: Box<[u8; SLAB_BUF_LEN]>,
    fallback_bwt: Vec<u8>,
    pub telemetry: CycleTelemetry,
}

impl Default for CycleV2Arena {
    fn default() -> Self {
        Self {
            run_pool: Vec::with_capacity(2048),
            seg_head: [RUN_NONE; MAX_ANCHORS],
            seg_tail: [RUN_NONE; MAX_ANCHORS],
            chase_buf: Box::new([[0u16; CHASE_BATCH]; MAX_LANES]),
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            fallback_bwt: Vec::new(),
            telemetry: CycleTelemetry::default(),
        }
    }
}

impl CycleV2Arena {
    pub fn scratch_bytes(&self) -> usize {
        self.run_pool.capacity() * std::mem::size_of::<RunNode>()
            + MAX_LANES * CHASE_BATCH * 2
            + SLAB_BUF_LEN
            + self.fallback_bwt.capacity()
    }

    fn reset(&mut self, anchors: usize, tape: &mut Vec<u16>, m: usize) {
        tape.clear();
        if tape.capacity() < m {
            tape.reserve_exact(m - tape.len());
        }
        self.run_pool.clear();
        for h in &mut self.seg_head[..anchors] {
            *h = RUN_NONE;
        }
        for t in &mut self.seg_tail[..anchors] {
            *t = RUN_NONE;
        }
    }

    #[inline(always)]
    fn push_run(&mut self, seg: usize, start: u32, len: u16) {
        let idx = self.run_pool.len() as u32;
        let tail = self.seg_tail[seg];
        self.run_pool.push(RunNode {
            start,
            len,
            next: RUN_NONE,
            prev: tail,
        });
        if tail == RUN_NONE {
            self.seg_head[seg] = idx;
        } else {
            self.run_pool[tail as usize].next = idx;
        }
        self.seg_tail[seg] = idx;
    }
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
        return Err(ErrorKind::Truncated);
    }
    *crc = crc::update_with(*crc, &out[prev_out..], kernels);
    Ok(())
}

enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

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
    tel: &mut CycleTelemetry,
) -> Result<(), PhaseBErr> {
    let f = *fill;
    if f == 0 {
        if is_last && state.run == 4 {
            return Err(PhaseBErr::Rle(ErrorKind::Truncated));
        }
        return Ok(());
    }
    if *flushed_bwt + f > n {
        return Err(PhaseBErr::CorruptLen);
    }
    if is_last {
        *flushed_bwt += f;
        if state.is_clean() {
            tel.slabs_flushed_fast += 1;
            let prev = out.len();
            rle::unrle(&slab[..f], out, kernels).map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, &out[prev..], kernels);
        } else {
            tel.slabs_flushed_stateful += 1;
            flush_stateful(&slab[..f], state, out, crc, kernels, true).map_err(PhaseBErr::Rle)?;
        }
        *fill = 0;
        return Ok(());
    }
    if state.is_clean() {
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            tel.slabs_flushed_fast += 1;
            let prev = out.len();
            rle::unrle(&slab[..cut], out, kernels).map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, &out[prev..], kernels);
            *flushed_bwt += cut;
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            return Ok(());
        }
    }
    tel.slabs_flushed_stateful += 1;
    flush_stateful(&slab[..f], state, out, crc, kernels, false).map_err(PhaseBErr::Rle)?;
    *flushed_bwt += f;
    *fill = 0;
    Ok(())
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab(
    mut word: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
    tel: &mut CycleTelemetry,
) -> Result<(), PhaseBErr> {
    while !word.is_empty() {
        let space = SLAB_BYTES.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(
                slab,
                fill,
                flushed_bwt,
                n,
                state,
                out,
                crc,
                kernels,
                false,
                tel,
            )?;
            continue;
        }
        let take = word.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&word[..take]);
        *fill += take;
        word = &word[take..];
        if *fill >= SLAB_BYTES {
            flush_slab_simd(
                slab,
                fill,
                flushed_bwt,
                n,
                state,
                out,
                crc,
                kernels,
                false,
                tel,
            )?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct ChaseLane {
    j: u32,
    seg: u8,
}

#[inline(never)]
#[allow(clippy::needless_range_loop)]
fn chase_batch<const K: usize>(
    edges: &[u32],
    mask: u32,
    bits: u32,
    lanes: &mut [ChaseLane; K],
    bufs: &mut [[u16; CHASE_BATCH]],
) -> usize {
    let mut jj: [u32; K] = std::array::from_fn(|k| lanes[k].j);
    let mut p = 0usize;
    while p < CHASE_BATCH {
        let e: [u32; K] = std::array::from_fn(|k| edges[jj[k] as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            break;
        }
        for k in 0..K {
            bufs[k][p] = (e[k] >> bits) as u16;
            jj[k] = e[k] & mask;
        }
        p += 1;
    }
    for k in 0..K {
        lanes[k].j = jj[k];
    }
    p
}

#[inline(always)]
fn anchor_index(anchors: &[u32], mark: u32, m: u32, pos: u32) -> Option<usize> {
    let s = anchors.len() as u64;
    let d = if pos >= mark {
        pos - mark
    } else {
        m - mark + pos
    } as u64;
    let m64 = m as u64;
    let cand = (d * s).div_ceil(m64) as usize;
    if cand < anchors.len() && anchors[cand] == pos {
        return Some(cand);
    }
    if cand > 0 && anchors[cand - 1] == pos {
        return Some(cand - 1);
    }
    if cand + 1 < anchors.len() && anchors[cand + 1] == pos {
        return Some(cand + 1);
    }
    anchors.iter().position(|&a| a == pos)
}

struct Chaser<'a> {
    edges: &'a [u32],
    mask: u32,
    bits: u32,
    m: usize,
    total: usize,
    anchors: &'a [u32],
    ends: &'a mut [u32],
    seg_steps: &'a mut [usize],
    next: usize,
    bad: bool,
    tape: &'a mut Vec<u16>,
    arena: &'a mut CycleV2Arena,
}

impl Chaser<'_> {
    fn start(&mut self, lane: &mut ChaseLane) -> bool {
        while self.next < self.anchors.len() {
            let seg = self.next;
            self.next += 1;
            let e = self.edges[self.anchors[seg] as usize];
            let code = ((e & !TAG) >> self.bits) as u16;
            let next_j = e & self.mask;
            self.total += 1;
            self.seg_steps[seg] += 1;
            self.arena.telemetry.steps += 1;
            self.arena.telemetry.chase_iters += 1;
            if self.total > self.m {
                self.bad = true;
                return false;
            }
            let start = self.tape.len() as u32;
            self.tape.push(code);
            self.arena.push_run(seg, start, 1);
            if (self.edges[next_j as usize] & TAG) != 0 {
                self.ends[seg] = next_j;
                continue;
            }
            lane.seg = seg as u8;
            lane.j = next_j;
            return true;
        }
        false
    }

    #[inline(always)]
    fn hit(&mut self, lane: &ChaseLane) -> bool {
        if (self.edges[lane.j as usize] & TAG) != 0 {
            self.ends[usize::from(lane.seg)] = lane.j;
            true
        } else {
            false
        }
    }

    fn run<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> bool {
        let mut arr = [lanes[0]; K];
        arr.copy_from_slice(&lanes[..K]);
        let iters = chase_batch::<K>(
            self.edges,
            self.mask,
            self.bits,
            &mut arr,
            &mut self.arena.chase_buf[..K],
        );
        lanes[..K].copy_from_slice(&arr);
        if iters > 0 {
            self.arena.telemetry.chase_iters += iters as u64;
            for (k, lane) in arr.iter().enumerate() {
                let seg = usize::from(lane.seg);
                self.seg_steps[seg] += iters;
                self.total += iters;
                self.arena.telemetry.steps += iters as u64;
                if self.total > self.m {
                    return false;
                }
                let start = self.tape.len() as u32;
                self.tape
                    .extend_from_slice(&self.arena.chase_buf[k][..iters]);
                self.arena.push_run(seg, start, iters as u16);
            }
        }
        true
    }
}

/// Entry point: generalized `REV: bool` dense-anchor chase + V2 spelling (`Orig`/`InlLong`/`Dual2Inl`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_cycle_v2<const REV: bool>(
    anchors_n: usize,
    max_lanes: usize,
    spell_mode: SpellMode,
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    tape: &mut Vec<u16>,
    arena: &mut CycleV2Arena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let m = edges.len();
    let wide = !extra.is_empty();
    let anchors_n = anchors_n.clamp(1, MAX_ANCHORS);
    let max_lanes = max_lanes.clamp(1, MAX_LANES).min(anchors_n);

    if !fits(wide, lens.len(), m as u32, bits, anchors_n) {
        return fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    arena.reset(anchors_n, tape, m);
    arena.telemetry.blocks_cycle += 1;

    let mut anchor_buf = [0u32; MAX_ANCHORS];
    for (k, slot) in anchor_buf[..anchors_n].iter_mut().enumerate() {
        *slot = ((mark as u64 + (k as u64 * m as u64) / anchors_n as u64) % m as u64) as u32;
    }
    let anchors = &anchor_buf[..anchors_n];
    for &a in anchors {
        edges[a as usize] |= TAG;
    }

    let mask = (1u32 << bits) - 1;
    let mut ends = [0u32; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let bad = {
        let mut c = Chaser {
            edges,
            mask,
            bits,
            m,
            total: 0,
            anchors,
            ends: &mut ends[..anchors_n],
            seg_steps: &mut seg_steps[..anchors_n],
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
        c.bad
    };

    for &a in anchors {
        edges[a as usize] &= !TAG;
    }

    if bad {
        return fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        );
    }

    let mut cycle_segs = [0u8; MAX_ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; MAX_ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..anchors_n {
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
        match anchor_index(anchors, mark, m as u32, ends[seg]) {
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

    let is_periodic = cycle_steps < m;
    let res = if is_periodic {
        spell_periodic::<REV>(
            &cycle_segs[..num_cycle],
            spelling,
            inline,
            lens,
            n,
            tape,
            arena,
            out,
            kernels,
        )
    } else {
        match spell_mode {
            SpellMode::Orig => spell_cycle_orig::<REV>(
                &cycle_segs[..num_cycle],
                spelling,
                inline,
                lens,
                n,
                tape,
                arena,
                out,
                kernels,
            ),
            SpellMode::InlLong => spell_cycle_inllong::<REV>(
                &cycle_segs[..num_cycle],
                spelling,
                inline,
                lens,
                n,
                tape,
                arena,
                out,
                kernels,
            ),
            SpellMode::Dual2Inl => spell_cycle_dual2inl::<REV>(
                &cycle_segs[..num_cycle],
                spelling,
                inline,
                lens,
                n,
                tape,
                arena,
                out,
                kernels,
            ),
        }
    };

    res.or_else(|e| match e {
        PhaseBErr::CorruptLen => fallback_emit_rle_crc::<REV>(
            edges, extra, spelling, inline, lens, n, mark, bits, arena, out, kernels,
        ),
        PhaseBErr::Rle(ek) => Err(ek),
    })
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_periodic<const REV: bool>(
    cycle_segs: &[u8],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    tape: &[u16],
    arena: &mut CycleV2Arena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let seg_tail = &arena.seg_tail;
    let slab = &mut arena.slab[..SLAB_BUF_LEN];
    let tel = &mut arena.telemetry;

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut emitted = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    while emitted < n {
        let before = emitted;
        if !REV {
            'outer_fwd: for &seg in cycle_segs {
                let mut idx = seg_head[usize::from(seg)];
                while idx != RUN_NONE {
                    let run = run_pool[idx as usize];
                    let s = run.start as usize;
                    for &c16 in &tape[s..s + usize::from(run.len)] {
                        let code = usize::from(c16);
                        let wlen = lens[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline[code], spelling)
                        };
                        let take = word.len().min(n - emitted);
                        emitted += take;
                        spell_slice_through_slab(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            tel,
                        )?;
                        if emitted == n {
                            break 'outer_fwd;
                        }
                    }
                    idx = run.next;
                }
            }
        } else {
            'outer_rev: for &seg in cycle_segs.iter().rev() {
                let mut idx = seg_tail[usize::from(seg)];
                while idx != RUN_NONE {
                    let run = run_pool[idx as usize];
                    let s = run.start as usize;
                    for &c16 in tape[s..s + usize::from(run.len)].iter().rev() {
                        let code = usize::from(c16);
                        let wlen = lens[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline[code], spelling)
                        };
                        let take = word.len().min(n - emitted);
                        emitted += take;
                        spell_slice_through_slab(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                            tel,
                        )?;
                        if emitted == n {
                            break 'outer_rev;
                        }
                    }
                    idx = run.prev;
                }
            }
        }
        if emitted == before {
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
        tel,
    )?;
    Ok(!crc)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_orig<const REV: bool>(
    cycle_segs: &[u8],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    tape: &[u16],
    arena: &mut CycleV2Arena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let seg_tail = &arena.seg_tail;
    let slab = &mut arena.slab[..SLAB_BUF_LEN];
    let tel = &mut arena.telemetry;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    macro_rules! emit_orig {
        ($c16:expr) => {{
            let code = usize::from($c16);
            let wlen = lens[code];
            if wlen != LONG {
                slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                fill += usize::from(wlen);
                if fill >= SLAB_BYTES {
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
                        tel,
                    )?;
                }
            } else {
                let word = long_word(&inline[code], spelling);
                if flushed_bwt + fill + word.len() > n {
                    return Err(PhaseBErr::CorruptLen);
                }
                spell_slice_through_slab(
                    word,
                    slab,
                    &mut fill,
                    &mut flushed_bwt,
                    n,
                    &mut state,
                    out,
                    &mut crc,
                    kernels,
                    tel,
                )?;
            }
        }};
    }

    if !REV {
        for &seg in cycle_segs {
            let mut idx = seg_head[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                for &c16 in &tape[s..s + usize::from(run.len)] {
                    emit_orig!(c16);
                }
                idx = run.next;
            }
        }
    } else {
        for &seg in cycle_segs.iter().rev() {
            let mut idx = seg_tail[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                for &c16 in tape[s..s + usize::from(run.len)].iter().rev() {
                    emit_orig!(c16);
                }
                idx = run.prev;
            }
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
        tel,
    )?;
    Ok(!crc)
}

/// `#2391` V2 `InlLong` generalized to `REV: bool`: deferred `total_bwt` + inlined fast-`LONG` copy.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_inllong<const REV: bool>(
    cycle_segs: &[u8],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    tape: &[u16],
    arena: &mut CycleV2Arena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let seg_tail = &arena.seg_tail;
    let slab = &mut arena.slab[..SLAB_BUF_LEN];
    let tel = &mut arena.telemetry;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    macro_rules! emit_inllong {
        ($c16:expr) => {{
            let code = usize::from($c16);
            let wlen = lens[code];
            if wlen != LONG {
                slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                fill += usize::from(wlen);
                if fill >= SLAB_BYTES {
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
                        tel,
                    )?;
                }
            } else {
                let word = long_word(&inline[code], spelling);
                let wl = word.len();
                if fill + wl < SLAB_BYTES {
                    slab[fill..fill + wl].copy_from_slice(word);
                    fill += wl;
                } else {
                    if flushed_bwt + fill + wl > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    spell_slice_through_slab(
                        word,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                        tel,
                    )?;
                }
            }
        }};
    }

    if !REV {
        for &seg in cycle_segs {
            let mut idx = seg_head[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                for &c16 in &tape[s..s + usize::from(run.len)] {
                    emit_inllong!(c16);
                }
                idx = run.next;
            }
        }
    } else {
        for &seg in cycle_segs.iter().rev() {
            let mut idx = seg_tail[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                for &c16 in tape[s..s + usize::from(run.len)].iter().rev() {
                    emit_inllong!(c16);
                }
                idx = run.prev;
            }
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
        tel,
    )?;
    Ok(!crc)
}

/// `#2391` V2 `Dual2Inl` generalized to `REV: bool`: 2-wide `(l0 | l1) < 32` zero-bounds-check
/// `[u8; 64]` slab write + inline fast-`LONG` fallback (`89.1%` dual-fast hit rate on Wikidata!).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_cycle_dual2inl<const REV: bool>(
    cycle_segs: &[u8],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    tape: &[u16],
    arena: &mut CycleV2Arena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let run_pool = &arena.run_pool;
    let seg_head = &arena.seg_head;
    let seg_tail = &arena.seg_tail;
    let slab = &mut arena.slab[..SLAB_BUF_LEN];
    let tel = &mut arena.telemetry;
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    macro_rules! emit_one_inl {
        ($code:expr, $wlen:expr) => {{
            let code = $code;
            let wlen = $wlen;
            if wlen != LONG {
                slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                fill += usize::from(wlen);
                if fill >= SLAB_BYTES {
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
                        tel,
                    )?;
                }
            } else {
                let word = long_word(&inline[code], spelling);
                let wl = word.len();
                if fill + wl < SLAB_BYTES {
                    slab[fill..fill + wl].copy_from_slice(word);
                    fill += wl;
                } else {
                    if flushed_bwt + fill + wl > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    spell_slice_through_slab(
                        word,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                        tel,
                    )?;
                }
            }
        }};
    }

    macro_rules! emit_pair {
        ($u0:expr, $u1:expr) => {{
            let c0 = usize::from($u0);
            let c1 = usize::from($u1);
            let l0 = lens[c0];
            let l1 = lens[c1];
            if (l0 | l1) < 32 {
                let dst: &mut [u8; 64] = (&mut slab[fill..fill + 64]).try_into().unwrap();
                dst[0..INLINE].copy_from_slice(&inline[c0]);
                let o1 = usize::from(l0 & 31);
                dst[o1..o1 + INLINE].copy_from_slice(&inline[c1]);
                fill += o1 + usize::from(l1 & 31);
                if fill >= SLAB_BYTES {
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
                        tel,
                    )?;
                }
            } else {
                emit_one_inl!(c0, l0);
                emit_one_inl!(c1, l1);
            }
        }};
    }

    if !REV {
        for &seg in cycle_segs {
            let mut idx = seg_head[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                let codes = &tape[s..s + usize::from(run.len)];
                let (pairs, rem) = codes.as_chunks::<2>();
                for &[u0, u1] in pairs {
                    emit_pair!(u0, u1);
                }
                for &u in rem {
                    let c = usize::from(u);
                    emit_one_inl!(c, lens[c]);
                }
                idx = run.next;
            }
        }
    } else {
        for &seg in cycle_segs.iter().rev() {
            let mut idx = seg_tail[usize::from(seg)];
            while idx != RUN_NONE {
                let run = run_pool[idx as usize];
                let s = run.start as usize;
                let codes = &tape[s..s + usize::from(run.len)];
                let mut rchunks = codes.rchunks_exact(2);
                for pair in rchunks.by_ref() {
                    emit_pair!(pair[1], pair[0]);
                }
                for &u in rchunks.remainder().iter().rev() {
                    let c = usize::from(u);
                    emit_one_inl!(c, lens[c]);
                }
                idx = run.prev;
            }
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
        tel,
    )?;
    Ok(!crc)
}

fn repeat_period(n: usize, out: &mut Vec<u8>) {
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
    arena: &mut CycleV2Arena,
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
