#![forbid(unsafe_code)]

//! Decoupled `K`-lane forward chase-and-spell walk (`<= 80 KiB` bounded arena)
//! for the matched `Ctrl_Fwd_Sota` control (`Slot4 + OverlaidAos6 + Decoupled K=8 S=32`).

use crate::endpoint_overlay::{long_word, INLINE, LONG};
use crate::lanes_lf_decoupled::{repeat, WalkTelemetry};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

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

pub struct ArenaFwd<const SLAB: usize> {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
    codes: Vec<u16>,
}

impl<const SLAB: usize> Default for ArenaFwd<SLAB> {
    fn default() -> Self {
        Self {
            slabs: Vec::new(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
            codes: Vec::new(),
        }
    }
}

impl<const SLAB: usize> ArenaFwd<SLAB> {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB]>>()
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

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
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

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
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
        let len = lens[code];
        if len != LONG {
            let l = usize::from(len);
            if at + INLINE <= out.len() {
                out[at..at + INLINE].copy_from_slice(&inline16[code]);
                at = (at + l).min(n);
            } else {
                let take = l.min(n - at);
                out[at..at + take].copy_from_slice(&inline16[code][..take]);
                at += take;
            }
        } else {
            let word = long_word(&inline16[code], spelling);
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

struct Lane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct WalkFwd<'a, const ANCHORS: usize, const SLAB: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut ArenaFwd<SLAB>,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
    chase_iters: u64,
}

impl<const ANCHORS: usize, const SLAB: usize> WalkFwd<'_, ANCHORS, SLAB> {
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
    fn spell_batch<const LIT_FAST: bool>(&mut self, lane: &mut Lane<SLAB>, codes: &[u16]) {
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let mut o = usize::from(lane.off);
        for &c16 in codes {
            let code = usize::from(c16);
            if LIT_FAST && code < 256 && o < SLAB {
                lane.slab[o] = code as u8;
                o += 1;
                continue;
            }
            let len = lens[code];
            if len != LONG && o <= SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
                o += usize::from(len);
            } else if len == LONG {
                let word = long_word(&inline[code], spelling);
                let wlen = word.len();
                if wlen <= SLAB - o {
                    lane.slab[o..o + wlen].copy_from_slice(word);
                    o += wlen;
                } else {
                    lane.off = o as u16;
                    self.spill_word(lane, code, len);
                    o = usize::from(lane.off);
                    if self.bad {
                        return;
                    }
                }
            } else {
                lane.off = o as u16;
                self.spill_word(lane, code, len);
                o = usize::from(lane.off);
                if self.bad {
                    return;
                }
            }
        }
        lane.off = o as u16;
        if o == SLAB {
            self.flush_full_chunk(lane);
        }
    }

    #[inline(never)]
    fn run_decoupled<const K: usize, const B: usize, const LIT_FAST: bool>(
        &mut self,
        lanes: &mut [Lane<SLAB>],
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
                self.chase_iters += t as u64 + u64::from(hit_lane < K);
                if hit_lane < K {
                    extra_steps += hit_lane;
                }
                for i in 0..K {
                    let cnt = if i < hit_lane && hit_lane < K {
                        t + 1
                    } else {
                        t
                    };
                    if cnt > 0 {
                        self.spell_batch::<LIT_FAST>(&mut lanes[i], &codes[i * B..i * B + cnt]);
                        if self.bad {
                            break;
                        }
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
    fn run_one(&mut self, lane: &mut Lane<SLAB>) -> bool {
        while self.steps < self.m {
            let edge = self.edges[lane.j as usize];
            if (edge as i32) < 0 {
                return true;
            }
            self.word(lane, edge);
            self.steps += 1;
            self.chase_iters += 1;
            if self.bad {
                return false;
            }
        }
        (self.edges[lane.j as usize] & TAG) != 0
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_fwd_decoupled<
    const K: usize,
    const ANCHORS: usize,
    const SLAB: usize,
    const B: usize,
    const LIT_FAST: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaFwd<SLAB>,
    out: &mut Vec<u8>,
    tel: Option<&mut WalkTelemetry>,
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
    let need_codes = K * B;
    if arena.codes.len() < need_codes {
        arena.codes.resize(need_codes, 0);
    }
    let mut codes_buf = std::mem::take(&mut arena.codes);
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n - out.capacity());
    }
    let mut w = WalkFwd::<ANCHORS, SLAB> {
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
        chase_iters: 0,
    };
    let mut lanes: Vec<Lane<SLAB>> = Vec::with_capacity(K);
    for _ in 0..K {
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
        let active = lanes.len();
        let ok = if w.m - w.steps < active {
            w.run_one(&mut lanes[0])
        } else {
            match active {
                12 => w.run_decoupled::<12, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                11 => w.run_decoupled::<11, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                10 => w.run_decoupled::<10, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                9 => w.run_decoupled::<9, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                8 => w.run_decoupled::<8, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                7 => w.run_decoupled::<7, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                6 => w.run_decoupled::<6, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                5 => w.run_decoupled::<5, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                4 => w.run_decoupled::<4, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                3 => w.run_decoupled::<3, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                2 => w.run_decoupled::<2, B, LIT_FAST>(&mut lanes, &mut codes_buf),
                _ => w.run_decoupled::<1, B, LIT_FAST>(&mut lanes, &mut codes_buf),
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
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span, steps, chase_iters) =
        (w.bad, w.ends, w.tail_span, w.steps, w.chase_iters);
    arena.codes = codes_buf;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if let Some(t) = tel {
        t.steps += steps as u64;
        t.chase_iters += chase_iters;
        if bad {
            t.blocks_fallback += 1;
        } else {
            t.blocks_decoupled += 1;
        }
    }
    if bad {
        emit_fwd(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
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
        emit_fwd(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    // O(f + ANCHORS) chunk ordering in forward flush order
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
    for &s in &fwd_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit_fwd(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    // Backward pass inserting each segment's tail AFTER its full chunks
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
}
