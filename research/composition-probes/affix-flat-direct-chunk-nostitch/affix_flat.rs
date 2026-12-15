//! AffixFlat: zero-DAG, zero-512KiB-arena immediate elimination with:
//! - Short words (`<= 15 B`) kept inline as `u128` payloads co-located inside `edges` (no writes to spelling).
//! - `LONG` words (`>= 16 B`) represented as shared-action `(base_start: u32, base_len: u32, suffix: u64)`
//!   descriptors (`suffix_len` in `0..=8`), so right-peels `LONG + short (<= 8 B)` share the base action
//!   with zero copying into temporary spelling.
//! - Post-elimination live `LONG`-base compaction & deduplication into L2-resident `self.spelling`,
//!   packing `(base_start, base_len, suffix[8])` directly into `inline16[code]` with
//!   `lens[code] = AFFIX_LONG_BASE | suffix_len` (`128..=136`).
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::{begin_inline, Band, Counts, Kernel, Strip, INLINE};
use super::{CERTIFIED_WIDTH, NARROW_NODES};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

/// `lens[code]` encoding for AffixFlat LONG descriptors:
/// - `0..=16`: inline short word of exact length `len` in `inline16[code][..len]`.
/// - `128..=136`: AffixFlat LONG word with `base = spelling[start..start+base_len]`
///   followed by `suffix_len = (len & 0x7F)` inline bytes in `inline16[code][8..8+suffix_len]`.
pub(crate) const AFFIX_LONG_BIT: u8 = 0x80;

/// Hard safety cap on temporary LONG elimination scratch (2 MiB); on Wikidata peaks well below 256 KiB.
const MAX_TEMP_SPELLING: usize = 2 * 1024 * 1024;

// Structural census / telemetry counters (relaxed atomics, updated once per block when enabled)
static CENSUS_BLOCKS: AtomicUsize = AtomicUsize::new(0);
static CENSUS_SHORT_JOINS: AtomicU64 = AtomicU64::new(0);
static CENSUS_SHORT_TO_LONG: AtomicU64 = AtomicU64::new(0);
static CENSUS_AFFIX_HITS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_SPILLS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_BASE_BANDS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_BASE_DEDUP_HITS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_CODE_DEDUP_HITS: AtomicU64 = AtomicU64::new(0);
static CENSUS_SHORT_BANDS: AtomicU64 = AtomicU64::new(0);
static CENSUS_SHORT_DEDUP_HITS: AtomicU64 = AtomicU64::new(0);
static CENSUS_SUM_TEMP_BYTES: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_TEMP_BYTES: AtomicUsize = AtomicUsize::new(0);
static CENSUS_SUM_FINAL_BYTES: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_FINAL_BYTES: AtomicUsize = AtomicUsize::new(0);
static CENSUS_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static CENSUS_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);

pub fn reset_census() {
    CENSUS_BLOCKS.store(0, Relaxed);
    CENSUS_SHORT_JOINS.store(0, Relaxed);
    CENSUS_SHORT_TO_LONG.store(0, Relaxed);
    CENSUS_AFFIX_HITS.store(0, Relaxed);
    CENSUS_LONG_SPILLS.store(0, Relaxed);
    CENSUS_LONG_BASE_BANDS.store(0, Relaxed);
    CENSUS_LONG_BASE_DEDUP_HITS.store(0, Relaxed);
    CENSUS_LONG_CODE_DEDUP_HITS.store(0, Relaxed);
    CENSUS_SHORT_BANDS.store(0, Relaxed);
    CENSUS_SHORT_DEDUP_HITS.store(0, Relaxed);
    CENSUS_SUM_TEMP_BYTES.store(0, Relaxed);
    CENSUS_MAX_TEMP_BYTES.store(0, Relaxed);
    CENSUS_SUM_FINAL_BYTES.store(0, Relaxed);
    CENSUS_MAX_FINAL_BYTES.store(0, Relaxed);
    CENSUS_SUM_CODES.store(0, Relaxed);
    CENSUS_MAX_CODES.store(0, Relaxed);
    CENSUS_OVERFLOWS.store(0, Relaxed);
}

