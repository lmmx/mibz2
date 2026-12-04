#![forbid(unsafe_code)]
//! Denser-Anchor (`A=32, K=12, SLAB=16 KiB`) Cycle-Ordered Chase + Spelling Engine supporting:
//! - `ChaseMode::BufCopy`: exact `#2391` `chase_buf` (`8 KiB`) + `tape.extend_from_slice` control.
//! - `ChaseMode::DirectTape` (M2): zero `chase_buf` (`-8 KiB` heap), chases `K` lanes directly
//!   into contiguous `K * CHASE_BATCH` slices of pre-sized `arena.tape`, with zero-copy on full
//!   batches (~93%) and L1d-hot in-place compaction on rare anchor-hit batches (~7%, zero slack).
//! - `SpellMode::Dual2Inl16`: exact `#2391` `V2_a32_k12_dual2inl` (`inline16` + `lens`).
//! - `SpellMode::Packed32PostPass`: exact `V3B` (`PackedWord32` + inline 32B-chunk `LONG`, packed
//!   post-pass from `inline16` + `lens` + `spelling`).
//! - `SpellMode::Packed32Direct` (M1b): `V3B` reading `words32` + `+32B`-padded `spelling` emitted
//!   directly by `induced_aos4_packed32` (zero post-pass, zero `inline16`/`lens`).
//! - `SpellMode::Packed32Dual2Direct`: 2-wide `(l0|l1) < 32` direct `PackedWord32` ablation.

use super::{emit, emit_words32, long_word, long_word32, INLINE, LONG};
use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const MAX_ANCHORS: usize = 64;
const CHASE_BATCH: usize = 256;
const MAX_LANES: usize = 12;
const SLAB: usize = 16_384;
/// Headroom for 2-wide 32-byte inline writes (`2 * 32 + 32 = 96` -> `144` bytes).
const SLAB_PAD: usize = 144;
const SLAB_BUF_LEN: usize = SLAB + SLAB_PAD;
const RUN_NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChaseMode {
    BufCopy,
    DirectTape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellMode {
    Dual2Inl16,
    Packed32PostPass,
    Packed32Direct,
    Packed32Dual2Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleWalkMode {
    pub anchors: u16,
    pub lanes: u8,
    pub chase: ChaseMode,
    pub spell: SpellMode,
}

impl CycleWalkMode {
    pub const C1_2391_DUAL2INL: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::BufCopy,
        spell: SpellMode::Dual2Inl16,
    };
    pub const C2_PRIOR_P32_POST: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::BufCopy,
        spell: SpellMode::Packed32PostPass,
    };
    pub const DIRECT_P32_BUFCOPY: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::BufCopy,
        spell: SpellMode::Packed32Direct,
    };
    pub const DIRECT_TAPE_P32_POST: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::DirectTape,
        spell: SpellMode::Packed32PostPass,
    };
    pub const DIRECT_TAPE_DIRECT_P32: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::DirectTape,
        spell: SpellMode::Packed32Direct,
    };
    pub const DIRECT_TAPE_DUAL2_P32: Self = Self {
        anchors: 32,
        lanes: 12,
        chase: ChaseMode::DirectTape,
        spell: SpellMode::Packed32Dual2Direct,
    };
}

#[inline]
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide
        && m >= MIN_ROWS
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

#[derive(Clone, Copy, Debug)]
struct TapeRun {
    start: u32,
    len: u16,
    next: u32,
}

pub(super) struct TapeArena {
    tape: Vec<u16>,
    run_pool: Vec<TapeRun>,
    seg_head: [u32; MAX_ANCHORS],
    seg_tail: [u32; MAX_ANCHORS],
    /// Lazily allocated ONLY for `ChaseMode::BufCopy` (`0 B` under `ChaseMode::DirectTape`).
    chase_buf: Option<Box<[[u16; CHASE_BATCH]; MAX_LANES]>>,
    slab: Box<[u8; SLAB_BUF_LEN]>,
    fallback_bwt: Vec<u8>,
    /// Post-pass `words32` scratch used ONLY by `SpellMode::Packed32PostPass` (`0 B` under direct).
    words32_post: Vec<[u8; 32]>,
    spelling_padded: Vec<u8>,
}

