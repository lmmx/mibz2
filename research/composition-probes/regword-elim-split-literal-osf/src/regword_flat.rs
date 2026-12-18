//! Inline-register word algebra (`RegWord32` / `RegWord64`), eager narrow-list reduction
//! (`ordered_lists` / `ordered_reduce`), and unified L1d-deduplicated 2-tier dictionary
//! (`FlatDict`: `0..256` literals implicit, `256..long_start` deduped `inline16` [~8.2 KiB/blk],
//! `long_start..` deduped `LONG` spans).
//!
//! #![forbid(unsafe_code)] — 100% safe Rust.

#![allow(clippy::too_many_arguments)]

use super::*;

const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC_32: usize = 4095; // 12 bits in RegWord32 tape handle

const RW32_INLINE: u32 = 1 << 31;
const RW32_EMPTY: u32 = RW32_INLINE;
const RW32_PAYLOAD_MASK: u32 = 0x00FF_FFFF;

#[inline(always)]
fn rw32_atom(c: u8) -> u32 {
    RW32_INLINE | (1 << 29) | u32::from(c)
}

#[inline(always)]
fn rw32_is_inline(w: u32) -> bool {
    (w & RW32_INLINE) != 0
}

#[inline(always)]
fn rw32_inline_len(w: u32) -> usize {
    ((w >> 29) & 3) as usize
}

const RW64_TAPE: u64 = 1 << 63;
const RW64_EMPTY: u64 = 0;
const RW64_PAYLOAD_MASK: u64 = 0x00FF_FFFF_FFFF_FFFF;

#[inline(always)]
fn rw64_atom(c: u8) -> u64 {
    (1u64 << 56) | u64::from(c)
}

#[inline(always)]
fn rw64_is_tape(w: u64) -> bool {
    (w & RW64_TAPE) != 0
}

#[inline(always)]
fn rw64_inline_len(w: u64) -> usize {
    ((w >> 56) & 7) as usize
}

/// Unified 2-tier L1d-resident dictionary for SplitTourV2:
/// - `0..256`: 1-byte literals (implicit; NEVER stored or looked up in Phase 2)
/// - `256..long_start`: deduplicated short words (2..=16 B) in `inline16` (~527 entries = 8.2 KiB/blk!)
///   + `lens16` (1 B/entry = 527 B/blk!) — ZERO 50/50 8B-vs-16B branch!
/// - `long_start..total_codes`: deduplicated LONG (>16 B) spans `(start, end)` into `spelling`
#[derive(Default)]
pub(in crate::open) struct FlatDict {
    pub(in crate::open) active: bool,
    pub(in crate::open) long_start: usize,
    pub(in crate::open) inline16: Vec<[u8; INLINE]>,
    pub(in crate::open) lens16: Vec<u8>,
    pub(in crate::open) long_spans: Vec<(u32, u32)>,
    tmp_band_tag: Vec<u32>,
    // Tiny 512-entry direct-mapped dedup table for short words (only 8 KiB + 512 B + 2 KiB = ~10.5 KiB,
    // reset via generation counter -> ZERO per-block memset of dedup_key!!)
    dedup_key: Vec<[u8; INLINE]>,
    dedup_gen_len: Vec<u32>, // (gen << 8) | len
    dedup_val: Vec<u32>,
    gen: u32,
}

impl FlatDict {
    const DEDUP_SZ: usize = 1024;

    #[inline(always)]
    pub(in crate::open) fn total_codes(&self) -> usize {
        self.long_start + self.long_spans.len()
    }

    #[cold]
    #[inline(never)]
    pub(in crate::open) fn materialize_stock(
        &self,
        out_inline16: &mut Vec<[u8; INLINE]>,
        out_lens: &mut Vec<u8>,
    ) {
        let total = self.total_codes();
        out_inline16.clear();
        out_lens.clear();
        out_inline16.reserve(total);
        out_lens.reserve(total);
        out_inline16.resize(256, [0u8; INLINE]);
        for (b, slot) in out_inline16.iter_mut().enumerate() {
            slot[0] = b as u8;
        }
        out_lens.resize(256, 1);
        out_inline16.extend_from_slice(&self.inline16);
        out_lens.extend_from_slice(&self.lens16);
        for &(start, end) in &self.long_spans {
            out_inline16.push(super::super::long_slot(start, end));
            out_lens.push(LONG);
        }
        debug_assert_eq!(out_lens.len(), total);
    }

