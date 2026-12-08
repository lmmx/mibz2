#![forbid(unsafe_code)]
#![allow(dead_code, clippy::all)]
//! Faithful safe-Rust Open core (A6a, A6b, A6c_fwd, emit_fwd, emit_fwd_4lane_online)
//! extended with Theorem 1/1B anchor-union retention V = Ret_A and exact hybrid 4-lane emit.

use std::time::Instant;

pub const PROD_LIMIT: u32 = 16;
pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
const TWO_PART_LONG: u8 = 254;
const TWO_PART_INL_BASE: u8 = 128; // 128..=140 => 0..=12 inline tail bytes after orig LONG c0
pub const RULE: usize = 4;
pub const NARROW_NODES: usize = 1 << 16;
pub const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
pub const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

const LAZY_DENSITY: (usize, usize) = (3, 20);
const DENSE: (usize, usize) = (7, 25);
const DENSE_M: u32 = 256_000;
const DENSE_STRIPS: usize = 16_384;

const CHUNK: usize = 512;
const CHUNK_BYTES: usize = 2 * CHUNK;
const NONE_CHUNK: u32 = u32::MAX;
const EPOCH: u32 = 1 << 16;

// Frozen train / held-out split matching #992, #998, #1013
const TRAIN_SPLIT_BLOCKS: usize = 117;

// Stage-1 i9-10900K reference anchors (wikidata x4, 1 worker)
const I9_WALL_1W_MS: f64 = 1306.0;
const I9_GATE_MS: f64 = I9_WALL_1W_MS * 0.03; // 39.18 ms
const I9_CE_BASE_MS: f64 = 1068.0; // 577.7 C + 490.3 E

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };
    fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * 3 / 10) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

fn lazy_counts_admit(records: usize, n: usize) -> bool {
    records * LAZY_DENSITY.1 < n * LAZY_DENSITY.0 && records * 64 >= n
}

pub fn open_cap(records: usize, n: usize, p: u32, forced: bool) -> Option<Cap> {
    if n == 0 || n > 900_000 || p as usize >= n {
        None
    } else if forced || lazy_counts_admit(records, n) {
        Some(Cap::NONE)
    } else if records * 64 >= n && records * DENSE.1 < n * DENSE.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[derive(Clone, Copy)]
pub struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Band(u64);

impl Band {
    #[inline(always)]
    pub fn new(end: u32, dst: u32, code: u32) -> Self {
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    pub fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

pub fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[inline(always)]
pub fn maximal(records: &[u16], mut visit: impl FnMut(u8, u32, u32)) {
    let mut pos = 0;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        visit(c, pos, width);
        pos += width;
    }
}

#[inline(always)]
pub fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

// ---------------------------------------------------------------------------
// Exact production OutQ16 mirror
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Spill {
    next: Vec<u32>,
    ovf: Vec<[u8; CHUNK_BYTES]>,
    cuts: Vec<[u32; 256]>,
}

pub struct Heads {
    heads: [u32; 256],
    in_out: u32,
}

pub struct Queues<'a> {
    out: &'a mut [u8],
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    fill: [u32; 256],
    limit: u32,
    over: bool,
}

impl<'a> Queues<'a> {
    pub fn new(out: &'a mut [u8], spill: &'a mut Spill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Queues {
            in_out: (out.len() / CHUNK_BYTES) as u32,
            out,
            spill,
            chunks: 0,
            heads: [NONE_CHUNK; 256],
            tails: [NONE_CHUNK; 256],
            fill: [CHUNK as u32; 256],
            limit,
            over: false,
        }
    }

    fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    #[inline(always)]
    fn push(&mut self, a: usize, m: u32, w: u32, thin: &[u32; 256]) {
        let f = self.fill[a] as usize;
        let lo = m & (EPOCH - 1);
        let tail = self.tails[a];
        if w <= 16 && f + 16 <= CHUNK && lo + w < EPOCH && tail < self.in_out {
            let at = tail as usize * CHUNK_BYTES + 2 * f;
            let iota: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] = (f as u32) + w;
        } else if w <= 32 && f + 32 <= CHUNK && lo + w < EPOCH && tail < self.in_out {
            let at = tail as usize * CHUNK_BYTES + 2 * f;
            let iota0: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
            let iota1: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(16 + i as u16));
            for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota0) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            for (d, v) in self.out[at + 32..at + 64].chunks_exact_mut(2).zip(iota1) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] = (f as u32) + w;
        } else {
            self.push_slow(a, m, w, thin);
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, a: usize, mut m: u32, w: u32, thin: &[u32; 256]) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            if self.fill[a] as usize == CHUNK {
                self.take_chunk(a);
            }
            let f = self.fill[a] as usize;
            let lo = m & (EPOCH - 1);
            let take = left.min((CHUNK - f) as u32).min(EPOCH - lo);
            let chunk = self.chunk_mut(self.tails[a]);
            for (i, d) in chunk[2 * f..2 * (f + take as usize)]
                .chunks_exact_mut(2)
                .enumerate()
            {
                d.copy_from_slice(&((lo + i as u32) as u16).to_le_bytes());
            }
            self.fill[a] += take;
            m += take;
            left -= take;
            if m % EPOCH == 0 {
                let mut cut = *thin;
                cut[a] += w - left;
                self.spill.cuts.push(cut);
            }
        }
    }

    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out && self.spill.ovf.len() <= (id - self.in_out) as usize {
            self.spill.ovf.push([0; CHUNK_BYTES]);
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE_CHUNK);
        }
        self.spill.next[id as usize] = NONE_CHUNK;
        if self.heads[a] == NONE_CHUNK {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        self.fill[a] = 0;
    }

    fn chunk_mut(&mut self, id: u32) -> &mut [u8] {
        if id < self.in_out {
            let at = id as usize * CHUNK_BYTES;
            &mut self.out[at..at + CHUNK_BYTES]
        } else {
            &mut self.spill.ovf[(id - self.in_out) as usize][..]
        }
    }
}

struct Reader<'a> {
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    id: u32,
    at: usize,
    read: u32,
    epoch: u32,
    cut: u32,
}

impl<'a> Reader<'a> {
    fn new(out: &'a [u8], spill: &'a Spill, heads: &Heads, a: usize) -> Self {
        Reader {
            out,
            spill,
            in_out: heads.in_out,
            a,
            id: heads.heads[a],
            at: 0,
            read: 0,
            epoch: 0,
            cut: spill.cuts.first().map_or(u32::MAX, |c| c[a]),
        }
    }

