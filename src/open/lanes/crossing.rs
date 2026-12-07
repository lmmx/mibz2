//! Research only (`ideal-crossing`): the four-lane walk given supplied information
//! (`crate::ideal::crossing`). The record side derives, from a block's built structures, each
//! segment's code IDs in traversal order, the marked row's cycle of segments and each
//! segment's exact destination span; the replay side walks with neither (the vendored copy of
//! the shipped walk), the codes (a), the spans (b) or both (c). Every arm writes exactly the
//! shipped block or falls back to the shipped bounded walk (`super::emit`).

#![forbid(unsafe_code)]

use super::super::{emit, long_word, INLINE, LONG};
use super::{Arena, Lane, ANCHORS, LANES, SLAB, TAG};
use crate::ideal::crossing::{self as ix, Crossing, OFF_CYCLE, SEGMENTS};

const _: () = assert!(ANCHORS == SEGMENTS);

fn anchors_of(m: usize, mark: u32) -> [u32; ANCHORS] {
    std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    })
}

#[inline(always)]
fn word_len(code: usize, inline: &[[u8; INLINE]], lens: &[u8], spelling: &[u8]) -> usize {
    let len = lens[code];
    if len == LONG {
        long_word(&inline[code], spelling).len()
    } else {
        usize::from(len)
    }
}

/// The supplied information for a four-lane block (`lanes::fits`, no predecessor), from its
/// untagged forward `edges`: `None` where the shipped walk would itself abandon the block.
#[allow(clippy::too_many_arguments)]
pub(crate) fn trace(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
) -> Option<Box<Crossing>> {
    let got = trace_inner(edges, spelling, inline, lens, n, mark, bits);
    ix::count_traced(got.is_some());
    got
}

fn trace_inner(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
) -> Option<Box<Crossing>> {
    let m = edges.len();
    if m < ANCHORS || mark as usize >= m {
        return None;
    }
    let mask = (1u32 << bits) - 1;
    let anchors = anchors_of(m, mark);
    let nw = lens.len().min(inline.len());
    let mut codes: Vec<u32> = Vec::with_capacity(m);
    let mut seg_off = [0u32; SEGMENTS + 1];
    let mut seg_len = [0usize; SEGMENTS];
    let mut ends = [u32::MAX; SEGMENTS];
    for k in 0..SEGMENTS {
        seg_off[k] = codes.len() as u32;
        let mut j = anchors[k];
        loop {
            if codes.len() >= m {
                return None;
            }
            let e = edges[j as usize] & !TAG;
            let code = (e >> bits) as usize;
            if code >= nw {
                return None;
            }
            codes.push(code as u32);
            seg_len[k] += word_len(code, inline, lens, spelling);
            if seg_len[k] > n {
                return None;
            }
            j = e & mask;
            if j as usize >= m {
                return None;
            }
            if anchors.contains(&j) {
                ends[k] = j;
                break;
            }
        }
    }
    seg_off[SEGMENTS] = codes.len() as u32;
    // the marked row's cycle of segments from segment 0, exactly as the shipped walk orders it
    let mut in_cycle = [false; SEGMENTS];
    let mut order = [0usize; SEGMENTS];
    let mut num = 0;
    let mut seg = 0;
    for _ in 0..SEGMENTS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        order[num] = seg;
        num += 1;
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let mut span_start = [OFF_CYCLE; SEGMENTS];
    let mut span_len = [0u32; SEGMENTS];
    let mut at = 0usize;
    for &s in &order[..num] {
        span_start[s] = at as u32;
        span_len[s] = seg_len[s] as u32;
        at += seg_len[s];
    }
    if at == 0 || at > n {
        return None;
    }
    Some(Box::new(Crossing {
        seg_off,
        codes: codes.into_boxed_slice(),
        span_start,
        span_len,
        cycle_bytes: at as u32,
    }))
}

