//! Cycle-ordered L1d-hot RLE1+CRC32 `PackedWord32` walk engine supporting:
//! - **M2 (`lifetime-overlaid-zero-memset-open-arena`)**: accepts an external `tape: &mut Vec<u16>`
//!   so `OutQ16` (Phase 1–2) and `tape` (Phase 3–4) share ONE L2/L3-hot `Vec<u16>` with zero
//!   separate tape allocation.
//! - **M3 (`bounds-free-padded-chase-composed-open`)**: power-of-2-safe `chase_batch_masked::<K>`
//!   indexing `edges[(jj[i] & mask) as usize]` after a single entry `assert!(edges.len() > mask)`
//!   so LLVM eliminates all `K` per-step bounds checks under `#![forbid(unsafe_code)]`.
//! - **`PackedWord32` (`[u8; 32]`) + zero-`memcpy` inline 32B-chunk `LONG` speller** (`Single`
//!   and `Dual2`, `SLAB ∈ {8, 16} KiB`).

#![forbid(unsafe_code)]

use std::time::Instant;

use mibz2::{crc, rle, ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 512;
const MAX_ANCHORS: usize = 64;
const MAX_LANES: usize = 12;
const CHASE_BATCH: usize = 256;
const SLAB_PAD: usize = 64;
const MAX_SLAB_BYTES: usize = 16 * 1024;
const NONE_RUN: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellLeaf {
    /// 1-wide `PackedWord32` (`1..=31 B` inline) + inline 32B-chunk `LONG`.
    P32Single,
    /// 2-wide `PackedWord32` (`(t0|t1)<32` dual YMM store) + inline 32B-chunk `LONG`.
    P32Dual2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleConfig {
    pub anchors: u8,
    pub lanes: u8,
    pub slab_bytes: usize,
    pub leaf: SpellLeaf,
    pub masked_chase: bool,
}

impl CycleConfig {
    pub const DEFAULT_A32_K12_S16: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16 * 1024,
        leaf: SpellLeaf::P32Single,
        masked_chase: false,
    };

    pub const MASKED_A32_K12_S16: Self = Self {
        anchors: 32,
        lanes: 12,
        slab_bytes: 16 * 1024,
        leaf: SpellLeaf::P32Single,
        masked_chase: true,
    };
}

#[derive(Clone, Copy, Default, Debug)]
pub struct PhaseTiming {
    pub phase_a_ns: u64,
    pub phase_b_ns: u64,
}

#[inline(always)]
pub(super) fn fits(words: usize, m: u32, bits: u32) -> bool {
    m >= MIN_ROWS && words <= (u16::MAX as usize) + 1 && words <= (1usize << (31 - bits))
}

#[derive(Clone, Copy, Default)]
struct SegRun {
    start: u32,
    len: u16,
    next: u32,
}

/// Small metadata arena for Phase A/B (note: the large `u16` tape lives OUTSIDE `TapeMeta`
/// when M2 overlays it onto `Kernel.shared_u16`, or inside `TapeArena.own_tape` in controls).
pub(super) struct TapeMeta {
    seg_head: [u32; MAX_ANCHORS],
    seg_tail: [u32; MAX_ANCHORS],
    run_pool: Vec<SegRun>,
    chase_buf: [[u16; CHASE_BATCH]; MAX_LANES],
    slab: Vec<u8>,
}

impl Default for TapeMeta {
    fn default() -> Self {
        Self {
            seg_head: [NONE_RUN; MAX_ANCHORS],
            seg_tail: [NONE_RUN; MAX_ANCHORS],
            run_pool: Vec::new(),
            chase_buf: [[0u16; CHASE_BATCH]; MAX_LANES],
            slab: Vec::new(),
        }
    }
}

impl TapeMeta {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.run_pool.capacity() * std::mem::size_of::<SegRun>()
            + self.slab.capacity()
            + std::mem::size_of_val(&self.chase_buf)
    }

    fn reset(&mut self, tape: &mut Vec<u16>, m: usize, anchors: usize, slab_bytes: usize) {
        if tape.len() < m {
            if tape.capacity() < m {
                tape.reserve_exact(m - tape.len());
            }
            tape.resize(m, 0);
        }
        self.run_pool.clear();
        let est_runs = m / CHASE_BATCH + anchors * 3 + 16;
        if self.run_pool.capacity() < est_runs {
            self.run_pool
                .reserve_exact(est_runs - self.run_pool.capacity());
        }
        for s in 0..anchors {
            self.seg_head[s] = NONE_RUN;
            self.seg_tail[s] = NONE_RUN;
        }
        let need_slab = slab_bytes.min(MAX_SLAB_BYTES) + SLAB_PAD;
        if self.slab.len() < need_slab {
            if self.slab.capacity() < need_slab {
                self.slab.reserve_exact(need_slab - self.slab.len());
            }
            self.slab.resize(need_slab, 0);
        }
    }

    #[inline(always)]
    fn append_seg_run(&mut self, seg: usize, start: u32, len: u16) {
        let idx = self.run_pool.len() as u32;
        self.run_pool.push(SegRun {
            start,
            len,
            next: NONE_RUN,
        });
        let tail = self.seg_tail[seg];
        if tail == NONE_RUN {
            self.seg_head[seg] = idx;
        } else {
            self.run_pool[tail as usize].next = idx;
        }
        self.seg_tail[seg] = idx;
    }
}

