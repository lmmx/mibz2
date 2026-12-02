//! Right-aligned backward four-lane bounded-slab emission walk for inverse-order (`LF`) Open edges.
//!
//! `edges[j]` encodes the exact graph inverse of forward Open edges:
//!   `edges_bwd[j] = (code(pi_ret(j)) << bits) | Phi(pi_ret(j))`.
//! Walking backwards from `mark` visits the marked cycle in reverse edge order, emitting each
//! edge's forward word right-to-left into a `SLAB = 4 KiB` lane buffer using right-aligned
//! `inline_right[code]` slots (`word` at `[INLINE - len .. INLINE]`). Each slab therefore holds
//! bytes in exact forward order with zero byte reversal and `<= 80 KiB/worker` bounded scratch.

#![forbid(unsafe_code)]

use super::{emit_bwd, long_word, repeat, INLINE, LONG};

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

#[derive(Default)]
pub(super) struct BwdArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl BwdArena {
    pub(super) fn bytes_allocated(&self) -> usize {
        self.slabs.len() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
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

    fn push_head(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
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
    /// Cursor within `slab` (`0..=SLAB`), moving downward as words are written right-to-left.
    off: u16,
    seg: u8,
}

struct WalkBwd<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline_right: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut BwdArena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    /// Each segment's `(offset_in_tails, len)` for its leftmost `< SLAB` head remainder.
    head_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl WalkBwd<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = SLAB as u16;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = SLAB as u16;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o >= INLINE {
            lane.slab[o - INLINE..o].copy_from_slice(&self.inline_right[code]);
            lane.off = (o - usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline_right[code], self.spelling)
        } else {
            let l = usize::from(len);
            &self.inline_right[code][INLINE - l..INLINE]
        };
        loop {
            let mut o = usize::from(lane.off);
            if o == 0 {
                if !self.flush_full_chunk(lane) {
                    return;
                }
                o = SLAB;
            }
            let take = word.len().min(o);
            let split = word.len() - take;
            let next_o = o - take;
            lane.slab[next_o..o].copy_from_slice(&word[split..]);
            lane.off = next_o as u16;
            word = &word[..split];
            if next_o == 0 && !self.flush_full_chunk(lane) {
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
            lane.off = SLAB as u16;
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
        if off == 0 {
            self.flush_full_chunk(lane);
        } else if off < SLAB {
            match self.arena.push_head(&lane.slab[off..SLAB]) {
                Some(span) => self.head_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = SLAB as u16;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline_right.len());
        let lens = &self.lens[..nw];
        let inline_right = &self.inline_right[..nw];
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
                if len != LONG && (INLINE..=SLAB).contains(&o) {
                    let s = o - INLINE;
                    lanes[i].slab[s..s + INLINE].copy_from_slice(&inline_right[code]);
                    off[i] = o - usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline_right[code], spelling);
                    let wlen = word.len();
                    if wlen <= o && o <= SLAB {
                        let s = o - wlen;
                        lanes[i].slab[s..s + wlen].copy_from_slice(word);
                        off[i] = s;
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

/// Emit the block's `n` bytes in exact forward order into `out` from backward `edges` (narrow,
/// `fits`), right-aligned `inline_right`, and `mark`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_bwd(
    edges: &mut [u32],
    spelling: &[u8],
    inline_right: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut BwdArena,
    out: &mut Vec<u8>,
) {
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
    let mut w = WalkBwd {
        edges,
        spelling,
        inline_right,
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
        head_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: SLAB as u16,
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
    let (bad, ends, head_span) = (w.bad, w.ends, w.head_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit_bwd(edges, &[], spelling, inline_right, lens, n, mark, bits, out);
        return;
    }

    // Trace the marked row's backward cycle of segments from segment 0 (which ends at `mark`
    // in forward order), then reverse to obtain exact forward segment order.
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
    if !closed {
        emit_bwd(edges, &[], spelling, inline_right, lens, n, mark, bits, out);
        return;
    }
    cycle_segs[..num_cycle].reverse();

    // Build chunk permutation: on-cycle segments in forward order, with each segment's full
    // chunks reversed (since they were flushed right-to-left), followed by off-cycle chunks.
    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate().rev() {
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
        cycle_bytes = cycle_bytes.saturating_add(usize::from(head_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit_bwd(edges, &[], spelling, inline_right, lens, n, mark, bits, out);
        return;
    }

    // Single backward shift pass (`dst >= src` invariant): each segment is `[head_rem][full_chunks]`.
    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
        let (h_off, h_len_u16) = head_span[usize::from(s)];
        let h_len = usize::from(h_len_u16);
        if h_len > 0 {
            dst -= h_len;
            let h_start = h_off as usize;
            out[dst..dst + h_len].copy_from_slice(&arena.tails[h_start..h_start + h_len]);
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);

    repeat(n, out);
}
