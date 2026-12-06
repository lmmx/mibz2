//! Eliminate the open complement with an auxiliary interval exchange.
//! Its prefix contains terminal coordinates only. All narrow-run wiring is absent.
//!
//! **Where its state lives** (the Wormhole line's memory diet, W1,
//! `docs/journal/2026-11-21-wormhole-cycle5-pigeonhole-chaitin-synthesis.md` on
//! `research/carbon-wormhole`): the elimination's nodes and rules are dead before the kernel's
//! `edges` is first written, so they are kept in `edges`' own buffer, as `u32` words, and
//! `edges` is then written over them. A node is four words when every node id fits in 16 bits
//! (`Narrow`: a side's `prev` and `next` links in one word, then its width and
//! word), six otherwise (`Wide`). The two lists are linked as the nodes are made, with no
//! staging lists. After the elimination a node's side-1 links, read once more by the walk
//! along the bottom, give way to its bottom coordinate.
use super::{begin_inline, Band, Counts, Kernel, Strip, INLINE, LONG};

/// A node's links in the arena
trait Links {
    /// `u32` words a node takes
    const STRIDE: usize;
    /// The word that holds a node's bottom coordinate once the elimination is done (one of
    /// its side-1 links, read before it is written)
    const BOTTOM: usize;
    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

/// Every node id below 2^16: four words a node, a word per side (`prev` in its low half,
/// `next` in its high half), then the width and the word
struct Narrow;
/// Any node id: six words a node, `prev` and `next` per side, then the width and the word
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

/// The node count up to which `Narrow` links serve: ids 0..=65535
const NARROW_NODES: usize = 1 << 16;

/// Four arena words hold either 15 payload bytes plus a length byte, or
/// two child ids, their combined length and a tagged spelling offset. An
/// unexpanded long rule has the sentinel u32::MAX in the offset field.
const RULE: usize = 4;

// Only live node handles carry a length. Rule children remain plain ids. Each
// ordinary step consumes at least one row and makes at most one rule. A spiral
// of q steps consumes at least q rows and makes at most 2q rules by squaring,
// so every id is at most 256 + 2 * 900_000 and fits in the low 22 bits.
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;

fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

/// The width certificate's line (the Mechanisms line's cycle 19, Theorem 19.2a,
/// `docs/journal/2026-11-21-carbon-cycle19-unified-synthesis.md` on
/// `research/carbon-word-transport`): no step of the elimination widens a node, so a run of
/// steps that peels one node against the same partner (a spiral) takes fewer steps than the
/// widest node is wide. A block whose nodes are all at most this wide runs the plain loop;
/// a wider one runs the loop that contracts each spiral into one step (`eliminate::<true>`).
pub(super) const CERTIFIED_WIDTH: u32 = 32_768;
/// The rules one contracted spiral may make: a power by squaring (two a bit of the count,
/// which is below 2^20) and the join after it
const SPIRAL_RULES: usize = 2 * 20 + 1;

/// The elimination's scratch kept outside `edges`: the stack of `append`
#[derive(Default)]
pub(super) struct Endpoint {
    stack: Vec<u32>,
    /// (test only) make every elimination take `Wide` links
    #[cfg(test)]
    pub(super) force_wide: bool,
    /// (test only) start every elimination with no room for a rule, so that the arena grows
    #[cfg(test)]
    pub(super) tight: bool,
    /// (test only) make every elimination contract its spirals (`Some(true)`) or run the
    /// plain loop (`Some(false)`), whatever its widths
    #[cfg(test)]
    pub(super) spirals: Option<bool>,
    /// (test only) poison a region of `edges` at a point of the construction (`Clobber`)
    #[cfg(test)]
    pub(super) clobber: Clobber,
}

/// (test only) where the lifetime tests poison `edges` (`mux.rs`): after each region's last
/// read, which the output must not see, or (the controls) before it, which it must
#[cfg(test)]
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub(super) enum Clobber {
    #[default]
    None,
    /// the image order, once the node lists are made (dead)
    OrderAfterNodes,
    /// the image order, once written and before the node lists are made (live: a control)
    OrderBeforeNodes,
    /// all of `edges`, once the bands are made and before the wiring (dead)
    AllBeforeWire,
    /// the arena, once the elimination is done and before the bands are read off it (live:
    /// a control)
    ArenaBeforeBands,
}

impl Endpoint {
    /// Heap capacity kept outside `edges`, in bytes (only the small `append` stack).
    pub(super) fn scratch_bytes(&self) -> usize {
        4 * self.stack.capacity()
    }

    /// (test only) the scratch it keeps, in bytes (its nodes and rules are in `edges`)
    #[cfg(test)]
    pub(super) fn scratch(&self) -> usize {
        self.scratch_bytes()
    }
}

/// The elimination over an arena: `STRIDE` words per node from 0, then `RULE` words per rule
/// from `base` to `top`. The arena is `edges`' buffer, whose length only grows, so neither the
/// nodes nor the edges after them are filled first. (A slice, not the `Vec`: its pointer and
/// length stay in registers across the stores.)
struct Elim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

/// The arena to `need` words at least: doubled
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
    /// A node's bottom coordinate, once the elimination is done (in a side-1 link's word)
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    /// Assign exclusive prefix sums from both ends of side 1. Narrow nodes
    /// reuse both links for the coordinate, so read both links before writing.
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

    /// A new node, its links unset
    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    /// Append `id` to a list on `side` whose last node is `*tail` (0: the list is empty, and
    /// `*head` is set)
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

    /// The circular list on `side` through the sentinel: `first`'s nodes, then `second`'s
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

    /// The successor of a tail is the sentinel on this side.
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

    /// The low 120 bits are in spelling order. The length byte is metadata.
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

    /// `word` repeated `q` times (`q > 0`), by squaring: at most `SPIRAL_RULES - 1` rules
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

    /// The elimination's steps until `remaining` is 0 (true), or until the arena has no room
    /// for a rule (false: it is grown, and the elimination resumed). With `SPIRALS` (the
    /// blocks the width certificate leaves out), a spiral's steps are taken as one:
    /// - the side-0 node `x` wider than the side-1 node `y` that follows it on side 1: each
    ///   step leaves both lists as they were, prepends `x`'s word to `y`'s and takes `y`'s
    ///   width off `x`'s, while `x` stays the wider. Its `q = (aw - 1) / bw` steps give `y`
    ///   the word `x^q y` and `x` the width `aw - q bw`.
    /// - `x` narrower than `y`, which `x` follows on side 0: each step appends `y`'s word to
    ///   `x`'s and takes `x`'s width off `y`'s, for `q = (bw - 1) / aw` steps: `x y^q`, and
    ///   `y` the width `bw - q aw`.
    ///
    /// The lists, the widths and the words' spellings are exactly the plain loop's (its rules
    /// are fewer); the steps are counted as the plain loop's.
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

