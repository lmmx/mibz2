#![forbid(unsafe_code)]

use crate::CpuClock;

/// Inline short-word buffer width (matches shipped `src/open.rs`).
pub const INLINE: usize = 16;
pub const LONG: u8 = 0xFF;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const RULE: usize = 4;
const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// Uniform thick threshold: eliminate all maximal runs with width > limit.
    Uniform(u32),
    /// Doubly-isolated thin runs over base `limit`: I_L(R) ⊆ H_0 and I_F(R) ⊆ G_0 (0 thick contact).
    Iso { base: u32, min_w: u32 },
    /// F-side zero-split thin runs over base `limit`: I_F(R) ⊆ G_0 (0 thick splits on F-side).
    FThin { base: u32, min_w: u32 },
    /// L-side zero-split thin runs over base `limit`: I_L(R) ⊆ H_0 (0 incoming thick strips).
    LThin { base: u32, min_w: u32 },
    /// Width-gated non-shattering: w >= min_w, 0 interior thick boundaries crossed, and any hit thick strip has width <= max_thick_w.
    NonShatter {
        base: u32,
        min_w: u32,
        max_thick_w: u32,
    },
    /// Split-budgeted: w >= min_w and at most `max_splits` new thick-strip cuts on F-side.
    SplitBudget {
        base: u32,
        min_w: u32,
        max_splits: u32,
    },
}

impl Policy {
    pub fn name(self) -> String {
        match self {
            Policy::Uniform(l) => format!("U{l}"),
            Policy::Iso { base, min_w } => {
                if base == 16 && min_w == 1 {
                    "S_iso".to_string()
                } else {
                    format!("S_iso_L{base}_w{min_w}")
                }
            }
            Policy::FThin { base, min_w } => match (base, min_w) {
                (16, 1) => "S_fthin".to_string(),
                (16, w) => format!("S_fthin_w{w}"),
                (8, 1) => "S_fthin_L8".to_string(),
                (b, w) => format!("S_fthin_L{b}_w{w}"),
            },
            Policy::LThin { base, min_w } => {
                if base == 16 && min_w == 1 {
                    "S_lthin".to_string()
                } else {
                    format!("S_lthin_L{base}_w{min_w}")
                }
            }
            Policy::NonShatter {
                base,
                min_w,
                max_thick_w,
            } => {
                if base == 16 && min_w == 2 && max_thick_w == 64 {
                    "S_nonshat_w2".to_string()
                } else {
                    format!("S_nonshat_L{base}_w{min_w}_T{max_thick_w}")
                }
            }
            Policy::SplitBudget {
                base,
                min_w,
                max_splits,
            } => {
                if base == 16 && min_w == 2 && max_splits == 1 {
                    "S_w2_b1".to_string()
                } else {
                    format!("S_b{max_splits}_L{base}_w{min_w}")
                }
            }
        }
    }