impl Default for TapeArena {
    fn default() -> Self {
        Self {
            tape: Vec::new(),
            run_pool: Vec::new(),
            seg_head: [RUN_NONE; MAX_ANCHORS],
            seg_tail: [RUN_NONE; MAX_ANCHORS],
            chase_buf: None,
            slab: Box::new([0u8; SLAB_BUF_LEN]),
            fallback_bwt: Vec::new(),
            words32_post: Vec::new(),
            spelling_padded: Vec::new(),
        }
    }
}

impl TapeArena {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.tape.capacity() * 2
            + self.run_pool.capacity() * std::mem::size_of::<TapeRun>()
            + 2 * MAX_ANCHORS * 4
            + if self.chase_buf.is_some() {
                MAX_LANES * CHASE_BATCH * 2
            } else {
                0
            }
            + SLAB_BUF_LEN
            + self.fallback_bwt.capacity()
            + self.words32_post.capacity() * 32
            + self.spelling_padded.capacity()
    }

    pub(super) fn tape_bytes(&self) -> usize {
        self.tape.capacity() * 2
    }

    fn reset_bufcopy(&mut self, m: usize, anchors: usize) {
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
        if self.chase_buf.is_none() {
            self.chase_buf = Some(Box::new([[0u16; CHASE_BATCH]; MAX_LANES]));
        }
    }

    fn reset_direct(&mut self, m: usize, anchors: usize, max_lanes: usize) {
        // Pre-size once monotonically with reserve_exact (no geometric doubling) so steady-state
        // blocks incur zero `memset` and zero `push` at exact `m + K*CHASE_BATCH` capacity.
        let need = m + max_lanes * CHASE_BATCH + 16;
        if self.tape.len() < need {
            if self.tape.capacity() < need {
                self.tape.reserve_exact(need - self.tape.len());
            }
            self.tape.resize(need, 0);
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

    fn pack_postpass(&mut self, inline16: &[[u8; INLINE]], lens: &[u8], spelling: &[u8]) {
        self.words32_post.clear();
        self.words32_post.reserve(lens.len());
        for (i, &l) in lens.iter().enumerate() {
            let mut w = [0u8; 32];
            if l == LONG {
                let s = long_word(&inline16[i], spelling);
                if s.len() < 32 {
                    w[..s.len()].copy_from_slice(s);
                    w[31] = s.len() as u8;
                } else {
                    w[..8].copy_from_slice(&inline16[i][..8]);
                    w[31] = LONG;
                }
            } else {
                w[..INLINE].copy_from_slice(&inline16[i]);
                w[31] = l;
            }
            self.words32_post.push(w);
        }
        self.spelling_padded.clear();
        self.spelling_padded.reserve(spelling.len() + 32);
        self.spelling_padded.extend_from_slice(spelling);
        self.spelling_padded.extend_from_slice(&[0u8; 32]);
    }
}

#[inline(always)]
fn anchor_index_o1(end: u32, mark: u32, m: u32, anchors: &[u32]) -> Option<usize> {
    let a = anchors.len() as u64;
    let m64 = m as u64;
    let delta = if end >= mark {
        (end - mark) as u64
    } else {
        (end + m - mark) as u64
    };
    let est = ((delta * a) / m64) as usize;
    if est < anchors.len() && anchors[est] == end {
        return Some(est);
    }
    if est + 1 < anchors.len() && anchors[est + 1] == end {
        return Some(est + 1);
    }
    if est > 0 && anchors[est - 1] == end {
        return Some(est - 1);
    }
    anchors.iter().position(|&x| x == end)
}

#[derive(Clone, Copy)]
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
    let f = slab.len();
    if f < 6 {
        return None;
    }
    let lo = f.saturating_sub(32).max(4);
    let mut k = f - 1;
    while k >= lo {
        if slab[k] != slab[k - 1]
            && !(slab[k - 1] == slab[k - 2]
                && slab[k - 2] == slab[k - 3]
                && slab[k - 3] == slab[k - 4])
        {
            return Some(k);
        }
        k -= 1;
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
    while i < n {
        if state.is_clean() && is_last {
            rle::unrle(&chunk[i..], out, kernels)?;
            *crc = crc::update_with(*crc, &out[prev_out..], kernels);
            return Ok(());
        }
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

/// Control `BufCopy` leaf: chases into `chase_buf[0..K]`.
#[inline(never)]
fn chase_batch_bufcopy<const K: usize>(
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

/// M2 `DirectTapeChase` leaf: chases `K` lanes directly into contiguous `&mut tape[base..]`
/// slices (`as_chunks_mut::<CHASE_BATCH>()`), eliminating `chase_buf` and full-batch copies.
#[inline(never)]
fn chase_batch_direct<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    dst: &mut [u16],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    assert!(dst.len() >= K * CHASE_BATCH);
    let (lanes_dst, _) = dst.as_chunks_mut::<CHASE_BATCH>();
    let lanes_dst = &mut lanes_dst[..K];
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
            lanes_dst[i][p] = (e[i] >> bits) as u16;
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
    tape_pos: usize,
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
    fn push_seg_code_bufcopy(&mut self, seg: u16, code: u16) {
        let s = usize::from(seg);
        let start = self.arena.tape.len() as u32;
        self.arena.tape.push(code);
        self.arena.append_seg_run(s, start, 1);
        self.seg_steps[s] += 1;
    }

    #[inline(always)]
    fn push_seg_code_direct(&mut self, seg: u16, code: u16) {
        let s = usize::from(seg);
        let pos = self.tape_pos;
        if pos >= self.arena.tape.len() {
            self.arena.tape.resize(pos + CHASE_BATCH, 0);
        }
        self.arena.tape[pos] = code;
        self.tape_pos = pos + 1;
        self.arena.append_seg_run(s, pos as u32, 1);
        self.seg_steps[s] += 1;
    }

    fn start<const DIRECT: bool>(&mut self, lane: &mut ChaseLane) -> bool {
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
            if DIRECT {
                self.push_seg_code_direct(seg, code);
            } else {
                self.push_seg_code_bufcopy(seg, code);
            }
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
    fn run_bufcopy<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> bool {
        let lanes = &mut lanes[..K];
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut hit = false;

        loop {
            let rem_iters = (self.m - self.steps) / K;
            if rem_iters == 0 {
                break;
            }
            let batch = rem_iters.min(CHASE_BATCH);
            let buf = self.arena.chase_buf.as_mut().unwrap();
            let (p, h) = chase_batch_bufcopy::<K>(
                self.edges,
                &mut j,
                &mut buf[..K],
                self.bits,
                self.mask,
                batch,
            );
            hit = h;
            if p > 0 {
                self.steps += K * p;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    let start = self.arena.tape.len() as u32;
                    let src = &self.arena.chase_buf.as_ref().unwrap()[i][..p];
                    self.arena.tape.extend_from_slice(src);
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
        hit || (0..K).any(|i| self.edges[j[i] as usize] & TAG != 0)
    }

    #[inline(never)]
    fn run_direct<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> bool {
        let lanes = &mut lanes[..K];
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut hit = false;

        loop {
            let rem_iters = (self.m - self.steps) / K;
            if rem_iters == 0 {
                break;
            }
            let batch = rem_iters.min(CHASE_BATCH);
            let base = self.tape_pos;
            let need = base + K * CHASE_BATCH;
            if self.arena.tape.len() < need {
                self.arena.tape.resize(need, 0);
            }
            let dst = &mut self.arena.tape[base..need];
            let (p, h) =
                chase_batch_direct::<K>(self.edges, &mut j, dst, self.bits, self.mask, batch);
            hit = h;
            if p == CHASE_BATCH {
                // Full batch (~93%): ZERO copy, record direct offsets straight into `tape`.
                self.steps += K * CHASE_BATCH;
                self.tape_pos = base + K * CHASE_BATCH;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    self.arena.append_seg_run(
                        s,
                        (base + i * CHASE_BATCH) as u32,
                        CHASE_BATCH as u16,
                    );
                    self.seg_steps[s] += CHASE_BATCH;
                }
            } else if p > 0 {
                // Rare partial anchor-hit batch (~7%): compact lanes 1..K inside L1d-hot slice -> 0 slack.
                let slice = &mut self.arena.tape[base..need];
                for i in 1..K {
                    slice.copy_within(i * CHASE_BATCH..i * CHASE_BATCH + p, i * p);
                }
                self.steps += K * p;
                self.tape_pos = base + K * p;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    self.arena
                        .append_seg_run(s, (base + i * p) as u32, p as u16);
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

/// Phase-B helper: exact `#2391` `Dual2Inl` leaf over `inline16` + `lens`.
#[inline(never)]
fn spell_dual2inl_leaf(
    codes: &[u16],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i + 2 <= clen && f < SLAB {
        let c0 = usize::from(codes[i]);
        let c1 = usize::from(codes[i + 1]);
        let l0 = lens[c0];
        let l1 = lens[c1];
        if (l0 | l1) < 32 {
            let s = &mut slab[f..f + 64];
            let l0u = usize::from(l0);
            s[..INLINE].copy_from_slice(&inline[c0]);
            s[l0u..l0u + INLINE].copy_from_slice(&inline[c1]);
            f += l0u + usize::from(l1);
            i += 2;
        } else {
            if l0 != LONG {
                slab[f..f + INLINE].copy_from_slice(&inline[c0]);
                f += usize::from(l0);
                i += 1;
            } else {
                let word = long_word(&inline[c0], spelling);
                if f + word.len() < SLAB {
                    slab[f..f + word.len()].copy_from_slice(word);
                    f += word.len();
                    i += 1;
                } else {
                    break;
                }
            }
            if f < SLAB {
                if l1 != LONG {
                    slab[f..f + INLINE].copy_from_slice(&inline[c1]);
                    f += usize::from(l1);
                    i += 1;
                } else {
                    let word = long_word(&inline[c1], spelling);
                    if f + word.len() < SLAB {
                        slab[f..f + word.len()].copy_from_slice(word);
                        f += word.len();
                        i += 1;
                    } else {
                        break;
                    }
                }
            }
        }
    }
    while i < clen && f < SLAB {
        let c = usize::from(codes[i]);
        let l = lens[c];
        if l != LONG {
            slab[f..f + INLINE].copy_from_slice(&inline[c]);
            f += usize::from(l);
            i += 1;
        } else {
            let word = long_word(&inline[c], spelling);
            if f + word.len() < SLAB {
                slab[f..f + word.len()].copy_from_slice(word);
                f += word.len();
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

/// Phase-B helper: `V3B` 14-instruction zero-call `PackedWord32` + inline 32B-chunk `LONG` leaf.
#[inline(never)]
fn spell_p32_chunklong_leaf(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i < clen && f < SLAB {
        let w = &words32[usize::from(codes[i])];
        let wl = w[31];
        if wl < 32 {
            slab[f..f + 32].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

/// Phase-B ablation: 2-wide `PackedWord32` (`(l0|l1) < 32`) + inline 32B-chunk `LONG` leaf.
#[inline(never)]
fn spell_p32_dual2_leaf(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i + 2 <= clen && f < SLAB {
        let w0 = &words32[usize::from(codes[i])];
        let w1 = &words32[usize::from(codes[i + 1])];
        let l0 = w0[31];
        let l1 = w1[31];
        if (l0 | l1) < 32 {
            let s = &mut slab[f..f + 64];
            let l0u = usize::from(l0);
            s[..32].copy_from_slice(w0);
            s[l0u..l0u + 32].copy_from_slice(w1);
            f += l0u + usize::from(l1);
            i += 2;
        } else {
            break;
        }
    }
    if i < clen && f < SLAB {
        *fill = f;
        let adv = spell_p32_chunklong_leaf(&codes[i..], words32, spelling, slab, fill);
        return i + adv;
    }
    *fill = f;
    i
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

#[allow(clippy::too_many_arguments)]
fn spell_cycle_dual2inl(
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
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let slab = &mut arena.slab[..];
    out.clear();

    loop {
        for &seg in cycle_segs {
            let mut ridx = arena.seg_head[usize::from(seg)];
            while ridx != RUN_NONE {
                let run = arena.run_pool[ridx as usize];
                let mut codes =
                    &arena.tape[run.start as usize..run.start as usize + usize::from(run.len)];
                while !codes.is_empty() {
                    let adv = spell_dual2inl_leaf(codes, inline, lens, spelling, slab, &mut fill);
                    codes = &codes[adv..];
                    if codes.is_empty() {
                        break;
                    }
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
                    } else {
                        let c = usize::from(codes[0]);
                        codes = &codes[1..];
                        let word = long_word(&inline[c], spelling);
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
                        )?;
                    }
                }
                ridx = run.next;
            }
        }
        if !is_periodic || flushed_bwt + fill >= n {
            break;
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

#[allow(clippy::too_many_arguments)]
fn spell_cycle_p32<const DUAL2: bool>(
    cycle_segs: &[u16],
    is_periodic: bool,
    words32: &[[u8; 32]],
    spelling: &[u8],
    n: usize,
    tape: &[u16],
    run_pool: &[TapeRun],
    seg_head: &[u32; MAX_ANCHORS],
    slab: &mut [u8],
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    out.clear();

    loop {
        for &seg in cycle_segs {
            let mut ridx = seg_head[usize::from(seg)];
            while ridx != RUN_NONE {
                let run = run_pool[ridx as usize];
                let mut codes =
                    &tape[run.start as usize..run.start as usize + usize::from(run.len)];
                while !codes.is_empty() {
                    let adv = if DUAL2 {
                        spell_p32_dual2_leaf(codes, words32, spelling, slab, &mut fill)
                    } else {
                        spell_p32_chunklong_leaf(codes, words32, spelling, slab, &mut fill)
                    };
                    codes = &codes[adv..];
                    if codes.is_empty() {
                        break;
                    }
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
                    } else {
                        let w = &words32[usize::from(codes[0])];
                        codes = &codes[1..];
                        let word = long_word32(w, spelling);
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
                        )?;
                    }
                }
                ridx = run.next;
            }
        }
        if !is_periodic || flushed_bwt + fill >= n {
            break;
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

#[allow(clippy::too_many_arguments)]
fn fallback_emit_rle_crc(
    direct_p32: bool,
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    arena.fallback_bwt.clear();
    if direct_p32 {
        emit_words32(
            edges,
            &[],
            spelling,
            words32,
            n,
            mark,
            bits,
            &mut arena.fallback_bwt,
        );
    } else {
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
    }
    out.clear();
    rle::unrle(&arena.fallback_bwt, out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_cycle_rle_crc(
    mode: CycleWalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let direct_p32 = matches!(
        mode.spell,
        SpellMode::Packed32Direct | SpellMode::Packed32Dual2Direct
    );
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let num_anchors = usize::from(mode.anchors).min(MAX_ANCHORS);
    let max_lanes = usize::from(mode.lanes).min(MAX_LANES).min(num_anchors);

    let mut anchors = [0u32; MAX_ANCHORS];
    for (k, slot) in anchors.iter_mut().take(num_anchors).enumerate() {
        let a = mark as u64 + (k as u64 * m as u64) / num_anchors as u64;
        *slot = (a % m as u64) as u32;
    }
    let anchors_slice = &anchors[..num_anchors];
    for &a in anchors_slice {
        edges[a as usize] |= TAG;
    }

    match mode.chase {
        ChaseMode::BufCopy => arena.reset_bufcopy(m, num_anchors),
        ChaseMode::DirectTape => arena.reset_direct(m, num_anchors, max_lanes),
    }

    let mut ends = [u32::MAX; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let bad = {
        let mut c = Chase {
            edges,
            bits,
            mask: (1 << bits) - 1,
            m,
            steps: 0,
            tape_pos: 0,
            num_anchors,
            anchors: anchors_slice,
            ends: &mut ends[..num_anchors],
            seg_steps: &mut seg_steps[..num_anchors],
            next: 0,
            bad: false,
            arena,
        };
        let mut lanes: Vec<ChaseLane> = Vec::with_capacity(max_lanes);
        match mode.chase {
            ChaseMode::BufCopy => {
                for _ in 0..max_lanes {
                    let mut lane = ChaseLane { j: 0, seg: 0 };
                    if c.start::<false>(&mut lane) {
                        lanes.push(lane);
                    }
                }
                while !lanes.is_empty() && !c.bad {
                    let ok = match lanes.len() {
                        12 => c.run_bufcopy::<12>(&mut lanes),
                        11 => c.run_bufcopy::<11>(&mut lanes),
                        10 => c.run_bufcopy::<10>(&mut lanes),
                        9 => c.run_bufcopy::<9>(&mut lanes),
                        8 => c.run_bufcopy::<8>(&mut lanes),
                        7 => c.run_bufcopy::<7>(&mut lanes),
                        6 => c.run_bufcopy::<6>(&mut lanes),
                        5 => c.run_bufcopy::<5>(&mut lanes),
                        4 => c.run_bufcopy::<4>(&mut lanes),
                        3 => c.run_bufcopy::<3>(&mut lanes),
                        2 => c.run_bufcopy::<2>(&mut lanes),
                        _ => c.run_bufcopy::<1>(&mut lanes),
                    };
                    if !ok {
                        c.bad = true;
                        break;
                    }
                    let mut i = 0;
                    while i < lanes.len() {
                        if c.hit(&lanes[i]) && !c.start::<false>(&mut lanes[i]) {
                            lanes.swap_remove(i);
                            continue;
                        }
                        i += 1;
                    }
                }
            }
            ChaseMode::DirectTape => {
                for _ in 0..max_lanes {
                    let mut lane = ChaseLane { j: 0, seg: 0 };
                    if c.start::<true>(&mut lane) {
                        lanes.push(lane);
                    }
                }
                while !lanes.is_empty() && !c.bad {
                    let ok = match lanes.len() {
                        12 => c.run_direct::<12>(&mut lanes),
                        11 => c.run_direct::<11>(&mut lanes),
                        10 => c.run_direct::<10>(&mut lanes),
                        9 => c.run_direct::<9>(&mut lanes),
                        8 => c.run_direct::<8>(&mut lanes),
                        7 => c.run_direct::<7>(&mut lanes),
                        6 => c.run_direct::<6>(&mut lanes),
                        5 => c.run_direct::<5>(&mut lanes),
                        4 => c.run_direct::<4>(&mut lanes),
                        3 => c.run_direct::<3>(&mut lanes),
                        2 => c.run_direct::<2>(&mut lanes),
                        _ => c.run_direct::<1>(&mut lanes),
                    };
                    if !ok {
                        c.bad = true;
                        break;
                    }
                    let mut i = 0;
                    while i < lanes.len() {
                        if c.hit(&lanes[i]) && !c.start::<true>(&mut lanes[i]) {
                            lanes.swap_remove(i);
                            continue;
                        }
                        i += 1;
                    }
                }
            }
        }
        c.bad
    };
    for &a in anchors_slice {
        edges[a as usize] &= !TAG;
    }

    if bad {
        return fallback_emit_rle_crc(
            direct_p32, edges, spelling, inline, lens, words32, n, mark, bits, arena, out, kernels,
        );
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
    if !closed || cycle_steps == 0 || cycle_steps > m {
        return fallback_emit_rle_crc(
            direct_p32, edges, spelling, inline, lens, words32, n, mark, bits, arena, out, kernels,
        );
    }

    let is_periodic = cycle_steps < m;
    let res = match mode.spell {
        SpellMode::Dual2Inl16 => spell_cycle_dual2inl(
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
        SpellMode::Packed32PostPass => {
            arena.pack_postpass(inline, lens, spelling);
            spell_cycle_p32::<false>(
                &cycle_segs[..num_cycle],
                is_periodic,
                &arena.words32_post,
                &arena.spelling_padded,
                n,
                &arena.tape,
                &arena.run_pool,
                &arena.seg_head,
                &mut arena.slab[..],
                out,
                kernels,
            )
        }
        SpellMode::Packed32Direct => spell_cycle_p32::<false>(
            &cycle_segs[..num_cycle],
            is_periodic,
            words32,
            spelling,
            n,
            &arena.tape,
            &arena.run_pool,
            &arena.seg_head,
            &mut arena.slab[..],
            out,
            kernels,
        ),
        SpellMode::Packed32Dual2Direct => spell_cycle_p32::<true>(
            &cycle_segs[..num_cycle],
            is_periodic,
            words32,
            spelling,
            n,
            &arena.tape,
            &arena.run_pool,
            &arena.seg_head,
            &mut arena.slab[..],
            out,
            kernels,
        ),
    };
    match res {
        Ok(c) => Ok(c),
        Err(PhaseBErr::Rle(e)) => Err(e),
        Err(PhaseBErr::CorruptLen) => fallback_emit_rle_crc(
            direct_p32, edges, spelling, inline, lens, words32, n, mark, bits, arena, out, kernels,
        ),
    }
}