    /// An excursion followed by its retained byte. Only long words occupy
    /// spelling, so memoized offsets always refer to permanent bytes.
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
            (super::long_slot(start, spelling.len() as u32), LONG)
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

/// Two direct-mapped tables in the dead edge arena. The first compares both
/// the rule id and the retained byte. The second compares the word itself.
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
                super::long_word(&self.inline16[old], self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };
        let code = if same {
            // Fresh child memo entries may point into this expansion. Preserve
            // those bytes until the arena is retired.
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

/// A cache collision only evicts a candidate. Sharing requires equal length and bytes.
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

impl Kernel {
    /// The most nodes `ns` strips make: a node per strip, at most one gap before each strip
    /// and one after the last, on each side, and the sentinel
    fn nodes_most(ns: usize) -> usize {
        3 * ns + 3
    }

    /// Whether the elimination of `ns` strips takes `Wide` links
    pub(super) fn wide(&self, ns: usize) -> bool {
        #[cfg(test)]
        let wide = Self::nodes_most(ns) > NARROW_NODES || self.endpoint.force_wide;
        #[cfg(not(test))]
        let wide = Self::nodes_most(ns) > NARROW_NODES;
        wide
    }

    /// The words `edges` is sized to for the induced construction of `ns` strips and `m`
    /// retained rows: packed strips and image order (`4 * ns` words), then the arena for the
    /// nodes and as many rules (the blocks make about one a node; more grow it); and at least
    /// the `m` edges written over them all
    pub(super) fn arena_words(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + (stride + RULE) * Self::nodes_most(ns)).max(m)
    }

    /// Arena words for zero-RSS safe-Rust unpacked SoA overlay inside `edges`:
    /// `4 * ns` header + `6 * most` unpacked node arrays (`prev0/next0/prev1/next1/width/word`)
    /// + `RULE * most` initial rule space, floored at `m` (already allocated for `edges`).
    pub(super) fn arena_words_soa(&self, ns: usize, m: usize) -> usize {
        (4 * ns + (6 + RULE) * Self::nodes_most(ns)).max(m)
    }

    /// Arena words for 16B cache-line-aligned `Aos4` (`[u32; 4]` packed `u16` links) overlay inside
    /// `edges`: `4 * ns` header + `(4 + RULE) * most`, falling back to `arena_words_soa` when
    /// `most > NARROW_NODES` (`65_535`).
    pub(super) fn arena_words_aos4(&self, ns: usize, m: usize) -> usize {
        let most = Self::nodes_most(ns);
        if most > NARROW_NODES {
            self.arena_words_soa(ns, m)
        } else {
            (4 * ns + (4 + RULE) * most).max(m)
        }
    }

    pub(super) fn induced(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> [usize; 256] {
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        #[cfg(test)]
        if endpoint.tight {
            edges.truncate(4 * ns + nodes_words);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        #[cfg(test)]
        if endpoint.clobber == Clobber::OrderBeforeNodes {
            image_order.fill(0xA5A5_A5A5);
        }
        let mut e = Elim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        // the widest node, for the width certificate (`CERTIFIED_WIDTH`)
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
            widest = widest.max(s.width);
        }
        // the lists, as the nodes are made: on side 0 the image gaps (its terminals) then the
        // domain order, on side 1 the domain gaps then the image order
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
        // the image order is dead from here: the arena may be grown over it, and `edges` is
        // written over both
        #[cfg(test)]
        if endpoint.clobber == Clobber::OrderAfterNodes {
            image_order.fill(0xA5A5_A5A5);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        // the rules follow the nodes made
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let (mut remaining, mut steps) = (n, 0);
        #[cfg(test)]
        let spirals = endpoint.spirals.unwrap_or(widest > CERTIFIED_WIDTH);
        #[cfg(not(test))]
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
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
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;
        #[cfg(test)]
        if endpoint.clobber == Clobber::ArenaBeforeBands {
            e.a[..e.top].fill(0xA5A5_A5A5);
        }

        e.assign_bottom(stats.retained as u32);
        // After elimination the strip/order prefix and unused arena tail are
        // available for two direct-mapped caches. Small blocks need neither.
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
        let mut dictionary = Dictionary {
            pairs,
            contents,
            inline16,
            lens,
            spelling,
            stack: &mut endpoint.stack,
        };
        let mut cursors = [0; 256];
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
                // (the port's) every band takes a row at least, so the loop always ends; a wrong
                // construction panics here rather than looping (the mutation check's finding)
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                if node_word != 0 {
                    let grade = node_word >> ID_BITS;
                    let height = if grade == SATURATED {
                        e.len(node_word & ID_MASK)
                    } else {
                        grade
                    } as usize;
                    stats.words += 1;
                    stats.copies += width as usize;
                    stats.traced += height;
                    stats.thick_area += width as usize * height;
                    stats.unit_work += usize::from(width == 1) * height;
                    stats.longest = stats.longest.max(height);
                }
                let code = dictionary.code(&mut e, node_word, a as u8);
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
}

/// Zero-RSS `#![forbid(unsafe_code)]` unpacked SoA endpoint induction overlaid directly
/// inside the already-allocated `edges` buffer (no separate heap arrays, no bitfield shifts
/// or masks, monomorphized side-0/side-1 links, no dead `Counts` updates).
mod soa_overlay {
    use super::super::{begin_inline, long_slot, long_word, Band, Kernel, Strip, INLINE, LONG};
    use super::{
        grow, literal, spelling_hash, CERTIFIED_WIDTH, ID_BITS, ID_MASK, RULE, SATURATED,
        SPIRAL_RULES,
    };

    struct SoaElim<'a> {
        prev0: &'a mut [u32],
        next0: &'a mut [u32],
        prev1: &'a mut [u32],
        next1: &'a mut [u32],
        width: &'a mut [u32],
        word: &'a mut [u32],
        rules: &'a mut [u32],
        top: usize,
        nodes: u32,
    }

    impl<'a> SoaElim<'a> {
        #[inline(always)]
        fn from_arena(arena: &'a mut [u32], most: usize, top: usize, nodes: u32) -> Self {
            let (prev0, rest) = arena.split_at_mut(most);
            let (next0, rest) = rest.split_at_mut(most);
            let (prev1, rest) = rest.split_at_mut(most);
            let (next1, rest) = rest.split_at_mut(most);
            let (width, rest) = rest.split_at_mut(most);
            let (word, rules) = rest.split_at_mut(most);
            SoaElim {
                prev0,
                next0,
                prev1,
                next1,
                width,
                word,
                rules,
                top,
                nodes,
            }
        }

        #[inline(always)]
        fn node(&mut self, w: u32, wd: u32) -> u32 {
            let id = self.nodes;
            self.nodes += 1;
            let idx = id as usize;
            self.width[idx] = w;
            self.word[idx] = wd;
            id
        }

        #[inline(always)]
        fn append0(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.next0[*tail as usize] = id;
            }
            self.prev0[id as usize] = *tail;
            *tail = id;
        }

        #[inline(always)]
        fn append1(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.next1[*tail as usize] = id;
            }
            self.prev1[id as usize] = *tail;
            *tail = id;
        }

        fn close0(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0usize;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.next0[prev] = head;
                self.prev0[head as usize] = prev as u32;
                prev = tail as usize;
            }
            self.next0[prev] = 0;
            self.prev0[0] = prev as u32;
        }

        fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0usize;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.next1[prev] = head;
                self.prev1[head as usize] = prev as u32;
                prev = tail as usize;
            }
            self.next1[prev] = 0;
            self.prev1[0] = prev as u32;
        }

        #[inline(always)]
        fn cut0(&mut self, id: usize) {
            let p = self.prev0[id];
            let n = self.next0[id];
            self.next0[p as usize] = n;
            self.prev0[n as usize] = p;
        }

        #[inline(always)]
        fn pop_tail0(&mut self, id: usize) {
            let p = self.prev0[id];
            self.next0[p as usize] = 0;
            self.prev0[0] = p;
        }

        #[inline(always)]
        fn pop_tail1(&mut self, id: usize) {
            let p = self.prev1[id];
            self.next1[p as usize] = 0;
            self.prev1[0] = p;
        }

        #[inline(always)]
        fn insert0(&mut self, at: u32, id: u32) {
            let at_i = at as usize;
            let id_i = id as usize;
            let n = self.next0[at_i];
            self.prev0[id_i] = at;
            self.next0[id_i] = n;
            self.next0[at_i] = id;
            self.prev0[n as usize] = id;
        }

        #[inline(always)]
        fn insert1(&mut self, at: u32, id: u32) {
            let at_i = at as usize;
            let id_i = id as usize;
            let n = self.next1[at_i];
            self.prev1[id_i] = at;
            self.next1[id_i] = n;
            self.next1[at_i] = id;
            self.prev1[n as usize] = id;
        }

        #[inline(always)]
        fn rule_idx(w: u32) -> usize {
            (w - 257) as usize * RULE
        }

        #[inline(always)]
        fn len(&self, w: u32) -> u32 {
            if w <= 256 {
                u32::from(w != 0)
            } else {
                let r = Self::rule_idx(w);
                let tag = self.rules[r + 3];
                if tag >> 28 == 0 {
                    tag >> 24
                } else {
                    self.rules[r + 2]
                }
            }
        }

        #[inline(always)]
        fn short_payload(&self, id: u32) -> u128 {
            if id <= 256 {
                return u128::from(id - 1);
            }
            let r = Self::rule_idx(id);
            u128::from(self.rules[r])
                | (u128::from(self.rules[r + 1]) << 32)
                | (u128::from(self.rules[r + 2]) << 64)
                | (u128::from(self.rules[r + 3] & 0x00ff_ffff) << 96)
        }

        #[inline(always)]
        fn join(&mut self, left: u32, right: u32) -> u32 {
            if left == 0 {
                return right;
            }
            if right == 0 {
                return left;
            }
            let id = (self.top / RULE) as u32 + 257;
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
            self.rules[self.top..self.top + RULE].copy_from_slice(&rule);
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
        fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
            let mut left = *remaining;
            let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
            let done = loop {
                if left == 0 {
                    break true;
                }
                if self.top + room > self.rules.len() {
                    break false;
                }
                let x = self.prev0[0];
                let y = self.prev1[0];
                let xi = x as usize;
                let yi = y as usize;
                let aw = self.width[xi];
                let bw = self.width[yi];
                if SPIRALS && x != y {
                    if aw > bw && self.prev1[yi] == x && (aw - 1) / bw >= 2 {
                        let q = (aw - 1) / bw;
                        assert!(q * bw < aw && q * bw <= left);
                        let head = self.power(self.word[xi], q);
                        let wd = self.join(head, self.word[yi]);
                        self.word[yi] = wd;
                        self.width[xi] = aw - q * bw;
                        left -= q * bw;
                        continue;
                    }
                    if aw < bw && self.prev0[xi] == y && (bw - 1) / aw >= 2 {
                        let q = (bw - 1) / aw;
                        assert!(q * aw < bw && q * aw <= left);
                        let tail = self.power(self.word[yi], q);
                        let wd = self.join(self.word[xi], tail);
                        self.word[xi] = wd;
                        self.width[yi] = bw - q * aw;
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
                let wd = self.join(self.word[xi], self.word[yi]);
                if aw <= bw {
                    self.pop_tail0(xi);
                    self.insert0(y, x);
                    self.word[xi] = wd;
                    if aw == bw {
                        self.cut0(yi);
                        self.pop_tail1(yi);
                    } else {
                        self.width[yi] = bw - w;
                    }
                } else {
                    self.pop_tail1(yi);
                    self.insert1(x, y);
                    self.word[yi] = wd;
                    self.width[xi] = aw - w;
                }
            };
            *remaining = left;
            done
        }

        /// Assign exclusive bottom coordinates in `prev1` from both ends of side 1.
        fn assign_bottom(&mut self, rows: u32) {
            let mut first = self.next1[0] as usize;
            let mut last = self.prev1[0] as usize;
            let (mut lo, mut hi) = (0u32, rows);
            while first != last {
                let next = self.next1[first] as usize;
                let prev = self.prev1[last] as usize;
                let wf = self.width[first];
                hi -= self.width[last];
                self.prev1[first] = lo;
                self.prev1[last] = hi;
                lo += wf;
                if next == last {
                    assert_eq!(lo, hi);
                    return;
                }
                first = next;
                last = prev;
            }
            if first != 0 {
                self.prev1[first] = lo;
                lo += self.width[first];
            }
            assert_eq!(lo, hi);
        }

        #[inline(always)]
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
                    let r = Self::rule_idx(id);
                    let tag = self.rules[r + 3];
                    if tag >> 28 == 0 {
                        let bytes = self.short_payload(id).to_le_bytes();
                        dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                        continue;
                    }
                    let rule = &mut self.rules[r..r + RULE];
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

    struct SoaDictionary<'a> {
        pairs: &'a mut [u32],
        contents: &'a mut [u32],
        inline16: &'a mut Vec<[u8; INLINE]>,
        lens: &'a mut Vec<u8>,
        spelling: &'a mut Vec<u8>,
        stack: &'a mut Vec<u32>,
    }

    impl SoaDictionary<'_> {
        #[inline(always)]
        fn code(&mut self, e: &mut SoaElim<'_>, handle: u32, byte: u8) -> u32 {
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
            let memoized = handle >> ID_BITS >= INLINE as u32
                && e.rules[SoaElim::rule_idx(id) + 3] != u32::MAX;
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

        #[inline(always)]
        fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
            let code = self.lens.len() as u32;
            self.inline16.push(entry);
            self.lens.push(len);
            code
        }
    }

    impl Kernel {
        /// Zero-RSS safe-Rust unpacked SoA endpoint induction overlaid directly inside `edges`.
        #[inline(never)]
        pub(in super::super) fn induced_soa_overlay(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            let nodes_words = 6 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                inline16,
                lens,
                ..
            } = self;
            assert!(edges.len() >= 4 * ns + nodes_words);
            let (hdr, arena) = edges.split_at_mut(4 * ns);
            let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
            let mut e = SoaElim::from_arena(arena, most, 0, 0);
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
                let (top, nodes) = (e.top, e.nodes);
                let need_room = if spirals { SPIRAL_RULES * RULE } else { RULE };
                grow(edges, 4 * ns + nodes_words + top + need_room);
                e = SoaElim::from_arena(&mut edges[4 * ns..], most, top, nodes);
            }

            e.assign_bottom(m);
            const PAIR_WORDS: usize = 2 * 1024;
            const CACHE_WORDS: usize = PAIR_WORDS + 4096;
            let (top, nodes) = (e.top, e.nodes);
            let live_len = nodes_words + top;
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
            let mut e = SoaElim::from_arena(live, most, top, nodes);
            begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
            let mut dictionary = SoaDictionary {
                pairs,
                contents,
                inline16,
                lens,
                spelling,
                stack: &mut endpoint.stack,
            };
            let mut cursors = [0usize; 256];
            let mut id = e.next0[0] as usize;
            let mut in_node = 0u32;
            let mut k = 0u32;
            for (a, &thin_a) in thin.iter().enumerate() {
                cursors[a] = bands.len();
                let end = k + thin_a;
                while k < end {
                    let node_width = e.width[id];
                    let node_word = e.word[id];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = e.prev1[id] + in_node;
                    let code = dictionary.code(&mut e, node_word, a as u8);
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = e.next0[id] as usize;
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            cursors
        }
    }
}

