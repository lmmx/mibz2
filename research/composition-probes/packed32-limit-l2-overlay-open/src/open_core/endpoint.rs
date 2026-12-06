//! Zero-RSS `#![forbid(unsafe_code)]` unpacked AoS6 endpoint induction (`OverlaidAos6`)
//! supporting BOTH:
//! - **M1 (`induced_aos6_p32`)**: Direct `PackedWord32` (`[u8; 32]`, byte 31 = `len` in `1..=31`
//!   or `LONG = 0xFF`) emission inside the dictionary with `INLINE_P32 = 31` — zero `inline16`,
//!   zero `lens`, zero post-hoc `build_words32`, and zero `17..=31 B` words written to `spelling`.
//! - **Control (`induced_aos6_inline16`)**: Matched `#2391`/`#2434` `inline16 + lens` emission
//!   followed by post-hoc `build_words32` for exact M1 ablation.

#![forbid(unsafe_code)]

use super::{
    begin_inline, begin_words32, long_slot, long_slot_8, long_word, Band, Kernel, Strip, INLINE,
    LONG,
};

const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;

pub(super) const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

// Node layout: [prev0, next0, prev1, next1, width, word] (24 bytes, contiguous in 1 cache line)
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

#[derive(Default)]
pub(super) struct Endpoint {
    stack: Vec<u32>,
}

impl Endpoint {
    pub(super) fn scratch_bytes(&self) -> usize {
        4 * self.stack.capacity()
    }
}

