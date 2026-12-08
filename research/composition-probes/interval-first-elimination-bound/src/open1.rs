#![forbid(unsafe_code)]

//! Parameterized Level-1 `Open(L1)` constructor and shipped-speed 4-lane bounded-slab walk
//! (`#![forbid(unsafe_code)]`), with inline 15-byte rules and memoized long rules matching
//! `src/open/endpoint.rs` and `src/open/lanes.rs`.

use crate::open2::{long_bounds, long_slot, LabelledPerm, INLINE, LONG};

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

#[derive(Default, Clone, Debug)]
pub struct Open1Stats {
    pub runs: usize,
    pub m: usize,
    pub thick_strips: usize,
    pub bands: usize,
    pub elim_steps: usize,
    pub words: usize,
    pub spelling_bytes: usize,
}

#[derive(Clone, Copy)]
struct Strip1 {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy)]
pub struct Band1 {
    pub end: u32,
    pub dst: u32,
    pub code: u32,
}

/// Reusable 4-lane bounded-slab emitter matching `src/open/lanes.rs` (`<= 80 KiB` scratch).
#[derive(Default)]
pub struct LanesArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl LanesArena {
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

    pub fn scratch_bytes(&self) -> usize {
        self.slabs.capacity() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct WalkCtx<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut LanesArena,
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

impl WalkCtx<'_> {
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
            let (s, e) = long_bounds(&self.inline[code]);
            &self.spelling[s..e]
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
                    let (s, en) = long_bounds(&inline[code]);
                    let word = &spelling[s..en];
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

#[inline(always)]
pub fn lanes_fits(perm: &LabelledPerm) -> bool {
    !perm.wide
        && perm.m >= MIN_ROWS
        && perm.lens.len().saturating_sub(1) <= ((u32::MAX >> 1) >> perm.bits) as usize
}

pub static WALK_FAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static WALK_FALLBACK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Shipped-speed 4-lane bounded-slab walk (falls back to 1-lane exact walk if `lanes_fits` is
/// false or on periodic/multi-cycle blocks).
pub fn walk_perm(perm: &mut LabelledPerm, n: usize, arena: &mut LanesArena, out: &mut Vec<u8>) {
    if !lanes_fits(perm) {
        WALK_FALLBACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        perm.emit_reference(n, out);
        return;
    }
    let m = perm.m as usize;
    let bits = perm.bits;
    let mask = (1u32 << bits) - 1;
    let mark = perm.mark;

    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        perm.edges[a as usize] |= TAG;
    }

    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve(n - out.len());
    }

    let mut lanes_vec: Vec<Lane> = (0..LANES)
        .map(|_| Lane {
            slab: arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        })
        .collect();

    let (ok, ends, tail_span) = {
        let mut ctx = WalkCtx {
            edges: &perm.edges[..m],
            spelling: &perm.spelling,
            inline: &perm.inline16,
            lens: &perm.lens,
            bits,
            mask,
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

        let mut active = 0usize;
        for _ in 0..LANES {
            if ctx.start(&mut lanes_vec[active]) {
                active += 1;
            } else if ctx.bad {
                break;
            }
        }

        while active > 0 && !ctx.bad {
            let ok = match active {
                4 => ctx.run::<4>(&mut lanes_vec),
                3 => ctx.run::<3>(&mut lanes_vec),
                2 => ctx.run::<2>(&mut lanes_vec),
                _ => ctx.run::<1>(&mut lanes_vec),
            };
            if !ok {
                ctx.bad = true;
                break;
            }
            let mut i = 0;
            while i < active && !ctx.bad {
                if ctx.hit(&mut lanes_vec[i]) && !ctx.start(&mut lanes_vec[i]) {
                    active -= 1;
                    lanes_vec.swap(i, active);
                    continue;
                }
                i += 1;
            }
        }
        (!ctx.bad && ctx.next == ANCHORS, ctx.ends, ctx.tail_span)
    };

    for &an in &anchors {
        perm.edges[an as usize] &= !TAG;
    }

    if ok {
        let mut seg_order = [0u8; ANCHORS];
        let mut cur_anchor = mark;
        let mut count = 0usize;
        let mut total_bytes = 0usize;
        let mut seg_chunks = [0usize; ANCHORS];
        for &s in &arena.chunk_seg {
            seg_chunks[s as usize] += 1;
        }
        let mut valid = true;
        while count < ANCHORS {
            let Some(seg_idx) = anchors.iter().position(|&x| x == cur_anchor) else {
                valid = false;
                break;
            };
            seg_order[count] = seg_idx as u8;
            total_bytes += seg_chunks[seg_idx] * SLAB + tail_span[seg_idx].1 as usize;
            cur_anchor = ends[seg_idx];
            count += 1;
            if cur_anchor == mark {
                break;
            }
        }
        if valid && count == ANCHORS && cur_anchor == mark && total_bytes == n {
            let n_chunks = arena.chunk_seg.len();
            let mut seg_base = [0usize; ANCHORS];
            let mut cursor = 0usize;
            for &seg_u8 in &seg_order {
                let s = seg_u8 as usize;
                seg_base[s] = cursor;
                cursor += seg_chunks[s];
            }
            arena.order.resize(n_chunks, 0);
            let mut seg_next = seg_base;
            for (ci, &seg_u8) in arena.chunk_seg.iter().enumerate() {
                let s = seg_u8 as usize;
                arena.order[seg_next[s]] = ci as u16;
                seg_next[s] += 1;
            }
            arena.visited.resize(n_chunks, false);
            arena.visited.fill(false);
            let tmp = &mut lanes_vec[0].slab;
            for start in 0..n_chunks {
                if arena.visited[start] || arena.order[start] as usize == start {
                    arena.visited[start] = true;
                    continue;
                }
                let mut dst = start;
                tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
                loop {
                    arena.visited[dst] = true;
                    let src = arena.order[dst] as usize;
                    if src == start {
                        out[dst * SLAB..(dst + 1) * SLAB].copy_from_slice(&**tmp);
                        break;
                    }
                    out.copy_within(src * SLAB..(src + 1) * SLAB, dst * SLAB);
                    dst = src;
                }
            }

            out.resize(n, 0);
            let mut write_end = n;
            let mut chunk_end = n_chunks;
            for &seg_u8 in seg_order.iter().rev() {
                let s = seg_u8 as usize;
                let (t_off, t_len) = tail_span[s];
                let tl = t_len as usize;
                if tl > 0 {
                    write_end -= tl;
                    out[write_end..write_end + tl]
                        .copy_from_slice(&arena.tails[t_off as usize..t_off as usize + tl]);
                }
                let c_cnt = seg_chunks[s];
                if c_cnt > 0 {
                    let bytes = c_cnt * SLAB;
                    chunk_end -= c_cnt;
                    write_end -= bytes;
                    if chunk_end * SLAB != write_end {
                        out.copy_within(chunk_end * SLAB..chunk_end * SLAB + bytes, write_end);
                    }
                }
            }
            for lane in lanes_vec {
                arena.return_slab(lane.slab);
            }
            WALK_FAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return;
        }
    }

    for lane in lanes_vec {
        arena.return_slab(lane.slab);
    }
    WALK_FALLBACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    perm.emit_reference(n, out);
}

const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;

/// Rule entry in `Open1Kernel`: matches `src/open/endpoint.rs` 4-word inline/long representation.
#[derive(Clone, Copy)]
struct Rule1 {
    w: [u32; 4],
}

/// Reusable Level-1 `Open(L1)` constructor (`#![forbid(unsafe_code)]`, parameterized `limit`)
/// with 15-byte inline rules + memoized long rules + unpacked SoA links.
pub struct Open1Kernel {
    strips: Vec<Strip1>,
    image_order: Vec<u32>,
    prev0: Vec<u32>,
    next0: Vec<u32>,
    prev1: Vec<u32>,
    next1: Vec<u32>,
    width: Vec<u32>,
    word: Vec<u32>,
    bottom: Vec<u32>,
    rules: Vec<Rule1>,
    stack: Vec<u32>,
    pub bands: Vec<Band1>,
    pub cursors: [usize; 256],
    pair_key: Vec<u64>,
    pair_val: Vec<u32>,
    content_tab: Vec<u32>,
    /// Temp per-byte queues during single-pass Pass1 (no second scan of `records`!)
    thin_buckets: [Vec<u32>; 256],
}

impl Default for Open1Kernel {
    fn default() -> Self {
        Self {
            strips: Vec::new(),
            image_order: Vec::new(),
            prev0: Vec::new(),
            next0: Vec::new(),
            prev1: Vec::new(),
            next1: Vec::new(),
            width: Vec::new(),
            word: Vec::new(),
            bottom: Vec::new(),
            rules: Vec::new(),
            stack: Vec::new(),
            bands: Vec::new(),
            cursors: [0; 256],
            pair_key: Vec::new(),
            pair_val: Vec::new(),
            content_tab: Vec::new(),
            thin_buckets: std::array::from_fn(|_| Vec::new()),
        }
    }
}

const PAIR1_MASK: usize = 2047;
const CONTENT1_MASK: usize = 4095;
const CERTIFIED_WIDTH_L1: u32 = 32_768;

#[inline(always)]
fn hash_bytes1(bytes: &[u8]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (h ^ (h >> 32)) as usize
}

fn starts_256(counts: &[u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        s[a] = acc;
        acc += counts[a];
    }
    s
}

#[inline(always)]
fn lit_handle(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

impl Open1Kernel {
    #[inline(always)]
    fn push_node(&mut self, w: u32, word_h: u32) -> u32 {
        let id = self.width.len() as u32;
        self.prev0.push(0);
        self.next0.push(0);
        self.prev1.push(0);
        self.next1.push(0);
        self.width.push(w);
        self.word.push(word_h);
        id
    }

    #[inline(always)]
    fn append_side(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        if list.0 == 0 {
            *list = (id, id);
        } else {
            let tail = list.1;
            if side == 0 {
                self.next0[tail as usize] = id;
                self.prev0[id as usize] = tail;
            } else {
                self.next1[tail as usize] = id;
                self.prev1[id as usize] = tail;
            }
            list.1 = id;
        }
    }

    #[inline(always)]
    fn close_side(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let (head, tail) = match (first, second) {
            ((0, _), s) => s,
            (f, (0, _)) => f,
            ((fh, ft), (sh, st)) => {
                if side == 0 {
                    self.next0[ft as usize] = sh;
                    self.prev0[sh as usize] = ft;
                } else {
                    self.next1[ft as usize] = sh;
                    self.prev1[sh as usize] = ft;
                }
                (fh, st)
            }
        };
        if side == 0 {
            self.next0[0] = head;
            self.prev0[head as usize] = 0;
            self.prev0[0] = tail;
            self.next0[tail as usize] = 0;
        } else {
            self.next1[0] = head;
            self.prev1[head as usize] = 0;
            self.prev1[0] = tail;
            self.next1[tail as usize] = 0;
        }
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        if side == 0 {
            let p = self.prev0[id as usize];
            self.prev0[0] = p;
            self.next0[p as usize] = 0;
        } else {
            let p = self.prev1[id as usize];
            self.prev1[0] = p;
            self.next1[p as usize] = 0;
        }
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        if side == 0 {
            let p = self.prev0[id as usize];
            let n = self.next0[id as usize];
            self.next0[p as usize] = n;
            self.prev0[n as usize] = p;
        } else {
            let p = self.prev1[id as usize];
            let n = self.next1[id as usize];
            self.next1[p as usize] = n;
            self.prev1[n as usize] = p;
        }
    }

    #[inline(always)]
    fn insert_after(&mut self, at: u32, id: u32, side: usize) {
        if side == 0 {
            let n = self.next0[at as usize];
            self.prev0[id as usize] = at;
            self.next0[id as usize] = n;
            self.next0[at as usize] = id;
            self.prev0[n as usize] = id;
        } else {
            let n = self.next1[at as usize];
            self.prev1[id as usize] = at;
            self.next1[id as usize] = n;
            self.next1[at as usize] = id;
            self.prev1[n as usize] = id;
        }
    }

    #[inline(always)]
    fn rule_len(&self, id: u32) -> u32 {
        if id <= 256 {
            u32::from(id != 0)
        } else {
            let r = &self.rules[(id - 257) as usize].w;
            if r[3] >> 28 == 0 {
                r[3] >> 24
            } else {
                r[2]
            }
        }
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = &self.rules[(id - 257) as usize].w;
        u128::from(r[0])
            | (u128::from(r[1]) << 32)
            | (u128::from(r[2]) << 64)
            | (u128::from(r[3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = self.rules.len() as u32 + 257;
        let (ll, rl) = (left >> ID_BITS, right >> ID_BITS);
        let (li, ri) = (left & ID_MASK, right & ID_MASK);
        let len = if ll < SATURATED && rl < SATURATED {
            ll + rl
        } else {
            self.rule_len(li) + self.rule_len(ri)
        };
        let w = if len < INLINE as u32 {
            let bytes = self.short_payload(li)
                | (self.short_payload(ri) << (8 * ll))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [li, ri, len, u32::MAX]
        };
        self.rules.push(Rule1 { w });
        (len.min(SATURATED) << ID_BITS) | id
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        if word == 0 || q == 0 {
            return 0;
        }
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.join(base, base);
        }
    }

    fn append_memo(&mut self, id0: u32, dest: &mut Vec<u8>) {
        self.stack.clear();
        self.stack.push(id0);
        while let Some(id) = self.stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = &mut self.rules[(id - 257) as usize].w;
                let tag = r[3];
                if tag >> 28 == 0 {
                    let bytes = (u128::from(r[0])
                        | (u128::from(r[1]) << 32)
                        | (u128::from(r[2]) << 64)
                        | (u128::from(r[3] & 0x00ff_ffff) << 96))
                        .to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                } else if tag == u32::MAX {
                    r[3] = 0x8000_0000 | (dest.len() as u32);
                    let left = r[0];
                    let right = r[1];
                    self.stack.push(right);
                    self.stack.push(left);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let len = r[2] as usize;
                    dest.extend_from_within(start..start + len);
                }
            }
        }
    }

    /// Construct Level-1 `Open(limit)` using a SINGLE pass over `records`, 15-byte inline rules,
    /// and memoized long rules. If `wire_edges` is false, skips Level-1 `edges` wiring (leaving
    /// `self.bands`, `self.cursors`, `self.thin_buckets`, and `out_perm.{m,mark,inline16,lens,spelling}`
    /// ready for direct `Bands x Thin` Level-2 strip extraction!).
    pub fn construct_opt(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        wire_edges: bool,
        out_perm: &mut LabelledPerm,
    ) -> Open1Stats {
        let mut stats = Open1Stats::default();

        // Single-pass Pass 1: maximal runs + thick strips + thin per-byte buckets
        self.strips.clear();
        for b in &mut self.thin_buckets {
            b.clear();
        }
        let mut thin = [0u32; 256];
        let mut thick_rows = [0u32; 256];
        let mut thick_cnt = [0u32; 256];
        let mut seen = [0u32; 256];
        let mut m = 0u32;
        let mut mark = 0u32;
        let mut pos = 0u32;
        let mut i = 0usize;
        let mut runs = 0usize;

        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 255);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 255);
                i += 1;
            }
            runs += 1;
            let a = usize::from(c);
            let end = pos + w;
            if w > limit && pos <= p && p < end {
                if pos < p {
                    let lw = p - pos;
                    self.strips.push(Strip1 {
                        from: pos,
                        to: seen[a],
                        width: lw,
                        byte: c,
                    });
                    seen[a] += lw;
                    thick_rows[a] += lw;
                    thick_cnt[a] += 1;
                }
                mark = m;
                self.thin_buckets[a].push(m);
                m += 1;
                seen[a] += 1;
                thin[a] += 1;
                if p + 1 < end {
                    let rw = end - p - 1;
                    self.strips.push(Strip1 {
                        from: p + 1,
                        to: seen[a],
                        width: rw,
                        byte: c,
                    });
                    seen[a] += rw;
                    thick_rows[a] += rw;
                    thick_cnt[a] += 1;
                }
            } else if w <= limit {
                if pos <= p && p < end {
                    mark = m + (p - pos);
                }
                let bkt = &mut self.thin_buckets[a];
                bkt.reserve(w as usize);
                for t in 0..w {
                    bkt.push(m + t);
                }
                m += w;
                seen[a] += w;
                thin[a] += w;
            } else {
                self.strips.push(Strip1 {
                    from: pos,
                    to: seen[a],
                    width: w,
                    byte: c,
                });
                seen[a] += w;
                thick_rows[a] += w;
                thick_cnt[a] += 1;
            }
            pos = end;
        }
        stats.runs = runs;
        stats.m = m as usize;
        stats.thick_strips = self.strips.len();

