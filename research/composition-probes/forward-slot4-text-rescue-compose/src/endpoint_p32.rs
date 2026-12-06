#![forbid(unsafe_code)]

//! Direct `PackedWord32` (`[u8; 32]`, byte 31 = length in `1..=31` or `LONG32 = 0xFF`)
//! zero-heap `OverlaidAos6` endpoint induction overlaid directly inside `edges`.
//!
//! Uses the exact proven `AosElim` elimination from `openlf-decoupled-overlaid::endpoint_overlay`,
//! emitting `PackedWord32` directly in place of `inline16 + lens` and padding `spelling` by
//! `+32` zero bytes so inline 32-byte chunk `LONG` copies stay unconditionally in-bounds.

use openlf_decoupled_overlaid::endpoint_overlay::{
    arena_words_aos6, nodes_most, Band, EndpointScratch, Strip, CERTIFIED_WIDTH, INLINE,
};

pub const INLINE32: usize = 32;
pub const MAX_INLINE32_LEN: usize = 31;
pub const LONG32: u8 = u8::MAX;
pub const SPELLING_PAD: usize = 32;

const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const SPIRAL_RULES: usize = 2 * 20 + 1;

const P0: usize = 0;
const N0: usize = 1;
const P1: usize = 2;
const N1: usize = 3;
const WD: usize = 4;
const WR: usize = 5;

#[inline(always)]
pub fn arena_words_p32(ns: usize, min_edges: usize) -> usize {
    arena_words_aos6(ns, min_edges)
}

#[inline(always)]
fn long_slot32(start: u32, end: u32) -> [u8; INLINE32] {
    let mut slot = [0u8; INLINE32];
    slot[0..4].copy_from_slice(&start.to_ne_bytes());
    slot[4..8].copy_from_slice(&end.to_ne_bytes());
    slot[31] = LONG32;
    slot
}

#[inline(always)]
pub fn long_bounds32(slot: &[u8; INLINE32]) -> (usize, usize) {
    let start = u32::from_ne_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_ne_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    (start, end)
}

#[inline(always)]
pub fn long_word32<'a>(slot: &[u8; INLINE32], spelling: &'a [u8]) -> &'a [u8] {
    let (start, end) = long_bounds32(slot);
    &spelling[start..end]
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[inline(always)]
fn begin_words32(cap: usize, words32: &mut Vec<[u8; INLINE32]>) {
    words32.clear();
    let reserve = cap.max(256);
    if words32.capacity() < reserve {
        words32.reserve(reserve - words32.len());
    }
    for b in 0u8..=255 {
        let mut slot = [0u8; INLINE32];
        slot[0] = b;
        slot[31] = 1;
        words32.push(slot);
    }
}

#[inline(always)]
fn spelling_hash32(entry: &[u8; INLINE32], len: u8, bytes: &[u8]) -> u32 {
    if len != LONG32 {
        let a = u64::from_ne_bytes(entry[0..8].try_into().unwrap());
        let b = u64::from_ne_bytes(entry[8..16].try_into().unwrap());
        let c = u64::from_ne_bytes(entry[16..24].try_into().unwrap());
        let d = u64::from_ne_bytes(entry[24..32].try_into().unwrap());
        let mut h = a ^ b.rotate_left(29) ^ c.rotate_left(17) ^ d.rotate_left(43);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (h ^ (h >> 31)) as u32
    } else {
        let mut h = 0x811c_9dc5u32 ^ (bytes.len() as u32);
        let n = bytes.len();
        let samples = [
            bytes[0],
            bytes[1],
            bytes[n / 3],
            bytes[n / 2],
            bytes[(2 * n) / 3],
            bytes[n - 2],
            bytes[n - 1],
        ];
        for b in samples {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h ^ (h >> 16)
    }
}

#[cold]
#[inline(never)]
fn grow(edges: &mut Vec<u32>, need: usize) {
    let target = need.max(edges.len().saturating_mul(2)).max(4096);
    if edges.capacity() < target {
        edges.reserve_exact(target - edges.capacity());
    }
    edges.resize(target, 0);
}

struct AosElim<'a> {
    nodes: &'a mut [[u32; 6]],
    rules: &'a mut [[u32; 4]],
    top: usize,
    len: u32,
}

