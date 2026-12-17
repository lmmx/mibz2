//! Safe (`#![forbid(unsafe_code)]`) Open-return BWT construction + 8-lane walk + spelling engine
//! supporting pre-merged unsplit runs (M0-M4), 16-bit links when m <= 65,536, and exact per-stage
//! CPU and memory instrumentation.

#![forbid(unsafe_code)]

use crate::premerge::{starts, MergeMode, MergePlan, StripSpec};

pub const INLINE: usize = 16;
pub const LONG: u8 = (INLINE + 1) as u8;
const NARROW_NODES: usize = 1 << 16;
const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut b = [0u8; INLINE];
    b[0..4].copy_from_slice(&start.to_le_bytes());
    b[4..8].copy_from_slice(&end.to_le_bytes());
    b
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

#[derive(Clone, Copy)]
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn code(self) -> u32 {
        (self.0 >> 40) as u32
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
                debug_assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        debug_assert_eq!(lo, hi);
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
        let (head, tail) = *list;
        if head == 0 {
            *list = (id, id);
        } else {
            L::set_next(self.a, tail, side, id);
            L::set_prev(self.a, id, side, tail);
            list.1 = id;
        }
    }

    fn close(&mut self, side: usize, a: (u32, u32), b: (u32, u32)) {
        let (head, tail) = match (a, b) {
            ((0, _), x) | (x, (0, _)) => x,
            ((ah, at), (bh, bt)) => {
                L::set_next(self.a, at, side, bh);
                L::set_prev(self.a, bh, side, at);
                (ah, bt)
            }
        };
        L::set_next(self.a, 0, side, head);
        L::set_prev(self.a, head, side, 0);
        L::set_next(self.a, tail, side, 0);
        L::set_prev(self.a, 0, side, tail);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let p = L::prev(self.a, id, side);
        let n = L::next(self.a, id, side);
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let p = L::prev(self.a, id, side);
        L::set_next(self.a, p, side, 0);
        L::set_prev(self.a, 0, side, p);
    }

    #[inline(always)]
    fn insert(&mut self, after: u32, id: u32, side: usize) {
        let n = L::next(self.a, after, side);
        L::set_next(self.a, after, side, id);
        L::set_prev(self.a, id, side, after);
        L::set_next(self.a, id, side, n);
        L::set_prev(self.a, n, side, id);
    }

    #[inline(always)]
    fn rule(&self, id: u32) -> usize {
        self.base + (id as usize - 257) * RULE
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            u128::from(id - 1)
        } else {
            let r = self.rule(id);
            let w0 = self.a[r] as u128;
            let w1 = self.a[r + 1] as u128;
            let w2 = self.a[r + 2] as u128;
            let w3 = (self.a[r + 3] & 0x00FF_FFFF) as u128;
            w0 | (w1 << 32) | (w2 << 64) | (w3 << 96)
        }
    }

    #[inline(always)]
    fn push_short(&mut self, payload: u128, len: u32) -> u32 {
        let r = self.top;
        let id = 257 + ((r - self.base) / RULE) as u32;
        self.top = r + RULE;
        self.a[r] = payload as u32;
        self.a[r + 1] = (payload >> 32) as u32;
        self.a[r + 2] = (payload >> 64) as u32;
        self.a[r + 3] = ((payload >> 96) as u32 & 0x00FF_FFFF) | (len << 24);
        (len << ID_BITS) | id
    }

    #[inline(always)]
    fn push_long(&mut self, left: u32, right: u32, len: u32) -> u32 {
        let r = self.top;
        let id = 257 + ((r - self.base) / RULE) as u32;
        self.top = r + RULE;
        self.a[r] = left;
        self.a[r + 1] = right;
        self.a[r + 2] = len;
        self.a[r + 3] = u32::MAX;
        (len.min(SATURATED) << ID_BITS) | id
    }

    #[inline(always)]
    fn word_len(&self, w: u32) -> u32 {
        let h = w >> ID_BITS;
        if h < SATURATED {
            h
        } else {
            self.a[self.rule(w & ID_MASK) + 2]
        }
    }

    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let hl = left >> ID_BITS;
        let hr = right >> ID_BITS;
        let sum = hl + hr;
        if sum < INLINE as u32 {
            let pl = self.short_payload(left & ID_MASK);
            let pr = self.short_payload(right & ID_MASK);
            let combined = pl | (pr << (hl * 8));
            self.push_short(combined, sum)
        } else {
            let len = self.word_len(left) + self.word_len(right);
            self.push_long(left & ID_MASK, right & ID_MASK, len)
        }
    }

    fn power(&mut self, mut base: u32, mut exp: u32) -> u32 {
        if base == 0 || exp == 0 {
            return 0;
        }
        let mut acc = 0;
        while exp > 0 {
            if exp & 1 != 0 {
                acc = self.join(acc, base);
            }
            exp >>= 1;
            if exp > 0 {
                base = self.join(base, base);
            }
        }
        acc
    }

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
                    let len = rule[2] as usize;
                    dest.extend_from_within(start..start + len);
                }
            }
        }
    }
}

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
fn intern_handle<L: Links>(
    e: &mut Elim<L>,
    handle: u32,
    byte: u8,
    pairs_ht: &mut [u32],
    contents_ht: &mut [u32],
    stack: &mut Vec<u32>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
) -> u32 {
    if handle == 0 {
        return u32::from(byte);
    }
    let id = handle & ID_MASK;
    let key = (id << 8) | u32::from(byte);
    let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
    if pairs_ht[slot] == key {
        return pairs_ht[slot + 1];
    }
    let start = spelling.len();
    let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
    let (entry, len) = e.inline_word(handle, byte, stack, spelling);
    let bytes = if len == LONG {
        &spelling[start..]
    } else {
        &entry[..len as usize]
    };
    let mask = contents_ht.len() - 1;
    let index = spelling_hash(&entry, len, bytes) as usize & mask;
    let old = contents_ht[index] as usize;
    let same = old != 0
        && lens[old] == len
        && if len == LONG {
            long_word(&inline16[old], spelling) == bytes
        } else {
            inline16[old] == entry
        };
    let code = if same {
        if len == LONG {
            if memoized {
                spelling.truncate(start);
            } else {
                spelling.pop();
            }
        }
        old as u32
    } else {
        let code = lens.len() as u32;
        inline16.push(entry);
        lens.push(len);
        contents_ht[index] = code;
        code
    };
    pairs_ht[slot] = key;
    pairs_ht[slot + 1] = code;
    code
}