    fn reset(&mut self) {
        self.active = false;
        self.long_start = 256;
        self.inline16.clear();
        self.lens16.clear();
        self.long_spans.clear();
        self.tmp_band_tag.clear();
        if self.dedup_gen_len.len() != Self::DEDUP_SZ {
            self.dedup_key.resize(Self::DEDUP_SZ, [0; INLINE]);
            self.dedup_gen_len.resize(Self::DEDUP_SZ, 0);
            self.dedup_val.resize(Self::DEDUP_SZ, 0);
            self.gen = 1;
        } else {
            self.gen = self.gen.wrapping_add(1);
            if self.gen == 0 || self.gen >= (1 << 24) {
                self.dedup_gen_len.fill(0);
                self.gen = 1;
            }
        }
    }

    #[inline(always)]
    fn intern_short(&mut self, arr: [u8; INLINE], len: usize) -> u32 {
        // Caller guarantees trailing bytes `arr[len..INLINE]` are zeroed (or masked via u64/u128)
        let lo = u64::from_le_bytes(arr[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(arr[8..16].try_into().unwrap());
        let h = (((lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ hi.wrapping_mul(0x94D0_49BB_1331_11EB))
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            >> 54) as usize;
        let gl = (self.gen << 8) | (len as u32);
        if self.dedup_gen_len[h] == gl && self.dedup_key[h] == arr {
            return self.dedup_val[h];
        }
        let idx = self.inline16.len() as u32;
        self.inline16.push(arr);
        self.lens16.push(len as u8);
        self.dedup_gen_len[h] = gl;
        self.dedup_key[h] = arr;
        self.dedup_val[h] = idx;
        idx
    }

    #[inline(always)]
    fn intern_short_u64(&mut self, bytes_zero_hi: u64, len: usize) -> u32 {
        let mut arr = [0u8; INLINE];
        arr[..8].copy_from_slice(&bytes_zero_hi.to_le_bytes());
        let h = (((bytes_zero_hi.wrapping_mul(0xBF58_476D_1CE4_E5B9))
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            >> 54) as usize;
        let gl = (self.gen << 8) | (len as u32);
        if self.dedup_gen_len[h] == gl && self.dedup_key[h] == arr {
            return self.dedup_val[h];
        }
        let idx = self.inline16.len() as u32;
        self.inline16.push(arr);
        self.lens16.push(len as u8);
        self.dedup_gen_len[h] = gl;
        self.dedup_key[h] = arr;
        self.dedup_val[h] = idx;
        idx
    }
}

/// Tape slice for RegWord32/RegWord64: ZERO 256-byte atom initialization!
struct RegTape<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> RegTape<'a> {
    fn create(v: &'a mut [u8]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        Some(Self {
            v,
            limit,
            stop: 0,
            failed: false,
        })
    }

    #[inline(always)]
    fn fail32(&mut self) -> u32 {
        self.failed = true;
        RW32_EMPTY
    }

    #[inline(always)]
    fn fail64(&mut self) -> u64 {
        self.failed = true;
        RW64_EMPTY
    }

    #[inline(always)]
    fn get32(&self, w: u32) -> (usize, usize) {
        let p = (w & FLAT_MASK) as usize;
        let n = ((w >> 19) & 0xFFF) as usize;
        if n >= FLAT_ESC_32 {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn get64(&self, w: u64) -> (usize, usize) {
        let p = (w as u32 & FLAT_MASK) as usize;
        let n = ((w >> 19) & 0xFFFF_FFFF) as usize;
        (p, n)
    }

    #[inline(always)]
    fn put32(&mut self, x: u32, y: u32) -> u32 {
        if ((x & y) & RW32_INLINE) != 0 {
            let m = rw32_inline_len(x);
            let n = rw32_inline_len(y);
            let len = m + n;
            if len <= 3 {
                let bytes = (x & RW32_PAYLOAD_MASK) | ((y & RW32_PAYLOAD_MASK) << (m << 3));
                return RW32_INLINE | ((len as u32) << 29) | bytes;
            }
            let p = self.stop;
            let stop = p + len;
            if stop > self.limit {
                return self.fail32();
            }
            self.stop = stop;
            let combined =
                u64::from(x & RW32_PAYLOAD_MASK) | (u64::from(y & RW32_PAYLOAD_MASK) << (m << 3));
            self.v[p..p + 8].copy_from_slice(&combined.to_le_bytes());
            return ((len as u32) << 19) | (p as u32);
        }
        self.put32_slow(x, y)
    }

    #[inline(never)]
    fn put32_slow(&mut self, x: u32, y: u32) -> u32 {
        if x == RW32_EMPTY {
            return y;
        }
        if y == RW32_EMPTY {
            return x;
        }
        let x_inl = rw32_is_inline(x);
        let y_inl = rw32_is_inline(y);
        let (a, m) = if x_inl {
            (0, rw32_inline_len(x))
        } else {
            self.get32(x)
        };
        let (b, n) = if y_inl {
            (0, rw32_inline_len(y))
        } else {
            self.get32(y)
        };
        let len = m + n;
        let prefix = if len >= FLAT_ESC_32 { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > self.limit {
            return self.fail32();
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if x_inl {
            self.v[p..p + 4].copy_from_slice(&x.to_le_bytes());
        } else if m <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
        } else {
            self.v.copy_within(a..a + m, p);
        }
        if y_inl {
            self.v[p + m..p + m + 4].copy_from_slice(&y.to_le_bytes());
        } else if n <= INLINE {
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC_32) as u32) << 19) | (p as u32)
    }

    #[inline(always)]
    fn put64(&mut self, x: u64, y: u64) -> u64 {
        if ((x | y) & RW64_TAPE) == 0 {
            let m = rw64_inline_len(x);
            let n = rw64_inline_len(y);
            let len = m + n;
            if len <= 7 {
                let bytes = (x & RW64_PAYLOAD_MASK) | ((y & RW64_PAYLOAD_MASK) << (m << 3));
                return ((len as u64) << 56) | bytes;
            }
            let p = self.stop;
            let stop = p + len;
            if stop > self.limit {
                return self.fail64();
            }
            self.stop = stop;
            let combined =
                u128::from(x & RW64_PAYLOAD_MASK) | (u128::from(y & RW64_PAYLOAD_MASK) << (m << 3));
            self.v[p..p + 16].copy_from_slice(&combined.to_le_bytes());
            return RW64_TAPE | ((len as u64) << 19) | (p as u64);
        }
        self.put64_slow(x, y)
    }

    #[inline(never)]
    fn put64_slow(&mut self, x: u64, y: u64) -> u64 {
        if x == RW64_EMPTY {
            return y;
        }
        if y == RW64_EMPTY {
            return x;
        }
        let x_tape = rw64_is_tape(x);
        let y_tape = rw64_is_tape(y);
        let (a, m) = if x_tape {
            self.get64(x)
        } else {
            (0, rw64_inline_len(x))
        };
        let (b, n) = if y_tape {
            self.get64(y)
        } else {
            (0, rw64_inline_len(y))
        };
        let len = m + n;
        let stop = self.stop + len;
        if stop > self.limit {
            return self.fail64();
        }
        let p = self.stop;
        self.stop = stop;
        if !x_tape {
            self.v[p..p + 8].copy_from_slice(&x.to_le_bytes());
        } else if m <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
        } else {
            self.v.copy_within(a..a + m, p);
        }
        if !y_tape {
            self.v[p + m..p + m + 8].copy_from_slice(&y.to_le_bytes());
        } else if n <= INLINE {
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(b..b + n, p + m);
        }
        RW64_TAPE | ((len as u64) << 19) | (p as u64)
    }
}

fn ordered_lists_u32(
    raw: &[u32],
    order: &[u32],
    n: u32,
    arena: &mut [u32],
    most: usize,
    empty_word: u32,
    atom_fn: impl Fn(u8) -> u32,
) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0u32, 0u32);
    macro_rules! node {
        ($w:expr, $word:expr) => {{
            t += 1;
            let w = $w;
            widest = widest.max(w);
            let here = 4 * t;
            let data = [((t as u32 + 1) << 16) | (t as u32 - 1), 0, w, $word];
            a[here..here + 4].copy_from_slice(&data);
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b = $b;
            a[4 * y + 1] = ((b as u32) << 16) | prev;
            prev = y as u32;
            y = b;
        }};
    }
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            node!(s.from - start, empty_word);
            bottom!(t);
        }
        node!(s.width, atom_fn(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, empty_word);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, empty_word);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, empty_word);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff_0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = empty_word;
    ((t + 1) as u32, widest)
}

