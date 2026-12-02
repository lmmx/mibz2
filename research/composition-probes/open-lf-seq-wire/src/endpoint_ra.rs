#![forbid(unsafe_code)]

//! Right-aligned endpoint interval-exchange elimination for `OpenLF`.
//!
//! Produces identical `Band` maps (`end`, `dst`, `code`) to `mibz2::open::endpoint`,
//! except short dictionary words (`1..=16` bytes) are stored **right-aligned** in
//! `inline_ra[code][16 - len .. 16]` in normal forward text order, enabling a single
//! fixed 16-byte copy `slab[o - 16 .. o].copy_from_slice(&inline_ra[code])` inside
//! `lanes_lf::walk` with zero per-byte reversal.
//!
//! Provides two exact implementations sharing the same contract:
//! - `induced_packed`: packed links (`Narrow`/`Wide`) overlaid inside `edges` (0 B extra scratch,
//!   directly matching shipped `src/open/endpoint.rs` for pure `A1`/`A2` isolation).
//! - `induced_soa`: unpacked `u16` SoA links + separate `width`/`word`/`rules` vectors sized
//!   strictly to `nodes_most(ns)` (falling back to `induced_packed` when `Wide`), with dead
//!   per-band stats removed (`A3`/`A4`).

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
pub const CERTIFIED_WIDTH: u32 = 32_768;

const NARROW_NODES: usize = 1 << 16;
const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const SPIRAL_RULES: usize = 2 * 20 + 1;

#[derive(Clone, Copy)]
pub struct Strip {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
}

