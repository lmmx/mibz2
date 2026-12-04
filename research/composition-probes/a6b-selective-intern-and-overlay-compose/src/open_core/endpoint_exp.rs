#![forbid(unsafe_code)]
//! Experimental A6b endpoint induction & selective-interning engines:
//! - Stage 0 exact census (`census_aos6`)
//! - M1: `DictPolicy::ZeroHash` (zero hash table, persistent 0..256 literal prefix, non-wide budget guard)
//! - M2: `DictPolicy::PerChFull`, `PerChShortOnly`, `DigramDirect`, `DigramPlusPerChShort`
//!   (stack-resident 1 KiB `(a+1)<<23`-tagged per-byte L1d table, zero 24 KiB `.fill(0)`, zero `pairs`)
//! - M3: `Aos6Hot` (direct-replace on `aw == bw`, register-cached surviving `(x, y)` tail, hoisted empty-join)
//! - M4: `Aos8Inline7` (32 B half-cache-line aligned node storing inline-7 `u64` payload directly in-node)

use super::{Band, Kernel, Strip, INLINE, LONG};

const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES_AOS6: usize = 2 * 20 + 1;
const SPIRAL_RULES_AOS8: usize = 2 * 20 + 4;
const CODE_MASK: u32 = (1 << 23) - 1;

// Node word offsets (shared between 24 B Aos6 and 32 B Aos8Inline7)
const P0: usize = 0;
const N0: usize = 1;
const P1: usize = 2;
const N1: usize = 3;
const WD: usize = 4;
const WR: usize = 5;
const PL0: usize = 6;
const PL1: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictPolicy {
    /// Original 24 KiB `pairs + contents` hash table (control).
    Orig24K,
    /// Zero hash table completely (direct sequential codes, non-wide budget guarded).
    ZeroHash,
    /// 1 KiB stack-resident `(a+1)<<23`-tagged per-byte L1d table (inline + LONG).
    PerChFull,
    /// 1 KiB per-byte L1d table for inline (`< 16 B`) words only; `LONG` bypasses hash/memcmp.
    PerChShortOnly,
    /// Direct `[u32; 256]` byte-indexed 2-byte digram table; `>= 3 B` direct (budget guarded).
    DigramDirect,
    /// Direct `[u32; 256]` 2-byte digram table + 1 KiB per-byte table for `3..=15 B`; `LONG` direct.
    DigramPlusPerChShort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A6bEngine {
    Aos6Hot(DictPolicy),
    Aos8Inline7(DictPolicy),
    /// Stage 1.5 rescue: const-generic specialized 24B Aos6 + 2-way direct-replace elim +
    /// zero-unpack u128 PerChFull (1 KiB) + optional L1d-resident u64 pair pre-check
    /// (`0` = none, `1` = 512 B LONG-only pair cache, `2` = 1 KiB rule pair cache).
    Aos6FastPerCh(u8),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct A6bCensus {
    pub blocks: u64,
    pub total_ns: u64,
    pub total_nodes: u64,
    pub total_steps: u64,
    pub steps_eq: u64,
    pub steps_lt: u64,
    pub steps_gt: u64,
    pub steps_self: u64,
    pub joins_total: u64,
    pub joins_empty: u64,
    pub joins_len_le7: u64,
    pub joins_len_8_15: u64,
    pub joins_len_long: u64,
    pub bands_total: u64,
    pub bands_lit: u64,
    pub bands_nonlit: u64,
    pub bands_len2: u64,
    pub bands_len3_7: u64,
    pub bands_len8_15: u64,
    pub bands_long: u64,
    pub pairs_hits: u64,
    pub contents_hits_len2: u64,
    pub contents_hits_len3_7: u64,
    pub contents_hits_len8_15: u64,
    pub contents_hits_long: u64,
    pub unique_nonlit_words: u64,
    pub spelling_bytes_dedup: u64,
    pub spelling_bytes_raw: u64,
    pub max_nonlit_bands_in_block: u64,
    pub blocks_would_exceed_fast_codes_zerohash: u64,
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0u8; INLINE];
    slot[0..4].copy_from_slice(&start.to_ne_bytes());
    slot[4..8].copy_from_slice(&end.to_ne_bytes());
    slot
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_ne_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_ne_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

#[inline(always)]
fn begin_inline_persistent(cap: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    let reserve = cap.max(256);
    if inline16.len() >= 256 && lens.len() >= 256 {
        inline16.truncate(256);
        lens.truncate(256);
        if inline16.capacity() < reserve {
            inline16.reserve(reserve - inline16.len());
        }
        if lens.capacity() < reserve {
            lens.reserve(reserve - lens.len());
        }
        return;
    }
    inline16.clear();
    lens.clear();
    if inline16.capacity() < reserve {
        inline16.reserve(reserve);
    }
    if lens.capacity() < reserve {
        lens.reserve(reserve);
    }
    for b in 0u8..=255 {
        let mut slot = [0u8; INLINE];
        slot[0] = b;
        inline16.push(slot);
        lens.push(1);
    }
}

#[inline(always)]
fn hash_inline_fast(entry: &[u8; INLINE], len: u8) -> u32 {
    let lo = u64::from_ne_bytes([
        entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6], entry[7],
    ]);
    let hi = u64::from_ne_bytes([
        entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
    ]);
    let x = lo ^ hi.rotate_left(29) ^ (u64::from(len) << 56);
    let h = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (h >> 48) as u32
}

#[inline(always)]
fn hash_long_fast(bytes: &[u8]) -> u32 {
    let n = bytes.len();
    let mut h = 0x811c_9dc5u32 ^ (n as u32);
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

#[cold]
#[inline(never)]
fn grow_edges(edges: &mut Vec<u32>, need: usize) {
    let target = need.max(edges.len().saturating_mul(2)).max(4096);
    if edges.capacity() < target {
        edges.reserve_exact(target - edges.capacity());
    }
    edges.resize(target, 0);
}

#[inline(always)]
pub(super) fn arena_words_aos8(ns: usize, min_edges: usize) -> usize {
    let most = 3 * ns + 3;
    let init_rules = (4 * ns + 64).max(128);
    (4 * ns + 8 * most + init_rules * RULE).max(min_edges)
}

// ---------------------------------------------------------------------------
// Stack-resident per-byte / selective dictionary
// ---------------------------------------------------------------------------

struct FastDict<'a> {
    policy: DictPolicy,
    max_fast_words: usize,
    per_ch: [u32; 256],
    digram: [u32; 256],
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
}

impl<'a> FastDict<'a> {
    #[inline(always)]
    fn new(
        policy: DictPolicy,
        m: u32,
        inline16: &'a mut Vec<[u8; INLINE]>,
        lens: &'a mut Vec<u8>,
        spelling: &'a mut Vec<u8>,
    ) -> Self {
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let max_fast_words = (((u32::MAX >> 1) >> bits) as usize) + 1;
        Self {
            policy,
            max_fast_words,
            per_ch: [0u32; 256],
            digram: [0u32; 256],
            inline16,
            lens,
            spelling,
        }
    }

    #[inline(always)]
    fn push_entry(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline16.push(entry);
        self.lens.push(len);
        code
    }

    /// Intern or directly emit a non-literal word ending in `byte` (`a`).
    #[inline(always)]
    fn intern_word(
        &mut self,
        a: usize,
        entry: [u8; INLINE],
        len: u8,
        spell_start: usize,
        memoized: bool,
    ) -> u32 {
        let tag = (a as u32 + 1) << 23;
        let near_cap = self.lens.len() + 64 >= self.max_fast_words;

        match self.policy {
            DictPolicy::ZeroHash => {
                if !near_cap {
                    return self.push_entry(entry, len);
                }
                self.intern_per_ch_full(tag, entry, len, spell_start, memoized)
            }
            DictPolicy::PerChFull => self.intern_per_ch_full(tag, entry, len, spell_start, memoized),
            DictPolicy::PerChShortOnly => {
                if len != LONG {
                    self.intern_per_ch_inline(tag, entry, len)
                } else if !near_cap {
                    self.push_entry(entry, LONG)
                } else {
                    self.intern_per_ch_long(tag, entry, spell_start, memoized)
                }
            }
            DictPolicy::DigramDirect => {
                if len == 2 {
                    let b0 = entry[0] as usize;
                    let slot = self.digram[b0];
                    if (slot & !CODE_MASK) == tag {
                        return slot & CODE_MASK;
                    }
                    let code = self.push_entry(entry, 2);
                    self.digram[b0] = tag | code;
                    code
                } else if !near_cap {
                    self.push_entry(entry, len)
                } else {
                    self.intern_per_ch_full(tag, entry, len, spell_start, memoized)
                }
            }
            DictPolicy::DigramPlusPerChShort => {
                if len == 2 {
                    let b0 = entry[0] as usize;
                    let slot = self.digram[b0];
                    if (slot & !CODE_MASK) == tag {
                        return slot & CODE_MASK;
                    }
                    let code = self.push_entry(entry, 2);
                    self.digram[b0] = tag | code;
                    code
                } else if len != LONG {
                    self.intern_per_ch_inline(tag, entry, len)
                } else if !near_cap {
                    self.push_entry(entry, LONG)
                } else {
                    self.intern_per_ch_long(tag, entry, spell_start, memoized)
                }
            }
            DictPolicy::Orig24K => self.intern_per_ch_full(tag, entry, len, spell_start, memoized),
        }
    }

    #[inline(always)]
    fn intern_per_ch_inline(&mut self, tag: u32, entry: [u8; INLINE], len: u8) -> u32 {
        let idx = (hash_inline_fast(&entry, len) as usize) & 255;
        let slot = self.per_ch[idx];
        if (slot & !CODE_MASK) == tag {
            let old = (slot & CODE_MASK) as usize;
            if self.lens[old] == len && self.inline16[old] == entry {
                return old as u32;
            }
        }
        let code = self.push_entry(entry, len);
        self.per_ch[idx] = tag | code;
        code
    }

    #[inline(always)]
    fn intern_per_ch_long(
        &mut self,
        tag: u32,
        entry: [u8; INLINE],
        spell_start: usize,
        memoized: bool,
    ) -> u32 {
        let bytes = &self.spelling[spell_start..];
        let idx = (hash_long_fast(bytes) as usize) & 255;
        let slot = self.per_ch[idx];
        if (slot & !CODE_MASK) == tag {
            let old = (slot & CODE_MASK) as usize;
            if self.lens[old] == LONG && long_word(&self.inline16[old], self.spelling) == bytes {
                if memoized {
                    self.spelling.truncate(spell_start);
                } else {
                    self.spelling.pop();
                }
                return old as u32;
            }
        }
        let code = self.push_entry(entry, LONG);
        self.per_ch[idx] = tag | code;
        code
    }

    #[inline(always)]
    fn intern_per_ch_full(
        &mut self,
        tag: u32,
        entry: [u8; INLINE],
        len: u8,
        spell_start: usize,
        memoized: bool,
    ) -> u32 {
        if len != LONG {
            self.intern_per_ch_inline(tag, entry, len)
        } else {
            self.intern_per_ch_long(tag, entry, spell_start, memoized)
        }
    }
}

// ---------------------------------------------------------------------------
// M3: Aos6Hot (24 B/node overlaid, direct-replace on aw==bw, cached tails)
// ---------------------------------------------------------------------------

struct Aos6HotElim<'a> {
    nodes: &'a mut [[u32; 6]],
    rules: &'a mut [[u32; 4]],
    top: usize,
    len: u32,
}

