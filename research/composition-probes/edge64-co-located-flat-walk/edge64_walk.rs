//! Co-located 64-bit direct-payload transitions (`Edge64`) bounded-slab and micro-batched walks.
//! `#![forbid(unsafe_code)]`; scratch-overlay module only.
//!
//! `Edge64` (`u64`) bit layout:
//! - bits `0..20` (`MASK64 = 0xF_FFFF`): `next_j: u32` (`0..=900_000`)
//! - bits `20..23`: `tag`:
//!   - `0`: absorbing anchor sentinel (`TAG64 | anchor_row`)
//!   - `1..=5`: direct inline `1..=5` bytes in bits `24..64` (little-endian; zero `lens[]`, zero `inline[]`)
//!   - `6`: medium `6..=16` bytes: `code = (e >> 24) & 0xFFFF`, `len = (e >> 40) & 0xFF` (zero `lens[]`)
//!   - `7`: `LONG` (`>= 17` B): `start = (e >> 24) & 0xF_FFFF`, `wlen = (e >> 44) & 0xF_FFFF` (zero `lens[]`, zero `inline[]`)
//! - bit `23` (`TAG64 = 1 << 23`): anchor tag bit (free across all word tags)

#![forbid(unsafe_code)]

use super::{repeat, INLINE};

pub(super) const MASK64: u64 = 0xF_FFFF;
pub(super) const TAG64: u64 = 1u64 << 23;
const MIN_ROWS: usize = 256;

