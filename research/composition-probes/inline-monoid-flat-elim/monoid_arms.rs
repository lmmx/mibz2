//! Register-inline word-monoid elimination arms for `out_scratch_flat.rs`.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`). All arms preserve exact block bytes,
//! CRCs, malformed-input behaviour, spirals, Wide (>65535 nodes), and off-cycle thick strips.
//!
//! Arms (selected by `MONOID_ARM` atomic):
//! - 0: Stock `out_scratch_flat`
//! - 1: `inline3_flat` — 0..3B inline in existing `u32` word (+0 B/node), `FlatSlice` for >=4B,
//!      register-cached live tails, pre-copy `LONG` dedup
//! - 2: `inline7_flat` — 0..7B inline in `u64` word (+1 `u32`/node), `FlatSlice` for >=8B,
//!      register-cached live tails, pre-copy `LONG` dedup
//! - 3: `inline3_lazy` — 0..3B inline in existing `u32` word (+0 B/node), L1-hot `TinyFlat` (4..15B),
//!      `LazyLong` binary rules in dead `edges` (>=16B), register-cached live tails, pre-copy `LONG` dedup
//! - 4: `inline7_lazy` — 0..7B inline in `u64` word (+1 `u32`/node), L1-hot `TinyFlat` (8..15B),
//!      `LazyLong` binary rules in dead `edges` (>=16B), register-cached live tails, pre-copy `LONG` dedup

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

pub static MONOID_ARM: AtomicUsize = AtomicUsize::new(0);
pub static MONOID_METER: AtomicUsize = AtomicUsize::new(0);

pub struct StageTimers {
    pub form_ns: AtomicU64,
    pub elim_ns: AtomicU64,
    pub bottom_ns: AtomicU64,
    pub seal_ns: AtomicU64,
    pub total_ns: AtomicU64,
    pub tape_bytes: AtomicU64,
    pub tape_pages: AtomicU64,
    pub fallbacks: AtomicU64,
    pub blocks: AtomicU64,
}

impl StageTimers {
    const fn new() -> Self {
        Self {
            form_ns: AtomicU64::new(0),
            elim_ns: AtomicU64::new(0),
            bottom_ns: AtomicU64::new(0),
            seal_ns: AtomicU64::new(0),
            total_ns: AtomicU64::new(0),
            tape_bytes: AtomicU64::new(0),
            tape_pages: AtomicU64::new(0),
            fallbacks: AtomicU64::new(0),
            blocks: AtomicU64::new(0),
        }
    }
    pub fn reset(&self) {
        self.form_ns.store(0, Ordering::Relaxed);
        self.elim_ns.store(0, Ordering::Relaxed);
        self.bottom_ns.store(0, Ordering::Relaxed);
        self.seal_ns.store(0, Ordering::Relaxed);
        self.total_ns.store(0, Ordering::Relaxed);
        self.tape_bytes.store(0, Ordering::Relaxed);
        self.tape_pages.store(0, Ordering::Relaxed);
        self.fallbacks.store(0, Ordering::Relaxed);
        self.blocks.store(0, Ordering::Relaxed);
    }
    pub fn snapshot(&self) -> [u64; 9] {
        [
            self.form_ns.load(Ordering::Relaxed),
            self.elim_ns.load(Ordering::Relaxed),
            self.bottom_ns.load(Ordering::Relaxed),
            self.seal_ns.load(Ordering::Relaxed),
            self.total_ns.load(Ordering::Relaxed),
            self.tape_bytes.load(Ordering::Relaxed),
            self.tape_pages.load(Ordering::Relaxed),
            self.fallbacks.load(Ordering::Relaxed),
            self.blocks.load(Ordering::Relaxed),
        ]
    }
}

pub static TIMERS: StageTimers = StageTimers::new();

#[inline(always)]
fn tick_if(meter: bool) -> Option<std::time::Instant> {
    if meter {
        Some(std::time::Instant::now())
    } else {
        None
    }
}