/// The block's `n` bytes into `out` under `arm` (not [`ix::Arm::Shipped`]). `scratch` holds a
/// copy of the built `edges` when `arm.chases()` (anchors are tagged and cleared in place);
/// `built_edges` are the recorded, untagged edges, read only by the bounded fallback.
#[allow(clippy::too_many_arguments)]
pub(crate) fn walk(
    arm: ix::Arm,
    x: &Crossing,
    scratch: &mut [u32],
    built_edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    // (lead 6b) the slab walks spell at a reserve ahead of the block when the output's origin
    // is to be chosen after RLE1 (`ideal::origin`); the direct walks and the fallback do not
    let base = match (arm, crate::ideal::origin::origin()) {
        (_, crate::ideal::origin::Origin::Zero) => 0,
        (ix::Arm::Vendored | ix::Arm::Codes, _) => crate::ideal::origin::PAD,
        _ => 0,
    };
    walk_at(
        arm,
        base,
        x,
        scratch,
        built_edges,
        spelling,
        inline,
        lens,
        n,
        mark,
        bits,
        arena,
        out,
    );
}

/// `walk`, the slab walks spelling the block at `out[base..]` (`out[..base]` zeroed; the
/// direct walks and the fallback ignore `base` and spell from byte zero). Leaves the reserve
/// actually used in `ideal::origin`'s `spelled_at`.
#[allow(clippy::too_many_arguments)]
fn walk_at(
    arm: ix::Arm,
    base: usize,
    x: &Crossing,
    scratch: &mut [u32],
    built_edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    let base = match arm {
        ix::Arm::Vendored | ix::Arm::Codes => base,
        _ => 0,
    };
    let m = built_edges.len();
    let anchors = anchors_of(m, mark);
    let chases = arm.chases();
    if chases {
        for &a in &anchors {
            scratch[a as usize] |= TAG;
        }
    }
    let ok = match arm {
        ix::Arm::Vendored => slabs::<false>(
            x, scratch, spelling, inline, lens, n, mark, bits, &anchors, arena, base, out,
        ),
        ix::Arm::Codes => slabs::<true>(
            x,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            &anchors,
            arena,
            base,
            out,
        ),
        ix::Arm::Spans => {
            direct::<false>(x, scratch, &anchors, spelling, inline, lens, n, bits, out)
        }
        ix::Arm::Both => direct::<true>(x, &[], &anchors, spelling, inline, lens, n, bits, out),
        ix::Arm::Shipped => unreachable!("the shipped arm runs lanes::walk"),
    };
    if chases {
        for &a in &anchors {
            scratch[a as usize] &= !TAG;
        }
    }
    if ok {
        repeat_at(base, n, out);
        crate::ideal::origin::set_spelled_at(base);
    } else {
        ix::count_bad();
        emit(built_edges, &[], spelling, inline, lens, n, mark, bits, out);
        crate::ideal::origin::set_spelled_at(0);
    }
}

/// `open::repeat` past a reserve: the block in `out[base..]` (its marked cycle) repeated to `n`
fn repeat_at(base: usize, n: usize, out: &mut Vec<u8>) {
    assert!(out.len() > base && out.len() - base <= n);
    while out.len() - base < n {
        let have = out.len() - base;
        let take = have.min(n - have);
        out.extend_from_within(base..base + take);
    }
}

// ---------------------------------------------------------------------------------------------
// The vendored slab walk (shipped `lanes::walk`, copied), optionally fed supplied codes (a).
// ---------------------------------------------------------------------------------------------

