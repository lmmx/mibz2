//! Safe `#![forbid(unsafe_code)]` zero-extra-heap endpoint induction engines overlaid inside `edges`:
//! - `induced_narrow`: matched shipped `Narrow`/`Wide` baseline (`src/open/endpoint.rs`).
//! - `induced_aos6`: `#2361` reference `OverlaidAos6` (`[u32; 6]` nodes + `[u32; 4]` rules).
//! - `induced_i128_pack8`: **M1a** `[u32; 8]` (32 B/node, half-cache-line) storing the inline-15
//!   `u128` word directly inside every node + packed `u16` links, eliminating ~94% of rule
//!   allocations/reads/writes, dead `Counts`, and inline `pairs` lookups at `0 B` extra heap.
//! - `induced_i128_unpack9`: **M1b** `[u32; 9]` (36 B/node) storing the inline-15 `u128` word +
//!   unpacked `u32` links (zero link shift/mask) at `0 B` extra heap.

#![forbid(unsafe_code)]

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
pub const NARROW_NODES: usize = 1 << 16;
pub const CERTIFIED_WIDTH: u32 = 32_768;

const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const SPIRAL_RULES: usize = 2 * 20 + 1;
const SPIRAL_RULES_I128: usize = 3 * 20 + 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointKind {
    ShippedNarrow,
    OverlaidAos6,
    Inline128Pack8,
    Inline128Unpack9,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct InductionDiag {
    pub nodes: usize,
    pub steps: usize,
    pub rules_allocated: usize,
    pub inline_joins: usize,
    pub long_joins: usize,
    pub empty_joins: usize,
}

#[inline(always)]
pub fn band_new(end: u32, dst: u32, code: u32) -> u64 {
    debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
    u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40)
}

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0u8; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

#[inline(always)]
pub fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0u8; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    if inline16.capacity() < 256 + words {
        inline16.reserve(256 + words - inline16.len());
    }
    if lens.capacity() < 256 + words {
        lens.reserve(256 + words - lens.len());
    }
}

#[inline(always)]
fn unpack_strip(w: &[u32]) -> (u32, u32, u32, u8) {
    (w[0], w[1], w[2] >> 8, (w[2] & 0xFF) as u8)
}

#[inline(always)]
pub fn nodes_most(ns: usize) -> usize {
    3 * ns + 3
}

pub fn arena_words(kind: EndpointKind, ns: usize, m: usize) -> usize {
    let most = nodes_most(ns);
    if most > NARROW_NODES {
        return (4 * ns + (6 + RULE) * most).max(m);
    }
    match kind {
        EndpointKind::ShippedNarrow => (4 * ns + (4 + RULE) * most).max(m),
        EndpointKind::OverlaidAos6 => (4 * ns + (6 + RULE) * most).max(m),
        // Inline128 eliminates ~94% of rules, so reserving 1 extra word/node covers long rules
        // without exceeding ShippedNarrow/Aos6 footprint; rare spikes grow cleanly.
        EndpointKind::Inline128Pack8 => (4 * ns + 9 * most + 64).max(m),
        EndpointKind::Inline128Unpack9 => (4 * ns + 10 * most + 64).max(m),
    }
}

#[cold]
#[inline(never)]
fn grow(a: &mut Vec<u32>, need: usize) {
    a.resize(need.max(2 * a.len()), 0);
}

