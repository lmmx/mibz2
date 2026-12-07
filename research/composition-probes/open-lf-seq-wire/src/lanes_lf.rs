#![forbid(unsafe_code)]

//! Four-lane right-aligned backward bounded-slab walk for `OpenLF`.
//!
//! Mirrors `mibz2::open::lanes` (`SLAB = 4 KiB`, `LANES = 4`, `ANCHORS = 16`, `<= 80 KiB`
//! bounded arena), walking backward along `edges_lf` (`j -> LF_ret(j)`) with each lane's
//! cursor starting at `SLAB` and decrementing toward `0`. Short words are stored right-aligned
//! in `inline_ra[code][16 - len .. 16]` in normal forward byte order, so the hot fast path is
//! a single fixed 16-byte copy `slab[o - 16 .. o].copy_from_slice(&inline_ra[code])` with
//! zero per-byte reversal.

use crate::endpoint_ra::{long_word, INLINE, LONG};

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

#[inline(always)]
pub fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

#[derive(Default)]
pub struct ArenaLf {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl ArenaLf {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.capacity() * (SLAB + std::mem::size_of::<Box<[u8; SLAB]>>())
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

pub fn repeat(n: usize, out: &mut Vec<u8>) {
    let cycle = out.len();
    if cycle == n || cycle == 0 {
        return;
    }
    out.resize(n, 0);
    let mut filled = cycle;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

/// Single-lane backward fallback for small (`m < 256`), wide, or corrupt blocks.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_lf(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline_ra: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    out.resize(n, 0);
    let mut pos = n;
    let mut j = mark;
    for _ in 0..m {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let len = lens[code];
        let word: &[u8] = if len == LONG {
            long_word(&inline_ra[code], spelling)
        } else {
            &inline_ra[code][INLINE - usize::from(len)..INLINE]
        };
        let wlen = word.len();
        if wlen <= pos {
            pos -= wlen;
            out[pos..pos + wlen].copy_from_slice(word);
        } else {
            if pos > 0 {
                out[0..pos].copy_from_slice(&word[wlen - pos..wlen]);
                pos = 0;
            }
            break;
        }
        if j == mark || pos == 0 {
            break;
        }
    }
    if pos > 0 {
        let cycle = n - pos;
        out.copy_within(pos..n, 0);
        out.truncate(cycle);
        repeat(n, out);
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct WalkLf<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline_ra: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut ArenaLf,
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

impl WalkLf<'_> {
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
            lane.slab[o - INLINE..o].copy_from_slice(&self.inline_ra[code]);
            lane.off = (o - usize::from(len)) as u16;
        } else {
            self.spill_word_back(lane, code, len);
        }
    }