#[derive(Default, Clone, Debug)]
pub struct BlockMetrics {
    pub n: usize,
    pub maximal_runs: usize,
    pub m0: usize,
    pub m: usize,
    pub ns: usize,
    pub open_nodes: usize,
    pub steps: usize,
    pub bands: usize,
    pub words: usize,
    pub welded_runs: usize,
    pub welded_rows: usize,
    pub absorbed_runs: usize,
    pub absorbed_rows: usize,
    pub used_u16_links: bool,
    pub used_wide_nodes: bool,
    pub spelling_bytes: usize,
    pub dict_bytes: usize,
    pub edges_bytes: usize,
    pub next16_bytes: usize,
    pub arena_peak_bytes: usize,
    pub hot_walk_bytes: usize,
    pub premerge_ns: u64,
    pub elim_ns: u64,
    pub wire_ns: u64,
    pub walk_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkLayout {
    /// Always packed u32 `(code << bits) | next` (4 bytes/row; 16-bit next + 16-bit code when m <= 65536).
    Packed32,
    /// When m <= 65536 and words <= 65536, use split `next16: Vec<u16>` (2*m bytes) + `code16: Vec<u16>` (2*m bytes).
    Split16,
}

#[derive(Default)]
pub struct OpenMergeEngine {
    pub plan: MergePlan,
    image_order: Vec<u32>,
    arena: Vec<u32>,
    stack: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    edges32: Vec<u32>,
    extra32: Vec<u32>,
    next16: Vec<u16>,
    code16: Vec<u16>,
    /// For M2/M3: 256-row directory mapping m0-rank -> kept index.
    m0_dir: Vec<u32>,
    /// Deduplication table for welded words.
    contents_ht: Vec<u32>,
    pairs_ht: Vec<u32>,
    /// Walk scratch (8-lane buffers).
    lane_out: Vec<Vec<u8>>,
    visited: Vec<u64>,
}

impl OpenMergeEngine {
    pub fn decode_block(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        mode: MergeMode,
        layout: LinkLayout,
        out: &mut Vec<u8>,
        time_stages: bool,
    ) -> BlockMetrics {
        let t0 = if time_stages { crate::thread_cpu_ns() } else { 0 };
        self.plan.build(records, n as u32, p, mode);
        let t1 = if time_stages { crate::thread_cpu_ns() } else { 0 };

        let ns = self.plan.strips.len();
        let m0 = self.plan.m0;
        let m = self.plan.m;
        let wide_nodes = 3 * ns + 3 > NARROW_NODES;

        let (open_nodes, steps, cursors, arena_peak_words) = if wide_nodes {
            self.induce::<Wide>(n as u32, m0)
        } else {
            self.induce::<Narrow>(n as u32, m0)
        };
        let t2 = if time_stages { crate::thread_cpu_ns() } else { 0 };

        let (bits, wide_codes, used_u16) = self.wire(cursors, layout);
        let t3 = if time_stages { crate::thread_cpu_ns() } else { 0 };

        self.walk_and_spell(n, m as usize, self.plan.mark as usize, bits, wide_codes, used_u16, out);
        let t4 = if time_stages { crate::thread_cpu_ns() } else { 0 };

        let words = self.lens.len();
        let spelling_bytes = self.spelling.len();
        let dict_bytes = spelling_bytes + self.inline16.len() * INLINE + self.lens.len();
        let edges_bytes = if used_u16 {
            4 * m as usize
        } else {
            4 * (m as usize + if wide_codes { m as usize } else { 0 })
        };
        let next16_bytes = if m <= 65_536 { 2 * m as usize } else { 4 * m as usize };
        let hot_walk_bytes = edges_bytes + dict_bytes;

        BlockMetrics {
            n,
            maximal_runs: self.plan.maximal_runs,
            m0: m0 as usize,
            m: m as usize,
            ns,
            open_nodes,
            steps,
            bands: self.bands.len(),
            words,
            welded_runs: self.plan.welded_runs,
            welded_rows: self.plan.welded_rows,
            absorbed_runs: self.plan.absorbed_runs,
            absorbed_rows: self.plan.absorbed_rows,
            used_u16_links: m <= 65_536 && words <= 65_536,
            used_wide_nodes: wide_nodes,
            spelling_bytes,
            dict_bytes,
            edges_bytes,
            next16_bytes,
            arena_peak_bytes: arena_peak_words * 4,
            hot_walk_bytes,
            premerge_ns: t1.saturating_sub(t0),
            elim_ns: t2.saturating_sub(t1),
            wire_ns: t3.saturating_sub(t2),
            walk_ns: t4.saturating_sub(t3),
        }
    }

