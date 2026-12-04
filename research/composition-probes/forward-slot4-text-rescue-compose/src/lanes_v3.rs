#![forbid(unsafe_code)]

//! Decoupled `K=8, S=32, SLAB=2048, B=128` forward chase-and-spell walks with:
//! 1. `V1` (`walk_fwd_chunklong`): `inline16` + `lens` + zero-`memcpy` inline 32-byte chunk `LONG`
//!    copy (`0 B` extra word-table heap, `+256 B` slab guard pad across 8 slabs).
//! 2. `V2` (`walk_fwd_packed32`): `PackedWord32` (`[u8; 32]`, byte 31 = len in `1..=31` or `LONG32`)
//!    + zero-`memcpy` inline 32-byte chunk `LONG` copy (zero `lens` array, single 32B `vmovdqu` for
//!      `1..=31 B` words).

use crate::endpoint_p32::{long_bounds32, long_word32, INLINE32, LONG32};
use openlf_decoupled_overlaid::endpoint_overlay::{long_word, INLINE, LONG};
use openlf_decoupled_overlaid::lanes_lf_decoupled::repeat;

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
pub const SLAB: usize = 2048;
pub const SLAB_PAD: usize = 32;
const SLAB_BUF: usize = SLAB + SLAB_PAD;

#[inline(always)]
pub fn fits(wide: bool, words: usize, m: u32, bits: u32, anchors: usize) -> bool {
    !wide
        && anchors > 0
        && bits < 31
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && m >= MIN_ROWS.max(anchors as u32)
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

#[derive(Default)]
pub struct ArenaPadded {
    #[allow(clippy::vec_box)]
    slabs: Vec<Box<[u8; SLAB_BUF]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
    codes: Vec<u16>,
}

impl ArenaPadded {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB_BUF
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB_BUF]>>()
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
            + self.codes.capacity() * 2
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB_BUF]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB_BUF].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB_BUF]>) {
        self.slabs.push(slab);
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

#[inline(always)]
fn long_bounds16(slot: &[u8; INLINE]) -> (usize, usize) {
    let start = u32::from_ne_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_ne_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    (start, end)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd_p32(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    words32: &[[u8; INLINE32]],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark;
    for _ in 0..edges.len() {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let w = &words32[code];
        let len = w[31];
        if len != LONG32 {
            let l = usize::from(len);
            if at + INLINE32 <= out.len() {
                out[at..at + INLINE32].copy_from_slice(w);
                at = (at + l).min(n);
            } else {
                let take = l.min(n - at);
                out[at..at + take].copy_from_slice(&w[..take]);
                at += take;
            }
        } else {
            let word = long_word32(w, spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at);
    repeat(n, out);
}

struct LaneP {
    slab: Box<[u8; SLAB_BUF]>,
    j: u32,
    off: u16,
    seg: u8,
}

trait WordDict {
    fn spell_batch(
        &self,
        lane: &mut LaneP,
        codes: &[u16],
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool;
    fn spell_one(
        &self,
        lane: &mut LaneP,
        code: usize,
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool;
}

struct Dict16ChunkLong<'a> {
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    spelling: &'a [u8],
}

impl WordDict for Dict16ChunkLong<'_> {
    #[inline(never)]
    fn spell_batch(
        &self,
        lane: &mut LaneP,
        codes: &[u16],
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool {
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let sp_len = spelling.len();
        let mut o = usize::from(lane.off);
        for &c16 in codes {
            let code = usize::from(c16);
            let len = lens[code];
            if len != LONG && o + usize::from(len) <= SLAB {
                lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
                o += usize::from(len);
            } else if len == LONG {
                let (start, end) = long_bounds16(&inline[code]);
                let wlen = end.saturating_sub(start);
                if o + wlen <= SLAB && end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        lane.slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                } else {
                    lane.off = o as u16;
                    if !spill_slice(lane, long_word(&inline[code], spelling), flush) {
                        return false;
                    }
                    o = usize::from(lane.off);
                }
            } else {
                lane.off = o as u16;
                if !spill_slice(lane, &inline[code][..usize::from(len)], flush) {
                    return false;
                }
                o = usize::from(lane.off);
            }
        }
        lane.off = o as u16;
        if o == SLAB && !flush(lane) {
            return false;
        }
        true
    }

    #[inline(always)]
    fn spell_one(
        &self,
        lane: &mut LaneP,
        code: usize,
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool {
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o + usize::from(len) <= SLAB {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
            if usize::from(lane.off) == SLAB {
                return flush(lane);
            }
            true
        } else {
            let word = if len == LONG {
                long_word(&self.inline[code], self.spelling)
            } else {
                &self.inline[code][..usize::from(len)]
            };
            spill_slice(lane, word, flush)
        }
    }
}

struct Dict32ChunkLong<'a> {
    words32: &'a [[u8; INLINE32]],
    spelling: &'a [u8],
}

impl WordDict for Dict32ChunkLong<'_> {
    #[inline(never)]
    fn spell_batch(
        &self,
        lane: &mut LaneP,
        codes: &[u16],
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool {
        let words = self.words32;
        let spelling = self.spelling;
        let sp_len = spelling.len();
        let mut o = usize::from(lane.off);
        for &c16 in codes {
            let w = &words[usize::from(c16)];
            let wl = w[31];
            if wl != LONG32 && o + usize::from(wl) <= SLAB {
                lane.slab[o..o + 32].copy_from_slice(w);
                o += usize::from(wl);
            } else if wl == LONG32 {
                let (start, end) = long_bounds32(w);
                let wlen = end.saturating_sub(start);
                if o + wlen <= SLAB && end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        lane.slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                } else {
                    lane.off = o as u16;
                    if !spill_slice(lane, long_word32(w, spelling), flush) {
                        return false;
                    }
                    o = usize::from(lane.off);
                }
            } else {
                lane.off = o as u16;
                if !spill_slice(lane, &w[..usize::from(wl)], flush) {
                    return false;
                }
                o = usize::from(lane.off);
            }
        }
        lane.off = o as u16;
        if o == SLAB && !flush(lane) {
            return false;
        }
        true
    }

    #[inline(always)]
    fn spell_one(
        &self,
        lane: &mut LaneP,
        code: usize,
        flush: &mut impl FnMut(&mut LaneP) -> bool,
    ) -> bool {
        let w = &self.words32[code];
        let wl = w[31];
        let o = usize::from(lane.off);
        if wl != LONG32 && o + usize::from(wl) <= SLAB {
            lane.slab[o..o + 32].copy_from_slice(w);
            lane.off = (o + usize::from(wl)) as u16;
            if usize::from(lane.off) == SLAB {
                return flush(lane);
            }
            true
        } else {
            let word = if wl == LONG32 {
                long_word32(w, self.spelling)
            } else {
                &w[..usize::from(wl)]
            };
            spill_slice(lane, word, flush)
        }
    }
}

#[cold]
#[inline(never)]
fn spill_slice(
    lane: &mut LaneP,
    mut word: &[u8],
    flush: &mut impl FnMut(&mut LaneP) -> bool,
) -> bool {
    loop {
        let o = usize::from(lane.off);
        let take = word.len().min(SLAB.saturating_sub(o));
        lane.slab[o..o + take].copy_from_slice(&word[..take]);
        let next_o = o + take;
        lane.off = next_o as u16;
        word = &word[take..];
        if next_o == SLAB && !flush(lane) {
            return false;
        }
        if word.is_empty() {
            return true;
        }
    }
}

struct WalkCore<'a, const ANCHORS: usize> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
    arena: &'a mut ArenaPadded,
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

impl<const ANCHORS: usize> WalkCore<'_, ANCHORS> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(
        out: &mut Vec<u8>,
        chunk_seg: &mut Vec<u8>,
        n: usize,
        bad: &mut bool,
        lane: &mut LaneP,
    ) -> bool {
        if out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
            *bad = true;
            lane.off = 0;
            return false;
        }
        out.extend_from_slice(&lane.slab[..SLAB]);
        chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    fn start<D: WordDict>(&mut self, dict: &D, lane: &mut LaneP) -> bool {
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
            let out = &mut self.out;
            let chunk_seg = &mut self.arena.chunk_seg;
            let n = self.n;
            let bad = &mut self.bad;
            if !dict.spell_one(lane, code, &mut |ln| {
                Self::flush_full_chunk(out, chunk_seg, n, bad, ln)
            }) {
                return false;
            }
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    fn hit(&mut self, lane: &mut LaneP) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            let out = &mut self.out;
            let chunk_seg = &mut self.arena.chunk_seg;
            let n = self.n;
            let bad = &mut self.bad;
            Self::flush_full_chunk(out, chunk_seg, n, bad, lane);
        } else if off > 0 {
            let max_tails = ANCHORS * SLAB;
            match self.arena.push_tail(&lane.slab[..off], max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run_decoupled<const K: usize, const B: usize, D: WordDict>(
        &mut self,
        dict: &D,
        lanes: &mut [LaneP],
        codes_buf: &mut [u16],
    ) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
        let mut extra_steps = 0usize;
        let mut hit = false;
        let codes = &mut codes_buf[..K * B];

        while done < iters {
            let lim = B.min(iters - done);
            let mut t = 0usize;
            let mut hit_lane = K;
            'chase: while t < lim {
                for i in 0..K {
                    let e = edges[j[i] as usize];
                    if (e as i32) < 0 {
                        hit = true;
                        hit_lane = i;
                        break 'chase;
                    }
                    j[i] = e & mask;
                    codes[i * B + t] = (e >> bits) as u16;
                }
                t += 1;
            }
            if t > 0 || hit_lane < K {
                done += t;
                if hit_lane < K {
                    extra_steps += hit_lane;
                }
                let out = &mut self.out;
                let chunk_seg = &mut self.arena.chunk_seg;
                let n = self.n;
                let bad = &mut self.bad;
                for i in 0..K {
                    let cnt = if i < hit_lane && hit_lane < K {
                        t + 1
                    } else {
                        t
                    };
                    if cnt > 0
                        && !dict.spell_batch(&mut lanes[i], &codes[i * B..i * B + cnt], &mut |ln| {
                            Self::flush_full_chunk(out, chunk_seg, n, bad, ln)
                        })
                    {
                        break;
                    }
                }
                if self.bad {
                    break;
                }
            }
            if hit {
                break;
            }
        }
        self.steps += K * done + extra_steps;
        for i in 0..K {
            lanes[i].j = j[i];
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    #[inline(never)]
    fn run_one<D: WordDict>(&mut self, dict: &D, lane: &mut LaneP) -> bool {
        while self.steps < self.m {
            let edge = self.edges[lane.j as usize];
            if (edge as i32) < 0 {
                return true;
            }
            let code = (edge >> self.bits) as usize;
            lane.j = edge & self.mask;
            let out = &mut self.out;
            let chunk_seg = &mut self.arena.chunk_seg;
            let n = self.n;
            let bad = &mut self.bad;
            if !dict.spell_one(lane, code, &mut |ln| {
                Self::flush_full_chunk(out, chunk_seg, n, bad, ln)
            }) {
                return false;
            }
            self.steps += 1;
        }
        (self.edges[lane.j as usize] & TAG) != 0
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_core<const K: usize, const ANCHORS: usize, const B: usize, D: WordDict>(
    dict: &D,
    edges: &mut [u32],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaPadded,
    out: &mut Vec<u8>,
) -> bool {
    let m = edges.len();
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    let need_codes = K * B;
    if arena.codes.len() < need_codes {
        arena.codes.resize(need_codes, 0);
    }
    let mut codes_buf = std::mem::take(&mut arena.codes);
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n - out.capacity());
    }
    let mut w = WalkCore::<ANCHORS> {
        edges,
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
    let mut lanes: Vec<LaneP> = Vec::with_capacity(K);
    for _ in 0..K {
        let slab = w.arena.take_slab();
        let mut lane = LaneP {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(dict, &mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let active = lanes.len();
        let ok = if w.m - w.steps < active {
            w.run_one(dict, &mut lanes[0])
        } else {
            match active {
                8 => w.run_decoupled::<8, B, D>(dict, &mut lanes, &mut codes_buf),
                7 => w.run_decoupled::<7, B, D>(dict, &mut lanes, &mut codes_buf),
                6 => w.run_decoupled::<6, B, D>(dict, &mut lanes, &mut codes_buf),
                5 => w.run_decoupled::<5, B, D>(dict, &mut lanes, &mut codes_buf),
                4 => w.run_decoupled::<4, B, D>(dict, &mut lanes, &mut codes_buf),
                3 => w.run_decoupled::<3, B, D>(dict, &mut lanes, &mut codes_buf),
                2 => w.run_decoupled::<2, B, D>(dict, &mut lanes, &mut codes_buf),
                _ => w.run_decoupled::<1, B, D>(dict, &mut lanes, &mut codes_buf),
            }
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(dict, &mut lanes[i]) {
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
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    arena.codes = codes_buf;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        return false;
    }

    let mut fwd_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        fwd_segs[num_cycle] = seg as u8;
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
        return false;
    }

    let f = arena.chunk_seg.len();
    let mut seg_chunks = [0usize; ANCHORS];
    for &owner in &arena.chunk_seg {
        seg_chunks[usize::from(owner)] += 1;
    }
    let mut seg_write = [0usize; ANCHORS];
    let mut on_cycle_chunks = 0usize;
    for &s in &fwd_segs[..num_cycle] {
        let su = usize::from(s);
        seg_write[su] = on_cycle_chunks;
        on_cycle_chunks += seg_chunks[su];
    }
    let mut off_write = on_cycle_chunks;
    arena.order.clear();
    arena.order.resize(f, 0);
    for (chunk_id, &owner_u8) in arena.chunk_seg.iter().enumerate() {
        let owner = usize::from(owner_u8);
        if in_cycle[owner] {
            let pos = seg_write[owner];
            arena.order[pos] = chunk_id as u16;
            seg_write[owner] = pos + 1;
        } else {
            arena.order[off_write] = chunk_id as u16;
            off_write += 1;
        }
    }

    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = &mut arena.slabs[0][..SLAB];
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
    for &s in &fwd_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        return false;
    }

    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in fwd_segs[..num_cycle].iter().rev() {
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
    true
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_fwd_chunklong(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaPadded,
    out: &mut Vec<u8>,
) {
    let dict = Dict16ChunkLong {
        inline,
        lens,
        spelling,
    };
    if !walk_core::<8, 32, 128, _>(&dict, edges, n, mark, bits, arena, out) {
        openlf_decoupled_overlaid::lanes_fwd_decoupled::emit_fwd(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            out,
        );
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_fwd_packed32(
    edges: &mut [u32],
    spelling: &[u8],
    words32: &[[u8; INLINE32]],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaPadded,
    out: &mut Vec<u8>,
) {
    let dict = Dict32ChunkLong { words32, spelling };
    if !walk_core::<8, 32, 128, _>(&dict, edges, n, mark, bits, arena, out) {
        emit_fwd_p32(edges, &[], spelling, words32, n, mark, bits, out);
    }
}