impl<'a> Aos6HotElim<'a> {
    #[inline(always)]
    fn from_arena(arena: &'a mut [u32], most: usize, top: usize, len: u32) -> Self {
        let (node_raw, rule_raw) = arena.split_at_mut(6 * most);
        let (nodes, _) = node_raw.as_chunks_mut::<6>();
        let (rules, _) = rule_raw.as_chunks_mut::<4>();
        Self {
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
    fn len_id(&self, w: u32) -> u32 {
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
    fn join_nonempty(&mut self, left: u32, right: u32) -> u32 {
        let id = self.top as u32 + 257;
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left_id, right_id) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.len_id(left_id) + self.len_id(right_id)
        };
        let rule = if len < INLINE as u32 {
            let bytes = self.short_payload(left_id)
                | (self.short_payload(right_id) << (8 * left_len))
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
        self.join_nonempty(left, right)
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
        let room = if SPIRALS { SPIRAL_RULES_AOS6 } else { 1 };
        let mut x = self.nodes[0][P0];
        let mut y = self.nodes[0][P1];
        let mut aw = self.nodes[x as usize][WD];
        let mut bw = self.nodes[y as usize][WD];
        let mut xwr = self.nodes[x as usize][WR];
        let mut ywr = self.nodes[y as usize][WR];

        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.rules.len() {
                break false;
            }
            let xi = x as usize;
            let yi = y as usize;
            if SPIRALS && x != y {
                if aw > bw && self.nodes[yi][P1] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(xwr, q);
                    let wd = self.join(head, ywr);
                    ywr = wd;
                    self.nodes[yi][WR] = wd;
                    aw -= q * bw;
                    self.nodes[xi][WD] = aw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && self.nodes[xi][P0] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(ywr, q);
                    let wd = self.join(xwr, tail);
                    xwr = wd;
                    self.nodes[xi][WR] = wd;
                    bw -= q * aw;
                    self.nodes[yi][WD] = bw;
                    left -= q * aw;
                    continue;
                }
            }
            if x == y {
                left -= aw;
                let px = self.nodes[xi][P0];
                let py = self.nodes[xi][P1];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;
                x = px;
                y = py;
                let nx = self.nodes[x as usize];
                let ny = self.nodes[y as usize];
                aw = nx[WD];
                xwr = nx[WR];
                bw = ny[WD];
                ywr = ny[WR];
                continue;
            }
            // Hoisted empty-join fast path (38.3% of joins are empty)
            let wd = if xwr == 0 {
                ywr
            } else if ywr == 0 {
                xwr
            } else {
                self.join_nonempty(xwr, ywr)
            };
            if aw == bw {
                // Direct replace y with x in list 0 (4 mem ops instead of insert0 + cut0 = 8!)
                left -= aw;
                let px = self.nodes[xi][P0];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;

                let ny = self.nodes[yi];
                let py0 = ny[P0];
                let ny0 = ny[N0];
                let py1 = ny[P1];

                // Splice x directly into y's position in list 0
                self.nodes[py0 as usize][N0] = x;
                self.nodes[ny0 as usize][P0] = x;
                let nx_mut = &mut self.nodes[xi];
                nx_mut[P0] = py0;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wd;

                // Pop y from tail of list 1
                self.nodes[py1 as usize][N1] = 0;
                self.nodes[0][P1] = py1;

                // Next tails: if py0 == x? Impossible since x was tail0 before pop (px != y or py0 == px).
                // Note: if y was px (the node right before x on list 0!), then py0 is y's prev,
                // and ny0 was x -> after pop_tail0(x), y's N0 became 0! So ny0 == 0 means x becomes new tail0!
                x = self.nodes[0][P0];
                y = py1;
                let nx_next = self.nodes[x as usize];
                let ny_next = self.nodes[y as usize];
                aw = nx_next[WD];
                xwr = nx_next[WR];
                bw = ny_next[WD];
                ywr = ny_next[WR];
            } else if aw < bw {
                left -= aw;
                let px = self.nodes[xi][P0];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;

                let ny0 = self.nodes[yi][N0];
                self.nodes[yi][N0] = x;
                let nx_mut = &mut self.nodes[xi];
                nx_mut[P0] = y;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wd;
                self.nodes[ny0 as usize][P0] = x;

                bw -= aw;
                self.nodes[yi][WD] = bw;
                // y stays in registers! Reload only new x (may be x itself if y was tail0!)
                x = self.nodes[0][P0];
                let nx_next = self.nodes[x as usize];
                aw = nx_next[WD];
                xwr = nx_next[WR];
            } else {
                left -= bw;
                let py = self.nodes[yi][P1];
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;

                let nx1 = self.nodes[xi][N1];
                self.nodes[xi][N1] = y;
                let ny_mut = &mut self.nodes[yi];
                ny_mut[P1] = x;
                ny_mut[N1] = nx1;
                ny_mut[WR] = wd;
                self.nodes[nx1 as usize][P1] = y;

                aw -= bw;
                self.nodes[xi][WD] = aw;
                // x stays in registers! Reload only new y (may be y itself if x was tail1!)
                y = self.nodes[0][P1];
                let ny_next = self.nodes[y as usize];
                bw = ny_next[WD];
                ywr = ny_next[WR];
            }
        };
        *remaining = left;
        done
    }