/// V2 Rescue (`OverlaidAos6`): zero-RSS `#![forbid(unsafe_code)]` unpacked AoS endpoint induction
/// using Rust's `as_chunks_mut::<6>()` (`&mut [[u32; 6]]`, 1 cache line per node, 1 bounds check
/// per node) and `as_chunks_mut::<4>()` (`&mut [[u32; 4]]` for rules) — only 2 slice headers
/// (4 GPRs instead of SoA's 14 GPRs), zero bitfield packing, zero extra heap allocation.
mod aos6_overlay {
    use super::super::{begin_inline, long_slot, long_word, Band, Kernel, Strip, INLINE, LONG};
    use super::{
        grow, literal, spelling_hash, CERTIFIED_WIDTH, ID_BITS, ID_MASK, RULE, SATURATED,
        SPIRAL_RULES,
    };

    // Node layout: [prev0, next0, prev1, next1, width, word] (24 bytes, contiguous in 1 cache line)
    const P0: usize = 0;
    const N0: usize = 1;
    const P1: usize = 2;
    const N1: usize = 3;
    const WD: usize = 4;
    const WR: usize = 5;

    struct AosElim<'a> {
        nodes: &'a mut [[u32; 6]],
        rules: &'a mut [[u32; 4]],
        top: usize, // rule count (index into `rules`)
        len: u32,   // node count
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

