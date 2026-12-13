//! Track I: Zero-Hash Side-1 Monotone-Stack Covering Acquisition & Island Programme Origin.
//!
//! Compares on all 431 pinned Wikidata blocks (x1 and x4, exact byte/CRC/fold parity):
//! 1. Exact completeness audit of Side-1 U-order equality (vs HashMap oracle) and
//!    Side-1 two-neighbor prefix covering (vs exact Prefix-Trie oracle), plus
//!    adversarial non-BWT / corrupted-column safety tests.
//! 2. Constructive origin cost ledger for `island-loans-i9`'s exact `(pool, ops, stops)`
//!    32-byte guarded-copy programme (H=8, min=8 and H=16, min=8):
//!    - `Dense-HashMap`: dense LF + HashMap interning + 209.7 MB scalar Cursor::classify
//!    - `Open-Side1-Eq`: OpenCells FlatElim + zero-HashMap Side-1 equality + Open walk
//!    - `Open-Side1-Cover`: OpenCells FlatElim + zero-HashMap Side-1 prefix covering
//!    - `Open-Side1-InlineFirst`: OpenCells FlatElim + Side-1 equality + first-occurrence
//!      inlined into the literal-island stream (zero separate excursion dictionary)

#![forbid(unsafe_code)]

use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    crc::crc32,
    Kernels,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

// ============================================================================
// 1. Exact `island-loans-i9` Tape & Cursor evaluator (verbatim semantics)
// ============================================================================

#[derive(Clone, Default)]
struct Tape {
    pool: Vec<u8>,
    ops: Vec<u32>,
    n: usize,
    crc: u32,
    end: Option<u32>,
    literal_bytes: usize,
    excursion_pool_bytes: usize,
}

#[derive(Clone, Default)]
struct Cursor {
    stops: Vec<(u32, u32)>,
}

#[inline(always)]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

impl Cursor {
    fn classify(x: &[u8]) -> Vec<usize> {
        let mut i = 0;
        let mut result = Vec::new();
        while i + 3 < x.len() {
            let a = x[i];
            if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
                i += 4;
                assert!(i < x.len());
                result.push(i);
            }
            i += 1;
        }
        result
    }

    fn attach(t: &mut Tape, cuts: &[usize]) -> Self {
        let mut stops = Vec::new();
        if !cuts.is_empty() {
            let mut new = Vec::with_capacity(t.ops.len() + cuts.len());
            let mut i = 0;
            for &op in &t.ops {
                let mut p = op >> 6;
                let end = i + (op & 63) as usize;
                while stops.len() < cuts.len() && cuts[stops.len()] < end {
                    let len = (cuts[stops.len()] - i) as u32;
                    if len > 0 {
                        new.push((p << 6) | len);
                    }
                    p += len;
                    stops.push((new.len() as u32, p));
                    i += len as usize + 1;
                    p += 1;
                }
                if i < end {
                    new.push((p << 6) | ((end - i) as u32));
                }
                i = end;
            }
            assert_eq!(i, t.n);
            assert_eq!(stops.len(), cuts.len());
            t.ops = new;
        }
        Self { stops }
    }

    fn direct(&self, t: &Tape, out: &mut Vec<u8>) {
        out.resize(t.n + 32, 0);
        let mut i = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst(&t.ops[start..stop], &t.pool, out, i);
            let byte = out[i - 1];
            let n = t.pool[offset as usize] as usize;
            growth += n as isize - 1;
            let need = (t.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + n].fill(byte);
            i += n;
            start = stop;
        }
        i = burst(&t.ops[start..], &t.pool, out, i);
        out.truncate(i);
    }
}

#[inline(never)]
fn fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

// ============================================================================
// 2. Dense Reference Constructor (`island-loans-i9` exact reference)
// ============================================================================

struct DenseLap {
    bytes: Vec<u8>,
    widths: Vec<u32>,
}

impl DenseLap {
    fn from_mtf(l: &[u8], mut c: [u32; 256], mut p: usize) -> Self {
        let mut sum = 0;
        for x in &mut c {
            let n = *x;
            *x = sum;
            sum += n;
        }
        let n = l.len();
        let mut f = vec![(0u32, 0u32, 0u8); n];
        let mut i = 0;
        while i < n {
            let a = l[i];
            let mut j = i + 1;
            while j < n && l[j] == a {
                j += 1;
            }
            let r = &mut c[a as usize];
            for row in &mut f[i..j] {
                *row = (*r, (j - i) as u32, a);
                *r += 1;
            }
            i = j;
        }
        let mut bytes = vec![0u8; n];
        let mut widths = vec![0u32; n];
        for i in (0..n).rev() {
            let (q, w, a) = f[p];
            p = q as usize;
            bytes[i] = a;
            widths[i] = w;
        }
        Self { bytes, widths }
    }

    fn build_island_tape(&self, h: u32, min_len: usize, crc: u32) -> (Tape, Cursor) {
        let mut t = Tape {
            n: self.bytes.len(),
            crc,
            ..Tape::default()
        };
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut put = |w: &[u8], literal: bool| {
            if w.is_empty() {
                return;
            }
            let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
                p
            } else {
                let p = t.pool.len();
                t.pool.extend_from_slice(w);
                if literal {
                    t.literal_bytes += w.len();
                } else {
                    t.excursion_pool_bytes += w.len();
                    dict.insert(w.to_vec(), p);
                }
                p
            };
            for chunk in w.chunks(32) {
                t.ops.push(((pos << 6) | chunk.len()) as u32);
                pos += chunk.len();
            }
        };
        let mut i = 0;
        let mut from = 0;
        let n = self.bytes.len();
        while i < n {
            if self.widths[i] <= h {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < n && self.widths[i] > h {
                i += 1;
            }
            if i - start >= min_len {
                put(&self.bytes[from..start], true);
                put(&self.bytes[start..i], false);
                from = i;
            }
        }
        if from < n {
            put(&self.bytes[from..], true);
        }
        t.pool.extend_from_slice(&[0u8; 32]);
        let cuts = Cursor::classify(&self.bytes);
        let c = Cursor::attach(&mut t, &cuts);
        (t, c)
    }
}

