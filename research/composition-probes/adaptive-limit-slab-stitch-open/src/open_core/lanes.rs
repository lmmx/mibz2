#![forbid(unsafe_code)]
//! Bounded-slab 4-lane forward emission walk (`<= 80 KiB/worker` total arena):
//! - `EmitMode::StandardStitch`: shipped in-place `4 KiB` chunk permutation + backward tail shift
//!   into `bwt_out` (matched `C1_v2b` control).
//! - `EmitMode::FusedSlabRleCrc`: skips both full-block `copy_within` stitch passes (`chunk_perm`
//!   and `backward_shift`) and `order`/`visited` scratch; chains each segment's `4 KiB` flushed
//!   chunks in O(1) (`seg_head`/`seg_tail`/`chunk_next`) and streams them in cycle order directly
//!   through `SliceRleCrcAssembler` (hardware AVX2 `rle::unrle` + PCLMULQDQ `crc::update_with`).

use super::{emit, long_word, repeat, INLINE, LONG};
use crate::rle_crc_stream::SliceRleCrcAssembler;
use mibz2::{crc, rle, ErrorKind, Kernels};

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;
const NONE_CHUNK: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmitMode {
    StandardStitch,
    FusedSlabRleCrc,
}

impl EmitMode {
    pub fn name(self) -> &'static str {
        match self {
            EmitMode::StandardStitch => "Std",
            EmitMode::FusedSlabRleCrc => "Fused",
        }
    }
}

pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Strictly bounded (`<= 80 KiB`) per-worker slab, tail, and chunk-index scratch.
#[derive(Default)]
#[allow(clippy::vec_box)]
pub(super) struct Arena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    chunk_next: Vec<u16>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Arena {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.chunk_seg.capacity()
            + self.chunk_next.capacity() * 2
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.chunk_next.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        debug_assert!(self.slabs.len() < LANES);
        self.slabs.push(slab);
    }

    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > MAX_TAILS {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(MAX_TAILS);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a, const LINKED: bool> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    seg_head: [u16; ANCHORS],
    seg_tail: [u16; ANCHORS],
    seg_chunks: [u16; ANCHORS],
    next: usize,
    bad: bool,
}

impl<const LINKED: bool> Walk<'_, LINKED> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        let cid = if LINKED {
            self.arena.chunk_next.len()
        } else {
            self.arena.chunk_seg.len()
        };
        if self.out.len() + SLAB > self.n || cid >= NONE_CHUNK as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        if LINKED {
            let cid16 = cid as u16;
            self.arena.chunk_next.push(NONE_CHUNK);
            let s = usize::from(lane.seg);
            let prev = self.seg_tail[s];
            if prev == NONE_CHUNK {
                self.seg_head[s] = cid16;
            } else {
                self.arena.chunk_next[usize::from(prev)] = cid16;
            }
            self.seg_tail[s] = cid16;
            self.seg_chunks[s] += 1;
        } else {
            self.arena.chunk_seg.push(lane.seg);
        }
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut Lane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

struct WalkCoreResult {
    bad: bool,
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    seg_head: [u16; ANCHORS],
    seg_chunks: [u16; ANCHORS],
    anchors: [u32; ANCHORS],
}

#[allow(clippy::too_many_arguments)]
fn run_walk_core<const LINKED: bool>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) -> WalkCoreResult {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mut w = Walk::<LINKED> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        seg_head: [NONE_CHUNK; ANCHORS],
        seg_tail: [NONE_CHUNK; ANCHORS],
        seg_chunks: [0; ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4>(&mut lanes),
            3 => w.run::<3>(&mut lanes),
            2 => w.run::<2>(&mut lanes),
            _ => w.run::<1>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let res = WalkCoreResult {
        bad: w.bad,
        ends: w.ends,
        tail_span: w.tail_span,
        seg_head: w.seg_head,
        seg_chunks: w.seg_chunks,
        anchors,
    };
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    res
}

fn trace_cycle(
    anchors: &[u32; ANCHORS],
    ends: &[u32; ANCHORS],
    mark: u32,
) -> ([u8; ANCHORS], usize, [bool; ANCHORS]) {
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
    (cycle_segs, num_cycle, in_cycle)
}

/// Shipped in-place `SLAB`-chunk permutation + backward tail insertion (matched `C1_v2b` control).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    let core = run_walk_core::<false>(edges, spelling, inline, lens, n, mark, bits, arena, out);
    if core.bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let (cycle_segs, num_cycle, in_cycle) = trace_cycle(&core.anchors, &core.ends, mark);

    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.order.len();
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        if !in_cycle[usize::from(owner)] {
            arena.order.push(chunk_id as u16);
        }
    }
    debug_assert_eq!(arena.order.len(), f);

    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = arena.slabs[0].as_mut_slice();
        for start in 0..f {
            if arena.visited[start] || usize::from(arena.order[start]) == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }

    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(core.tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len_u16) = core.tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);

    repeat(n, out);
}