    /// 2-way top-branch (`aw <= bw`) elimination with direct-replace on `aw == bw` inside
    /// the `<=` branch, avoiding the extra 3-way branch mispredicts of `if aw == bw` first.
    #[inline(never)]
    fn eliminate_2way<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
        let mut left = *remaining;
        let room = if SPIRALS { SPIRAL_RULES_AOS6 } else { 1 };
        let sent = self.nodes[0];
        let mut x = sent[P0];
        let mut y = sent[P1];
        let (mut aw, mut xwr, mut bw, mut ywr) = if left > 0 {
            let nx = self.nodes[x as usize];
            let ny = self.nodes[y as usize];
            (nx[WD], nx[WR], ny[WD], ny[WR])
        } else {
            (0, 0, 0, 0)
        };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.rules.len() {
                break false;
            }
            let xi = x as usize;
            let yi = y as usize;
            if SPIRALS && x != y {
                if aw > bw && self.nodes[yi][P1] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(xwr, q);
                    let wd = self.join(head, ywr);
                    ywr = wd;
                    self.nodes[yi][WR] = wd;
                    aw -= q * bw;
                    self.nodes[xi][WD] = aw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && self.nodes[xi][P0] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(ywr, q);
                    let wd = self.join(xwr, tail);
                    xwr = wd;
                    self.nodes[xi][WR] = wd;
                    bw -= q * aw;
                    self.nodes[yi][WD] = bw;
                    left -= q * aw;
                    continue;
                }
            }
            if x == y {
                left -= aw;
                let px = self.nodes[xi][P0];
                let py = self.nodes[xi][P1];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;
                x = px;
                y = py;
                let nx = self.nodes[x as usize];
                let ny = self.nodes[y as usize];
                aw = nx[WD];
                xwr = nx[WR];
                bw = ny[WD];
                ywr = ny[WR];
                continue;
            }
            let wd = if xwr == 0 {
                ywr
            } else if ywr == 0 {
                xwr
            } else {
                self.join_nonempty(xwr, ywr)
            };
            if aw <= bw {
                left -= aw;
                let px = self.nodes[xi][P0];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;

                let ny = self.nodes[yi];
                let ny0 = ny[N0];
                if aw == bw {
                    let py0 = ny[P0];
                    let py1 = ny[P1];
                    self.nodes[py0 as usize][N0] = x;
                    self.nodes[ny0 as usize][P0] = x;
                    let nx_mut = &mut self.nodes[xi];
                    nx_mut[P0] = py0;
                    nx_mut[N0] = ny0;
                    nx_mut[WR] = wd;
                    self.nodes[py1 as usize][N1] = 0;
                    self.nodes[0][P1] = py1;
                    x = self.nodes[0][P0];
                    y = py1;
                    let nx_next = self.nodes[x as usize];
                    let ny_next = self.nodes[y as usize];
                    aw = nx_next[WD];
                    xwr = nx_next[WR];
                    bw = ny_next[WD];
                    ywr = ny_next[WR];
                } else {
                    self.nodes[yi][N0] = x;
                    let nx_mut = &mut self.nodes[xi];
                    nx_mut[P0] = y;
                    nx_mut[N0] = ny0;
                    nx_mut[WR] = wd;
                    self.nodes[ny0 as usize][P0] = x;
                    bw -= aw;
                    self.nodes[yi][WD] = bw;
                    x = self.nodes[0][P0];
                    let nx_next = self.nodes[x as usize];
                    aw = nx_next[WD];
                    xwr = nx_next[WR];
                }
            } else {
                left -= bw;
                let py = self.nodes[yi][P1];
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;

                let nx1 = self.nodes[xi][N1];
                self.nodes[xi][N1] = y;
                let ny_mut = &mut self.nodes[yi];
                ny_mut[P1] = x;
                ny_mut[N1] = nx1;
                ny_mut[WR] = wd;
                self.nodes[nx1 as usize][P1] = y;

                aw -= bw;
                self.nodes[xi][WD] = aw;
                y = self.nodes[0][P1];
                let ny_next = self.nodes[y as usize];
                bw = ny_next[WD];
                ywr = ny_next[WR];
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
                debug_assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.nodes[first][P1] = lo;
            lo += self.nodes[first][WD];
        }
        debug_assert_eq!(lo, hi);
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