pub fn census_snapshot() -> [u64; 17] {
    [
        CENSUS_BLOCKS.load(Relaxed) as u64,
        CENSUS_SHORT_JOINS.load(Relaxed),
        CENSUS_SHORT_TO_LONG.load(Relaxed),
        CENSUS_AFFIX_HITS.load(Relaxed),
        CENSUS_LONG_SPILLS.load(Relaxed),
        CENSUS_LONG_BASE_BANDS.load(Relaxed),
        CENSUS_LONG_BASE_DEDUP_HITS.load(Relaxed),
        CENSUS_LONG_CODE_DEDUP_HITS.load(Relaxed),
        CENSUS_SHORT_BANDS.load(Relaxed),
        CENSUS_SHORT_DEDUP_HITS.load(Relaxed),
        CENSUS_SUM_TEMP_BYTES.load(Relaxed),
        CENSUS_MAX_TEMP_BYTES.load(Relaxed) as u64,
        CENSUS_SUM_FINAL_BYTES.load(Relaxed),
        CENSUS_MAX_FINAL_BYTES.load(Relaxed) as u64,
        CENSUS_SUM_CODES.load(Relaxed),
        CENSUS_MAX_CODES.load(Relaxed) as u64,
        CENSUS_OVERFLOWS.load(Relaxed) as u64,
    ]
}

/// Reusable per-worker scratch for AffixFlat (strictly compact, L2-resident).
#[derive(Default)]
pub(crate) struct AffixScratch {
    /// Temporary LONG base bytes produced during elimination (short words never enter here).
    temp: Vec<u8>,
    /// Compacted unique LONG base metadata `(start_in_spelling, len)` indexed by base_id (`1..`).
    bases: Vec<(u32, u32)>,
    /// Direct-mapped 2048-entry hash table mapping LONG base content hash -> `base_id` (`0` = empty).
    base_ht: Vec<u32>,
    /// Direct-mapped 2048-entry hash table mapping `(base_start, base_len, suffix_len, suffix_u64)` -> `code`.
    code_ht: Vec<u32>,
    /// Optional 4096-entry direct-mapped hash table for 1-cycle `u128` short-word dedup (`SHORT_DEDUP = true`).
    short_ht: Vec<u32>,
}

impl AffixScratch {
    pub(crate) fn retained_bytes(&self) -> usize {
        self.temp.capacity()
            + self.bases.capacity() * std::mem::size_of::<(u32, u32)>()
            + self.base_ht.capacity() * 4
            + self.code_ht.capacity() * 4
            + self.short_ht.capacity() * 4
    }
}

/// A 20-byte value-type word payload stored inside an elimination node.
/// - `tag == 0`: empty word (`w == 0`).
/// - `1 <= tag <= 15`: inline short word of length `tag`; bytes `0..tag` in `w0..w3` (little-endian `u128`),
///   with all bytes `tag..16` guaranteed zero.
/// - `tag >= 16`: LONG word with `suffix_len = tag - 16` (`0..=8`);
///   `w0 = base_start`, `w1 = base_len`, `(w2, w3) = suffix: u64` (bytes `0..suffix_len`, higher bytes zero).
#[derive(Clone, Copy, Default)]
struct Word {
    tag: u32,
    w0: u32,
    w1: u32,
    w2: u32,
    w3: u32,
}

impl Word {
    #[inline(always)]
    fn empty() -> Self {
        Self::default()
    }

    #[inline(always)]
    fn literal(byte: u8) -> Self {
        Self {
            tag: 1,
            w0: u32::from(byte),
            w1: 0,
            w2: 0,
            w3: 0,
        }
    }

    #[inline(always)]
    fn from_u128(len: u32, val: u128) -> Self {
        Self {
            tag: len,
            w0: val as u32,
            w1: (val >> 32) as u32,
            w2: (val >> 64) as u32,
            w3: (val >> 96) as u32,
        }
    }

    #[inline(always)]
    fn as_u128(self) -> u128 {
        u128::from(self.w0)
            | (u128::from(self.w1) << 32)
            | (u128::from(self.w2) << 64)
            | (u128::from(self.w3) << 96)
    }