    #[inline(always)]
    fn wire_xor(
        &mut self,
        edges: &mut [u32],
        dst_start: usize,
        span: usize,
        pack: u32,
        mark: u32,
        predecessor: &mut u32,
    ) {
        if self.at + span <= CHUNK && self.read + span as u32 <= self.cut && self.id < self.in_out {
            let hi = self.epoch << 16;
            let at = self.id as usize * CHUNK_BYTES + 2 * self.at;
            let bytes = &self.out[at..at + 2 * span];
            let mut before = *predecessor;
            for (i, s) in bytes.chunks_exact(2).enumerate() {
                let u = dst_start + i;
                let v = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
                if v == mark {
                    before = u as u32;
                }
                edges[u] ^= pack | v;
                edges[v as usize] ^= u as u32;
            }
            *predecessor = before;
            self.at += span;
            self.read += span as u32;
        } else {
            self.wire_xor_slow(edges, dst_start, span, pack, mark, predecessor);
        }
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn wire_xor_slow(
        &mut self,
        edges: &mut [u32],
        mut dst_start: usize,
        mut left: usize,
        pack: u32,
        mark: u32,
        predecessor: &mut u32,
    ) {
        while left > 0 {
            while self.read == self.cut {
                self.epoch += 1;
                self.cut = self
                    .spill
                    .cuts
                    .get(self.epoch as usize)
                    .map_or(u32::MAX, |c| c[self.a]);
            }
            if self.at == CHUNK {
                self.id = self.spill.next[self.id as usize];
                self.at = 0;
            }
            let take = left
                .min(CHUNK - self.at)
                .min((self.cut - self.read) as usize);
            let chunk: &[u8] = if self.id < self.in_out {
                let at = self.id as usize * CHUNK_BYTES;
                &self.out[at..at + CHUNK_BYTES]
            } else {
                &self.spill.ovf[(self.id - self.in_out) as usize][..]
            };
            let hi = self.epoch << 16;
            for (i, s) in chunk[2 * self.at..2 * (self.at + take)]
                .chunks_exact(2)
                .enumerate()
            {
                let u = dst_start + i;
                let v = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
                if v == mark {
                    *predecessor = u as u32;
                }
                edges[u] ^= pack | v;
                edges[v as usize] ^= u as u32;
            }
            self.at += take;
            self.read += take as u32;
            dst_start += take;
            left -= take;
        }
    }

    #[inline(always)]
    fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let span = dst.len();
        if self.at + span <= CHUNK && self.read + span as u32 <= self.cut && self.id < self.in_out {
            let hi = pack | (self.epoch << 16);
            let at = self.id as usize * CHUNK_BYTES + 2 * self.at;
            for (e, s) in dst
                .iter_mut()
                .zip(self.out[at..at + 2 * span].chunks_exact(2))
            {
                *e = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
            }
            self.at += span;
            self.read += span as u32;
        } else {
            self.wire_slow(dst, pack);
        }
    }

    #[cold]
    #[inline(never)]
    fn wire_slow(&mut self, mut dst: &mut [u32], pack: u32) {
        while !dst.is_empty() {
            while self.read == self.cut {
                self.epoch += 1;
                self.cut = self
                    .spill
                    .cuts
                    .get(self.epoch as usize)
                    .map_or(u32::MAX, |c| c[self.a]);
            }
            if self.at == CHUNK {
                self.id = self.spill.next[self.id as usize];
                self.at = 0;
            }
            let take = dst
                .len()
                .min(CHUNK - self.at)
                .min((self.cut - self.read) as usize);
            let chunk: &[u8] = if self.id < self.in_out {
                let at = self.id as usize * CHUNK_BYTES;
                &self.out[at..at + CHUNK_BYTES]
            } else {
                &self.spill.ovf[(self.id - self.in_out) as usize][..]
            };
            let hi = pack | (self.epoch << 16);
            let (now, rest) = dst.split_at_mut(take);
            for (e, s) in now
                .iter_mut()
                .zip(chunk[2 * self.at..2 * (self.at + take)].chunks_exact(2))
            {
                *e = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
            }
            self.at += take;
            self.read += take as u32;
            dst = rest;
        }
    }
}

// ---------------------------------------------------------------------------
// Exact production Endpoint IET mirror
// ---------------------------------------------------------------------------

pub trait Links {
    const STRIDE: usize;
    const BOTTOM: usize;
    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

pub struct Narrow;
pub struct Wide;

impl Links for Narrow {
    const STRIDE: usize = 4;
    const BOTTOM: usize = 1;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] >> 16
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
}

impl Links for Wide {
    const STRIDE: usize = 6;
    const BOTTOM: usize = 2;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 6 + 2 * side]
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 6 + 2 * side + 1]
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + 2 * side] = to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + 2 * side + 1] = to;
    }
}

struct Elim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

#[cold]
#[inline(never)]
fn grow(a: &mut Vec<u32>, need: usize) {
    a.resize(need.max(2 * a.len()), 0);
}

impl<L: Links> Elim<'_, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }

    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            L::set_next(self.a, *tail, side, id);
        }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }

    #[inline(always)]
    fn rule(&self, w: u32) -> usize {
        self.base + (w - 257) as usize * RULE
    }

    #[inline(always)]
    fn len(&self, w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = self.rule(w);
            let tag = self.a[r + 3];
            if tag >> 28 == 0 {
                tag >> 24
            } else {
                self.a[r + 2]
            }
        }
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = self.rule(id);
        u128::from(self.a[r])
            | (u128::from(self.a[r + 1]) << 32)
            | (u128::from(self.a[r + 2]) << 64)
            | (u128::from(self.a[r + 3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = ((self.top - self.base) / RULE) as u32 + 257;
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left, right) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.len(left) + self.len(right)
        };
        let rule = if len < INLINE as u32 {
            let bytes = self.short_payload(left)
                | (self.short_payload(right) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left, right, len, u32::MAX]
        };
        self.a[self.top..self.top + RULE].copy_from_slice(&rule);
        self.top += RULE;
        (len.min(SATURATED) << ID_BITS) | id
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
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

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
        let mut left = *remaining;
        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word(x), q);
                    let word = self.join(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word(y), q);
                    let word = self.join(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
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
            let word = self.join(self.word(x), self.word(y));
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        };
        *remaining = left;
        done
    }

    fn inline_word(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE], u8) {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let mut bytes = self.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            (bytes, (height + 1) as u8)
        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (long_slot(start, spelling.len() as u32), LONG)
        }
    }

    fn append(&mut self, word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = self.rule(id);
                let tag = self.a[r + 3];
                if tag >> 28 == 0 {
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                let rule = &mut self.a[r..r + RULE];
                if tag == u32::MAX {
                    rule[3] = 0x8000_0000 | dest.len() as u32;
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + rule[2] as usize);
                }
            }
        }
    }
}

struct Dictionary<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl Dictionary<'_> {
    fn code<L: Links>(&mut self, e: &mut Elim<L>, handle: u32, byte: u8) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot] == key {
            return self.pairs[slot + 1];
        }
        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                long_word(&self.inline16[old], self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };
        let code = if same {
            if len == LONG {
                if memoized {
                    self.spelling.truncate(start);
                } else {
                    self.spelling.pop();
                }
            }
            old as u32
        } else {
            let code = self.insert(entry, len);
            self.contents[index] = code;
            code
        };
        self.pairs[slot] = key;
        self.pairs[slot + 1] = code;
        code
    }

    fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline16.push(entry);
        self.lens.push(len);
        code
    }
}

#[inline(always)]
fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
    let (low, high, middle) = if len == LONG {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
    } else {
        let value = u128::from_le_bytes(*entry);
        (value as u64, (value >> 64) as u64, 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

#[inline(always)]
fn inline_hash_bytes(entry: &[u8; INLINE], len: u8) -> usize {
    let low = u64::from_le_bytes([
        entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6], entry[7],
    ]);
    let high = u64::from_le_bytes([
        entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
    ]);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (u64::from(len)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 30)) as usize
}

#[derive(Clone, Copy)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            runs: 0,
        }
    }
}