struct Slabs<'a, const CODES: bool> {
    edges: &'a [u32],
    codes: &'a [u32],
    seg_off: &'a [u32; SEGMENTS + 1],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    /// the reserve ahead of the block's first byte in `out` (lead 6b; 0 otherwise)
    base: usize,
    n: usize,
    steps: usize,
    m: usize,
    anchors: &'a [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl<const CODES: bool> Slabs<'_, CODES> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() - self.base + SLAB > self.n
            || self.arena.chunk_seg.len() >= u16::MAX as usize
        {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    /// The lane's next code and its cursor after it (`j` is a row, or with `CODES` a position)
    #[inline(always)]
    fn step(&self, j: u32) -> (usize, u32) {
        if CODES {
            (self.codes[j as usize] as usize, j + 1)
        } else {
            let e = self.edges[j as usize] & !TAG;
            ((e >> self.bits) as usize, e & self.mask)
        }
    }

    #[inline(always)]
    fn at_end(&self, lane: &Lane) -> bool {
        if CODES {
            lane.j == self.seg_off[usize::from(lane.seg) + 1]
        } else {
            self.edges[lane.j as usize] & TAG != 0
        }
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, code: usize) {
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
            let first = if CODES {
                self.seg_off[usize::from(lane.seg)]
            } else {
                self.anchors[usize::from(lane.seg)]
            };
            let (code, j) = self.step(first);
            lane.j = j;
            self.word(lane, code);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if !self.at_end(lane) {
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
        let codes = self.codes;
        let seg_off = self.seg_off;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let end: [u32; K] = std::array::from_fn(|i| seg_off[usize::from(lanes[i].seg) + 1]);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let code: [usize; K] = if CODES {
                if (0..K).any(|i| j[i] == end[i]) {
                    hit = true;
                    break;
                }
                let c = std::array::from_fn(|i| codes[j[i] as usize] as usize);
                for ji in j.iter_mut() {
                    *ji += 1;
                }
                c
            } else {
                let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
                if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                    hit = true;
                    break;
                }
                for i in 0..K {
                    j[i] = e[i] & mask;
                }
                std::array::from_fn(|i| (e[i] >> bits) as usize)
            };
            done += 1;
            for i in 0..K {
                let code = code[i];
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
        hit || (0..K).any(|i| self.at_end(&lanes[i]))
    }
}

/// The vendored walk and assembly; `false` where the shipped walk would fall back.
#[allow(clippy::too_many_arguments)]
fn slabs<const CODES: bool>(
    x: &Crossing,
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    anchors: &[u32; ANCHORS],
    arena: &mut Arena,
    base: usize,
    out: &mut Vec<u8>,
) -> bool {
    let m = if CODES { x.codes.len() } else { edges.len() };
    arena.reset();
    out.clear();
    if out.capacity() < base + n {
        out.reserve_exact(base + n);
    }
    // (lead 6b) the reserve's bytes are never read as output; zeroed so the buffer is
    // initialized, and charged
    out.resize(base, 0);
    let mut w = Slabs::<CODES> {
        edges,
        codes: &x.codes,
        seg_off: &x.seg_off,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        base,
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
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    if bad {
        return false;
    }

    // The marked row's cycle of segments: traced from the rows reached, as shipped, or (with
    // the codes supplied) the recorded order, which is part of the codes' traversal order.
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    if CODES {
        let _ = ends;
        let mut order: [(u32, u8); ANCHORS] = [(u32::MAX, 0); ANCHORS];
        for (s, o) in order.iter_mut().enumerate() {
            *o = (x.span_start[s], s as u8);
        }
        order.sort_unstable();
        for &(start, s) in &order {
            if start == OFF_CYCLE {
                break;
            }
            in_cycle[usize::from(s)] = true;
            cycle_segs[num_cycle] = s;
            num_cycle += 1;
        }
    } else {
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
    }

    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), base + f * SLAB);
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
        let out = &mut out[base..];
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
    out.truncate(base + src);
    out.resize(base + cycle_bytes, 0);
    let out = &mut out[base..];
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
    src == 0 && dst == 0
}

// ---------------------------------------------------------------------------------------------
// Direct to the destination (b, c): each lane writes its segment straight into its span.
// ---------------------------------------------------------------------------------------------

/// One lane of the direct walk: cursor `j` (a row, or with codes a position), its segment's
/// end position (codes), and its write cursor and end in the block buffer.
#[derive(Clone, Copy, Default)]
struct Cursor {
    j: u32,
    end_code: u32,
    at: usize,
    end: usize,
}

/// Write one word at `c.at` within `[.., c.end)`; `false` if it would pass the span's end.
#[inline(always)]
fn put(
    out: &mut [u8],
    c: &mut Cursor,
    code: usize,
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) -> bool {
    let len = lens[code];
    let o = c.at;
    if len != LONG && o + INLINE <= c.end {
        out[o..o + INLINE].copy_from_slice(&inline[code]);
        c.at = o + usize::from(len);
        true
    } else {
        put_exact(out, c, code, len, inline, spelling)
    }
}