    #[inline(always)]
    fn long(base_start: u32, base_len: u32, suffix_len: u32, suffix: u64) -> Self {
        Self {
            tag: 16 + suffix_len,
            w0: base_start,
            w1: base_len,
            w2: suffix as u32,
            w3: (suffix >> 32) as u32,
        }
    }

    #[inline(always)]
    fn suffix_u64(self) -> u64 {
        u64::from(self.w2) | (u64::from(self.w3) << 32)
    }

    #[inline(always)]
    fn total_len(self) -> usize {
        if self.tag < 16 {
            self.tag as usize
        } else {
            self.w1 as usize + (self.tag - 16) as usize
        }
    }
}

trait AffixLinks {
    /// Total `u32` words per node inside `edges`:
    /// Narrow: 2 link words + width + tag + 4 payload words = 8 words (32 B).
    /// Wide:   4 link words + width + tag + 4 payload words = 10 words (40 B).
    const STRIDE: usize;
    const BOTTOM: usize;
    const WIDTH: usize;
    const WORD: usize;

    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

struct AffixNarrow;
struct AffixWide;

impl AffixLinks for AffixNarrow {
    const STRIDE: usize = 8;
    const BOTTOM: usize = 1;
    const WIDTH: usize = 2;
    const WORD: usize = 3;

    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 8 + side] & 0xFFFF
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 8 + side] >> 16
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 8 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 8 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
}

impl AffixLinks for AffixWide {
    const STRIDE: usize = 10;
    const BOTTOM: usize = 2;
    const WIDTH: usize = 4;
    const WORD: usize = 5;

    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 10 + 2 * side]
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 10 + 2 * side + 1]
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 10 + 2 * side] = to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 10 + 2 * side + 1] = to;
    }
}

struct AffixElim<'a, L: AffixLinks> {
    a: &'a mut [u32],
    temp: &'a mut Vec<u8>,
    nodes: u32,
    failed: bool,
    // Local census counters (zero atomic traffic inside inner loop)
    short_joins: u64,
    short_to_long: u64,
    affix_hits: u64,
    long_spills: u64,
    _links: std::marker::PhantomData<L>,
}

