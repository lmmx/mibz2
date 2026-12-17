#![forbid(unsafe_code)]

//! Exact v0.5.33 `out_scratch_flat` forward-byte-order endpoint induction.
//!
//! Uses dead `out[..]` as the `FlatSlice` tape (up to 512 KiB, zero permanent allocation, zero
//! 512 KiB memset), then seals short words (`<= 16 B`) directly into `inline16` and copies+dedups
//! only surviving `LONG` words (`>= 17 B`) into `spelling` using a 1,024-entry table in dead
//! `edges`. Falls back cleanly to a heap-backed `FlatSlice` (or rule-DAG if > 512 KiB) on tiny
//! blocks (`out.len() < 4128`) or tape overflow.

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;

const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;
const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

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
    slot[0..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

#[inline(always)]
pub fn nodes_most(ns: usize) -> usize {
    3 * ns + 3
}

#[inline(always)]
pub fn wide_nodes(ns: usize) -> bool {
    nodes_most(ns) > NARROW_NODES
}

#[inline(always)]
pub fn arena_words(ns: usize, m: usize) -> usize {
    let stride = if wide_nodes(ns) {
        Wide::STRIDE
    } else {
        Narrow::STRIDE
    };
    (4 * ns + stride * nodes_most(ns)).max(m)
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
        *w = (*w & !0xFFFF) | to;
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
        a[id as usize * 6 + side * 2]
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 6 + side * 2 + 1]
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + side * 2] = to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + side * 2 + 1] = to;
    }
}

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

struct FlatSlice<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> FlatSlice<'a> {
    fn create(v: &'a mut [u8]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
        })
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
        if stop > self.limit {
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

    #[inline(always)]
    fn bytes(&self, p: usize, n: usize) -> &[u8] {
        &self.v[p..p + n]
    }

    #[inline(always)]
    fn short_array(&self, p: usize) -> [u8; INLINE] {
        self.v[p..p + INLINE].try_into().unwrap()
    }
}

#[inline]
fn begin_inline_reset(reserve: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    if reserve > inline16.capacity() {
        inline16.reserve_exact(reserve);
        lens.reserve_exact(reserve);
    }
    inline16.resize(256, [0; INLINE]);
    for (b, slot) in inline16.iter_mut().enumerate() {
        slot[0] = b as u8;
    }
    lens.resize(256, 1);
}

