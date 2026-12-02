#![forbid(unsafe_code)]
//! Decoupled K-lane pure-chase / single-lane-spell bounded-slab forward walk (`<= 80 KiB/worker`).
//!
//! Phase A runs K independent lanes (`K = 8` or `12`) doing ONLY `edges[j[k]]` pointer chasing
//! into a compact L1d-hot code buffer (`u16` when `words <= 65535`, else `u32`), maximizing
//! memory-level parallelism (LFB utilization) with zero `memcpy` calls and zero word-table reads.
//! Phase B spells each lane's buffered batch into its 2 KiB slab one lane at a time (only 5 live
//! values, zero register spills) with headroom-hoisted slab bounds checks.

use super::lanes::{Arena, SlabPool};
use super::{emit, long_word, repeat, INLINE, LONG};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecoupledMode {
    Dw8B64U16,
    Dw8B128U16,
    Dw8B128U32,
    Dw12B64U16,
    Dw12B128U16,
    Dw12B128U32,
}

impl DecoupledMode {
    pub fn name(self) -> &'static str {
        match self {
            DecoupledMode::Dw8B64U16 => "DW8_B64_U16",
            DecoupledMode::Dw8B128U16 => "DW8_B128_U16",
            DecoupledMode::Dw8B128U32 => "DW8_B128_U32",
            DecoupledMode::Dw12B64U16 => "DW12_B64_U16",
            DecoupledMode::Dw12B128U16 => "DW12_B128_U16",
            DecoupledMode::Dw12B128U32 => "DW12_B128_U32",
        }
    }
}

struct Lane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct DWalk<'a, const SLAB: usize, const ANCHORS: usize> {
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

