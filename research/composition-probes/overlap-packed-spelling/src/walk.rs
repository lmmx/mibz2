//! Exact `#![forbid(unsafe_code)]` 4-lane bounded-slab forward-emission consumers
//! (`<= 80 KiB` per-worker arena) matching `mibz2::open::lanes`:
//! - `walk_4lane`: standard `inline16 + lens + spelling` 4-lane consumer (identical code across
//!   `C0_flat`, `A1_freq`, `P1_dag`, `P2_super`, `P3_hottier`)
//! - `walk_unified_4lane`: unified flat-arena 4-lane consumer (`desc: &[u64]` + padded `spelling`)
//! - `emit_reference`: plain reference emitter for exactness verification (handles multi-cycle / periodic).

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
pub const ANCHORS: usize = 16;
pub const SLAB: usize = 4 * 1024;
pub const LANES: usize = 4;
pub const MAX_TAILS: usize = ANCHORS * SLAB;
pub const MIN_ROWS: u32 = 256;
pub const TAG: u32 = 1 << 31;

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut b = [0u8; INLINE];
    b[0..4].copy_from_slice(&start.to_le_bytes());
    b[4..8].copy_from_slice(&end.to_le_bytes());
    b
}

#[inline(always)]
pub fn long_bounds(entry: &[u8; INLINE]) -> (usize, usize) {
    let start = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) as usize;
    let end = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]) as usize;
    (start, end)
}

#[inline(always)]
pub fn long_word<'a>(entry: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let (s, e) = long_bounds(entry);
    &spelling[s..e]
}

#[inline(always)]
pub fn word_slice<'a>(
    code: usize,
    inline16: &'a [[u8; INLINE]],
    lens: &[u8],
    spelling: &'a [u8],
) -> &'a [u8] {
    let len = lens[code];
    if len == LONG {
        long_word(&inline16[code], spelling)
    } else {
        &inline16[code][..usize::from(len)]
    }
}