    pub fn base_limit(self) -> u32 {
        match self {
            Policy::Uniform(l) => l,
            Policy::Iso { base, .. }
            | Policy::FThin { base, .. }
            | Policy::LThin { base, .. }
            | Policy::NonShatter { base, .. }
            | Policy::SplitBudget { base, .. } => base,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct EngineStats {
    pub n: usize,
    pub runs: usize,
    pub base_thick: usize,
    pub promoted_runs: usize,
    pub promoted_rows: usize,
    pub strips: usize,
    pub retained: usize,
    pub open_nodes: usize,
    pub steps: usize,
    pub rules: usize,
    pub bands: usize,
    pub dict_words: usize,
    pub non_literal_bands: usize,
    pub one_use_bands: usize,
    pub unit_work: usize,
    pub thick_area: usize,
    pub spelling_bytes: usize,
    pub longest_word: usize,
    pub wide_edges: bool,
    pub used_4lane: bool,
    pub spirals: bool,
    /// Theorem 1 verification counter: number of base thick strips split on F-side by promoted runs.
    pub promoted_f_splits: usize,
    /// Number of base thick strips whose F-image overlapped a promoted run on L-side.
    pub promoted_l_overlaps: usize,
    pub select_ns: u64,
    pub endpoint_ns: u64,
    pub wire_ns: u64,
    pub walk_ns: u64,
}

#[derive(Clone, Copy)]
struct MaxRun {
    pos: u32,
    width: u32,
    rank: u32,
    byte: u8,
    /// 0 = base thin, 1 = base thick, 2 = pinned primary mark
    kind: u8,
    promote: bool,
}

#[derive(Clone, Copy)]
struct Strip {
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
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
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

#[inline(always)]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut out = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        out[a] = sum;
        sum += counts[a];
    }
    out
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
    let start = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

fn begin_inline(cap: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    let total = 256 + cap;
    if inline16.capacity() < total {
        inline16.reserve(total - inline16.capacity());
    }
    if lens.capacity() < total {
        lens.reserve(total - lens.capacity());
    }
    for b in 0..=255u8 {
        let mut arr = [0u8; INLINE];
        arr[0] = b;
        inline16.push(arr);
        lens.push(1);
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

#[inline(always)]
fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u32 {
    if len != LONG {
        let lo = u64::from_le_bytes(entry[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(entry[8..16].try_into().unwrap());
        let h = (lo ^ hi.rotate_left(7)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        ((h >> 32) ^ h ^ u64::from(len)) as u32
    } else {
        let mut h = (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for &b in bytes.iter().take(16) {
            h = (h.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        for &b in bytes.iter().rev().take(8) {
            h = (h.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        ((h >> 32) ^ h) as u32
    }
}

struct Dictionary<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
    /// Stage 2 rescue lever: skip `contents` hash lookup/insert for width-1 bands.
    skip_u1_dedup: bool,
}

impl Dictionary<'_> {
    fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline16.push(entry);
        self.lens.push(len);
        code
    }

    fn code<L: Links>(&mut self, e: &mut Elim<L>, handle: u32, byte: u8, width: u32) -> u32 {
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
        if self.contents.is_empty() || (self.skip_u1_dedup && width == 1) {
            let code = self.insert(entry, len);
            if !self.pairs.is_empty() && !(self.skip_u1_dedup && width == 1) {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            return code;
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
            if len == LONG && memoized {
                self.spelling.truncate(start);
            }
            old as u32
        } else {
            let code = self.insert(entry, len);
            self.contents[index] = code;
            code
        };
        if !self.pairs.is_empty() {
            self.pairs[slot] = key;
            self.pairs[slot + 1] = code;
        }
        code
    }
}

fn grow(buf: &mut Vec<u32>, need: usize) {
    let target = (buf.len().saturating_mul(2)).max(need + 65_536);
    buf.resize(target, 0);
}

#[derive(Default)]
struct LanesArena {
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
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

fn lanes_walk(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    wide: bool,
    arena: &mut LanesArena,
    out: &mut Vec<u8>,
) -> bool {
    let m = edges.len() as u32;
    if m < MIN_ROWS {
        return false;
    }
    if !wide && lens.len() - 1 > ((u32::MAX >> 1) >> bits) as usize {
        return false;
    }
    let mask = (1u32 << bits) - 1;
    let mut anchors = [0u32; ANCHORS];
    for (k, a) in anchors.iter_mut().enumerate() {
        let row = (mark + ((k as u64 * u64::from(m)) / ANCHORS as u64) as u32) % m;
        *a = row;
    }
    // Check anchors distinct.
    for i in 0..ANCHORS {
        for j in (i + 1)..ANCHORS {
            if anchors[i] == anchors[j] {
                return false;
            }
        }
    }
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n + INLINE {
        out.reserve(n + INLINE - out.capacity());
    }

    let mut active = [
        Lane {
            slab: arena.take_slab(),
            j: anchors[0],
            off: 0,
            seg: 0,
        },
        Lane {
            slab: arena.take_slab(),
            j: anchors[1],
            off: 0,
            seg: 1,
        },
        Lane {
            slab: arena.take_slab(),
            j: anchors[2],
            off: 0,
            seg: 2,
        },
        Lane {
            slab: arena.take_slab(),
            j: anchors[3],
            off: 0,
            seg: 3,
        },
    ];
    let mut next_seg = LANES;
    let mut ended = [false; LANES];
    let mut ends = [0u32; ANCHORS];
    let mut tail_span = [(0u32, 0u16); ANCHORS];
    let mut steps = 0usize;
    let mut bad = false;

    #[inline(always)]
    fn write_word(
        lane: &mut Lane,
        code: usize,
        inline: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
        out: &mut Vec<u8>,
        chunk_seg: &mut Vec<u8>,
        n: usize,
        bad: &mut bool,
    ) {
        let len = lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            let mut word = if len == LONG {
                long_word(&inline[code], spelling)
            } else {
                &inline[code][..usize::from(len)]
            };
            loop {
                let o = usize::from(lane.off);
                let take = word.len().min(SLAB - o);
                lane.slab[o..o + take].copy_from_slice(&word[..take]);
                let next_o = o + take;
                lane.off = next_o as u16;
                word = &word[take..];
                if next_o == SLAB {
                    if out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
                        *bad = true;
                        lane.off = 0;
                        return;
                    }
                    out.extend_from_slice(&*lane.slab);
                    chunk_seg.push(lane.seg);
                    lane.off = 0;
                }
                if word.is_empty() {
                    return;
                }
            }
        }
    }

    // Take the first step off each initial anchor (whose own TAG is set).
    for lane in &mut active {
        let j = lane.j as usize;
        let e = edges[j] & !TAG;
        let code = if wide {
            extra[j] as usize
        } else {
            (e >> bits) as usize
        };
        lane.j = e & mask;
        write_word(
            lane,
            code,
            inline,
            lens,
            spelling,
            out,
            &mut arena.chunk_seg,
            n,
            &mut bad,
        );
        steps += 1;
    }

    loop {
        if bad || steps > m as usize {
            bad = true;
            break;
        }
        // Check if any lane hit an anchor.
        let mut any_hit = false;
        for (idx, lane) in active.iter().enumerate() {
            if !ended[idx] && (edges[lane.j as usize] & TAG) != 0 {
                any_hit = true;
            }
        }
        if !any_hit {
            if !ended[0] && !ended[1] && !ended[2] && !ended[3] {
                let e0 = edges[active[0].j as usize];
                let e1 = edges[active[1].j as usize];
                let e2 = edges[active[2].j as usize];
                let e3 = edges[active[3].j as usize];
                if (e0 | e1 | e2 | e3) & TAG == 0 {
                    for (lane, e) in active.iter_mut().zip([e0, e1, e2, e3]) {
                        let code = if wide {
                            extra[lane.j as usize] as usize
                        } else {
                            (e >> bits) as usize
                        };
                        lane.j = e & mask;
                        write_word(
                            lane,
                            code,
                            inline,
                            lens,
                            spelling,
                            out,
                            &mut arena.chunk_seg,
                            n,
                            &mut bad,
                        );
                    }
                    steps += 4;
                    continue;
                }
            }
            let mut active_cnt = 0;
            for (idx, lane) in active.iter_mut().enumerate() {
                if ended[idx] {
                    continue;
                }
                active_cnt += 1;
                let j = lane.j as usize;
                let e = edges[j];
                if (e & TAG) != 0 {
                    continue;
                }
                let code = if wide {
                    extra[j] as usize
                } else {
                    (e >> bits) as usize
                };
                lane.j = e & mask;
                write_word(
                    lane,
                    code,
                    inline,
                    lens,
                    spelling,
                    out,
                    &mut arena.chunk_seg,
                    n,
                    &mut bad,
                );
                steps += 1;
            }
            if active_cnt == 0 {
                break;
            }
            continue;
        }

        let mut all_done = true;
        for (idx, lane) in active.iter_mut().enumerate() {
            if ended[idx] {
                continue;
            }
            if (edges[lane.j as usize] & TAG) != 0 {
                let seg = lane.seg as usize;
                ends[seg] = lane.j;
                let o = usize::from(lane.off);
                if let Some(span) = arena.push_tail(&lane.slab[..o]) {
                    tail_span[seg] = span;
                } else {
                    bad = true;
                    break;
                }
                lane.off = 0;
                if next_seg < ANCHORS {
                    let s = next_seg;
                    next_seg += 1;
                    lane.seg = s as u8;
                    lane.j = anchors[s];
                    let j = lane.j as usize;
                    let e = edges[j] & !TAG;
                    let code = if wide {
                        extra[j] as usize
                    } else {
                        (e >> bits) as usize
                    };
                    lane.j = e & mask;
                    write_word(
                        lane,
                        code,
                        inline,
                        lens,
                        spelling,
                        out,
                        &mut arena.chunk_seg,
                        n,
                        &mut bad,
                    );
                    steps += 1;
                    all_done = false;
                } else {
                    ended[idx] = true;
                }
            } else {
                all_done = false;
            }
        }
        if all_done {
            break;
        }
    }

    // Clear anchor tags before returning or falling back.
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    // Verify full single cycle visiting all ANCHORS segments starting at anchor 0 (= mark).
    let mut seg_order = [0usize; ANCHORS];
    if !bad && steps == m as usize {
        let mut cur = 0usize;
        let mut seen = [false; ANCHORS];
        for slot in &mut seg_order {
            if seen[cur] {
                bad = true;
                break;
            }
            seen[cur] = true;
            *slot = cur;
            let end_row = ends[cur];
            if let Some(next_idx) = anchors.iter().position(|&a| a == end_row) {
                cur = next_idx;
            } else {
                bad = true;
                break;
            }
        }
        if cur != 0 {
            bad = true;
        }
    } else {
        bad = true;
    }

    let total_chunks = arena.chunk_seg.len();
    let total_tail: usize = tail_span.iter().map(|&(_, l)| usize::from(l)).sum();
    if !bad && total_chunks * SLAB + total_tail != n {
        bad = true;
    }

    let [l0, l1, l2, l3] = active;
    if bad {
        arena.return_slab(l0.slab);
        arena.return_slab(l1.slab);
        arena.return_slab(l2.slab);
        arena.return_slab(l3.slab);
        return false;
    }

    // In-place chunk permutation into cycle order using l0.slab as scratch.
    let mut seg_rank = [0usize; ANCHORS];
    for (rank, &seg) in seg_order.iter().enumerate() {
        seg_rank[seg] = rank;
    }
    let mut seg_counts = [0usize; ANCHORS];
    for &s in &arena.chunk_seg {
        seg_counts[seg_rank[usize::from(s)]] += 1;
    }
    let mut seg_starts = [0usize; ANCHORS];
    let mut acc = 0usize;
    for r in 0..ANCHORS {
        seg_starts[r] = acc;
        acc += seg_counts[r];
    }
    let mut write_idx = seg_starts;
    arena.order.resize(total_chunks, 0);
    for (chunk_i, &s) in arena.chunk_seg.iter().enumerate() {
        let r = seg_rank[usize::from(s)];
        let dst = write_idx[r];
        write_idx[r] += 1;
        arena.order[dst] = chunk_i as u16;
    }
    arena.visited.clear();
    arena.visited.resize(total_chunks, false);
    let mut tmp = l0.slab;
    for start in 0..total_chunks {
        if arena.visited[start] {
            continue;
        }
        let src0 = arena.order[start] as usize;
        if src0 == start {
            arena.visited[start] = true;
            continue;
        }
        tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
        let mut cur = start;
        loop {
            arena.visited[cur] = true;
            let src = arena.order[cur] as usize;
            if src == start {
                out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(&*tmp);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, cur * SLAB);
            cur = src;
        }
    }

    // Backward shift inserting segment tails.
    out.resize(n, 0);
    let mut dst_end = n;
    for r in (0..ANCHORS).rev() {
        let seg = seg_order[r];
        let (toff, tlen) = tail_span[seg];
        let tlen = usize::from(tlen);
        if tlen > 0 {
            dst_end -= tlen;
            let toff = toff as usize;
            out[dst_end..dst_end + tlen].copy_from_slice(&arena.tails[toff..toff + tlen]);
        }
        let cnt = seg_counts[r];
        if cnt > 0 {
            let bytes = cnt * SLAB;
            let src_start = seg_starts[r] * SLAB;
            dst_end -= bytes;
            if dst_end != src_start {
                out.copy_within(src_start..src_start + bytes, dst_end);
            }
        }
    }
    debug_assert_eq!(dst_end, 0);

    arena.return_slab(tmp);
    arena.return_slab(l1.slab);
    arena.return_slab(l2.slab);
    arena.return_slab(l3.slab);
    true
}

fn emit_scalar(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    wide: bool,
    out: &mut Vec<u8>,
) {
    let mask = (1u32 << bits) - 1;
    out.clear();
    out.resize(n + INLINE, 0);
    let mut j = mark;
    let mut pos = 0usize;
    while pos < n {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let len = lens[code];
        if len != LONG {
            let l = usize::from(len);
            if pos + INLINE <= out.len() {
                out[pos..pos + INLINE].copy_from_slice(&inline[code]);
            } else {
                let take = l.min(n - pos);
                out[pos..pos + take].copy_from_slice(&inline[code][..take]);
            }
            pos += l;
        } else {
            let w = long_word(&inline[code], spelling);
            let take = w.len().min(n - pos);
            out[pos..pos + take].copy_from_slice(&w[..take]);
            pos += take;
        }
        if j == mark && pos < n {
            // Periodic short cycle: repeat period `pos` to length `n`.
            let period = pos;
            while pos < n {
                let take = period.min(n - pos);
                out.copy_within(0..take, pos);
                pos += take;
            }
            break;
        }
    }
    out.truncate(n);
}

#[derive(Default)]
pub struct SelectiveOpenEngine {
    runs: Vec<MaxRun>,
    sym_run_idx: Vec<u32>,
    base_thick_l: Vec<(u32, u32)>,
    base_thick_f: Vec<(u32, u32)>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    stack: Vec<u32>,
    lanes: LanesArena,
    pub skip_u1_dedup: bool,
}

impl SelectiveOpenEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Run selective Open inversion directly from `mibz2::runs::Runs::records()`.
    /// Produces exact pre-RLE1 bytes in `out` (length `n`) for any valid or arbitrary BWT column.
    pub fn invert_records(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        policy: Policy,
        out: &mut Vec<u8>,
    ) -> EngineStats {
        self.invert_records_timed(records, n, p, policy, out, None)
    }

    pub fn invert_records_timed(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        policy: Policy,
        out: &mut Vec<u8>,
        mut clock: Option<&mut CpuClock>,
    ) -> EngineStats {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let n32 = n as u32;
        let base_limit = policy.base_limit();
        let min_w = match policy {
            Policy::Uniform(_) => u32::MAX,
            Policy::Iso { min_w, .. }
            | Policy::FThin { min_w, .. }
            | Policy::LThin { min_w, .. }
            | Policy::NonShatter { min_w, .. }
            | Policy::SplitBudget { min_w, .. } => min_w,
        };
        let t_sel = clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);

        // Step 1: Merge capped <=127 run records into maximal runs, isolating `p` as a pinned singleton.
        self.runs.clear();
        let mut counts = [0u32; 256];
        let mut pos = 0u32;
        let mut i = 0usize;
        let mut orig_maximal_runs = 0usize;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 255);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 255);
                i += 1;
            }
            orig_maximal_runs += 1;
            let is_base_thick = w > base_limit;
            let end = pos + w;
            let a = usize::from(c);
            let r0 = counts[a];
            if pos <= p && p < end {
                if pos < p {
                    let lw = p - pos;
                    self.runs.push(MaxRun {
                        pos,
                        width: lw,
                        rank: r0,
                        byte: c,
                        kind: u8::from(is_base_thick),
                        promote: false,
                    });
                }
                self.runs.push(MaxRun {
                    pos: p,
                    width: 1,
                    rank: r0 + (p - pos),
                    byte: c,
                    kind: 2, // pinned primary mark
                    promote: false,
                });
                if p + 1 < end {
                    let rw = end - (p + 1);
                    self.runs.push(MaxRun {
                        pos: p + 1,
                        width: rw,
                        rank: r0 + (p + 1 - pos),
                        byte: c,
                        kind: u8::from(is_base_thick),
                        promote: false,
                    });
                }
            } else {
                self.runs.push(MaxRun {
                    pos,
                    width: w,
                    rank: r0,
                    byte: c,
                    kind: u8::from(is_base_thick),
                    promote: false,
                });
            }
            counts[a] = r0 + w;
            pos = end;
        }
        debug_assert_eq!(pos, n32);
        let first = starts(counts);

        // Step 2: Candidate-filtered O(r_cand) topology-selective classification.
        let mut base_thick_cnt = 0usize;
        let mut promoted_runs = 0usize;
        let mut promoted_rows = 0usize;
        let mut promoted_f_splits = 0usize;
        let mut promoted_l_overlaps = 0usize;

        match policy {
            Policy::Uniform(_) => {
                for r in &self.runs {
                    if r.kind == 1 {
                        base_thick_cnt += 1;
                    }
                }
            }
            _ => {
                let need_l_sweep = matches!(policy, Policy::Iso { .. } | Policy::LThin { .. });
                let need_f_sweep = !matches!(policy, Policy::LThin { .. });
                self.base_thick_l.clear();
                let mut sym_cand_counts = [0u32; 256];
                let mut sym_thick_counts = [0u32; 256];
                let mut total_cands = 0usize;

                for r in &self.runs {
                    if r.kind == 1 {
                        self.base_thick_l.push((r.pos, r.pos + r.width));
                        if need_l_sweep {
                            sym_thick_counts[usize::from(r.byte)] += 1;
                        }
                    } else if r.kind == 0 && r.width >= min_w {
                        sym_cand_counts[usize::from(r.byte)] += 1;
                        total_cands += 1;
                    }
                }
                base_thick_cnt = self.base_thick_l.len();

                if need_l_sweep {
                    let mut sym_thick_off = starts(sym_thick_counts);
                    self.base_thick_f.resize(base_thick_cnt, (0, 0));
                    for r in &self.runs {
                        if r.kind == 1 {
                            let a = usize::from(r.byte);
                            let to = first[a] + r.rank;
                            self.base_thick_f[sym_thick_off[a] as usize] = (to, to + r.width);
                            sym_thick_off[a] += 1;
                        }
                    }
                    let mut fi = 0usize;
                    let n_tf = self.base_thick_f.len();
                    for r in &mut self.runs {
                        if r.kind != 0 || r.width < min_w {
                            continue;
                        }
                        let lo = r.pos;
                        let hi = lo + r.width;
                        while fi < n_tf && self.base_thick_f[fi].1 <= lo {
                            fi += 1;
                        }
                        let l_hits = fi < n_tf && self.base_thick_f[fi].0 < hi;
                        r.promote = !l_hits;
                    }
                }

                if need_f_sweep && total_cands > 0 {
                    let mut sym_cand_off = starts(sym_cand_counts);
                    let sym_cand_starts = sym_cand_off;
                    self.sym_run_idx.resize(total_cands, 0);
                    for (idx, r) in self.runs.iter().enumerate() {
                        if r.kind == 0 && r.width >= min_w {
                            let a = usize::from(r.byte);
                            self.sym_run_idx[sym_cand_off[a] as usize] = idx as u32;
                            sym_cand_off[a] += 1;
                        }
                    }

                    let mut ti = 0usize;
                    let n_tl = self.base_thick_l.len();
                    for a in 0..256 {
                        let b_start = sym_cand_starts[a] as usize;
                        let b_end = sym_cand_off[a] as usize;
                        if b_start == b_end {
                            continue;
                        }
                        let c_base = first[a];
                        for &ridx in &self.sym_run_idx[b_start..b_end] {
                            let r = &mut self.runs[ridx as usize];
                            let to = c_base + r.rank;
                            let to_end = to + r.width;
                            while ti < n_tl && self.base_thick_l[ti].1 <= to {
                                ti += 1;
                            }
                            let mut k = ti;
                            let mut overlaps = 0u32;
                            let mut splits = 0u32;
                            let mut max_hit_w = 0u32;
                            let mut interior_bounds = 0u32;
                            while k < n_tl && self.base_thick_l[k].0 < to_end {
                                let (tlo, thi) = self.base_thick_l[k];
                                overlaps += 1;
                                max_hit_w = max_hit_w.max(thi - tlo);
                                splits += u32::from(tlo < to && to < thi)
                                    + u32::from(tlo < to_end && to_end < thi);
                                if tlo > to && tlo < to_end {
                                    interior_bounds += 1;
                                }
                                if thi > to && thi < to_end {
                                    interior_bounds += 1;
                                }
                                k += 1;
                            }
                            let l_isolated = r.promote;
                            let choose = match policy {
                                Policy::Iso { .. } => l_isolated && overlaps == 0,
                                Policy::FThin { .. } => overlaps == 0,
                                Policy::NonShatter { max_thick_w, .. } => {
                                    interior_bounds == 0
                                        && (overlaps == 0
                                            || (overlaps == 1 && max_hit_w <= max_thick_w))
                                }
                                Policy::SplitBudget { max_splits, .. } => splits <= max_splits,
                                Policy::LThin { .. } | Policy::Uniform(_) => false,
                            };
                            r.promote = choose;
                            if choose {
                                promoted_runs += 1;
                                promoted_rows += r.width as usize;
                                promoted_f_splits += splits as usize;
                                if need_l_sweep && !l_isolated {
                                    promoted_l_overlaps += 1;
                                }
                            }
                        }
                    }
                } else if matches!(policy, Policy::LThin { .. }) {
                    // For pure LThin, `r.promote` is already set by the L-side sweep above!
                    // Count promoted runs/rows directly (and compute f_splits only if desired).
                    for r in &self.runs {
                        if r.kind == 0 && r.promote {
                            promoted_runs += 1;
                            promoted_rows += r.width as usize;
                        }
                    }
                }
            }
        }

        // Step 3: Materialise strip header and retained counts (`thin[a]`, `m`, `mark`).
        let mut thin = [0u32; 256];
        let mut thick_cnt = [0u32; 256];
        let mut ns = 0usize;
        let mut m = 0u32;
        let mut mark = 0u32;
        for r in &self.runs {
            let is_elim = r.kind == 1 || (r.kind == 0 && r.promote);
            if is_elim {
                ns += 1;
                thick_cnt[usize::from(r.byte)] += 1;
            } else {
                if r.kind == 2 {
                    mark = m;
                }
                m += r.width;
                thin[usize::from(r.byte)] += r.width;
            }
        }
        assert!(m > 0);
        let t_ep = clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        let select_ns = t_ep.saturating_sub(t_sel);

        // Step 4: Interval-exchange elimination (`endpoint.rs` exact mechanics).
        let most = 3 * ns + 3;
        let use_narrow = most <= NARROW_NODES;
        let stride = if use_narrow {
            Narrow::STRIDE
        } else {
            Wide::STRIDE
        };
        let need = 4 * ns + stride * most + 4096 + (m as usize);
        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }
        let mut write = starts(thick_cnt);
        let mut si = 0usize;
        for r in &self.runs {
            let is_elim = r.kind == 1 || (r.kind == 0 && r.promote);
            if is_elim {
                let a = usize::from(r.byte);
                let to = first[a] + r.rank;
                self.edges[3 * si] = r.pos;
                self.edges[3 * si + 1] = to;
                self.edges[3 * si + 2] = (r.width << 8) | u32::from(r.byte);
                self.edges[3 * ns + write[a] as usize] = si as u32;
                write[a] += 1;
                si += 1;
            }
        }
        debug_assert_eq!(si, ns);

        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve(48 * 1024);
        }

        let mut stats = EngineStats {
            n,
            runs: orig_maximal_runs,
            base_thick: base_thick_cnt,
            promoted_runs,
            promoted_rows,
            strips: ns,
            retained: m as usize,
            promoted_f_splits,
            promoted_l_overlaps,
            select_ns,
            ..EngineStats::default()
        };

        let mut cursors = if use_narrow {
            self.run_induced::<Narrow>(ns, n32, &thin, &mut stats, most)
        } else {
            self.run_induced::<Wide>(ns, n32, &thin, &mut stats, most)
        };
        stats.bands = self.bands.len();
        stats.dict_words = self.lens.len();
        stats.spelling_bytes = self.spelling.len();
        let t_wire = clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        stats.endpoint_ns = t_wire.saturating_sub(t_ep);

        // Step 5: Wire forward edges over retained rows (`m`).
        let bits = (u32::BITS - (m.saturating_sub(1)).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        stats.wide_edges = wide;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        let mut stream = starts(thin);
        let mut j = 0u32;
        for r in &self.runs {
            let is_elim = r.kind == 1 || (r.kind == 0 && r.promote);
            if is_elim {
                continue;
            }
            let a = usize::from(r.byte);
            let mut z = stream[a];
            let end = z + r.width;
            while z < end {
                let ci = cursors[a];
                let b = self.bands[ci];
                let bend = b.end();
                let bstart = if ci == 0 {
                    0
                } else {
                    self.bands[ci - 1].end()
                };
                let span = (end.min(bend) - z) as usize;
                let dest = (b.dst() + (z - bstart)) as usize;
                let bcode = b.code();
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    self.extra[dest..dest + span].fill(bcode);
                }
                let mut value = pack | j;
                for e in &mut self.edges[dest..dest + span] {
                    *e = value;
                    value = value.wrapping_add(1);
                }
                j += span as u32;
                z += span as u32;
                cursors[a] += usize::from(z == bend);
            }
            stream[a] = end;
        }
        debug_assert_eq!(j, m);
        let t_walk = clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        stats.wire_ns = t_walk.saturating_sub(t_wire);

        // Step 6: 4-lane bounded-slab walk (with exact scalar fallback for small/periodic blocks).
        let used_4lane = lanes_walk(
            &mut self.edges[..m as usize],
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            n,
            mark,
            bits,
            wide,
            &mut self.lanes,
            out,
        );
        if !used_4lane {
            emit_scalar(
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                wide,
                out,
            );
        }
        stats.used_4lane = used_4lane;
        let t_end = clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        stats.walk_ns = t_end.saturating_sub(t_walk);
        stats
    }

    fn run_induced<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut EngineStats,
        most: usize,
    ) -> [usize; 256] {
        let nodes_words = L::STRIDE * most;
        if self.edges.len() < 4 * ns + nodes_words + 16_384 {
            self.edges.resize(4 * ns + nodes_words + 16_384, 0);
        }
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
        let mut widest = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let (mut remaining, mut steps) = (n, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes) = (e.base, e.top, e.nodes);
            grow(&mut self.edges, 4 * ns + top + SPIRAL_RULES * RULE);
            e = Elim {
                a: &mut self.edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;
        e.assign_bottom(stats.retained as u32);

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
            skip_u1_dedup: self.skip_u1_dedup,
        };
        let mut cursors = [0usize; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                if node_word != 0 {
                    let grade = node_word >> ID_BITS;
                    let height = if grade == SATURATED {
                        e.len(node_word & ID_MASK)
                    } else {
                        grade
                    } as usize;
                    stats.non_literal_bands += 1;
                    stats.thick_area += width as usize * height;
                    if width == 1 {
                        stats.one_use_bands += 1;
                        stats.unit_work += height;
                    }
                    stats.longest_word = stats.longest_word.max(height);
                }
                let code = dictionary.code(&mut e, node_word, a as u8, width);
                self.bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(k, stats.retained as u32);
        cursors
    }
}

/// Convert raw L-column bytes into capped <=127 `u16` run records (identical to `mibz2::runs::Runs`).
pub fn column_to_records(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c && (j - i) < 127 {
            j += 1;
        }
        recs.push((u16::from(c) << 8) | ((j - i) as u16));
        i = j;
    }
    recs
}

/// Exact forward-Psi reference inverse (identical to bzip2 `TVector` and `OpenCells` on all
/// primitive, periodic, and arbitrary non-BWT columns).
pub fn dense_lf_inverse(l: &[u8], p: usize) -> Vec<u8> {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut c = starts(counts);
    let mut psi = vec![0u32; n];
    for (i, &b) in l.iter().enumerate() {
        let a = usize::from(b);
        let f_pos = c[a] as usize;
        c[a] += 1;
        psi[f_pos] = i as u32;
    }
    let mut out = Vec::with_capacity(n);
    let mut cur = p;
    for _ in 0..n {
        cur = psi[cur] as usize;
        out.push(l[cur]);
    }
    out
}