impl<const SLAB: usize, const ANCHORS: usize> DWalk<'_, SLAB, ANCHORS> {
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
    fn word_code(&mut self, lane: &mut Lane<SLAB>, code: usize) {
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane<SLAB>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        self.word_code(lane, code);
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
            if self.bad {
                return false;
            }
            if (self.edges[lane.j as usize] & TAG) != 0 {
                let s = usize::from(lane.seg);
                self.ends[s] = lane.j;
                let off = usize::from(lane.off);
                let Some(span) = self.arena.push_tail(&lane.slab[..off], Self::MAX_TAILS) else {
                    self.bad = true;
                    return false;
                };
                self.tail_span[s] = span;
                continue;
            }
            return true;
        }
    }

    /// Single-lane spelling from a `u16` code batch.
    #[inline(always)]
    fn spell_batch_u16(&mut self, lane: &mut Lane<SLAB>, codes: &[u16]) {
        let lens = self.lens;
        let inline = self.inline;
        let mut o = usize::from(lane.off);
        for &c16 in codes {
            let code = usize::from(c16);
            let len = lens[code];
            if len != LONG && o <= SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
                o += usize::from(len);
            } else {
                lane.off = o as u16;
                self.spill_word(lane, code, len);
                o = usize::from(lane.off);
            }
        }
        lane.off = o as u16;
    }

    /// Single-lane spelling from a raw-edge `u32` batch (code extraction hoisted out of Phase A).
    #[inline(always)]
    fn spell_batch_raw(&mut self, lane: &mut Lane<SLAB>, raw_edges: &[u32]) {
        let lens = self.lens;
        let inline = self.inline;
        let bits = self.bits;
        let mut o = usize::from(lane.off);
        for &edge in raw_edges {
            let code = (edge >> bits) as usize;
            let len = lens[code];
            if len != LONG && o <= SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
                o += usize::from(len);
            } else {
                lane.off = o as u16;
                self.spill_word(lane, code, len);
                o = usize::from(lane.off);
            }
        }
        lane.off = o as u16;
    }

    /// Handle one step per active lane after a `TAG` hit (or when fewer than `K` steps remain).
    fn resolve_step<const K: usize>(&mut self, lanes: &mut [Lane<SLAB>; K], active: &mut usize) {
        let mut i = 0usize;
        while i < *active {
            if self.bad {
                return;
            }
            let edge = self.edges[lanes[i].j as usize];
            if (edge & TAG) != 0 {
                let s = usize::from(lanes[i].seg);
                self.ends[s] = lanes[i].j;
                let off = usize::from(lanes[i].off);
                let Some(span) = self.arena.push_tail(&lanes[i].slab[..off], Self::MAX_TAILS)
                else {
                    self.bad = true;
                    return;
                };
                self.tail_span[s] = span;
                if !self.start(&mut lanes[i]) {
                    *active -= 1;
                    lanes.swap(i, *active);
                    continue;
                }
            } else {
                if self.steps >= self.m {
                    self.bad = true;
                    return;
                }
                self.word(&mut lanes[i], edge);
                self.steps += 1;
            }
            i += 1;
        }
    }

    #[inline(never)]
    fn run_u16<const K: usize, const B: usize>(&mut self, lanes: &mut [Lane<SLAB>; K]) {
        let mut active = 0usize;
        for lane in lanes.iter_mut() {
            if self.start(lane) {
                active += 1;
            }
        }
        let mut codes = [[0u16; B]; K];
        let edges = self.edges;
        let bits = self.bits;
        let mask = self.mask;

        // Steady-state full K-lane decoupled chase + single-lane spell.
        while active == K && !self.bad {
            let max_batch = B.min((self.m.saturating_sub(self.steps)) / K);
            if max_batch == 0 {
                self.resolve_step(lanes, &mut active);
                continue;
            }
            let mut j = [0u32; K];
            for i in 0..K {
                j[i] = lanes[i].j;
            }
            let mut done = 0usize;
            while done < max_batch {
                let mut e = [0u32; K];
                let mut any_tag = 0u32;
                for i in 0..K {
                    let edge = edges[j[i] as usize];
                    e[i] = edge;
                    any_tag |= edge;
                }
                if (any_tag & TAG) != 0 {
                    break;
                }
                for i in 0..K {
                    let edge = e[i];
                    codes[i][done] = (edge >> bits) as u16;
                    j[i] = edge & mask;
                }
                done += 1;
            }
            if done > 0 {
                for i in 0..K {
                    lanes[i].j = j[i];
                }
                self.steps += done * K;
                for i in 0..K {
                    self.spell_batch_u16(&mut lanes[i], &codes[i][..done]);
                    if self.bad {
                        return;
                    }
                }
            }
            if done < max_batch {
                self.resolve_step(lanes, &mut active);
            }
        }

        // Wind-down (< K active lanes): decoupled chase across `0..active` lanes.
        while active > 0 && !self.bad {
            let max_batch = B.min((self.m.saturating_sub(self.steps)) / active);
            if max_batch == 0 {
                self.resolve_step(lanes, &mut active);
                continue;
            }
            let mut j = [0u32; K];
            for i in 0..active {
                j[i] = lanes[i].j;
            }
            let mut done = 0usize;
            while done < max_batch {
                let mut e = [0u32; K];
                let mut any_tag = 0u32;
                for i in 0..active {
                    let edge = edges[j[i] as usize];
                    e[i] = edge;
                    any_tag |= edge;
                }
                if (any_tag & TAG) != 0 {
                    break;
                }
                for i in 0..active {
                    let edge = e[i];
                    codes[i][done] = (edge >> bits) as u16;
                    j[i] = edge & mask;
                }
                done += 1;
            }
            if done > 0 {
                for i in 0..active {
                    lanes[i].j = j[i];
                }
                self.steps += done * active;
                for i in 0..active {
                    self.spell_batch_u16(&mut lanes[i], &codes[i][..done]);
                    if self.bad {
                        return;
                    }
                }
            }
            if done < max_batch {
                self.resolve_step(lanes, &mut active);
            }
        }
    }

    /// Zero-`e[K]` raw-edge decoupled chase: `codes[i][done]` stores raw `edge: u32`, eliminating
    /// the simultaneous `e[0..K]` live range and `edge >> bits` shift from Phase A. On a rare
    /// `TAG` hit, `codes[i][done - 1] & mask` (or `lanes[i].j` when `done == 0`) restores exact
    /// pre-step positions.
    #[inline(never)]
    fn run_u32<const K: usize, const B: usize>(&mut self, lanes: &mut [Lane<SLAB>; K]) {
        let mut active = 0usize;
        for lane in lanes.iter_mut() {
            if self.start(lane) {
                active += 1;
            }
        }
        let mut codes = [[0u32; B]; K];
        let edges = self.edges;
        let mask = self.mask;

        while active == K && !self.bad {
            let max_batch = B.min((self.m.saturating_sub(self.steps)) / K);
            if max_batch == 0 {
                self.resolve_step(lanes, &mut active);
                continue;
            }
            let mut j = [0u32; K];
            for i in 0..K {
                j[i] = lanes[i].j;
            }
            let mut done = 0usize;
            while done < max_batch {
                let mut any_tag = 0u32;
                for i in 0..K {
                    let edge = edges[j[i] as usize];
                    any_tag |= edge;
                    codes[i][done] = edge;
                    j[i] = edge & mask;
                }
                if (any_tag & TAG) != 0 {
                    if done > 0 {
                        for i in 0..K {
                            j[i] = codes[i][done - 1] & mask;
                        }
                    }
                    break;
                }
                done += 1;
            }
            if done > 0 {
                for i in 0..K {
                    lanes[i].j = j[i];
                }
                self.steps += done * K;
                for i in 0..K {
                    self.spell_batch_raw(&mut lanes[i], &codes[i][..done]);
                    if self.bad {
                        return;
                    }
                }
            }
            if done < max_batch {
                self.resolve_step(lanes, &mut active);
            }
        }

        while active > 0 && !self.bad {
            let max_batch = B.min((self.m.saturating_sub(self.steps)) / active);
            if max_batch == 0 {
                self.resolve_step(lanes, &mut active);
                continue;
            }
            let mut j = [0u32; K];
            for i in 0..active {
                j[i] = lanes[i].j;
            }
            let mut done = 0usize;
            while done < max_batch {
                let mut any_tag = 0u32;
                for i in 0..active {
                    let edge = edges[j[i] as usize];
                    any_tag |= edge;
                    codes[i][done] = edge;
                    j[i] = edge & mask;
                }
                if (any_tag & TAG) != 0 {
                    if done > 0 {
                        for i in 0..active {
                            j[i] = codes[i][done - 1] & mask;
                        }
                    }
                    break;
                }
                done += 1;
            }
            if done > 0 {
                for i in 0..active {
                    lanes[i].j = j[i];
                }
                self.steps += done * active;
                for i in 0..active {
                    self.spell_batch_raw(&mut lanes[i], &codes[i][..done]);
                    if self.bad {
                        return;
                    }
                }
            }
            if done < max_batch {
                self.resolve_step(lanes, &mut active);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_decoupled_inner<
    const K: usize,
    const B: usize,
    const SLAB: usize,
    const ANCHORS: usize,
    const U16_FB: bool,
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
    let m = edges.len() as u32;
    let mask = (1u32 << bits) - 1;
    let mut anchors = [0u32; ANCHORS];
    anchors[0] = mark;
    let step = m / (ANCHORS as u32);
    let mut cur = mark;
    for slot in &mut anchors[1..] {
        cur += step;
        if cur >= m {
            cur -= m;
        }
        *slot = cur;
    }

    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    arena.reset();
    let mut lanes_arr: [Lane<SLAB>; K] = std::array::from_fn(|_| Lane {
        slab: arena.take_slab(),
        j: 0,
        off: 0,
        seg: 0,
    });

    out.clear();
    if out.capacity() < n {
        out.reserve(n - out.capacity());
    }

    let (steps, bad, ends, tail_span) = {
        let mut walk = DWalk::<SLAB, ANCHORS> {
            edges: &*edges,
            spelling,
            inline,
            lens,
            bits,
            mask,
            arena,
            out,
            n,
            steps: 0,
            m: m as usize,
            anchors,
            ends: [0; ANCHORS],
            tail_span: [(0, 0); ANCHORS],
            next: 0,
            bad: false,
        };
        if U16_FB && lens.len() <= u16::MAX as usize {
            walk.run_u16::<K, B>(&mut lanes_arr);
        } else {
            walk.run_u32::<K, B>(&mut lanes_arr);
        }
        (walk.steps, walk.bad, walk.ends, walk.tail_span)
    };

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    let mut scratch = None;
    for lane in lanes_arr {
        if scratch.is_none() {
            scratch = Some(lane.slab);
        } else {
            arena.return_slab(lane.slab);
        }
    }
    let mut scratch = scratch.unwrap();

    if bad || steps == 0 || steps > m as usize {
        arena.return_slab(scratch);
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut seg_order = [0u8; ANCHORS];
    let mut visited_seg = [false; ANCHORS];
    let mut seg_count = 0usize;
    let mut cur_s = 0usize;
    let mut cycle_ok = true;
    loop {
        if visited_seg[cur_s] {
            cycle_ok = false;
            break;
        }
        visited_seg[cur_s] = true;
        seg_order[seg_count] = cur_s as u8;
        seg_count += 1;
        let end_j = ends[cur_s];
        if end_j == anchors[0] {
            break;
        }
        let Some(next_s) = anchors.iter().position(|&a| a == end_j) else {
            cycle_ok = false;
            break;
        };
        cur_s = next_s;
    }

    if !cycle_ok {
        arena.return_slab(scratch);
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut seg_chunks = [0u32; ANCHORS];
    for &seg in &arena.chunk_seg {
        seg_chunks[usize::from(seg)] += 1;
    }
    let mut cycle_chunks = 0usize;
    let mut cycle_bytes = 0usize;
    let mut seg_rank = [u8::MAX; ANCHORS];
    for (rank, &s) in seg_order[..seg_count].iter().enumerate() {
        seg_rank[usize::from(s)] = rank as u8;
        let c = seg_chunks[usize::from(s)] as usize;
        cycle_chunks += c;
        cycle_bytes += c * SLAB + usize::from(tail_span[usize::from(s)].1);
    }

    let all_chunks = arena.chunk_seg.len();
    if cycle_bytes == 0 || cycle_bytes > n {
        arena.return_slab(scratch);
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut seg_base = [0usize; ANCHORS];
    let mut acc = 0usize;
    for &s in &seg_order[..seg_count] {
        seg_base[usize::from(s)] = acc;
        acc += seg_chunks[usize::from(s)] as usize;
    }
    let mut seg_cursor = seg_base;
    let mut dead_cursor = cycle_chunks;
    arena.order.resize(all_chunks, 0);
    for (phys, &s) in arena.chunk_seg.iter().enumerate() {
        let su = usize::from(s);
        let dst = if seg_rank[su] != u8::MAX {
            let d = seg_cursor[su];
            seg_cursor[su] += 1;
            d
        } else {
            let d = dead_cursor;
            dead_cursor += 1;
            d
        };
        arena.order[dst] = phys as u16;
    }

    arena.visited.resize(all_chunks, false);
    for start_c in 0..all_chunks {
        if arena.visited[start_c] || usize::from(arena.order[start_c]) == start_c {
            arena.visited[start_c] = true;
            continue;
        }
        scratch.copy_from_slice(&out[start_c * SLAB..(start_c + 1) * SLAB]);
        let mut hole = start_c;
        loop {
            arena.visited[hole] = true;
            let src = usize::from(arena.order[hole]);
            if src == start_c {
                out[hole * SLAB..(hole + 1) * SLAB].copy_from_slice(&*scratch);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, hole * SLAB);
            hole = src;
        }
    }
    arena.return_slab(scratch);

    let mut src_chunk_end = cycle_chunks * SLAB;
    out.truncate(src_chunk_end);
    out.resize(cycle_bytes, 0);
    let mut dst_end = cycle_bytes;
    for &s in seg_order[..seg_count].iter().rev() {
        let su = usize::from(s);
        let (t_off, t_len) = tail_span[su];
        let t_len = usize::from(t_len);
        if t_len > 0 {
            dst_end -= t_len;
            let t_off = t_off as usize;
            out[dst_end..dst_end + t_len].copy_from_slice(&arena.tails[t_off..t_off + t_len]);
        }
        let c_bytes = (seg_chunks[su] as usize) * SLAB;
        if c_bytes > 0 {
            dst_end -= c_bytes;
            src_chunk_end -= c_bytes;
            if dst_end != src_chunk_end {
                out.copy_within(src_chunk_end..src_chunk_end + c_bytes, dst_end);
            }
        }
    }
    debug_assert_eq!(dst_end, 0);
    debug_assert_eq!(src_chunk_end, 0);

    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_decoupled(
    mode: DecoupledMode,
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
    if (edges.len() as u32) < MIN_ROWS {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }
    match mode {
        DecoupledMode::Dw8B64U16 => {
            walk_decoupled_inner::<8, 64, 2048, 24, true>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
        DecoupledMode::Dw8B128U16 => {
            walk_decoupled_inner::<8, 128, 2048, 24, true>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
        DecoupledMode::Dw8B128U32 => {
            walk_decoupled_inner::<8, 128, 2048, 24, false>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
        DecoupledMode::Dw12B64U16 => {
            walk_decoupled_inner::<12, 64, 2048, 24, true>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
        DecoupledMode::Dw12B128U16 => {
            walk_decoupled_inner::<12, 128, 2048, 24, true>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
        DecoupledMode::Dw12B128U32 => {
            walk_decoupled_inner::<12, 128, 2048, 24, false>(
                edges, spelling, inline, lens, n, mark, bits, arena, out,
            );
        }
    }
}