#[inline(always)]
fn add_ns(slot: &AtomicU64, t: Option<std::time::Instant>) {
    if let Some(t0) = t {
        slot.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

/// Pre-copy hash of `(prefix || a)` where `prefix.len() >= 16`, bit-identical to `long_hash`.
#[inline(always)]
fn long_hash_plus(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!(wlen >= INLINE);
    let full_len = wlen + 1;
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let tail8 = u64::from_le_bytes(prefix[wlen - 8..wlen].try_into().unwrap());
    let high = (tail8 >> 8) | (u64::from(a) << 56);
    let mid_off = full_len / 2 - 4;
    let middle = u64::from_le_bytes(prefix[mid_off..mid_off + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (full_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

#[inline(always)]
fn seal_long_precopy(
    prefix: &[u8],
    a: u8,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    long_table: &mut [u32],
) -> u32 {
    const LONG_TABLE: usize = 1024;
    let wlen = prefix.len();
    if !long_table.is_empty() {
        let idx = long_hash_plus(prefix, a) as usize & (LONG_TABLE - 1);
        let old = long_table[idx] as usize;
        if old != 0 && lens[old] == LONG {
            let ob = super::super::long_word(&inline16[old], spelling);
            if ob.len() == wlen + 1 && ob[wlen] == a && &ob[..wlen] == prefix {
                return old as u32;
            }
        }
        let start = spelling.len();
        spelling.extend_from_slice(prefix);
        spelling.push(a);
        let code = lens.len() as u32;
        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
        lens.push(LONG);
        long_table[idx] = code;
        code
    } else {
        let start = spelling.len();
        spelling.extend_from_slice(prefix);
        spelling.push(a);
        let code = lens.len() as u32;
        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
        lens.push(LONG);
        code
    }
}

// ============================================================================
// ARM 1: `inline3_flat` — 0..3B in `u32` (bit 31 = 0), FlatSlice >= 4B (bit 31 = 1)
// ============================================================================

const I3_FLAT_BIT: u32 = 1 << 31;
const I3_FLAT_ESC: usize = 4095; // 12 bits (bits 19..30)

#[inline(always)]
fn i3_atom(c: u8) -> u32 {
    (1u32 << 24) | u32::from(c)
}

#[inline(always)]
fn i3_is_flat(w: u32) -> bool {
    (w & I3_FLAT_BIT) != 0
}

#[inline(always)]
fn i3_inline_len(w: u32) -> usize {
    (w >> 24) as usize
}

struct FlatSlice3<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> FlatSlice3<'a> {
    fn create(v: &'a mut [u8]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        // No 256-byte atom init needed! Atoms live inline in `u32`.
        Some(Self {
            v,
            limit,
            stop: 0,
            failed: false,
        })
    }

    #[inline(always)]
    fn get_flat(&self, w: u32) -> (usize, usize) {
        let p = (w & FLAT_MASK) as usize;
        let n = ((w >> 19) & 0xFFF) as usize;
        if n >= I3_FLAT_ESC {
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
        let xf = i3_is_flat(x);
        let yf = i3_is_flat(y);
        if !xf && !yf {
            let lx = i3_inline_len(x);
            let ly = i3_inline_len(y);
            let tot = lx + ly;
            if tot <= 3 {
                return ((tot as u32) << 24) | (x & 0x00FF_FFFF) | ((y & 0x00FF_FFFF) << (lx * 8));
            }
            // 4..=6 bytes: zero tape reads, single 8B store!
            let stop = self.stop + tot;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop;
            self.stop = stop;
            let packed =
                u64::from(x & 0x00FF_FFFF) | (u64::from(y & 0x00FF_FFFF) << (lx * 8));
            self.v[p..p + 8].copy_from_slice(&packed.to_le_bytes());
            return I3_FLAT_BIT | ((tot as u32) << 19) | (p as u32);
        }
        if !xf {
            // x inline (1..3B), y on tape
            let lx = i3_inline_len(x);
            let (b, ly) = self.get_flat(y);
            let tot = lx + ly;
            let prefix = if tot >= I3_FLAT_ESC { 4 } else { 0 };
            let stop = self.stop + tot + prefix;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop + prefix;
            self.stop = stop;
            if prefix != 0 {
                self.v[p - 4..p].copy_from_slice(&(tot as u32).to_le_bytes());
            }
            let xb = x.to_le_bytes();
            self.v[p..p + 4].copy_from_slice(&xb);
            if ly <= INLINE {
                let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                self.v[p + lx..p + lx + INLINE].copy_from_slice(&w);
            } else {
                self.v.copy_within(b..b + ly, p + lx);
            }
            return I3_FLAT_BIT | ((tot.min(I3_FLAT_ESC) as u32) << 19) | (p as u32);
        }
        if !yf {
            // x on tape, y inline (1..3B)
            let (a, lx) = self.get_flat(x);
            let ly = i3_inline_len(y);
            let tot = lx + ly;
            let prefix = if tot >= I3_FLAT_ESC { 4 } else { 0 };
            let stop = self.stop + tot + prefix;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop + prefix;
            self.stop = stop;
            if prefix != 0 {
                self.v[p - 4..p].copy_from_slice(&(tot as u32).to_le_bytes());
            }
            if lx <= INLINE {
                let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
                self.v[p..p + INLINE].copy_from_slice(&u);
            } else {
                self.v.copy_within(a..a + lx, p);
            }
            let yb = y.to_le_bytes();
            self.v[p + lx..p + lx + 4].copy_from_slice(&yb);
            return I3_FLAT_BIT | ((tot.min(I3_FLAT_ESC) as u32) << 19) | (p as u32);
        }
        // Both on tape
        let (a, lx) = self.get_flat(x);
        let (b, ly) = self.get_flat(y);
        let tot = lx + ly;
        let prefix = if tot >= I3_FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + tot + prefix;
        if stop > self.limit {
            return self.fail();
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(tot as u32).to_le_bytes());
        }
        if lx <= INLINE && ly <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + lx..p + lx + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + lx, p);
            self.v.copy_within(b..b + ly, p + lx);
        }
        I3_FLAT_BIT | ((tot.min(I3_FLAT_ESC) as u32) << 19) | (p as u32)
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

struct Inline3FlatElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: FlatSlice3<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> Inline3FlatElim<'a, 'b, L> {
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

    fn eliminate_cached<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        if left == 0 || self.tape.failed {
            return;
        }
        let mut x = L::prev(self.a, 0, 0);
        let mut y = L::prev(self.a, 0, 1);
        let mut aw = self.width(x);
        let mut bw = self.width(y);
        let mut wx = self.word(x);
        let mut wy = self.word(y);
        while left != 0 && !self.tape.failed {
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(wx, q);
                    let word = self.tape.put(head, wy);
                    self.set_word(y, word);
                    wy = word;
                    aw -= q * bw;
                    self.set_width(x, aw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(wy, q);
                    let word = self.tape.put(wx, tail);
                    self.set_word(x, word);
                    wx = word;
                    bw -= q * aw;
                    self.set_width(y, bw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            if x == y {
                assert!(aw > 0 && aw <= left);
                left -= aw;
                taken += 1;
                self.set_width(x, aw);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
                continue;
            }
            if aw < bw {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                let next_x = L::prev(self.a, x, 0);
                L::set_next(self.a, next_x, 0, 0);
                L::set_prev(self.a, 0, 0, next_x);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                bw -= w;
                if next_x == y {
                    wx = word;
                } else {
                    x = next_x;
                    aw = self.width(x);
                    wx = self.word(x);
                }
            } else if aw > bw {
                let w = bw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                let next_y = L::prev(self.a, y, 1);
                L::set_next(self.a, next_y, 1, 0);
                L::set_prev(self.a, 0, 1, next_y);
                self.insert(x, y, 1);
                if word != wy {
                    self.set_word(y, word);
                }
                self.set_width(y, w);
                aw -= w;
                if next_y == x {
                    wy = word;
                } else {
                    y = next_y;
                    bw = self.width(y);
                    wy = self.word(y);
                }
            } else {
                // aw == bw (tie)
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                self.cut(y, 0);
                self.pop_tail(y, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
            }
        }
        (*remaining, *steps) = (left, taken);
    }
}

// ============================================================================
// ARM 2: `inline7_flat` — 0..7B in `u64` (bit 63 = 0), FlatSlice >= 8B (bit 63 = 1)
// Uses `STRIDE = L::STRIDE + 1` (5 for Narrow, 7 for Wide) to keep word_lo/hi inline.
// ============================================================================

const I7_FLAT_BIT: u64 = 1u64 << 63;
const I7_BYTES_MASK: u64 = 0x00FF_FFFF_FFFF_FFFF;

#[inline(always)]
fn i7_atom(c: u8) -> u64 {
    (1u64 << 56) | u64::from(c)
}

#[inline(always)]
fn i7_is_flat(w: u64) -> bool {
    (w & I7_FLAT_BIT) != 0
}

#[inline(always)]
fn i7_inline_len(w: u64) -> usize {
    (w >> 56) as usize
}

struct FlatSlice7<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> FlatSlice7<'a> {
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
    fn get_flat(&self, w: u64) -> (usize, usize) {
        let p = (w & 0xFFFF_FFFF) as usize;
        let n = ((w >> 32) & 0x7FFF_FFFF) as usize;
        (p, n)
    }

    #[inline(always)]
    fn pack_flat(p: usize, len: usize) -> u64 {
        I7_FLAT_BIT | ((len as u64) << 32) | (p as u64)
    }

    #[inline(always)]
    fn fail(&mut self) -> u64 {
        self.failed = true;
        0
    }

    #[inline(always)]
    fn put(&mut self, x: u64, y: u64) -> u64 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let xf = i7_is_flat(x);
        let yf = i7_is_flat(y);
        if !xf && !yf {
            let lx = i7_inline_len(x);
            let ly = i7_inline_len(y);
            let tot = lx + ly;
            let bx = x & I7_BYTES_MASK;
            let by = y & I7_BYTES_MASK;
            if tot <= 7 {
                return ((tot as u64) << 56) | bx | (by << (lx * 8));
            }
            // 8..=14 bytes: zero tape reads, single 16B store!
            let stop = self.stop + tot;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop;
            self.stop = stop;
            let packed: u128 = u128::from(bx) | (u128::from(by) << (lx * 8));
            self.v[p..p + 16].copy_from_slice(&packed.to_le_bytes());
            return Self::pack_flat(p, tot);
        }
        if !xf {
            let lx = i7_inline_len(x);
            let (b, ly) = self.get_flat(y);
            let tot = lx + ly;
            let stop = self.stop + tot;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop;
            self.stop = stop;
            self.v[p..p + 8].copy_from_slice(&x.to_le_bytes());
            if ly <= INLINE {
                let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                self.v[p + lx..p + lx + INLINE].copy_from_slice(&w);
            } else {
                self.v.copy_within(b..b + ly, p + lx);
            }
            return Self::pack_flat(p, tot);
        }
        if !yf {
            let (a, lx) = self.get_flat(x);
            let ly = i7_inline_len(y);
            let tot = lx + ly;
            let stop = self.stop + tot;
            if stop > self.limit {
                return self.fail();
            }
            let p = self.stop;
            self.stop = stop;
            if lx <= INLINE {
                let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
                self.v[p..p + INLINE].copy_from_slice(&u);
            } else {
                self.v.copy_within(a..a + lx, p);
            }
            self.v[p + lx..p + lx + 8].copy_from_slice(&y.to_le_bytes());
            return Self::pack_flat(p, tot);
        }
        let (a, lx) = self.get_flat(x);
        let (b, ly) = self.get_flat(y);
        let tot = lx + ly;
        let stop = self.stop + tot;
        if stop > self.limit {
            return self.fail();
        }
        let p = self.stop;
        self.stop = stop;
        if lx <= INLINE && ly <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + lx..p + lx + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + lx, p);
            self.v.copy_within(b..b + ly, p + lx);
        }
        Self::pack_flat(p, tot)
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

/// Links trait with +1 u32 stride for 64-bit inline words.
trait Links64 {
    const STRIDE: usize;
    const BOTTOM: usize;
    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

struct Narrow64;
struct Wide64;

impl Links64 for Narrow64 {
    const STRIDE: usize = 5;
    const BOTTOM: usize = 1;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 5 + side] & 0xFFFF
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 5 + side] >> 16
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 5 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 5 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
}

impl Links64 for Wide64 {
    const STRIDE: usize = 7;
    const BOTTOM: usize = 2;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 7 + 2 * side]
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 7 + 2 * side + 1]
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 7 + 2 * side] = to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 7 + 2 * side + 1] = to;
    }
}