#[cold]
#[inline(never)]
fn put_exact(
    out: &mut [u8],
    c: &mut Cursor,
    code: usize,
    len: u8,
    inline: &[[u8; INLINE]],
    spelling: &[u8],
) -> bool {
    let word = if len == LONG {
        long_word(&inline[code], spelling)
    } else {
        &inline[code][..usize::from(len)]
    };
    let o = c.at;
    if o + word.len() > c.end {
        return false;
    }
    out[o..o + word.len()].copy_from_slice(word);
    c.at = o + word.len();
    true
}

#[allow(clippy::too_many_arguments)]
fn direct<const CODES: bool>(
    x: &Crossing,
    edges: &[u32],
    anchors: &[u32; ANCHORS],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    bits: u32,
    out: &mut Vec<u8>,
) -> bool {
    let cb = x.cycle_bytes as usize;
    let need = cb + INLINE;
    if out.len() < need || out.capacity() < n.max(need) {
        let t = std::time::Instant::now();
        let grown = need.saturating_sub(out.len()) as u64;
        // as the shipped walk, room for the whole block (periodic blocks repeat in place)
        out.reserve(n.max(need).saturating_sub(out.len()));
        if out.len() < need {
            out.resize(need, 0);
        }
        ix::count_grown(grown, t.elapsed().as_nanos().min(u64::MAX as u128) as u64);
    }
    let nw = lens.len().min(inline.len());
    let (lens, inline) = (&lens[..nw], &inline[..nw]);
    let mask = (1u32 << bits) - 1;
    let m = if CODES { x.codes.len() } else { edges.len() };
    // on-cycle segments in index order, as the shipped walk hands them to lanes
    let mut segs = [0u8; SEGMENTS];
    let mut nseg = 0;
    for s in 0..SEGMENTS {
        if x.span_start[s] != OFF_CYCLE {
            segs[nseg] = s as u8;
            nseg += 1;
        }
    }
    let mut steps = 0usize;
    let mut next = 0usize;
    let buf = out.as_mut_slice();
    // start a segment's first word; `None` when no segment is left, `Some(false)` if bad
    let open = |next: &mut usize, steps: &mut usize, buf: &mut [u8]| -> Option<(Cursor, bool)> {
        if *next == nseg {
            return None;
        }
        let s = usize::from(segs[*next]);
        *next += 1;
        let start = x.span_start[s] as usize;
        let mut c = Cursor {
            j: 0,
            end_code: x.seg_off[s + 1],
            at: start,
            end: start + x.span_len[s] as usize,
        };
        let code = if CODES {
            c.j = x.seg_off[s] + 1;
            x.codes[x.seg_off[s] as usize] as usize
        } else {
            let e = edges[anchors[s] as usize] & !TAG;
            c.j = e & mask;
            (e >> bits) as usize
        };
        *steps += 1;
        if code >= nw {
            return Some((c, false));
        }
        let ok = put(buf, &mut c, code, inline, lens, spelling);
        Some((c, ok))
    };
    let done = |c: &Cursor| -> bool {
        if CODES {
            c.j == c.end_code
        } else {
            edges[c.j as usize] & TAG != 0
        }
    };
    let mut cur: [Cursor; LANES] = [Cursor::default(); LANES];
    let mut live = 0usize;
    // fill lanes, retiring segments whose first word already ends them
    let refill =
        |slot: &mut Cursor, next: &mut usize, steps: &mut usize, buf: &mut [u8]| -> Option<bool> {
            loop {
                let (c, ok) = open(next, steps, buf)?;
                if !ok {
                    return Some(false);
                }
                if done(&c) {
                    if c.at != c.end {
                        return Some(false);
                    }
                    continue;
                }
                *slot = c;
                return Some(true);
            }
        };
    for _ in 0..LANES {
        let mut slot = Cursor::default();
        match refill(&mut slot, &mut next, &mut steps, buf) {
            Some(true) => {
                cur[live] = slot;
                live += 1;
            }
            Some(false) => return false,
            None => break,
        }
    }
    while live > 0 {
        if steps > m {
            return false;
        }
        // step every live lane until one ends its segment
        let ended = match live {
            4 => run_direct::<4, CODES>(
                &mut cur, x, edges, bits, mask, inline, lens, spelling, buf, &mut steps, m,
            ),
            3 => run_direct::<3, CODES>(
                &mut cur, x, edges, bits, mask, inline, lens, spelling, buf, &mut steps, m,
            ),
            2 => run_direct::<2, CODES>(
                &mut cur, x, edges, bits, mask, inline, lens, spelling, buf, &mut steps, m,
            ),
            _ => run_direct::<1, CODES>(
                &mut cur, x, edges, bits, mask, inline, lens, spelling, buf, &mut steps, m,
            ),
        };
        if !ended {
            return false;
        }
        let mut i = 0;
        while i < live {
            if done(&cur[i]) {
                if cur[i].at != cur[i].end {
                    return false;
                }
                let mut slot = Cursor::default();
                match refill(&mut slot, &mut next, &mut steps, buf) {
                    Some(true) => cur[i] = slot,
                    Some(false) => return false,
                    None => {
                        live -= 1;
                        cur[i] = cur[live];
                        continue;
                    }
                }
            }
            i += 1;
        }
    }
    if next != nseg || steps > m {
        return false;
    }
    out.truncate(cb);
    true
}