    struct AosDictionary<'a> {
        pairs: &'a mut [u32],
        contents: &'a mut [u32],
        inline16: &'a mut Vec<[u8; INLINE]>,
        lens: &'a mut Vec<u8>,
        spelling: &'a mut Vec<u8>,
        stack: &'a mut Vec<u32>,
    }

    impl AosDictionary<'_> {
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

        #[inline(always)]
        fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
            let code = self.lens.len() as u32;
            self.inline16.push(entry);
            self.lens.push(len);
            code
        }
    }

    impl AosElim<'_> {
        #[inline(always)]
        fn expand_short31(&self, word: u32, stack: &mut Vec<u32>, dst: &mut [u8; 32]) -> usize {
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
                        let rlen = (tag >> 24) as usize;
                        dst[pos..pos + rlen].copy_from_slice(&bytes[..rlen]);
                        pos += rlen;
                    } else {
                        stack.push(rule[1]);
                        stack.push(rule[0]);
                    }
                }
            }
            pos
        }

        #[inline(always)]
        fn inline_word32(
            &mut self,
            word: u32,
            byte: u8,
            stack: &mut Vec<u32>,
            spelling: &mut Vec<u8>,
        ) -> [u8; 32] {
            let id = word & ID_MASK;
            let height = (word >> ID_BITS) as usize;
            if height < INLINE {
                let mut entry = [0u8; 32];
                entry[..16].copy_from_slice(&self.short_payload(id).to_le_bytes());
                entry[height] = byte;
                entry[31] = (height + 1) as u8;
                entry
            } else if height < 31 {
                let mut entry = [0u8; 32];
                let pos = self.expand_short31(id, stack, &mut entry);
                debug_assert_eq!(pos, height);
                entry[pos] = byte;
                entry[31] = (pos + 1) as u8;
                entry
            } else {
                let start = spelling.len() as u32;
                self.append(id, stack, spelling);
                spelling.push(byte);
                super::super::long_slot32(start, spelling.len() as u32)
            }
        }
    }

    #[inline(always)]
    fn spelling_hash32_aos6(entry: &[u8; 32], len: u8, bytes: &[u8]) -> u64 {
        let (low, high, middle) = if len == LONG {
            let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
            (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
        } else if len <= 16 {
            let low = u64::from_le_bytes(entry[0..8].try_into().unwrap());
            let high = u64::from_le_bytes(entry[8..16].try_into().unwrap());
            (low, high, 0)
        } else {
            let low = u64::from_le_bytes(entry[0..8].try_into().unwrap());
            let mid = u64::from_le_bytes(entry[8..16].try_into().unwrap())
                ^ u64::from_le_bytes(entry[16..24].try_into().unwrap());
            let high = u64::from_le_bytes(entry[24..32].try_into().unwrap());
            (low, high, mid)
        };
        let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^ (h >> 30)
    }

    struct Aos6Dict32<'a> {
        contents: &'a mut [u32],
        words32: &'a mut Vec<[u8; 32]>,
        spelling: &'a mut Vec<u8>,
        stack: &'a mut Vec<u32>,
    }

    impl Aos6Dict32<'_> {
        #[inline(always)]
        fn code(&mut self, e: &mut AosElim<'_>, handle: u32, byte: u8) -> u32 {
            if handle == 0 {
                return u32::from(byte);
            }
            let id = handle & ID_MASK;
            let start = self.spelling.len();
            let is_long = (handle >> ID_BITS) >= 31;
            let memoized = is_long && e.rules[(id - 257) as usize][3] != u32::MAX;
            let entry = e.inline_word32(handle, byte, self.stack, self.spelling);
            let len = entry[31];
            if self.contents.is_empty() {
                let code = self.words32.len() as u32;
                self.words32.push(entry);
                return code;
            }
            let bytes = if len == LONG {
                &self.spelling[start..]
            } else {
                &entry[..len as usize]
            };
            let index =
                spelling_hash32_aos6(&entry, len, bytes) as usize & (self.contents.len() - 1);
            let old = self.contents[index] as usize;
            let same = old != 0
                && if len == LONG {
                    self.words32[old][31] == LONG
                        && super::super::long_word32(&self.words32[old], self.spelling) == bytes
                } else {
                    self.words32[old] == entry
                };
            if same {
                if len == LONG {
                    if memoized {
                        self.spelling.truncate(start);
                    } else {
                        self.spelling.pop();
                    }
                }
                old as u32
            } else {
                let code = self.words32.len() as u32;
                self.words32.push(entry);
                self.contents[index] = code;
                code
            }
        }
    }

    impl Kernel {
        /// Stage-2 refinement: `Aos6` (`[u32; 6]`, zero bit-packing Ir tax) with direct
        /// `PackedWord32` dictionary emission and no 1.06%-hit `pairs` cache.
        #[inline(never)]
        pub(in super::super) fn induced_aos6_packed32_nopairs(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            let nodes_words = 6 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                words32,
                ..
            } = self;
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
            const CONTENT_WORDS: usize = 4096;
            let (top, len) = (e.top, e.len);
            let live_len = nodes_words + top * RULE;
            let (header, arena) = edges.split_at_mut(4 * ns);
            let (live, tail) = arena.split_at_mut(live_len);
            let cache = if header.len() >= CONTENT_WORDS {
                header
            } else {
                tail
            };
            let contents = if cache.len() >= CONTENT_WORDS {
                cache[..CONTENT_WORDS].fill(0);
                &mut cache[..CONTENT_WORDS]
            } else {
                &mut [][..]
            };
            let mut e = AosElim::from_arena(live, most, top, len);
            super::super::begin_packed32(if n >= 65_536 { 1536 } else { 0 }, words32);
            let mut dictionary = Aos6Dict32 {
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
            spelling.extend_from_slice(&[0u8; 32]);
            cursors
        }

        /// M3 (`unified-u128-directp32-header-routed-open`): `Aos6` (`[u32; 6]`) + direct
        /// `PackedWord32` + stack-resident `1 KiB` `[u16; 512]` `u128 PerChFull` dictionary
        /// (eliminates `Orig24K`/`16 KiB` `cache.fill(0)` while preserving ~99.5% short+LONG dedup).
        #[inline(never)]
        pub(in super::super) fn induced_aos6_packed32_u128(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            let nodes_words = 6 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                words32,
                ..
            } = self;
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
            super::super::begin_packed32(if n >= 65_536 { 1536 } else { 0 }, words32);
            let stack = &mut endpoint.stack;
            let mut per_ch = [0u16; 512];
            let mut dirty = false;
            let mut cursors = [0usize; 256];
            let mut id = e.nodes[0][N0] as usize;
            let mut in_node = 0u32;
            let mut k = 0u32;
            for (a, &thin_a) in thin.iter().enumerate() {
                cursors[a] = bands.len();
                let end = k + thin_a;
                if k == end {
                    continue;
                }
                if dirty {
                    per_ch.fill(0);
                    dirty = false;
                }
                let byte = a as u8;
                while k < end {
                    let nd = e.nodes[id];
                    let node_width = nd[WD];
                    let handle = nd[WR];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = nd[P1] + in_node;
                    let code = if handle == 0 {
                        a as u32
                    } else {
                        let wid = handle & ID_MASK;
                        let height = (handle >> ID_BITS) as usize;
                        if height < 15 {
                            // Zero-unpack u128 register fast path (wlen in 2..=15).
                            let w_u128 = e.short_payload(wid) | (u128::from(byte) << (8 * height));
                            let wlen = (height + 1) as u8;
                            let lo = w_u128 as u64;
                            let hi = (w_u128 >> 64) as u64;
                            let idx = (((lo ^ hi.rotate_left(17))
                                .wrapping_mul(0x9E37_79B9_7F4A_7C15))
                                >> 55) as usize;
                            let old = per_ch[idx] as usize;
                            if old != 0
                                && words32[old][31] == wlen
                                && u128::from_le_bytes(words32[old][..16].try_into().unwrap())
                                    == w_u128
                            {
                                old as u32
                            } else {
                                let code = words32.len() as u32;
                                let mut entry = [0u8; 32];
                                entry[..16].copy_from_slice(&w_u128.to_le_bytes());
                                entry[31] = wlen;
                                words32.push(entry);
                                if code <= u32::from(u16::MAX) {
                                    per_ch[idx] = code as u16;
                                    dirty = true;
                                }
                                code
                            }
                        } else {
                            let start = spelling.len();
                            let is_long = height >= 31;
                            let memoized = is_long && e.rules[(wid - 257) as usize][3] != u32::MAX;
                            let entry = e.inline_word32(handle, byte, stack, spelling);
                            let len = entry[31];
                            let bytes = if len == LONG {
                                &spelling[start..]
                            } else {
                                &entry[..len as usize]
                            };
                            let idx = (spelling_hash32_aos6(&entry, len, bytes) as usize) & 511;
                            let old = per_ch[idx] as usize;
                            let same = old != 0
                                && if len == LONG {
                                    words32[old][31] == LONG
                                        && super::super::long_word32(&words32[old], spelling)
                                            == bytes
                                } else {
                                    words32[old] == entry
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
                                let code = words32.len() as u32;
                                words32.push(entry);
                                if code <= u32::from(u16::MAX) {
                                    per_ch[idx] = code as u16;
                                    dirty = true;
                                }
                                code
                            }
                        }
                    };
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
            spelling.extend_from_slice(&[0u8; 32]);
            cursors
        }

        #[inline(never)]
        pub(in super::super) fn induced_aos6_overlay(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            let nodes_words = 6 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                inline16,
                lens,
                ..
            } = self;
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
            begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
            let mut dictionary = AosDictionary {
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
}

/// M1a + M1b: 16-byte cache-line-aligned `Aos4` (`[u32; 4]` packed `u16` links, 4 nodes per 64B
/// cache line, zero straddling, `-33.3%` node arena bytes fitting 100% inside 256 KiB L2 on
/// Wikidata) overlaid on `edges`, with BOTH:
/// - `induced_aos4_overlay` (M1a-only ablation emitting `inline16` + `lens`), and
/// - `induced_aos4_packed32<const USE_PAIRS: bool>` (M1a + M1b direct `PackedWord32` `[u8; 32]`
///   dictionary emission with zero `inline16`/`lens`/post-pass conversion and `+32 B` padded
///   `spelling` for inline 32B-chunk `LONG` spelling).
///
/// 100% `#![forbid(unsafe_code)]`; falls back automatically to `Aos6` when `most > 65_535`.
mod aos4_overlay {
    use super::super::{
        begin_inline, begin_packed32, long_slot, long_slot32, long_word, long_word32, Band, Kernel,
        Strip, INLINE, LONG,
    };
    use super::{
        grow, literal, spelling_hash, CERTIFIED_WIDTH, ID_BITS, ID_MASK, NARROW_NODES, RULE,
        SATURATED, SPIRAL_RULES,
    };

    // Node layout: [p0 | (n0 << 16), p1 | (n1 << 16), width, word] (16 bytes, 4 nodes/CL)
    const PN0: usize = 0;
    const PN1: usize = 1;
    const WD: usize = 2;
    const WR: usize = 3;

    struct Aos4Elim<'a> {
        nodes: &'a mut [[u32; 4]],
        rules: &'a mut [[u32; 4]],
        top: usize,
        len: u32,
    }

    impl<'a> Aos4Elim<'a> {
        #[inline(always)]
        fn from_arena(arena: &'a mut [u32], most: usize, top: usize, len: u32) -> Self {
            let (node_raw, rule_raw) = arena.split_at_mut(4 * most);
            let (nodes, _) = node_raw.as_chunks_mut::<4>();
            let (rules, _) = rule_raw.as_chunks_mut::<4>();
            Aos4Elim {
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
            // Full 16-byte aligned store clears stale links from reused `edges` buffer.
            self.nodes[id as usize] = [0, 0, w, wd];
            id
        }

        #[inline(always)]
        fn set_p0(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][PN0];
            *w = (*w & 0xFFFF_0000) | v;
        }

        #[inline(always)]
        fn set_n0(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][PN0];
            *w = (*w & 0x0000_FFFF) | (v << 16);
        }

        #[inline(always)]
        fn set_p1(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][PN1];
            *w = (*w & 0xFFFF_0000) | v;
        }

        #[inline(always)]
        fn set_n1(&mut self, id: usize, v: u32) {
            let w = &mut self.nodes[id][PN1];
            *w = (*w & 0x0000_FFFF) | (v << 16);
        }

        #[inline(always)]
        fn append0(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.set_n0(*tail as usize, id);
            }
            self.set_p0(id as usize, *tail);
            *tail = id;
        }

        #[inline(always)]
        fn append1(&mut self, list: &mut (u32, u32), id: u32) {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                self.set_n1(*tail as usize, id);
            }
            self.set_p1(id as usize, *tail);
            *tail = id;
        }

        fn close0(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0usize;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.set_n0(prev, head);
                self.set_p0(head as usize, prev as u32);
                prev = tail as usize;
            }
            self.set_n0(prev, 0);
            self.set_p0(0, prev as u32);
        }

        fn close1(&mut self, first: (u32, u32), second: (u32, u32)) {
            let mut prev = 0usize;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.set_n1(prev, head);
                self.set_p1(head as usize, prev as u32);
                prev = tail as usize;
            }
            self.set_n1(prev, 0);
            self.set_p1(0, prev as u32);
        }

        #[inline(always)]
        fn cut0(&mut self, id: usize) {
            let pn = self.nodes[id][PN0];
            let p = (pn & 0xFFFF) as usize;
            let n = pn >> 16;
            self.set_n0(p, n);
            self.set_p0(n as usize, p as u32);
        }

        #[inline(always)]
        fn pop_tail0(&mut self, id: usize) {
            let p = self.nodes[id][PN0] & 0xFFFF;
            self.set_n0(p as usize, 0);
            self.set_p0(0, p);
        }

        #[inline(always)]
        fn pop_tail1(&mut self, id: usize) {
            let p = self.nodes[id][PN1] & 0xFFFF;
            self.set_n1(p as usize, 0);
            self.set_p1(0, p);
        }

        #[inline(always)]
        fn insert0(&mut self, at: u32, id: u32) {
            let at_i = at as usize;
            let n = self.nodes[at_i][PN0] >> 16;
            self.set_n0(at_i, id);
            self.nodes[id as usize][PN0] = at | (n << 16);
            self.set_p0(n as usize, id);
        }

        #[inline(always)]
        fn insert1(&mut self, at: u32, id: u32) {
            let at_i = at as usize;
            let n = self.nodes[at_i][PN1] >> 16;
            self.set_n1(at_i, id);
            self.nodes[id as usize][PN1] = at | (n << 16);
            self.set_p1(n as usize, id);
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
        fn join_nonzero(&mut self, left: u32, right: u32) -> u32 {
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

        #[inline(always)]
        fn join(&mut self, left: u32, right: u32) -> u32 {
            if left == 0 {
                return right;
            }
            if right == 0 {
                return left;
            }
            self.join_nonzero(left, right)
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
                let x = sent[PN0] & 0xFFFF;
                let y = sent[PN1] & 0xFFFF;
                let xi = x as usize;
                let yi = y as usize;
                let nx = self.nodes[xi];
                let ny = self.nodes[yi];
                let aw = nx[WD];
                let bw = ny[WD];
                if SPIRALS && x != y {
                    if aw > bw && (ny[PN1] & 0xFFFF) == x && (aw - 1) / bw >= 2 {
                        let q = (aw - 1) / bw;
                        assert!(q * bw < aw && q * bw <= left);
                        let head = self.power(nx[WR], q);
                        let wd = self.join(head, ny[WR]);
                        self.nodes[yi][WR] = wd;
                        self.nodes[xi][WD] = aw - q * bw;
                        left -= q * bw;
                        continue;
                    }
                    if aw < bw && (nx[PN0] & 0xFFFF) == y && (bw - 1) / aw >= 2 {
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
                let wx = nx[WR];
                let wy = ny[WR];
                let wd = if wx == 0 {
                    wy
                } else if wy == 0 {
                    wx
                } else {
                    self.join_nonzero(wx, wy)
                };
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

        /// Stores full 32-bit bottom coordinate directly into `nodes[id][PN1]` once side-1 links
        /// of `first` and `last` have been read.
        fn assign_bottom(&mut self, rows: u32) {
            let sent = self.nodes[0];
            let mut first = (sent[PN1] >> 16) as usize;
            let mut last = (sent[PN1] & 0xFFFF) as usize;
            let (mut lo, mut hi) = (0u32, rows);
            while first != last {
                let nf = self.nodes[first];
                let nl = self.nodes[last];
                let next = (nf[PN1] >> 16) as usize;
                let prev = (nl[PN1] & 0xFFFF) as usize;
                let wf = nf[WD];
                hi -= nl[WD];
                self.nodes[first][PN1] = lo;
                self.nodes[last][PN1] = hi;
                lo += wf;
                if next == last {
                    assert_eq!(lo, hi);
                    return;
                }
                first = next;
                last = prev;
            }
            if first != 0 {
                self.nodes[first][PN1] = lo;
                lo += self.nodes[first][WD];
            }
            assert_eq!(lo, hi);
        }

        #[inline(always)]
        fn inline_word16(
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

        /// Expands a rule with exact `height < 31` directly into `dst[0..height]` without touching
        /// `spelling` (`rule[0]` and `rule[1]` are never overwritten even if `rule[3]` was memoized).
        #[inline(always)]
        fn expand_short31(&self, word: u32, stack: &mut Vec<u32>, dst: &mut [u8; 32]) -> usize {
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
                        let rlen = (tag >> 24) as usize;
                        dst[pos..pos + rlen].copy_from_slice(&bytes[..rlen]);
                        pos += rlen;
                    } else {
                        stack.push(rule[1]);
                        stack.push(rule[0]);
                    }
                }
            }
            pos
        }

        #[inline(always)]
        fn inline_word32(
            &mut self,
            word: u32,
            byte: u8,
            stack: &mut Vec<u32>,
            spelling: &mut Vec<u8>,
        ) -> [u8; 32] {
            let id = word & ID_MASK;
            let height = (word >> ID_BITS) as usize;
            if height < INLINE {
                let mut entry = [0u8; 32];
                entry[..16].copy_from_slice(&self.short_payload(id).to_le_bytes());
                entry[height] = byte;
                entry[31] = (height + 1) as u8;
                entry
            } else if height < 31 {
                let mut entry = [0u8; 32];
                let pos = self.expand_short31(id, stack, &mut entry);
                debug_assert_eq!(pos, height);
                entry[pos] = byte;
                entry[31] = (pos + 1) as u8;
                entry
            } else {
                let start = spelling.len() as u32;
                self.append(id, stack, spelling);
                spelling.push(byte);
                long_slot32(start, spelling.len() as u32)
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

    #[inline(always)]
    fn spelling_hash32(entry: &[u8; 32], len: u8, bytes: &[u8]) -> u64 {
        let (low, high, middle) = if len == LONG {
            let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
            (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
        } else if len <= 16 {
            let low = u64::from_le_bytes(entry[0..8].try_into().unwrap());
            let high = u64::from_le_bytes(entry[8..16].try_into().unwrap());
            (low, high, 0)
        } else {
            let low = u64::from_le_bytes(entry[0..8].try_into().unwrap());
            let mid = u64::from_le_bytes(entry[8..16].try_into().unwrap())
                ^ u64::from_le_bytes(entry[16..24].try_into().unwrap());
            let high = u64::from_le_bytes(entry[24..32].try_into().unwrap());
            (low, high, mid)
        };
        let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^ (h >> 30)
    }

    struct Aos4Dict16<'a> {
        pairs: &'a mut [u32],
        contents: &'a mut [u32],
        inline16: &'a mut Vec<[u8; INLINE]>,
        lens: &'a mut Vec<u8>,
        spelling: &'a mut Vec<u8>,
        stack: &'a mut Vec<u32>,
    }

    impl Aos4Dict16<'_> {
        #[inline(always)]
        fn code(&mut self, e: &mut Aos4Elim<'_>, handle: u32, byte: u8) -> u32 {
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
            let (entry, len) = e.inline_word16(handle, byte, self.stack, self.spelling);
            if self.contents.is_empty() {
                let code = self.lens.len() as u32;
                self.inline16.push(entry);
                self.lens.push(len);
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
                if len == LONG {
                    if memoized {
                        self.spelling.truncate(start);
                    } else {
                        self.spelling.pop();
                    }
                }
                old as u32
            } else {
                let code = self.lens.len() as u32;
                self.inline16.push(entry);
                self.lens.push(len);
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

    struct Aos4Dict32<'a, const USE_PAIRS: bool> {
        pairs: &'a mut [u32],
        contents: &'a mut [u32],
        words32: &'a mut Vec<[u8; 32]>,
        spelling: &'a mut Vec<u8>,
        stack: &'a mut Vec<u32>,
    }

    impl<const USE_PAIRS: bool> Aos4Dict32<'_, USE_PAIRS> {
        #[inline(always)]
        fn code(&mut self, e: &mut Aos4Elim<'_>, handle: u32, byte: u8) -> u32 {
            if handle == 0 {
                return u32::from(byte);
            }
            let id = handle & ID_MASK;
            let (key, slot) = if USE_PAIRS {
                let k = (id << 8) | u32::from(byte);
                let s = 2 * (k.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if !self.pairs.is_empty() && self.pairs[s] == k {
                    return self.pairs[s + 1];
                }
                (k, s)
            } else {
                (0, 0)
            };
            let start = self.spelling.len();
            let is_long = (handle >> ID_BITS) >= 31;
            let memoized = is_long && e.rules[(id - 257) as usize][3] != u32::MAX;
            let entry = e.inline_word32(handle, byte, self.stack, self.spelling);
            let len = entry[31];
            if self.contents.is_empty() {
                let code = self.words32.len() as u32;
                self.words32.push(entry);
                return code;
            }
            let bytes = if len == LONG {
                &self.spelling[start..]
            } else {
                &entry[..len as usize]
            };
            let index = spelling_hash32(&entry, len, bytes) as usize & (self.contents.len() - 1);
            let old = self.contents[index] as usize;
            let same = old != 0
                && if len == LONG {
                    self.words32[old][31] == LONG
                        && long_word32(&self.words32[old], self.spelling) == bytes
                } else {
                    // Byte 31 is `len`, and bytes[len..31] are zeroed, so full 32B equality suffices.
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
                let code = self.words32.len() as u32;
                self.words32.push(entry);
                self.contents[index] = code;
                code
            };
            if USE_PAIRS && !self.pairs.is_empty() {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            code
        }
    }

    impl Kernel {
        /// Shared `Aos4` setup + elimination + `assign_bottom` helper; returns `(top, len)`.
        #[inline(always)]
        fn aos4_eliminate(
            edges: &mut Vec<u32>,
            ns: usize,
            n: u32,
            m: u32,
            most: usize,
        ) -> (usize, u32) {
            let nodes_words = 4 * most;
            assert!(edges.len() >= 4 * ns + nodes_words);
            let (hdr, arena) = edges.split_at_mut(4 * ns);
            let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
            let mut e = Aos4Elim::from_arena(arena, most, 0, 0);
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
                e = Aos4Elim::from_arena(&mut edges[4 * ns..], most, top, len);
            }

            e.assign_bottom(m);
            (e.top, e.len)
        }

        /// M1a-only ablation: `Aos4` `[u32; 4]` 16B node layout emitting standard `inline16`+`lens`.
        #[inline(never)]
        pub(in super::super) fn induced_aos4_overlay(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            if most > NARROW_NODES {
                return self.induced_aos6_overlay(ns, n, m, thin);
            }
            let (top, len) = Self::aos4_eliminate(&mut self.edges, ns, n, m, most);
            let nodes_words = 4 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                inline16,
                lens,
                ..
            } = self;
            const PAIR_WORDS: usize = 2 * 1024;
            const CACHE_WORDS: usize = PAIR_WORDS + 4096;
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
            let mut e = Aos4Elim::from_arena(live, most, top, len);
            begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
            let mut dictionary = Aos4Dict16 {
                pairs,
                contents,
                inline16,
                lens,
                spelling,
                stack: &mut endpoint.stack,
            };
            let mut cursors = [0usize; 256];
            let mut id = (e.nodes[0][PN0] >> 16) as usize;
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
                    let dst = nd[PN1] + in_node;
                    let code = dictionary.code(&mut e, node_word, a as u8);
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (nd[PN0] >> 16) as usize;
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            cursors
        }

        /// M1a + M1b: `Aos4` `[u32; 4]` 16B node layout with direct `PackedWord32` dictionary
        /// emission into `self.words32` (zero `inline16`, zero `lens`, zero post-pass packing,
        /// `17..=31 B` words stay out of `spelling`, trailing 32 zero bytes padded on `spelling`).
        #[inline(never)]
        pub(in super::super) fn induced_aos4_packed32<const USE_PAIRS: bool>(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            if most > NARROW_NODES {
                let cursors = self.induced_aos6_overlay(ns, n, m, thin);
                self.pack_inline16_to_words32();
                return cursors;
            }
            let (top, len) = Self::aos4_eliminate(&mut self.edges, ns, n, m, most);
            let nodes_words = 4 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                words32,
                ..
            } = self;
            const PAIR_WORDS: usize = 2 * 1024;
            const CONTENT_WORDS: usize = 4096;
            let cache_words = if USE_PAIRS {
                PAIR_WORDS + CONTENT_WORDS
            } else {
                CONTENT_WORDS
            };
            let live_len = nodes_words + top * RULE;
            let (header, arena) = edges.split_at_mut(4 * ns);
            let (live, tail) = arena.split_at_mut(live_len);
            let cache = if header.len() >= cache_words {
                header
            } else {
                tail
            };
            let (pairs, contents) = if cache.len() >= cache_words {
                cache[..cache_words].fill(0);
                if USE_PAIRS {
                    cache[..cache_words].split_at_mut(PAIR_WORDS)
                } else {
                    (&mut [][..], &mut cache[..CONTENT_WORDS])
                }
            } else {
                (&mut [][..], &mut [][..])
            };
            let mut e = Aos4Elim::from_arena(live, most, top, len);
            begin_packed32(if n >= 65_536 { 1536 } else { 0 }, words32);
            let mut dictionary = Aos4Dict32::<USE_PAIRS> {
                pairs,
                contents,
                words32,
                spelling,
                stack: &mut endpoint.stack,
            };
            let mut cursors = [0usize; 256];
            let mut id = (e.nodes[0][PN0] >> 16) as usize;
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
                    let dst = nd[PN1] + in_node;
                    let code = dictionary.code(&mut e, node_word, a as u8);
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (nd[PN0] >> 16) as usize;
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            // Trailing 32 zero bytes guarantee `end + 32 <= spelling.len()` for inline 32B-chunk LONG.
            spelling.extend_from_slice(&[0u8; 32]);
            cursors
        }

        /// M3 (`unified-u128-directp32-header-routed-open`): `Aos4` (`16 B/node`) + direct
        /// `PackedWord32` + stack-resident `1 KiB` `[u16; 512]` `u128 PerChFull` dictionary.
        #[inline(never)]
        pub(in super::super) fn induced_aos4_packed32_u128(
            &mut self,
            ns: usize,
            n: u32,
            m: u32,
            thin: &[u32; 256],
        ) -> [usize; 256] {
            let most = Self::nodes_most(ns);
            if most > NARROW_NODES {
                return self.induced_aos6_packed32_u128(ns, n, m, thin);
            }
            let (top, len) = Self::aos4_eliminate(&mut self.edges, ns, n, m, most);
            let nodes_words = 4 * most;
            let Kernel {
                endpoint,
                bands,
                spelling,
                edges,
                words32,
                ..
            } = self;
            let live_len = nodes_words + top * RULE;
            let (_header, arena) = edges.split_at_mut(4 * ns);
            let (live, _tail) = arena.split_at_mut(live_len);
            let mut e = Aos4Elim::from_arena(live, most, top, len);
            begin_packed32(if n >= 65_536 { 1536 } else { 0 }, words32);
            let stack = &mut endpoint.stack;
            let mut per_ch = [0u16; 512];
            let mut dirty = false;
            let mut cursors = [0usize; 256];
            let mut id = (e.nodes[0][PN0] >> 16) as usize;
            let mut in_node = 0u32;
            let mut k = 0u32;
            for (a, &thin_a) in thin.iter().enumerate() {
                cursors[a] = bands.len();
                let end = k + thin_a;
                if k == end {
                    continue;
                }
                if dirty {
                    per_ch.fill(0);
                    dirty = false;
                }
                let byte = a as u8;
                while k < end {
                    let nd = e.nodes[id];
                    let node_width = nd[WD];
                    let handle = nd[WR];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = nd[PN1] + in_node;
                    let code = if handle == 0 {
                        a as u32
                    } else {
                        let wid = handle & ID_MASK;
                        let height = (handle >> ID_BITS) as usize;
                        if height < 15 {
                            let w_u128 = e.short_payload(wid) | (u128::from(byte) << (8 * height));
                            let wlen = (height + 1) as u8;
                            let lo = w_u128 as u64;
                            let hi = (w_u128 >> 64) as u64;
                            let idx = (((lo ^ hi.rotate_left(17))
                                .wrapping_mul(0x9E37_79B9_7F4A_7C15))
                                >> 55) as usize;
                            let old = per_ch[idx] as usize;
                            if old != 0
                                && words32[old][31] == wlen
                                && u128::from_le_bytes(words32[old][..16].try_into().unwrap())
                                    == w_u128
                            {
                                old as u32
                            } else {
                                let code = words32.len() as u32;
                                let mut entry = [0u8; 32];
                                entry[..16].copy_from_slice(&w_u128.to_le_bytes());
                                entry[31] = wlen;
                                words32.push(entry);
                                if code <= u32::from(u16::MAX) {
                                    per_ch[idx] = code as u16;
                                    dirty = true;
                                }
                                code
                            }
                        } else {
                            let start = spelling.len();
                            let is_long = height >= 31;
                            let memoized = is_long && e.rules[(wid - 257) as usize][3] != u32::MAX;
                            let entry = e.inline_word32(handle, byte, stack, spelling);
                            let len = entry[31];
                            let bytes = if len == LONG {
                                &spelling[start..]
                            } else {
                                &entry[..len as usize]
                            };
                            let idx = (spelling_hash32(&entry, len, bytes) as usize) & 511;
                            let old = per_ch[idx] as usize;
                            let same = old != 0
                                && if len == LONG {
                                    words32[old][31] == LONG
                                        && super::super::long_word32(&words32[old], spelling)
                                            == bytes
                                } else {
                                    words32[old] == entry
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
                                let code = words32.len() as u32;
                                words32.push(entry);
                                if code <= u32::from(u16::MAX) {
                                    per_ch[idx] = code as u16;
                                    dirty = true;
                                }
                                code
                            }
                        }
                    };
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (nd[PN0] >> 16) as usize;
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            spelling.extend_from_slice(&[0u8; 32]);
            cursors
        }
    }
}