struct Inline7FlatElim<'a, 'b, L: Links64> {
    a: &'a mut [u32],
    tape: FlatSlice7<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links64> Inline7FlatElim<'a, 'b, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 3]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 3] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u64 {
        let base = id as usize * L::STRIDE + L::STRIDE - 2;
        u64::from(self.a[base]) | (u64::from(self.a[base + 1]) << 32)
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u64) {
        let base = id as usize * L::STRIDE + L::STRIDE - 2;
        self.a[base] = w as u32;
        self.a[base + 1] = (w >> 32) as u32;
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
    fn power(&mut self, word: u64, q: u32) -> u64 {
        let (mut acc, mut base, mut e) = (0u64, word, q);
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

    fn eliminate_cached<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        if left == 0 || self.tape.failed {
            return;
        }
        let mut x = L::prev(self.a, 0, 0);
        let mut y = L::prev(self.a, 0, 1);
        let mut aw = self.width(x);
        let mut bw = self.width(y);
        let mut wx = self.word(x);
        let mut wy = self.word(y);
        while left != 0 && !self.tape.failed {
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(wx, q);
                    let word = self.tape.put(head, wy);
                    self.set_word(y, word);
                    wy = word;
                    aw -= q * bw;
                    self.set_width(x, aw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(wy, q);
                    let word = self.tape.put(wx, tail);
                    self.set_word(x, word);
                    wx = word;
                    bw -= q * aw;
                    self.set_width(y, bw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            if x == y {
                assert!(aw > 0 && aw <= left);
                left -= aw;
                taken += 1;
                self.set_width(x, aw);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
                continue;
            }
            if aw < bw {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                let next_x = L::prev(self.a, x, 0);
                L::set_next(self.a, next_x, 0, 0);
                L::set_prev(self.a, 0, 0, next_x);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                bw -= w;
                if next_x == y {
                    wx = word;
                } else {
                    x = next_x;
                    aw = self.width(x);
                    wx = self.word(x);
                }
            } else if aw > bw {
                let w = bw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                let next_y = L::prev(self.a, y, 1);
                L::set_next(self.a, next_y, 1, 0);
                L::set_prev(self.a, 0, 1, next_y);
                self.insert(x, y, 1);
                if word != wy {
                    self.set_word(y, word);
                }
                self.set_width(y, w);
                aw -= w;
                if next_y == x {
                    wy = word;
                } else {
                    y = next_y;
                    bw = self.width(y);
                    wy = self.word(y);
                }
            } else {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.tape.put(wx, wy);
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                self.cut(y, 0);
                self.pop_tail(y, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
            }
        }
        (*remaining, *steps) = (left, taken);
    }
}

// ============================================================================
// ARM 3: `inline3_lazy` — 0..3B in `u32` (tag 00), TinyFlat 4..15B (tag 01),
//        LazyLong >=16B binary rules in dead `edges` (bit 31 = 1)
// ============================================================================

const L3_TINY_BIT: u32 = 1 << 30;
const L3_LONG_BIT: u32 = 1 << 31;
const L3_OFF_MASK: u32 = (1 << 26) - 1;

#[inline(always)]
fn l3_tiny_pack(p: usize, len: usize) -> u32 {
    debug_assert!((4..INLINE).contains(&len) && p <= L3_OFF_MASK as usize);
    L3_TINY_BIT | ((len as u32) << 26) | (p as u32)
}

#[inline(always)]
fn l3_tiny_get(w: u32) -> (usize, usize) {
    ((w & L3_OFF_MASK) as usize, ((w >> 26) & 0xF) as usize)
}

struct Inline3LazyElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    tape: &'b mut [u8],
    tape_limit: usize,
    tape_stop: usize,
    tape_failed: bool,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> Inline3LazyElim<'a, 'b, L> {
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
    #[inline(always)]
    fn push_rule(&mut self, x: u32, y: u32) -> u32 {
        let id = ((self.top - self.base) / RULE) as u32;
        let at = self.top;
        self.a[at] = x;
        self.a[at + 1] = y;
        self.a[at + 2] = u32::MAX; // memo_start
        self.a[at + 3] = 0;        // memo_end
        self.top = at + RULE;
        L3_LONG_BIT | id
    }
    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        if ((x | y) & L3_LONG_BIT) != 0 {
            return self.push_rule(x, y);
        }
        let xt = (x & L3_TINY_BIT) != 0;
        let yt = (y & L3_TINY_BIT) != 0;
        if !xt && !yt {
            let lx = i3_inline_len(x);
            let ly = i3_inline_len(y);
            let tot = lx + ly;
            if tot <= 3 {
                return ((tot as u32) << 24) | (x & 0x00FF_FFFF) | ((y & 0x00FF_FFFF) << (lx * 8));
            }
            let stop = self.tape_stop + tot;
            if stop > self.tape_limit {
                self.tape_failed = true;
                return 0;
            }
            let p = self.tape_stop;
            self.tape_stop = stop;
            let packed =
                u64::from(x & 0x00FF_FFFF) | (u64::from(y & 0x00FF_FFFF) << (lx * 8));
            self.tape[p..p + 8].copy_from_slice(&packed.to_le_bytes());
            return l3_tiny_pack(p, tot);
        }
        let (lx, ly) = (
            if xt { ((x >> 26) & 0xF) as usize } else { i3_inline_len(x) },
            if yt { ((y >> 26) & 0xF) as usize } else { i3_inline_len(y) },
        );
        let tot = lx + ly;
        if tot >= INLINE {
            return self.push_rule(x, y);
        }
        let stop = self.tape_stop + tot;
        if stop > self.tape_limit {
            self.tape_failed = true;
            return 0;
        }
        let p = self.tape_stop;
        self.tape_stop = stop;
        if !xt {
            self.tape[p..p + 4].copy_from_slice(&x.to_le_bytes());
        } else {
            let (a, _) = l3_tiny_get(x);
            let u: [u8; INLINE] = self.tape[a..a + INLINE].try_into().unwrap();
            self.tape[p..p + INLINE].copy_from_slice(&u);
        }
        if !yt {
            self.tape[p + lx..p + lx + 4].copy_from_slice(&y.to_le_bytes());
        } else {
            let (b, _) = l3_tiny_get(y);
            let w: [u8; INLINE] = self.tape[b..b + INLINE].try_into().unwrap();
            self.tape[p + lx..p + lx + INLINE].copy_from_slice(&w);
        }
        l3_tiny_pack(p, tot)
    }
    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape_failed {
                break acc;
            }
            base = self.put(base, base);
            if self.tape_failed {
                break 0;
            }
        }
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

    /// Returns `true` if elimination finished (or failed on tiny tape), `false` if `self.a` needs growth for rules.
    fn eliminate_cached<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
        let (mut left, mut taken) = (*remaining, *steps);
        if left == 0 || self.tape_failed {
            return true;
        }
        let need_margin = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
        let mut x = L::prev(self.a, 0, 0);
        let mut y = L::prev(self.a, 0, 1);
        let mut aw = self.width(x);
        let mut bw = self.width(y);
        let mut wx = self.word(x);
        let mut wy = self.word(y);
        while left != 0 && !self.tape_failed {
            if self.top + need_margin > self.a.len() {
                // Flush deferred widths before returning for arena growth!
                self.set_width(x, aw);
                self.set_width(y, bw);
                (*remaining, *steps) = (left, taken);
                return false;
            }
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(wx, q);
                    let word = self.put(head, wy);
                    self.set_word(y, word);
                    wy = word;
                    aw -= q * bw;
                    self.set_width(x, aw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(wy, q);
                    let word = self.put(wx, tail);
                    self.set_word(x, word);
                    wx = word;
                    bw -= q * aw;
                    self.set_width(y, bw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            if x == y {
                assert!(aw > 0 && aw <= left);
                left -= aw;
                taken += 1;
                self.set_width(x, aw);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
                continue;
            }
            if aw < bw {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                let next_x = L::prev(self.a, x, 0);
                L::set_next(self.a, next_x, 0, 0);
                L::set_prev(self.a, 0, 0, next_x);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                bw -= w;
                if next_x == y {
                    wx = word;
                } else {
                    x = next_x;
                    aw = self.width(x);
                    wx = self.word(x);
                }
            } else if aw > bw {
                let w = bw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                let next_y = L::prev(self.a, y, 1);
                L::set_next(self.a, next_y, 1, 0);
                L::set_prev(self.a, 0, 1, next_y);
                self.insert(x, y, 1);
                if word != wy {
                    self.set_word(y, word);
                }
                self.set_width(y, w);
                aw -= w;
                if next_y == x {
                    wy = word;
                } else {
                    y = next_y;
                    bw = self.width(y);
                    wy = self.word(y);
                }
            } else {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                self.cut(y, 0);
                self.pop_tail(y, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
            }
        }
        (*remaining, *steps) = (left, taken);
        true
    }
}

/// Expand a `LazyLong` handle (arm 3) into `spelling`, memoizing every expanded rule in `rules`.
fn append_lazy3(
    root: u32,
    rules: &mut [u32],
    tape: &[u8],
    stack: &mut Vec<u32>,
    spelling: &mut Vec<u8>,
) -> (usize, usize) {
    let rid = (root & !L3_LONG_BIT) as usize;
    let rbase = rid * RULE;
    let ms = rules[rbase + 2];
    if ms != u32::MAX {
        return (ms as usize, rules[rbase + 3] as usize);
    }
    let root_start = spelling.len();
    stack.clear();
    // Push root as open: we encode open rule_id as `rid`, close marker as `CLOSE | rid`
    // and leaf handles separately by using a second sentinel or checking inline/tiny immediately!
    // Even cleaner: push `u32` entries where bit 31 = CLOSE, else it's a rule_id;
    // Actually push children directly when popping an open rule, handling non-LazyLong leaves immediately?
    // Wait: left child must be emitted BEFORE right child, so push (right, left) on a Vec<(u32, bool)> or
    // use `stack` with: 0..=0x7FFF_FFFF = word handle? No, word handle uses bit 31 for L3_LONG_BIT!
    // So encode stack items in `stack: Vec<u32>` as two-word frames or use a tiny `Vec<u32>` where:
    //   CLOSE_TAG = u32::MAX followed by `rid` and `start`!
    // Since `u32::MAX` is never a valid word handle (rules < 2^30), that's unambiguous and 0 allocs!
    const CLOSE_MARK: u32 = u32::MAX;
    stack.push(root);
    while let Some(item) = stack.pop() {
        if item == CLOSE_MARK {
            let start = stack.pop().unwrap();
            let close_rid = stack.pop().unwrap() as usize;
            let rb = close_rid * RULE;
            rules[rb + 2] = start;
            rules[rb + 3] = spelling.len() as u32;
        } else if (item & L3_LONG_BIT) == 0 {
            if (item & L3_TINY_BIT) == 0 {
                let len = i3_inline_len(item);
                let b = item.to_le_bytes();
                spelling.extend_from_slice(&b[..len]);
            } else {
                let (p, len) = l3_tiny_get(item);
                spelling.extend_from_slice(&tape[p..p + len]);
            }
        } else {
            let id = (item & !L3_LONG_BIT) as usize;
            let rb = id * RULE;
            let s = rules[rb + 2];
            if s != u32::MAX {
                let e = rules[rb + 3] as usize;
                spelling.extend_from_within(s as usize..e);
            } else {
                let left = rules[rb];
                let right = rules[rb + 1];
                let cur = spelling.len() as u32;
                stack.push(id as u32);
                stack.push(cur);
                stack.push(CLOSE_MARK);
                stack.push(right);
                stack.push(left);
            }
        }
    }
    (root_start, spelling.len())
}

// ============================================================================
// ARM 4: `inline7_lazy` — 0..7B in `u64` (bits 62..63 = 00), TinyFlat 8..15B (bit 62 = 1),
//        LazyLong >=16B binary rules in dead `edges` (bit 63 = 1)
// ============================================================================

const L7_TINY_BIT: u64 = 1u64 << 62;
const L7_LONG_BIT: u64 = 1u64 << 63;

#[inline(always)]
fn l7_tiny_pack(p: usize, len: usize) -> u64 {
    debug_assert!((8..INLINE).contains(&len));
    L7_TINY_BIT | ((len as u64) << 32) | (p as u64)
}

#[inline(always)]
fn l7_tiny_get(w: u64) -> (usize, usize) {
    ((w & 0xFFFF_FFFF) as usize, ((w >> 32) & 0xF) as usize)
}

struct Inline7LazyElim<'a, 'b, L: Links64> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    tape: &'b mut [u8],
    tape_limit: usize,
    tape_stop: usize,
    tape_failed: bool,
    _links: std::marker::PhantomData<L>,
}

// Each LazyLong7 rule uses 6 u32s: [left_lo, left_hi, right_lo, right_hi, memo_start, memo_end]
const RULE7: usize = 6;

impl<'a, 'b, L: Links64> Inline7LazyElim<'a, 'b, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 3]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 3] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u64 {
        let base = id as usize * L::STRIDE + L::STRIDE - 2;
        u64::from(self.a[base]) | (u64::from(self.a[base + 1]) << 32)
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u64) {
        let base = id as usize * L::STRIDE + L::STRIDE - 2;
        self.a[base] = w as u32;
        self.a[base + 1] = (w >> 32) as u32;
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
    #[inline(always)]
    fn push_rule(&mut self, x: u64, y: u64) -> u64 {
        let id = ((self.top - self.base) / RULE7) as u64;
        let at = self.top;
        self.a[at] = x as u32;
        self.a[at + 1] = (x >> 32) as u32;
        self.a[at + 2] = y as u32;
        self.a[at + 3] = (y >> 32) as u32;
        self.a[at + 4] = u32::MAX;
        self.a[at + 5] = 0;
        self.top = at + RULE7;
        L7_LONG_BIT | id
    }
    #[inline(always)]
    fn put(&mut self, x: u64, y: u64) -> u64 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        if ((x | y) & L7_LONG_BIT) != 0 {
            return self.push_rule(x, y);
        }
        let xt = (x & L7_TINY_BIT) != 0;
        let yt = (y & L7_TINY_BIT) != 0;
        if !xt && !yt {
            let lx = i7_inline_len(x);
            let ly = i7_inline_len(y);
            let tot = lx + ly;
            let bx = x & I7_BYTES_MASK;
            let by = y & I7_BYTES_MASK;
            if tot <= 7 {
                return ((tot as u64) << 56) | bx | (by << (lx * 8));
            }
            let stop = self.tape_stop + tot;
            if stop > self.tape_limit {
                self.tape_failed = true;
                return 0;
            }
            let p = self.tape_stop;
            self.tape_stop = stop;
            let packed: u128 = u128::from(bx) | (u128::from(by) << (lx * 8));
            self.tape[p..p + 16].copy_from_slice(&packed.to_le_bytes());
            return l7_tiny_pack(p, tot);
        }
        let (lx, ly) = (
            if xt { ((x >> 32) & 0xF) as usize } else { i7_inline_len(x) },
            if yt { ((y >> 32) & 0xF) as usize } else { i7_inline_len(y) },
        );
        let tot = lx + ly;
        if tot >= INLINE {
            return self.push_rule(x, y);
        }
        let stop = self.tape_stop + tot;
        if stop > self.tape_limit {
            self.tape_failed = true;
            return 0;
        }
        let p = self.tape_stop;
        self.tape_stop = stop;
        if !xt {
            self.tape[p..p + 8].copy_from_slice(&x.to_le_bytes());
        } else {
            let (a, _) = l7_tiny_get(x);
            let u: [u8; INLINE] = self.tape[a..a + INLINE].try_into().unwrap();
            self.tape[p..p + INLINE].copy_from_slice(&u);
        }
        if !yt {
            self.tape[p + lx..p + lx + 8].copy_from_slice(&y.to_le_bytes());
        } else {
            let (b, _) = l7_tiny_get(y);
            let w: [u8; INLINE] = self.tape[b..b + INLINE].try_into().unwrap();
            self.tape[p + lx..p + lx + INLINE].copy_from_slice(&w);
        }
        l7_tiny_pack(p, tot)
    }
    fn power(&mut self, word: u64, q: u32) -> u64 {
        let (mut acc, mut base, mut e) = (0u64, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape_failed {
                break acc;
            }
            base = self.put(base, base);
            if self.tape_failed {
                break 0;
            }
        }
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

    fn eliminate_cached<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
        let (mut left, mut taken) = (*remaining, *steps);
        if left == 0 || self.tape_failed {
            return true;
        }
        let need_margin = if SPIRALS { SPIRAL_RULES * RULE7 } else { RULE7 };
        let mut x = L::prev(self.a, 0, 0);
        let mut y = L::prev(self.a, 0, 1);
        let mut aw = self.width(x);
        let mut bw = self.width(y);
        let mut wx = self.word(x);
        let mut wy = self.word(y);
        while left != 0 && !self.tape_failed {
            if self.top + need_margin > self.a.len() {
                self.set_width(x, aw);
                self.set_width(y, bw);
                (*remaining, *steps) = (left, taken);
                return false;
            }
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(wx, q);
                    let word = self.put(head, wy);
                    self.set_word(y, word);
                    wy = word;
                    aw -= q * bw;
                    self.set_width(x, aw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(wy, q);
                    let word = self.put(wx, tail);
                    self.set_word(x, word);
                    wx = word;
                    bw -= q * aw;
                    self.set_width(y, bw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            if x == y {
                assert!(aw > 0 && aw <= left);
                left -= aw;
                taken += 1;
                self.set_width(x, aw);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
                continue;
            }
            if aw < bw {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                let next_x = L::prev(self.a, x, 0);
                L::set_next(self.a, next_x, 0, 0);
                L::set_prev(self.a, 0, 0, next_x);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                bw -= w;
                if next_x == y {
                    wx = word;
                } else {
                    x = next_x;
                    aw = self.width(x);
                    wx = self.word(x);
                }
            } else if aw > bw {
                let w = bw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                let next_y = L::prev(self.a, y, 1);
                L::set_next(self.a, next_y, 1, 0);
                L::set_prev(self.a, 0, 1, next_y);
                self.insert(x, y, 1);
                if word != wy {
                    self.set_word(y, word);
                }
                self.set_width(y, w);
                aw -= w;
                if next_y == x {
                    wy = word;
                } else {
                    y = next_y;
                    bw = self.width(y);
                    wy = self.word(y);
                }
            } else {
                let w = aw;
                assert!(w > 0 && w <= left);
                left -= w;
                taken += 1;
                let word = self.put(wx, wy);
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                if word != wx {
                    self.set_word(x, word);
                }
                self.set_width(x, w);
                self.cut(y, 0);
                self.pop_tail(y, 1);
                if left == 0 {
                    break;
                }
                x = L::prev(self.a, 0, 0);
                y = L::prev(self.a, 0, 1);
                aw = self.width(x);
                bw = self.width(y);
                wx = self.word(x);
                wy = self.word(y);
            }
        }
        (*remaining, *steps) = (left, taken);
        true
    }
}

fn append_lazy7(
    root: u64,
    rules: &mut [u32],
    tape: &[u8],
    stack: &mut Vec<u32>,
    spelling: &mut Vec<u8>,
) -> (usize, usize) {
    let rid = (root & !L7_LONG_BIT) as usize;
    let rbase = rid * RULE7;
    let ms = rules[rbase + 4];
    if ms != u32::MAX {
        return (ms as usize, rules[rbase + 5] as usize);
    }
    // Use stack as u32 frames: push (lo, hi) for a u64 handle, or (rid, start, CLOSE_MARK) for close!
    const CLOSE_MARK: u32 = u32::MAX;
    let root_start = spelling.len();
    stack.clear();
    stack.push(root as u32);
    stack.push((root >> 32) as u32);
    while let Some(hi) = stack.pop() {
        if hi == CLOSE_MARK {
            let start = stack.pop().unwrap();
            let close_rid = stack.pop().unwrap() as usize;
            let rb = close_rid * RULE7;
            rules[rb + 4] = start;
            rules[rb + 5] = spelling.len() as u32;
        } else {
            let lo = stack.pop().unwrap();
            let item = u64::from(lo) | (u64::from(hi) << 32);
            if (item & L7_LONG_BIT) == 0 {
                if (item & L7_TINY_BIT) == 0 {
                    let len = i7_inline_len(item);
                    let b = item.to_le_bytes();
                    spelling.extend_from_slice(&b[..len]);
                } else {
                    let (p, len) = l7_tiny_get(item);
                    spelling.extend_from_slice(&tape[p..p + len]);
                }
            } else {
                let id = (item & !L7_LONG_BIT) as usize;
                let rb = id * RULE7;
                let s = rules[rb + 4];
                if s != u32::MAX {
                    let e = rules[rb + 5] as usize;
                    spelling.extend_from_within(s as usize..e);
                } else {
                    let l_lo = rules[rb];
                    let l_hi = rules[rb + 1];
                    let r_lo = rules[rb + 2];
                    let r_hi = rules[rb + 3];
                    let cur = spelling.len() as u32;
                    stack.push(id as u32);
                    stack.push(cur);
                    stack.push(CLOSE_MARK);
                    stack.push(r_lo);
                    stack.push(r_hi);
                    stack.push(l_lo);
                    stack.push(l_hi);
                }
            }
        }
    }
    (root_start, spelling.len())
}

// ============================================================================
// DISPATCHER ON `Kernel`
// ============================================================================

impl Kernel {
    pub(in crate::open) fn induced_monoid_dispatch(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let arm = MONOID_ARM.load(Ordering::Relaxed);
        let meter = MONOID_METER.load(Ordering::Relaxed) != 0;
        let t_all = tick_if(meter);
        let most = Self::nodes_most(ns);
        let wide = self.wide(ns);
        let res = match arm {
            0 => {
                if wide {
                    self.induced_stock_metered::<Wide>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_stock_metered::<Narrow>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            1 => {
                if wide {
                    self.induced_inline3_flat::<Wide>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_inline3_flat::<Narrow>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            2 => {
                if wide {
                    self.induced_inline7_flat::<Wide64>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_inline7_flat::<Narrow64>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            3 => {
                if wide {
                    self.induced_inline3_lazy::<Wide>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_inline3_lazy::<Narrow>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            4 => {
                if wide {
                    self.induced_inline7_lazy::<Wide64>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_inline7_lazy::<Narrow64>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            5 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 0, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 0, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            6 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 1, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 1, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            7 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 2, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 2, true, false>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            8 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 1, false, true>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 1, false, true>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            9 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 3, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 3, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            10 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 4, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 4, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            11 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 5, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 5, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            12 => {
                if wide {
                    self.induced_flat_ablation::<Wide, 6, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                } else {
                    self.induced_flat_ablation::<Narrow, 6, true, true>(ns, n, thin, stats, most, scratch_out, meter)
                }
            }
            _ => unreachable!("unknown MONOID_ARM"),
        };
        let cursors = match res {
            Some(c) => c,
            None => {
                if meter {
                    TIMERS.fallbacks.fetch_add(1, Ordering::Relaxed);
                }
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        };
        if meter {
            TIMERS.blocks.fetch_add(1, Ordering::Relaxed);
            add_ns(&TIMERS.total_ns, t_all);
        }
        cursors
    }

    fn induced_stock_metered<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape.failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape.stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape.stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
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
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }

    fn induced_inline3_flat<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let tape = FlatSlice3::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Inline3FlatElim::<L> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, i3_atom(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate_cached::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate_cached::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape.failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape.stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape.stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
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
                let code = if node_word == 0 {
                    a as u32
                } else if !i3_is_flat(node_word) {
                    // ZERO tape reads! 1..3B inline directly from node_word
                    let wlen = i3_inline_len(node_word);
                    let packed = (node_word & 0x00FF_FFFF) | (u32::from(a as u8) << (wlen * 8));
                    let mut arr = [0u8; INLINE];
                    arr[..4].copy_from_slice(&packed.to_le_bytes());
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let (p, wlen) = tape.get_flat(node_word);
                    if wlen < INLINE {
                        let mut arr = tape.short_array(p);
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        seal_long_precopy(
                            tape.bytes(p, wlen),
                            a as u8,
                            spelling,
                            inline16,
                            lens,
                            long_table,
                        )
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }

    fn induced_inline7_flat<L: Links64>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let tape = FlatSlice7::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        let need = 4 * ns + nodes_words;
        if edges.len() < need {
            grow(edges, need);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Inline7FlatElim::<L> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, i7_atom(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate_cached::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate_cached::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape.failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape.stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape.stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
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
                let nbase = id as usize * L::STRIDE;
                let node_width = live[nbase + L::STRIDE - 3];
                let node_word =
                    u64::from(live[nbase + L::STRIDE - 2]) | (u64::from(live[nbase + L::STRIDE - 1]) << 32);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[nbase + L::BOTTOM] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else if !i7_is_flat(node_word) {
                    // ZERO tape reads! 1..7B inline directly from u64
                    let wlen = i7_inline_len(node_word);
                    let packed =
                        (node_word & I7_BYTES_MASK) | (u64::from(a as u8) << (wlen * 8));
                    let mut arr = [0u8; INLINE];
                    arr[..8].copy_from_slice(&packed.to_le_bytes());
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let (p, wlen) = tape.get_flat(node_word);
                    if wlen < INLINE {
                        let mut arr = tape.short_array(p);
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        seal_long_precopy(
                            tape.bytes(p, wlen),
                            a as u8,
                            spelling,
                            inline16,
                            lens,
                            long_table,
                        )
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }

    fn induced_inline3_lazy<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let tape_limit = scratch_out.len().saturating_sub(32).min(L3_OFF_MASK as usize);
        if tape_limit < 4096 {
            return None;
        }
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
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Inline3LazyElim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            tape: scratch_out,
            tape_limit,
            tape_stop: 0,
            tape_failed: false,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, i3_atom(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate_cached::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate_cached::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes, tape_stop, tape_failed) =
                (e.base, e.top, e.nodes, e.tape_stop, e.tape_failed);
            let extra = if spirals { SPIRAL_RULES * RULE } else { RULE };
            grow(edges, 4 * ns + top + extra);
            e = Inline3LazyElim::<L> {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                tape: scratch_out,
                tape_limit,
                tape_stop,
                tape_failed,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape_failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape_stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape_stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
        let (base, top) = (e.base, e.top);
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, rest) = arena.split_at_mut(base);
        let (rules, tail) = rest.split_at_mut(top - base);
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
        let stack = &mut endpoint.stack;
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
                } else if (node_word & L3_LONG_BIT) == 0 {
                    if (node_word & L3_TINY_BIT) == 0 {
                        let wlen = i3_inline_len(node_word);
                        let packed =
                            (node_word & 0x00FF_FFFF) | (u32::from(a as u8) << (wlen * 8));
                        let mut arr = [0u8; INLINE];
                        arr[..4].copy_from_slice(&packed.to_le_bytes());
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        let (p, wlen) = l3_tiny_get(node_word);
                        let mut arr: [u8; INLINE] = scratch_out[p..p + INLINE].try_into().unwrap();
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    }
                } else {
                    let rid = (node_word & !L3_LONG_BIT) as usize;
                    let rb = rid * RULE;
                    let already = rules[rb + 2] != u32::MAX;
                    let (ps, pe) = append_lazy3(node_word, rules, scratch_out, stack, spelling);
                    let wlen = pe - ps;
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(&spelling[ps..pe], a as u8) as usize
                            & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        let hit = if old != 0 && lens[old] == LONG {
                            let ob = super::super::long_word(&inline16[old], spelling);
                            ob.len() == wlen + 1
                                && ob[wlen] == a as u8
                                && &ob[..wlen] == &spelling[ps..pe]
                        } else {
                            false
                        };
                        if hit {
                            if !already && pe == spelling.len() {
                                // Redirect memo to the deduplicated copy and reclaim spelling!
                                let os = u32::from_le_bytes(inline16[old][0..4].try_into().unwrap());
                                rules[rb + 2] = os;
                                rules[rb + 3] = os + wlen as u32;
                                // Note: inner sub-rules memoized inside [ps..pe] would be invalidated if
                                // we truncated! So only truncate if no sub-rule was newly memoized,
                                // or simply keep [ps..pe] (already bounded, no extra `a` pushed).
                                // Actually, keeping [ps..pe] guarantees sub-rule memos remain valid!
                            }
                            old as u32
                        } else if !already && pe == spelling.len() {
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(ps as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_within(ps..pe);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else if !already && pe == spelling.len() {
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(ps as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_within(ps..pe);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }

    fn induced_inline7_lazy<L: Links64>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let tape_limit = scratch_out.len().saturating_sub(32).min(u32::MAX as usize);
        if tape_limit < 4096 {
            return None;
        }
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
        let need = 4 * ns + nodes_words;
        if edges.len() < need {
            grow(edges, need);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Inline7LazyElim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            tape: scratch_out,
            tape_limit,
            tape_stop: 0,
            tape_failed: false,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, i7_atom(s.byte));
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
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate_cached::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate_cached::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes, tape_stop, tape_failed) =
                (e.base, e.top, e.nodes, e.tape_stop, e.tape_failed);
            let extra = if spirals { SPIRAL_RULES * RULE7 } else { RULE7 };
            grow(edges, 4 * ns + top + extra);
            e = Inline7LazyElim::<L> {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                tape: scratch_out,
                tape_limit,
                tape_stop,
                tape_failed,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE7;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape_failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape_stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape_stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
        let (base, top) = (e.base, e.top);
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, rest) = arena.split_at_mut(base);
        let (rules, tail) = rest.split_at_mut(top - base);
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
        let stack = &mut endpoint.stack;
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let nbase = id as usize * L::STRIDE;
                let node_width = live[nbase + L::STRIDE - 3];
                let node_word = u64::from(live[nbase + L::STRIDE - 2])
                    | (u64::from(live[nbase + L::STRIDE - 1]) << 32);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[nbase + L::BOTTOM] + in_node;
                let code = if node_word == 0 {
                    a as u32
                } else if (node_word & L7_LONG_BIT) == 0 {
                    if (node_word & L7_TINY_BIT) == 0 {
                        let wlen = i7_inline_len(node_word);
                        let packed =
                            (node_word & I7_BYTES_MASK) | (u64::from(a as u8) << (wlen * 8));
                        let mut arr = [0u8; INLINE];
                        arr[..8].copy_from_slice(&packed.to_le_bytes());
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        let (p, wlen) = l7_tiny_get(node_word);
                        let mut arr: [u8; INLINE] = scratch_out[p..p + INLINE].try_into().unwrap();
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    }
                } else {
                    let rid = (node_word & !L7_LONG_BIT) as usize;
                    let rb = rid * RULE7;
                    let already = rules[rb + 4] != u32::MAX;
                    let (ps, pe) = append_lazy7(node_word, rules, scratch_out, stack, spelling);
                    let wlen = pe - ps;
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(&spelling[ps..pe], a as u8) as usize
                            & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        let hit = if old != 0 && lens[old] == LONG {
                            let ob = super::super::long_word(&inline16[old], spelling);
                            ob.len() == wlen + 1
                                && ob[wlen] == a as u8
                                && &ob[..wlen] == &spelling[ps..pe]
                        } else {
                            false
                        };
                        if hit {
                            old as u32
                        } else if !already && pe == spelling.len() {
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(ps as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_within(ps..pe);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else if !already && pe == spelling.len() {
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(ps as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_within(ps..pe);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }
}

// ============================================================================
// ARMS 5..=9: Zero-coin-flip uniform FlatSlice ablations & ordered-reduce composition
//   PUT_MODE = 0: stock FlatSlice::put
//   PUT_MODE = 1: branchless put_short16 (from Persistent II §248 fast.patch)
//   PUT_MODE = 2: branchless put_short32 ((m|n) < 32, [u8; 32] copies)
//   PUT_MODE = 3: branchless put_short16 + register-cached (word_x, word_y) in ordered_reduce
// ============================================================================

fn ordered_lists_narrow(raw: &[u32], order: &[u32], n: u32, arena: &mut [u32], most: usize) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0, 0);
    macro_rules! node {
        ($w:expr,$word:expr) => {{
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
            node!(s.from - start, 0);
            bottom!(t);
        }
        node!(s.width, flat_atom(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, 0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = 0;
    ((t + 1) as u32, widest)
}

impl FlatSlice<'_> {
    #[inline(always)]
    fn put_short16(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let v: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        self.v[p..p + INLINE].copy_from_slice(&u);
        self.v[p + m..p + m + INLINE].copy_from_slice(&v);
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
    }

    #[inline(always)]
    fn put_short32(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        // Requires limit <= v.len() - 64 so p + m + 32 <= v.len() when m < 32 and p + len <= limit
        if (m | n) >= 32 || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; 32] = self.v[a..a + 32].try_into().unwrap();
        let v: [u8; 32] = self.v[b..b + 32].try_into().unwrap();
        self.v[p..p + 32].copy_from_slice(&u);
        self.v[p + m..p + m + 32].copy_from_slice(&v);
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
    }
    #[inline(always)]
    fn put_short16_nobloat(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let v: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        self.v[p..p + INLINE].copy_from_slice(&u);
        self.v[p + m..p + m + INLINE].copy_from_slice(&v);
        let both = u32::from((x != 0) & (y != 0));
        let mask = 0u32.wrapping_sub(both);
        self.stop = p + (len & (mask as usize));
        let res_new = ((len as u32) << 19) | (p as u32);
        (res_new & mask) | ((x | y) & !mask)
    }

    #[inline(always)]
    fn put_short32_nobloat(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= 32 || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; 32] = self.v[a..a + 32].try_into().unwrap();
        let v: [u8; 32] = self.v[b..b + 32].try_into().unwrap();
        self.v[p..p + 32].copy_from_slice(&u);
        self.v[p + m..p + m + 32].copy_from_slice(&v);
        let both = u32::from((x != 0) & (y != 0));
        let mask = 0u32.wrapping_sub(both);
        self.stop = p + (len & (mask as usize));
        let res_new = ((len as u32) << 19) | (p as u32);
        (res_new & mask) | ((x | y) & !mask)
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L> {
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
    fn eliminate_put_mode<const SPIRALS: bool, const PUT_MODE: usize>(
        &mut self,
        remaining: &mut u32,
        steps: &mut usize,
    ) {
        let (mut left, mut taken) = (*remaining, *steps);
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
                    taken += q as usize;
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
            let word = match PUT_MODE {
                1 => self.tape.put_short16(self.word(x), self.word(y)),
                2 => self.tape.put_short32(self.word(x), self.word(y)),
                4 | 5 => self.tape.put_short16_nobloat(self.word(x), self.word(y)),
                6 => self.tape.put_short32_nobloat(self.word(x), self.word(y)),
                _ => self.tape.put(self.word(x), self.word(y)),
            };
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

    #[inline(never)]
    fn ordered_reduce_mode<const REGWORD: bool, const PUT_KIND: usize>(
        &mut self,
        left: &mut u32,
        steps: &mut usize,
    ) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut word_x = self.word(x);
        let mut word_y = self.word(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                0
            } else {
                let (ux, uy) = if REGWORD {
                    (word_x, word_y)
                } else {
                    (self.word(x), self.word(y))
                };
                match PUT_KIND {
                    0 => self.tape.put_short16(ux, uy),
                    1 => self.tape.put_short16_nobloat(ux, uy),
                    _ => self.tape.put_short32_nobloat(ux, uy),
                }
            };
            if self.tape.failed {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                let next_x = self.shift_narrow(x, y, 0);
                wy -= wx;
                if REGWORD {
                    if next_x == x {
                        word_x = w;
                    } else {
                        x = next_x;
                        wx = self.width(x);
                        word_x = self.word(x);
                    }
                } else {
                    x = next_x;
                    wx = self.width(x);
                }
            } else if wx > wy {
                let next_y = self.shift_narrow(y, x, 1);
                wx -= wy;
                if REGWORD {
                    if next_y == y {
                        word_y = w;
                    } else {
                        y = next_y;
                        wy = self.width(y);
                        word_y = self.word(y);
                    }
                } else {
                    y = next_y;
                    wy = self.width(y);
                }
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
                if REGWORD {
                    word_x = self.word(x);
                    word_y = self.word(y);
                }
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

impl Kernel {
    fn induced_flat_ablation<
        L: Links,
        const PUT_MODE: usize,
        const PRECOPY: bool,
        const ORDERED: bool,
    >(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        meter: bool,
    ) -> Option<[usize; 256]> {
        let t_form = tick_if(meter);
        let mut tape = FlatSlice::create(scratch_out)?;
        if PUT_MODE == 2 || PUT_MODE == 6 {
            let lim = tape.v.len().saturating_sub(64).min(FLAT_SPACE);
            if lim < 4096 {
                return None;
            }
            tape.limit = lim;
        }
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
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
        let use_ordered = ORDERED
            && L::STRIDE == Narrow::STRIDE
            && ns > 0
            && n > 0
            && e.a.len() >= 4 * most + ns;
        let widest = if use_ordered {
            let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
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
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        add_ns(&TIMERS.form_ns, t_form);

        let t_elim = tick_if(meter);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate_put_mode::<true, PUT_MODE>(&mut remaining, &mut steps);
        } else if use_ordered {
            match PUT_MODE {
                3 => e.ordered_reduce_mode::<true, 0>(&mut remaining, &mut steps),
                4 => e.ordered_reduce_mode::<false, 1>(&mut remaining, &mut steps),
                5 => e.ordered_reduce_mode::<true, 1>(&mut remaining, &mut steps),
                6 => e.ordered_reduce_mode::<false, 2>(&mut remaining, &mut steps),
                _ => e.ordered_reduce_mode::<false, 0>(&mut remaining, &mut steps),
            }
        } else {
            e.eliminate_put_mode::<false, PUT_MODE>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        add_ns(&TIMERS.elim_ns, t_elim);
        if e.tape.failed {
            return None;
        }
        if meter {
            TIMERS.tape_bytes.fetch_add(e.tape.stop as u64, Ordering::Relaxed);
            TIMERS.tape_pages.fetch_add(e.tape.stop.div_ceil(4096) as u64, Ordering::Relaxed);
        }

        let t_bot = tick_if(meter);
        e.assign_bottom(stats.retained as u32);
        add_ns(&TIMERS.bottom_ns, t_bot);

        let t_seal = tick_if(meter);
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
                } else if PRECOPY {
                    seal_long_precopy(
                        tape.bytes(p, wlen),
                        a as u8,
                        spelling,
                        inline16,
                        lens,
                        long_table,
                    )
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
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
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
        add_ns(&TIMERS.seal_ns, t_seal);
        Some(cursors)
    }
}