// ---------------------------------------------------------------------------
// M4: Aos8Inline7 (32 B/node half-cache-line aligned, inline-7 u64 in-node)
// ---------------------------------------------------------------------------

struct Aos8Inline7Elim<'a> {
    nodes: &'a mut [[u32; 8]],
    rules: &'a mut [[u32; 4]],
    top: usize,
    len: u32,
}

impl<'a> Aos8Inline7Elim<'a> {
    #[inline(always)]
    fn from_arena(arena: &'a mut [u32], most: usize, top: usize, len: u32) -> Self {
        let (node_raw, rule_raw) = arena.split_at_mut(8 * most);
        let (nodes, _) = node_raw.as_chunks_mut::<8>();
        let (rules, _) = rule_raw.as_chunks_mut::<4>();
        Self {
            nodes,
            rules,
            top,
            len,
        }
    }

    #[inline(always)]
    fn node_empty(&mut self, w: u32) -> u32 {
        let id = self.len;
        self.len += 1;
        let n = &mut self.nodes[id as usize];
        n[WD] = w;
        n[WR] = 0;
        n[PL0] = 0;
        n[PL1] = 0;
        id
    }

    #[inline(always)]
    fn node_lit(&mut self, w: u32, byte: u8) -> u32 {
        let id = self.len;
        self.len += 1;
        let n = &mut self.nodes[id as usize];
        n[WD] = w;
        n[WR] = 1 << ID_BITS; // id == 0, len == 1 -> inline-7!
        n[PL0] = u32::from(byte);
        n[PL1] = 0;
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
    fn rule_len(&self, id: u32) -> u32 {
        let r = &self.rules[(id - 257) as usize];
        let tag = r[3];
        if tag >> 28 == 0 {
            tag >> 24
        } else {
            r[2]
        }
    }

    #[inline(always)]
    fn short_rule_payload(&self, id: u32) -> u128 {
        let r = self.rules[(id - 257) as usize];
        u128::from(r[0])
            | (u128::from(r[1]) << 32)
            | (u128::from(r[2]) << 64)
            | (u128::from(r[3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    fn materialize_inline(&mut self, len: u32, pl0: u32, pl1: u32) -> u32 {
        if len == 1 {
            return (pl0 & 0xFF) + 1;
        }
        let id = self.top as u32 + 257;
        self.rules[self.top] = [pl0, pl1, 0, len << 24];
        self.top += 1;
        id
    }

    #[inline(always)]
    fn join_nonempty(
        &mut self,
        lwr: u32,
        lpl0: u32,
        lpl1: u32,
        rwr: u32,
        rpl0: u32,
        rpl1: u32,
    ) -> (u32, u32, u32) {
        let left_len = lwr >> ID_BITS;
        let right_len = rwr >> ID_BITS;
        let left_id = lwr & ID_MASK;
        let right_id = rwr & ID_MASK;
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            let ll = if left_id == 0 {
                left_len
            } else {
                self.rule_len(left_id)
            };
            let rl = if right_id == 0 {
                right_len
            } else {
                self.rule_len(right_id)
            };
            ll + rl
        };
        if len <= 7 {
            // Fast path: 100% register arithmetic, ZERO rules memory writes/reads!
            let lv = u64::from(lpl0) | (u64::from(lpl1) << 32);
            let rv = u64::from(rpl0) | (u64::from(rpl1) << 32);
            let combined = lv | (rv << (8 * left_len));
            return (len << ID_BITS, combined as u32, (combined >> 32) as u32);
        }
        if len < INLINE as u32 {
            let lv = if left_id == 0 {
                u128::from(lpl0) | (u128::from(lpl1) << 32)
            } else {
                self.short_rule_payload(left_id)
            };
            let rv = if right_id == 0 {
                u128::from(rpl0) | (u128::from(rpl1) << 32)
            } else {
                self.short_rule_payload(right_id)
            };
            let bytes = lv | (rv << (8 * left_len)) | (u128::from(len) << 120);
            let id = self.top as u32 + 257;
            self.rules[self.top] = [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ];
            self.top += 1;
            return ((len << ID_BITS) | id, 0, 0);
        }
        // LONG (>= 16 B)
        let lid = if left_id == 0 {
            self.materialize_inline(left_len, lpl0, lpl1)
        } else {
            left_id
        };
        let rid = if right_id == 0 {
            self.materialize_inline(right_len, rpl0, rpl1)
        } else {
            right_id
        };
        let id = self.top as u32 + 257;
        self.rules[self.top] = [lid, rid, len, u32::MAX];
        self.top += 1;
        ((len.min(SATURATED) << ID_BITS) | id, 0, 0)
    }

    #[inline(always)]
    fn join(
        &mut self,
        lwr: u32,
        lpl0: u32,
        lpl1: u32,
        rwr: u32,
        rpl0: u32,
        rpl1: u32,
    ) -> (u32, u32, u32) {
        if lwr == 0 {
            return (rwr, rpl0, rpl1);
        }
        if rwr == 0 {
            return (lwr, lpl0, lpl1);
        }
        self.join_nonempty(lwr, lpl0, lpl1, rwr, rpl0, rpl1)
    }

    fn power(&mut self, wr: u32, pl0: u32, pl1: u32, q: u32) -> (u32, u32, u32) {
        let (mut awr, mut apl0, mut apl1) = (0u32, 0u32, 0u32);
        let (mut bwr, mut bpl0, mut bpl1) = (wr, pl0, pl1);
        let mut e = q;
        loop {
            if e & 1 == 1 {
                (awr, apl0, apl1) = self.join(awr, apl0, apl1, bwr, bpl0, bpl1);
            }
            e >>= 1;
            if e == 0 {
                break (awr, apl0, apl1);
            }
            (bwr, bpl0, bpl1) = self.join(bwr, bpl0, bpl1, bwr, bpl0, bpl1);
        }
    }

    #[inline(never)]
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
        let mut left = *remaining;
        let room = if SPIRALS { SPIRAL_RULES_AOS8 } else { 3 };
        let mut x = self.nodes[0][P0];
        let mut y = self.nodes[0][P1];
        let mut nx = self.nodes[x as usize];
        let mut ny = self.nodes[y as usize];

        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.rules.len() {
                break false;
            }
            let xi = x as usize;
            let yi = y as usize;
            let aw = nx[WD];
            let bw = ny[WD];
            if SPIRALS && x != y {
                if aw > bw && ny[P1] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let (hwr, hpl0, hpl1) = self.power(nx[WR], nx[PL0], nx[PL1], q);
                    let (wr, pl0, pl1) = self.join(hwr, hpl0, hpl1, ny[WR], ny[PL0], ny[PL1]);
                    let ny_mut = &mut self.nodes[yi];
                    ny_mut[WR] = wr;
                    ny_mut[PL0] = pl0;
                    ny_mut[PL1] = pl1;
                    ny[WR] = wr;
                    ny[PL0] = pl0;
                    ny[PL1] = pl1;
                    let rem = aw - q * bw;
                    self.nodes[xi][WD] = rem;
                    nx[WD] = rem;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && nx[P0] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let (twr, tpl0, tpl1) = self.power(ny[WR], ny[PL0], ny[PL1], q);
                    let (wr, pl0, pl1) = self.join(nx[WR], nx[PL0], nx[PL1], twr, tpl0, tpl1);
                    let nx_mut = &mut self.nodes[xi];
                    nx_mut[WR] = wr;
                    nx_mut[PL0] = pl0;
                    nx_mut[PL1] = pl1;
                    nx[WR] = wr;
                    nx[PL0] = pl0;
                    nx[PL1] = pl1;
                    let rem = bw - q * aw;
                    self.nodes[yi][WD] = rem;
                    ny[WD] = rem;
                    left -= q * aw;
                    continue;
                }
            }
            if x == y {
                left -= aw;
                let px = nx[P0];
                let py = nx[P1];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;
                x = px;
                y = py;
                nx = self.nodes[x as usize];
                ny = self.nodes[y as usize];
                continue;
            }
            let (wr, pl0, pl1) = if nx[WR] == 0 {
                (ny[WR], ny[PL0], ny[PL1])
            } else if ny[WR] == 0 {
                (nx[WR], nx[PL0], nx[PL1])
            } else {
                self.join_nonempty(nx[WR], nx[PL0], nx[PL1], ny[WR], ny[PL0], ny[PL1])
            };
            if aw == bw {
                left -= aw;
                let px = nx[P0];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;

                let ny_cur = self.nodes[yi];
                let py0 = ny_cur[P0];
                let ny0 = ny_cur[N0];
                let py1 = ny_cur[P1];

                self.nodes[py0 as usize][N0] = x;
                self.nodes[ny0 as usize][P0] = x;
                let nx_mut = &mut self.nodes[xi];
                nx_mut[P0] = py0;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wr;
                nx_mut[PL0] = pl0;
                nx_mut[PL1] = pl1;

                self.nodes[py1 as usize][N1] = 0;
                self.nodes[0][P1] = py1;

                x = self.nodes[0][P0];
                y = py1;
                nx = self.nodes[x as usize];
                ny = self.nodes[y as usize];
            } else if aw < bw {
                left -= aw;
                let px = nx[P0];
                self.nodes[px as usize][N0] = 0;
                self.nodes[0][P0] = px;

                let ny0 = self.nodes[yi][N0];
                self.nodes[yi][N0] = x;
                let nx_mut = &mut self.nodes[xi];
                nx_mut[P0] = y;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wr;
                nx_mut[PL0] = pl0;
                nx_mut[PL1] = pl1;
                self.nodes[ny0 as usize][P0] = x;

                let rem = bw - aw;
                self.nodes[yi][WD] = rem;
                ny[WD] = rem;
                ny[N0] = x;
                x = self.nodes[0][P0];
                nx = self.nodes[x as usize];
            } else {
                left -= bw;
                let py = ny[P1];
                self.nodes[py as usize][N1] = 0;
                self.nodes[0][P1] = py;

                let nx1 = self.nodes[xi][N1];
                self.nodes[xi][N1] = y;
                let ny_mut = &mut self.nodes[yi];
                ny_mut[P1] = x;
                ny_mut[N1] = nx1;
                ny_mut[WR] = wr;
                ny_mut[PL0] = pl0;
                ny_mut[PL1] = pl1;
                self.nodes[nx1 as usize][P1] = y;

                let rem = aw - bw;
                self.nodes[xi][WD] = rem;
                nx[WD] = rem;
                nx[N1] = y;
                y = self.nodes[0][P1];
                ny = self.nodes[y as usize];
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
                debug_assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.nodes[first][P1] = lo;
            lo += self.nodes[first][WD];
        }
        debug_assert_eq!(lo, hi);
    }

    #[inline(always)]
    fn inline_word(
        &mut self,
        nd: &[u32; 8],
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE], u8, bool) {
        let word = nd[WR];
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if id == 0 {
            // Inline-7 directly in-node! Zero rules lookup!
            let val = u64::from(nd[PL0]) | (u64::from(nd[PL1]) << 32) | (u64::from(byte) << (8 * height));
            let lo = val.to_le_bytes();
            let mut bytes = [0u8; INLINE];
            bytes[0..8].copy_from_slice(&lo);
            return (bytes, (height + 1) as u8, false);
        }
        if height < INLINE {
            let mut bytes = self.short_rule_payload(id).to_le_bytes();
            bytes[height] = byte;
            return (bytes, (height + 1) as u8, false);
        }
        let memoized = self.rules[(id - 257) as usize][3] != u32::MAX;
        let start = spelling.len() as u32;
        self.append(id, stack, spelling);
        spelling.push(byte);
        (long_slot(start, spelling.len() as u32), LONG, memoized)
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

// ---------------------------------------------------------------------------
// Kernel integration entry points
// ---------------------------------------------------------------------------

impl Kernel {
    #[inline(never)]
    pub(super) fn induced_exp(
        &mut self,
        engine: A6bEngine,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        match engine {
            A6bEngine::Aos6Hot(policy) => self.induced_aos6_hot(policy, ns, n, m, thin),
            A6bEngine::Aos8Inline7(policy) => self.induced_aos8_inline7(policy, ns, n, m, thin),
            A6bEngine::Aos6FastPerCh(0) => self.induced_aos6_fast_perch::<0>(ns, n, m, thin),
            A6bEngine::Aos6FastPerCh(1) => self.induced_aos6_fast_perch::<1>(ns, n, m, thin),
            A6bEngine::Aos6FastPerCh(_) => self.induced_aos6_fast_perch::<2>(ns, n, m, thin),
        }
    }

    #[inline(never)]
    fn induced_aos6_fast_perch<const PAIR_MODE: u8>(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        let most = 3 * ns + 3;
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
        let mut e = Aos6HotElim::from_arena(arena, most, 0, 0);
        e.node(0, 0);
        let mut widest = 0u32;
        for sw in strips_raw.chunks_exact(3) {
            let w = sw[2] >> 8;
            let byte = (sw[2] & 0xFF) as u8;
            e.node(w, literal(byte));
            widest = widest.max(w);
        }
        let (mut term0, mut term1) = ((0u32, 0u32), (0u32, 0u32));
        let (mut ord0, mut ord1) = ((0u32, 0u32), (0u32, 0u32));
        let mut x = 0u32;
        for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
            let from = sw[0];
            let width = sw[2] >> 8;
            if x < from {
                let gap = from - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                let gap = s.to - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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
            e.eliminate_2way::<true>(&mut remaining)
        } else {
            e.eliminate_2way::<false>(&mut remaining)
        } {
            let (top, len) = (e.top, e.len);
            let need_rules = if spirals { SPIRAL_RULES_AOS6 } else { 1 };
            grow_edges(edges, 4 * ns + nodes_words + (top + need_rules) * RULE);
            e = Aos6HotElim::from_arena(&mut edges[4 * ns..], most, top, len);
        }

        // Inline two-ended bottom assignment (zero call overhead)
        {
            let sent = e.nodes[0];
            let mut first = sent[N1] as usize;
            let mut last = sent[P1] as usize;
            let (mut lo, mut hi) = (0u32, m);
            while first != last {
                let nf = e.nodes[first];
                let nl = e.nodes[last];
                let next = nf[N1] as usize;
                let prev = nl[P1] as usize;
                let wf = nf[WD];
                hi -= nl[WD];
                e.nodes[first][P1] = lo;
                e.nodes[last][P1] = hi;
                lo += wf;
                if next == last {
                    debug_assert_eq!(lo, hi);
                    first = 0;
                    break;
                }
                first = next;
                last = prev;
            }
            if first != 0 {
                e.nodes[first][P1] = lo;
            }
        }

        let (top, len) = (e.top, e.len);
        let live_len = nodes_words + top * RULE;
        let live = &mut edges[4 * ns..4 * ns + live_len];
        let mut e = Aos6HotElim::from_arena(live, most, top, len);
        begin_inline_persistent(if n >= 65_536 { 1536 } else { 256 }, inline16, lens);

        // Pure L1d-resident stack tables: 1 KiB per_ch (+ 512 B or 1 KiB u64 pair cache).
        let mut per_ch = [0u32; 256];
        let mut lpair = [0u64; 64];
        let mut apair = [0u64; 128];

        let mut cursors = [0usize; 256];
        let mut id = e.nodes[0][N0] as usize;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for (a, &thin_a) in thin.iter().enumerate() {
            cursors[a] = bands.len();
            let end = k + thin_a;
            let tag = (a as u32 + 1) << 23;
            let pkey_hi = (a as u64 + 1) << 22;
            while k < end {
                let nd = e.nodes[id];
                let node_width = nd[WD];
                let node_word = nd[WR];
                let width = (end - k).min(node_width - in_node);
                let dst = nd[P1] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let wid = node_word & ID_MASK;
                    let height = (node_word >> ID_BITS) as usize;
                    if PAIR_MODE == 2 && wid > 256 {
                        let pkey = pkey_hi | u64::from(wid);
                        let pslot = (wid.wrapping_mul(0x9e37_79b9) >> 25) as usize;
                        let pe = apair[pslot];
                        if (pe >> 24) == pkey {
                            let c = (pe & 0x00FF_FFFF) as u32;
                            bands.push(Band::new(k + width, dst, c));
                            in_node += width;
                            k += width;
                            if in_node == node_width {
                                id = nd[N0] as usize;
                                in_node = 0;
                            }
                            continue;
                        }
                    }
                    if height < INLINE {
                        // Direct u128 register assembly + zero-unpack hash!
                        let w_u128 = e.short_payload(wid) | (u128::from(a as u8) << (8 * height));
                        let wlen = (height + 1) as u8;
                        let lo = w_u128 as u64;
                        let hi = (w_u128 >> 64) as u64;
                        let x = lo ^ hi.rotate_left(29) ^ (u64::from(wlen) << 56);
                        let idx = ((x.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56) as usize) & 255;
                        let slot = per_ch[idx];
                        let c = if (slot & !CODE_MASK) == tag {
                            let old = (slot & CODE_MASK) as usize;
                            if lens[old] == wlen && u128::from_ne_bytes(inline16[old]) == w_u128 {
                                old as u32
                            } else {
                                let c = lens.len() as u32;
                                inline16.push(w_u128.to_ne_bytes());
                                lens.push(wlen);
                                per_ch[idx] = tag | c;
                                c
                            }
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(w_u128.to_ne_bytes());
                            lens.push(wlen);
                            per_ch[idx] = tag | c;
                            c
                        };
                        if PAIR_MODE == 2 && wid > 256 {
                            let pkey = pkey_hi | u64::from(wid);
                            let pslot = (wid.wrapping_mul(0x9e37_79b9) >> 25) as usize;
                            apair[pslot] = (pkey << 24) | u64::from(c);
                        }
                        c
                    } else {
                        // LONG word (>= 16 B): check tiny L1d pair cache BEFORE append()!
                        let pkey = pkey_hi | u64::from(wid);
                        if PAIR_MODE == 1 {
                            let pslot = (wid.wrapping_mul(0x9e37_79b9) >> 26) as usize;
                            let pe = lpair[pslot];
                            if (pe >> 24) == pkey {
                                let c = (pe & 0x00FF_FFFF) as u32;
                                bands.push(Band::new(k + width, dst, c));
                                in_node += width;
                                k += width;
                                if in_node == node_width {
                                    id = nd[N0] as usize;
                                    in_node = 0;
                                }
                                continue;
                            }
                        }
                        let spell_start = spelling.len();
                        let memoized = e.rules[(wid - 257) as usize][3] != u32::MAX;
                        e.append(wid, &mut endpoint.stack, spelling);
                        spelling.push(a as u8);
                        let bytes = &spelling[spell_start..];
                        let idx = (hash_long_fast(bytes) as usize) & 255;
                        let slot = per_ch[idx];
                        let c = if (slot & !CODE_MASK) == tag {
                            let old = (slot & CODE_MASK) as usize;
                            if lens[old] == LONG && long_word(&inline16[old], spelling) == bytes {
                                if memoized {
                                    spelling.truncate(spell_start);
                                } else {
                                    spelling.pop();
                                }
                                old as u32
                            } else {
                                let c = lens.len() as u32;
                                inline16.push(long_slot(spell_start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                per_ch[idx] = tag | c;
                                c
                            }
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(long_slot(spell_start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            per_ch[idx] = tag | c;
                            c
                        };
                        if PAIR_MODE == 1 {
                            let pslot = (wid.wrapping_mul(0x9e37_79b9) >> 26) as usize;
                            lpair[pslot] = (pkey << 24) | u64::from(c);
                        } else if PAIR_MODE == 2 {
                            let pslot = (wid.wrapping_mul(0x9e37_79b9) >> 25) as usize;
                            apair[pslot] = (pkey << 24) | u64::from(c);
                        }
                        c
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
        debug_assert_eq!(id, 0);
        cursors
    }

    #[inline(never)]
    fn induced_aos6_hot(
        &mut self,
        policy: DictPolicy,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        if policy == DictPolicy::Orig24K {
            return self.induced_aos6_overlay(ns, n, m, thin);
        }
        let most = 3 * ns + 3;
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
        let mut e = Aos6HotElim::from_arena(arena, most, 0, 0);
        e.node(0, 0);
        let mut widest = 0u32;
        for sw in strips_raw.chunks_exact(3) {
            let w = sw[2] >> 8;
            let byte = (sw[2] & 0xFF) as u8;
            e.node(w, literal(byte));
            widest = widest.max(w);
        }
        let (mut term0, mut term1) = ((0u32, 0u32), (0u32, 0u32));
        let (mut ord0, mut ord1) = ((0u32, 0u32), (0u32, 0u32));
        let mut x = 0u32;
        for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
            let from = sw[0];
            let width = sw[2] >> 8;
            if x < from {
                let gap = from - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                let gap = s.to - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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
            let need_rules = if spirals { SPIRAL_RULES_AOS6 } else { 1 };
            grow_edges(edges, 4 * ns + nodes_words + (top + need_rules) * RULE);
            e = Aos6HotElim::from_arena(&mut edges[4 * ns..], most, top, len);
        }

        e.assign_bottom(m);
        let (top, len) = (e.top, e.len);
        let live_len = nodes_words + top * RULE;
        let live = &mut edges[4 * ns..4 * ns + live_len];
        let mut e = Aos6HotElim::from_arena(live, most, top, len);
        begin_inline_persistent(if n >= 65_536 { 1536 } else { 256 }, inline16, lens);
        let mut dict = FastDict::new(policy, m, inline16, lens, spelling);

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
                let dst = nd[P1] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let spell_start = dict.spelling.len();
                    let wid = node_word & ID_MASK;
                    let memoized = node_word >> ID_BITS >= INLINE as u32
                        && e.rules[(wid - 257) as usize][3] != u32::MAX;
                    let (entry, wlen) = e.inline_word(
                        node_word,
                        a as u8,
                        &mut endpoint.stack,
                        dict.spelling,
                    );
                    dict.intern_word(a, entry, wlen, spell_start, memoized)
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
        debug_assert_eq!(id, 0);
        cursors
    }

    #[inline(never)]
    fn induced_aos8_inline7(
        &mut self,
        policy: DictPolicy,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
    ) -> [usize; 256] {
        let most = 3 * ns + 3;
        let nodes_words = 8 * most;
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
        let mut e = Aos8Inline7Elim::from_arena(arena, most, 0, 0);
        e.node_empty(0);
        let mut widest = 0u32;
        for sw in strips_raw.chunks_exact(3) {
            let w = sw[2] >> 8;
            let byte = (sw[2] & 0xFF) as u8;
            e.node_lit(w, byte);
            widest = widest.max(w);
        }
        let (mut term0, mut term1) = ((0u32, 0u32), (0u32, 0u32));
        let (mut ord0, mut ord1) = ((0u32, 0u32), (0u32, 0u32));
        let mut x = 0u32;
        for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
            let from = sw[0];
            let width = sw[2] >> 8;
            if x < from {
                let gap = from - x;
                widest = widest.max(gap);
                let id = e.node_empty(gap);
                e.append0(&mut ord0, id);
                e.append1(&mut term1, id);
            }
            e.append0(&mut ord0, i as u32 + 1);
            x = from + width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node_empty(n - x);
            e.append0(&mut ord0, id);
            e.append1(&mut term1, id);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                let gap = s.to - x;
                widest = widest.max(gap);
                let id = e.node_empty(gap);
                e.append1(&mut ord1, id);
                e.append0(&mut term0, id);
            }
            e.append1(&mut ord1, i + 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node_empty(n - x);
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
            let need_rules = if spirals { SPIRAL_RULES_AOS8 } else { 3 };
            grow_edges(edges, 4 * ns + nodes_words + (top + need_rules) * RULE);
            e = Aos8Inline7Elim::from_arena(&mut edges[4 * ns..], most, top, len);
        }

        e.assign_bottom(m);
        let (top, len) = (e.top, e.len);
        let live_len = nodes_words + top * RULE;
        let live = &mut edges[4 * ns..4 * ns + live_len];
        let mut e = Aos8Inline7Elim::from_arena(live, most, top, len);
        begin_inline_persistent(if n >= 65_536 { 1536 } else { 256 }, inline16, lens);
        let mut dict = FastDict::new(policy, m, inline16, lens, spelling);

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
                let dst = nd[P1] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let spell_start = dict.spelling.len();
                    let (entry, wlen, memoized) =
                        e.inline_word(&nd, a as u8, &mut endpoint.stack, dict.spelling);
                    dict.intern_word(a, entry, wlen, spell_start, memoized)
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
        debug_assert_eq!(id, 0);
        cursors
    }

    /// Stage 0 exact instrumentation of A6b induction and dictionary anatomy.
    pub(super) fn census_a6b_block(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        out_stats: &mut A6bCensus,
    ) -> [usize; 256] {
        use std::collections::HashSet;
        let most = 3 * ns + 3;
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
        let mut e = Aos6HotElim::from_arena(arena, most, 0, 0);
        e.node(0, 0);
        let mut widest = 0u32;
        for sw in strips_raw.chunks_exact(3) {
            let w = sw[2] >> 8;
            let byte = (sw[2] & 0xFF) as u8;
            e.node(w, literal(byte));
            widest = widest.max(w);
        }
        let (mut term0, mut term1) = ((0u32, 0u32), (0u32, 0u32));
        let (mut ord0, mut ord1) = ((0u32, 0u32), (0u32, 0u32));
        let mut x = 0u32;
        for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
            let from = sw[0];
            let width = sw[2] >> 8;
            if x < from {
                let gap = from - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                let gap = s.to - x;
                widest = widest.max(gap);
                let id = e.node(gap, 0);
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

        out_stats.blocks += 1;
        out_stats.total_ns += ns as u64;
        out_stats.total_nodes += e.len as u64;

        // Instrumented elimination loop
        let mut remaining = n;
        let spirals = widest > CERTIFIED_WIDTH;
        let room = if spirals { SPIRAL_RULES_AOS6 } else { 1 };
        loop {
            if remaining == 0 {
                break;
            }
            if e.top + room > e.rules.len() {
                let (top, len) = (e.top, e.len);
                grow_edges(edges, 4 * ns + nodes_words + (top + room) * RULE);
                e = Aos6HotElim::from_arena(&mut edges[4 * ns..], most, top, len);
            }
            let sent = e.nodes[0];
            let xid = sent[P0];
            let yid = sent[P1];
            let xi = xid as usize;
            let yi = yid as usize;
            let nx = e.nodes[xi];
            let ny = e.nodes[yi];
            let aw = nx[WD];
            let bw = ny[WD];
            out_stats.total_steps += 1;
            if spirals && xid != yid {
                if aw > bw && ny[P1] == xid && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = e.power(nx[WR], q);
                    let wd = e.join(head, ny[WR]);
                    e.nodes[yi][WR] = wd;
                    e.nodes[xi][WD] = aw - q * bw;
                    remaining -= q * bw;
                    continue;
                }
                if aw < bw && nx[P0] == yid && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = e.power(ny[WR], q);
                    let wd = e.join(nx[WR], tail);
                    e.nodes[xi][WR] = wd;
                    e.nodes[yi][WD] = bw - q * aw;
                    remaining -= q * aw;
                    continue;
                }
            }
            if xid == yid {
                out_stats.steps_self += 1;
                remaining -= aw;
                let px = nx[P0];
                let py = nx[P1];
                e.nodes[px as usize][N0] = 0;
                e.nodes[0][P0] = px;
                e.nodes[py as usize][N1] = 0;
                e.nodes[0][P1] = py;
                continue;
            }
            out_stats.joins_total += 1;
            let wd = if nx[WR] == 0 || ny[WR] == 0 {
                out_stats.joins_empty += 1;
                if nx[WR] == 0 {
                    ny[WR]
                } else {
                    nx[WR]
                }
            } else {
                let res = e.join_nonempty(nx[WR], ny[WR]);
                let jlen = res >> ID_BITS;
                if jlen <= 7 {
                    out_stats.joins_len_le7 += 1;
                } else if jlen < INLINE as u32 {
                    out_stats.joins_len_8_15 += 1;
                } else {
                    out_stats.joins_len_long += 1;
                }
                res
            };
            if aw == bw {
                out_stats.steps_eq += 1;
                remaining -= aw;
                let px = nx[P0];
                e.nodes[px as usize][N0] = 0;
                e.nodes[0][P0] = px;
                let ny_cur = e.nodes[yi];
                let py0 = ny_cur[P0];
                let ny0 = ny_cur[N0];
                let py1 = ny_cur[P1];
                e.nodes[py0 as usize][N0] = xid;
                e.nodes[ny0 as usize][P0] = xid;
                let nx_mut = &mut e.nodes[xi];
                nx_mut[P0] = py0;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wd;
                e.nodes[py1 as usize][N1] = 0;
                e.nodes[0][P1] = py1;
            } else if aw < bw {
                out_stats.steps_lt += 1;
                remaining -= aw;
                let px = nx[P0];
                e.nodes[px as usize][N0] = 0;
                e.nodes[0][P0] = px;
                let ny0 = e.nodes[yi][N0];
                e.nodes[yi][N0] = xid;
                let nx_mut = &mut e.nodes[xi];
                nx_mut[P0] = yid;
                nx_mut[N0] = ny0;
                nx_mut[WR] = wd;
                e.nodes[ny0 as usize][P0] = xid;
                e.nodes[yi][WD] = bw - aw;
            } else {
                out_stats.steps_gt += 1;
                remaining -= bw;
                let py = ny[P1];
                e.nodes[py as usize][N1] = 0;
                e.nodes[0][P1] = py;
                let nx1 = e.nodes[xi][N1];
                e.nodes[xi][N1] = yid;
                let ny_mut = &mut e.nodes[yi];
                ny_mut[P1] = xid;
                ny_mut[N1] = nx1;
                ny_mut[WR] = wd;
                e.nodes[nx1 as usize][P1] = yid;
                e.nodes[xi][WD] = aw - bw;
            }
        }

        e.assign_bottom(m);
        let (top, len) = (e.top, e.len);
        let live_len = nodes_words + top * RULE;
        let live = &mut edges[4 * ns..4 * ns + live_len];
        let mut e = Aos6HotElim::from_arena(live, most, top, len);
        begin_inline_persistent(if n >= 65_536 { 1536 } else { 256 }, inline16, lens);

        let mut pairs = vec![0u32; 2 * 1024];
        let mut seen_exact: HashSet<Vec<u8>> = HashSet::new();
        let mut block_nonlit = 0u64;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let max_fast_words = (((u32::MAX >> 1) >> bits) as u64) + 1;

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
                let dst = nd[P1] + in_node;
                out_stats.bands_total += 1;
                let code = if node_word == 0 {
                    out_stats.bands_lit += 1;
                    a as u32
                } else {
                    out_stats.bands_nonlit += 1;
                    block_nonlit += 1;
                    let wid = node_word & ID_MASK;
                    let key = (wid << 8) | (a as u32);
                    let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                    if pairs[slot] == key {
                        out_stats.pairs_hits += 1;
                    }
                    let spell_start = spelling.len();
                    let (entry, wlen) = e.inline_word(node_word, a as u8, &mut endpoint.stack, spelling);
                    let bytes: Vec<u8> = if wlen == LONG {
                        spelling[spell_start..].to_vec()
                    } else {
                        entry[..wlen as usize].to_vec()
                    };
                    let blen = bytes.len();
                    if blen == 2 {
                        out_stats.bands_len2 += 1;
                    } else if blen <= 7 {
                        out_stats.bands_len3_7 += 1;
                    } else if blen < INLINE {
                        out_stats.bands_len8_15 += 1;
                    } else {
                        out_stats.bands_long += 1;
                        out_stats.spelling_bytes_raw += blen as u64;
                    }
                    let is_new = seen_exact.insert(bytes);
                    if !is_new {
                        if blen == 2 {
                            out_stats.contents_hits_len2 += 1;
                        } else if blen <= 7 {
                            out_stats.contents_hits_len3_7 += 1;
                        } else if blen < INLINE {
                            out_stats.contents_hits_len8_15 += 1;
                        } else {
                            out_stats.contents_hits_long += 1;
                        }
                    } else {
                        out_stats.unique_nonlit_words += 1;
                        if blen >= INLINE {
                            out_stats.spelling_bytes_dedup += blen as u64;
                        }
                    }
                    let code = lens.len() as u32;
                    inline16.push(entry);
                    lens.push(wlen);
                    pairs[slot] = key;
                    pairs[slot + 1] = code;
                    code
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
        if block_nonlit > out_stats.max_nonlit_bands_in_block {
            out_stats.max_nonlit_bands_in_block = block_nonlit;
        }
        if 256 + block_nonlit > max_fast_words {
            out_stats.blocks_would_exceed_fast_codes_zerohash += 1;
        }
        cursors
    }
}