/// Reusable per-worker slab arena for `Edge64` walks (statically bounded; zero 2.22 MB tape).
#[derive(Default)]
pub(super) struct Arena64 {
    slabs4k: Vec<Box<[u8; 4096]>>,
    slabs2k: Vec<Box<[u8; 2048]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Arena64 {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab4k(&mut self) -> Box<[u8; 4096]> {
        match self.slabs4k.pop() {
            Some(b) => b,
            None => vec![0u8; 4096].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab4k(&mut self, b: Box<[u8; 4096]>) {
        self.slabs4k.push(b);
    }

    fn take_slab2k(&mut self) -> Box<[u8; 2048]> {
        match self.slabs2k.pop() {
            Some(b) => b,
            None => vec![0u8; 2048].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab2k(&mut self, b: Box<[u8; 2048]>) {
        self.slabs2k.push(b);
    }

    fn push_tail(&mut self, bytes: &[u8], max_tails: usize) -> Option<(u32, u16)> {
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

/// Safe bounded single-cursor fallback over `edges64` (handles small `m < MIN_ROWS` or malformed inputs).
pub(super) fn emit64(
    edges64: &[u64],
    spelling: &[u8],
    inline6: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(n + INLINE, 0);
    let mut j = mark as usize;
    let mut d = 0usize;
    let m = edges64.len();
    let mut steps = 0usize;
    while d < n && steps < m {
        let Some(&edge) = edges64.get(j) else {
            break;
        };
        j = (edge & MASK64) as usize;
        let tag = ((edge >> 20) & 7) as usize;
        steps += 1;
        if tag >= 1 && tag <= 5 {
            out[d..d + 8].copy_from_slice(&(edge >> 24).to_le_bytes());
            d += tag;
        } else if tag == 6 {
            let code = ((edge >> 24) & 0xFFFF) as usize;
            let len = ((edge >> 40) & 0xFF) as usize;
            out[d..d + INLINE].copy_from_slice(&inline6[code]);
            d += len;
        } else if tag == 7 {
            let start = ((edge >> 24) & 0xF_FFFF) as usize;
            let wlen = ((edge >> 44) & 0xF_FFFF) as usize;
            let take = wlen.min(n - d);
            out[d..d + take].copy_from_slice(&spelling[start..start + take]);
            d += take;
        } else {
            break;
        }
        if j == mark as usize {
            break;
        }
    }
    out.truncate(d.min(n));
    repeat(n, out);
}

#[cfg(diag)]
pub(super) fn census_edges64(edges64: &[u64]) {
    let (mut v1, mut v25, mut v616, mut vlong) = (0u64, 0u64, 0u64, 0u64);
    let (mut b1, mut b25, mut b616, mut blong) = (0u64, 0u64, 0u64, 0u64);
    for &e in edges64 {
        let tag = ((e >> 20) & 7) as usize;
        match tag {
            1 => {
                v1 += 1;
                b1 += 1;
            }
            2..=5 => {
                v25 += 1;
                b25 += tag as u64;
            }
            6 => {
                v616 += 1;
                b616 += ((e >> 40) & 0xFF) as u64;
            }
            7 => {
                vlong += 1;
                blong += ((e >> 44) & 0xF_FFFF) as u64;
            }
            _ => {}
        }
    }
    super::edge64_config::record_census_visits(v1, v25, v616, vlong, b1, b25, b616, blong);
}

// ============================================================================
// Variant 1: `E64_4` — 4-lane bounded-slab walk (16 anchors, 4 KiB slabs)
// ============================================================================

const E4_ANCHORS: usize = 16;
const E4_SLAB: usize = 4096;
const E4_LANES: usize = 4;
const E4_MAX_TAILS: usize = E4_ANCHORS * E4_SLAB;

struct Lane4 {
    slab: Box<[u8; E4_SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk4<'a> {
    edges: &'a [u64],
    spelling: &'a [u8],
    inline6: &'a [[u8; INLINE]],
    arena: &'a mut Arena64,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; E4_ANCHORS],
    ends: [u32; E4_ANCHORS],
    tail_span: [(u32, u16); E4_ANCHORS],
    next: usize,
    bad: bool,
}

impl Walk4<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane4) -> bool {
        if self.out.len() + E4_SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[cold]
    #[inline(never)]
    fn spill_edge(&mut self, lane: &mut Lane4, edge: u64, tag: usize) {
        let small_buf;
        let mut word: &[u8] = if tag == 7 {
            let start = ((edge >> 24) & 0xF_FFFF) as usize;
            let wlen = ((edge >> 44) & 0xF_FFFF) as usize;
            &self.spelling[start..start + wlen]
        } else if tag == 6 {
            let code = ((edge >> 24) & 0xFFFF) as usize;
            let len = ((edge >> 40) & 0xFF) as usize;
            &self.inline6[code][..len]
        } else if tag >= 1 && tag <= 5 {
            small_buf = (edge >> 24).to_le_bytes();
            &small_buf[..tag]
        } else {
            self.bad = true;
            return;
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(E4_SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == E4_SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    fn emit_one(&mut self, lane: &mut Lane4, edge: u64) {
        lane.j = (edge & MASK64) as u32;
        let tag = ((edge >> 20) & 7) as usize;
        let o = usize::from(lane.off);
        if tag <= 5 && tag != 0 && o <= E4_SLAB - 8 {
            lane.slab[o..o + 8].copy_from_slice(&(edge >> 24).to_le_bytes());
            lane.off = (o + tag) as u16;
        } else if tag == 6 && o <= E4_SLAB - INLINE {
            let code = ((edge >> 24) & 0xFFFF) as usize;
            let len = ((edge >> 40) & 0xFF) as usize;
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline6[code]);
            lane.off = (o + len) as u16;
        } else {
            self.spill_edge(lane, edge, tag);
        }
    }

    fn start(&mut self, lane: &mut Lane4) -> bool {
        loop {
            if self.next == E4_ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < E4_ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG64;
            self.emit_one(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane4) -> bool {
        if self.edges[lane.j as usize] & TAG64 == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == E4_SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], E4_MAX_TAILS) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane4]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let inline6 = self.inline6;
        let spelling = self.spelling;
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u64; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0u64, |a, &b| a | b) & TAG64) != 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let edge = e[i];
                j[i] = (edge & MASK64) as u32;
                let tag = ((edge >> 20) & 7) as usize;
                let o = off[i];
                if tag <= 5 && o <= E4_SLAB - 8 {
                    lanes[i].slab[o..o + 8].copy_from_slice(&(edge >> 24).to_le_bytes());
                    off[i] = o + tag;
                } else if tag == 6 && o <= E4_SLAB - INLINE {
                    let code = ((edge >> 24) & 0xFFFF) as usize;
                    let len = ((edge >> 40) & 0xFF) as usize;
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline6[code]);
                    off[i] = o + len;
                } else if tag == 7 {
                    let start = ((edge >> 24) & 0xF_FFFF) as usize;
                    let wlen = ((edge >> 44) & 0xF_FFFF) as usize;
                    if wlen <= E4_SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(&spelling[start..start + wlen]);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_edge(&mut lanes[i], edge, tag);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_edge(&mut lanes[i], edge, tag);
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
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG64 != 0)
    }
}

/// Finish assembling `out` from full `SLAB`-byte chunks + segment tails (shared by all `Edge64` slab walks).
#[allow(clippy::too_many_arguments)]
fn assemble_chunks<const ANCHORS: usize, const SLAB: usize>(
    arena: &mut Arena64,
    anchors: &[u32; ANCHORS],
    ends: &[u32; ANCHORS],
    tail_span: &[(u32, u16); ANCHORS],
    tmp: &mut [u8; SLAB],
    n: usize,
    mark: u32,
    out: &mut Vec<u8>,
) -> bool {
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

    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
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
        return false;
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
    repeat(n, out);
    true
}

pub(super) fn walk_e64_4(
    edges64: &mut [u64],
    spelling: &[u8],
    inline6: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    arena: &mut Arena64,
    out: &mut Vec<u8>,
) {
    let m = edges64.len();
    if m < MIN_ROWS || (mark as usize) >= m {
        emit64(edges64, spelling, inline6, n, mark, out);
        return;
    }
    let anchors: [u32; E4_ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / E4_ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges64[a as usize] |= TAG64;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mut w = Walk4 {
        edges: edges64,
        spelling,
        inline6,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; E4_ANCHORS],
        tail_span: [(0, 0); E4_ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane4> = Vec::with_capacity(E4_LANES);
    for _ in 0..E4_LANES {
        let slab = w.arena.take_slab4k();
        let mut lane = Lane4 {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab4k(lane.slab);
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
                w.arena.return_slab4k(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab4k(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges64[a as usize] &= !TAG64;
    }
    if bad {
        emit64(edges64, spelling, inline6, n, mark, out);
        return;
    }
    let mut tmp = arena.take_slab4k();
    let ok = assemble_chunks::<E4_ANCHORS, E4_SLAB>(
        arena, &anchors, &ends, &tail_span, &mut tmp, n, mark, out,
    );
    arena.return_slab4k(tmp);
    if !ok {
        emit64(edges64, spelling, inline6, n, mark, out);
    }
}

// ============================================================================
// Variants 2 & 3: `E64_QD4` (K=4, A=32, 4K) & `E64_QD8` (K=8, A=64, 2K)
// Absorbing-sentinel micro-batched direct-payload walk (Q=16 stack batch)
// ============================================================================

const QD_Q: usize = 16;

struct QdLane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    off: u16,
    seg: u8,
    active: bool,
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn walk_e64_qd<const K: usize, const A: usize, const SLAB: usize>(
    edges64: &mut [u64],
    spelling: &[u8],
    inline6: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    arena: &mut Arena64,
    out: &mut Vec<u8>,
    mut take_slab: impl FnMut(&mut Arena64) -> Box<[u8; SLAB]>,
    mut return_slab: impl FnMut(&mut Arena64, Box<[u8; SLAB]>),
) {
    let m = edges64.len();
    if m < MIN_ROWS.max(A) || (mark as usize) >= m {
        emit64(edges64, spelling, inline6, n, mark, out);
        return;
    }
    let max_tails = A * SLAB;
    let anchors: [u32; A] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / A as u64;
        (a % m as u64) as u32
    });
    let initial: [u64; A] = std::array::from_fn(|k| {
        let a = anchors[k] as usize;
        std::mem::replace(&mut edges64[a], TAG64 | (a as u64))
    });
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }

    let mut ends = [u32::MAX; A];
    let mut tail_span = [(0u32, 0u16); A];
    let mut lanes: [QdLane<SLAB>; K] = std::array::from_fn(|_| QdLane {
        slab: take_slab(arena),
        off: 0,
        seg: 0,
        active: false,
    });
    let mut state = [anchors[0]; K];
    let mut next_seg = 0usize;
    let mut active_cnt = 0usize;
    let mut steps = 0usize;
    let mut bad = false;

    // Helper closure-style inline emitter for a single edge into `lane.slab`
    #[cold]
    #[inline(never)]
    fn spill_qd<const SLAB: usize>(
        lane: &mut QdLane<SLAB>,
        edge: u64,
        tag: usize,
        spelling: &[u8],
        inline6: &[[u8; INLINE]],
        arena: &mut Arena64,
        out: &mut Vec<u8>,
        n: usize,
        bad: &mut bool,
    ) {
        let small_buf;
        let mut word: &[u8] = if tag == 7 {
            let start = ((edge >> 24) & 0xF_FFFF) as usize;
            let wlen = ((edge >> 44) & 0xF_FFFF) as usize;
            &spelling[start..start + wlen]
        } else if tag == 6 {
            let code = ((edge >> 24) & 0xFFFF) as usize;
            let len = ((edge >> 40) & 0xFF) as usize;
            &inline6[code][..len]
        } else if tag >= 1 && tag <= 5 {
            small_buf = (edge >> 24).to_le_bytes();
            &small_buf[..tag]
        } else {
            *bad = true;
            return;
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB {
                if out.len() + SLAB > n || arena.chunk_seg.len() >= u16::MAX as usize {
                    *bad = true;
                    lane.off = 0;
                    return;
                }
                out.extend_from_slice(&*lane.slab);
                arena.chunk_seg.push(lane.seg);
                lane.off = 0;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn emit_slice_qd<const SLAB: usize>(
        lane: &mut QdLane<SLAB>,
        slice: &[u64],
        spelling: &[u8],
        inline6: &[[u8; INLINE]],
        arena: &mut Arena64,
        out: &mut Vec<u8>,
        n: usize,
        bad: &mut bool,
    ) {
        let mut o = usize::from(lane.off);
        for &edge in slice {
            let tag = ((edge >> 20) & 7) as usize;
            if tag <= 5 && tag != 0 && o <= SLAB - 8 {
                lane.slab[o..o + 8].copy_from_slice(&(edge >> 24).to_le_bytes());
                o += tag;
            } else if tag == 6 && o <= SLAB - INLINE {
                let code = ((edge >> 24) & 0xFFFF) as usize;
                let len = ((edge >> 40) & 0xFF) as usize;
                lane.slab[o..o + INLINE].copy_from_slice(&inline6[code]);
                o += len;
            } else if tag == 7 {
                let start = ((edge >> 24) & 0xF_FFFF) as usize;
                let wlen = ((edge >> 44) & 0xF_FFFF) as usize;
                if wlen <= SLAB - o {
                    lane.slab[o..o + wlen].copy_from_slice(&spelling[start..start + wlen]);
                    o += wlen;
                } else {
                    lane.off = o as u16;
                    spill_qd(lane, edge, tag, spelling, inline6, arena, out, n, bad);
                    o = usize::from(lane.off);
                    if *bad {
                        return;
                    }
                }
            } else {
                lane.off = o as u16;
                spill_qd(lane, edge, tag, spelling, inline6, arena, out, n, bad);
                o = usize::from(lane.off);
                if *bad {
                    return;
                }
            }
        }
        lane.off = o as u16;
    }

    #[allow(clippy::too_many_arguments)]
    fn assign_next<const A: usize, const SLAB: usize>(
        lane: &mut QdLane<SLAB>,
        st: &mut u32,
        next_seg: &mut usize,
        active_cnt: &mut usize,
        steps: &mut usize,
        m: usize,
        edges: &[u64],
        anchors: &[u32; A],
        initial: &[u64; A],
        ends: &mut [u32; A],
        tail_span: &mut [(u32, u16); A],
        spelling: &[u8],
        inline6: &[[u8; INLINE]],
        arena: &mut Arena64,
        out: &mut Vec<u8>,
        n: usize,
        max_tails: usize,
        bad: &mut bool,
    ) {
        loop {
            if *next_seg == A || *bad || *steps >= m {
                if *next_seg < A {
                    *bad = true;
                }
                lane.active = false;
                *st = anchors[0];
                return;
            }
            let seg = *next_seg;
            *next_seg += 1;
            lane.seg = seg as u8;
            lane.off = 0;
            let edge = initial[seg];
            let next_j = (edge & MASK64) as u32;
            *steps += 1;
            emit_slice_qd(lane, &[edge], spelling, inline6, arena, out, n, bad);
            if *bad {
                lane.active = false;
                *st = anchors[0];
                return;
            }
            if edges[next_j as usize] & TAG64 != 0 {
                ends[seg] = next_j;
                let off = usize::from(lane.off);
                if off == SLAB {
                    if out.len() + SLAB > n || arena.chunk_seg.len() >= u16::MAX as usize {
                        *bad = true;
                    } else {
                        out.extend_from_slice(&*lane.slab);
                        arena.chunk_seg.push(lane.seg);
                    }
                    lane.off = 0;
                } else if off > 0 {
                    match arena.push_tail(&lane.slab[..off], max_tails) {
                        Some(span) => tail_span[seg] = span,
                        None => *bad = true,
                    }
                    lane.off = 0;
                }
                continue;
            }
            lane.active = true;
            *st = next_j;
            *active_cnt += 1;
            return;
        }
    }

    for k in 0..K {
        assign_next(
            &mut lanes[k],
            &mut state[k],
            &mut next_seg,
            &mut active_cnt,
            &mut steps,
            m,
            edges64,
            &anchors,
            &initial,
            &mut ends,
            &mut tail_span,
            spelling,
            inline6,
            arena,
            out,
            n,
            max_tails,
            &mut bad,
        );
    }

    let mut batch = [[0u64; QD_Q]; K];
    while active_cnt > 0 && !bad {
        // Micro-phase 1: pure branchless K-way MLP chase into L1d stack batch
        for step in 0..QD_Q {
            for k in 0..K {
                let e = edges64[state[k] as usize];
                batch[k][step] = e;
                state[k] = (e & MASK64) as u32;
            }
        }
        // Micro-phase 2: sequential per-lane direct-payload emit from L1d stack batch
        for k in 0..K {
            if !lanes[k].active {
                continue;
            }
            let hit = (batch[k][QD_Q - 1] & TAG64) != 0;
            let len = if hit {
                batch[k]
                    .iter()
                    .position(|&e| (e & TAG64) != 0)
                    .unwrap_or(QD_Q)
            } else {
                QD_Q
            };
            steps += len;
            if steps > m {
                bad = true;
                break;
            }
            emit_slice_qd(
                &mut lanes[k],
                &batch[k][..len],
                spelling,
                inline6,
                arena,
                out,
                n,
                &mut bad,
            );
            if bad {
                break;
            }
            if hit {
                let seg = usize::from(lanes[k].seg);
                ends[seg] = state[k];
                let off = usize::from(lanes[k].off);
                if off == SLAB {
                    if out.len() + SLAB > n || arena.chunk_seg.len() >= u16::MAX as usize {
                        bad = true;
                        break;
                    }
                    out.extend_from_slice(&*lanes[k].slab);
                    arena.chunk_seg.push(lanes[k].seg);
                    lanes[k].off = 0;
                } else if off > 0 {
                    match arena.push_tail(&lanes[k].slab[..off], max_tails) {
                        Some(span) => tail_span[seg] = span,
                        None => {
                            bad = true;
                            break;
                        }
                    }
                    lanes[k].off = 0;
                }
                active_cnt -= 1;
                lanes[k].active = false;
                assign_next(
                    &mut lanes[k],
                    &mut state[k],
                    &mut next_seg,
                    &mut active_cnt,
                    &mut steps,
                    m,
                    edges64,
                    &anchors,
                    &initial,
                    &mut ends,
                    &mut tail_span,
                    spelling,
                    inline6,
                    arena,
                    out,
                    n,
                    max_tails,
                    &mut bad,
                );
            }
        }
    }

    for lane in lanes {
        return_slab(arena, lane.slab);
    }
    for (&a, &orig) in anchors.iter().zip(initial.iter()) {
        edges64[a as usize] = orig;
    }
    if bad {
        emit64(edges64, spelling, inline6, n, mark, out);
        return;
    }
    let mut tmp = take_slab(arena);
    let ok = assemble_chunks::<A, SLAB>(arena, &anchors, &ends, &tail_span, &mut tmp, n, mark, out);
    return_slab(arena, tmp);
    if !ok {
        emit64(edges64, spelling, inline6, n, mark, out);
    }
}

pub(super) fn walk_e64_qd4(
    edges64: &mut [u64],
    spelling: &[u8],
    inline6: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    arena: &mut Arena64,
    out: &mut Vec<u8>,
) {
    walk_e64_qd::<4, 32, 4096>(
        edges64,
        spelling,
        inline6,
        n,
        mark,
        arena,
        out,
        Arena64::take_slab4k,
        Arena64::return_slab4k,
    );
}

pub(super) fn walk_e64_qd8(
    edges64: &mut [u64],
    spelling: &[u8],
    inline6: &[[u8; INLINE]],
    n: usize,
    mark: u32,
    arena: &mut Arena64,
    out: &mut Vec<u8>,
) {
    walk_e64_qd::<8, 64, 2048>(
        edges64,
        spelling,
        inline6,
        n,
        mark,
        arena,
        out,
        Arena64::take_slab2k,
        Arena64::return_slab2k,
    );
}
