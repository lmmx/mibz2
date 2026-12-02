#![forbid(unsafe_code)]
//! Bounded-slab forward emission walk engines (`<= 80 KiB/worker` total arena):
//! - `W4`: shipped unpipelined 4-lane (`SLAB = 4 KiB`, `16` anchors, `<= 80 KiB`)
//! - `WP4`: 1-step software-pipelined 4-lane (`SLAB = 4 KiB`, `16` anchors, `<= 80 KiB`)
//!   — issues next-step `edges[next_j[0..4]]` loads before emitting current-step words so
//!   L2/L3 load latency overlaps with word copies.
//! - `W6`: 6-lane bounded-slab (`SLAB = 2 KiB`, `24` anchors, `<= 60 KiB`)
//! - `W8`: 8-lane bounded-slab (`SLAB = 2 KiB`, `32` anchors, `<= 80 KiB`)

use super::{emit, long_word, repeat, INLINE, LONG};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

use super::decoupled_lanes::DecoupledMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkMode {
    W4,
    WP4,
    W6,
    W8,
    W8B,
    Decoupled(DecoupledMode),
}

impl WalkMode {
    pub fn name(self) -> &'static str {
        match self {
            WalkMode::W4 => "W4",
            WalkMode::WP4 => "WP4",
            WalkMode::W6 => "W6",
            WalkMode::W8 => "W8",
            WalkMode::W8B => "W8B",
            WalkMode::Decoupled(d) => d.name(),
        }
    }
}

pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Strictly bounded (`<= 80 KiB`) per-worker slab and tail scratch.
/// Only the slab pool for the active `WalkMode` (`4 KiB` or `2 KiB`) is ever allocated.
#[derive(Default)]
#[allow(clippy::vec_box)]
pub(super) struct Arena {
    pub(super) slabs_4k: Vec<Box<[u8; 4096]>>,
    pub(super) slabs_2k: Vec<Box<[u8; 2048]>>,
    pub(super) chunk_seg: Vec<u8>,
    pub(super) tails: Vec<u8>,
    pub(super) order: Vec<u16>,
    pub(super) visited: Vec<bool>,
}

impl Arena {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.slabs_4k.len() * 4096
            + self.slabs_2k.len() * 2048
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    pub(super) fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    pub(super) fn push_tail(&mut self, bytes: &[u8], max_tails: usize) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > max_tails {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(max_tails);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

pub(super) trait SlabPool<const SLAB: usize> {
    fn take_slab(&mut self) -> Box<[u8; SLAB]>;
    fn return_slab(&mut self, slab: Box<[u8; SLAB]>);
}

impl SlabPool<4096> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 4096]> {
        match self.slabs_4k.pop() {
            Some(b) => b,
            None => vec![0u8; 4096].into_boxed_slice().try_into().unwrap(),
        }
    }
    fn return_slab(&mut self, slab: Box<[u8; 4096]>) {
        self.slabs_4k.push(slab);
    }
}

impl SlabPool<2048> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 2048]> {
        match self.slabs_2k.pop() {
            Some(b) => b,
            None => vec![0u8; 2048].into_boxed_slice().try_into().unwrap(),
        }
    }
    fn return_slab(&mut self, slab: Box<[u8; 2048]>) {
        self.slabs_2k.push(slab);
    }
}

struct Lane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a, const SLAB: usize, const ANCHORS: usize> {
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
    next: usize,
    bad: bool,
}