#[inline(always)]
pub fn fits_4lane(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words > 0 && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Bounded per-worker walk scratch (`<= 80 KiB` for slabs + tails).
#[derive(Default)]
pub struct WalkArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl WalkArena {
    pub fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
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
            let target = self
                .tails
                .capacity()
                .saturating_mul(2)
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
    off: u16,
    seg: u8,
}

/// Plain reference emitter: exact for any single-cycle, multi-cycle, or periodic orbit.
#[allow(clippy::too_many_arguments)]
pub fn emit_reference(
    edges: &[u32],
    extra: &[u32],
    wide: bool,
    bits: u32,
    mark: u32,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(n);
    let mask = if wide { u32::MAX } else { (1u32 << bits) - 1 };
    let mut u = mark as usize;
    while out.len() < n {
        let (next, code) = if wide {
            (edges[u], extra[u] as usize)
        } else {
            let e = edges[u];
            (e & mask, (e >> bits) as usize)
        };
        let w = word_slice(code, inline16, lens, spelling);
        let rem = n - out.len();
        if w.len() <= rem {
            out.extend_from_slice(w);
        } else {
            out.extend_from_slice(&w[..rem]);
            break;
        }
        u = next as usize;
    }
}

/// Plain reference emitter for unified flat-arena descriptors `(len << 32) | off`.
#[allow(clippy::too_many_arguments)]
pub fn emit_unified_reference(
    edges: &[u32],
    extra: &[u32],
    wide: bool,
    bits: u32,
    mark: u32,
    desc: &[u64],
    spelling: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(n);
    let mask = if wide { u32::MAX } else { (1u32 << bits) - 1 };
    let mut u = mark as usize;
    while out.len() < n {
        let (next, code) = if wide {
            (edges[u], extra[u] as usize)
        } else {
            let e = edges[u];
            (e & mask, (e >> bits) as usize)
        };
        let d = desc[code];
        let off = (d & 0xFFFF_FFFF) as usize;
        let len = (d >> 32) as usize;
        let w = &spelling[off..off + len];
        let rem = n - out.len();
        if w.len() <= rem {
            out.extend_from_slice(w);
        } else {
            out.extend_from_slice(&w[..rem]);
            break;
        }
        u = next as usize;
    }
}

/// Shared stitch/permute finalizer for both 4-lane walkers.
fn finalize_4lane(
    anchors: &[u32; ANCHORS],
    ends: &[u32; ANCHORS],
    tail_span: &[(u32, u16); ANCHORS],
    n: usize,
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
) -> bool {
    let mut seg_order = [0u8; ANCHORS];
    let mut cur = anchors[0];
    let mut visited_segs = 0u32;
    let mut seg_count = 0usize;
    loop {
        let Some(pos) = anchors.iter().position(|&a| a == cur) else {
            return false;
        };
        let bit = 1u32 << pos;
        if visited_segs & bit != 0 {
            break;
        }
        visited_segs |= bit;
        seg_order[seg_count] = pos as u8;
        seg_count += 1;
        cur = ends[pos];
        if cur == anchors[0] {
            break;
        }
    }
    if cur != anchors[0] || seg_count == 0 {
        return false;
    }

    // Check total bytes along the marked cycle.
    let mut seg_chunks = [0usize; ANCHORS];
    for &s in &arena.chunk_seg {
        seg_chunks[usize::from(s)] += 1;
    }
    let mut cycle_bytes = 0usize;
    let mut cycle_chunks = 0usize;
    for &s in &seg_order[..seg_count] {
        let su = usize::from(s);
        cycle_chunks += seg_chunks[su];
        cycle_bytes += seg_chunks[su] * SLAB + usize::from(tail_span[su].1);
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        return false;
    }
    // If the marked cycle did not visit all anchors (multi-cycle), fall back to reference.
    if seg_count != ANCHORS || cycle_chunks != arena.chunk_seg.len() {
        return false;
    }

    // Build target slot order for full SLAB-byte chunks.
    let total_chunks = arena.chunk_seg.len();
    let mut seg_base = [0usize; ANCHORS];
    let mut acc = 0usize;
    for &s in &seg_order[..seg_count] {
        seg_base[usize::from(s)] = acc;
        acc += seg_chunks[usize::from(s)];
    }
    let mut seg_cur = seg_base;
    arena.order.resize(total_chunks, 0);
    for (src_idx, &s) in arena.chunk_seg.iter().enumerate() {
        let su = usize::from(s);
        let dst_idx = seg_cur[su];
        seg_cur[su] += 1;
        arena.order[dst_idx] = src_idx as u16;
    }

    // In-place cycle permutation of full SLAB-byte chunks using one recycled slab.
    arena.visited.clear();
    arena.visited.resize(total_chunks, false);
    let mut tmp = arena.take_slab();
    for start in 0..total_chunks {
        if arena.visited[start] || usize::from(arena.order[start]) == start {
            arena.visited[start] = true;
            continue;
        }
        tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
        let mut dst = start;
        loop {
            arena.visited[dst] = true;
            let src = usize::from(arena.order[dst]);
            if src == start {
                out[dst * SLAB..(dst + 1) * SLAB].copy_from_slice(&*tmp);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, dst * SLAB);
            dst = src;
        }
    }
    arena.return_slab(tmp);

    // Single backward pass: shift each segment's full chunks right and insert its tail.
    out.resize(cycle_bytes, 0);
    let mut write_end = cycle_bytes;
    let mut chunk_end = total_chunks;
    for &s in seg_order[..seg_count].iter().rev() {
        let su = usize::from(s);
        let (t_off, t_len) = tail_span[su];
        let t_len = usize::from(t_len);
        if t_len > 0 {
            let t_off = t_off as usize;
            write_end -= t_len;
            out[write_end..write_end + t_len].copy_from_slice(&arena.tails[t_off..t_off + t_len]);
        }
        let nc = seg_chunks[su];
        if nc > 0 {
            let bytes = nc * SLAB;
            let src_start = (chunk_end - nc) * SLAB;
            write_end -= bytes;
            if src_start != write_end {
                out.copy_within(src_start..src_start + bytes, write_end);
            }
            chunk_end -= nc;
        }
    }
    debug_assert_eq!(write_end, 0);
    debug_assert_eq!(chunk_end, 0);

    // Repeat periodic marked cycle if cycle_bytes < n.
    if cycle_bytes < n {
        if !n.is_multiple_of(cycle_bytes) {
            return false;
        }
        out.resize(n, 0);
        let mut filled = cycle_bytes;
        while filled < n {
            let copy = filled.min(n - filled);
            out.copy_within(0..copy, filled);
            filled += copy;
        }
    }
    true
}

struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut WalkArena,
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
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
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
    fn word(&mut self, lane: &mut Lane, edge: u32) {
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
}

/// Standard 4-lane bounded-slab walk matching `mibz2::open::lanes::walk`.
/// Falls back cleanly to `emit_reference` if `!fits_4lane` or multi-cycle/periodic anomaly.
#[allow(clippy::too_many_arguments)]
pub fn walk_4lane(
    edges: &mut [u32],
    extra: &[u32],
    wide: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
) -> bool {
    let m = edges.len();
    if !fits_4lane(wide, lens.len(), m as u32, bits) {
        emit_reference(
            edges, extra, wide, bits, mark, inline, lens, spelling, n, out,
        );
        return false;
    }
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
    let mut lanes: Vec<Lane> = (0..LANES)
        .map(|_| Lane {
            slab: arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        })
        .collect();
    let mut w = Walk {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1u32 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [0; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };

    let mut active = 0usize;
    for i in 0..LANES {
        let mut l = lanes.pop().unwrap();
        if w.start(&mut l) {
            lanes.insert(active, l);
            active += 1;
        } else {
            w.arena.return_slab(l.slab);
        }
        let _ = i;
    }
    while active > 0 && !w.bad {
        let ok = match active {
            4 => w.run::<4>(&mut lanes),
            3 => w.run::<3>(&mut lanes),
            2 => w.run::<2>(&mut lanes),
            1 => w.run::<1>(&mut lanes),
            _ => unreachable!(),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < active {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let l = lanes.swap_remove(i);
                w.arena.return_slab(l.slab);
                active -= 1;
                continue;
            }
            i += 1;
        }
    }
    for l in lanes.drain(..) {
        w.arena.return_slab(l.slab);
    }
    let ok = !w.bad && w.steps == m && w.next == ANCHORS;
    let ends = w.ends;
    let tail_span = w.tail_span;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if ok && finalize_4lane(&anchors, &ends, &tail_span, n, arena, out) {
        return true;
    }
    emit_reference(
        edges, extra, wide, bits, mark, inline, lens, spelling, n, out,
    );
    false
}

struct WalkUnified<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    desc: &'a [u64],
    bits: u32,
    mask: u32,
    arena: &'a mut WalkArena,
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

impl WalkUnified<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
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
    fn word(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let d = self.desc[code];
        let soff = (d & 0xFFFF_FFFF) as usize;
        let wlen = (d >> 32) as usize;
        let o = usize::from(lane.off);
        if wlen <= 16 && o <= SLAB - 16 {
            lane.slab[o..o + 16].copy_from_slice(&self.spelling[soff..soff + 16]);
            lane.off = (o + wlen) as u16;
        } else {
            self.spill_word(lane, soff, wlen);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, soff: usize, wlen: usize) {
        let mut word = &self.spelling[soff..soff + wlen];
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
        let desc = self.desc;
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
                let d = desc[code];
                let soff = (d & 0xFFFF_FFFF) as usize;
                let wlen = (d >> 32) as usize;
                let o = off[i];
                if wlen <= 16 && o <= SLAB - 16 {
                    lanes[i].slab[o..o + 16].copy_from_slice(&spelling[soff..soff + 16]);
                    off[i] = o + wlen;
                } else if wlen <= SLAB - o {
                    lanes[i].slab[o..o + wlen].copy_from_slice(&spelling[soff..soff + wlen]);
                    off[i] = o + wlen;
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], soff, wlen);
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

/// Unified flat-arena 4-lane walk (`P4_unified`): every word `(len << 32) | off` in one padded
/// flat spelling arena (no separate `inline16` / `lens` arrays).
#[allow(clippy::too_many_arguments)]
pub fn walk_unified_4lane(
    edges: &mut [u32],
    extra: &[u32],
    wide: bool,
    spelling: &[u8],
    desc: &[u64],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
) -> bool {
    let m = edges.len();
    if !fits_4lane(wide, desc.len(), m as u32, bits) {
        emit_unified_reference(edges, extra, wide, bits, mark, desc, spelling, n, out);
        return false;
    }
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
    let mut lanes: Vec<Lane> = (0..LANES)
        .map(|_| Lane {
            slab: arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        })
        .collect();
    let mut w = WalkUnified {
        edges,
        spelling,
        desc,
        bits,
        mask: (1u32 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [0; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };

    let mut active = 0usize;
    for _ in 0..LANES {
        let mut l = lanes.pop().unwrap();
        if w.start(&mut l) {
            lanes.insert(active, l);
            active += 1;
        } else {
            w.arena.return_slab(l.slab);
        }
    }
    while active > 0 && !w.bad {
        let ok = match active {
            4 => w.run::<4>(&mut lanes),
            3 => w.run::<3>(&mut lanes),
            2 => w.run::<2>(&mut lanes),
            1 => w.run::<1>(&mut lanes),
            _ => unreachable!(),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < active {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let l = lanes.swap_remove(i);
                w.arena.return_slab(l.slab);
                active -= 1;
                continue;
            }
            i += 1;
        }
    }
    for l in lanes.drain(..) {
        w.arena.return_slab(l.slab);
    }
    let ok = !w.bad && w.steps == m && w.next == ANCHORS;
    let ends = w.ends;
    let tail_span = w.tail_span;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if ok && finalize_4lane(&anchors, &ends, &tail_span, n, arena, out) {
        return true;
    }
    emit_unified_reference(edges, extra, wide, bits, mark, desc, spelling, n, out);
    false
}