fn ordered_lists_rw64(
    raw: &[u32],
    order: &[u32],
    n: u32,
    arena: &mut [u32],
    words: &mut [u64],
    most: usize,
) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0u32, 0u32);
    macro_rules! node {
        ($w:expr, $word:expr) => {{
            t += 1;
            let w = $w;
            widest = widest.max(w);
            let here = 4 * t;
            let data = [((t as u32 + 1) << 16) | (t as u32 - 1), 0, w, 0];
            a[here..here + 4].copy_from_slice(&data);
            words[t] = $word;
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b = $b;
            a[4 * y + 1] = ((b as u32) << 16) | prev;
            prev = y as u32;
            y = b;
        }};
    }
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            node!(s.from - start, RW64_EMPTY);
            bottom!(t);
        }
        node!(s.width, rw64_atom(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, RW64_EMPTY);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, RW64_EMPTY);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, RW64_EMPTY);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff_0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = 0;
    words[0] = RW64_EMPTY;
    ((t + 1) as u32, widest)
}

struct Elim32<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: RegTape<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> Elim32<'a, 'b, L> {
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
        let (mut acc, mut base, mut e) = (RW32_EMPTY, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.tape.put32(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put32(base, base);
            if self.tape.failed {
                break RW32_EMPTY;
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
                    let word = self.tape.put32(head, self.word(y));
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
                    let word = self.tape.put32(self.word(x), tail);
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
            let word = self.tape.put32(self.word(x), self.word(y));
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

    #[inline(always)]
    fn shift_narrow(&mut self, i: u32, at: u32, side: usize) -> u32 {
        let p = Narrow::prev(self.a, i, side);
        let next = Narrow::next(self.a, at, side);
        self.a[4 * i as usize + side] = (next << 16) | at;
        Narrow::set_next(self.a, at, side, i);
        if p != at {
            Narrow::set_prev(self.a, next, side, i);
            p
        } else {
            i
        }
    }

    #[inline(always)]
    fn merge_narrow(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y {
            return (p, q);
        }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y {
            (x, q)
        } else {
            Narrow::set_prev(self.a, d, 0, x);
            (p, q)
        }
    }

    #[inline(never)]
    fn ordered_reduce(&mut self, left: &mut u32, steps: &mut usize) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                RW32_EMPTY
            } else {
                self.tape.put32(self.word(x), self.word(y))
            };
            if self.tape.failed {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                x = self.shift_narrow(x, y, 0);
                wy -= wx;
                wx = self.width(x);
            } else if wx > wy {
                y = self.shift_narrow(y, x, 1);
                wx -= wy;
                wy = self.width(y);
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
            }
        }
        Narrow::set_next(self.a, x, 0, 0);
        Narrow::set_next(self.a, y, 1, 0);
        Narrow::set_prev(self.a, 0, 0, x);
        Narrow::set_prev(self.a, 0, 1, y);
        self.set_width(x, wx);
        self.set_width(y, wy);
        *left = n;
        *steps = s;
    }
}