    /// Write a word crossing the left slab boundary (`off == 0`) from right to left across
    /// full `SLAB`-byte flushes into `self.out`, leaving `lane.off > 0`.
    #[cold]
    #[inline(never)]
    fn spill_word_back(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let word = if len == LONG {
            long_word(&self.inline_ra[code], self.spelling)
        } else {
            &self.inline_ra[code][INLINE - usize::from(len)..INLINE]
        };
        let mut rem = word.len();
        loop {
            let o = usize::from(lane.off);
            let take = rem.min(o);
            let next_o = o - take;
            lane.slab[next_o..o].copy_from_slice(&word[rem - take..rem]);
            lane.off = next_o as u16;
            rem -= take;
            if next_o == 0 && !self.flush_full_chunk(lane) {
                return;
            }
            if rem == 0 {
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
            match self.arena.push_tail(&lane.slab[off..SLAB]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = SLAB as u16;
        }
        true
    }

    /// Specialized 4-lane unrolled loop matching shipped `lanes::Walk::run::<4>` (prevents
    /// LLVM's unroll-threshold cliff on backward `wrapping_sub` bounds proofs).
    #[inline(never)]
    fn run_4(&mut self, lanes: &mut [Lane]) -> bool {
        let [l0, l1, l2, l3] = match lanes {
            [a, b, c, d, ..] => [a, b, c, d],
            _ => unreachable!(),
        };
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline_ra.len());
        let lens = &self.lens[..nw];
        let inline_ra = &self.inline_ra[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let (mut j0, mut j1, mut j2, mut j3) = (l0.j, l1.j, l2.j, l3.j);
        // Shifted cursors `lo = off.wrapping_sub(INLINE)`: `lo <= SLAB - INLINE` proves both
        // `off >= INLINE` and `lo + INLINE <= SLAB` in one compare with zero per-step sub.
        let (mut o0, mut o1, mut o2, mut o3) = (
            usize::from(l0.off).wrapping_sub(INLINE),
            usize::from(l1.off).wrapping_sub(INLINE),
            usize::from(l2.off).wrapping_sub(INLINE),
            usize::from(l3.off).wrapping_sub(INLINE),
        );
        let iters = (self.m - self.steps) / 4;
        let mut done = 0usize;
        let mut hit = false;

        macro_rules! step_one {
            ($walk:lifetime, $e:expr, $j:expr, $lo:expr, $lane:expr) => {{
                let code = ($e >> bits) as usize;
                $j = $e & mask;
                let len = lens[code];
                let lo = $lo;
                if len != LONG && lo <= SLAB - INLINE {
                    $lane.slab[lo..lo + INLINE].copy_from_slice(&inline_ra[code]);
                    $lo = lo.wrapping_sub(usize::from(len));
                } else if len == LONG {
                    let word = long_word(&inline_ra[code], spelling);
                    let wlen = word.len();
                    let o = lo.wrapping_add(INLINE);
                    let llo = o.wrapping_sub(wlen);
                    if wlen <= SLAB && llo <= SLAB - wlen {
                        $lane.slab[llo..llo + wlen].copy_from_slice(word);
                        $lo = llo.wrapping_sub(INLINE);
                    } else {
                        $lane.j = $j;
                        $lane.off = o as u16;
                        self.spill_word_back($lane, code, len);
                        $lo = usize::from($lane.off).wrapping_sub(INLINE);
                        if self.bad {
                            break $walk;
                        }
                    }
                } else {
                    $lane.j = $j;
                    $lane.off = lo.wrapping_add(INLINE) as u16;
                    self.spill_word_back($lane, code, len);
                    $lo = usize::from($lane.off).wrapping_sub(INLINE);
                    if self.bad {
                        break $walk;
                    }
                }
            }};
        }

        'walk: while done < iters {
            let e0 = edges[j0 as usize];
            let e1 = edges[j1 as usize];
            let e2 = edges[j2 as usize];
            let e3 = edges[j3 as usize];
            if ((e0 | e1 | e2 | e3) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            step_one!('walk, e0, j0, o0, l0);
            step_one!('walk, e1, j1, o1, l1);
            step_one!('walk, e2, j2, o2, l2);
            step_one!('walk, e3, j3, o3, l3);
        }
        self.steps += 4 * done;
        l0.j = j0;
        l1.j = j1;
        l2.j = j2;
        l3.j = j3;
        l0.off = o0.wrapping_add(INLINE) as u16;
        l1.off = o1.wrapping_add(INLINE) as u16;
        l2.off = o2.wrapping_add(INLINE) as u16;
        l3.off = o3.wrapping_add(INLINE) as u16;
        if self.bad {
            return false;
        }
        hit || ((edges[j0 as usize] | edges[j1 as usize] | edges[j2 as usize] | edges[j3 as usize])
            & TAG
            != 0)
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline_ra.len());
        let lens = &self.lens[..nw];
        let inline_ra = &self.inline_ra[..nw];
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
                let lo = o.wrapping_sub(INLINE);
                if len != LONG && lo <= SLAB - INLINE {
                    lanes[i].slab[lo..lo + INLINE].copy_from_slice(&inline_ra[code]);
                    off[i] = o - usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline_ra[code], spelling);
                    let wlen = word.len();
                    let llo = o.wrapping_sub(wlen);
                    if wlen <= SLAB && llo <= SLAB - wlen {
                        lanes[i].slab[llo..llo + wlen].copy_from_slice(word);
                        off[i] = llo;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word_back(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word_back(&mut lanes[i], code, len);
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

/// Emit the block's `n` bytes into `out` in forward text order from backward `edges_lf`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    inline_ra: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaLf,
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
        out.reserve_exact(n - out.capacity());
    }
    let mut w = WalkLf {
        edges,
        spelling,
        inline_ra,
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
            4 => w.run_4(&mut lanes),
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
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit_lf(edges, &[], spelling, inline_ra, lens, n, mark, bits, out);
        return;
    }

    // Trace the marked row's cycle of segments backward from segment 0.
    let mut back_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        back_segs[num_cycle] = seg as u8;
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
        emit_lf(edges, &[], spelling, inline_ra, lens, n, mark, bits, out);
        return;
    }

    // Reverse `back_segs` to obtain exact forward text segment order.
    let mut fwd_segs = [0u8; ANCHORS];
    for idx in 0..num_cycle {
        fwd_segs[idx] = back_segs[num_cycle - 1 - idx];
    }

    // Build chunk permutation: for each on-cycle segment in forward order, its full chunks in
    // REVERSE flush order (last flushed = leftmost full chunk), followed by off-cycle chunks.
    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &fwd_segs[..num_cycle] {
        let mut count = 0usize;
        for chunk_id in (0..f).rev() {
            if arena.chunk_seg[chunk_id] == s {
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

    // Permute full `SLAB`-byte chunks in place inside `out[0..f * SLAB]`.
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
        emit_lf(edges, &[], spelling, inline_ra, lens, n, mark, bits, out);
        return;
    }

    // Single backward pass (`dst >= src` invariant): shift each segment's full chunks right,
    // then insert its leftmost `< SLAB` head tail immediately before them.
    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in fwd_segs[..num_cycle].iter().rev() {
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);

    repeat(n, out);
}