/// `K` lanes in step until one reaches its segment's end; `false` if a word passes its span
/// or the step budget runs out first.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_direct<const K: usize, const CODES: bool>(
    cur: &mut [Cursor; LANES],
    x: &Crossing,
    edges: &[u32],
    bits: u32,
    mask: u32,
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    buf: &mut [u8],
    steps: &mut usize,
    m: usize,
) -> bool {
    let c = &mut cur[..K];
    let codes = &x.codes;
    let mut done = 0usize;
    let budget = (m.saturating_sub(*steps)) / K;
    loop {
        if done >= budget {
            break;
        }
        let code: [usize; K] = if CODES {
            if (0..K).any(|i| c[i].j == c[i].end_code) {
                break;
            }
            let v = std::array::from_fn(|i| codes[c[i].j as usize] as usize);
            for ci in c.iter_mut() {
                ci.j += 1;
            }
            v
        } else {
            let e: [u32; K] = std::array::from_fn(|i| edges[c[i].j as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                break;
            }
            for i in 0..K {
                c[i].j = e[i] & mask;
            }
            std::array::from_fn(|i| (e[i] >> bits) as usize)
        };
        done += 1;
        for i in 0..K {
            if !put(buf, &mut c[i], code[i], inline, lens, spelling) {
                *steps += K * done;
                return false;
            }
        }
    }
    *steps += K * done;
    // a valid walk has a lane at its segment's end now
    (0..K).any(|i| {
        if CODES {
            c[i].j == c[i].end_code
        } else {
            edges[c[i].j as usize] & TAG != 0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::b5::{plain, runs_column, Lcg};
    use super::super::super::{Cap, Kernel, Runs, LIMIT};
    use super::*;
    use crate::ideal::crossing::Arm;

    /// Every non-shipped arm, given the block's supplied information, writes exactly the plain
    /// inverse into an empty buffer and into poisoned recycled shorter and longer ones; `None` if
    /// the block is not a four-lane block.
    fn check(k: &mut Kernel, l: &[u8], p: u32) -> Option<bool> {
        let r = Runs::of_column(l);
        let want = plain(l, p);
        let n = l.len();
        let mut out = Vec::new();
        let (stats, mark, bits) =
            k.construct_capped::<true, true>(r.records(), n as u32, p, LIMIT, Cap::NONE, &mut out)?;
        let m = stats.retained;
        if k.predecessor.is_some()
            || !super::super::fits(!k.extra.is_empty(), k.lens.len(), m as u32, bits)
        {
            return None;
        }
        let edges: Vec<u32> = k.edges[..m].to_vec();
        let x = trace(&edges, &k.spelling, &k.inline16, &k.lens, n, mark, bits)
            .expect("a valid four-lane block traces");
        assert_eq!(x.seg_off[SEGMENTS] as usize, x.codes.len());
        assert!(x.codes.len() <= m);
        let mut arena = Arena::default();
        for arm in [Arm::Vendored, Arm::Codes, Arm::Spans, Arm::Both] {
            for (recycled, base) in [
                (0usize, 0usize),
                (n / 2, 0),
                (n + 100, 0),
                (0, 256),
                (n / 2, 3),
                (n + 400, 256),
            ] {
                out.clear();
                out.extend(std::iter::repeat_n(0x5a, recycled));
                let mut scratch = edges.clone();
                walk_at(
                    arm,
                    base,
                    &x,
                    if arm.chases() { &mut scratch } else { &mut [] },
                    &edges,
                    &k.spelling,
                    &k.inline16,
                    &k.lens,
                    n,
                    mark,
                    bits,
                    &mut arena,
                    &mut out,
                );
                // (lead 6b) the slab walks spell past the reserve; the direct ones ignore it
                let at = crate::ideal::origin::take_spelled_at();
                let used = if matches!(arm, Arm::Vendored | Arm::Codes) {
                    base
                } else {
                    0
                };
                assert_eq!(at, used, "spelled_at, arm {arm:?}");
                assert!(
                    out[at..] == want[..],
                    "n {n}, row {p}, arm {arm:?}, recycled {recycled}, base {base}"
                );
                assert_eq!(scratch, edges, "anchor tags cleared");
                assert_eq!(ix::take_stats().bad, 0, "arm {arm:?} fell back");
            }
        }
        Some(x.span_start.contains(&OFF_CYCLE))
    }

    #[test]
    fn every_arm_matches_the_plain_inverse() {
        let _ = ix::take_stats();
        let mut g = Lcg(0x6372_6f73);
        let mut k = Kernel::default();
        let mut taken = 0;
        for &n in &[300usize, 1000, 4097, 33_000, 70_000, 200_000] {
            for &alphabet in &[1u32, 2, 3, 17, 256] {
                for &mean in &[1u32, 3, 16, 17, 130] {
                    let l = runs_column(&mut g, n, alphabet, mean);
                    for p in [0, n as u32 - 1, g.below(n as u32)] {
                        taken += usize::from(check(&mut k, &l, p).is_some());
                    }
                }
            }
        }
        assert!(taken > 100, "four-lane blocks checked: {taken}");
        assert_eq!(
            ix::take_stats().bad,
            0,
            "no supplied walk fell back on valid blocks"
        );
    }

    #[test]
    fn periodic_blocks_skip_off_cycle_segments() {
        let mut k = Kernel::default();
        let mut l = Vec::with_capacity(40_000);
        l.extend(std::iter::repeat_n(b'c', 10_000));
        l.extend(std::iter::repeat_n(b'a', 20_000));
        l.extend(std::iter::repeat_n(b'b', 10_000));
        let (mut any, mut off) = (false, false);
        for p in [0, 12_345, 39_999] {
            let c = check(&mut k, &l, p);
            any |= c.is_some();
            off |= c == Some(true);
        }
        let mut g = Lcg(0x7065_7269);
        let long: Vec<u8> = (0..1500).map(|_| b'a' + g.below(5) as u8).collect();
        for unit in [&b"abac"[..], b"aaab", b"abcdefghij", &long] {
            let text: Vec<u8> = unit.iter().copied().cycle().take(unit.len() * 8).collect();
            let mut rot: Vec<usize> = (0..text.len()).collect();
            rot.sort_by(|&a, &b| {
                let ra = text[a..].iter().chain(&text[..a]);
                let rb = text[b..].iter().chain(&text[..b]);
                ra.cmp(rb)
            });
            let l: Vec<u8> = rot
                .iter()
                .map(|&r| text[(r + text.len() - 1) % text.len()])
                .collect();
            for p in [0, 1, l.len() as u32 / 2, l.len() as u32 - 1] {
                let c = check(&mut k, &l, p);
                any |= c.is_some();
                off |= c == Some(true);
            }
        }
        // the long-period text's cycle holds enough retained rows for the four-lane walk
        assert!(any, "a periodic four-lane block was checked");
        assert!(
            off,
            "a block with segments off the marked row's cycle was checked"
        );
    }

    #[test]
    fn full_size_blocks() {
        let mut k = Kernel::default();
        let mut g = Lcg(0x6675_6c6c);
        for _ in 0..3 {
            let n = 900_000;
            let (alphabet, mean) = (1 + g.below(200), 1 + g.below(20));
            let l = runs_column(&mut g, n, alphabet, mean);
            let _ = check(&mut k, &l, g.below(n as u32));
        }
    }
}
