//! CompactFlat (Rescue A): 16-byte-node (`Narrow::STRIDE = 4`) immediate flat elimination
//! into a transient flat tape, followed by post-elimination `LONG`-only compaction &
//! deduplication into stock L2-resident `self.spelling` (`~43.5 KiB` live, 100% stock
//! `long_word` format — zero `lanes.rs` / `emit` changes) and optional 1-probe `u128`
//! short-word deduplication (`SHORT_DEDUP = true`, restoring `inline16` to `~16.5 KiB` L1d).
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::{begin_inline, long_slot, long_word, Band, Counts, Kernel, Strip, INLINE, LONG};
use super::{Links, Narrow, Wide, CERTIFIED_WIDTH, NARROW_NODES};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

const FLAT_SPACE: usize = 1 << 19; // 512 KiB transient elimination scratch
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

static CF_BLOCKS: AtomicUsize = AtomicUsize::new(0);
static CF_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static CF_SUM_STOP: AtomicU64 = AtomicU64::new(0);
static CF_MAX_STOP: AtomicUsize = AtomicUsize::new(0);
static CF_SUM_SPELLING: AtomicU64 = AtomicU64::new(0);
static CF_MAX_SPELLING: AtomicUsize = AtomicUsize::new(0);
static CF_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static CF_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static CF_LONG_BANDS: AtomicU64 = AtomicU64::new(0);
static CF_LONG_HITS: AtomicU64 = AtomicU64::new(0);
static CF_SHORT_BANDS: AtomicU64 = AtomicU64::new(0);
static CF_SHORT_HITS: AtomicU64 = AtomicU64::new(0);

pub fn reset_census() {
    CF_BLOCKS.store(0, Relaxed);
    CF_OVERFLOWS.store(0, Relaxed);
    CF_SUM_STOP.store(0, Relaxed);
    CF_MAX_STOP.store(0, Relaxed);
    CF_SUM_SPELLING.store(0, Relaxed);
    CF_MAX_SPELLING.store(0, Relaxed);
    CF_SUM_CODES.store(0, Relaxed);
    CF_MAX_CODES.store(0, Relaxed);
    CF_LONG_BANDS.store(0, Relaxed);
    CF_LONG_HITS.store(0, Relaxed);
    CF_SHORT_BANDS.store(0, Relaxed);
    CF_SHORT_HITS.store(0, Relaxed);
}

pub fn census_snapshot() -> [u64; 12] {
    [
        CF_BLOCKS.load(Relaxed) as u64,
        CF_OVERFLOWS.load(Relaxed) as u64,
        CF_SUM_STOP.load(Relaxed),
        CF_MAX_STOP.load(Relaxed) as u64,
        CF_SUM_SPELLING.load(Relaxed),
        CF_MAX_SPELLING.load(Relaxed) as u64,
        CF_SUM_CODES.load(Relaxed),
        CF_MAX_CODES.load(Relaxed) as u64,
        CF_LONG_BANDS.load(Relaxed),
        CF_LONG_HITS.load(Relaxed),
        CF_SHORT_BANDS.load(Relaxed),
        CF_SHORT_HITS.load(Relaxed),
    ]
}

#[derive(Default)]
pub(crate) struct CompactFlatScratch {
    tmp: Vec<u8>,
    long_ht: Vec<u32>,
    short_ht: Vec<u32>,
}

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

struct FlatTape<'a> {
    v: &'a mut [u8],
    stop: usize,
    failed: bool,
}