    fn induce<L: Links>(&mut self, n: u32, m0: u32) -> (usize, usize, [usize; 256], usize) {
        let strips: &[StripSpec] = &self.plan.strips;
        let ns = strips.len();
        let mut thick_per_byte = [0u32; 256];
        for s in strips {
            thick_per_byte[usize::from(s.byte)] += 1;
        }
        let mut write = starts(thick_per_byte);
        self.image_order.clear();
        self.image_order.resize(ns, 0);
        for (i, s) in strips.iter().enumerate() {
            let a = usize::from(s.byte);
            self.image_order[write[a] as usize] = i as u32;
            write[a] += 1;
        }

        let most = 3 * ns + 3;
        let init_words = (L::STRIDE + RULE) * most;
        if self.arena.len() < init_words {
            self.arena.resize(init_words, 0);
        }

        let mut e = Elim::<L> {
            a: &mut self.arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0u32;
        for s in strips {
            e.node(s.width, literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0u32, 0u32); 2], [(0u32, 0u32); 2]);
        let mut x = 0u32;
        for (i, s) in strips.iter().enumerate() {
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
        for &idx in &self.image_order {
            let s = strips[idx as usize];
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], idx + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        let open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let base = L::STRIDE * e.nodes as usize;
        let mut top = base;
        let nodes = e.nodes;
        let (mut remaining, mut steps) = (n, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;

        loop {
            let mut e = Elim::<L> {
                a: &mut self.arena,
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
            let done = if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps)
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps)
            };
            top = e.top;
            if done {
                e.assign_bottom(m0);
                break;
            }
            let room = if spirals { SPIRAL_RULES * RULE } else { RULE };
            grow(&mut self.arena, top + room);
        }

        // Seal bands + dictionary.
        self.bands.clear();
        self.spelling.clear();
        self.inline16.clear();
        self.lens.clear();
        for c in 0u16..256 {
            let mut b = [0u8; INLINE];
            b[0] = c as u8;
            self.inline16.push(b);
            self.lens.push(1);
        }
        self.pairs_ht.clear();
        self.pairs_ht.resize(2 * 1024, 0);
        self.contents_ht.clear();
        self.contents_ht.resize(4096, 0);

        let mut e = Elim::<L> {
            a: &mut self.arena,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };

        let mut cursors = [0usize; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut rem_in_node = if id != 0 { e.width(id) } else { 0 };
        let mut dst_cur = if id != 0 { e.bottom(id) } else { 0 };
        let mut end = 0u32;

        for a in 0..256 {
            cursors[a] = self.bands.len();
            let mut need = self.plan.thin_m0[a];
            while need > 0 {
                let take = need.min(rem_in_node);
                let handle = e.word(id);
                let code = intern_handle(
                    &mut e,
                    handle,
                    a as u8,
                    &mut self.pairs_ht,
                    &mut self.contents_ht,
                    &mut self.stack,
                    &mut self.spelling,
                    &mut self.inline16,
                    &mut self.lens,
                );
                end += take;
                self.bands.push(Band::new(end, dst_cur, code));
                need -= take;
                rem_in_node -= take;
                dst_cur += take;
                if rem_in_node == 0 {
                    id = L::next(e.a, id, 0);
                    if id != 0 {
                        rem_in_node = e.width(id);
                        dst_cur = e.bottom(id);
                    }
                }
            }
        }
        debug_assert_eq!(end, m0);
        (open_nodes, steps, cursors, top)
    }

    /// Intern `dict_word(base_code) ++ extra_bytes` into the dictionary (used by M2/M3 1:1 welded chains).
    fn intern_welded(&mut self, base_code: u32, extra: &[u8]) -> u32 {
        let base_len = self.lens[base_code as usize];
        let total_len = if base_len == LONG {
            long_word(&self.inline16[base_code as usize], &self.spelling).len() + extra.len()
        } else {
            base_len as usize + extra.len()
        };
        let (entry, len, start) = if total_len <= INLINE {
            let mut buf = self.inline16[base_code as usize];
            let bl = base_len as usize;
            buf[bl..bl + extra.len()].copy_from_slice(extra);
            (buf, total_len as u8, 0usize)
        } else {
            let start = self.spelling.len();
            if base_len == LONG {
                let slot = self.inline16[base_code as usize];
                let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                let e = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                self.spelling.extend_from_within(s..e);
            } else {
                let buf = self.inline16[base_code as usize];
                self.spelling.extend_from_slice(&buf[..base_len as usize]);
            }
            self.spelling.extend_from_slice(extra);
            (long_slot(start as u32, self.spelling.len() as u32), LONG, start)
        };
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let mask = self.contents_ht.len() - 1;
        let index = spelling_hash(&entry, len, bytes) as usize & mask;
        let old = self.contents_ht[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                long_word(&self.inline16[old], &self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };
        if same {
            if len == LONG {
                self.spelling.truncate(start);
            }
            old as u32
        } else {
            let code = self.lens.len() as u32;
            self.inline16.push(entry);
            self.lens.push(len);
            self.contents_ht[index] = code;
            code
        }
    }

    fn build_m0_dir(&mut self) {
        let m0 = self.plan.m0 as usize;
        let buckets = (m0 >> 4) + 2;
        self.m0_dir.clear();
        self.m0_dir.resize(buckets, 0);
        let mut ki = 0usize;
        let kept = &self.plan.kept;
        for b in 0..buckets {
            let target = (b << 4) as u32;
            while ki + 1 < kept.len() && kept[ki].j0 + kept[ki].width <= target {
                ki += 1;
            }
            self.m0_dir[b] = ki as u32;
        }
    }

    fn wire(&mut self, mut cursors: [usize; 256], layout: LinkLayout) -> (u32, bool, bool) {
        let m = self.plan.m as usize;
        let has_weld = self.plan.welded_runs > 0;

        // If has_weld, build exact (j0, shift) lookup so m0 -> m mapping is O(1) per span.
        let mut kept_jnew: Vec<u32> = Vec::new();
        if has_weld {
            self.build_m0_dir();
            kept_jnew.reserve(self.plan.kept.len());
            let mut acc = 0u32;
            for k in &self.plan.kept {
                kept_jnew.push(acc);
                acc += k.width;
            }
        }

        let bits = (u32::BITS - (m as u32 - 1).leading_zeros()).max(1);
        let max_inline_code = (u32::MAX >> bits) as usize;

        let mut bucket_end = [0usize; 256];
        for a in 0..255 {
            bucket_end[a] = cursors[a + 1];
        }
        bucket_end[255] = self.bands.len();

        let try_u16 = layout == LinkLayout::Split16 && m <= 65_536 && self.lens.len() <= 65_536 && !has_weld;
        let mut wide_codes = self.lens.len() - 1 > max_inline_code;

        if try_u16 {
            if self.next16.len() < m {
                self.next16.resize(m, 0);
            }
            if self.code16.len() < m {
                self.code16.resize(m, 0);
            }
            let mut j = 0u32;
            for ki in 0..self.plan.kept.len() {
                let k = self.plan.kept[ki];
                let a = usize::from(k.byte);
                let mut z = k.z0;
                let end = z + k.width;
                while z < end {
                    let ci = cursors[a];
                    let b = self.bands[ci];
                    let bend = b.end();
                    let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                    let span = (end.min(bend) - z) as usize;
                    let dest = (b.dst() + (z - bstart)) as usize;
                    let bcode = b.code() as u16;
                    self.code16[dest..dest + span].fill(bcode);
                    let mut val = j as u16;
                    for e in &mut self.next16[dest..dest + span] {
                        *e = val;
                        val = val.wrapping_add(1);
                    }
                    j += span as u32;
                    z += span as u32;
                    cursors[a] += usize::from(z == bend);
                }
            }
            return (bits, false, true);
        }

        if self.edges32.len() < m {
            self.edges32.resize(m, 0);
        }
        self.extra32.clear();
        if wide_codes {
            self.extra32.resize(m, 0);
        }

        if !has_weld {
            let mut j = 0u32;
            for ki in 0..self.plan.kept.len() {
                let k = self.plan.kept[ki];
                let a = usize::from(k.byte);
                let mut z = k.z0;
                let end = z + k.width;
                while z < end {
                    let ci = cursors[a];
                    let b = self.bands[ci];
                    let bend = b.end();
                    let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                    let span = (end.min(bend) - z) as usize;
                    let dest = (b.dst() + (z - bstart)) as usize;
                    let bcode = b.code();
                    let pack = if wide_codes { 0 } else { bcode << bits };
                    if wide_codes {
                        self.extra32[dest..dest + span].fill(bcode);
                    }
                    let mut val = pack | j;
                    for e in &mut self.edges32[dest..dest + span] {
                        *e = val;
                        val = val.wrapping_add(1);
                    }
                    j += span as u32;
                    z += span as u32;
                    cursors[a] += usize::from(z == bend);
                }
            }
            (bits, wide_codes, false)
        } else {
            // M2 / M3 welded path: `z0` can be out-of-order within byte `a`, and `dest0` maps via m0_dir.
            let mut j = 0u32;
            for ki in 0..self.plan.kept.len() {
                let k = self.plan.kept[ki];
                let a = usize::from(k.byte);
                let lo = cursors[a];
                let hi = bucket_end[a];
                let mut z = k.z0;
                let end = z + k.width;
                // Binary search first band in [lo, hi) with b.end() > z.
                let mut ci = lo + self.bands[lo..hi].partition_point(|b| b.end() <= z);
                while z < end {
                    let b = self.bands[ci];
                    let bend = b.end();
                    let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                    let span = (end.min(bend) - z) as usize;
                    let dest0 = b.dst() + (z - bstart);
                    // Map dest0 (0..m0) -> dest (0..m) in O(1) via m0_dir!
                    let mut dk = self.m0_dir[(dest0 >> 4) as usize] as usize;
                    while dk + 1 < self.plan.kept.len()
                        && self.plan.kept[dk].j0 + self.plan.kept[dk].width <= dest0
                    {
                        dk += 1;
                    }
                    let dest = (kept_jnew[dk] + (dest0 - self.plan.kept[dk].j0)) as usize;

                    let bcode = if k.word_len == 1 {
                        b.code()
                    } else {
                        let off = k.word_off as usize;
                        let len = k.word_len as usize;
                        // Copy extra bytes to tiny stack buffer or pass slice:
                        // Note: cannot borrow self.plan.weld_bytes while mutably borrowing self in intern_welded.
                        let mut tmp = [0u8; 64];
                        let extra_len = len - 1;
                        if extra_len <= 64 {
                            tmp[..extra_len].copy_from_slice(&self.plan.weld_bytes[off + 1..off + len]);
                            self.intern_welded(b.code(), &tmp[..extra_len])
                        } else {
                            let extra_vec = self.plan.weld_bytes[off + 1..off + len].to_vec();
                            self.intern_welded(b.code(), &extra_vec)
                        }
                    };

                    if !wide_codes && (bcode as usize) > max_inline_code {
                        // Promote existing edges32 to wide_codes!
                        let mask = (1u32 << bits) - 1;
                        self.extra32.resize(m, 0);
                        for idx in 0..m {
                            let e = self.edges32[idx];
                            self.extra32[idx] = e >> bits;
                            self.edges32[idx] = e & mask;
                        }
                        wide_codes = true;
                    }
                    let pack = if wide_codes { 0 } else { bcode << bits };
                    if wide_codes {
                        self.extra32[dest..dest + span].fill(bcode);
                    }
                    let mut val = pack | j;
                    for e in &mut self.edges32[dest..dest + span] {
                        *e = val;
                        val = val.wrapping_add(1);
                    }
                    j += span as u32;
                    z += span as u32;
                    ci += 1;
                }
            }
            // If Split16 requested and fits, copy into next16/code16 so walk measures split u16!
            if layout == LinkLayout::Split16 && m <= 65_536 && !wide_codes && self.lens.len() <= 65_536 {
                if self.next16.len() < m {
                    self.next16.resize(m, 0);
                }
                if self.code16.len() < m {
                    self.code16.resize(m, 0);
                }
                let mask = (1u32 << bits) - 1;
                for i in 0..m {
                    let e = self.edges32[i];
                    self.next16[i] = (e & mask) as u16;
                    self.code16[i] = (e >> bits) as u16;
                }
                return (bits, false, true);
            }
            (bits, wide_codes, false)
        }
    }

    #[inline(always)]
    fn emit_code(&self, code: usize, out: &mut Vec<u8>) {
        let len = self.lens[code];
        if len == 1 {
            out.push(self.inline16[code][0]);
        } else if len != LONG {
            out.extend_from_slice(&self.inline16[code][..len as usize]);
        } else {
            out.extend_from_slice(long_word(&self.inline16[code], &self.spelling));
        }
    }

    fn walk_and_spell(
        &mut self,
        n: usize,
        m: usize,
        mark: usize,
        bits: u32,
        wide_codes: bool,
        used_u16: bool,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        out.reserve(n);

        // Use 8-lane walk for blocks with m >= 256 and !wide_codes; exact 1-lane otherwise (or on short cycle).
        if m >= 256 && !wide_codes {
            if self.walk_8lane(n, m, mark, bits, used_u16, out) {
                return;
            }
            out.clear();
        }

        // Exact 1-lane walk (handles arbitrary cycle lengths including short/periodic cycles!).
        let mask = (1u32 << bits) - 1;
        let mut cur = mark;
        while out.len() < n {
            let (code, next) = if used_u16 {
                (self.code16[cur] as usize, self.next16[cur] as usize)
            } else if wide_codes {
                (self.extra32[cur] as usize, self.edges32[cur] as usize)
            } else {
                let e = self.edges32[cur];
                ((e >> bits) as usize, (e & mask) as usize)
            };
            let rem = n - out.len();
            let len = self.lens[code];
            if len == 1 {
                out.push(self.inline16[code][0]);
            } else if len != LONG {
                let take = (len as usize).min(rem);
                out.extend_from_slice(&self.inline16[code][..take]);
            } else {
                let w = long_word(&self.inline16[code], &self.spelling);
                let take = w.len().min(rem);
                out.extend_from_slice(&w[..take]);
            }
            cur = next;
        }
    }

    /// 8-lane forward pointer-chase + spelling (safe Rust).
    /// Returns `true` if the single cycle of length `m` was reconstructed to exact length `n`,
    /// or `false` to fall back to 1-lane (e.g., short/multi-cycle periodic block).
    fn walk_8lane(
        &mut self,
        n: usize,
        m: usize,
        mark: usize,
        bits: u32,
        used_u16: bool,
        out: &mut Vec<u8>,
    ) -> bool {
        const L: usize = 8;
        let stride = m / L;
        let mut starts = [0usize; L];
        starts[0] = mark;
        for k in 1..L {
            let s = (mark + k * stride) % m;
            starts[k] = s;
        }
        // Check distinct starts
        for i in 0..L {
            for j in (i + 1)..L {
                if starts[i] == starts[j] {
                    return false;
                }
            }
        }

        let words_needed = (m + 63) / 64;
        if self.visited.len() < words_needed {
            self.visited.resize(words_needed, 0);
        }
        self.visited[..words_needed].fill(0);
        for &s in &starts {
            self.visited[s >> 6] |= 1u64 << (s & 63);
        }

        if self.lane_out.len() < L {
            self.lane_out.resize_with(L, Vec::new);
        }
        for k in 0..L {
            self.lane_out[k].clear();
        }

        let mut cur = starts;
        let mut active = [true; L];
        let mut n_active = L;
        let mut ended_at = [usize::MAX; L];
        let mut total_steps = 0usize;
        let mask = (1u32 << bits) - 1;

        // Run all 8 lanes in lockstep while all 8 are active (maximizing MLP!).
        if used_u16 {
            let next16 = &self.next16[..m];
            let code16 = &self.code16[..m];
            let lens = &self.lens;
            let inline16 = &self.inline16;
            let spelling = &self.spelling;
            while n_active == L && total_steps <= m {
                let mut codes = [0usize; L];
                let mut nxts = [0usize; L];
                for k in 0..L {
                    let c = cur[k];
                    codes[k] = code16[c] as usize;
                    nxts[k] = next16[c] as usize;
                }
                for k in 0..L {
                    let code = codes[k];
                    let len = lens[code];
                    if len == 1 {
                        self.lane_out[k].push(inline16[code][0]);
                    } else if len != LONG {
                        self.lane_out[k].extend_from_slice(&inline16[code][..len as usize]);
                    } else {
                        self.lane_out[k].extend_from_slice(long_word(&inline16[code], spelling));
                    }
                    let nx = nxts[k];
                    let bit = 1u64 << (nx & 63);
                    if (self.visited[nx >> 6] & bit) != 0 {
                        active[k] = false;
                        ended_at[k] = nx;
                        n_active -= 1;
                    } else {
                        self.visited[nx >> 6] |= bit;
                        cur[k] = nx;
                    }
                }
                total_steps += L;
            }
            // Drain remaining active lanes.
            while n_active > 0 && total_steps <= m {
                for k in 0..L {
                    if !active[k] {
                        continue;
                    }
                    let c = cur[k];
                    let code = code16[c] as usize;
                    let nx = next16[c] as usize;
                    let len = lens[code];
                    if len == 1 {
                        self.lane_out[k].push(inline16[code][0]);
                    } else if len != LONG {
                        self.lane_out[k].extend_from_slice(&inline16[code][..len as usize]);
                    } else {
                        self.lane_out[k].extend_from_slice(long_word(&inline16[code], spelling));
                    }
                    total_steps += 1;
                    let bit = 1u64 << (nx & 63);
                    if (self.visited[nx >> 6] & bit) != 0 {
                        active[k] = false;
                        ended_at[k] = nx;
                        n_active -= 1;
                    } else {
                        self.visited[nx >> 6] |= bit;
                        cur[k] = nx;
                    }
                }
            }
        } else {
            let edges = &self.edges32[..m];
            let lens = &self.lens;
            let inline16 = &self.inline16;
            let spelling = &self.spelling;
            while n_active == L && total_steps <= m {
                let mut es = [0u32; L];
                for k in 0..L {
                    es[k] = edges[cur[k]];
                }
                for k in 0..L {
                    let e = es[k];
                    let code = (e >> bits) as usize;
                    let nx = (e & mask) as usize;
                    let len = lens[code];
                    if len == 1 {
                        self.lane_out[k].push(inline16[code][0]);
                    } else if len != LONG {
                        self.lane_out[k].extend_from_slice(&inline16[code][..len as usize]);
                    } else {
                        self.lane_out[k].extend_from_slice(long_word(&inline16[code], spelling));
                    }
                    let bit = 1u64 << (nx & 63);
                    if (self.visited[nx >> 6] & bit) != 0 {
                        active[k] = false;
                        ended_at[k] = nx;
                        n_active -= 1;
                    } else {
                        self.visited[nx >> 6] |= bit;
                        cur[k] = nx;
                    }
                }
                total_steps += L;
            }
            while n_active > 0 && total_steps <= m {
                for k in 0..L {
                    if !active[k] {
                        continue;
                    }
                    let e = edges[cur[k]];
                    let code = (e >> bits) as usize;
                    let nx = (e & mask) as usize;
                    let len = lens[code];
                    if len == 1 {
                        self.lane_out[k].push(inline16[code][0]);
                    } else if len != LONG {
                        self.lane_out[k].extend_from_slice(&inline16[code][..len as usize]);
                    } else {
                        self.lane_out[k].extend_from_slice(long_word(&inline16[code], spelling));
                    }
                    total_steps += 1;
                    let bit = 1u64 << (nx & 63);
                    if (self.visited[nx >> 6] & bit) != 0 {
                        active[k] = false;
                        ended_at[k] = nx;
                        n_active -= 1;
                    } else {
                        self.visited[nx >> 6] |= bit;
                        cur[k] = nx;
                    }
                }
            }
        }

        if total_steps != m {
            return false;
        }
        // Stitch lanes starting from lane 0 (which starts at `mark`).
        let mut lane_idx = 0usize;
        let mut used = [false; L];
        let mut stitched = 0usize;
        while !used[lane_idx] {
            used[lane_idx] = true;
            out.extend_from_slice(&self.lane_out[lane_idx]);
            stitched += 1;
            let target = ended_at[lane_idx];
            if target == mark {
                break;
            }
            let Some(next_lane) = starts.iter().position(|&s| s == target) else {
                return false;
            };
            lane_idx = next_lane;
        }
        stitched == L && out.len() == n
    }
}