impl Strip {
    #[inline(always)]
    pub fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

/// Absolute source end and destination start each fit in 20 bits (n <= 900,000).
/// The high 24 bits hold the dictionary code.
#[derive(Clone, Copy)]
pub struct Band(u64);

impl Band {
    #[inline(always)]
    pub fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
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
    let mut slot = [0u8; INLINE];
    slot[0..4].copy_from_slice(&start.to_ne_bytes());
    slot[4..8].copy_from_slice(&end.to_ne_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_ne_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_ne_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[inline(always)]
pub fn begin_inline_ra(cap: usize, inline_ra: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline_ra.clear();
    lens.clear();
    let reserve = cap.max(256);
    if inline_ra.capacity() < reserve {
        inline_ra.reserve(reserve - inline_ra.len());
    }
    if lens.capacity() < reserve {
        lens.reserve(reserve - lens.len());
    }
    for b in 0u8..=255 {
        let mut slot = [0u8; INLINE];
        slot[INLINE - 1] = b;
        inline_ra.push(slot);
        lens.push(1);
    }
}

#[inline(always)]
pub fn nodes_most(ns: usize) -> usize {
    3 * ns + 3
}

#[inline(always)]
pub fn is_wide(ns: usize) -> bool {
    nodes_most(ns) > NARROW_NODES
}

#[inline(always)]
pub fn arena_words_packed(ns: usize, m: usize) -> usize {
    let stride = if is_wide(ns) {
        Wide::STRIDE
    } else {
        Narrow::STRIDE
    };
    (4 * ns + (stride + RULE) * nodes_most(ns)).max(m)
}

/// Reusable scratch for right-aligned endpoint elimination.
#[derive(Default)]
pub struct EndpointRa {
    stack: Vec<u32>,
    // Compact SoA scratch used only by `induced_soa` (sized strictly to actual `nodes_most(ns)`).
    soa_prev0: Vec<u16>,
    soa_next0: Vec<u16>,
    soa_prev1: Vec<u16>,
    soa_next1: Vec<u16>,
    soa_width: Vec<u32>,
    soa_word: Vec<u32>,
    soa_bottom: Vec<u32>,
    soa_rules: Vec<[u32; 4]>,
    soa_pairs: Vec<u32>,
    soa_contents: Vec<u32>,
}

impl EndpointRa {
    pub fn scratch_bytes(&self) -> usize {
        self.stack.capacity() * 4
            + (self.soa_prev0.capacity()
                + self.soa_next0.capacity()
                + self.soa_prev1.capacity()
                + self.soa_next1.capacity())
                * 2
            + (self.soa_width.capacity()
                + self.soa_word.capacity()
                + self.soa_bottom.capacity()
                + self.soa_pairs.capacity()
                + self.soa_contents.capacity())
                * 4
            + self.soa_rules.capacity() * 16
    }
}

trait Links {
    const STRIDE: usize;
    const BOTTOM: usize;
    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

struct Narrow;
struct Wide;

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

#[cold]
#[inline(never)]
fn grow(a: &mut Vec<u32>, need: usize) {
    a.resize(need.max(2 * a.len()), 0);
}

struct Elim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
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

    #[inline(always)]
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
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.join(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(self.word(y), q);
                    let word = self.join(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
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

    /// Build a right-aligned short word (`entry[16 - len .. 16]`) or long spelling word.
    #[inline(always)]
    fn inline_word_ra(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE], u8) {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let v = self.short_payload(id) | (u128::from(byte) << (8 * height));
            let len = height + 1;
            let ra = (v << (8 * (INLINE - len))).to_le_bytes();
            (ra, len as u8)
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

struct Dictionary<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    inline_ra: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl Dictionary<'_> {
    #[inline(always)]
    fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline_ra.push(entry);
        self.lens.push(len);
        code
    }

    fn code_packed<L: Links>(&mut self, e: &mut Elim<L>, handle: u32, byte: u8) -> u32 {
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
        let (entry, len) = e.inline_word_ra(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[INLINE - len as usize..]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                long_word(&self.inline_ra[old], self.spelling) == bytes
            } else {
                self.inline_ra[old] == entry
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
}

/// Packed-links right-aligned elimination (0 B extra scratch beyond `edges`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn induced_packed(
    endpoint: &mut EndpointRa,
    edges: &mut Vec<u32>,
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline_ra: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
) -> [usize; 256] {
    let most = nodes_most(ns);
    if is_wide(ns) {
        induced_packed_with::<Wide>(
            endpoint, edges, bands, spelling, inline_ra, lens, ns, n, m, thin, most,
        )
    } else {
        induced_packed_with::<Narrow>(
            endpoint, edges, bands, spelling, inline_ra, lens, ns, n, m, thin, most,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn induced_packed_with<L: Links>(
    endpoint: &mut EndpointRa,
    edges: &mut Vec<u32>,
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline_ra: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    most: usize,
) -> [usize; 256] {
    let nodes_words = L::STRIDE * most;
    assert!(edges.len() >= 4 * ns + nodes_words);
    let (hdr, arena) = edges.split_at_mut(4 * ns);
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
        grow(edges, 4 * ns + top + RULE);
        e = Elim {
            a: &mut edges[4 * ns..],
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
    }

    e.assign_bottom(m);

    const PAIR_WORDS: usize = 2 * 1024;
    const CACHE_WORDS: usize = PAIR_WORDS + 4096;
    let (base, top, nodes) = (e.base, e.top, e.nodes);
    let (header, arena) = edges.split_at_mut(4 * ns);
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
    begin_inline_ra(if n >= 65_536 { 1536 } else { 0 }, inline_ra, lens);
    let mut dictionary = Dictionary {
        pairs,
        contents,
        inline_ra,
        lens,
        spelling,
        stack: &mut endpoint.stack,
    };
    let mut cursors = [0usize; 256];
    let mut id = L::next(e.a, 0, 0);
    let mut in_node = 0;
    let mut k = 0;
    for a in 0..256 {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let node_width = e.width(id);
            let node_word = e.word(id);
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = e.bottom(id) + in_node;
            let code = dictionary.code_packed(&mut e, node_word, a as u8);
            bands.push(Band::new(k + width, dst, code));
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

/// Unpacked `u16` SoA elimination (`A3`/`A4`), sized strictly to `nodes_most(ns)` (falls back
/// to `induced_packed` whenever `Wide` is required).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn induced_soa(
    endpoint: &mut EndpointRa,
    edges: &mut Vec<u32>,
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline_ra: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
) -> [usize; 256] {
    let most = nodes_most(ns);
    if most > NARROW_NODES {
        let need = arena_words_packed(ns, m as usize);
        if edges.len() < need {
            edges.resize(need, 0);
        }
        return induced_packed(
            endpoint, edges, bands, spelling, inline_ra, lens, ns, n, m, thin,
        );
    }

    if endpoint.soa_prev0.len() < most {
        endpoint.soa_prev0.resize(most, 0);
        endpoint.soa_next0.resize(most, 0);
        endpoint.soa_prev1.resize(most, 0);
        endpoint.soa_next1.resize(most, 0);
        endpoint.soa_width.resize(most, 0);
        endpoint.soa_word.resize(most, 0);
        endpoint.soa_bottom.resize(most, 0);
    }
    endpoint.soa_rules.clear();
    if endpoint.soa_rules.capacity() < most {
        endpoint
            .soa_rules
            .reserve(most - endpoint.soa_rules.capacity());
    }

    let p0 = &mut endpoint.soa_prev0[..most];
    let n0 = &mut endpoint.soa_next0[..most];
    let p1 = &mut endpoint.soa_prev1[..most];
    let n1 = &mut endpoint.soa_next1[..most];
    let widths = &mut endpoint.soa_width[..most];
    let words = &mut endpoint.soa_word[..most];
    let bottoms = &mut endpoint.soa_bottom[..most];
    let rules = &mut endpoint.soa_rules;

    let (strips_raw, rest) = edges.split_at(3 * ns);
    let image_order = &rest[..ns];

    widths[0] = 0;
    words[0] = 0;
    let mut nodes: usize = 1;
    let mut widest = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        widths[nodes] = s.width;
        words[nodes] = literal(s.byte);
        nodes += 1;
        widest = widest.max(s.width);
    }

    #[inline(always)]
    fn append_side(p: &mut [u16], n: &mut [u16], list: &mut (u16, u16), id: u16) {
        if list.1 == 0 {
            list.0 = id;
        } else {
            n[list.1 as usize] = id;
        }
        p[id as usize] = list.1;
        list.1 = id;
    }

    let mut term0 = (0u16, 0u16);
    let mut term1 = (0u16, 0u16);
    let mut ord0 = (0u16, 0u16);
    let mut ord1 = (0u16, 0u16);

    let mut x = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if x < s.from {
            let gap = s.from - x;
            widest = widest.max(gap);
            let id = nodes as u16;
            widths[nodes] = gap;
            words[nodes] = 0;
            nodes += 1;
            append_side(p0, n0, &mut ord0, id);
            append_side(p1, n1, &mut term1, id);
        }
        append_side(p0, n0, &mut ord0, (i + 1) as u16);
        x = s.from + s.width;
    }
    if x < n {
        let gap = n - x;
        widest = widest.max(gap);
        let id = nodes as u16;
        widths[nodes] = gap;
        words[nodes] = 0;
        nodes += 1;
        append_side(p0, n0, &mut ord0, id);
        append_side(p1, n1, &mut term1, id);
    }

    x = 0;
    for &i in image_order.iter() {
        let idx = i as usize;
        let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
        if x < s.to {
            let gap = s.to - x;
            widest = widest.max(gap);
            let id = nodes as u16;
            widths[nodes] = gap;
            words[nodes] = 0;
            nodes += 1;
            append_side(p1, n1, &mut ord1, id);
            append_side(p0, n0, &mut term0, id);
        }
        append_side(p1, n1, &mut ord1, (idx + 1) as u16);
        x = s.to + s.width;
    }
    if x < n {
        let gap = n - x;
        widest = widest.max(gap);
        let id = nodes as u16;
        widths[nodes] = gap;
        words[nodes] = 0;
        append_side(p1, n1, &mut ord1, id);
        append_side(p0, n0, &mut term0, id);
    }

    fn close_side(p: &mut [u16], n: &mut [u16], first: (u16, u16), second: (u16, u16)) {
        let mut prev = 0u16;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            n[prev as usize] = head;
            p[head as usize] = prev;
            prev = tail;
        }
        n[prev as usize] = 0;
        p[0] = prev;
    }
    close_side(p0, n0, term0, ord0);
    close_side(p1, n1, term1, ord1);

    #[inline(always)]
    fn soa_len(rules: &[[u32; 4]], w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = rules[(w - 257) as usize];
            if r[3] >> 28 == 0 {
                r[3] >> 24
            } else {
                r[2]
            }
        }
    }

    #[inline(always)]
    fn soa_short(rules: &[[u32; 4]], id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = rules[(id - 257) as usize];
        u128::from(r[0])
            | (u128::from(r[1]) << 32)
            | (u128::from(r[2]) << 64)
            | (u128::from(r[3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    fn soa_join(rules: &mut Vec<[u32; 4]>, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = rules.len() as u32 + 257;
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left_id, right_id) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            soa_len(rules, left_id) + soa_len(rules, right_id)
        };
        let rule = if len < INLINE as u32 {
            let bytes = soa_short(rules, left_id)
                | (soa_short(rules, right_id) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left_id, right_id, len, u32::MAX]
        };
        rules.push(rule);
        (len.min(SATURATED) << ID_BITS) | id
    }

    fn soa_power(rules: &mut Vec<[u32; 4]>, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = soa_join(rules, acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = soa_join(rules, base, base);
        }
    }

    let spirals = widest > CERTIFIED_WIDTH;
    let mut left = n;
    while left > 0 {
        let x = p0[0] as usize;
        let y = p1[0] as usize;
        let aw = widths[x];
        let bw = widths[y];
        if spirals && x != y {
            if aw > bw && p1[y] as usize == x && (aw - 1) / bw >= 2 {
                let q = (aw - 1) / bw;
                let head = soa_power(rules, words[x], q);
                words[y] = soa_join(rules, head, words[y]);
                widths[x] = aw - q * bw;
                left -= q * bw;
                continue;
            }
            if aw < bw && p0[x] as usize == y && (bw - 1) / aw >= 2 {
                let q = (bw - 1) / aw;
                let tail = soa_power(rules, words[y], q);
                words[x] = soa_join(rules, words[x], tail);
                widths[y] = bw - q * aw;
                left -= q * aw;
                continue;
            }
        }
        let w = aw.min(bw);
        left -= w;
        if x == y {
            let px0 = p0[x];
            n0[px0 as usize] = 0;
            p0[0] = px0;
            let px1 = p1[x];
            n1[px1 as usize] = 0;
            p1[0] = px1;
            continue;
        }
        let word = soa_join(rules, words[x], words[y]);
        if aw <= bw {
            let px0 = p0[x];
            n0[px0 as usize] = 0;
            p0[0] = px0;
            // insert x after y on side 0
            let ny0 = n0[y];
            p0[x] = y as u16;
            n0[x] = ny0;
            n0[y] = x as u16;
            p0[ny0 as usize] = x as u16;
            words[x] = word;
            if aw == bw {
                // cut y on side 0 and pop_tail y on side 1
                let py0 = p0[y];
                let ny0_2 = n0[y];
                n0[py0 as usize] = ny0_2;
                p0[ny0_2 as usize] = py0;
                let py1 = p1[y];
                n1[py1 as usize] = 0;
                p1[0] = py1;
            } else {
                widths[y] = bw - w;
            }
        } else {
            let py1 = p1[y];
            n1[py1 as usize] = 0;
            p1[0] = py1;
            // insert y after x on side 1
            let nx1 = n1[x];
            p1[y] = x as u16;
            n1[y] = nx1;
            n1[x] = y as u16;
            p1[nx1 as usize] = y as u16;
            words[y] = word;
            widths[x] = aw - w;
        }
    }

    // Assign bottom coordinates along side 1
    let mut first = n1[0] as usize;
    let mut last = p1[0] as usize;
    let (mut lo, mut hi) = (0u32, m);
    while first != last {
        let next = n1[first] as usize;
        let prev = p1[last] as usize;
        let wf = widths[first];
        hi -= widths[last];
        bottoms[first] = lo;
        bottoms[last] = hi;
        lo += wf;
        if next == last {
            assert_eq!(lo, hi);
            first = 0;
            break;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        bottoms[first] = lo;
        lo += widths[first];
        assert_eq!(lo, hi);
    }

    // Direct-mapped caches (same sizes as packed: 2048 pair words + 4096 content words = 24 KiB)
    const PAIR_WORDS: usize = 2 * 1024;
    const CONTENT_WORDS: usize = 4096;
    if endpoint.soa_pairs.len() < PAIR_WORDS {
        endpoint.soa_pairs.resize(PAIR_WORDS, 0);
    } else {
        endpoint.soa_pairs.fill(0);
    }
    if endpoint.soa_contents.len() < CONTENT_WORDS {
        endpoint.soa_contents.resize(CONTENT_WORDS, 0);
    } else {
        endpoint.soa_contents.fill(0);
    }

    begin_inline_ra(if n >= 65_536 { 1536 } else { 0 }, inline_ra, lens);

    let pairs = &mut endpoint.soa_pairs[..PAIR_WORDS];
    let contents = &mut endpoint.soa_contents[..CONTENT_WORDS];
    let stack = &mut endpoint.stack;

    fn soa_append(rules: &mut [[u32; 4]], word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = &mut rules[(id - 257) as usize];
                let tag = r[3];
                if tag >> 28 == 0 {
                    let bytes = (u128::from(r[0])
                        | (u128::from(r[1]) << 32)
                        | (u128::from(r[2]) << 64)
                        | (u128::from(tag & 0x00ff_ffff) << 96))
                        .to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                if tag == u32::MAX {
                    r[3] = 0x8000_0000 | dest.len() as u32;
                    stack.push(r[1]);
                    stack.push(r[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let len = r[2] as usize;
                    dest.extend_from_within(start..start + len);
                }
            }
        }
    }

    let mut cursors = [0usize; 256];
    let mut id = n0[0] as usize;
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256 {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let node_width = widths[id];
            let handle = words[id];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = bottoms[id] + in_node;
            let code = if handle == 0 {
                a as u32
            } else {
                let rid = handle & ID_MASK;
                let key = (rid << 8) | (a as u32);
                let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if pairs[slot] == key {
                    pairs[slot + 1]
                } else {
                    let start = spelling.len();
                    let height = (handle >> ID_BITS) as usize;
                    let memoized = height >= INLINE && rules[(rid - 257) as usize][3] != u32::MAX;
                    let (entry, len) = if height < INLINE {
                        let v = soa_short(rules, rid) | (u128::from(a as u8) << (8 * height));
                        let l = height + 1;
                        ((v << (8 * (INLINE - l))).to_le_bytes(), l as u8)
                    } else {
                        let s = spelling.len() as u32;
                        soa_append(rules, rid, stack, spelling);
                        spelling.push(a as u8);
                        (long_slot(s, spelling.len() as u32), LONG)
                    };
                    let bytes = if len == LONG {
                        &spelling[start..]
                    } else {
                        &entry[INLINE - len as usize..]
                    };
                    let index = spelling_hash(&entry, len, bytes) as usize & (CONTENT_WORDS - 1);
                    let old = contents[index] as usize;
                    let same = old != 0
                        && lens[old] == len
                        && if len == LONG {
                            long_word(&inline_ra[old], spelling) == bytes
                        } else {
                            inline_ra[old] == entry
                        };
                    let c = if same {
                        if len == LONG {
                            if memoized {
                                spelling.truncate(start);
                            } else {
                                spelling.pop();
                            }
                        }
                        old as u32
                    } else {
                        let c = lens.len() as u32;
                        inline_ra.push(entry);
                        lens.push(len);
                        contents[index] = c;
                        c
                    };
                    pairs[slot] = key;
                    pairs[slot + 1] = c;
                    c
                }
            };
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = n0[id] as usize;
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    cursors
}
