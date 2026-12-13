//! Standalone `WB_Flat` 4-lane `lanes::walk` (`WB_L`) and exact fallback `emit_wb`.
//!
//! Preserves stock `lanes.rs`'s 16-anchor, 4-lane, 4 KiB-slab walk algorithm and bounded
//! `<= 80 KiB` Arena, replacing `lens[code]` + `inline16[code]` (17 B/code) with `WB_Flat`'s
//! zero-`lens` width-bucketed action classes (`~11 KiB` total L1d footprint) and `SLAB + 16`
//! padded slabs so short words (`1..=15 B`) never invoke `spill_word`.

#![forbid(unsafe_code)]

use super::wb_flat::ActionTable;

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words > 0 && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

#[derive(Default)]
pub(super) struct WbLanesArena {
    slabs: Vec<Box<[u8; SLAB + 16]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl WbLanesArena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB + 16]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB + 16].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB + 16]>) {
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
    slab: Box<[u8; SLAB + 16]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    wb: &'a ActionTable,
    bits: u32,
    mask: u32,
    arena: &'a mut WbLanesArena,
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

impl Walk<'_> {
    #[cold]
    #[inline(never)]
    fn flush_slab(&mut self, lane: &mut Lane, cur_off: usize) -> usize {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return 0;
        }
        self.out.extend_from_slice(&lane.slab[..SLAB]);
        self.arena.chunk_seg.push(lane.seg);
        let rem = cur_off - SLAB;
        if rem > 0 {
            lane.slab.copy_within(SLAB..cur_off, 0);
        }
        lane.off = rem as u16;
        rem
    }

    #[cold]
    #[inline(never)]
    fn spill_long(&mut self, lane: &mut Lane, code: usize) {
        let act = self.wb.act_long[code - self.wb.s16];
        let off = act.off as usize;
        let mut word = &self.spelling[off..off + act.base_len()];
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB - o);
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            word = &word[take..];
            if next_o == SLAB {
                self.flush_slab(lane, SLAB);
                if self.bad {
                    return;
                }
            } else {
                lane.off = next_o as u16;
            }
            if word.is_empty() {
                break;
            }
        }
        let o = usize::from(lane.off);
        lane.slab[o] = act.byte();
        let next_o = o + 1;
        if next_o == SLAB {
            self.flush_slab(lane, SLAB);
        } else {
            lane.off = next_o as u16;
        }
    }

    #[inline(always)]
    fn emit_code(&mut self, lane: &mut Lane, code: usize) {
        let mut o = usize::from(lane.off);
        let wb = self.wb;
        if code < 256 {
            lane.slab[o] = code as u8;
            o += 1;
        } else if code < wb.s2 {
            lane.slab[o..o + 2].copy_from_slice(&wb.act2[code - 256].to_le_bytes());
            o += 2;
        } else if code < wb.s4 {
            lane.slab[o..o + 4].copy_from_slice(&wb.act4[code - wb.s2].to_le_bytes());
            o += 3 + usize::from(code >= wb.s3);
        } else if code < wb.s8 {
            let v = wb.act8[code - wb.s4];
            lane.slab[o..o + 8].copy_from_slice(&v.to_le_bytes());
            o += (v >> 56) as usize;
        } else if code < wb.s16 {
            let v = wb.act16[code - wb.s8];
            lane.slab[o..o + 16].copy_from_slice(&v);
            o += usize::from(v[15]);
        } else {
            lane.off = o as u16;
            self.spill_long(lane, code);
            return;
        }
        if o >= SLAB {
            self.flush_slab(lane, o);
        } else {
            lane.off = o as u16;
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
            let code = (edge >> self.bits) as usize;
            lane.j = edge & self.mask;
            self.emit_code(lane, code);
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
        if off > 0 {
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
        let wb = self.wb;
        let act2 = &wb.act2;
        let act4 = &wb.act4;
        let act8 = &wb.act8;
        let act16 = &wb.act16;
        let act_long = &wb.act_long;
        let (s2, s3, s4, s8, s16) = (wb.s2, wb.s3, wb.s4, wb.s8, wb.s16);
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
                let mut o = off[i];
                if code < 256 {
                    lanes[i].slab[o] = code as u8;
                    o += 1;
                } else if code < s2 {
                    lanes[i].slab[o..o + 2].copy_from_slice(&act2[code - 256].to_le_bytes());
                    o += 2;
                } else if code < s4 {
                    lanes[i].slab[o..o + 4].copy_from_slice(&act4[code - s2].to_le_bytes());
                    o += 3 + usize::from(code >= s3);
                } else if code < s8 {
                    let v = act8[code - s4];
                    lanes[i].slab[o..o + 8].copy_from_slice(&v.to_le_bytes());
                    o += (v >> 56) as usize;
                } else if code < s16 {
                    let v = act16[code - s8];
                    lanes[i].slab[o..o + 16].copy_from_slice(&v);
                    o += usize::from(v[15]);
                } else {
                    let act = act_long[code - s16];
                    let blen = act.base_len();
                    if o + blen + 1 < SLAB {
                        let loff = act.off as usize;
                        lanes[i].slab[o..o + blen].copy_from_slice(&spelling[loff..loff + blen]);
                        lanes[i].slab[o + blen] = act.byte();
                        off[i] = o + blen + 1;
                        continue;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_long(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                        continue;
                    }
                }
                if o >= SLAB {
                    lanes[i].j = j[i];
                    off[i] = self.flush_slab(&mut lanes[i], o);
                    if self.bad {
                        break 'walk;
                    }
                } else {
                    off[i] = o;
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

/// 4-lane `WB_Flat` walk (same bounded-slab structure as stock `lanes::walk`).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    wb: &ActionTable,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut WbLanesArena,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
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
    let mut w = Walk {
        edges,
        spelling,
        wb,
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
    let Walk {
        bad,
        ends,
        tail_span,
        steps,
        ..
    } = w;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    // Order the segments along the cycle starting from anchor 0 (mark)
    let mut order_seg = [0usize; ANCHORS];
    let mut seen = [false; ANCHORS];
    let mut cur = 0usize;
    let mut cycle_ok = !bad && steps == m;
    if cycle_ok {
        for slot in &mut order_seg {
            if seen[cur] {
                cycle_ok = false;
                break;
            }
            seen[cur] = true;
            *slot = cur;
            let end_row = ends[cur];
            if let Some(next_seg) = anchors.iter().position(|&a| a == end_row) {
                cur = next_seg;
            } else {
                cycle_ok = false;
                break;
            }
        }
        cycle_ok &= cur == 0;
    }

    let full_chunks = arena.chunk_seg.len();
    let total_tail: usize = tail_span.iter().map(|&(_, l)| usize::from(l)).sum();
    if !cycle_ok || full_chunks * SLAB + total_tail != n {
        super::config::record_fallback();
        emit_wb(edges, &[], spelling, wb, n, mark, bits, out);
        return;
    }

    // Reorder full chunks in place using one recycled slab (same algorithm as stock lanes.rs)
    let mut seg_rank = [0usize; ANCHORS];
    let mut seg_chunks = [0usize; ANCHORS];
    for (rank, &seg) in order_seg.iter().enumerate() {
        seg_rank[seg] = rank;
    }
    for &seg in &arena.chunk_seg {
        seg_chunks[seg_rank[usize::from(seg)]] += 1;
    }
    let mut seg_chunk_start = [0usize; ANCHORS];
    let mut acc = 0usize;
    for r in 0..ANCHORS {
        seg_chunk_start[r] = acc;
        acc += seg_chunks[r];
    }
    let mut write_pos = seg_chunk_start;
    arena.order.resize(full_chunks, 0);
    for (ci, &seg) in arena.chunk_seg.iter().enumerate() {
        let r = seg_rank[usize::from(seg)];
        arena.order[write_pos[r]] = ci as u16;
        write_pos[r] += 1;
    }
    arena.visited.clear();
    arena.visited.resize(full_chunks, false);
    let mut tmp = arena.take_slab();
    for start in 0..full_chunks {
        if arena.visited[start] {
            continue;
        }
        let mut dst = start;
        let mut src = usize::from(arena.order[dst]);
        if src == dst {
            arena.visited[dst] = true;
            continue;
        }
        tmp[..SLAB].copy_from_slice(&out[dst * SLAB..(dst + 1) * SLAB]);
        while src != start {
            out.copy_within(src * SLAB..(src + 1) * SLAB, dst * SLAB);
            arena.visited[dst] = true;
            dst = src;
            src = usize::from(arena.order[dst]);
        }
        out[dst * SLAB..(dst + 1) * SLAB].copy_from_slice(&tmp[..SLAB]);
        arena.visited[dst] = true;
    }
    arena.return_slab(tmp);

    // Single backward shift inserting tails
    out.resize(n, 0);
    let mut dst_end = n;
    for r in (0..ANCHORS).rev() {
        let seg = order_seg[r];
        let (toff, tlen_u16) = tail_span[seg];
        let tlen = usize::from(tlen_u16);
        if tlen > 0 {
            dst_end -= tlen;
            let t0 = toff as usize;
            out[dst_end..dst_end + tlen].copy_from_slice(&arena.tails[t0..t0 + tlen]);
        }
        let ccount = seg_chunks[r];
        if ccount > 0 {
            let cbytes = ccount * SLAB;
            let src_start = seg_chunk_start[r] * SLAB;
            dst_end -= cbytes;
            if src_start != dst_end {
                out.copy_within(src_start..src_start + cbytes, dst_end);
            }
        }
    }
    debug_assert_eq!(dst_end, 0);
    super::config::record_wb_lanes(m);
}

/// Exact single-cursor fallback emitter for `WB_Flat` (handles short cycles, wide edges, and
/// malformed blocks with identical repeat-to-`n` semantics to `super::emit`).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_wb(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    wb: &ActionTable,
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark;
    let mut steps = 0usize;
    let m = edges.len();
    while out.len() < n && steps < m {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        steps += 1;
        let rem = n - out.len();
        if code < 256 {
            out.push(code as u8);
        } else if code < wb.s2 {
            let b = wb.act2[code - 256].to_le_bytes();
            out.extend_from_slice(&b[..rem.min(2)]);
        } else if code < wb.s4 {
            let b = wb.act4[code - wb.s2].to_le_bytes();
            let wlen = 3 + usize::from(code >= wb.s3);
            out.extend_from_slice(&b[..rem.min(wlen)]);
        } else if code < wb.s8 {
            let v = wb.act8[code - wb.s4];
            let wlen = (v >> 56) as usize;
            let b = v.to_le_bytes();
            out.extend_from_slice(&b[..rem.min(wlen)]);
        } else if code < wb.s16 {
            let v = wb.act16[code - wb.s8];
            let wlen = usize::from(v[15]);
            out.extend_from_slice(&v[..rem.min(wlen)]);
        } else {
            let act = wb.act_long[code - wb.s16];
            let loff = act.off as usize;
            let blen = act.base_len();
            let take = rem.min(blen);
            out.extend_from_slice(&spelling[loff..loff + take]);
            if out.len() < n {
                out.push(act.byte());
            }
        }
        if j == mark {
            break;
        }
    }
    if !out.is_empty() && out.len() < n {
        let period = out.len();
        while out.len() < n {
            let take = (n - out.len()).min(period);
            out.extend_from_within(..take);
        }
    }
}