#[cold]
fn grow(a: &mut Vec<u32>, need: usize) {
    let to = (need + 16_383) & !16_383;
    if a.capacity() < to {
        a.reserve_exact(to - a.len());
    }
    a.resize(to, 0);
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
            let (x, y) = (sent[P0], sent[P1]);
            let (xi, yi) = (x as usize, y as usize);
            let (nx, ny) = (self.nodes[xi], self.nodes[yi]);
            let (aw, bw) = (nx[WD], ny[WD]);
            if SPIRALS && x != y {
                if aw > bw && ny[P1] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(nx[WR], q);
                    let word = self.join(head, ny[WR]);
                    self.nodes[yi][WR] = word;
                    self.nodes[xi][WD] = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && nx[P0] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(ny[WR], q);
                    let word = self.join(nx[WR], tail);
                    self.nodes[xi][WR] = word;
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
            let word = self.join(nx[WR], ny[WR]);
            if aw <= bw {
                self.pop_tail0(xi);
                self.insert0(y, x);
                self.nodes[xi][WR] = word;
                if aw == bw {
                    self.cut0(yi);
                    self.pop_tail1(yi);
                } else {
                    self.nodes[yi][WD] = bw - w;
                }
            } else {
                self.pop_tail1(yi);
                self.insert1(x, y);
                self.nodes[yi][WR] = word;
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

    /// Expand a `16..=30 B` rule directly into a `[u8; 32]` slot with ZERO `spelling` writes
    /// and ZERO mutation of `rule[3]` (while still reading any previously memoized child).
    #[inline]
    fn append_small(
        &self,
        word: u32,
        stack: &mut Vec<u32>,
        spelling: &[u8],
        dst: &mut [u8; 32],
    ) -> usize {
        stack.clear();
        stack.push(word);
        let mut pos = 0usize;
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dst[pos] = (id - 1) as u8;
                pos += 1;
            } else {
                let rule = self.rules[(id - 257) as usize];
                let tag = rule[3];
                if tag >> 28 == 0 {
                    let bytes = (u128::from(rule[0])
                        | (u128::from(rule[1]) << 32)
                        | (u128::from(rule[2]) << 64)
                        | (u128::from(tag & 0x00ff_ffff) << 96))
                        .to_le_bytes();
                    let n = (tag >> 24) as usize;
                    dst[pos..pos + n].copy_from_slice(&bytes[..n]);
                    pos += n;
                } else if tag == u32::MAX {
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let n = rule[2] as usize;
                    dst[pos..pos + n].copy_from_slice(&spelling[start..start + n]);
                    pos += n;
                }
            }
        }
        pos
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

    /// M1: Direct `PackedWord32` emission (`[u8; 32]`, byte 31 = `len` in `1..=31` or `0xFF`).
    #[inline(always)]
    fn inline_word_p32(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> [u8; 32] {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let mut slot = [0u8; 32];
            let bytes = self.short_payload(id).to_le_bytes();
            slot[..16].copy_from_slice(&bytes);
            slot[height] = byte;
            slot[31] = (height + 1) as u8;
            slot
        } else if height < 31 {
            let mut slot = [0u8; 32];
            let written = self.append_small(id, stack, spelling, &mut slot);
            debug_assert_eq!(written, height);
            slot[written] = byte;
            slot[31] = (written + 1) as u8;
            slot
        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            let mut slot = [0u8; 32];
            slot[..8].copy_from_slice(&long_slot_8(start, spelling.len() as u32));
            slot[31] = LONG;
            slot
        }
    }

    /// Matched `#2391`/`#2434` `inline16` emission (`INLINE = 16`).
    #[inline(always)]
    fn inline_word_16(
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
}

#[inline(always)]
fn spelling_hash_16(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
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
fn spelling_hash_p32(slot: &[u8; 32], bytes: &[u8]) -> u64 {
    let len = slot[31];
    let (low, high, middle) = if len == LONG {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
    } else {
        let w0 = u64::from_le_bytes(slot[0..8].try_into().unwrap());
        let w1 = u64::from_le_bytes(slot[8..16].try_into().unwrap());
        let w2 = u64::from_le_bytes(slot[16..24].try_into().unwrap());
        let w3 = u64::from_le_bytes(slot[24..32].try_into().unwrap());
        (w0 ^ w2.rotate_left(17), w1 ^ w3.rotate_left(41), 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

struct AosDictionaryP32<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    words32: &'a mut Vec<[u8; 32]>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl AosDictionaryP32<'_> {
    #[inline(always)]
    fn code(&mut self, e: &mut AosElim<'_>, handle: u32, byte: u8) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot_idx = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot_idx] == key {
            return self.pairs[slot_idx + 1];
        }
        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= 31 && e.rules[(id - 257) as usize][3] != u32::MAX;
        let entry = e.inline_word_p32(handle, byte, self.stack, self.spelling);
        let len = entry[31];
        if self.contents.is_empty() {
            return self.insert(entry);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash_p32(&entry, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && if len == LONG {
                let w = &self.words32[old];
                w[31] == LONG && long_word(&w[..8], self.spelling) == bytes
            } else {
                self.words32[old] == entry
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
            let code = self.insert(entry);
            self.contents[index] = code;
            code
        };
        self.pairs[slot_idx] = key;
        self.pairs[slot_idx + 1] = code;
        code
    }

    #[inline(always)]
    fn insert(&mut self, entry: [u8; 32]) -> u32 {
        let code = self.words32.len() as u32;
        self.words32.push(entry);
        code
    }
}

struct AosDictionary16<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl AosDictionary16<'_> {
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
        let memoized =
            handle >> ID_BITS >= INLINE as u32 && e.rules[(id - 257) as usize][3] != u32::MAX;
        let (entry, len) = e.inline_word_16(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash_16(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                long_word(&self.inline16[old][..8], self.spelling) == bytes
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

    #[inline(always)]
    fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline16.push(entry);
        self.lens.push(len);
        code
    }
}

impl Kernel {
    #[inline(always)]
    pub(super) fn nodes_most(ns: usize) -> usize {
        3 * ns + 3
    }

    pub(super) fn arena_words_aos6(ns: usize, m: usize) -> usize {
        let most = Self::nodes_most(ns);
        let nodes_words = 6 * most;
        (4 * ns + nodes_words + most * RULE).max(m)
    }

    fn run_elim_in_edges(edges: &mut Vec<u32>, ns: usize, n: u32, m: u32) -> (usize, usize, u32) {
        let most = Self::nodes_most(ns);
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
        (most, e.top, e.len)
    }

    /// M1: Direct `PackedWord32` induction (`zero inline16`, `zero lens`, `zero build_words32`).
    #[inline(never)]
    pub(super) fn induced_aos6_p32(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        let (most, top, len) = Self::run_elim_in_edges(&mut self.edges, ns, n, m);
        let nodes_words = 6 * most;
        const PAIR_WORDS: usize = 2 * 1024;
        const CACHE_WORDS: usize = PAIR_WORDS + 4096;
        let live_len = nodes_words + top * RULE;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            words32,
            ..
        } = self;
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
        let mut dictionary = AosDictionaryP32 {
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
        cursors
    }

    /// Control: Matched `#2391`/`#2434` `inline16 + lens` induction.
    #[inline(never)]
    pub(super) fn induced_aos6_inline16(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        let (most, top, len) = Self::run_elim_in_edges(&mut self.edges, ns, n, m);
        let nodes_words = 6 * most;
        const PAIR_WORDS: usize = 2 * 1024;
        const CACHE_WORDS: usize = PAIR_WORDS + 4096;
        let live_len = nodes_words + top * RULE;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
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
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut dictionary = AosDictionary16 {
            pairs,
            contents,
            inline16,
            lens,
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
        cursors
    }
}