impl<'a> AosElim<'a> {
    #[inline(always)]
    fn from_arena(arena: &'a mut [u32], most: usize, top: usize, len: u32) -> Self {
        let (node_raw, rule_raw) = arena.split_at_mut(6 * most);
        let (nodes, _) = node_raw.as_chunks_mut::<6>();
        let (rules, _) = rule_raw.as_chunks_mut::<4>();
        AosElim {
            nodes,
            rules,
            top,
            len,
        }
    }

    #[inline(always)]
    fn node(&mut self, w: u32, wd: u32) -> u32 {
        let id = self.len;
        self.len += 1;
        let n = &mut self.nodes[id as usize];
        n[WD] = w;
        n[WR] = wd;
        id
    }

    #[inline(always)]
    fn append0(&mut self, list: &mut (u32, u32), id: u32) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            self.nodes[*tail as usize][N0] = id;
        }
        self.nodes[id as usize][P0] = *tail;
        *tail = id;
    }

    #[inline(always)]
    fn append1(&mut self, list: &mut (u32, u32), id: u32) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            self.nodes[*tail as usize][N1] = id;
        }
        self.nodes[id as usize][P1] = *tail;
        *tail = id;
    }

    fn close0(&mut self, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0usize;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            self.nodes[prev][N0] = head;
            self.nodes[head as usize][P0] = prev as u32;
            prev = tail as usize;
        }
        self.nodes[prev][N0] = 0;
        self.nodes[0][P0] = prev as u32;
    }

    fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0usize;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            self.nodes[prev][N1] = head;
            self.nodes[head as usize][P1] = prev as u32;
            prev = tail as usize;
        }
        self.nodes[prev][N1] = 0;
        self.nodes[0][P1] = prev as u32;
    }

    #[inline(always)]
    fn cut0(&mut self, id: usize) {
        let n_node = self.nodes[id];
        let (p, n) = (n_node[P0], n_node[N0]);
        self.nodes[p as usize][N0] = n;
        self.nodes[n as usize][P0] = p;
    }

    #[inline(always)]
    fn pop_tail0(&mut self, id: usize) {
        let p = self.nodes[id][P0];
        self.nodes[p as usize][N0] = 0;
        self.nodes[0][P0] = p;
    }

    #[inline(always)]
    fn pop_tail1(&mut self, id: usize) {
        let p = self.nodes[id][P1];
        self.nodes[p as usize][N1] = 0;
        self.nodes[0][P1] = p;
    }

    #[inline(always)]
    fn insert0(&mut self, at: u32, id: u32) {
        let at_i = at as usize;
        let id_i = id as usize;
        let n = self.nodes[at_i][N0];
        self.nodes[at_i][N0] = id;
        let nd = &mut self.nodes[id_i];
        nd[P0] = at;
        nd[N0] = n;
        self.nodes[n as usize][P0] = id;
    }

    #[inline(always)]
    fn insert1(&mut self, at: u32, id: u32) {
        let at_i = at as usize;
        let id_i = id as usize;
        let n = self.nodes[at_i][N1];
        self.nodes[at_i][N1] = id;
        let nd = &mut self.nodes[id_i];
        nd[P1] = at;
        nd[N1] = n;
        self.nodes[n as usize][P1] = id;
    }

    #[inline(always)]
    fn len(&self, w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = &self.rules[(w - 257) as usize];
            let tag = r[3];
            if tag >> 28 == 0 {
                tag >> 24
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
        let r = self.rules[(id - 257) as usize];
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
        let id = self.top as u32 + 257;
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
        self.rules[self.top] = rule;
        self.top += 1;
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

    #[inline(never)]
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
        let mut left = *remaining;
        let room = if SPIRALS { SPIRAL_RULES } else { 1 };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.rules.len() {
                break false;
            }
            let sent = self.nodes[0];
            let x = sent[P0];
            let y = sent[P1];
            let xi = x as usize;
            let yi = y as usize;
            let nx = self.nodes[xi];
            let ny = self.nodes[yi];
            let aw = nx[WD];
            let bw = ny[WD];
            if SPIRALS && x != y {
                if aw > bw && ny[P1] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(nx[WR], q);
                    let wd = self.join(head, ny[WR]);
                    self.nodes[yi][WR] = wd;
                    self.nodes[xi][WD] = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && nx[P0] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(ny[WR], q);
                    let wd = self.join(nx[WR], tail);
                    self.nodes[xi][WR] = wd;
                    self.nodes[yi][WD] = bw - q * aw;
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            if x == y {
                self.pop_tail0(xi);
                self.pop_tail1(xi);
                continue;
            }
            let wd = self.join(nx[WR], ny[WR]);
            if aw <= bw {
                self.pop_tail0(xi);
                self.insert0(y, x);
                self.nodes[xi][WR] = wd;
                if aw == bw {
                    self.cut0(yi);
                    self.pop_tail1(yi);
                } else {
                    self.nodes[yi][WD] = bw - w;
                }
            } else {
                self.pop_tail1(yi);
                self.insert1(x, y);
                self.nodes[yi][WR] = wd;
                self.nodes[xi][WD] = aw - w;
            }
        };
        *remaining = left;
        done
    }

    fn assign_bottom(&mut self, rows: u32) {
        let sent = self.nodes[0];
        let mut first = sent[N1] as usize;
        let mut last = sent[P1] as usize;
        let (mut lo, mut hi) = (0u32, rows);
        while first != last {
            let nf = self.nodes[first];
            let nl = self.nodes[last];
            let next = nf[N1] as usize;
            let prev = nl[P1] as usize;
            let wf = nf[WD];
            hi -= nl[WD];
            self.nodes[first][P1] = lo;
            self.nodes[last][P1] = hi;
            lo += wf;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.nodes[first][P1] = lo;
            lo += self.nodes[first][WD];
        }
        assert_eq!(lo, hi);
    }

    #[inline(always)]
    fn pack_word32(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE32], bool) {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let mut slot = [0u8; INLINE32];
            let bytes = self.short_payload(id).to_le_bytes();
            slot[..16].copy_from_slice(&bytes);
            slot[height] = byte;
            slot[31] = (height + 1) as u8;
            (slot, false)
        } else {
            let memoized = self.rules[(id - 257) as usize][3] != u32::MAX;
            let start = spelling.len();
            self.append(id, stack, spelling);
            spelling.push(byte);
            let end = spelling.len();
            let wlen = end - start;
            if wlen <= MAX_INLINE32_LEN {
                let mut slot = [0u8; INLINE32];
                slot[..wlen].copy_from_slice(&spelling[start..end]);
                slot[31] = wlen as u8;
                if memoized {
                    spelling.truncate(start);
                } else {
                    spelling.pop();
                }
                (slot, false)
            } else {
                (long_slot32(start as u32, end as u32), memoized)
            }
        }
    }

    fn append(&mut self, word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let rule = &mut self.rules[(id - 257) as usize];
                let tag = rule[3];
                if tag >> 28 == 0 {
                    let bytes = (u128::from(rule[0])
                        | (u128::from(rule[1]) << 32)
                        | (u128::from(rule[2]) << 64)
                        | (u128::from(tag & 0x00ff_ffff) << 96))
                        .to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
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

struct AosDictionary32<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    words32: &'a mut Vec<[u8; INLINE32]>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl AosDictionary32<'_> {
    #[inline(always)]
    fn code(&mut self, e: &mut AosElim<'_>, handle: u32, byte: u8) -> u32 {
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
        let (entry, memoized) = e.pack_word32(handle, byte, self.stack, self.spelling);
        let len = entry[31];
        if self.contents.is_empty() {
            return self.insert(entry);
        }
        let bytes = if len == LONG32 {
            &self.spelling[start..]
        } else {
            &entry[..usize::from(len)]
        };
        let index = spelling_hash32(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.words32[old][31] == len
            && if len == LONG32 {
                long_word32(&self.words32[old], self.spelling) == bytes
            } else {
                self.words32[old] == entry
            };
        let code = if same {
            if len == LONG32 {
                if memoized {
                    self.spelling.truncate(start);
                } else {
                    self.spelling.pop();
                }
            }
            old as u32
        } else {
            let code = self.insert(entry);
            self.contents[index] = code;
            code
        };
        self.pairs[slot] = key;
        self.pairs[slot + 1] = code;
        code
    }

    #[inline(always)]
    fn insert(&mut self, entry: [u8; INLINE32]) -> u32 {
        let code = self.words32.len() as u32;
        self.words32.push(entry);
        code
    }
}

/// Zero-heap `OverlaidAos6` endpoint induction emitting `PackedWord32` directly
/// and padding `spelling` by `+32` zero bytes for inline 32-byte chunk `LONG` copies.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn induced_aos6_packed32(
    endpoint: &mut EndpointScratch,
    edges: &mut Vec<u32>,
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    words32: &mut Vec<[u8; INLINE32]>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
) -> [usize; 256] {
    let most = nodes_most(ns);
    let nodes_words = 6 * most;
    assert!(edges.len() >= 4 * ns + nodes_words);
    let (hdr, arena) = edges.split_at_mut(4 * ns);
    let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
    let mut e = AosElim::from_arena(arena, most, 0, 0);
    e.node(0, 0);
    let mut widest = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        e.node(s.width, literal(s.byte));
        widest = widest.max(s.width);
    }
    let (mut term0, mut term1) = ((0u32, 0u32), (0u32, 0u32));
    let (mut ord0, mut ord1) = ((0u32, 0u32), (0u32, 0u32));
    let mut x = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if x < s.from {
            widest = widest.max(s.from - x);
            let id = e.node(s.from - x, 0);
            e.append0(&mut ord0, id);
            e.append1(&mut term1, id);
        }
        e.append0(&mut ord0, i as u32 + 1);
        x = s.from + s.width;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = e.node(n - x, 0);
        e.append0(&mut ord0, id);
        e.append1(&mut term1, id);
    }
    x = 0;
    for &i in image_order.iter() {
        let idx = i as usize;
        let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
        if x < s.to {
            widest = widest.max(s.to - x);
            let id = e.node(s.to - x, 0);
            e.append1(&mut ord1, id);
            e.append0(&mut term0, id);
        }
        e.append1(&mut ord1, i + 1);
        x = s.to + s.width;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = e.node(n - x, 0);
        e.append1(&mut ord1, id);
        e.append0(&mut term0, id);
    }
    e.close0(term0, ord0);
    e.close1(term1, ord1);

    let mut remaining = n;
    let spirals = widest > CERTIFIED_WIDTH;
    while !if spirals {
        e.eliminate::<true>(&mut remaining)
    } else {
        e.eliminate::<false>(&mut remaining)
    } {
        let (top, len) = (e.top, e.len);
        let need_rules = if spirals { SPIRAL_RULES } else { 1 };
        grow(edges, 4 * ns + nodes_words + (top + need_rules) * RULE);
        e = AosElim::from_arena(&mut edges[4 * ns..], most, top, len);
    }

    e.assign_bottom(m);
    const PAIR_WORDS: usize = 2 * 1024;
    const CACHE_WORDS: usize = PAIR_WORDS + 4096;
    let (top, len) = (e.top, e.len);
    let live_len = nodes_words + top * RULE;
    let (header, arena) = edges.split_at_mut(4 * ns);
    let (live, tail) = arena.split_at_mut(live_len);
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
    let mut e = AosElim::from_arena(live, most, top, len);
    begin_words32(if n >= 65_536 { 1536 } else { 0 }, words32);
    let mut dictionary = AosDictionary32 {
        pairs,
        contents,
        words32,
        spelling,
        stack: &mut endpoint.stack,
    };
    let mut cursors = [0usize; 256];
    let mut id = e.nodes[0][N0] as usize;
    let mut in_node = 0u32;
    let mut k = 0u32;
    for (a, &thin_a) in thin.iter().enumerate() {
        cursors[a] = bands.len();
        let end = k + thin_a;
        while k < end {
            let nd = e.nodes[id];
            let node_width = nd[WD];
            let node_word = nd[WR];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = nd[P1] + in_node;
            let code = dictionary.code(&mut e, node_word, a as u8);
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = nd[N0] as usize;
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    spelling.resize(spelling.len() + SPELLING_PAD, 0);
    cursors
}