// ============================================================================
// 3. OpenCells FlatElim + Zero-Hash Side-1 Monotone-Stack Covering Engine
// ============================================================================

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy)]
struct Run {
    byte: u8,
    pos: u32,
    width: u32,
}

fn l_to_maximal_runs(l: &[u8]) -> (Vec<Run>, [u32; 256]) {
    let mut runs = Vec::with_capacity(l.len() / 4 + 16);
    let mut all = [0u32; 256];
    let n = l.len();
    let mut i = 0;
    while i < n {
        let a = l[i];
        let start = i;
        i += 1;
        while i < n && l[i] == a {
            i += 1;
        }
        let w = (i - start) as u32;
        runs.push(Run {
            byte: a,
            pos: start as u32,
            width: w,
        });
        all[a as usize] += w;
    }
    (runs, all)
}

/// Immediate growable flat spelling arena (unbounded for Track I all-431-block exactness).
struct FlatArena {
    buf: Vec<u8>,
}

impl FlatArena {
    fn new() -> Self {
        let mut buf = Vec::with_capacity(1 << 19);
        for b in 0..=255u8 {
            buf.push(b);
        }
        Self { buf }
    }

    fn reset(&mut self) {
        self.buf.truncate(256);
    }

    #[inline(always)]
    fn atom(c: u8) -> u64 {
        (1u64 << 32) | u64::from(c)
    }

    #[inline(always)]
    fn get(&self, h: u64) -> (usize, usize) {
        ((h & 0xFFFF_FFFF) as usize, (h >> 32) as usize)
    }

    #[inline(always)]
    fn slice(&self, h: u64) -> &[u8] {
        let (p, n) = self.get(h);
        &self.buf[p..p + n]
    }

    #[inline(always)]
    fn put(&mut self, x: u64, y: u64) -> u64 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let p = self.buf.len();
        let len = m + n;
        self.buf.reserve(len);
        self.buf.extend_from_within(a..a + m);
        self.buf.extend_from_within(b..b + n);
        ((len as u64) << 32) | (p as u64)
    }

    fn power(&mut self, mut base: u64, mut e: u32) -> u64 {
        let mut acc = 0u64;
        while e > 0 {
            if e & 1 == 1 {
                acc = self.put(acc, base);
            }
            e >>= 1;
            if e > 0 {
                base = self.put(base, base);
            }
        }
        acc
    }
}

#[derive(Clone, Copy, Default)]
struct Node {
    prev0: u32,
    next0: u32,
    prev1: u32,
    next1: u32,
    width: u32,
    bottom: u32,
    word: u64,
}

struct Side1Elim {
    nodes: Vec<Node>,
    arena: FlatArena,
}

impl Side1Elim {
    fn new() -> Self {
        Self {
            nodes: Vec::with_capacity(65_536),
            arena: FlatArena::new(),
        }
    }