pub struct Pass<'a> {
    pub queues: Queues<'a>,
    pub edges: &'a mut Vec<u32>,
    pub ns: usize,
    pub cap_strips: usize,
    pub f: First,
}

impl Pass<'_> {
    #[inline(always)]
    pub fn take<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        self.f.runs += 1;
        if width <= limit {
            self.piece::<QUEUE>(c, pos, width, true, p);
            return;
        }
        if p.wrapping_sub(pos) >= width {
            self.piece::<QUEUE>(c, pos, width, false, p);
        } else {
            self.take_marked::<QUEUE>(c, pos, width, p, limit);
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        split(c, pos, width, p, limit, |c, x, w, keep| {
            self.piece::<QUEUE>(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn piece<const QUEUE: bool>(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        let f = &mut self.f;
        if keep {
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
            }
            if QUEUE {
                self.queues.push(a, f.m, w, &f.thin);
            }
            f.thin[a] += w;
            f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    let need = (at + 3)
                        .max(2 * self.edges.len())
                        .max(1024)
                        .min(self.cap_strips.saturating_mul(3));
                    self.edges.reserve_exact(need - self.edges.len());
                    self.edges.resize(need, 0);
                }
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    f.thin[a] + f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            f.thick[a] += 1;
            f.thick_rows[a] += w;
        }
    }
}

#[derive(Default)]
pub struct OpenCore {
    pub stack: Vec<u32>,
    pub spill: Spill,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub lane_bufs: [Vec<u8>; 4],
    pub q_ranks: Vec<u32>,
}

#[inline(always)]
pub fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

// ---------------------------------------------------------------------------
// Consumers: fwd 1-lane, fwd 1-lane 2-part, bidi, online 4-lane, oracle 4-lane
// ---------------------------------------------------------------------------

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
    let mut j = mark;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = (edge >> bits) as usize;
            j = edge & mask;
            let len = lens[code];
            if len != LONG {
                out[at..at + INLINE].copy_from_slice(&inline16[code]);
                at += usize::from(len);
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
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = extra[j as usize] as usize;
            j = edge & mask;
            let len = lens[code];
            if len != LONG {
                out[at..at + INLINE].copy_from_slice(&inline16[code]);
                at += usize::from(len);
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
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd_4lane_online(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let can_tag =
        m >= 256 && extra.is_empty() && (lens.len() - 1) <= ((1u32 << (31 - bits)) - 1) as usize;
    if !can_tag {
        emit_fwd(edges, extra, spelling, inline16, lens, n, mark, bits, out);
        return;
    }
    const K: usize = 16;
    const TAG: u32 = 1u32 << 31;
    let mask = (1u32 << bits) - 1;
    let code_mask = (1u32 << (31 - bits)) - 1;

    let mut anchors = [0u32; K];
    anchors[0] = mark;
    let step = (m / K).max(1);
    let mut count = 1usize;
    let mut cand = (mark as usize + step) % m;
    while count < K {
        if !anchors[..count].contains(&(cand as u32)) {
            anchors[count] = cand as u32;
            count += 1;
        }
        cand = (cand + step + 1) % m;
    }
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    let find_anchor = |v: u32| -> usize {
        for (i, &a) in anchors.iter().enumerate() {
            if a == v {
                return i;
            }
        }
        unreachable!("tagged vertex not in anchors")
    };

    let init_cap = (n / 2).max(4096) + INLINE;
    for lb in lane_bufs.iter_mut() {
        if lb.len() < init_cap {
            lb.resize(init_cap, 0);
        }
    }

    let mut seg_meta = [(0usize, 0usize, 0usize, 0usize); K];
    let mut next_anchor = 0usize;
    let mut lane_active = [false; 4];
    let mut lane_anc = [0usize; 4];
    let mut lane_e = [0u32; 4];
    let mut lane_start = [0usize; 4];
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;

    for l in 0..4 {
        lane_active[l] = true;
        lane_anc[l] = next_anchor;
        lane_e[l] = edges[anchors[next_anchor] as usize];
        lane_start[l] = 0;
        lane_at[l] = 0;
        next_anchor += 1;
        active_cnt += 1;
    }

    #[inline(always)]
    fn write_word(
        c: usize,
        buf: &mut Vec<u8>,
        at: &mut usize,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
    ) {
        let len = lens[c];
        if len != LONG {
            if *at + INLINE > buf.len() {
                buf.resize(*at + INLINE + 16384, 0);
            }
            buf[*at..*at + INLINE].copy_from_slice(&inline16[c]);
            *at += usize::from(len);
        } else {
            let w = long_word(&inline16[c], spelling);
            if *at + w.len() + INLINE > buf.len() {
                buf.resize(*at + w.len() + INLINE + 16384, 0);
            }
            buf[*at..*at + w.len()].copy_from_slice(w);
            *at += w.len();
        }
    }

    while active_cnt > 0 {
        if active_cnt == 4 {
            let (mut e0, mut e1, mut e2, mut e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
            let (mut a0, mut a1, mut a2, mut a3) = (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
            let (b0, rest) = lane_bufs.split_at_mut(1);
            let (b1, rest) = rest.split_at_mut(1);
            let (b2, b3) = rest.split_at_mut(1);
            let (buf0, buf1, buf2, buf3) = (&mut b0[0], &mut b1[0], &mut b2[0], &mut b3[0]);
            loop {
                let c0 = ((e0 >> bits) & code_mask) as usize;
                let c1 = ((e1 >> bits) & code_mask) as usize;
                let c2 = ((e2 >> bits) & code_mask) as usize;
                let c3 = ((e3 >> bits) & code_mask) as usize;
                let v0 = e0 & mask;
                let v1 = e1 & mask;
                let v2 = e2 & mask;
                let v3 = e3 & mask;

                e0 = edges[v0 as usize];
                e1 = edges[v1 as usize];
                e2 = edges[v2 as usize];
                e3 = edges[v3 as usize];

                write_word(c0, buf0, &mut a0, inline16, lens, spelling);
                write_word(c1, buf1, &mut a1, inline16, lens, spelling);
                write_word(c2, buf2, &mut a2, inline16, lens, spelling);
                write_word(c3, buf3, &mut a3, inline16, lens, spelling);

                if ((e0 | e1 | e2 | e3) as i32) < 0 {
                    lane_e = [e0, e1, e2, e3];
                    lane_at = [a0, a1, a2, a3];
                    let vs = [v0, v1, v2, v3];
                    for l in 0..4 {
                        if (lane_e[l] as i32) < 0 {
                            let ai = lane_anc[l];
                            let end_anc = find_anchor(vs[l]);
                            seg_meta[ai] = (l, lane_start[l], lane_at[l] - lane_start[l], end_anc);
                            if next_anchor < K {
                                lane_anc[l] = next_anchor;
                                lane_e[l] = edges[anchors[next_anchor] as usize];
                                lane_start[l] = lane_at[l];
                                next_anchor += 1;
                            } else {
                                lane_active[l] = false;
                                active_cnt -= 1;
                            }
                        }
                    }
                    break;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] {
                    continue;
                }
                let mut e = lane_e[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = ((e >> bits) & code_mask) as usize;
                    let v = e & mask;
                    e = edges[v as usize];
                    write_word(c, buf, &mut a, inline16, lens, spelling);
                    if (e as i32) < 0 {
                        let ai = lane_anc[l];
                        let end_anc = find_anchor(v);
                        seg_meta[ai] = (l, lane_start[l], a - lane_start[l], end_anc);
                        lane_at[l] = a;
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                }
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    out.resize(n, 0);
    let mut pos = 0usize;
    let mut cur = 0usize;
    for _ in 0..K {
        let (l, start, len, nxt) = seg_meta[cur];
        let take = len.min(n - pos);
        out[pos..pos + take].copy_from_slice(&lane_bufs[l][start..start + take]);
        pos += take;
        cur = nxt;
        if cur == 0 || pos >= n {
            break;
        }
    }
    out.truncate(pos.min(n));
    repeat(n, out);
}

impl OpenCore {
    pub fn nodes_most(ns: usize) -> usize {
        3 * ns + 3
    }

    pub fn induced_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let (hdr, arena) = self.edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let mut remaining = n;
        let spirals = widest > CERTIFIED_WIDTH;
        while !if spirals {
            e.eliminate::<true>(&mut remaining)
        } else {
            e.eliminate::<false>(&mut remaining)
        } {
            let (base, top, nodes) = (e.base, e.top, e.nodes);
            grow(&mut self.edges, 4 * ns + top + RULE);
            e = Elim {
                a: &mut self.edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        assert!(e.nodes as usize <= most);
        e.assign_bottom(m);
        const PAIR_WORDS: usize = 2 * 1024;
        const CACHE_WORDS: usize = PAIR_WORDS + 4096;
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let (header, arena) = self.edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(top);
        let cache = if header.len() >= CACHE_WORDS {
            header
        } else {
            tail
        };
        let (pairs, contents) = if cache.len() >= CACHE_WORDS {
            cache[..CACHE_WORDS].fill(0);
            cache[..CACHE_WORDS].split_at_mut(PAIR_WORDS)
        } else {
            (&mut [][..], &mut [][..])
        };
        let mut e = Elim::<L> {
            a: live,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
        begin_inline(
            if n >= 65_536 { 1536 } else { 0 },
            &mut self.inline16,
            &mut self.lens,
        );
        let mut dictionary = Dictionary {
            pairs,
            contents,
            inline16: &mut self.inline16,
            lens: &mut self.lens,
            spelling: &mut self.spelling,
            stack: &mut self.stack,
        };

        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                let dst = e.bottom(id) + in_node;
                let code = dictionary.code(&mut e, node_word, a as u8);
                self.bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }

    /// Standard production A6a (with outq) + A6b (IET elimination).
    pub fn run_a6a_a6b_outq(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (u64, u64, First, Heads, [usize; 256]) {
        let t0 = Instant::now();
        out.resize(n as usize + INLINE, 0);
        let mut pass = Pass {
            queues: Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            pass.take::<true>(c, pos, width, p, limit);
        });
        let ns = pass.ns;
        let (f, heads) = (pass.f, pass.queues.heads());
        let t1 = Instant::now();
        let cursors = self.finish_a6b(ns, n, &f);
        let t2 = Instant::now();
        (
            t1.duration_since(t0).as_nanos() as u64,
            t2.duration_since(t1).as_nanos() as u64,
            f,
            heads,
            cursors,
        )
    }

    /// Production A6a (with outq) that also appends compact thin_runs ((byte<<8)|w) + A6b.
    pub fn run_a6a_a6b_outq_thin(
        &mut self,
        thin_runs: &mut Vec<u16>,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (u64, u64, First, Heads, [usize; 256]) {
        let t0 = Instant::now();
        out.resize(n as usize + INLINE, 0);
        thin_runs.clear();
        let mut pass = Pass {
            queues: Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            pass.f.runs += 1;
            if width <= limit {
                thin_runs.push((u16::from(c) << 8) | (width as u16));
                pass.piece::<true>(c, pos, width, true, p);
            } else if p.wrapping_sub(pos) >= width {
                pass.piece::<true>(c, pos, width, false, p);
            } else {
                split(c, pos, width, p, limit, |byte, x, w, keep| {
                    if keep {
                        thin_runs.push((u16::from(byte) << 8) | (w as u16));
                    }
                    pass.piece::<true>(byte, x, w, keep, p);
                });
            }
        });
        let ns = pass.ns;
        let (f, heads) = (pass.f, pass.queues.heads());
        let t1 = Instant::now();
        let cursors = self.finish_a6b(ns, n, &f);
        let t2 = Instant::now();
        (
            t1.duration_since(t0).as_nanos() as u64,
            t2.duration_since(t1).as_nanos() as u64,
            f,
            heads,
            cursors,
        )
    }

    /// Decode chunked outq sequentially bucket-by-bucket into flat q_ranks[0..m].
    pub fn decode_outq_to_flat_q(
        &mut self,
        m: usize,
        heads: &Heads,
        thin: &[u32; 256],
        out: &[u8],
    ) {
        if self.q_ranks.len() < m {
            self.q_ranks.resize(m, 0);
        }
        let mut k = 0usize;
        for a in 0..256 {
            let cnt = thin[a] as usize;
            if cnt == 0 {
                continue;
            }
            let mut reader = Reader::new(out, &self.spill, heads, a);
            reader.wire(&mut self.q_ranks[k..k + cnt], 0);
            k += cnt;
        }
        debug_assert_eq!(k, m);
    }

    /// Flat-Q A6a (builds flat q_ranks[0..m] directly without chunked outq) + A6b.
    pub fn run_a6a_flat_q_a6b(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
    ) -> (u64, u64, First, [u32; 256], [usize; 256]) {
        let t0 = Instant::now();
        let mut f = First::default();
        let mut ns = 0usize;
        // Pass 1a: exact counts + mark
        maximal(records, |c, pos, width| {
            f.runs += 1;
            split(c, pos, width, p, limit, |byte, x, w, keep| {
                let a = usize::from(byte);
                if keep {
                    if p.wrapping_sub(x) < w {
                        f.mark = f.m + (p - x);
                    }
                    f.m += w;
                    f.thin[a] += w;
                } else {
                    ns += 1;
                    f.thick[a] += 1;
                    f.thick_rows[a] += w;
                }
            });
        });
        let q_starts = starts(f.thin);
        let mut wq = q_starts;
        if self.q_ranks.len() < f.m as usize {
            self.q_ranks.resize(f.m as usize, 0);
        }
        let need_strips = 3 * ns;
        if self.edges.len() < need_strips {
            self.edges.resize(need_strips, 0);
        }
        // Pass 1b: scatter q_ranks[0..m] + write thick strips
        let mut j = 0u32;
        let mut si = 0usize;
        let mut thick_seen = [0u32; 256];
        let mut thin_seen = [0u32; 256];
        maximal(records, |c, pos, width| {
            split(c, pos, width, p, limit, |byte, x, w, keep| {
                let a = usize::from(byte);
                if keep {
                    let dst = wq[a] as usize;
                    let q = &mut self.q_ranks[dst..dst + w as usize];
                    let mut val = j;
                    for slot in q.iter_mut() {
                        *slot = val;
                        val += 1;
                    }
                    wq[a] += w;
                    thin_seen[a] += w;
                    j += w;
                } else {
                    let off = thin_seen[a] + thick_seen[a];
                    self.edges[3 * si] = x;
                    self.edges[3 * si + 1] = off;
                    self.edges[3 * si + 2] = (w << 8) | u32::from(byte);
                    si += 1;
                    thick_seen[a] += w;
                }
            });
        });
        debug_assert_eq!(j, f.m);
        debug_assert_eq!(si, ns);
        let t1 = Instant::now();
        let cursors = self.finish_a6b(ns, n, &f);
        let t2 = Instant::now();
        (
            t1.duration_since(t0).as_nanos() as u64,
            t2.duration_since(t1).as_nanos() as u64,
            f,
            q_starts,
            cursors,
        )
    }

    fn finish_a6b(&mut self, ns: usize, n: u32, f: &First) -> [usize; 256] {
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let most = Self::nodes_most(ns);
        let wide_links = most > NARROW_NODES;
        let stride = if wide_links {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        let need = (4 * ns + (stride + RULE) * most).max(f.m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
        let image_order = &mut rest_edges[..ns];
        for i in 0..ns {
            let sw = &mut strips_raw[3 * i..3 * i + 3];
            let byte = (sw[2] & 0xFF) as u8;
            let a = usize::from(byte);
            sw[1] += first[a];
            image_order[write[a] as usize] = i as u32;
            write[a] += 1;
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        if wide_links {
            self.induced_with::<Wide>(ns, n, f.m, &f.thin)
        } else {
            self.induced_with::<Narrow>(ns, n, f.m, &f.thin)
        }
    }

    pub fn wire_forward_outq(
        &mut self,
        m: usize,
        heads: &Heads,
        cursors: &[usize; 256],
        out: &[u8],
    ) -> (u32, bool) {
        let bits = (u32::BITS - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m {
            self.edges.resize(m, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m, 0);
        }
        let mut k = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            let mut queue = Reader::new(out, &self.spill, heads, a);
            for &b in &self.bands[cursors[a]..end] {
                let bend = b.end();
                let span = (bend - k) as usize;
                let dst = b.dst() as usize;
                let bcode = b.code();
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    self.extra[dst..dst + span].fill(bcode);
                }
                queue.wire(&mut self.edges[dst..dst + span], pack);
                k = bend;
            }
        }
        (bits, wide)
    }

    pub fn wire_forward_flat_q(&mut self, m: usize, cursors: &[usize; 256]) -> (u32, bool) {
        let bits = (u32::BITS - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m {
            self.edges.resize(m, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m, 0);
        }
        let mut k = 0usize;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            for &b in &self.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let dst = b.dst() as usize;
                let bcode = b.code();
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    self.extra[dst..dst + span].fill(bcode);
                }
                let q = &self.q_ranks[k..bend];
                let e = &mut self.edges[dst..dst + span];
                for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
                    *dst_e = pack | src_j;
                }
                k = bend;
            }
        }
        (bits, wide)
    }

    /// Theorem 1 exact `OpenCells` construction on `V = Ret_A = {width <= limit} U [a_lo, a_hi) U {p}`.
    ///
    /// Because maximal runs are visited in strictly increasing row order and every row in
    /// `[a_lo, a_hi)` is retained (`keep = true`), `[a_lo, a_hi)` maps to the single contiguous
    /// open-row range `[a_open_lo, a_open_lo + (a_hi - a_lo))` with constant offset `a_open_lo`.
    /// Also records maximal L-runs `(run_pos, run_lf, run_byte)` during the exact same pass when
    /// `capture_runs` is `Some(...)`, avoiding a second scan of `records`.
    #[allow(clippy::too_many_arguments)]
    pub fn run_a6a_a6b_with_anchor(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        a_lo: u32,
        a_hi: u32,
        out: &mut Vec<u8>,
        mut capture_runs: Option<(&mut Vec<u32>, &mut Vec<u32>, &mut Vec<u8>)>,
    ) -> (u64, u64, First, Heads, [usize; 256], u32) {
        let t0 = Instant::now();
        out.resize(n as usize + INLINE, 0);
        if let Some((rp, rl, rb)) = capture_runs.as_mut() {
            rp.clear();
            rl.clear();
            rb.clear();
        }
        let mut pass = Pass {
            queues: Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };
        let mut a_open_lo = u32::MAX;
        let has_a = a_lo < a_hi;

        maximal(records, |c, pos, width| {
            if let Some((rp, rl, rb)) = capture_runs.as_mut() {
                let ci = usize::from(c);
                let lf_off = pass.f.thin[ci] + pass.f.thick_rows[ci];
                rp.push(pos);
                rl.push(lf_off);
                rb.push(c);
            }
            pass.f.runs += 1;
            let end = pos + width;
            if width <= limit {
                if has_a && pos <= a_lo && a_lo < end {
                    a_open_lo = pass.f.m + (a_lo - pos);
                }
                pass.piece::<true>(c, pos, width, true, p);
                return;
            }
            let hits_a = has_a && pos < a_hi && end > a_lo;
            let hits_p = p.wrapping_sub(pos) < width;
            if !hits_a && !hits_p {
                pass.piece::<true>(c, pos, width, false, p);
                return;
            }
            // Cold split path: at most 5 ordered sub-intervals in [pos, end).
            let mut cuts = [pos, end, 0, 0, 0, 0];
            let mut ncuts = 2usize;
            if hits_a {
                if a_lo > pos && a_lo < end {
                    cuts[ncuts] = a_lo;
                    ncuts += 1;
                }
                if a_hi > pos && a_hi < end {
                    cuts[ncuts] = a_hi;
                    ncuts += 1;
                }
            }
            if hits_p {
                if p > pos && p < end {
                    cuts[ncuts] = p;
                    ncuts += 1;
                }
                if p + 1 > pos && p + 1 < end {
                    cuts[ncuts] = p + 1;
                    ncuts += 1;
                }
            }
            cuts[..ncuts].sort_unstable();
            for w_idx in 0..ncuts - 1 {
                let s = cuts[w_idx];
                let e = cuts[w_idx + 1];
                if s >= e {
                    continue;
                }
                let in_a = has_a && s >= a_lo && e <= a_hi;
                let is_p = s == p && e == p + 1;
                let keep = in_a || is_p;
                if has_a && s == a_lo {
                    a_open_lo = pass.f.m;
                }
                pass.piece::<true>(c, s, e - s, keep, p);
            }
        });
        if has_a {
            debug_assert!(a_open_lo != u32::MAX, "a_lo not visited in maximal runs");
        } else {
            a_open_lo = 0;
        }
        let ns = pass.ns;
        let (f, heads) = (pass.f, pass.queues.heads());
        // Finalize run_lf from per-byte offsets to absolute F-bucket positions.
        if let Some((_, rl, rb)) = capture_runs.as_mut() {
            let mut counts = [0u32; 256];
            for ci in 0..256 {
                counts[ci] = f.thin[ci] + f.thick_rows[ci];
            }
            let st = starts(counts);
            for (lf, &b) in rl.iter_mut().zip(rb.iter()) {
                *lf += st[usize::from(b)];
            }
        }
        let t1 = Instant::now();
        let cursors = self.finish_a6b(ns, n, &f);
        let t2 = Instant::now();
        (
            t1.duration_since(t0).as_nanos() as u64,
            t2.duration_since(t1).as_nanos() as u64,
            f,
            heads,
            cursors,
            a_open_lo,
        )
    }

    /// Append a new word to the `OpenCore` dictionary (`inline16`/`lens`/`spelling`), returning
    /// its `code` index.
    #[inline(always)]
    pub fn push_word(&mut self, word: &[u8]) -> u32 {
        let code = self.lens.len() as u32;
        if word.len() <= INLINE {
            let mut slot = [0u8; INLINE];
            slot[..word.len()].copy_from_slice(word);
            self.inline16.push(slot);
            self.lens.push(word.len() as u8);
        } else {
            let start = self.spelling.len() as u32;
            self.spelling.extend_from_slice(word);
            let end = self.spelling.len() as u32;
            self.inline16.push(long_slot(start, end));
            self.lens.push(LONG);
        }
        code
    }

    /// Persistent representation size (bytes) of the constructed open/hybrid table.
    pub fn persistent_bytes(&self, m: usize) -> usize {
        m * 4
            + self.extra.len() * 4
            + self.inline16.len() * INLINE
            + self.lens.len()
            + self.spelling.len()
    }
}

/// Exact 1-lane hybrid walk with step + shortcut-hit instrumentation (Theorem 1).
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd_hybrid_counted(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    shortcut_code_start: u32,
    out: &mut Vec<u8>,
) -> (u64, u64, u64) {
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark;
    let mut at = 0usize;
    let mut total_steps = 0u64;
    let mut short_steps = 0u64;
    let mut short_bytes = 0u64;
    out.resize(n + INLINE, 0);
    while at < n {
        let e = edges[j as usize];
        let code = if wide { extra[j as usize] } else { e >> bits };
        let c = code as usize;
        let len = lens[c];
        let wlen = if len != LONG {
            if at + INLINE > out.len() {
                out.resize(at + INLINE + 4096, 0);
            }
            out[at..at + INLINE].copy_from_slice(&inline16[c]);
            usize::from(len)
        } else {
            let w = long_word(&inline16[c], spelling);
            let need = at + w.len() + INLINE;
            if need > out.len() {
                out.resize(need, 0);
            }
            out[at..at + w.len()].copy_from_slice(w);
            w.len()
        };
        let emitted = wlen.min(n - at);
        total_steps += 1;
        if code >= shortcut_code_start {
            short_steps += 1;
            short_bytes += emitted as u64;
        }
        at += wlen;
        j = e & mask;
        if j == mark && at < n {
            // Exact periodic cycle shorter than n: repeat!
            out.truncate(at);
            repeat(n, out);
            return (total_steps, short_steps, short_bytes);
        }
    }
    out.truncate(n);
    (total_steps, short_steps, short_bytes)
}

/// Theorem 1B exact 4-lane forward emission on hybrid `V = Ret_A`, sampling all `K = 16` anchors
/// strictly inside `A_open = [a_open_lo, a_open_lo + m_a)` so every anchor lies on the unique
/// reduced cycle of `pi_H` on single-cycle blocks.
///
/// Automatically handles `mark` outside `A_open` via a short exact prefix walk (`mark -> a0 in A`),
/// bounds steps and bytes, clears all bit-31 tags cleanly, and falls back to exact 1-lane
/// `emit_fwd_hybrid_counted` on wide/tiny/multi-cycle/short-period/malformed blocks.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd_4lane_hybrid(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    a_open_lo: u32,
    m_a: u32,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
) -> bool {
    const K: usize = 16;
    const TAG: u32 = 1u32 << 31;
    let m = edges.len();
    let can_tag = m >= 256
        && m_a >= K as u32
        && extra.is_empty()
        && !lens.is_empty()
        && (lens.len() - 1) <= ((1u32 << (31 - bits)) - 1) as usize;
    if !can_tag {
        emit_fwd_hybrid_counted(
            edges,
            extra,
            spelling,
            inline16,
            lens,
            n,
            mark,
            bits,
            u32::MAX,
            out,
        );
        return false;
    }

    let mask = (1u32 << bits) - 1;
    let code_mask = (1u32 << (31 - bits)) - 1;
    let a_open_hi = a_open_lo + m_a;

    // 1. Walk short exact prefix from `mark` until first entry `a0` in `A_open` (0 steps if mark in A).
    let mut prefix: Vec<u8> = Vec::new();
    let mut a0 = mark;
    let mut pre_steps = 0usize;
    while a0 < a_open_lo || a0 >= a_open_hi {
        let e = edges[a0 as usize];
        let c = ((e >> bits) & code_mask) as usize;
        let len = lens[c];
        if len != LONG {
            prefix.extend_from_slice(&inline16[c][..usize::from(len)]);
        } else {
            prefix.extend_from_slice(long_word(&inline16[c], spelling));
        }
        pre_steps += 1;
        a0 = e & mask;
        if prefix.len() >= n {
            out.clear();
            out.extend_from_slice(&prefix[..n]);
            return true;
        }
        if a0 == mark || pre_steps > m {
            // `mark`'s cycle never enters A (multi-cycle / periodic block): exact 1-lane emit.
            emit_fwd_hybrid_counted(
                edges,
                extra,
                spelling,
                inline16,
                lens,
                n,
                mark,
                bits,
                u32::MAX,
                out,
            );
            return false;
        }
    }

    // 2. Sample K = 16 distinct anchors strictly inside `A_open = [a_open_lo, a_open_hi)` with anchors[0] = a0.
    let mut anchors = [0u32; K];
    anchors[0] = a0;
    let m_a_us = m_a as usize;
    let rel0 = (a0 - a_open_lo) as usize;
    let step = (m_a_us / K).max(1);
    let mut count = 1usize;
    let mut cand = (rel0 + step) % m_a_us;
    while count < K {
        let v = a_open_lo + cand as u32;
        if !anchors[..count].contains(&v) {
            anchors[count] = v;
            count += 1;
        }
        cand = (cand + 1) % m_a_us;
    }
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    let find_anchor = |v: u32| -> usize {
        for (i, &a) in anchors.iter().enumerate() {
            if a == v {
                return i;
            }
        }
        usize::MAX
    };

    let init_cap = (n / 2).max(4096) + INLINE;
    for lb in lane_bufs.iter_mut() {
        if lb.len() < init_cap {
            lb.resize(init_cap, 0);
        }
    }

    let mut seg_meta = [(0usize, 0usize, 0usize, usize::MAX); K];
    let mut next_anchor = 0usize;
    let mut lane_active = [false; 4];
    let mut lane_anc = [0usize; 4];
    let mut lane_e = [0u32; 4];
    let mut lane_start = [0usize; 4];
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;

    for l in 0..4 {
        lane_active[l] = true;
        lane_anc[l] = next_anchor;
        lane_e[l] = edges[anchors[next_anchor] as usize];
        lane_start[l] = 0;
        lane_at[l] = 0;
        next_anchor += 1;
        active_cnt += 1;
    }

    #[inline(always)]
    fn write_word(
        c: usize,
        buf: &mut Vec<u8>,
        at: &mut usize,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
    ) {
        let len = lens[c];
        if len != LONG {
            if *at + INLINE > buf.len() {
                buf.resize(*at + INLINE + 16384, 0);
            }
            buf[*at..*at + INLINE].copy_from_slice(&inline16[c]);
            *at += usize::from(len);
        } else {
            let w = long_word(&inline16[c], spelling);
            if *at + w.len() + INLINE > buf.len() {
                buf.resize(*at + w.len() + INLINE + 16384, 0);
            }
            buf[*at..*at + w.len()].copy_from_slice(w);
            *at += w.len();
        }
    }

    let max_steps = m + K + 4;
    let max_bytes = n + 65536;
    let mut total_steps = 0usize;
    let mut total_bytes = 0usize;
    let mut aborted = false;

    while active_cnt > 0 && !aborted {
        if active_cnt == 4 {
            let (mut e0, mut e1, mut e2, mut e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
            let (mut a0_at, mut a1_at, mut a2_at, mut a3_at) =
                (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
            let (b0, rest) = lane_bufs.split_at_mut(1);
            let (b1, rest) = rest.split_at_mut(1);
            let (b2, b3) = rest.split_at_mut(1);
            let (buf0, buf1, buf2, buf3) = (&mut b0[0], &mut b1[0], &mut b2[0], &mut b3[0]);
            let base_sum = a0_at + a1_at + a2_at + a3_at;
            loop {
                let c0 = ((e0 >> bits) & code_mask) as usize;
                let c1 = ((e1 >> bits) & code_mask) as usize;
                let c2 = ((e2 >> bits) & code_mask) as usize;
                let c3 = ((e3 >> bits) & code_mask) as usize;
                let v0 = e0 & mask;
                let v1 = e1 & mask;
                let v2 = e2 & mask;
                let v3 = e3 & mask;

                e0 = edges[v0 as usize];
                e1 = edges[v1 as usize];
                e2 = edges[v2 as usize];
                e3 = edges[v3 as usize];

                write_word(c0, buf0, &mut a0_at, inline16, lens, spelling);
                write_word(c1, buf1, &mut a1_at, inline16, lens, spelling);
                write_word(c2, buf2, &mut a2_at, inline16, lens, spelling);
                write_word(c3, buf3, &mut a3_at, inline16, lens, spelling);
                total_steps += 4;

                if ((e0 | e1 | e2 | e3) as i32) < 0 {
                    total_bytes += (a0_at + a1_at + a2_at + a3_at) - base_sum;
                    lane_e = [e0, e1, e2, e3];
                    lane_at = [a0_at, a1_at, a2_at, a3_at];
                    let vs = [v0, v1, v2, v3];
                    for l in 0..4 {
                        if (lane_e[l] as i32) < 0 {
                            let ai = lane_anc[l];
                            let end_anc = find_anchor(vs[l]);
                            if end_anc == usize::MAX {
                                aborted = true;
                                break;
                            }
                            seg_meta[ai] = (l, lane_start[l], lane_at[l] - lane_start[l], end_anc);
                            if next_anchor < K {
                                lane_anc[l] = next_anchor;
                                lane_e[l] = edges[anchors[next_anchor] as usize];
                                lane_start[l] = lane_at[l];
                                next_anchor += 1;
                            } else {
                                lane_active[l] = false;
                                active_cnt -= 1;
                            }
                        }
                    }
                    break;
                }
                if total_steps > max_steps
                    || total_bytes + (a0_at + a1_at + a2_at + a3_at) - base_sum > max_bytes
                {
                    aborted = true;
                    break;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] || aborted {
                    continue;
                }
                let mut e = lane_e[l];
                let mut a = lane_at[l];
                let a_init = a;
                let buf = &mut lane_bufs[l];
                loop {
                    let c = ((e >> bits) & code_mask) as usize;
                    let v = e & mask;
                    e = edges[v as usize];
                    write_word(c, buf, &mut a, inline16, lens, spelling);
                    total_steps += 1;
                    if (e as i32) < 0 {
                        total_bytes += a - a_init;
                        let ai = lane_anc[l];
                        let end_anc = find_anchor(v);
                        if end_anc == usize::MAX {
                            aborted = true;
                            break;
                        }
                        seg_meta[ai] = (l, lane_start[l], a - lane_start[l], end_anc);
                        lane_at[l] = a;
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                    if total_steps > max_steps || total_bytes + (a - a_init) > max_bytes {
                        aborted = true;
                        break;
                    }
                }
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if aborted {
        emit_fwd_hybrid_counted(
            edges,
            extra,
            spelling,
            inline16,
            lens,
            n,
            mark,
            bits,
            u32::MAX,
            out,
        );
        return false;
    }

    // Verify the chain from anchor 0 closes back to 0 and produces exact cycle length >= n (or repeats).
    let mut cycle_len = 0usize;
    let mut cur = 0usize;
    let mut closed = false;
    for _ in 0..K {
        let (_, _, len, nxt) = seg_meta[cur];
        if nxt == usize::MAX {
            break;
        }
        cycle_len += len;
        cur = nxt;
        if cur == 0 {
            closed = true;
            break;
        }
    }
    if !closed || cycle_len == 0 || (prefix.len() + cycle_len < n && !prefix.is_empty()) {
        emit_fwd_hybrid_counted(
            edges,
            extra,
            spelling,
            inline16,
            lens,
            n,
            mark,
            bits,
            u32::MAX,
            out,
        );
        return false;
    }

    out.resize(n, 0);
    let mut pos = 0usize;
    if !prefix.is_empty() {
        let take = prefix.len().min(n);
        out[..take].copy_from_slice(&prefix[..take]);
        pos += take;
    }
    cur = 0;
    for _ in 0..K {
        if pos >= n {
            break;
        }
        let (l, start, len, nxt) = seg_meta[cur];
        let take = len.min(n - pos);
        out[pos..pos + take].copy_from_slice(&lane_bufs[l][start..start + take]);
        pos += take;
        cur = nxt;
        if cur == 0 {
            break;
        }
    }
    if pos < n {
        // Periodic single cycle starting inside A: repeat exact cycle bytes.
        out.truncate(pos);
        repeat(n, out);
    }
    true
}

/// Branchless `flat_c32` word table: every word (short or long) is stored contiguously in
/// `spelling` padded with 32 trailing bytes, indexed by `spans[code] = (len << 24) | start`
/// (with `len <= 32` handled by a single branchless 32-byte fixed copy and `len > 32` by a
/// 32-byte chunk loop, zero `LONG` indirection).
pub struct Flat32Dict {
    pub spans: Vec<u64>, // low 32 bits = start, high 32 bits = len
    pub spelling: Vec<u8>,
}

impl Flat32Dict {
    pub fn from_open(inline16: &[[u8; INLINE]], lens: &[u8], spelling: &[u8]) -> Self {
        let mut spans = Vec::with_capacity(lens.len());
        let mut buf = Vec::with_capacity(spelling.len() + lens.len() * 8 + 64);
        for (c, &l) in lens.iter().enumerate() {
            let start = buf.len() as u64;
            let wlen = if l != LONG {
                let len = usize::from(l);
                buf.extend_from_slice(&inline16[c][..len]);
                len as u64
            } else {
                let w = long_word(&inline16[c], spelling);
                buf.extend_from_slice(w);
                w.len() as u64
            };
            spans.push((wlen << 32) | start);
        }
        buf.resize(buf.len() + 64, 0);
        Self {
            spans,
            spelling: buf,
        }
    }

    pub fn bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }
}

/// Exact 4-lane emitter using `Flat32Dict` (zero `LONG` branch for words <= 32B) to isolate
/// `LONG`-branch misprediction from the `U_1` visit floor.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fwd_4lane_flat32(
    edges: &mut [u32],
    dict: &Flat32Dict,
    n: usize,
    mark: u32,
    bits: u32,
    a_open_lo: u32,
    m_a: u32,
    is_hybrid: bool,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
) -> bool {
    const K: usize = 16;
    const TAG: u32 = 1u32 << 31;
    let m = edges.len();
    if m < 256
        || dict.spans.is_empty()
        || (dict.spans.len() - 1) > ((1u32 << (31 - bits)) - 1) as usize
    {
        return false;
    }
    let mask = (1u32 << bits) - 1;
    let code_mask = (1u32 << (31 - bits)) - 1;

    let mut prefix: Vec<u8> = Vec::new();
    let mut a0 = mark;
    let mut anchors = [0u32; K];

    if is_hybrid {
        if m_a < K as u32 {
            return false;
        }
        let a_open_hi = a_open_lo + m_a;
        let mut pre_steps = 0usize;
        while a0 < a_open_lo || a0 >= a_open_hi {
            let e = edges[a0 as usize];
            let c = ((e >> bits) & code_mask) as usize;
            let sp = dict.spans[c];
            let st = (sp & 0xFFFF_FFFF) as usize;
            let len = (sp >> 32) as usize;
            prefix.extend_from_slice(&dict.spelling[st..st + len]);
            pre_steps += 1;
            a0 = e & mask;
            if prefix.len() >= n {
                out.clear();
                out.extend_from_slice(&prefix[..n]);
                return true;
            }
            if a0 == mark || pre_steps > m {
                return false;
            }
        }
        anchors[0] = a0;
        let m_a_us = m_a as usize;
        let rel0 = (a0 - a_open_lo) as usize;
        let step = (m_a_us / K).max(1);
        let mut count = 1usize;
        let mut cand = (rel0 + step) % m_a_us;
        while count < K {
            let v = a_open_lo + cand as u32;
            if !anchors[..count].contains(&v) {
                anchors[count] = v;
                count += 1;
            }
            cand = (cand + 1) % m_a_us;
        }
    } else {
        anchors[0] = mark;
        let step = (m / K).max(1);
        let mut count = 1usize;
        let mut cand = (mark as usize + step) % m;
        while count < K {
            if !anchors[..count].contains(&(cand as u32)) {
                anchors[count] = cand as u32;
                count += 1;
            }
            cand = (cand + step + 1) % m;
        }
    }

    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    let find_anchor = |v: u32| -> usize {
        for (i, &a) in anchors.iter().enumerate() {
            if a == v {
                return i;
            }
        }
        usize::MAX
    };

    let init_cap = (n / 2).max(4096) + 64;
    for lb in lane_bufs.iter_mut() {
        if lb.len() < init_cap {
            lb.resize(init_cap, 0);
        }
    }

    let mut seg_meta = [(0usize, 0usize, 0usize, usize::MAX); K];
    let mut next_anchor = 0usize;
    let mut lane_active = [false; 4];
    let mut lane_anc = [0usize; 4];
    let mut lane_e = [0u32; 4];
    let mut lane_start = [0usize; 4];
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;

    for l in 0..4 {
        lane_active[l] = true;
        lane_anc[l] = next_anchor;
        lane_e[l] = edges[anchors[next_anchor] as usize];
        lane_start[l] = 0;
        lane_at[l] = 0;
        next_anchor += 1;
        active_cnt += 1;
    }

    #[inline(always)]
    fn write_flat32(c: usize, buf: &mut Vec<u8>, at: &mut usize, spans: &[u64], spell: &[u8]) {
        let sp = spans[c];
        let st = (sp & 0xFFFF_FFFF) as usize;
        let len = (sp >> 32) as usize;
        if *at + len + 32 > buf.len() {
            buf.resize(*at + len + 16384 + 32, 0);
        }
        if len <= 32 {
            buf[*at..*at + 32].copy_from_slice(&spell[st..st + 32]);
        } else {
            buf[*at..*at + len].copy_from_slice(&spell[st..st + len]);
        }
        *at += len;
    }

    let spans = &dict.spans;
    let spell = &dict.spelling;

    while active_cnt > 0 {
        if active_cnt == 4 {
            let (mut e0, mut e1, mut e2, mut e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
            let (mut a0_at, mut a1_at, mut a2_at, mut a3_at) =
                (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
            let (b0, rest) = lane_bufs.split_at_mut(1);
            let (b1, rest) = rest.split_at_mut(1);
            let (b2, b3) = rest.split_at_mut(1);
            let (buf0, buf1, buf2, buf3) = (&mut b0[0], &mut b1[0], &mut b2[0], &mut b3[0]);
            loop {
                let c0 = ((e0 >> bits) & code_mask) as usize;
                let c1 = ((e1 >> bits) & code_mask) as usize;
                let c2 = ((e2 >> bits) & code_mask) as usize;
                let c3 = ((e3 >> bits) & code_mask) as usize;
                let v0 = e0 & mask;
                let v1 = e1 & mask;
                let v2 = e2 & mask;
                let v3 = e3 & mask;

                e0 = edges[v0 as usize];
                e1 = edges[v1 as usize];
                e2 = edges[v2 as usize];
                e3 = edges[v3 as usize];

                write_flat32(c0, buf0, &mut a0_at, spans, spell);
                write_flat32(c1, buf1, &mut a1_at, spans, spell);
                write_flat32(c2, buf2, &mut a2_at, spans, spell);
                write_flat32(c3, buf3, &mut a3_at, spans, spell);

                if ((e0 | e1 | e2 | e3) as i32) < 0 {
                    lane_e = [e0, e1, e2, e3];
                    lane_at = [a0_at, a1_at, a2_at, a3_at];
                    let vs = [v0, v1, v2, v3];
                    for l in 0..4 {
                        if (lane_e[l] as i32) < 0 {
                            let ai = lane_anc[l];
                            let end_anc = find_anchor(vs[l]);
                            seg_meta[ai] = (l, lane_start[l], lane_at[l] - lane_start[l], end_anc);
                            if next_anchor < K {
                                lane_anc[l] = next_anchor;
                                lane_e[l] = edges[anchors[next_anchor] as usize];
                                lane_start[l] = lane_at[l];
                                next_anchor += 1;
                            } else {
                                lane_active[l] = false;
                                active_cnt -= 1;
                            }
                        }
                    }
                    break;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] {
                    continue;
                }
                let mut e = lane_e[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = ((e >> bits) & code_mask) as usize;
                    let v = e & mask;
                    e = edges[v as usize];
                    write_flat32(c, buf, &mut a, spans, spell);
                    if (e as i32) < 0 {
                        let ai = lane_anc[l];
                        let end_anc = find_anchor(v);
                        seg_meta[ai] = (l, lane_start[l], a - lane_start[l], end_anc);
                        lane_at[l] = a;
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                }
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    out.resize(n, 0);
    let mut pos = 0usize;
    if !prefix.is_empty() {
        let take = prefix.len().min(n);
        out[..take].copy_from_slice(&prefix[..take]);
        pos += take;
    }
    let mut cur = 0usize;
    for _ in 0..K {
        if pos >= n {
            break;
        }
        let (l, start, len, nxt) = seg_meta[cur];
        let take = len.min(n - pos);
        out[pos..pos + take].copy_from_slice(&lane_bufs[l][start..start + take]);
        pos += take;
        cur = nxt;
        if cur == 0 {
            break;
        }
    }
    if pos < n {
        out.truncate(pos);
        repeat(n, out);
    }
    true
}