        // Finalize strip `to` coordinates & `image_order`
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        let first = starts_256(&all);
        let mut write_img = starts_256(&thick_cnt);
        let ns = self.strips.len();
        if self.image_order.len() < ns {
            self.image_order.resize(ns, 0);
        }
        for idx in 0..ns {
            let a = usize::from(self.strips[idx].byte);
            self.strips[idx].to += first[a];
            self.image_order[write_img[a] as usize] = idx as u32;
            write_img[a] += 1;
        }

        // Level-1 endpoint elimination
        self.prev0.clear();
        self.next0.clear();
        self.prev1.clear();
        self.next1.clear();
        self.width.clear();
        self.word.clear();
        let est = 1 + 3 * ns + 2;
        self.prev0.reserve(est);
        self.next0.reserve(est);
        self.prev1.reserve(est);
        self.next1.reserve(est);
        self.width.reserve(est);
        self.word.reserve(est);
        self.rules.clear();

        self.push_node(0, 0);
        let mut widest = 0u32;
        for idx in 0..ns {
            let s = self.strips[idx];
            self.push_node(s.width, lit_handle(s.byte));
            widest = widest.max(s.width);
        }

        let mut terminals = [(0u32, 0u32); 2];
        let mut order = [(0u32, 0u32); 2];
        let mut x = 0u32;
        for idx in 0..ns {
            let s = self.strips[idx];
            if x < s.from {
                let gw = s.from - x;
                widest = widest.max(gw);
                let gid = self.push_node(gw, 0);
                self.append_side(&mut order[0], gid, 0);
                self.append_side(&mut terminals[1], gid, 1);
            }
            self.append_side(&mut order[0], idx as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            let gw = n - x;
            widest = widest.max(gw);
            let gid = self.push_node(gw, 0);
            self.append_side(&mut order[0], gid, 0);
            self.append_side(&mut terminals[1], gid, 1);
        }

        x = 0;
        for k in 0..ns {
            let idx = self.image_order[k] as usize;
            let s = self.strips[idx];
            if x < s.to {
                let gw = s.to - x;
                widest = widest.max(gw);
                let gid = self.push_node(gw, 0);
                self.append_side(&mut order[1], gid, 1);
                self.append_side(&mut terminals[0], gid, 0);
            }
            self.append_side(&mut order[1], idx as u32 + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            let gw = n - x;
            widest = widest.max(gw);
            let gid = self.push_node(gw, 0);
            self.append_side(&mut order[1], gid, 1);
            self.append_side(&mut terminals[0], gid, 0);
        }

        self.close_side(0, terminals[0], order[0]);
        self.close_side(1, terminals[1], order[1]);

        let use_spirals = widest > CERTIFIED_WIDTH_L1;
        let mut remaining = n;
        let mut steps = 0usize;
        while remaining > 0 {
            let x_id = self.prev0[0];
            let y_id = self.prev1[0];
            let aw = self.width[x_id as usize];
            let bw = self.width[y_id as usize];

            if use_spirals && x_id != y_id {
                if aw > bw && self.prev1[y_id as usize] == x_id && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word[x_id as usize], q);
                    let wnew = self.join(head, self.word[y_id as usize]);
                    self.word[y_id as usize] = wnew;
                    self.width[x_id as usize] = aw - q * bw;
                    remaining -= q * bw;
                    steps += q as usize;
                    continue;
                }
                if aw < bw && self.prev0[x_id as usize] == y_id && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word[y_id as usize], q);
                    let wnew = self.join(self.word[x_id as usize], tail);
                    self.word[x_id as usize] = wnew;
                    self.width[y_id as usize] = bw - q * aw;
                    remaining -= q * aw;
                    steps += q as usize;
                    continue;
                }
            }

            let w = aw.min(bw);
            remaining -= w;
            steps += 1;

            if x_id == y_id {
                self.pop_tail(x_id, 0);
                self.pop_tail(x_id, 1);
                continue;
            }
            let wnew = self.join(self.word[x_id as usize], self.word[y_id as usize]);
            if aw <= bw {
                self.pop_tail(x_id, 0);
                self.insert_after(y_id, x_id, 0);
                self.word[x_id as usize] = wnew;
                if aw == bw {
                    self.cut(y_id, 0);
                    self.pop_tail(y_id, 1);
                } else {
                    self.width[y_id as usize] = bw - w;
                }
            } else {
                self.pop_tail(y_id, 1);
                self.insert_after(x_id, y_id, 1);
                self.word[y_id as usize] = wnew;
                self.width[x_id as usize] = aw - w;
            }
        }
        stats.elim_steps = steps;

        let num_nodes = self.width.len();
        if self.bottom.len() < num_nodes {
            self.bottom.resize(num_nodes, 0);
        }
        let mut bpos = 0u32;
        let mut id1 = self.next1[0];
        while id1 != 0 {
            self.bottom[id1 as usize] = bpos;
            bpos += self.width[id1 as usize];
            id1 = self.next1[id1 as usize];
        }
        debug_assert_eq!(bpos, m);

        out_perm.inline16.clear();
        out_perm.lens.clear();
        out_perm.spelling.clear();
        for b in 0..256u16 {
            let mut arr = [0u8; INLINE];
            arr[0] = b as u8;
            out_perm.inline16.push(arr);
            out_perm.lens.push(1);
        }
        if self.pair_key.len() != PAIR1_MASK + 1 {
            self.pair_key.resize(PAIR1_MASK + 1, u64::MAX);
            self.pair_val.resize(PAIR1_MASK + 1, 0);
        } else {
            self.pair_key.fill(u64::MAX);
        }
        if self.content_tab.len() != CONTENT1_MASK + 1 {
            self.content_tab.resize(CONTENT1_MASK + 1, u32::MAX);
        } else {
            self.content_tab.fill(u32::MAX);
        }

        self.bands.clear();
        self.cursors = [0; 256];
        let mut id0 = self.next0[0];
        let mut id0_rem = if id0 != 0 {
            self.width[id0 as usize]
        } else {
            0
        };
        let mut id0_dst = if id0 != 0 {
            self.bottom[id0 as usize]
        } else {
            0
        };
        let mut k_pos = 0u32;
        for (a, &thin_a) in thin.iter().enumerate() {
            self.cursors[a] = self.bands.len();
            let mut need_a = thin_a;
            while need_a > 0 {
                let take = need_a.min(id0_rem);
                let h = self.word[id0 as usize];
                let code = if h == 0 {
                    a as u32
                } else {
                    let hid = h & ID_MASK;
                    let key = (u64::from(hid) << 8) | (a as u64);
                    let slot = (key.wrapping_mul(0x9e37_79b9) >> 21) as usize & PAIR1_MASK;
                    if self.pair_key[slot] == key {
                        self.pair_val[slot]
                    } else {
                        let height = (h >> ID_BITS) as usize;
                        let (entry, len, sp_start, memoized) = if height < INLINE {
                            let mut bytes = self.short_payload(hid).to_le_bytes();
                            bytes[height] = a as u8;
                            (bytes, (height + 1) as u8, 0usize, false)
                        } else {
                            let st = out_perm.spelling.len();
                            let was_memo =
                                hid > 256 && self.rules[(hid - 257) as usize].w[3] != u32::MAX;
                            self.append_memo(hid, &mut out_perm.spelling);
                            out_perm.spelling.push(a as u8);
                            (
                                long_slot(st as u32, out_perm.spelling.len() as u32),
                                LONG,
                                st,
                                was_memo,
                            )
                        };
                        let bytes = if len == LONG {
                            &out_perm.spelling[sp_start..]
                        } else {
                            &entry[..len as usize]
                        };
                        let ch = hash_bytes1(bytes) & CONTENT1_MASK;
                        let old = self.content_tab[ch];
                        let same = old != u32::MAX
                            && out_perm.lens[old as usize] == len
                            && if len == LONG {
                                let (os, oe) = long_bounds(&out_perm.inline16[old as usize]);
                                &out_perm.spelling[os..oe] == bytes
                            } else {
                                out_perm.inline16[old as usize] == entry
                            };
                        let c = if same {
                            if len == LONG && memoized {
                                out_perm.spelling.truncate(sp_start);
                            }
                            old
                        } else {
                            let nc = out_perm.lens.len() as u32;
                            out_perm.inline16.push(entry);
                            out_perm.lens.push(len);
                            self.content_tab[ch] = nc;
                            nc
                        };
                        self.pair_key[slot] = key;
                        self.pair_val[slot] = c;
                        c
                    }
                };
                k_pos += take;
                self.bands.push(Band1 {
                    end: k_pos,
                    dst: id0_dst,
                    code,
                });
                id0_dst += take;
                id0_rem -= take;
                need_a -= take;
                if id0_rem == 0 {
                    id0 = self.next0[id0 as usize];
                    if id0 != 0 {
                        id0_rem = self.width[id0 as usize];
                        id0_dst = self.bottom[id0 as usize];
                    }
                }
            }
        }
        debug_assert_eq!(k_pos, m);

        let bits = (u32::BITS - m.saturating_sub(1).leading_zeros()).max(1);
        let wide = out_perm.lens.len().saturating_sub(1) > (u32::MAX >> bits) as usize;
        out_perm.m = m;
        out_perm.mark = mark;
        out_perm.bits = bits;
        out_perm.wide = wide;

        if wire_edges {
            out_perm.edges.clear();
            out_perm.edges.resize(m as usize, 0);
            out_perm.extra.clear();
            if wide {
                out_perm.extra.resize(m as usize, 0);
            }
            let mut k = 0u32;
            for a in 0..256usize {
                let b_start = self.cursors[a];
                let b_end = if a + 1 < 256 {
                    self.cursors[a + 1]
                } else {
                    self.bands.len()
                };
                let bkt = &self.thin_buckets[a];
                let mut q_idx = 0usize;
                for bi in b_start..b_end {
                    let b = self.bands[bi];
                    let span = (b.end - k) as usize;
                    let dst = b.dst as usize;
                    let src_slice = &bkt[q_idx..q_idx + span];
                    if wide {
                        out_perm.edges[dst..dst + span].copy_from_slice(src_slice);
                        out_perm.extra[dst..dst + span].fill(b.code);
                    } else {
                        let pack = b.code << bits;
                        let dst_slice = &mut out_perm.edges[dst..dst + span];
                        for t in 0..span {
                            dst_slice[t] = pack | src_slice[t];
                        }
                    }
                    q_idx += span;
                    k = b.end;
                }
            }
        }

        stats.bands = self.bands.len();
        stats.words = out_perm.lens.len();
        stats.spelling_bytes = out_perm.spelling.len();
        stats
    }

    pub fn construct(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out_perm: &mut LabelledPerm,
    ) -> Open1Stats {
        self.construct_opt(records, n, p, limit, true, out_perm)
    }

    pub fn scratch_bytes(&self) -> usize {
        let bkt_bytes: usize = self.thin_buckets.iter().map(|v| v.capacity() * 4).sum();
        bkt_bytes
            + self.strips.capacity() * std::mem::size_of::<Strip1>()
            + (self.image_order.capacity()
                + self.prev0.capacity()
                + self.next0.capacity()
                + self.prev1.capacity()
                + self.next1.capacity()
                + self.width.capacity()
                + self.word.capacity()
                + self.bottom.capacity()
                + self.stack.capacity()
                + self.pair_val.capacity()
                + self.content_tab.capacity())
                * 4
            + self.rules.capacity() * std::mem::size_of::<Rule1>()
            + self.bands.capacity() * std::mem::size_of::<Band1>()
            + self.pair_key.capacity() * 8
    }
}