impl<L: AffixLinks> AffixElim<'_, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::WIDTH]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::WIDTH] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> Word {
        let o = id as usize * L::STRIDE + L::WORD;
        Word {
            tag: self.a[o],
            w0: self.a[o + 1],
            w1: self.a[o + 2],
            w2: self.a[o + 3],
            w3: self.a[o + 4],
        }
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: Word) {
        let o = id as usize * L::STRIDE + L::WORD;
        self.a[o] = w.tag;
        self.a[o + 1] = w.w0;
        self.a[o + 2] = w.w1;
        self.a[o + 3] = w.w2;
        self.a[o + 4] = w.w3;
    }

    fn node(&mut self, width: u32, word: Word) -> u32 {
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

    #[inline(always)]
    fn push_word_bytes(&mut self, w: Word) {
        if w.tag < 16 {
            let b = w.as_u128().to_le_bytes();
            self.temp.extend_from_slice(&b[..w.tag as usize]);
        } else {
            let start = w.w0 as usize;
            let len = w.w1 as usize;
            self.temp.extend_from_within(start..start + len);
            let slen = (w.tag - 16) as usize;
            if slen > 0 {
                let sb = w.suffix_u64().to_le_bytes();
                self.temp.extend_from_slice(&sb[..slen]);
            }
        }
    }

    #[inline(always)]
    fn join<const CENSUS: bool>(&mut self, x: Word, y: Word) -> Word {
        if x.tag == 0 {
            return y;
        }
        if y.tag == 0 {
            return x;
        }
        if x.tag < 16 && y.tag < 16 {
            let total = x.tag + y.tag;
            if total < 16 {
                if CENSUS {
                    self.short_joins += 1;
                }
                let combined = x.as_u128() | (y.as_u128() << (8 * x.tag));
                return Word::from_u128(total, combined);
            }
            if CENSUS {
                self.short_to_long += 1;
            }
            if self.temp.len() + total as usize > MAX_TEMP_SPELLING {
                self.failed = true;
                return Word::empty();
            }
            let start = self.temp.len() as u32;
            let xb = x.as_u128().to_le_bytes();
            let yb = y.as_u128().to_le_bytes();
            self.temp.extend_from_slice(&xb[..x.tag as usize]);
            self.temp.extend_from_slice(&yb[..y.tag as usize]);
            return Word::long(start, total, 0, 0);
        }
        // Affix shared-action fast path: LONG + short fits in inline 8-byte suffix!
        if x.tag >= 16 && y.tag < 16 {
            let slen = x.tag - 16;
            if slen + y.tag <= 8 {
                if CENSUS {
                    self.affix_hits += 1;
                }
                let ys = u64::from(y.w0) | (u64::from(y.w1) << 32);
                let new_s = x.suffix_u64() | (ys << (8 * slen));
                return Word::long(x.w0, x.w1, slen + y.tag, new_s);
            }
        }
        self.join_spill::<CENSUS>(x, y)
    }

    #[cold]
    #[inline(never)]
    fn join_spill<const CENSUS: bool>(&mut self, x: Word, y: Word) -> Word {
        if CENSUS {
            self.long_spills += 1;
        }
        let total = x.total_len() + y.total_len();
        if self.temp.len() + total > MAX_TEMP_SPELLING {
            self.failed = true;
            return Word::empty();
        }
        let start = self.temp.len() as u32;
        self.push_word_bytes(x);
        self.push_word_bytes(y);
        Word::long(start, total as u32, 0, 0)
    }

    fn power<const CENSUS: bool>(&mut self, word: Word, q: u32) -> Word {
        let (mut acc, mut base, mut e) = (Word::empty(), word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join::<CENSUS>(acc, base);
            }
            e >>= 1;
            if e == 0 || self.failed {
                break acc;
            }
            base = self.join::<CENSUS>(base, base);
            if self.failed {
                break Word::empty();
            }
        }
    }

    fn eliminate<const SPIRALS: bool, const CENSUS: bool>(
        &mut self,
        remaining: &mut u32,
        steps: &mut usize,
    ) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power::<CENSUS>(self.word(x), q);
                    let word = self.join::<CENSUS>(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power::<CENSUS>(self.word(y), q);
                    let word = self.join::<CENSUS>(self.word(x), tail);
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
            let word = self.join::<CENSUS>(self.word(x), self.word(y));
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
}

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let n = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(n - 8);
    let mid = part((n >> 1) - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

#[inline(always)]
fn hash_u128(val: u128, len: u8) -> usize {
    let lo = val as u64;
    let hi = (val >> 64) as u64;
    let h = lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ u64::from(len).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 4095
}

#[inline(always)]
fn affix_slot(base_start: u32, base_len: u32, suffix: u64) -> [u8; INLINE] {
    let mut s = [0u8; INLINE];
    s[0..4].copy_from_slice(&base_start.to_le_bytes());
    s[4..8].copy_from_slice(&base_len.to_le_bytes());
    s[8..16].copy_from_slice(&suffix.to_le_bytes());
    s
}

#[inline(always)]
pub(crate) fn affix_base<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let len = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..start + len]
}