struct Elim64<'a, 'b, 'c, L: Links> {
    a: &'a mut [u32],
    words: &'c mut [u64],
    tape: RegTape<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, 'c, L: Links> Elim64<'a, 'b, 'c, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u64 {
        self.words[id as usize]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u64) {
        self.words[id as usize] = w;
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }
    fn node(&mut self, width: u32, word: u64) -> u32 {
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
    fn power(&mut self, word: u64, q: u32) -> u64 {
        let (mut acc, mut base, mut e) = (RW64_EMPTY, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.tape.put64(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put64(base, base);
            if self.tape.failed {
                break RW64_EMPTY;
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
                    let word = self.tape.put64(head, self.word(y));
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
                    let word = self.tape.put64(self.word(x), tail);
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
            let word = self.tape.put64(self.word(x), self.word(y));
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

    #[inline(always)]
    fn shift_narrow(&mut self, i: u32, at: u32, side: usize) -> u32 {
        let p = Narrow::prev(self.a, i, side);
        let next = Narrow::next(self.a, at, side);
        self.a[4 * i as usize + side] = (next << 16) | at;
        Narrow::set_next(self.a, at, side, i);
        if p != at {
            Narrow::set_prev(self.a, next, side, i);
            p
        } else {
            i
        }
    }

    #[inline(always)]
    fn merge_narrow(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y {
            return (p, q);
        }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y {
            (x, q)
        } else {
            Narrow::set_prev(self.a, d, 0, x);
            (p, q)
        }
    }

    #[inline(never)]
    fn ordered_reduce(&mut self, left: &mut u32, steps: &mut usize) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                RW64_EMPTY
            } else {
                self.tape.put64(self.word(x), self.word(y))
            };
            if self.tape.failed {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                x = self.shift_narrow(x, y, 0);
                wy -= wx;
                wx = self.width(x);
            } else if wx > wy {
                y = self.shift_narrow(y, x, 1);
                wx -= wy;
                wy = self.width(y);
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
            }
        }
        Narrow::set_next(self.a, x, 0, 0);
        Narrow::set_next(self.a, y, 1, 0);
        Narrow::set_prev(self.a, 0, 0, x);
        Narrow::set_prev(self.a, 0, 1, y);
        self.set_width(x, wx);
        self.set_width(y, wy);
        *left = n;
        *steps = s;
    }
}

const TAG_LIT: u32 = 0 << 22;
const TAG_SHORT: u32 = 1 << 22;
const TAG_LONG: u32 = 2 << 22;
const TAG_MASK: u32 = 3 << 22;
const VAL_MASK: u32 = (1 << 22) - 1;

#[inline]
fn finalize_flat_bands(bands: &mut [Band], part: &mut FlatDict) {
    let long_start = 256 + part.inline16.len();
    part.long_start = long_start;
    part.active = true;
    for (b, &tag) in bands.iter_mut().zip(part.tmp_band_tag.iter()) {
        let code = match tag & TAG_MASK {
            TAG_LIT => tag & VAL_MASK,
            TAG_SHORT => 256 + (tag & VAL_MASK),
            _ => (long_start as u32) + (tag & VAL_MASK),
        };
        *b = Band::new(b.end(), b.dst(), code);
    }
}

#[inline(always)]
fn seal_long_part(
    bytes: &[u8],
    spelling: &mut Vec<u8>,
    long_table: &mut [u32],
    part: &mut FlatDict,
    a: u8,
) -> u32 {
    let start = spelling.len();
    spelling.extend_from_slice(bytes);
    spelling.push(a);
    let full = &spelling[start..];
    if !long_table.is_empty() {
        let idx = super::out_scratch_flat::long_hash_pub(full) as usize & (long_table.len() - 1);
        let old = long_table[idx];
        if old != 0 {
            let li = (old - 1) as usize;
            let (s, e) = part.long_spans[li];
            if &spelling[s as usize..e as usize] == full {
                spelling.truncate(start);
                return TAG_LONG | li as u32;
            }
        }
        let li = part.long_spans.len() as u32;
        part.long_spans.push((start as u32, spelling.len() as u32));
        long_table[idx] = li + 1;
        TAG_LONG | li
    } else {
        let li = part.long_spans.len() as u32;
        part.long_spans.push((start as u32, spelling.len() as u32));
        TAG_LONG | li
    }
}

#[inline(always)]
fn seal_long_stock(
    bytes: &[u8],
    spelling: &mut Vec<u8>,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    a: u8,
) -> u32 {
    let start = spelling.len();
    spelling.extend_from_slice(bytes);
    spelling.push(a);
    if !long_table.is_empty() {
        let full = &spelling[start..];
        let idx = super::out_scratch_flat::long_hash_pub(full) as usize & (long_table.len() - 1);
        let old = long_table[idx] as usize;
        if old != 0
            && lens[old] == LONG
            && super::super::long_word(&inline16[old], spelling) == full
        {
            spelling.truncate(start);
            old as u32
        } else {
            let code = lens.len() as u32;
            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
            lens.push(LONG);
            long_table[idx] = code;
            code
        }
    } else {
        let code = lens.len() as u32;
        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
        lens.push(LONG);
        code
    }
}

impl Kernel {
    /// Causal control: Persistent II §248 `ordered_lists` + `ordered_reduce` ONLY (stock FlatSlice::put_short).
    pub(in crate::open) fn induced_ordered_only(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.part.active = false;
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with_ordered::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with_ordered::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    pub(in crate::open) fn induced_regword<
        const USE_U64: bool,
        const ORDERED: bool,
        const PARTITIONED: bool,
    >(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.part.active = false;
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            if USE_U64 {
                self.induced_rw64_with::<Wide, ORDERED, PARTITIONED>(
                    ns,
                    n,
                    thin,
                    stats,
                    most,
                    scratch_out,
                )
            } else {
                self.induced_rw32_with::<Wide, ORDERED, PARTITIONED>(
                    ns,
                    n,
                    thin,
                    stats,
                    most,
                    scratch_out,
                )
            }
        } else if USE_U64 {
            self.induced_rw64_with::<Narrow, ORDERED, PARTITIONED>(
                ns,
                n,
                thin,
                stats,
                most,
                scratch_out,
            )
        } else {
            self.induced_rw32_with::<Narrow, ORDERED, PARTITIONED>(
                ns,
                n,
                thin,
                stats,
                most,
                scratch_out,
            )
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.part.active = false;
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_rw32_with<L: Links, const ORDERED: bool, const PARTITIONED: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = RegTape::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            part,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim32::<L> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        let use_ord =
            ORDERED && L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if use_ord {
            let (nodes, w) = ordered_lists_u32(
                strips_raw,
                image_order,
                n,
                e.a,
                most,
                RW32_EMPTY,
                rw32_atom,
            );
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, RW32_EMPTY);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, rw32_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, RW32_EMPTY);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, RW32_EMPTY);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, RW32_EMPTY);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, RW32_EMPTY);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if use_ord {
            e.ordered_reduce(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        if PARTITIONED {
            part.reset();
        } else {
            super::out_scratch_flat::begin_inline_reset_pub(
                if n >= 65_536 { 2048 } else { 0 },
                inline16,
                lens,
            );
        }
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                if PARTITIONED {
                    let tag = if rw32_is_inline(node_word) {
                        let wlen = rw32_inline_len(node_word);
                        if wlen == 0 {
                            TAG_LIT | (a as u32)
                        } else {
                            let bytes = u64::from(node_word & RW32_PAYLOAD_MASK)
                                | (u64::from(a as u8) << (wlen << 3));
                            TAG_SHORT | part.intern_short_u64(bytes, wlen + 1)
                        }
                    } else {
                        let (p, wlen) = tape.get32(node_word);
                        let final_len = wlen + 1;
                        if final_len <= INLINE {
                            let mut arr: [u8; INLINE] =
                                tape.v[p..p + INLINE].try_into().unwrap();
                            arr[wlen] = a as u8;
                            for b in &mut arr[final_len..INLINE] {
                                *b = 0;
                            }
                            TAG_SHORT | part.intern_short(arr, final_len)
                        } else {
                            seal_long_part(&tape.v[p..p + wlen], spelling, long_table, part, a as u8)
                        }
                    };
                    part.tmp_band_tag.push(tag);
                    bands.push(Band::new(k + width, dst, 0));
                } else {
                    let code = if rw32_is_inline(node_word) {
                        let wlen = rw32_inline_len(node_word);
                        if wlen == 0 {
                            a as u32
                        } else {
                            let v = (node_word & RW32_PAYLOAD_MASK)
                                | ((a as u32) << (wlen << 3));
                            let mut arr = [0u8; INLINE];
                            arr[..4].copy_from_slice(&v.to_le_bytes());
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push((wlen + 1) as u8);
                            code
                        }
                    } else {
                        let (p, wlen) = tape.get32(node_word);
                        if wlen < INLINE {
                            let mut arr: [u8; INLINE] =
                                tape.v[p..p + INLINE].try_into().unwrap();
                            arr[wlen] = a as u8;
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push((wlen + 1) as u8);
                            code
                        } else {
                            seal_long_stock(
                                &tape.v[p..p + wlen],
                                spelling,
                                long_table,
                                inline16,
                                lens,
                                a as u8,
                            )
                        }
                    };
                    bands.push(Band::new(k + width, dst, code));
                }
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        if PARTITIONED {
            finalize_flat_bands(bands, part);
        }
        Some(cursors)
    }

    fn induced_rw64_with<L: Links, const ORDERED: bool, const PARTITIONED: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = RegTape::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            part,
            word64,
            ..
        } = self;
        if word64.len() < most {
            word64.resize(most, 0);
        }
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim64::<L> {
            a: arena,
            words: &mut word64[..most],
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        let use_ord =
            ORDERED && L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if use_ord {
            let (nodes, w) = ordered_lists_rw64(strips_raw, image_order, n, e.a, e.words, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, RW64_EMPTY);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, rw64_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, RW64_EMPTY);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, RW64_EMPTY);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, RW64_EMPTY);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, RW64_EMPTY);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if use_ord {
            e.ordered_reduce(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        if PARTITIONED {
            part.reset();
        } else {
            super::out_scratch_flat::begin_inline_reset_pub(
                if n >= 65_536 { 2048 } else { 0 },
                inline16,
                lens,
            );
        }
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = word64[id as usize];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                if PARTITIONED {
                    let tag = if !rw64_is_tape(node_word) {
                        let wlen = rw64_inline_len(node_word);
                        if wlen == 0 {
                            TAG_LIT | (a as u32)
                        } else {
                            let bytes = (node_word & RW64_PAYLOAD_MASK)
                                | (u64::from(a as u8) << (wlen << 3));
                            TAG_SHORT | part.intern_short_u64(bytes, wlen + 1)
                        }
                    } else {
                        let (p, wlen) = tape.get64(node_word);
                        let final_len = wlen + 1;
                        if final_len <= INLINE {
                            let mut arr: [u8; INLINE] =
                                tape.v[p..p + INLINE].try_into().unwrap();
                            arr[wlen] = a as u8;
                            for b in &mut arr[final_len..INLINE] {
                                *b = 0;
                            }
                            TAG_SHORT | part.intern_short(arr, final_len)
                        } else {
                            seal_long_part(&tape.v[p..p + wlen], spelling, long_table, part, a as u8)
                        }
                    };
                    part.tmp_band_tag.push(tag);
                    bands.push(Band::new(k + width, dst, 0));
                } else {
                    let code = if !rw64_is_tape(node_word) {
                        let wlen = rw64_inline_len(node_word);
                        if wlen == 0 {
                            a as u32
                        } else {
                            let mut arr = [0u8; INLINE];
                            arr[..8].copy_from_slice(&node_word.to_le_bytes());
                            arr[wlen] = a as u8;
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push((wlen + 1) as u8);
                            code
                        }
                    } else {
                        let (p, wlen) = tape.get64(node_word);
                        if wlen < INLINE {
                            let mut arr: [u8; INLINE] =
                                tape.v[p..p + INLINE].try_into().unwrap();
                            arr[wlen] = a as u8;
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push((wlen + 1) as u8);
                            code
                        } else {
                            seal_long_stock(
                                &tape.v[p..p + wlen],
                                spelling,
                                long_table,
                                inline16,
                                lens,
                                a as u8,
                            )
                        }
                    };
                    bands.push(Band::new(k + width, dst, code));
                }
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        if PARTITIONED {
            finalize_flat_bands(bands, part);
        }
        Some(cursors)
    }
}