#[inline(always)]
fn spelling_hash_inline(entry: &[u8; INLINE], len: u8) -> u64 {
    let value = u128::from_le_bytes(*entry);
    let low = value as u64;
    let high = (value >> 64) as u64;
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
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

#[allow(clippy::too_many_arguments)]
pub fn induced(
    kind: EndpointKind,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    edges: &mut Vec<u32>,
    bands: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    stack: &mut Vec<u32>,
    diag: &mut InductionDiag,
) -> [usize; 256] {
    let most = nodes_most(ns);
    if most > NARROW_NODES {
        return narrow_wide::induced_with::<narrow_wide::Wide>(
            ns, n, m, thin, most, edges, bands, spelling, inline16, lens, stack, diag,
        );
    }
    match kind {
        EndpointKind::ShippedNarrow => narrow_wide::induced_with::<narrow_wide::Narrow>(
            ns, n, m, thin, most, edges, bands, spelling, inline16, lens, stack, diag,
        ),
        EndpointKind::OverlaidAos6 => aos6::induced_aos6(
            ns, n, m, thin, most, edges, bands, spelling, inline16, lens, stack, diag,
        ),
        EndpointKind::Inline128Pack8 => inline128::induced_i128_pack8(
            ns, n, m, thin, most, edges, bands, spelling, inline16, lens, stack, diag,
        ),
        EndpointKind::Inline128Unpack9 => inline128::induced_i128_unpack9(
            ns, n, m, thin, most, edges, bands, spelling, inline16, lens, stack, diag,
        ),
    }
}

// ============================================================================
// Baseline: Shipped Narrow / Wide (matched to src/open/endpoint.rs)
// ============================================================================

mod narrow_wide {
    use super::*;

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

    #[inline(always)]
    fn literal(byte: u8) -> u32 {
        (1 << ID_BITS) | (u32::from(byte) + 1)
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
        #[inline(never)]
        fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
            let (mut left, mut taken) = (*remaining, *steps);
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
                        taken += q as usize;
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
            (*remaining, *steps) = (left, taken);
            done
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

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induced_with<L: Links>(
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        most: usize,
        edges: &mut Vec<u32>,
        bands: &mut Vec<u64>,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        stack: &mut Vec<u32>,
        diag: &mut InductionDiag,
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
        let mut widest = 0u32;
        for i in 0..ns {
            let (_, _, width, byte) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            e.node(width, literal(byte));
            widest = widest.max(width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        for i in 0..ns {
            let (from, _, width, _) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            if x < from {
                widest = widest.max(from - x);
                let id = e.node(from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = from + width;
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
            let (_, to, width, _) = unpack_strip(&strips_raw[3 * idx..3 * idx + 3]);
            if x < to {
                widest = widest.max(to - x);
                let id = e.node(to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = to + width;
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
        let (mut remaining, mut steps) = (n, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        while !if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps)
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
        diag.nodes += e.nodes as usize - 1;
        diag.steps += steps;
        diag.rules_allocated += (e.top - e.base) / RULE;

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
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let wid = node_word & ID_MASK;
                    let key = (wid << 8) | (a as u32);
                    let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                    if !pairs.is_empty() && pairs[slot] == key {
                        pairs[slot + 1]
                    } else {
                        let start = spelling.len();
                        let memoized =
                            node_word >> ID_BITS >= INLINE as u32 && e.a[e.rule(wid) + 3] != u32::MAX;
                        let (entry, len) = e.inline_word(node_word, a as u8, stack, spelling);
                        let code = if contents.is_empty() {
                            let c = lens.len() as u32;
                            inline16.push(entry);
                            lens.push(len);
                            c
                        } else {
                            let bytes = if len == LONG {
                                &spelling[start..]
                            } else {
                                &entry[..len as usize]
                            };
                            let index = spelling_hash(&entry, len, bytes) as usize & (contents.len() - 1);
                            let old = contents[index] as usize;
                            let same = old != 0
                                && lens[old] == len
                                && if len == LONG {
                                    long_word(&inline16[old], spelling) == bytes
                                } else {
                                    inline16[old] == entry
                                };
                            if same {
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
                                inline16.push(entry);
                                lens.push(len);
                                contents[index] = c;
                                c
                            }
                        };
                        if !pairs.is_empty() {
                            pairs[slot] = key;
                            pairs[slot + 1] = code;
                        }
                        code
                    }
                };
                bands.push(band_new(k + width, dst, code));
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
}

// ============================================================================
// Reference #2361: OverlaidAos6 (`[u32; 6]` nodes + `[u32; 4]` rules)
// ============================================================================

mod aos6 {
    use super::*;

    const P0: usize = 0;
    const N0: usize = 1;
    const P1: usize = 2;
    const N1: usize = 3;
    const WD: usize = 4;
    const WR: usize = 5;

    #[inline(always)]
    fn literal(byte: u8) -> u32 {
        (1 << ID_BITS) | (u32::from(byte) + 1)
    }

    struct Elim<'a> {
        nodes: &'a mut [[u32; 6]],
        rules: &'a mut [[u32; 4]],
        top: usize,
        count: u32,
    }

    impl Elim<'_> {
        #[inline(always)]
        fn node(&mut self, width: u32, word: u32) -> u32 {
            let id = self.count;
            self.count += 1;
            let n = &mut self.nodes[id as usize];
            n[WD] = width;
            n[WR] = word;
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
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.nodes[prev as usize][N0] = head;
                self.nodes[head as usize][P0] = prev;
                prev = tail;
            }
            self.nodes[prev as usize][N0] = 0;
            self.nodes[0][P0] = prev;
        }
        fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.nodes[prev as usize][N1] = head;
                self.nodes[head as usize][P1] = prev;
                prev = tail;
            }
            self.nodes[prev as usize][N1] = 0;
            self.nodes[0][P1] = prev;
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
        fn cut0(&mut self, id: usize) {
            let (p, n) = (self.nodes[id][P0], self.nodes[id][N0]);
            self.nodes[p as usize][N0] = n;
            self.nodes[n as usize][P0] = p;
        }
        #[inline(always)]
        fn insert0(&mut self, at: u32, id: u32) {
            let next = self.nodes[at as usize][N0];
            self.nodes[id as usize][P0] = at;
            self.nodes[id as usize][N0] = next;
            self.nodes[at as usize][N0] = id;
            self.nodes[next as usize][P0] = id;
        }
        #[inline(always)]
        fn insert1(&mut self, at: u32, id: u32) {
            let next = self.nodes[at as usize][N1];
            self.nodes[id as usize][P1] = at;
            self.nodes[id as usize][N1] = next;
            self.nodes[at as usize][N1] = id;
            self.nodes[next as usize][P1] = id;
        }
        #[inline(always)]
        fn len(&self, w: u32) -> u32 {
            if w <= 256 {
                u32::from(w != 0)
            } else {
                let r = self.rules[(w - 257) as usize];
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
        fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
            let (mut left, mut taken) = (*remaining, *steps);
            let room = if SPIRALS { SPIRAL_RULES } else { 1 };
            let done = loop {
                if left == 0 {
                    break true;
                }
                if self.top + room > self.rules.len() {
                    break false;
                }
                let sent = self.nodes[0];
                let (x, y) = (sent[P0], sent[P1]);
                let (xi, yi) = (x as usize, y as usize);
                let (nx, ny) = (self.nodes[xi], self.nodes[yi]);
                let (aw, bw) = (nx[WD], ny[WD]);
                if SPIRALS && x != y {
                    if aw > bw && ny[P1] == x && (aw - 1) / bw >= 2 {
                        let q = (aw - 1) / bw;
                        let head = self.power(nx[WR], q);
                        let wd = self.join(head, ny[WR]);
                        self.nodes[yi][WR] = wd;
                        self.nodes[xi][WD] = aw - q * bw;
                        left -= q * bw;
                        taken += q as usize;
                        continue;
                    }
                    if aw < bw && nx[P0] == y && (bw - 1) / aw >= 2 {
                        let q = (bw - 1) / aw;
                        let tail = self.power(ny[WR], q);
                        let wd = self.join(nx[WR], tail);
                        self.nodes[xi][WR] = wd;
                        self.nodes[yi][WD] = bw - q * aw;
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
            (*remaining, *steps) = (left, taken);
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
                hi -= nl[WD];
                self.nodes[first][P1] = lo;
                self.nodes[last][P1] = hi;
                lo += nf[WD];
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
                    let r = &mut self.rules[(id - 257) as usize];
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
                        dest.extend_from_within(start..start + r[2] as usize);
                    }
                }
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induced_aos6(
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        most: usize,
        edges: &mut Vec<u32>,
        bands: &mut Vec<u64>,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        stack: &mut Vec<u32>,
        diag: &mut InductionDiag,
    ) -> [usize; 256] {
        let nodes_words = 6 * most;
        if edges.len() < 4 * ns + nodes_words + 4 {
            grow(edges, 4 * ns + nodes_words + 64);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (node_raw, rule_raw) = arena.split_at_mut(nodes_words);
        let (nodes_slice, _) = node_raw.as_chunks_mut::<6>();
        let (rules_slice, _) = rule_raw.as_chunks_mut::<4>();
        let mut e = Elim {
            nodes: nodes_slice,
            rules: rules_slice,
            top: 0,
            count: 0,
        };
        e.node(0, 0);
        let mut widest = 0u32;
        for i in 0..ns {
            let (_, _, width, byte) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            e.node(width, literal(byte));
            widest = widest.max(width);
        }
        let (mut term0, mut term1) = ((0, 0), (0, 0));
        let (mut ord0, mut ord1) = ((0, 0), (0, 0));
        let mut x = 0u32;
        for i in 0..ns {
            let (from, _, width, _) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            if x < from {
                widest = widest.max(from - x);
                let id = e.node(from - x, 0);
                e.append0(&mut ord0, id);
                e.append1(&mut term1, id);
            }
            e.append0(&mut ord0, i as u32 + 1);
            x = from + width;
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
            let (_, to, width, _) = unpack_strip(&strips_raw[3 * idx..3 * idx + 3]);
            if x < to {
                widest = widest.max(to - x);
                let id = e.node(to - x, 0);
                e.append1(&mut ord1, id);
                e.append0(&mut term0, id);
            }
            e.append1(&mut ord1, i + 1);
            x = to + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append1(&mut ord1, id);
            e.append0(&mut term0, id);
        }
        e.close0(term0, ord0);
        e.close1(term1, ord1);

        let actual_nodes = e.count;
        let actual_nodes_words = 6 * actual_nodes as usize;
        // Re-slice rules immediately after actual_nodes to maximize rule space inside edges
        let (mut remaining, mut steps, mut top) = (n, 0usize, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        loop {
            let arena = &mut edges[4 * ns..];
            let (nr, rr) = arena.split_at_mut(actual_nodes_words);
            let (nsl, _) = nr.as_chunks_mut::<6>();
            let (rsl, _) = rr.as_chunks_mut::<4>();
            let mut e = Elim {
                nodes: nsl,
                rules: rsl,
                top,
                count: actual_nodes,
            };
            let done = if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps)
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps)
            };
            top = e.top;
            if done {
                e.assign_bottom(m);
                break;
            }
            grow(edges, 4 * ns + actual_nodes_words + (top + SPIRAL_RULES) * 4);
        }
        diag.nodes += actual_nodes as usize - 1;
        diag.steps += steps;
        diag.rules_allocated += top;

        const PAIR_WORDS: usize = 2 * 1024;
        const CACHE_WORDS: usize = PAIR_WORDS + 4096;
        let live_words = actual_nodes_words + top * 4;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_words);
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
        let (nr, rr) = live.split_at_mut(actual_nodes_words);
        let (nsl, _) = nr.as_chunks_mut::<6>();
        let (rsl, _) = rr.as_chunks_mut::<4>();
        let mut e = Elim {
            nodes: nsl,
            rules: rsl,
            top,
            count: actual_nodes,
        };
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = e.nodes[0][N0] as usize;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let nd = e.nodes[id];
                let node_width = nd[WD];
                let node_word = nd[WR];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = nd[P1] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let wid = node_word & ID_MASK;
                    let key = (wid << 8) | (a as u32);
                    let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                    if !pairs.is_empty() && pairs[slot] == key {
                        pairs[slot + 1]
                    } else {
                        let start = spelling.len();
                        let memoized = node_word >> ID_BITS >= INLINE as u32
                            && e.rules[(wid - 257) as usize][3] != u32::MAX;
                        let (entry, len) = e.inline_word(node_word, a as u8, stack, spelling);
                        let code = if contents.is_empty() {
                            let c = lens.len() as u32;
                            inline16.push(entry);
                            lens.push(len);
                            c
                        } else {
                            let bytes = if len == LONG {
                                &spelling[start..]
                            } else {
                                &entry[..len as usize]
                            };
                            let index =
                                spelling_hash(&entry, len, bytes) as usize & (contents.len() - 1);
                            let old = contents[index] as usize;
                            let same = old != 0
                                && lens[old] == len
                                && if len == LONG {
                                    long_word(&inline16[old], spelling) == bytes
                                } else {
                                    inline16[old] == entry
                                };
                            if same {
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
                                inline16.push(entry);
                                lens.push(len);
                                contents[index] = c;
                                c
                            }
                        };
                        if !pairs.is_empty() {
                            pairs[slot] = key;
                            pairs[slot + 1] = code;
                        }
                        code
                    }
                };
                bands.push(band_new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = nd[N0] as usize;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }
}

// ============================================================================
// NEW M1: Inline128Overlay (`I8` [u32; 8] 32B/node & `I9` [u32; 9] 36B/node)
// ============================================================================

mod inline128 {
    use super::*;

    const LONG_TAG: u32 = 0xFF;

    /// Inline-15 `u128` word packed into `[u32; 4]`:
    /// - `tag = w[3] >> 24`:
    ///   - `0`: empty word (`[0, 0, 0, 0]`)
    ///   - `1..=15`: inline word of `tag` bytes in LE bits `0..8*tag` (remaining payload bits 0)
    ///   - `0xFF`: long rule handle (`w[0] = rule_id >= 257`, `w[1] = exact_len`, `w[2] = 0`, `w[3] = 0xFF00_0000`)
    #[inline(always)]
    fn literal_word(byte: u8) -> [u32; 4] {
        [u32::from(byte), 0, 0, 1u32 << 24]
    }

    #[inline(always)]
    fn word_to_u128(w: [u32; 4]) -> u128 {
        u128::from(w[0])
            | (u128::from(w[1]) << 32)
            | (u128::from(w[2]) << 64)
            | (u128::from(w[3] & 0x00FF_FFFF) << 96)
    }

    #[inline(always)]
    fn u128_to_word(v: u128, tag: u32) -> [u32; 4] {
        [
            v as u32,
            (v >> 32) as u32,
            (v >> 64) as u32,
            ((v >> 96) as u32) | (tag << 24),
        ]
    }

    /// Join two inline-15 words in registers when `ltag + rtag < 16` (~94% of non-empty joins!),
    /// touching `rules` ONLY on cold `>= 16`-byte joins.
    #[inline(always)]
    fn join_inline(
        left: [u32; 4],
        right: [u32; 4],
        rules: &mut [[u32; 4]],
        top: &mut usize,
        diag: &mut InductionDiag,
    ) -> Option<[u32; 4]> {
        let ltag = left[3] >> 24;
        if ltag == 0 {
            diag.empty_joins += 1;
            return Some(right);
        }
        let rtag = right[3] >> 24;
        if rtag == 0 {
            diag.empty_joins += 1;
            return Some(left);
        }
        let sum = ltag + rtag;
        if sum < INLINE as u32 {
            diag.inline_joins += 1;
            // Fast 1+1 digram path (22.8% of joins on Wikidata)
            if sum == 2 {
                return Some([left[0] | (right[0] << 8), 0, 0, 2u32 << 24]);
            }
            let merged = word_to_u128(left) | (word_to_u128(right) << (8 * ltag));
            return Some(u128_to_word(merged, sum));
        }
        diag.long_joins += 1;
        join_long_cold(left, ltag, right, rtag, rules, top)
    }

    #[cold]
    #[inline(never)]
    fn join_long_cold(
        left: [u32; 4],
        ltag: u32,
        right: [u32; 4],
        rtag: u32,
        rules: &mut [[u32; 4]],
        top: &mut usize,
    ) -> Option<[u32; 4]> {
        if *top + 3 > rules.len() {
            return None;
        }
        let (lid, llen) = if ltag == LONG_TAG {
            (left[0], left[1])
        } else if ltag == 1 {
            (left[0] + 1, 1)
        } else {
            let id = *top as u32 + 257;
            rules[*top] = left;
            *top += 1;
            (id, ltag)
        };
        let (rid, rlen) = if rtag == LONG_TAG {
            (right[0], right[1])
        } else if rtag == 1 {
            (right[0] + 1, 1)
        } else {
            let id = *top as u32 + 257;
            rules[*top] = right;
            *top += 1;
            (id, rtag)
        };
        let len = llen + rlen;
        let id = *top as u32 + 257;
        rules[*top] = [lid, rid, len, u32::MAX];
        *top += 1;
        Some([id, len, 0, LONG_TAG << 24])
    }

    fn power_inline(
        word: [u32; 4],
        q: u32,
        rules: &mut [[u32; 4]],
        top: &mut usize,
        diag: &mut InductionDiag,
    ) -> Option<[u32; 4]> {
        let (mut acc, mut base, mut e) = ([0u32; 4], word, q);
        loop {
            if e & 1 == 1 {
                acc = join_inline(acc, base, rules, top, diag)?;
            }
            e >>= 1;
            if e == 0 {
                return Some(acc);
            }
            base = join_inline(base, base, rules, top, diag)?;
        }
    }

    fn append_rule(
        rules: &mut [[u32; 4]],
        word_id: u32,
        stack: &mut Vec<u32>,
        dest: &mut Vec<u8>,
    ) {
        stack.clear();
        stack.push(word_id);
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
                    dest.extend_from_within(start..start + r[2] as usize);
                }
            }
        }
    }

    /// Direct inline-word + cold long-rule dictionary emission (skips `pairs` for all inline words).
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn emit_code(
        word: [u32; 4],
        byte: u8,
        rules: &mut [[u32; 4]],
        pairs: &mut [u32],
        contents: &mut [u32],
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        stack: &mut Vec<u32>,
    ) -> u32 {
        let tag = word[3] >> 24;
        if tag == 0 {
            return u32::from(byte);
        }
        if tag != LONG_TAG {
            // 100% inline (len = tag + 1 <= 16): zero rule lookup, zero pairs lookup, zero spelling touch!
            let mut entry = word_to_u128(word).to_le_bytes();
            entry[tag as usize] = byte;
            let len = (tag + 1) as u8;
            if contents.is_empty() {
                let c = lens.len() as u32;
                inline16.push(entry);
                lens.push(len);
                return c;
            }
            let index = spelling_hash_inline(&entry, len) as usize & (contents.len() - 1);
            let old = contents[index] as usize;
            if old != 0 && lens[old] == len && inline16[old] == entry {
                return old as u32;
            }
            let c = lens.len() as u32;
            inline16.push(entry);
            lens.push(len);
            contents[index] = c;
            return c;
        }
        emit_code_long_cold(
            word[0], byte, rules, pairs, contents, inline16, lens, spelling, stack,
        )
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn emit_code_long_cold(
        rule_id: u32,
        byte: u8,
        rules: &mut [[u32; 4]],
        pairs: &mut [u32],
        contents: &mut [u32],
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        stack: &mut Vec<u32>,
    ) -> u32 {
        let key = (rule_id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !pairs.is_empty() && pairs[slot] == key {
            return pairs[slot + 1];
        }
        let start = spelling.len();
        let memoized = rules[(rule_id - 257) as usize][3] != u32::MAX;
        append_rule(rules, rule_id, stack, spelling);
        spelling.push(byte);
        let entry = long_slot(start as u32, spelling.len() as u32);
        let code = if contents.is_empty() {
            let c = lens.len() as u32;
            inline16.push(entry);
            lens.push(LONG);
            c
        } else {
            let bytes = &spelling[start..];
            let index = spelling_hash(&entry, LONG, bytes) as usize & (contents.len() - 1);
            let old = contents[index] as usize;
            if old != 0 && lens[old] == LONG && long_word(&inline16[old], spelling) == bytes {
                if memoized {
                    spelling.truncate(start);
                } else {
                    spelling.pop();
                }
                old as u32
            } else {
                let c = lens.len() as u32;
                inline16.push(entry);
                lens.push(LONG);
                contents[index] = c;
                c
            }
        };
        if !pairs.is_empty() {
            pairs[slot] = key;
            pairs[slot + 1] = code;
        }
        code
    }

    // ------------------------------------------------------------------------
    // M1a: Inline128Pack8 (`[u32; 8]` = 32 B/node, 2 nodes per 64B cache line)
    // Layout: [W0, W1, W2, W3, WD, S0(p0|n0<<16), S1(p1|n1<<16), BOT]
    // ------------------------------------------------------------------------
    const P8_WD: usize = 4;
    const P8_S0: usize = 5;
    const P8_S1: usize = 6;
    const P8_BOT: usize = 7;

    struct ElimP8<'a> {
        nodes: &'a mut [[u32; 8]],
        rules: &'a mut [[u32; 4]],
        top: usize,
        count: u32,
    }

    impl ElimP8<'_> {
        #[inline(always)]
        fn node(&mut self, width: u32, word: [u32; 4]) -> u32 {
            let id = self.count;
            self.count += 1;
            let n = &mut self.nodes[id as usize];
            n[0] = word[0];
            n[1] = word[1];
            n[2] = word[2];
            n[3] = word[3];
            n[P8_WD] = width;
            n[P8_S0] = 0;
            n[P8_S1] = 0;
            id
        }
        #[inline(always)]
        fn prev0(&self, id: usize) -> u32 {
            self.nodes[id][P8_S0] & 0xFFFF
        }
        #[inline(always)]
        fn next0(&self, id: usize) -> u32 {
            self.nodes[id][P8_S0] >> 16
        }
        #[inline(always)]
        fn set_prev0(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][P8_S0];
            *w = (*w & 0xFFFF_0000) | v;
        }
        #[inline(always)]
        fn set_next0(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][P8_S0];
            *w = (*w & 0xFFFF) | (v << 16);
        }
        #[inline(always)]
        fn prev1(&self, id: usize) -> u32 {
            self.nodes[id][P8_S1] & 0xFFFF
        }
        #[inline(always)]
        fn next1(&self, id: usize) -> u32 {
            self.nodes[id][P8_S1] >> 16
        }
        #[inline(always)]
        fn set_prev1(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][P8_S1];
            *w = (*w & 0xFFFF_0000) | v;
        }
        #[inline(always)]
        fn set_next1(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][P8_S1];
            *w = (*w & 0xFFFF) | (v << 16);
        }
        #[inline(always)]
        fn append0(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.set_next0(*tail as usize, id);
            }
            self.set_prev0(id as usize, *tail);
            *tail = id;
        }
        #[inline(always)]
        fn append1(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.set_next1(*tail as usize, id);
            }
            self.set_prev1(id as usize, *tail);
            *tail = id;
        }
        fn close0(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.set_next0(prev as usize, head);
                self.set_prev0(head as usize, prev);
                prev = tail;
            }
            self.set_next0(prev as usize, 0);
            self.set_prev0(0, prev);
        }
        fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.set_next1(prev as usize, head);
                self.set_prev1(head as usize, prev);
                prev = tail;
            }
            self.set_next1(prev as usize, 0);
            self.set_prev1(0, prev);
        }
        #[inline(always)]
        fn pop_tail0(&mut self, id: usize) {
            let p = self.prev0(id);
            self.set_next0(p as usize, 0);
            self.set_prev0(0, p);
        }
        #[inline(always)]
        fn pop_tail1(&mut self, id: usize) {
            let p = self.prev1(id);
            self.set_next1(p as usize, 0);
            self.set_prev1(0, p);
        }
        #[inline(always)]
        fn cut0(&mut self, id: usize) {
            let s = self.nodes[id][P8_S0];
            let (p, n) = (s & 0xFFFF, s >> 16);
            self.set_next0(p as usize, n);
            self.set_prev0(n as usize, p);
        }
        #[inline(always)]
        fn insert0(&mut self, at: u32, id: u32) {
            let next = self.next0(at as usize);
            self.nodes[id as usize][P8_S0] = at | (next << 16);
            self.set_next0(at as usize, id);
            self.set_prev0(next as usize, id);
        }
        #[inline(always)]
        fn insert1(&mut self, at: u32, id: u32) {
            let next = self.next1(at as usize);
            self.nodes[id as usize][P8_S1] = at | (next << 16);
            self.set_next1(at as usize, id);
            self.set_prev1(next as usize, id);
        }

        #[inline(never)]
        fn eliminate<const SPIRALS: bool>(
            &mut self,
            remaining: &mut u32,
            steps: &mut usize,
            diag: &mut InductionDiag,
        ) -> bool {
            let (mut left, mut taken) = (*remaining, *steps);
            let done = loop {
                if left == 0 {
                    break true;
                }
                let sent = self.nodes[0];
                let x = sent[P8_S0] & 0xFFFF;
                let y = sent[P8_S1] & 0xFFFF;
                let (xi, yi) = (x as usize, y as usize);
                let nx = self.nodes[xi];
                let ny = self.nodes[yi];
                let (aw, bw) = (nx[P8_WD], ny[P8_WD]);
                if SPIRALS && x != y {
                    if aw > bw && (ny[P8_S1] & 0xFFFF) == x && (aw - 1) / bw >= 2 {
                        if self.top + SPIRAL_RULES_I128 > self.rules.len() {
                            break false;
                        }
                        let q = (aw - 1) / bw;
                        let head = power_inline(
                            [nx[0], nx[1], nx[2], nx[3]],
                            q,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let wd = join_inline(
                            head,
                            [ny[0], ny[1], ny[2], ny[3]],
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let dy = &mut self.nodes[yi];
                        dy[0] = wd[0];
                        dy[1] = wd[1];
                        dy[2] = wd[2];
                        dy[3] = wd[3];
                        self.nodes[xi][P8_WD] = aw - q * bw;
                        left -= q * bw;
                        taken += q as usize;
                        continue;
                    }
                    if aw < bw && (nx[P8_S0] & 0xFFFF) == y && (bw - 1) / aw >= 2 {
                        if self.top + SPIRAL_RULES_I128 > self.rules.len() {
                            break false;
                        }
                        let q = (bw - 1) / aw;
                        let tail = power_inline(
                            [ny[0], ny[1], ny[2], ny[3]],
                            q,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let wd = join_inline(
                            [nx[0], nx[1], nx[2], nx[3]],
                            tail,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let dx = &mut self.nodes[xi];
                        dx[0] = wd[0];
                        dx[1] = wd[1];
                        dx[2] = wd[2];
                        dx[3] = wd[3];
                        self.nodes[yi][P8_WD] = bw - q * aw;
                        left -= q * aw;
                        taken += q as usize;
                        continue;
                    }
                }
                let w = aw.min(bw);
                assert!(w > 0 && w <= left);
                if x == y {
                    left -= w;
                    taken += 1;
                    self.pop_tail0(xi);
                    self.pop_tail1(xi);
                    continue;
                }
                let Some(wd) = join_inline(
                    [nx[0], nx[1], nx[2], nx[3]],
                    [ny[0], ny[1], ny[2], ny[3]],
                    self.rules,
                    &mut self.top,
                    diag,
                ) else {
                    break false;
                };
                left -= w;
                taken += 1;
                if aw <= bw {
                    self.pop_tail0(xi);
                    self.insert0(y, x);
                    let dx = &mut self.nodes[xi];
                    dx[0] = wd[0];
                    dx[1] = wd[1];
                    dx[2] = wd[2];
                    dx[3] = wd[3];
                    if aw == bw {
                        self.cut0(yi);
                        self.pop_tail1(yi);
                    } else {
                        self.nodes[yi][P8_WD] = bw - w;
                    }
                } else {
                    self.pop_tail1(yi);
                    self.insert1(x, y);
                    let dy = &mut self.nodes[yi];
                    dy[0] = wd[0];
                    dy[1] = wd[1];
                    dy[2] = wd[2];
                    dy[3] = wd[3];
                    self.nodes[xi][P8_WD] = aw - w;
                }
            };
            (*remaining, *steps) = (left, taken);
            done
        }

        fn assign_bottom(&mut self, rows: u32) {
            let sent = self.nodes[0];
            let mut first = (sent[P8_S1] >> 16) as usize;
            let mut last = (sent[P8_S1] & 0xFFFF) as usize;
            let (mut lo, mut hi) = (0u32, rows);
            while first != last {
                let nf = self.nodes[first];
                let nl = self.nodes[last];
                let next = (nf[P8_S1] >> 16) as usize;
                let prev = (nl[P8_S1] & 0xFFFF) as usize;
                hi -= nl[P8_WD];
                self.nodes[first][P8_BOT] = lo;
                self.nodes[last][P8_BOT] = hi;
                lo += nf[P8_WD];
                if next == last {
                    assert_eq!(lo, hi);
                    return;
                }
                first = next;
                last = prev;
            }
            if first != 0 {
                self.nodes[first][P8_BOT] = lo;
                lo += self.nodes[first][P8_WD];
            }
            assert_eq!(lo, hi);
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induced_i128_pack8(
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        most: usize,
        edges: &mut Vec<u32>,
        bands: &mut Vec<u64>,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        stack: &mut Vec<u32>,
        diag: &mut InductionDiag,
    ) -> [usize; 256] {
        let nodes_words = 8 * most;
        if edges.len() < 4 * ns + nodes_words + 16 {
            grow(edges, 4 * ns + nodes_words + 256);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (node_raw, rule_raw) = arena.split_at_mut(nodes_words);
        let (nodes_slice, _) = node_raw.as_chunks_mut::<8>();
        let (rules_slice, _) = rule_raw.as_chunks_mut::<4>();
        let mut e = ElimP8 {
            nodes: nodes_slice,
            rules: rules_slice,
            top: 0,
            count: 0,
        };
        e.node(0, [0; 4]);
        let mut widest = 0u32;
        for i in 0..ns {
            let (_, _, width, byte) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            e.node(width, literal_word(byte));
            widest = widest.max(width);
        }
        let (mut term0, mut term1) = ((0, 0), (0, 0));
        let (mut ord0, mut ord1) = ((0, 0), (0, 0));
        let mut x = 0u32;
        for i in 0..ns {
            let (from, _, width, _) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            if x < from {
                widest = widest.max(from - x);
                let id = e.node(from - x, [0; 4]);
                e.append0(&mut ord0, id);
                e.append1(&mut term1, id);
            }
            e.append0(&mut ord0, i as u32 + 1);
            x = from + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, [0; 4]);
            e.append0(&mut ord0, id);
            e.append1(&mut term1, id);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let (_, to, width, _) = unpack_strip(&strips_raw[3 * idx..3 * idx + 3]);
            if x < to {
                widest = widest.max(to - x);
                let id = e.node(to - x, [0; 4]);
                e.append1(&mut ord1, id);
                e.append0(&mut term0, id);
            }
            e.append1(&mut ord1, i + 1);
            x = to + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, [0; 4]);
            e.append1(&mut ord1, id);
            e.append0(&mut term0, id);
        }
        e.close0(term0, ord0);
        e.close1(term1, ord1);

        let actual_nodes = e.count;
        let actual_nodes_words = 8 * actual_nodes as usize;
        let (mut remaining, mut steps, mut top) = (n, 0usize, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        loop {
            let arena = &mut edges[4 * ns..];
            let (nr, rr) = arena.split_at_mut(actual_nodes_words);
            let (nsl, _) = nr.as_chunks_mut::<8>();
            let (rsl, _) = rr.as_chunks_mut::<4>();
            let mut e = ElimP8 {
                nodes: nsl,
                rules: rsl,
                top,
                count: actual_nodes,
            };
            let done = if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps, diag)
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps, diag)
            };
            top = e.top;
            if done {
                e.assign_bottom(m);
                break;
            }
            grow(
                edges,
                4 * ns + actual_nodes_words + (top + SPIRAL_RULES_I128 + 64) * 4,
            );
        }
        diag.nodes += actual_nodes as usize - 1;
        diag.steps += steps;
        diag.rules_allocated += top;

        const PAIR_WORDS: usize = 2 * 1024;
        const CONT_WORDS: usize = 4096;
        let need_pairs = top > 0;
        let cache_words = if need_pairs {
            PAIR_WORDS + CONT_WORDS
        } else {
            CONT_WORDS
        };
        let live_words = actual_nodes_words + top * 4;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_words);
        let cache = if tail.len() >= cache_words {
            tail
        } else if header.len() >= cache_words {
            header
        } else if tail.len() >= CONT_WORDS {
            tail
        } else {
            header
        };
        let (pairs, contents) = if need_pairs && cache.len() >= PAIR_WORDS + CONT_WORDS {
            cache[..PAIR_WORDS + CONT_WORDS].fill(0);
            cache[..PAIR_WORDS + CONT_WORDS].split_at_mut(PAIR_WORDS)
        } else if cache.len() >= CONT_WORDS {
            cache[..CONT_WORDS].fill(0);
            (&mut [][..], &mut cache[..CONT_WORDS])
        } else {
            (&mut [][..], &mut [][..])
        };

        let (nr, rr) = live.split_at_mut(actual_nodes_words);
        let (nodes_sl, _) = nr.as_chunks_mut::<8>();
        let (rules_sl, _) = rr.as_chunks_mut::<4>();
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = (nodes_sl[0][P8_S0] >> 16) as usize;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let nd = nodes_sl[id];
                let node_width = nd[P8_WD];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = nd[P8_BOT] + in_node;
                let code = emit_code(
                    [nd[0], nd[1], nd[2], nd[3]],
                    a as u8,
                    rules_sl,
                    pairs,
                    contents,
                    inline16,
                    lens,
                    spelling,
                    stack,
                );
                bands.push(band_new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = (nd[P8_S0] >> 16) as usize;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }

    // ------------------------------------------------------------------------
    // M1b: Inline128Unpack9 (`[u32; 9]` = 36 B/node, zero link bit-packing!)
    // Layout: [W0, W1, W2, W3, WD, P0, N0, P1(->BOT), N1]
    // ------------------------------------------------------------------------
    const U9_WD: usize = 4;
    const U9_P0: usize = 5;
    const U9_N0: usize = 6;
    const U9_P1: usize = 7;
    const U9_N1: usize = 8;

    struct ElimU9<'a> {
        nodes: &'a mut [[u32; 9]],
        rules: &'a mut [[u32; 4]],
        top: usize,
        count: u32,
    }

    impl ElimU9<'_> {
        #[inline(always)]
        fn node(&mut self, width: u32, word: [u32; 4]) -> u32 {
            let id = self.count;
            self.count += 1;
            let n = &mut self.nodes[id as usize];
            n[0] = word[0];
            n[1] = word[1];
            n[2] = word[2];
            n[3] = word[3];
            n[U9_WD] = width;
            id
        }
        #[inline(always)]
        fn append0(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.nodes[*tail as usize][U9_N0] = id;
            }
            self.nodes[id as usize][U9_P0] = *tail;
            *tail = id;
        }
        #[inline(always)]
        fn append1(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.nodes[*tail as usize][U9_N1] = id;
            }
            self.nodes[id as usize][U9_P1] = *tail;
            *tail = id;
        }
        fn close0(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.nodes[prev as usize][U9_N0] = head;
                self.nodes[head as usize][U9_P0] = prev;
                prev = tail;
            }
            self.nodes[prev as usize][U9_N0] = 0;
            self.nodes[0][U9_P0] = prev;
        }
        fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0u32;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.nodes[prev as usize][U9_N1] = head;
                self.nodes[head as usize][U9_P1] = prev;
                prev = tail;
            }
            self.nodes[prev as usize][U9_N1] = 0;
            self.nodes[0][U9_P1] = prev;
        }
        #[inline(always)]
        fn pop_tail0(&mut self, id: usize) {
            let p = self.nodes[id][U9_P0];
            self.nodes[p as usize][U9_N0] = 0;
            self.nodes[0][U9_P0] = p;
        }
        #[inline(always)]
        fn pop_tail1(&mut self, id: usize) {
            let p = self.nodes[id][U9_P1];
            self.nodes[p as usize][U9_N1] = 0;
            self.nodes[0][U9_P1] = p;
        }
        #[inline(always)]
        fn cut0(&mut self, id: usize) {
            let (p, n) = (self.nodes[id][U9_P0], self.nodes[id][U9_N0]);
            self.nodes[p as usize][U9_N0] = n;
            self.nodes[n as usize][U9_P0] = p;
        }
        #[inline(always)]
        fn insert0(&mut self, at: u32, id: u32) {
            let next = self.nodes[at as usize][U9_N0];
            self.nodes[id as usize][U9_P0] = at;
            self.nodes[id as usize][U9_N0] = next;
            self.nodes[at as usize][U9_N0] = id;
            self.nodes[next as usize][U9_P0] = id;
        }
        #[inline(always)]
        fn insert1(&mut self, at: u32, id: u32) {
            let next = self.nodes[at as usize][U9_N1];
            self.nodes[id as usize][U9_P1] = at;
            self.nodes[id as usize][U9_N1] = next;
            self.nodes[at as usize][U9_N1] = id;
            self.nodes[next as usize][U9_P1] = id;
        }

        #[inline(never)]
        fn eliminate<const SPIRALS: bool>(
            &mut self,
            remaining: &mut u32,
            steps: &mut usize,
            diag: &mut InductionDiag,
        ) -> bool {
            let (mut left, mut taken) = (*remaining, *steps);
            let done = loop {
                if left == 0 {
                    break true;
                }
                let sent = self.nodes[0];
                let (x, y) = (sent[U9_P0], sent[U9_P1]);
                let (xi, yi) = (x as usize, y as usize);
                let nx = self.nodes[xi];
                let ny = self.nodes[yi];
                let (aw, bw) = (nx[U9_WD], ny[U9_WD]);
                if SPIRALS && x != y {
                    if aw > bw && ny[U9_P1] == x && (aw - 1) / bw >= 2 {
                        if self.top + SPIRAL_RULES_I128 > self.rules.len() {
                            break false;
                        }
                        let q = (aw - 1) / bw;
                        let head = power_inline(
                            [nx[0], nx[1], nx[2], nx[3]],
                            q,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let wd = join_inline(
                            head,
                            [ny[0], ny[1], ny[2], ny[3]],
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let dy = &mut self.nodes[yi];
                        dy[0] = wd[0];
                        dy[1] = wd[1];
                        dy[2] = wd[2];
                        dy[3] = wd[3];
                        self.nodes[xi][U9_WD] = aw - q * bw;
                        left -= q * bw;
                        taken += q as usize;
                        continue;
                    }
                    if aw < bw && nx[U9_P0] == y && (bw - 1) / aw >= 2 {
                        if self.top + SPIRAL_RULES_I128 > self.rules.len() {
                            break false;
                        }
                        let q = (bw - 1) / aw;
                        let tail = power_inline(
                            [ny[0], ny[1], ny[2], ny[3]],
                            q,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let wd = join_inline(
                            [nx[0], nx[1], nx[2], nx[3]],
                            tail,
                            self.rules,
                            &mut self.top,
                            diag,
                        )
                        .unwrap();
                        let dx = &mut self.nodes[xi];
                        dx[0] = wd[0];
                        dx[1] = wd[1];
                        dx[2] = wd[2];
                        dx[3] = wd[3];
                        self.nodes[yi][U9_WD] = bw - q * aw;
                        left -= q * aw;
                        taken += q as usize;
                        continue;
                    }
                }
                let w = aw.min(bw);
                assert!(w > 0 && w <= left);
                if x == y {
                    left -= w;
                    taken += 1;
                    self.pop_tail0(xi);
                    self.pop_tail1(xi);
                    continue;
                }
                let Some(wd) = join_inline(
                    [nx[0], nx[1], nx[2], nx[3]],
                    [ny[0], ny[1], ny[2], ny[3]],
                    self.rules,
                    &mut self.top,
                    diag,
                ) else {
                    break false;
                };
                left -= w;
                taken += 1;
                if aw <= bw {
                    self.pop_tail0(xi);
                    self.insert0(y, x);
                    let dx = &mut self.nodes[xi];
                    dx[0] = wd[0];
                    dx[1] = wd[1];
                    dx[2] = wd[2];
                    dx[3] = wd[3];
                    if aw == bw {
                        self.cut0(yi);
                        self.pop_tail1(yi);
                    } else {
                        self.nodes[yi][U9_WD] = bw - w;
                    }
                } else {
                    self.pop_tail1(yi);
                    self.insert1(x, y);
                    let dy = &mut self.nodes[yi];
                    dy[0] = wd[0];
                    dy[1] = wd[1];
                    dy[2] = wd[2];
                    dy[3] = wd[3];
                    self.nodes[xi][U9_WD] = aw - w;
                }
            };
            (*remaining, *steps) = (left, taken);
            done
        }

        fn assign_bottom(&mut self, rows: u32) {
            let sent = self.nodes[0];
            let mut first = sent[U9_N1] as usize;
            let mut last = sent[U9_P1] as usize;
            let (mut lo, mut hi) = (0u32, rows);
            while first != last {
                let nf = self.nodes[first];
                let nl = self.nodes[last];
                let next = nf[U9_N1] as usize;
                let prev = nl[U9_P1] as usize;
                hi -= nl[U9_WD];
                self.nodes[first][U9_P1] = lo;
                self.nodes[last][U9_P1] = hi;
                lo += nf[U9_WD];
                if next == last {
                    assert_eq!(lo, hi);
                    return;
                }
                first = next;
                last = prev;
            }
            if first != 0 {
                self.nodes[first][U9_P1] = lo;
                lo += self.nodes[first][U9_WD];
            }
            assert_eq!(lo, hi);
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induced_i128_unpack9(
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        most: usize,
        edges: &mut Vec<u32>,
        bands: &mut Vec<u64>,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        stack: &mut Vec<u32>,
        diag: &mut InductionDiag,
    ) -> [usize; 256] {
        let nodes_words = 9 * most;
        if edges.len() < 4 * ns + nodes_words + 16 {
            grow(edges, 4 * ns + nodes_words + 256);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (node_raw, rule_raw) = arena.split_at_mut(nodes_words);
        let (nodes_slice, _) = node_raw.as_chunks_mut::<9>();
        let (rules_slice, _) = rule_raw.as_chunks_mut::<4>();
        let mut e = ElimU9 {
            nodes: nodes_slice,
            rules: rules_slice,
            top: 0,
            count: 0,
        };
        e.node(0, [0; 4]);
        let mut widest = 0u32;
        for i in 0..ns {
            let (_, _, width, byte) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            e.node(width, literal_word(byte));
            widest = widest.max(width);
        }
        let (mut term0, mut term1) = ((0, 0), (0, 0));
        let (mut ord0, mut ord1) = ((0, 0), (0, 0));
        let mut x = 0u32;
        for i in 0..ns {
            let (from, _, width, _) = unpack_strip(&strips_raw[3 * i..3 * i + 3]);
            if x < from {
                widest = widest.max(from - x);
                let id = e.node(from - x, [0; 4]);
                e.append0(&mut ord0, id);
                e.append1(&mut term1, id);
            }
            e.append0(&mut ord0, i as u32 + 1);
            x = from + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, [0; 4]);
            e.append0(&mut ord0, id);
            e.append1(&mut term1, id);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let (_, to, width, _) = unpack_strip(&strips_raw[3 * idx..3 * idx + 3]);
            if x < to {
                widest = widest.max(to - x);
                let id = e.node(to - x, [0; 4]);
                e.append1(&mut ord1, id);
                e.append0(&mut term0, id);
            }
            e.append1(&mut ord1, i + 1);
            x = to + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, [0; 4]);
            e.append1(&mut ord1, id);
            e.append0(&mut term0, id);
        }
        e.close0(term0, ord0);
        e.close1(term1, ord1);

        let actual_nodes = e.count;
        let actual_nodes_words = 9 * actual_nodes as usize;
        let (mut remaining, mut steps, mut top) = (n, 0usize, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        loop {
            let arena = &mut edges[4 * ns..];
            let (nr, rr) = arena.split_at_mut(actual_nodes_words);
            let (nsl, _) = nr.as_chunks_mut::<9>();
            let (rsl, _) = rr.as_chunks_mut::<4>();
            let mut e = ElimU9 {
                nodes: nsl,
                rules: rsl,
                top,
                count: actual_nodes,
            };
            let done = if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps, diag)
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps, diag)
            };
            top = e.top;
            if done {
                e.assign_bottom(m);
                break;
            }
            grow(
                edges,
                4 * ns + actual_nodes_words + (top + SPIRAL_RULES_I128 + 64) * 4,
            );
        }
        diag.nodes += actual_nodes as usize - 1;
        diag.steps += steps;
        diag.rules_allocated += top;

        const PAIR_WORDS: usize = 2 * 1024;
        const CONT_WORDS: usize = 4096;
        let need_pairs = top > 0;
        let cache_words = if need_pairs {
            PAIR_WORDS + CONT_WORDS
        } else {
            CONT_WORDS
        };
        let live_words = actual_nodes_words + top * 4;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_words);
        let cache = if tail.len() >= cache_words {
            tail
        } else if header.len() >= cache_words {
            header
        } else if tail.len() >= CONT_WORDS {
            tail
        } else {
            header
        };
        let (pairs, contents) = if need_pairs && cache.len() >= PAIR_WORDS + CONT_WORDS {
            cache[..PAIR_WORDS + CONT_WORDS].fill(0);
            cache[..PAIR_WORDS + CONT_WORDS].split_at_mut(PAIR_WORDS)
        } else if cache.len() >= CONT_WORDS {
            cache[..CONT_WORDS].fill(0);
            (&mut [][..], &mut cache[..CONT_WORDS])
        } else {
            (&mut [][..], &mut [][..])
        };

        let (nr, rr) = live.split_at_mut(actual_nodes_words);
        let (nodes_sl, _) = nr.as_chunks_mut::<9>();
        let (rules_sl, _) = rr.as_chunks_mut::<4>();
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = nodes_sl[0][U9_N0] as usize;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let nd = nodes_sl[id];
                let node_width = nd[U9_WD];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = nd[U9_P1] + in_node;
                let code = emit_code(
                    [nd[0], nd[1], nd[2], nd[3]],
                    a as u8,
                    rules_sl,
                    pairs,
                    contents,
                    inline16,
                    lens,
                    spelling,
                    stack,
                );
                bands.push(band_new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = nd[U9_N0] as usize;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }
}