impl<'a> FlatTape<'a> {
    fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < FLAT_SPACE + 32 {
            v.reserve_exact((FLAT_SPACE + 32).saturating_sub(v.capacity()));
            v.resize(FLAT_SPACE + 32, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn fail(&mut self) -> u32 {
        self.failed = true;
        0
    }

    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > FLAT_SPACE {
            return self.fail();
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }
}

struct CompactElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: FlatTape<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<L: Links> CompactElim<'_, L> {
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
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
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

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.tape.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put(base, base);
            if self.tape.failed {
                break 0;
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.tape.put(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(self.word(y), q);
                    let word = self.tape.put(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let word = self.tape.put(self.word(x), self.word(y));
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
        }
        (*remaining, *steps) = (left, taken);
    }
}

#[inline(always)]
fn hash_long(bytes: &[u8], tail: u8) -> usize {
    let n = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(n - 8);
    let mid = part((n >> 1) - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ ((n as u64) << 8 | u64::from(tail)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 2047
}

#[inline(always)]
fn hash_short(val: u128, len: u8) -> usize {
    let lo = val as u64;
    let hi = (val >> 64) as u64;
    let h = lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ u64::from(len).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 4095
}

impl Kernel {
    pub(crate) fn induced_compact_flat<const SHORT_DEDUP: bool, const CENSUS: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<[usize; 256]> {
        let most = Self::nodes_most(ns);
        if most > NARROW_NODES {
            self.induced_compact_flat_with::<Wide, SHORT_DEDUP, CENSUS>(ns, n, thin, stats, most)
        } else {
            self.induced_compact_flat_with::<Narrow, SHORT_DEDUP, CENSUS>(ns, n, thin, stats, most)
        }
    }

    fn induced_compact_flat_with<L: Links, const SHORT_DEDUP: bool, const CENSUS: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<[usize; 256]> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            cflat,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = CompactElim::<L> {
            a: arena,
            tape: FlatTape::create(&mut cflat.tmp),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        if e.tape.failed {
            if CENSUS {
                CF_OVERFLOWS.fetch_add(1, Relaxed);
            }
            return None;
        }
        let stop = e.tape.stop;
        stats.steps = steps;
        stats.rules = 0;
        e.assign_bottom(stats.retained as u32);
        let tmp = &cflat.tmp;

        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 48 * 1024 {
            spelling.reserve_exact(48 * 1024 - spelling.capacity());
        }
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);

        if cflat.long_ht.len() != 2048 {
            cflat.long_ht.resize(2048, 0);
        } else {
            cflat.long_ht.fill(0);
        }
        if SHORT_DEDUP {
            if cflat.short_ht.len() != 4096 {
                cflat.short_ht.resize(4096, 0);
            } else {
                cflat.short_ht.fill(0);
            }
        }

        let mut cursors = [0usize; 256];
        let mut id = L::next(arena, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        let mut long_bands = 0u64;
        let mut long_hits = 0u64;
        let mut short_bands = 0u64;
        let mut short_hits = 0u64;

        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            let byte = a as u8;
            while k < end {
                let o = id as usize * L::STRIDE;
                let node_width = arena[o + L::STRIDE - 2];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = arena[o + L::BOTTOM] + in_node;
                let w = arena[o + L::STRIDE - 1];
                let p = (w & FLAT_MASK) as usize;
                let rn = (w >> 19) as usize;
                let wl = if rn >= FLAT_ESC {
                    u32::from_le_bytes(tmp[p - 4..p].try_into().unwrap()) as usize
                } else {
                    rn
                };
                let code = if wl == 0 {
                    u32::from(byte)
                } else if wl < INLINE {
                    if CENSUS {
                        short_bands += 1;
                    }
                    let len = (wl + 1) as u8;
                    if SHORT_DEDUP {
                        let raw = u128::from_le_bytes(tmp[p..p + INLINE].try_into().unwrap());
                        let mask = (1u128 << (8 * wl)) - 1;
                        let val = (raw & mask) | (u128::from(byte) << (8 * wl));
                        let entry = val.to_le_bytes();
                        let h = hash_short(val, len);
                        let old = cflat.short_ht[h] as usize;
                        if old != 0 && lens[old] == len && inline16[old] == entry {
                            if CENSUS {
                                short_hits += 1;
                            }
                            old as u32
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(entry);
                            lens.push(len);
                            cflat.short_ht[h] = c;
                            c
                        }
                    } else {
                        let mut entry: [u8; INLINE] = tmp[p..p + INLINE].try_into().unwrap();
                        entry[wl] = byte;
                        let c = lens.len() as u32;
                        inline16.push(entry);
                        lens.push(len);
                        c
                    }
                } else {
                    if CENSUS {
                        long_bands += 1;
                    }
                    let raw = &tmp[p..p + wl];
                    let h = hash_long(raw, byte);
                    let old = cflat.long_ht[h] as usize;
                    let mut hit = 0u32;
                    if old != 0 {
                        let prev = long_word(&inline16[old], spelling);
                        if prev.len() == wl + 1 && prev[wl] == byte && &prev[..wl] == raw {
                            hit = old as u32;
                        }
                    }
                    if hit != 0 {
                        if CENSUS {
                            long_hits += 1;
                        }
                        hit
                    } else {
                        let start = spelling.len() as u32;
                        spelling.extend_from_slice(raw);
                        spelling.push(byte);
                        let end_off = spelling.len() as u32;
                        let c = lens.len() as u32;
                        inline16.push(long_slot(start, end_off));
                        lens.push(LONG);
                        cflat.long_ht[h] = c;
                        c
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(arena, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        if CENSUS {
            CF_BLOCKS.fetch_add(1, Relaxed);
            CF_SUM_STOP.fetch_add(stop as u64, Relaxed);
            CF_MAX_STOP.fetch_max(stop, Relaxed);
            CF_SUM_SPELLING.fetch_add(spelling.len() as u64, Relaxed);
            CF_MAX_SPELLING.fetch_max(spelling.len(), Relaxed);
            CF_SUM_CODES.fetch_add(lens.len() as u64, Relaxed);
            CF_MAX_CODES.fetch_max(lens.len(), Relaxed);
            CF_LONG_BANDS.fetch_add(long_bands, Relaxed);
            CF_LONG_HITS.fetch_add(long_hits, Relaxed);
            CF_SHORT_BANDS.fetch_add(short_bands, Relaxed);
            CF_SHORT_HITS.fetch_add(short_hits, Relaxed);
        }

        Some(cursors)
    }
}