/// Mechanism M2 (`unpermuted-slab-rle1-crc-assembly`):
/// Runs the identical 4-lane bounded-slab walk into unpermuted `4 KiB` chunks in `bwt_out` +
/// `< 4 KiB` tails in `arena.tails`, then skips BOTH full-block `copy_within` passes (`chunk_perm`
/// and `backward_shift`) and streams the cycle-ordered slices directly through
/// `SliceRleCrcAssembler` (hardware AVX2 `rle::unrle` + PCLMULQDQ `crc::update_with`) into
/// `final_out`, returning the exact block CRC-32/BZIP2.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_unpermuted_rle_crc(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    bwt_out: &mut Vec<u8>,
    final_out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let core = run_walk_core::<true>(edges, spelling, inline, lens, n, mark, bits, arena, bwt_out);
    if core.bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, bwt_out);
        rle::unrle(bwt_out, final_out, kernels)?;
        return Ok(crc::crc32(final_out, kernels));
    }

    let (cycle_segs, num_cycle, _in_cycle) = trace_cycle(&core.anchors, &core.ends, mark);
    let mut cycle_bytes = 0usize;
    for &s in &cycle_segs[..num_cycle] {
        let su = usize::from(s);
        cycle_bytes = cycle_bytes
            .saturating_add(usize::from(core.seg_chunks[su]) * SLAB)
            .saturating_add(usize::from(core.tail_span[su].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, bwt_out);
        rle::unrle(bwt_out, final_out, kernels)?;
        return Ok(crc::crc32(final_out, kernels));
    }

    // Pre-reserve `n + 512` once so every 4 KiB `rle::unrle` call stays on the AVX2 fast path
    // with `out_cap - out_len >= HEAD (384)` and zero intermediate reallocations.
    let need_cap = n + 512;
    if final_out.capacity() < need_cap {
        final_out.reserve(need_cap - final_out.len());
    }

    let mut asm = SliceRleCrcAssembler::new(kernels, final_out.len());
    let mut emitted = 0usize;
    while emitted < n {
        for &s in &cycle_segs[..num_cycle] {
            if emitted >= n {
                break;
            }
            let su = usize::from(s);
            let mut cid = core.seg_head[su];
            while cid != NONE_CHUNK && emitted < n {
                let start_idx = usize::from(cid);
                let mut end_idx = start_idx + 1;
                let mut next = arena.chunk_next[start_idx];
                while next != NONE_CHUNK && usize::from(next) == end_idx {
                    end_idx += 1;
                    next = arena.chunk_next[end_idx - 1];
                }
                let base = start_idx * SLAB;
                let avail = (end_idx - start_idx) * SLAB;
                let take = avail.min(n - emitted);
                asm.push_slice(&bwt_out[base..base + take], final_out)?;
                emitted += take;
                cid = next;
            }
            if emitted < n {
                let (t_off, t_len_u16) = core.tail_span[su];
                let t_len = usize::from(t_len_u16);
                if t_len > 0 {
                    let take = t_len.min(n - emitted);
                    let t_start = t_off as usize;
                    asm.push_slice(&arena.tails[t_start..t_start + take], final_out)?;
                    emitted += take;
                }
            }
        }
    }
    debug_assert_eq!(emitted, n);
    asm.finish(final_out)
}