#[inline(always)]
fn long_hash(bytes: &[u8]) -> u64 {
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(bytes.len() - 8);
    let middle = part(bytes.len() / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

#[derive(Default)]
pub struct EndpointFwd {
    /// Fallback rule arena (only allocated if `FlatSlice` overflows 512 KiB or `out` < 4128 B).
    rules: Vec<u32>,
    stack: Vec<u32>,
}

impl EndpointFwd {
    pub fn scratch_bytes(&self) -> usize {
        self.rules.capacity() * 4 + self.stack.capacity() * 4
    }
}

/// Exact v0.5.33 `out_scratch_flat` induction into `bands`, `inline16`, `lens`, `spelling`.
#[allow(clippy::too_many_arguments)]
pub fn induced_out_scratch_flat(
    ep: &mut EndpointFwd,
    edges: &mut [u32],
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    scratch_out: &mut [u8],
) -> [usize; 256] {
    let most = nodes_most(ns);
    let res = if wide_nodes(ns) {
        induced_flat_with::<Wide>(
            edges,
            bands,
            spelling,
            inline16,
            lens,
            ns,
            n,
            m,
            thin,
            most,
            scratch_out,
        )
    } else {
        induced_flat_with::<Narrow>(
            edges,
            bands,
            spelling,
            inline16,
            lens,
            ns,
            n,
            m,
            thin,
            most,
            scratch_out,
        )
    };
    match res {
        Some(cursors) => cursors,
        None => {
            bands.clear();
            spelling.clear();
            induced_rules_fallback(ep, edges, bands, spelling, inline16, lens, ns, n, m, thin)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn induced_flat_with<L: Links>(
    edges: &mut [u32],
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    most: usize,
    scratch_out: &mut [u8],
) -> Option<[usize; 256]> {
    let tape = FlatSlice::create(scratch_out)?;
    let nodes_words = L::STRIDE * most;
    assert!(edges.len() >= 4 * ns + nodes_words);
    let (hdr, arena) = edges.split_at_mut(4 * ns);
    let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
    let mut e = FlatSliceElim::<L> {
        a: arena,
        tape,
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
    let mut x = 0u32;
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
    let mut remaining = n;
    let spirals = widest > CERTIFIED_WIDTH;
    if spirals {
        e.eliminate::<true>(&mut remaining);
    } else {
        e.eliminate::<false>(&mut remaining);
    }
    if e.tape.failed {
        return None;
    }
    e.assign_bottom(m);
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

    begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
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
            let (p, wlen) = tape.get(node_word);
            let code = if wlen == 0 {
                a as u32
            } else if wlen < INLINE {
                let mut arr = tape.short_array(p);
                arr[wlen] = a as u8;
                let code = lens.len() as u32;
                inline16.push(arr);
                lens.push((wlen + 1) as u8);
                code
            } else {
                let start = spelling.len();
                spelling.extend_from_slice(tape.bytes(p, wlen));
                spelling.push(a as u8);
                if !long_table.is_empty() {
                    let bytes = &spelling[start..];
                    let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                    let old = long_table[idx] as usize;
                    if old != 0
                        && lens[old] == LONG
                        && long_word(&inline16[old], spelling) == bytes
                    {
                        spelling.truncate(start);
                        old as u32
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        long_table[idx] = code;
                        code
                    }
                } else {
                    let code = lens.len() as u32;
                    inline16.push(long_slot(start as u32, spelling.len() as u32));
                    lens.push(LONG);
                    code
                }
            };
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = L::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    Some(cursors)
}

struct FlatSliceElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: FlatSlice<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {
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

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) {
        let mut left = *remaining;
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
        *remaining = left;
    }
}

// ---------------------------------------------------------------------------
// Exact rule-DAG fallback (handles tiny blocks `out.len() < 4128` or >512 KiB tape)
// ---------------------------------------------------------------------------

const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;

#[inline(always)]
fn literal_rule(byte: u8) -> u32 {
    (1 << ID_BITS) | (1 + u32::from(byte))
}

#[inline(always)]
fn rule_len(w: u32) -> u32 {
    w >> ID_BITS
}

#[allow(clippy::too_many_arguments)]
fn induced_rules_fallback(
    ep: &mut EndpointFwd,
    edges: &mut [u32],
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
) -> [usize; 256] {
    let most = nodes_most(ns);
    if wide_nodes(ns) {
        induced_rules_with::<Wide>(ep, edges, bands, spelling, inline16, lens, ns, n, m, thin, most)
    } else {
        induced_rules_with::<Narrow>(ep, edges, bands, spelling, inline16, lens, ns, n, m, thin, most)
    }
}

struct RuleElim<'a, L: Links> {
    a: &'a mut [u32],
    rules: &'a mut Vec<u32>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> RuleElim<'a, L> {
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
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }
    fn cat(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let id = 257 + (self.rules.len() / 2) as u32;
        self.rules.push(x & ID_MASK);
        self.rules.push(y & ID_MASK);
        let len = (rule_len(x) + rule_len(y)).min(SATURATED);
        (len << ID_BITS) | id
    }
    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.cat(acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.cat(base, base);
        }
    }
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) {
        let mut left = *remaining;
        while left != 0 {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word(x), q);
                    let word = self.cat(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word(y), q);
                    let word = self.cat(self.word(x), tail);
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
            let word = self.cat(self.word(x), self.word(y));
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
        *remaining = left;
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
}

fn expand_rule(word: u32, rules: &[u32], stack: &mut Vec<u32>, out: &mut Vec<u8>) {
    let id = word & ID_MASK;
    if id == 0 {
        return;
    }
    stack.clear();
    stack.push(id);
    while let Some(u) = stack.pop() {
        if u <= 256 {
            out.push((u - 1) as u8);
        } else {
            let idx = (u as usize - 257) * 2;
            stack.push(rules[idx + 1]);
            stack.push(rules[idx]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn induced_rules_with<L: Links>(
    ep: &mut EndpointFwd,
    edges: &mut [u32],
    bands: &mut Vec<Band>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    most: usize,
) -> [usize; 256] {
    ep.rules.clear();
    let nodes_words = L::STRIDE * most;
    assert!(edges.len() >= 4 * ns + nodes_words);
    let (hdr, arena) = edges.split_at_mut(4 * ns);
    let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
    let mut e = RuleElim::<L> {
        a: arena,
        rules: &mut ep.rules,
        nodes: 0,
        _links: std::marker::PhantomData,
    };
    e.node(0, 0);
    let mut widest = 0;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        e.node(s.width, literal_rule(s.byte));
        widest = widest.max(s.width);
    }
    let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
    let mut x = 0u32;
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
    let mut remaining = n;
    if widest > CERTIFIED_WIDTH {
        e.eliminate::<true>(&mut remaining);
    } else {
        e.eliminate::<false>(&mut remaining);
    }
    e.assign_bottom(m);
    let live_nodes_words = L::STRIDE * e.nodes as usize;
    let live = &edges[4 * ns..4 * ns + live_nodes_words];

    begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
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
            let code = if node_word == 0 {
                a as u32
            } else {
                let start = spelling.len();
                expand_rule(node_word, &ep.rules, &mut ep.stack, spelling);
                spelling.push(a as u8);
                let wlen = spelling.len() - start;
                if wlen <= INLINE {
                    let mut arr = [0u8; INLINE];
                    arr[..wlen].copy_from_slice(&spelling[start..]);
                    spelling.truncate(start);
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push(wlen as u8);
                    code
                } else {
                    let code = lens.len() as u32;
                    inline16.push(long_slot(start as u32, spelling.len() as u32));
                    lens.push(LONG);
                    code
                }
            };
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = L::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    cursors
}