    #[inline(always)]
    fn push_node(&mut self, width: u32, word: u64) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            width,
            word,
            ..Node::default()
        });
        id
    }

    #[inline(always)]
    fn prev(&self, id: u32, side: usize) -> u32 {
        if side == 0 {
            self.nodes[id as usize].prev0
        } else {
            self.nodes[id as usize].prev1
        }
    }

    #[inline(always)]
    fn next(&self, id: u32, side: usize) -> u32 {
        if side == 0 {
            self.nodes[id as usize].next0
        } else {
            self.nodes[id as usize].next1
        }
    }

    #[inline(always)]
    fn set_prev(&mut self, id: u32, side: usize, v: u32) {
        if side == 0 {
            self.nodes[id as usize].prev0 = v;
        } else {
            self.nodes[id as usize].prev1 = v;
        }
    }

    #[inline(always)]
    fn set_next(&mut self, id: u32, side: usize, v: u32) {
        if side == 0 {
            self.nodes[id as usize].next0 = v;
        } else {
            self.nodes[id as usize].next1 = v;
        }
    }

    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            self.set_next(*tail, side, id);
        }
        self.set_prev(id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            self.set_next(prev, side, head);
            self.set_prev(head, side, prev);
            prev = tail;
        }
        self.set_next(prev, side, 0);
        self.set_prev(0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let p = self.prev(id, side);
        let n = self.next(id, side);
        self.set_next(p, side, n);
        self.set_prev(n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let p = self.prev(id, side);
        self.set_next(p, side, 0);
        self.set_prev(0, side, p);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let n = self.next(at, side);
        self.set_prev(id, side, at);
        self.set_next(id, side, n);
        self.set_next(at, side, id);
        self.set_prev(n, side, id);
    }

    fn run(
        &mut self,
        runs: &[Run],
        all: &[u32; 256],
        n: u32,
        p: u32,
        h: u32,
    ) -> (u32, u32, [u32; 256], Vec<u32>, Vec<(u32, u32, u32, u8)>) {
        // Pass 1: classify thin (<= h, plus primary p if inside thick) vs thick (> h)
        let mut first = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            first[a] = sum;
            sum += all[a];
        }
        let mut cursor = first;
        let mut thin = [0u32; 256];
        let mut strips: Vec<Strip> = Vec::new();
        let mut thin_runs: Vec<(u8, u32, u32)> = Vec::new(); // (byte, start_rank_m, width)
        let mut m = 0u32;
        let mut mark = 0u32;

        let mut emit_piece = |c: u8, pos: u32, width: u32, is_thin: bool| {
            let to = cursor[c as usize];
            cursor[c as usize] += width;
            if is_thin {
                if p >= pos && p < pos + width {
                    mark = m + (p - pos);
                }
                thin_runs.push((c, m, width));
                thin[c as usize] += width;
                m += width;
            } else {
                strips.push(Strip {
                    from: pos,
                    to,
                    width,
                    byte: c,
                });
            }
        };

        for &r in runs {
            let end = r.pos + r.width;
            if r.width > h && p >= r.pos && p < end {
                if r.pos < p {
                    emit_piece(r.byte, r.pos, p - r.pos, false);
                }
                emit_piece(r.byte, p, 1, true);
                if p + 1 < end {
                    emit_piece(r.byte, p + 1, end - p - 1, false);
                }
            } else {
                emit_piece(r.byte, r.pos, r.width, r.width <= h);
            }
        }

        // Build image order (counting sort by strip.byte)
        let ns = strips.len();
        let mut bkt = [0u32; 256];
        for s in &strips {
            bkt[s.byte as usize] += 1;
        }
        let mut off = 0u32;
        for b in &mut bkt {
            let c = *b;
            *b = off;
            off += c;
        }
        let mut image_order = vec![0u32; ns];
        for (i, s) in strips.iter().enumerate() {
            let idx = bkt[s.byte as usize] as usize;
            image_order[idx] = i as u32;
            bkt[s.byte as usize] += 1;
        }

        // Build doubly-linked elimination lists
        self.nodes.clear();
        self.arena.reset();
        self.push_node(0, 0);
        let mut widest = 0u32;
        for s in &strips {
            self.push_node(s.width, FlatArena::atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        for (i, s) in strips.iter().enumerate() {
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = self.push_node(s.from - x, 0);
                self.append_to(&mut order[0], id, 0);
                self.append_to(&mut terminals[1], id, 1);
            }
            self.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = self.push_node(n - x, 0);
            self.append_to(&mut order[0], id, 0);
            self.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in &image_order {
            let s = strips[i as usize];
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = self.push_node(s.to - x, 0);
                self.append_to(&mut order[1], id, 1);
                self.append_to(&mut terminals[0], id, 0);
            }
            self.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = self.push_node(n - x, 0);
            self.append_to(&mut order[1], id, 1);
            self.append_to(&mut terminals[0], id, 0);
        }
        self.close(0, terminals[0], order[0]);
        self.close(1, terminals[1], order[1]);

        // Eliminate with spiral contraction when widest > 32768
        let spirals = widest > 32_768;
        let mut left = n;
        while left != 0 {
            let x = self.prev(0, 0);
            let y = self.prev(0, 1);
            let aw = self.nodes[x as usize].width;
            let bw = self.nodes[y as usize].width;
            if spirals && x != y {
                if aw > bw && self.prev(y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.arena.power(self.nodes[x as usize].word, q);
                    let word = self.arena.put(head, self.nodes[y as usize].word);
                    self.nodes[y as usize].word = word;
                    self.nodes[x as usize].width = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && self.prev(x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.arena.power(self.nodes[y as usize].word, q);
                    let word = self.arena.put(self.nodes[x as usize].word, tail);
                    self.nodes[x as usize].word = word;
                    self.nodes[y as usize].width = bw - q * aw;
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            left -= w;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let word = self.arena.put(self.nodes[x as usize].word, self.nodes[y as usize].word);
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.nodes[x as usize].word = word;
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.nodes[y as usize].width = bw - w;
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.nodes[y as usize].word = word;
                self.nodes[x as usize].width = aw - w;
            }
        }

        // Assign bottom along Side 1 AND collect surviving Side-1 node ids in U-order!
        let mut side1_ids = Vec::new();
        let mut cur = self.next(0, 1);
        let mut lo = 0u32;
        while cur != 0 {
            self.nodes[cur as usize].bottom = lo;
            lo += self.nodes[cur as usize].width;
            side1_ids.push(cur);
            cur = self.next(cur, 1);
        }
        assert_eq!(lo, m);

        // Collect Side-0 bands: (end_k, dst, node_id, thin_byte_a)
        let mut bands = Vec::with_capacity(side1_ids.len() + 256);
        let mut id = self.next(0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            let end = k + thin[a];
            while k < end {
                let nw = self.nodes[id as usize].width;
                let w = (end - k).min(nw - in_node);
                assert!(w > 0);
                let dst = self.nodes[id as usize].bottom + in_node;
                bands.push((k + w, dst, id, a as u8));
                in_node += w;
                k += w;
                if in_node == nw {
                    id = self.next(id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        // Wire thin_runs into per-byte retained rank queues (exact OpenCells wire)
        let mut q_off = [0u32; 256];
        let mut s = 0u32;
        for a in 0..256 {
            q_off[a] = s;
            s += thin[a];
        }
        let mut queues = vec![0u32; m as usize];
        let mut q_cur = q_off;
        for (c, r_start, w) in thin_runs {
            let dst = q_cur[c as usize] as usize;
            for t in 0..w {
                queues[dst + t as usize] = r_start + t;
            }
            q_cur[c as usize] += w;
        }

        (m, mark, thin, queues, bands)
    }
}

/// Zero-hash Side-1 exact equality deduplication (`last_of_len[len]`).
/// Returns `(node_to_pool_off, compact_pool, unique_count)` for all Side-1 nodes with `len >= min_len`.
fn side1_dedup_eq(
    elim: &Side1Elim,
    side1_ids: &[u32],
    min_len: usize,
) -> (Vec<(u32, u32)>, Vec<u8>, usize) {
    // Map node_id -> (pool_off, len); u32::MAX means not interned (len < min_len).
    let mut node_map = vec![(u32::MAX, 0u32); elim.nodes.len()];
    let mut last_of_len: Vec<u32> = Vec::new(); // stores pool_off of last seen node of length `len`, u32::MAX if none
    let mut pool = Vec::new();
    let mut unique = 0usize;

    for &id in side1_ids {
        let h = elim.nodes[id as usize].word;
        if h == 0 {
            continue;
        }
        let w = elim.arena.slice(h);
        let len = w.len();
        if len < min_len {
            continue;
        }
        if len >= last_of_len.len() {
            last_of_len.resize(len + 1, u32::MAX);
        }
        let prev_off = last_of_len[len];
        let off = if prev_off != u32::MAX && &pool[prev_off as usize..prev_off as usize + len] == w
        {
            prev_off
        } else {
            let p = pool.len() as u32;
            pool.extend_from_slice(w);
            last_of_len[len] = p;
            unique += 1;
            p
        };
        node_map[id as usize] = (off, len as u32);
    }
    (node_map, pool, unique)
}

/// Zero-hash Side-1 single-pass monotone-stack equality + prefix-covering deduplication.
/// Mathematically cycle-free (`(len, -idx)` strictly increases on every parent edge)
/// and 100% byte-exact even on arbitrary non-BWT inputs.
fn side1_dedup_cover(
    elim: &Side1Elim,
    side1_ids: &[u32],
    min_len: usize,
) -> (Vec<(u32, u32)>, Vec<u8>, usize, usize, usize) {
    // Collect surviving nodes with len >= min_len in Side-1 order
    let mut items: Vec<(u32, usize, usize)> = Vec::new(); // (node_id, flat_p, len)
    for &id in side1_ids {
        let h = elim.nodes[id as usize].word;
        if h == 0 {
            continue;
        }
        let (p, len) = elim.arena.get(h);
        if len >= min_len {
            items.push((id, p, len));
        }
    }
    let v = items.len();
    let mut parent = vec![u32::MAX; v];
    let mut stack: Vec<usize> = Vec::with_capacity(256); // indices into `items`, strictly decreasing len
    let buf = &elim.arena.buf;
    let mut eq_hits = 0usize;
    let mut cover_hits = 0usize;

    for i in 0..v {
        let (_, pi, li) = items[i];
        let wi = &buf[pi..pi + li];

        // 1. Pop strictly shorter nodes -> i is their right-nearest strictly longer neighbor R(u)
        while let Some(&u) = stack.last() {
            let (_, pu, lu) = items[u];
            if lu >= li {
                break;
            }
            stack.pop();
            if &wi[..lu] == &buf[pu..pu + lu] {
                parent[u] = i as u32;
                cover_hits += 1;
            }
        }

        // 2. Check equal-length top
        if let Some(&u) = stack.last() {
            let (_, pu, lu) = items[u];
            if lu == li {
                if &buf[pu..pu + lu] == wi {
                    parent[i] = u as u32;
                    eq_hits += 1;
                    continue;
                } else {
                    // u is finalized maximal
                    stack.pop();
                }
            }
        }

        // 3. Check strictly longer top -> w is left-nearest strictly longer neighbor L(i)
        if let Some(&w) = stack.last() {
            let (_, pw, lw) = items[w];
            debug_assert!(lw > li);
            if &buf[pw..pw + li] == wi {
                parent[i] = w as u32;
                cover_hits += 1;
                continue;
            }
        }

        stack.push(i);
    }

    // Materialize ONLY uncovered maximal representatives into compact pool
    let mut pool = Vec::new();
    let mut item_off = vec![u32::MAX; v];
    let mut maximal = 0usize;
    for i in 0..v {
        if parent[i] == u32::MAX {
            let (_, pi, li) = items[i];
            item_off[i] = pool.len() as u32;
            pool.extend_from_slice(&buf[pi..pi + li]);
            maximal += 1;
        }
    }

    // Resolve covered/equal items via path compression to root representative
    let mut node_map = vec![(u32::MAX, 0u32); elim.nodes.len()];
    for i in 0..v {
        let mut r = i;
        while parent[r] != u32::MAX {
            r = parent[r] as usize;
        }
        let off = item_off[r];
        let mut cur = i;
        while parent[cur] != u32::MAX {
            let nxt = parent[cur] as usize;
            parent[cur] = r as u32;
            item_off[cur] = off;
            cur = nxt;
        }
        let (nid, _, li) = items[i];
        node_map[nid as usize] = (off, li as u32);
    }

    (node_map, pool, maximal, eq_hits, cover_hits)
}

// ============================================================================
// 4. Exactness Oracles: HashMap Equality & Prefix-Trie Covering Audit
// ============================================================================

fn audit_side1_oracles(
    elim: &Side1Elim,
    side1_ids: &[u32],
    min_len: usize,
) -> (usize, usize, usize, usize, usize, usize) {
    let (eq_map, eq_pool, eq_unique) = side1_dedup_eq(elim, side1_ids, min_len);
    let (cov_map, cov_pool, cov_maximal, _eq_h, _cov_h) =
        side1_dedup_cover(elim, side1_ids, min_len);

    // Verify 100% byte exactness of every mapped node
    let mut hash_set: HashMap<&[u8], usize> = HashMap::new();
    let mut unique_words: Vec<&[u8]> = Vec::new();
    for &id in side1_ids {
        let h = elim.nodes[id as usize].word;
        if h == 0 {
            continue;
        }
        let w = elim.arena.slice(h);
        if w.len() < min_len {
            continue;
        }
        let (ep, el) = eq_map[id as usize];
        assert_eq!(el as usize, w.len());
        assert_eq!(&eq_pool[ep as usize..ep as usize + w.len()], w);

        let (cp, cl) = cov_map[id as usize];
        assert_eq!(cl as usize, w.len());
        assert_eq!(&cov_pool[cp as usize..cp as usize + w.len()], w);

        if !hash_set.contains_key(w) {
            hash_set.insert(w, unique_words.len());
            unique_words.push(w);
        }
    }
    let oracle_unique = unique_words.len();
    let missed_eq = eq_unique.saturating_sub(oracle_unique);

    // Exact prefix-covering oracle via sorted unique_words (a word is covered iff it is a prefix of the next word in lexicographic order!)
    unique_words.sort_unstable();
    let mut oracle_maximal = 0usize;
    let mut oracle_cov_bytes = 0usize;
    for i in 0..unique_words.len() {
        let w = unique_words[i];
        let covered = i + 1 < unique_words.len() && unique_words[i + 1].starts_with(w);
        if !covered {
            oracle_maximal += 1;
            oracle_cov_bytes += w.len();
        }
    }
    let missed_cover = cov_maximal.saturating_sub(oracle_maximal);
    (
        missed_eq,
        missed_cover,
        eq_pool.len(),
        cov_pool.len(),
        oracle_cov_bytes,
        oracle_unique,
    )
}

// ============================================================================
// 5. OpenCells -> Island Programme Builders (Eq, Cover, InlineFirst)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum PoolMode {
    Side1Eq,
    Side1Cover,
    Side1InlineFirst,
}

fn build_island_from_open(
    elim: &mut Side1Elim,
    runs: &[Run],
    all: &[u32; 256],
    n: usize,
    p: u32,
    h: u32,
    min_len: usize,
    crc: u32,
    mode: PoolMode,
) -> (Tape, Cursor) {
    let (m, mark, _thin, queues, bands) = elim.run(runs, all, n as u32, p, h);
    let m_usize = m as usize;

    // Collect surviving Side-1 ids (already ordered by bottom!)
    let mut side1_ids = Vec::new();
    let mut cur = elim.next(0, 1);
    while cur != 0 {
        side1_ids.push(cur);
        cur = elim.next(cur, 1);
    }

    // Build compact pool (for Eq/Cover) or node-equivalence ids (for InlineFirst)
    let (node_map, base_pool, is_inline_first) = match mode {
        PoolMode::Side1Eq => {
            let (nm, pl, _) = side1_dedup_eq(elim, &side1_ids, min_len);
            (nm, pl, false)
        }
        PoolMode::Side1Cover => {
            let (nm, pl, _, _, _) = side1_dedup_cover(elim, &side1_ids, min_len);
            (nm, pl, false)
        }
        PoolMode::Side1InlineFirst => {
            // Zero-HashMap Side-1 equality assigns canonical class id `0..unique` per excursion!
            let (nm, pl, _) = side1_dedup_eq(elim, &side1_ids, min_len);
            (nm, pl, true)
        }
    };

    // Wire forward edges: edges[dst] = next_m, edge_node[dst] = node_id, edge_byte[dst] = thin_a
    let mut next_m = vec![0u32; m_usize];
    let mut edge_node = vec![0u32; m_usize];
    let mut edge_byte = vec![0u8; m_usize];
    let mut k = 0usize;
    for &(bend, dst, nid, a) in &bands {
        let bend = bend as usize;
        let span = bend - k;
        let d = dst as usize;
        next_m[d..d + span].copy_from_slice(&queues[k..bend]);
        edge_node[d..d + span].fill(nid);
        edge_byte[d..d + span].fill(a);
        k = bend;
    }

    // Single forward walk from mark: coalesce literal islands, emit ops, and classify RLE1 counts in-flight!
    let mut t = Tape {
        n,
        crc,
        ..Tape::default()
    };
    // For InlineFirst: map base_pool_off -> placed_pool_off (u32::MAX if not yet placed)
    let mut inline_placed: Vec<u32>;
    let base_pool_ref: Vec<u8>;
    if is_inline_first {
        inline_placed = vec![u32::MAX; base_pool.len() + 1];
        base_pool_ref = base_pool;
    } else {
        t.excursion_pool_bytes = base_pool.len();
        t.pool = base_pool;
        inline_placed = Vec::new();
        base_pool_ref = Vec::new();
    }

    // Emit literal island buffer directly into t.pool while simultaneously tracking RLE1 state
    // (eliminating the 209.7 MB pre-RLE1 `bytes` buffer and separate `Cursor::classify` pass!).
    let mut lit_start = t.pool.len();
    let mut stops: Vec<(u32, u32)> = Vec::new();
    let mut rle_last = 0u8;
    let mut rle_run = 0u32;
    let mut rle_expect_count = false;

    // Emit chunked 32-byte guarded ops for a contiguous pool range `[pos..pos+len)`
    let push_ops = |ops: &mut Vec<u32>, mut pos: usize, mut len: usize| {
        while len > 0 {
            let take = len.min(32);
            ops.push(((pos << 6) | take) as u32);
            pos += take;
            len -= take;
        }
    };

    // Helper: feed slice `src` at pool offset `base_pos`, splitting ops at any RLE1 count byte!
    // Wait: for InlineFirst we write literals into `t.pool` first, then run this on `[lit_start..t.pool.len())`
    // or directly on an excursion slice `&t.pool[exc_pos..exc_pos+exc_len]`!
    let emit_slice_with_rle = |ops: &mut Vec<u32>,
                               stops: &mut Vec<(u32, u32)>,
                               pool: &[u8],
                               base_pos: usize,
                               len: usize,
                               rle_last: &mut u8,
                               rle_run: &mut u32,
                               rle_expect_count: &mut bool| {
        let mut seg_start = 0usize;
        let mut i = 0usize;
        while i < len {
            let b = pool[base_pos + i];
            if *rle_expect_count {
                // Byte at `base_pos + i` is an accepted RLE1 count!
                if i > seg_start {
                    push_ops(ops, base_pos + seg_start, i - seg_start);
                }
                stops.push((ops.len() as u32, (base_pos + i) as u32));
                *rle_expect_count = false;
                *rle_run = 0;
                seg_start = i + 1;
                i += 1;
                continue;
            }
            if *rle_run > 0 && b == *rle_last {
                *rle_run += 1;
                if *rle_run == 4 {
                    *rle_expect_count = true;
                }
            } else {
                *rle_last = b;
                *rle_run = 1;
            }
            i += 1;
        }
        if len > seg_start {
            push_ops(ops, base_pos + seg_start, len - seg_start);
        }
    };

    let mut cur_m = mark as usize;
    let mut emitted = 0usize;
    while emitted < n {
        let nid = edge_node[cur_m] as usize;
        let a = edge_byte[cur_m];
        cur_m = next_m[cur_m] as usize;

        let (exc_off, exc_len_u32) = node_map[nid];
        let exc_len = exc_len_u32 as usize;

        if exc_off != u32::MAX && exc_len >= min_len {
            if is_inline_first {
                let placed = inline_placed[exc_off as usize];
                if placed == u32::MAX {
                    // First occurrence! Inline directly into the current literal island!
                    let p_here = t.pool.len() as u32;
                    inline_placed[exc_off as usize] = p_here;
                    let w = &base_pool_ref[exc_off as usize..exc_off as usize + exc_len];
                    t.pool.extend_from_slice(w);
                    t.literal_bytes += exc_len;
                    t.pool.push(a);
                    t.literal_bytes += 1;
                    emitted += exc_len + 1;
                } else {
                    // Subsequent occurrence! Flush pending literal island first
                    if t.pool.len() > lit_start {
                        let l_len = t.pool.len() - lit_start;
                        emit_slice_with_rle(
                            &mut t.ops,
                            &mut stops,
                            &t.pool,
                            lit_start,
                            l_len,
                            &mut rle_last,
                            &mut rle_run,
                            &mut rle_expect_count,
                        );
                        lit_start = t.pool.len();
                    }
                    // Emit back-reference to `placed` inside `t.pool`!
                    emit_slice_with_rle(
                        &mut t.ops,
                        &mut stops,
                        &t.pool,
                        placed as usize,
                        exc_len,
                        &mut rle_last,
                        &mut rle_run,
                        &mut rle_expect_count,
                    );
                    // Trailing thin byte `a` begins the next literal island
                    t.pool.push(a);
                    t.literal_bytes += 1;
                    emitted += exc_len + 1;
                }
            } else {
                // Flush pending literal island
                if t.pool.len() > lit_start {
                    let l_len = t.pool.len() - lit_start;
                    emit_slice_with_rle(
                        &mut t.ops,
                        &mut stops,
                        &t.pool,
                        lit_start,
                        l_len,
                        &mut rle_last,
                        &mut rle_run,
                        &mut rle_expect_count,
                    );
                    lit_start = t.pool.len();
                }
                // Emit excursion reference into `t.pool[exc_off..exc_off + exc_len]`
                emit_slice_with_rle(
                    &mut t.ops,
                    &mut stops,
                    &t.pool,
                    exc_off as usize,
                    exc_len,
                    &mut rle_last,
                    &mut rle_run,
                    &mut rle_expect_count,
                );
                // Trailing thin byte `a` begins the next literal island
                t.pool.push(a);
                t.literal_bytes += 1;
                emitted += exc_len + 1;
            }
        } else {
            // Short thick excursion (< min_len) or empty: append straight into current literal island!
            let h_word = elim.nodes[nid].word;
            if h_word != 0 {
                let w = elim.arena.slice(h_word);
                t.pool.extend_from_slice(w);
                t.literal_bytes += w.len();
                emitted += w.len();
            }
            t.pool.push(a);
            t.literal_bytes += 1;
            emitted += 1;
        }
    }
    assert_eq!(emitted, n);
    if t.pool.len() > lit_start {
        let l_len = t.pool.len() - lit_start;
        emit_slice_with_rle(
            &mut t.ops,
            &mut stops,
            &t.pool,
            lit_start,
            l_len,
            &mut rle_last,
            &mut rle_run,
            &mut rle_expect_count,
        );
    }
    assert!(!rle_expect_count, "unfinished RLE1 run");
    t.pool.extend_from_slice(&[0u8; 32]);
    (t, Cursor { stops })
}

// ============================================================================
// 6. Adversarial Non-BWT / Corrupted Column Safety Test
// ============================================================================

fn test_adversarial_non_bwt() {
    // Construct 200 pseudo-random non-BWT columns (shuffled letters -> Side 1 is NOT lexicographically sorted!)
    // Verify Side-1 Eq and Side-1 Cover still preserve 100% exact byte spelling for every surviving node.
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut elim = Side1Elim::new();
    for trial in 0..200 {
        let n = 64 + (next_u64() as usize % 512);
        let alph = 2 + (trial % 8) as u8;
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            let b = (next_u64() as u8) % alph;
            let run_len = if next_u64() % 4 == 0 {
                10 + (next_u64() as usize % 20)
            } else {
                1 + (next_u64() as usize % 5)
            };
            let take = run_len.min(n - l.len());
            for _ in 0..take {
                l.push(b);
            }
        }
        let p = (next_u64() as u32) % (n as u32);
        let (runs, all) = l_to_maximal_runs(&l);
        let (_m, _mark, _thin, _queues, _bands) = elim.run(&runs, &all, n as u32, p, 8);
        let mut side1_ids = Vec::new();
        let mut cur = elim.next(0, 1);
        while cur != 0 {
            side1_ids.push(cur);
            cur = elim.next(cur, 1);
        }
        let (eq_map, eq_pool, _) = side1_dedup_eq(&elim, &side1_ids, 1);
        let (cov_map, cov_pool, _, _, _) = side1_dedup_cover(&elim, &side1_ids, 1);
        for &id in &side1_ids {
            let h = elim.nodes[id as usize].word;
            if h == 0 {
                continue;
            }
            let w = elim.arena.slice(h);
            let (ep, el) = eq_map[id as usize];
            assert_eq!(el as usize, w.len());
            assert_eq!(&eq_pool[ep as usize..ep as usize + w.len()], w);
            let (cp, cl) = cov_map[id as usize];
            assert_eq!(cl as usize, w.len());
            assert_eq!(&cov_pool[cp as usize..cp as usize + w.len()], w);
        }
    }
    eprintln!("adversarial_non_bwt_200=PASS");
}

// ============================================================================
// 7. Main: Exactness, Oracle Completeness Census, and 7-Round Paired Benchmark
// ============================================================================

struct BlockInput {
    l: Vec<u8>,
    c: [u32; 256],
    p: u32,
    crc: u32,
    end: Option<u32>,
}

fn load_blocks(data: &[u8]) -> Vec<BlockInput> {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            match read_item(&mut br, level, syms).unwrap() {
                Item::Block(b) => {
                    let mut l = Vec::new();
                    let mut c = [0u32; 256];
                    mibz2::mtf::mtf(&b, &mut l, &mut c, k).unwrap();
                    blocks.push(BlockInput {
                        l,
                        c,
                        p: b.orig_ptr,
                        crc: b.crc,
                        end: None,
                    });
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(ecrc) => {
                    blocks.last_mut().unwrap().end = Some(ecrc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    blocks
}

fn thread_cpu_ns() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return 0;
    };
    s.split_whitespace()
        .next()
        .and_then(|x| x.parse::<u64>().ok())
        .unwrap_or(0)
}

fn eval_programmes(
    items: &[(Tape, Cursor)],
    k: Kernels,
    reference: Option<&[u8]>,
) -> (usize, u64, Duration, u64) {
    let c0 = thread_cpu_ns();
    let t0 = Instant::now();
    let mut out = Vec::with_capacity(950_000);
    let mut total = 0usize;
    let mut sum = 0u64;
    let mut combined = 0u32;
    for (tape, cur) in items {
        cur.direct(tape, &mut out);
        assert_eq!(crc32(&out, k), tape.crc);
        combined = combined.rotate_left(1) ^ tape.crc;
        if let Some(ec) = tape.end {
            assert_eq!(combined, ec);
            combined = 0;
        }
        if let Some(raw) = reference {
            assert_eq!(&out[..], &raw[total..total + out.len()]);
        }
        total += out.len();
        sum = fold(sum, std::hint::black_box(&out));
    }
    assert_eq!(combined, 0);
    (total, sum, t0.elapsed(), thread_cpu_ns().saturating_sub(c0))
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let bz2_path = &args[1];
    let start_round: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let end_round: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
    let run_header = start_round == 1;

    if run_header {
        test_adversarial_non_bwt();
    }

    let data = std::fs::read(bz2_path).expect("read bz2");
    let k = Kernels::detect();
    let raw = if run_header {
        let r = mibz2::decode(&data).expect("reference decode");
        assert_eq!(r.len(), 209_700_196);
        Some(r)
    } else {
        None
    };
    let blocks = load_blocks(&data);
    assert_eq!(blocks.len(), 431);

    if run_header {
        // Part A: Exact Side-1 Oracle Completeness & Compaction Census across all 431 blocks
        println!("# PART_A_ORACLE_CENSUS");
        println!("h\tmin_len\tblocks\tmissed_eq\tmissed_cover\tflat_arena_B\teq_pool_B\tcover_pool_B\toracle_cover_B\tcover_ratio_vs_eq\toracle_unique_words");
        let mut elim = Side1Elim::new();
        for &(h, min_len) in &[(8u32, 1usize), (8, 8), (16, 1), (16, 8)] {
            let mut tot_missed_eq = 0usize;
            let mut tot_missed_cov = 0usize;
            let mut tot_flat = 0usize;
            let mut tot_eq_b = 0usize;
            let mut tot_cov_b = 0usize;
            let mut tot_ora_cov_b = 0usize;
            let mut tot_unique = 0usize;
            for b in &blocks {
                let (runs, all) = l_to_maximal_runs(&b.l);
                let _ = elim.run(&runs, &all, b.l.len() as u32, b.p, h);
                tot_flat += elim.arena.buf.len() - 256;
                let mut side1_ids = Vec::new();
                let mut cur = elim.next(0, 1);
                while cur != 0 {
                    side1_ids.push(cur);
                    cur = elim.next(cur, 1);
                }
                let (me, mc, eb, cb, ocb, uq) = audit_side1_oracles(&elim, &side1_ids, min_len);
                tot_missed_eq += me;
                tot_missed_cov += mc;
                tot_eq_b += eb;
                tot_cov_b += cb;
                tot_ora_cov_b += ocb;
                tot_unique += uq;
            }
            assert_eq!(tot_missed_eq, 0, "Side-1 Eq missed duplicates!");
            assert_eq!(tot_missed_cov, 0, "Side-1 Cover missed prefixes!");
            println!(
                "{h}\t{min_len}\t{}\t{tot_missed_eq}\t{tot_missed_cov}\t{tot_flat}\t{tot_eq_b}\t{tot_cov_b}\t{tot_ora_cov_b}\t{:.4}\t{tot_unique}",
                blocks.len(),
                tot_cov_b as f64 / tot_eq_b.max(1) as f64
            );
        }
    }

    let build_arm = |arm: &str, h: u32, min_len: usize| -> (Vec<(Tape, Cursor)>, Duration, u64) {
        let c0 = thread_cpu_ns();
        let t0 = Instant::now();
        let mut out = Vec::with_capacity(blocks.len());
        let mut elim_local = Side1Elim::new();
        for b in &blocks {
            let (mut tape, cur) = match arm {
                "Dense-HashMap" => {
                    let lap = DenseLap::from_mtf(&b.l, b.c, b.p as usize);
                    lap.build_island_tape(h, min_len, b.crc)
                }
                "Open-Side1-Eq" => {
                    let (runs, all) = l_to_maximal_runs(&b.l);
                    build_island_from_open(
                        &mut elim_local,
                        &runs,
                        &all,
                        b.l.len(),
                        b.p,
                        h,
                        min_len,
                        b.crc,
                        PoolMode::Side1Eq,
                    )
                }
                "Open-Side1-Cover" => {
                    let (runs, all) = l_to_maximal_runs(&b.l);
                    build_island_from_open(
                        &mut elim_local,
                        &runs,
                        &all,
                        b.l.len(),
                        b.p,
                        h,
                        min_len,
                        b.crc,
                        PoolMode::Side1Cover,
                    )
                }
                "Open-Side1-InlineFirst" => {
                    let (runs, all) = l_to_maximal_runs(&b.l);
                    build_island_from_open(
                        &mut elim_local,
                        &runs,
                        &all,
                        b.l.len(),
                        b.p,
                        h,
                        min_len,
                        b.crc,
                        PoolMode::Side1InlineFirst,
                    )
                }
                _ => unreachable!(),
            };
            tape.end = b.end;
            out.push((tape, cur));
        }
        (out, t0.elapsed(), thread_cpu_ns().saturating_sub(c0))
    };

    let arms = [
        ("Dense-HashMap", 8u32, 8usize),
        ("Open-Side1-Eq", 8, 8),
        ("Open-Side1-Cover", 8, 8),
        ("Open-Side1-InlineFirst", 8, 8),
        ("Open-Side1-Eq", 16, 8),
        ("Open-Side1-Cover", 16, 8),
        ("Open-Side1-InlineFirst", 16, 8),
    ];

    if run_header {
        println!("\n# PART_B_PROGRAMME_SIZES");
        println!("arm\th\tmin_len\tpool_B\tliteral_B\texc_pool_B\tops_cnt\tops_B\tstops_cnt\tstops_B\ttotal_prog_B\tparity_fold");
        for &(name, h, min_len) in &arms {
            let (prog, _dt, _c) = build_arm(name, h, min_len);
            let (tot_b, f_val, _ev_dt, _ec) = eval_programmes(&prog, k, raw.as_deref());
            assert_eq!(tot_b, 209_700_196);
            let pool_b: usize = prog.iter().map(|(t, _)| t.pool.len()).sum();
            let lit_b: usize = prog.iter().map(|(t, _)| t.literal_bytes).sum();
            let exc_b: usize = prog.iter().map(|(t, _)| t.excursion_pool_bytes).sum();
            let ops_c: usize = prog.iter().map(|(t, _)| t.ops.len()).sum();
            let stops_c: usize = prog.iter().map(|(_, c)| c.stops.len()).sum();
            let total_b = pool_b + 4 * ops_c + 8 * stops_c;
            println!(
                "{name}\t{h}\t{min_len}\t{pool_b}\t{lit_b}\t{exc_b}\t{ops_c}\t{}\t{stops_c}\t{}\t{total_b}\t{f_val}",
                4 * ops_c,
                8 * stops_c
            );
        }
        drop(raw);
        println!("\n# PART_C_PAIRED_TIMINGS");
        println!("round\tarm\th\tmin_len\tbuild_cpu_ms\teval_cpu_ms\ttotal_cpu_ms\tbuild_wall_ms\teval_wall_ms\ttotal_wall_ms");
    }

    // Paired shuffled timing rounds (deterministic per-round seed!)
    for r in start_round..=end_round {
        let mut seed: u64 = 2026121207u64.wrapping_add(r as u64 * 0x9E37_79B9_7F4A_7C15);
        let mut order: Vec<usize> = (0..arms.len()).collect();
        for i in (1..order.len()).rev() {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((seed >> 33) as usize) % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let (name, h, min_len) = arms[idx];
            let (prog, b_dt, b_cpu) = build_arm(name, h, min_len);
            let (tot_b, _f_val, e_dt, e_cpu) = eval_programmes(&prog, k, None);
            assert_eq!(tot_b, 209_700_196);
            drop(prog);
            let bc = b_cpu as f64 / 1e6;
            let ec = e_cpu as f64 / 1e6;
            let bw = b_dt.as_secs_f64() * 1000.0;
            let ew = e_dt.as_secs_f64() * 1000.0;
            println!(
                "{r}\t{name}\t{h}\t{min_len}\t{bc:.3}\t{ec:.3}\t{:.3}\t{bw:.3}\t{ew:.3}\t{:.3}",
                bc + ec,
                bw + ew
            );
        }
    }
}
