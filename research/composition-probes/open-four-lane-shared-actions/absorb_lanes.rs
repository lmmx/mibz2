//! Bounded-slab multi-lane emission walk using the monoid absorbing identity action
//! `epsilon = Lit("")` (`lens[stop] = 0`) on sampled anchors.
//!
//! Each anchor self-loops with `code = stop` (`len = 0`), eliminating per-step anchor tests
//! without a multi-megabyte code tape. Guard-padded `[u8; SLAB + INLINE]` slabs keep every
//! `len == 0` absorbing step on the fast path with `o < SLAB` invariant and zero `unsafe`.

#![forbid(unsafe_code)]

use super::{emit, long_word, repeat, INLINE, LONG};

#[cfg(test)]
thread_local! {
    static TAKEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

const LANES: usize = __LANES__;
const ANCHORS: usize = __ANCHORS__;
const SLAB: usize = __SLAB__;
const QUANTUM: usize = __QUANTUM__;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

/// Every code plus one absorbing sentinel `stop = words` fits in `32 - bits` bits.
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words <= (u32::MAX >> bits) as usize
}

#[derive(Default)]
pub(super) struct Arena {
    slabs: Vec<Box<[u8; SLAB + INLINE]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Arena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB + INLINE]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB + INLINE].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB + INLINE]>) {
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
    slab: Box<[u8; SLAB + INLINE]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    stop: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    m: usize,
    budget: usize,
    anchors: [u32; ANCHORS],
    initial: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl Walk<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&lane.slab[..SLAB]);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    /// Flush `&lane.slab[..SLAB]` and shift `next_o - SLAB` overflow bytes to `0..ov`.
    #[cold]
    #[inline(never)]
    fn flush_overflow(&mut self, lane: &mut Lane, next_o: usize) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&lane.slab[..SLAB]);
        self.arena.chunk_seg.push(lane.seg);
        let ov = next_o - SLAB;
        if ov > 0 {
            lane.slab.copy_within(SLAB..SLAB + ov, 0);
        }
        lane.off = ov as u16;
        true
    }

    #[cold]
    #[inline(never)]
    fn emit_long(&mut self, lane: &mut Lane, code: usize) {
        let mut word = long_word(&self.inline[code], self.spelling);
        let o = usize::from(lane.off);
        if word.len() < SLAB - o {
            lane.slab[o..o + word.len()].copy_from_slice(word);
            lane.off = (o + word.len()) as u16;
            return;
        }
        loop {
            let cur_o = usize::from(lane.off);
            let take = word.len().min(SLAB - cur_o);
            lane.slab[cur_o..cur_o + take].copy_from_slice(&word[..take]);
            let next_o = cur_o + take;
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

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        if len != LONG {
            let o = usize::from(lane.off);
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            let next_o = o + usize::from(len);
            if next_o < SLAB {
                lane.off = next_o as u16;
            } else {
                self.flush_overflow(lane, next_o);
            }
        } else {
            self.emit_long(lane, code);
        }
    }

    fn finish_lane(&mut self, lane: &mut Lane) {
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
    }

    fn start(&mut self, lane: &mut Lane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.budget == 0 {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.initial[usize::from(lane.seg)];
            self.word(lane, edge);
            self.budget = self.budget.saturating_sub(1);
            if (self.edges[lane.j as usize] >> self.bits) != self.stop {
                return !self.bad;
            }
            self.finish_lane(lane);
        }
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask, stop) = (self.bits, self.mask, self.stop);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let max_quanta = self.budget / (K * QUANTUM) + 1;
        let mut qdone = 0usize;
        let mut hit = false;
        'walk: while qdone < max_quanta {
            qdone += 1;
            for _ in 0..QUANTUM {
                let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
                for i in 0..K {
                    let code = (e[i] >> bits) as usize;
                    j[i] = e[i] & mask;
                    let len = lens[code];
                    let o = off[i];
                    if len != LONG {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                        let next_o = o + usize::from(len);
                        if next_o < SLAB {
                            off[i] = next_o;
                        } else {
                            lanes[i].j = j[i];
                            if !self.flush_overflow(&mut lanes[i], next_o) {
                                break 'walk;
                            }
                            off[i] = usize::from(lanes[i].off);
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        let wlen = word.len();
                        if wlen < SLAB - o {
                            lanes[i].slab[o..o + wlen].copy_from_slice(word);
                            off[i] = o + wlen;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.emit_long(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    }
                }
            }
            for i in 0..K {
                if (edges[j[i] as usize] >> bits) == stop {
                    hit = true;
                }
            }
            if hit {
                break 'walk;
            }
        }
        self.budget = self.budget.saturating_sub(qdone * K * QUANTUM);
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    #[cfg(test)]
    TAKEN.with(|t| t.set(t.get() + 1));
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let stop = lens.len() as u32;
    inline.push([0u8; INLINE]);
    lens.push(0u8);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    let initial: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = anchors[k] as usize;
        let orig = edges[a];
        edges[a] = (stop << bits) | (a as u32);
        orig
    });
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mut w = Walk {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        stop,
        arena,
        out,
        n,
        m,
        budget: m + ANCHORS * (QUANTUM + 1) * LANES,
        anchors,
        initial,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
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
            8 => w.run::<8>(&mut lanes),
            7 => w.run::<7>(&mut lanes),
            6 => w.run::<6>(&mut lanes),
            5 => w.run::<5>(&mut lanes),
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
            if (w.edges[lanes[i].j as usize] >> w.bits) == w.stop {
                w.finish_lane(&mut lanes[i]);
                if !w.start(&mut lanes[i]) {
                    let retired = lanes.swap_remove(i);
                    w.arena.return_slab(retired.slab);
                    continue;
                }
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for k in 0..ANCHORS {
        edges[anchors[k] as usize] = initial[k];
    }
    inline.pop();
    lens.pop();
    if bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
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
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    if !closed {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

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
        let tmp = &mut arena.slabs[0].as_mut_slice()[..SLAB];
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
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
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
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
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