impl<const SLAB: usize, const ANCHORS: usize> Walk<'_, SLAB, ANCHORS> {
    const MAX_TAILS: usize = ANCHORS * SLAB;

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane<SLAB>, edge: u32) {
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
    fn spill_word(&mut self, lane: &mut Lane<SLAB>, code: usize, len: u8) {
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

    fn start(&mut self, lane: &mut Lane<SLAB>) -> bool {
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
    fn hit(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], Self::MAX_TAILS) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane<SLAB>]) -> bool {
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

    /// 1-step software-pipelined `K`-lane loop: pre-issues next-step `edges[next_j[0..K]]`
    /// loads *before* emitting the current step's `K` words so L2/L3 load misses overlap with
    /// word copies and slab writes. Bit-for-bit identical state transitions to `run::<K>`.
    #[inline(never)]
    fn run_pipelined<const K: usize>(&mut self, lanes: &mut [Lane<SLAB>]) -> bool {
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
        if iters == 0 {
            return (0..K).any(|i| edges[j[i] as usize] & TAG != 0);
        }
        let mut e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
        if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
            return true;
        }
        let mut next_j: [u32; K] = std::array::from_fn(|i| e[i] & mask);
        let mut done = 0usize;
        let mut hit = false;
        'walk: while done + 1 < iters {
            // Overlap next-step pointer-chase loads with current-step word emission.
            let next_e: [u32; K] = std::array::from_fn(|i| edges[next_j[i] as usize]);
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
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
                        lanes[i].j = next_j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = next_j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
            done += 1;
            j = next_j;
            if (next_e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            e = next_e;
            next_j = std::array::from_fn(|i| e[i] & mask);
        }
        // Epilogue: emit the final preloaded untagged step if the budget allows.
        if !hit && !self.bad && done < iters {
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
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
                        lanes[i].j = next_j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break;
                        }
                    }
                } else {
                    lanes[i].j = next_j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break;
                    }
                }
            }
            done += 1;
            j = next_j;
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
    #[inline(never)]
    fn run_batched8(&mut self, lanes: &mut [Lane<SLAB>]) -> bool {
        let lanes = &mut lanes[..8];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; 8] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; 8] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / 8;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            // Issue all 8 pointer-chase loads before any word emission.
            let e0 = edges[j[0] as usize];
            let e1 = edges[j[1] as usize];
            let e2 = edges[j[2] as usize];
            let e3 = edges[j[3] as usize];
            let e4 = edges[j[4] as usize];
            let e5 = edges[j[5] as usize];
            let e6 = edges[j[6] as usize];
            let e7 = edges[j[7] as usize];
            if (((e0 | e1 | e2 | e3) | (e4 | e5 | e6 | e7)) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            let es = [e0, e1, e2, e3, e4, e5, e6, e7];
            for half in 0..2 {
                let base = half * 4;
                for d in 0..4 {
                    let i = base + d;
                    let ei = es[i];
                    let code = (ei >> bits) as usize;
                    j[i] = ei & mask;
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
        }
        self.steps += 8 * done;
        for i in 0..8 {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..8).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_impl<
    const LANES: usize,
    const SLAB: usize,
    const ANCHORS: usize,
    const MODE: u8,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) where
    Arena: SlabPool<SLAB>,
{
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
    let mut w = Walk::<SLAB, ANCHORS> {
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
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane<SLAB>> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = <Arena as SlabPool<SLAB>>::take_slab(w.arena);
        let mut lane = Lane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            <Arena as SlabPool<SLAB>>::return_slab(w.arena, lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = if MODE == 1 {
            match lanes.len() {
                4 => w.run_pipelined::<4>(&mut lanes),
                3 => w.run_pipelined::<3>(&mut lanes),
                2 => w.run_pipelined::<2>(&mut lanes),
                _ => w.run_pipelined::<1>(&mut lanes),
            }
        } else if MODE == 2 && lanes.len() == 8 {
            w.run_batched8(&mut lanes)
        } else {
            match lanes.len() {
                8 => w.run::<8>(&mut lanes),
                7 => w.run::<7>(&mut lanes),
                6 => w.run::<6>(&mut lanes),
                5 => w.run::<5>(&mut lanes),
                4 => w.run::<4>(&mut lanes),
                3 => w.run::<3>(&mut lanes),
                2 => w.run::<2>(&mut lanes),
                _ => w.run::<1>(&mut lanes),
            }
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                <Arena as SlabPool<SLAB>>::return_slab(w.arena, retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        <Arena as SlabPool<SLAB>>::return_slab(w.arena, lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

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
        let mut tmp_box = <Arena as SlabPool<SLAB>>::take_slab(arena);
        let tmp = tmp_box.as_mut_slice();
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
        <Arena as SlabPool<SLAB>>::return_slab(arena, tmp_box);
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

#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    mode: WalkMode,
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
    match mode {
        WalkMode::W4 => {
            walk_impl::<4, 4096, 16, 0>(edges, spelling, inline, lens, n, mark, bits, arena, out)
        }
        WalkMode::WP4 => {
            walk_impl::<4, 4096, 16, 1>(edges, spelling, inline, lens, n, mark, bits, arena, out)
        }
        WalkMode::W6 => {
            walk_impl::<6, 2048, 24, 0>(edges, spelling, inline, lens, n, mark, bits, arena, out)
        }
        WalkMode::W8 => {
            walk_impl::<8, 2048, 32, 0>(edges, spelling, inline, lens, n, mark, bits, arena, out)
        }
        WalkMode::W8B => {
            walk_impl::<8, 2048, 32, 2>(edges, spelling, inline, lens, n, mark, bits, arena, out)
        }
        WalkMode::Decoupled(d) => super::decoupled_lanes::walk_decoupled(
            d, edges, spelling, inline, lens, n, mark, bits, arena, out,
        ),
    }
}