#[cfg(test)]
pub fn l_to_records(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c && (j - i) < 127 {
            j += 1;
        }
        recs.push((u16::from(c) << 8) | (j - i) as u16);
        i = j;
    }
    recs
}

#[cfg(test)]
pub fn plain_ibwt(l: &[u8], p: usize) -> Vec<u8> {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &c in l {
        counts[usize::from(c)] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0;
    for a in 0..256 {
        starts[a] = acc;
        acc += counts[a];
    }
    let mut fl = vec![0usize; n];
    let mut f = vec![0u8; n];
    for (i, &c) in l.iter().enumerate() {
        let pos = starts[usize::from(c)];
        starts[usize::from(c)] += 1;
        fl[pos] = i;
        f[pos] = c;
    }
    let mut out = Vec::with_capacity(n);
    let mut cur = p;
    for _ in 0..n {
        out.push(f[cur]);
        cur = fl[cur];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open2::Level2Scratch;

    #[test]
    fn exhaustive_binary_bwt_open1_and_open2() {
        let mut k1 = Open1Kernel::default();
        let mut k2 = Level2Scratch::default();
        let mut p1 = LabelledPerm::default();
        let mut p2 = LabelledPerm::default();
        let mut p3 = LabelledPerm::default();
        let mut arena = LanesArena::default();
        let mut got1 = Vec::new();
        let mut got2 = Vec::new();
        let mut got3 = Vec::new();
        let mut total = 0usize;

        for n in 1..=6usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n)
                    .map(|bit| if (mask >> bit) & 1 == 1 { b'b' } else { b'a' })
                    .collect();
                let recs = l_to_records(&l);
                for p in 0..n {
                    let want = plain_ibwt(&l, p);
                    for l1 in [1u32, 2, 3, 4] {
                        k1.construct(&recs, n as u32, p as u32, l1, &mut p1);
                        walk_perm(&mut p1, n, &mut arena, &mut got1);
                        assert_eq!(want, got1, "Open1 mismatch l={l:?} p={p} l1={l1}");
                        for l2 in [1u32, 2] {
                            k2.contract(&p1, l2, l1, &mut p2);
                            walk_perm(&mut p2, n, &mut arena, &mut got2);
                            assert_eq!(want, got2, "Open2 mismatch l={l:?} p={p} l1={l1} l2={l2}");
                            k2.contract(&p2, l2, l1, &mut p3);
                            walk_perm(&mut p3, n, &mut arena, &mut got3);
                            assert_eq!(want, got3, "Open3 mismatch l={l:?} p={p} l1={l1} l2={l2}");
                            total += 1;
                        }
                    }
                }
            }
        }
        assert!(total > 5_000, "expected >5k binary checks, got {total}");
    }
}