impl Kernel {
    pub(crate) fn arena_words_affix(&self, ns: usize, m: usize) -> usize {
        let stride = if Self::nodes_most(ns) > NARROW_NODES {
            AffixWide::STRIDE
        } else {
            AffixNarrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(crate) fn induced_affix<const SHORT_DEDUP: bool, const CENSUS: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<[usize; 256]> {
        let most = Self::nodes_most(ns);
        if most > NARROW_NODES {
            self.induced_affix_with::<AffixWide, SHORT_DEDUP, CENSUS>(ns, n, thin, stats, most)
        } else {
            self.induced_affix_with::<AffixNarrow, SHORT_DEDUP, CENSUS>(ns, n, thin, stats, most)
        }
    }

    fn induced_affix_with<L: AffixLinks, const SHORT_DEDUP: bool, const CENSUS: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<[usize; 256]> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            affix,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        affix.temp.clear();
        if n >= 65_536 && affix.temp.capacity() < 64 * 1024 {
            affix.temp.reserve_exact(64 * 1024 - affix.temp.capacity());
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = AffixElim::<L> {
            a: arena,
            temp: &mut affix.temp,
            nodes: 0,
            failed: false,
            short_joins: 0,
            short_to_long: 0,
            affix_hits: 0,
            long_spills: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, Word::empty());
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, Word::literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, Word::empty());
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, Word::empty());
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, Word::empty());
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, Word::empty());
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true, CENSUS>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false, CENSUS>(&mut remaining, &mut steps);
        }
        if e.failed {
            if CENSUS {
                CENSUS_OVERFLOWS.fetch_add(1, Relaxed);
            }
            return None;
        }
        stats.steps = steps;
        stats.rules = 0;
        e.assign_bottom(stats.retained as u32);
        let (short_joins, short_to_long, affix_hits, long_spills) =
            (e.short_joins, e.short_to_long, e.affix_hits, e.long_spills);

        // Prepare compact L2-resident spelling & direct-mapped dedup tables (only touched when needed)
        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 48 * 1024 {
            spelling.reserve_exact(48 * 1024 - spelling.capacity());
        }
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);

        affix.bases.clear();
        affix.bases.push((0, 0)); // sentinel 0
        if affix.base_ht.len() != 2048 {
            affix.base_ht.resize(2048, 0);
        } else {
            affix.base_ht.fill(0);
        }
        if affix.code_ht.len() != 2048 {
            affix.code_ht.resize(2048, 0);
        } else {
            affix.code_ht.fill(0);
        }
        if SHORT_DEDUP {
            if affix.short_ht.len() != 4096 {
                affix.short_ht.resize(4096, 0);
            } else {
                affix.short_ht.fill(0);
            }
        }

        let mut cursors = [0usize; 256];
        let mut id = L::next(arena, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;

        let mut long_base_bands = 0u64;
        let mut long_base_hits = 0u64;
        let mut long_code_hits = 0u64;
        let mut short_bands = 0u64;
        let mut short_hits = 0u64;

        // Compact & deduplicate one LONG base slice from temp into final spelling
        let compact_base = |raw: &[u8],
                            spelling: &mut Vec<u8>,
                            bases: &mut Vec<(u32, u32)>,
                            base_ht: &mut [u32],
                            hits: &mut u64|
         -> (u32, u32) {
            let blen = raw.len() as u32;
            let h = (hash_bytes(raw) as usize) & 2047;
            let bid = base_ht[h] as usize;
            if bid != 0 {
                let (s, l) = bases[bid];
                if l == blen && &spelling[s as usize..s as usize + l as usize] == raw {
                    if CENSUS {
                        *hits += 1;
                    }
                    return (s, l);
                }
            }
            let start = spelling.len() as u32;
            spelling.extend_from_slice(raw);
            let new_bid = bases.len() as u32;
            bases.push((start, blen));
            base_ht[h] = new_bid;
            (start, blen)
        };

        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            let byte = a as u8;
            while k < end {
                let o = id as usize * L::STRIDE;
                let node_width = arena[o + L::WIDTH];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = arena[o + L::BOTTOM] + in_node;
                let w = Word {
                    tag: arena[o + L::WORD],
                    w0: arena[o + L::WORD + 1],
                    w1: arena[o + L::WORD + 2],
                    w2: arena[o + L::WORD + 3],
                    w3: arena[o + L::WORD + 4],
                };
                let code = if w.tag == 0 {
                    u32::from(byte)
                } else if w.tag < 16 {
                    if CENSUS {
                        short_bands += 1;
                    }
                    let m = w.tag as usize;
                    let len = (m + 1) as u8;
                    let val = w.as_u128() | (u128::from(byte) << (8 * m));
                    let entry = val.to_le_bytes();
                    if SHORT_DEDUP {
                        let h = hash_u128(val, len);
                        let old = affix.short_ht[h] as usize;
                        if old != 0 && lens[old] == len && inline16[old] == entry {
                            if CENSUS {
                                short_hits += 1;
                            }
                            old as u32
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(entry);
                            lens.push(len);
                            affix.short_ht[h] = c;
                            c
                        }
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(entry);
                        lens.push(len);
                        c
                    }
                } else {
                    if CENSUS {
                        long_base_bands += 1;
                    }
                    let slen = (w.tag - 16) as usize;
                    let raw_start = w.w0 as usize;
                    let raw_len = w.w1 as usize;
                    let (base_start, base_len, new_slen, new_suffix) = if slen < 8 {
                        let (bs, bl) = compact_base(
                            &affix.temp[raw_start..raw_start + raw_len],
                            spelling,
                            &mut affix.bases,
                            &mut affix.base_ht,
                            &mut long_base_hits,
                        );
                        let nsuf = w.suffix_u64() | (u64::from(byte) << (8 * slen));
                        (bs, bl, slen + 1, nsuf)
                    } else {
                        // Rare slen == 8: materialize base + 8-byte suffix into temp, then compact,
                        // keeping `byte` as a 1-byte suffix.
                        let mat_start = affix.temp.len();
                        affix
                            .temp
                            .extend_from_within(raw_start..raw_start + raw_len);
                        affix.temp.extend_from_slice(&w.suffix_u64().to_le_bytes());
                        let (bs, bl) = compact_base(
                            &affix.temp[mat_start..],
                            spelling,
                            &mut affix.bases,
                            &mut affix.base_ht,
                            &mut long_base_hits,
                        );
                        affix.temp.truncate(mat_start);
                        (bs, bl, 1usize, u64::from(byte))
                    };
                    let ltag = AFFIX_LONG_BIT | (new_slen as u8);
                    let entry = affix_slot(base_start, base_len, new_suffix);
                    let ch = ((u64::from(base_start).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ new_suffix.wrapping_mul(0xBF58_476D_1CE4_E5B9)
                        ^ u64::from(ltag)) as usize)
                        & 2047;
                    let old = affix.code_ht[ch] as usize;
                    if old != 0 && lens[old] == ltag && inline16[old] == entry {
                        if CENSUS {
                            long_code_hits += 1;
                        }
                        old as u32
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(entry);
                        lens.push(ltag);
                        affix.code_ht[ch] = c;
                        c
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(arena, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        if CENSUS {
            CENSUS_BLOCKS.fetch_add(1, Relaxed);
            CENSUS_SHORT_JOINS.fetch_add(short_joins, Relaxed);
            CENSUS_SHORT_TO_LONG.fetch_add(short_to_long, Relaxed);
            CENSUS_AFFIX_HITS.fetch_add(affix_hits, Relaxed);
            CENSUS_LONG_SPILLS.fetch_add(long_spills, Relaxed);
            CENSUS_LONG_BASE_BANDS.fetch_add(long_base_bands, Relaxed);
            CENSUS_LONG_BASE_DEDUP_HITS.fetch_add(long_base_hits, Relaxed);
            CENSUS_LONG_CODE_DEDUP_HITS.fetch_add(long_code_hits, Relaxed);
            CENSUS_SHORT_BANDS.fetch_add(short_bands, Relaxed);
            CENSUS_SHORT_DEDUP_HITS.fetch_add(short_hits, Relaxed);
            CENSUS_SUM_TEMP_BYTES.fetch_add(affix.temp.len() as u64, Relaxed);
            CENSUS_MAX_TEMP_BYTES.fetch_max(affix.temp.len(), Relaxed);
            CENSUS_SUM_FINAL_BYTES.fetch_add(spelling.len() as u64, Relaxed);
            CENSUS_MAX_FINAL_BYTES.fetch_max(spelling.len(), Relaxed);
            CENSUS_SUM_CODES.fetch_add(lens.len() as u64, Relaxed);
            CENSUS_MAX_CODES.fetch_max(lens.len(), Relaxed);
        }

        Some(cursors)
    }
}