#[inline(always)]
fn anchor_index_o1(end: u32, mark: u32, m: u32, anchors: &[u32]) -> Option<usize> {
    let a = anchors.len() as u64;
    let d = if end >= mark {
        end - mark
    } else {
        end + m - mark
    } as u64;
    let m64 = m as u64;
    let mut k = (d * a / m64) as usize;
    if k < anchors.len() && anchors[k] == end {
        return Some(k);
    }
    k += 1;
    if k < anchors.len() && anchors[k] == end {
        return Some(k);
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

/// Control `K`-lane chase leaf (exact-`m` slice, `K` bounds checks per step).
#[inline(never)]
fn chase_batch_plain<const K: usize>(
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

/// M3: Compile-time-`BITS` bounds-check-free `K`-lane chase leaf under `#![forbid(unsafe_code)]`.
///
/// With `const BITS: u32`, `const MASK: u32 = (1u32 << BITS) - 1` is a compile-time power-of-2
/// mask: `assert!(edges.len() > MASK as usize)` proves `(jj[i] & MASK) as usize < edges.len()`
/// for all `K` lanes, eliminating all `K` per-step bounds checks, replacing variable `shr %cl`
/// (3 uops + `%cl` reload) with 1-uop immediate `shr $BITS`, and freeing the mask register.
#[inline(never)]
pub fn chase_batch_const<const K: usize, const BITS: u32>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
    batch: usize,
) -> (usize, bool) {
    const {
        assert!(BITS >= 1 && BITS <= 20);
    }
    let mask: u32 = (1u32 << BITS) - 1;
    let table: &[u32] = &edges[..=(mask as usize)];
    let batch = batch.min(CHASE_BATCH);
    let buf = &mut buf[..K];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| table[(jj[i] & mask) as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            buf[i][p] = (e[i] >> BITS) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

#[inline(always)]
fn chase_batch_masked<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    match bits {
        15 => chase_batch_const::<K, 15>(edges, j, buf, batch),
        16 => chase_batch_const::<K, 16>(edges, j, buf, batch),
        17 => chase_batch_const::<K, 17>(edges, j, buf, batch),
        18 => chase_batch_const::<K, 18>(edges, j, buf, batch),
        19 => chase_batch_const::<K, 19>(edges, j, buf, batch),
        _ => chase_batch_plain::<K>(edges, j, buf, bits, mask, batch),
    }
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
    masked: bool,
    meta: &'a mut TapeMeta,
    tape: &'a mut [u16],
    tape_len: usize,
}

impl Chase<'_> {
    #[inline(always)]
    fn push_seg_code(&mut self, seg: u16, code: u16) {
        let s = usize::from(seg);
        let start = self.tape_len as u32;
        self.tape[self.tape_len] = code;
        self.tape_len += 1;
        self.meta.append_seg_run(s, start, 1);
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
            let (p, h) = if self.masked {
                chase_batch_masked::<K>(
                    self.edges,
                    &mut j,
                    &mut self.meta.chase_buf[..K],
                    self.bits,
                    self.mask,
                    batch,
                )
            } else {
                chase_batch_plain::<K>(
                    self.edges,
                    &mut j,
                    &mut self.meta.chase_buf[..K],
                    self.bits,
                    self.mask,
                    batch,
                )
            };
            hit = h;
            if p > 0 {
                self.steps += K * p;
                for (i, lane) in lanes.iter().enumerate() {
                    let s = usize::from(lane.seg);
                    let start = self.tape_len;
                    self.tape[start..start + p].copy_from_slice(&self.meta.chase_buf[i][..p]);
                    self.tape_len = start + p;
                    self.meta.append_seg_run(s, start as u32, p as u16);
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

/// 1-wide `PackedWord32` (`1..=31 B` inline in 1 YMM store) + zero-`memcpy` 32B-chunk `LONG`.
#[inline(never)]
pub fn spell_p32_single_leaf<const SLAB: usize>(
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

/// 2-wide `PackedWord32` (`(t0|t1)<32` dual YMM store) + zero-`memcpy` 32B-chunk `LONG`.
#[inline(never)]
pub fn spell_p32_dual2_leaf<const SLAB: usize>(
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
    while i + 1 < clen && f < SLAB {
        let w0 = &words32[usize::from(codes[i])];
        let w1 = &words32[usize::from(codes[i + 1])];
        let t0 = w0[31];
        let t1 = w1[31];
        if (t0 | t1) < 32 {
            let dst: &mut [u8; 64] = (&mut slab[f..f + 64]).try_into().unwrap();
            dst[0..32].copy_from_slice(w0);
            let o1 = usize::from(t0 & 31);
            dst[o1..o1 + 32].copy_from_slice(w1);
            f += o1 + usize::from(t1 & 31);
            i += 2;
        } else if t0 < 32 {
            slab[f..f + 32].copy_from_slice(w0);
            f += usize::from(t0);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w0[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w0[4..8].try_into().unwrap()) as usize;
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

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab<const SLAB: usize>(
    mut bytes: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    while !bytes.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
            continue;
        }
        let take = bytes.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&bytes[..take]);
        *fill += take;
        bytes = &bytes[take..];
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
        }
    }
    Ok(())
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_p32_cycle<const SLAB: usize, const DUAL2: bool>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    meta: &mut TapeMeta,
    tape: &[u16],
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.clear();
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let slab = &mut meta.slab[..SLAB + SLAB_PAD];

    if is_periodic {
        let mut period_bytes = 0usize;
        for &seg in cycle_segs {
            let mut ridx = meta.seg_head[usize::from(seg)];
            while ridx != NONE_RUN {
                let run = meta.run_pool[ridx as usize];
                let slice = &tape[run.start as usize..run.start as usize + usize::from(run.len)];
                for &code in slice {
                    let w = &words32[usize::from(code)];
                    let wl = w[31];
                    let bytes: &[u8] = if wl < 32 {
                        &w[..usize::from(wl)]
                    } else {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        &spelling[start..end]
                    };
                    period_bytes += bytes.len();
                    if period_bytes > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    spell_slice_through_slab::<SLAB>(
                        bytes,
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
                ridx = run.next;
            }
        }
        if period_bytes == 0 || !n.is_multiple_of(period_bytes) {
            return Err(PhaseBErr::CorruptLen);
        }
        let reps = n / period_bytes;
        for _ in 1..reps {
            for &seg in cycle_segs {
                let mut ridx = meta.seg_head[usize::from(seg)];
                while ridx != NONE_RUN {
                    let run = meta.run_pool[ridx as usize];
                    let slice =
                        &tape[run.start as usize..run.start as usize + usize::from(run.len)];
                    for &code in slice {
                        let w = &words32[usize::from(code)];
                        let wl = w[31];
                        let bytes: &[u8] = if wl < 32 {
                            &w[..usize::from(wl)]
                        } else {
                            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                            &spelling[start..end]
                        };
                        spell_slice_through_slab::<SLAB>(
                            bytes,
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
                    ridx = run.next;
                }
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
        if flushed_bwt != n {
            return Err(PhaseBErr::CorruptLen);
        }
        return Ok(!crc);
    }

    for &seg in cycle_segs {
        let mut ridx = meta.seg_head[usize::from(seg)];
        while ridx != NONE_RUN {
            let run = meta.run_pool[ridx as usize];
            let slice = &tape[run.start as usize..run.start as usize + usize::from(run.len)];
            let mut off = 0usize;
            while off < slice.len() {
                let rem = &slice[off..];
                let adv = if DUAL2 {
                    spell_p32_dual2_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                } else {
                    spell_p32_single_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                };
                off += adv;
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
                if off < slice.len() && adv == 0 {
                    let w = &words32[usize::from(slice[off])];
                    let wl = w[31];
                    let bytes: &[u8] = if wl < 32 {
                        &w[..usize::from(wl)]
                    } else {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        &spelling[start..end]
                    };
                    spell_slice_through_slab::<SLAB>(
                        bytes,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                    off += 1;
                }
            }
            ridx = run.next;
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
    if flushed_bwt != n {
        return Err(PhaseBErr::CorruptLen);
    }
    Ok(!crc)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn fallback_emit_p32_rle_crc(
    edges: &[u32],
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    meta: &mut TapeMeta,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    out.clear();
    let mask = (1u32 << bits) - 1;
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let need_slab = MAX_SLAB_BYTES + SLAB_PAD;
    if meta.slab.len() < need_slab {
        meta.slab.resize(need_slab, 0);
    }
    let slab = &mut meta.slab[..16 * 1024 + SLAB_PAD];
    let mut j = mark;
    let mut total = 0usize;
    while total < n {
        let edge = edges[j as usize] & !TAG;
        let code = (edge >> bits) as usize;
        j = edge & mask;
        let w = &words32[code];
        let wl = w[31];
        let bytes: &[u8] = if wl < 32 {
            &w[..usize::from(wl)]
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            &spelling[start..end]
        };
        let take = bytes.len().min(n - total);
        if let Err(e) = spell_slice_through_slab::<16384>(
            &bytes[..take],
            slab,
            &mut fill,
            &mut flushed_bwt,
            n,
            &mut state,
            out,
            &mut crc,
            kernels,
        ) {
            return match e {
                PhaseBErr::Rle(err) => Err(err),
                PhaseBErr::CorruptLen => Ok(u32::MAX),
            };
        }
        total += take;
    }
    match flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    ) {
        Ok(()) => Ok(!crc),
        Err(PhaseBErr::Rle(err)) => Err(err),
        Err(PhaseBErr::CorruptLen) => Ok(u32::MAX),
    }
}

/// Phase A (`K`-lane chase into external `tape`) + `O(1)` cycle stitch + Phase B (`PackedWord32`
/// slab spelling + stateless-cut AVX2 RLE1 + PCLMULQDQ CRC32).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_p32_cycle_rle_crc(
    cfg: CycleConfig,
    edges: &mut Vec<u32>,
    m: usize,
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    meta: &mut TapeMeta,
    tape: &mut Vec<u16>,
    out: &mut Vec<u8>,
    kernels: Kernels,
    mut timing: Option<&mut PhaseTiming>,
) -> Result<u32, ErrorKind> {
    let t0 = if timing.is_some() {
        Some(Instant::now())
    } else {
        None
    };

    let mask = (1u32 << bits) - 1;
    let masked = cfg.masked_chase;
    if masked && edges.len() <= mask as usize {
        let need = mask as usize + 1;
        if edges.capacity() < need {
            edges.reserve_exact(need - edges.len());
        }
        edges.resize(need, 0);
    }

    let num_anchors = usize::from(cfg.anchors).clamp(1, MAX_ANCHORS);
    let mut anchors = [0u32; MAX_ANCHORS];
    for (k, slot) in anchors.iter_mut().take(num_anchors).enumerate() {
        let a = mark as u64 + (k as u64 * m as u64) / num_anchors as u64;
        *slot = (a % m as u64) as u32;
    }
    let anchors_slice = &anchors[..num_anchors];
    for &a in anchors_slice {
        edges[a as usize] |= TAG;
    }
    meta.reset(tape, m, num_anchors, cfg.slab_bytes);

    let max_lanes = usize::from(cfg.lanes).clamp(1, MAX_LANES).min(num_anchors);
    let mut ends = [u32::MAX; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let edges_view: &[u32] = if masked {
        &edges[..=mask as usize]
    } else {
        &edges[..m]
    };

    let bad = {
        let mut c = Chase {
            edges: edges_view,
            bits,
            mask,
            m,
            steps: 0,
            num_anchors,
            anchors: anchors_slice,
            ends: &mut ends[..num_anchors],
            seg_steps: &mut seg_steps[..num_anchors],
            next: 0,
            bad: false,
            masked,
            meta,
            tape: &mut tape[..m],
            tape_len: 0,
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

    for &a in anchors_slice {
        edges[a as usize] &= !TAG;
    }

    let t1 = if let Some(start) = t0 {
        let now = Instant::now();
        if let Some(tm) = timing.as_deref_mut() {
            tm.phase_a_ns += now.duration_since(start).as_nanos() as u64;
        }
        Some(now)
    } else {
        None
    };

    if bad {
        return fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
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
        return fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
        );
    }

    let is_periodic = cycle_steps < m;
    let res = match (cfg.slab_bytes, cfg.leaf) {
        (8192, SpellLeaf::P32Single) => spell_p32_cycle::<8192, false>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (8192, SpellLeaf::P32Dual2) => spell_p32_cycle::<8192, true>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (_, SpellLeaf::P32Single) => spell_p32_cycle::<16384, false>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (_, SpellLeaf::P32Dual2) => spell_p32_cycle::<16384, true>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
    };

    if let Some(start) = t1 {
        if let Some(tm) = timing {
            tm.phase_b_ns += start.elapsed().as_nanos() as u64;
        }
    }

    match res {
        Ok(c) => Ok(c),
        Err(PhaseBErr::Rle(e)) => Err(e),
        Err(PhaseBErr::CorruptLen) => fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
        ),
    }
}
