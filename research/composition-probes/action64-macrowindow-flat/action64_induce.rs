// Appended to `src/open/endpoint.rs` inside the isolated scratch build directory ONLY.
// Provides:
// 1. `Kernel::induced_regflat7<const SHORT_DEDUP: bool>`: pure 64-bit register-only short
//    elimination (`<= 7 B`) + transient `>= 8 B` flat scratch + selective `>= 8 B`
//    deduplication & compaction into L2-resident `self.spelling`, emitting unified
//    8-byte `Action64` descriptors (`self.actions: Vec<u64>`).
// 2. `Kernel::induced_flat`: matched PR #3072 immediate flat-tape reference (`FT`).
// 3. `Kernel::pack_stock_to_action64`: converts stock `inline16 + lens + spelling` into
//    `self.actions` so `Action64` walk speedup can be isolated from `RegFlat7` induction.

mod flat_arena;
use flat_arena::{flat_atom, Flat};

const MASK56: u64 = 0x00FF_FFFF_FFFF_FFFF;
const SLICE_BIT: u64 = 1u64 << 63;
const FLAT7_SCRATCH_MAX: usize = 1 << 19; // 512 KiB hard safety ceiling (grows lazily)

/// Links layout for 64-bit word nodes (`Narrow64`: 5 words/node, `Wide64`: 7 words/node).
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

#[inline(always)]
fn reg_atom(c: u8) -> u64 {
    (1u64 << 56) | u64::from(c)
}

#[inline(always)]
fn slice_hash8(bytes: &[u8]) -> u64 {
    let n = bytes.len();
    let low = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let high = u64::from_le_bytes(bytes[n - 8..n].try_into().unwrap());
    let mid = if n >= 16 {
        let m = n / 2 - 4;
        u64::from_le_bytes(bytes[m..m + 8].try_into().unwrap())
    } else {
        0
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

struct RegFlat7Elim<'a, L: Links64> {
    a: &'a mut [u32],
    scratch: &'a mut Vec<u8>,
    nodes: u32,
    failed: bool,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links64> RegFlat7Elim<'a, L> {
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
    fn put(&mut self, x: u64, y: u64) -> u64 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        if ((x | y) as i64) >= 0 {
            let lx = x >> 56;
            let ly = y >> 56;
            let len = lx + ly;
            if len <= 7 {
                return (len << 56) | (x & MASK56) | ((y & MASK56) << (lx * 8));
            }
            let p = self.scratch.len();
            let total = p + len as usize;
            if total > FLAT7_SCRATCH_MAX {
                self.failed = true;
                return 0;
            }
            let xb = x.to_le_bytes();
            let yb = y.to_le_bytes();
            self.scratch.extend_from_slice(&xb[..lx as usize]);
            self.scratch.extend_from_slice(&yb[..ly as usize]);
            return SLICE_BIT | (len << 32) | (p as u64);
        }
        self.put_long(x, y)
    }

    #[inline(never)]
    fn put_long(&mut self, x: u64, y: u64) -> u64 {
        let lx = if (x as i64) >= 0 {
            (x >> 56) as usize
        } else {
            ((x >> 32) & 0x7FFF_FFFF) as usize
        };
        let ly = if (y as i64) >= 0 {
            (y >> 56) as usize
        } else {
            ((y >> 32) & 0x7FFF_FFFF) as usize
        };
        let len = lx + ly;
        let p = self.scratch.len();
        if p + len > FLAT7_SCRATCH_MAX {
            self.failed = true;
            return 0;
        }
        if (x as i64) >= 0 {
            let xb = x.to_le_bytes();
            self.scratch.extend_from_slice(&xb[..lx]);
        } else {
            let sx = x as u32 as usize;
            self.scratch.extend_from_within(sx..sx + lx);
        }
        if (y as i64) >= 0 {
            let yb = y.to_le_bytes();
            self.scratch.extend_from_slice(&yb[..ly]);
        } else {
            let sy = y as u32 as usize;
            self.scratch.extend_from_within(sy..sy + ly);
        }
        SLICE_BIT | ((len as u64) << 32) | (p as u64)
    }

    fn power(&mut self, word: u64, q: u32) -> u64 {
        let (mut acc, mut base, mut e) = (0u64, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.failed {
                break acc;
            }
            base = self.put(base, base);
            if self.failed {
                break 0;
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.put(head, self.word(y));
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
                    let word = self.put(self.word(x), tail);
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
            let word = self.put(self.word(x), self.word(y));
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
fn begin_actions(reserve: usize, actions: &mut Vec<u64>) {
    actions.clear();
    if actions.capacity() < reserve {
        actions.reserve(reserve - actions.len());
    }
    for c in 0u64..256 {
        actions.push((1u64 << 56) | c);
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn seal_regflat7<const SHORT_DEDUP: bool>(
    handle: u64,
    c: u8,
    scratch: &[u8],
    actions: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
    short_cache: &mut [u32],
    long_cache: &mut [u32],
) -> u32 {
    if handle == 0 {
        return u32::from(c);
    }
    if (handle as i64) >= 0 {
        let lx = handle >> 56;
        if lx < 7 {
            let act = ((lx + 1) << 56) | (handle & MASK56) | (u64::from(c) << (lx * 8));
            if SHORT_DEDUP && !short_cache.is_empty() {
                let slot = (act.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 53) as usize;
                let old = short_cache[slot] as usize;
                if old != 0 && actions[old] == act {
                    return old as u32;
                }
                let code = actions.len() as u32;
                actions.push(act);
                short_cache[slot] = code;
                return code;
            }
            let code = actions.len() as u32;
            actions.push(act);
            return code;
        }
        // lx == 7 -> 8-byte word transitions to compact deduped `spelling`
        let start = spelling.len();
        let xb = handle.to_le_bytes();
        spelling.extend_from_slice(&xb[..7]);
        spelling.push(c);
        return dedup_long_spelling(start, 8, actions, spelling, long_cache);
    }
    let src = handle as u32 as usize;
    let lx = ((handle >> 32) & 0x7FFF_FFFF) as usize;
    let start = spelling.len();
    spelling.extend_from_slice(&scratch[src..src + lx]);
    spelling.push(c);
    dedup_long_spelling(start, lx + 1, actions, spelling, long_cache)
}

#[inline(always)]
fn dedup_long_spelling(
    start: usize,
    wlen: usize,
    actions: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
    long_cache: &mut [u32],
) -> u32 {
    if !long_cache.is_empty() {
        let bytes = &spelling[start..start + wlen];
        let slot = slice_hash8(bytes) as usize & (long_cache.len() - 1);
        let old = long_cache[slot] as usize;
        if old != 0 {
            let oact = actions[old];
            if (oact as i64) < 0 {
                let olen = ((oact >> 32) & 0x7FFF_FFFF) as usize;
                if olen == wlen {
                    let ostart = oact as u32 as usize;
                    if spelling[ostart..ostart + wlen] == *bytes {
                        spelling.truncate(start);
                        return old as u32;
                    }
                }
            }
        }
        let code = actions.len() as u32;
        actions.push(SLICE_BIT | ((wlen as u64) << 32) | (start as u64));
        long_cache[slot] = code;
        return code;
    }
    let code = actions.len() as u32;
    actions.push(SLICE_BIT | ((wlen as u64) << 32) | (start as u64));
    code
}

// --- Matched PR #3072 FlatElim reference for FT baseline ---
struct FlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: Flat<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> FlatElim<'a, L> {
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
        (*remaining, *steps) = (left, taken);
    }
}

impl Kernel {
    pub(super) fn arena_words_regflat7(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide64::STRIDE
        } else {
            Narrow64::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(super) fn arena_words_flat(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(super) fn induced_regflat7<const SHORT_DEDUP: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize, usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_regflat7_with::<Wide64, SHORT_DEDUP>(ns, n, thin, stats, most)
        } else {
            self.induced_regflat7_with::<Narrow64, SHORT_DEDUP>(ns, n, thin, stats, most)
        }
    }

    fn induced_regflat7_with<L: Links64, const SHORT_DEDUP: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<([usize; 256], usize, usize)> {
        let Kernel {
            bands,
            spelling,
            edges,
            actions,
            flat_scratch,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        flat_scratch.clear();
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = RegFlat7Elim::<L> {
            a: arena,
            scratch: flat_scratch,
            nodes: 0,
            failed: false,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, reg_atom(s.byte));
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
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        let nodes_used = e.nodes as usize;
        let scratch_used = e.scratch.len();
        let live_words = L::STRIDE * nodes_used;
        let _ = e;

        // Reclaim dead edges header or arena tail for direct-mapped dedup caches (0 B extra heap).
        const SHORT_WORDS: usize = 2048;
        const LONG_WORDS: usize = 4096;
        const NEED_BOTH: usize = SHORT_WORDS + LONG_WORDS;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_words);
        let (short_cache, long_cache) = if SHORT_DEDUP {
            let buf = if header.len() >= NEED_BOTH {
                header
            } else {
                tail
            };
            if buf.len() >= NEED_BOTH {
                buf[..NEED_BOTH].fill(0);
                buf[..NEED_BOTH].split_at_mut(SHORT_WORDS)
            } else if buf.len() >= LONG_WORDS {
                buf[..LONG_WORDS].fill(0);
                (&mut [][..], &mut buf[..LONG_WORDS])
            } else {
                (&mut [][..], &mut [][..])
            }
        } else {
            let buf = if header.len() >= LONG_WORDS {
                header
            } else {
                tail
            };
            if buf.len() >= LONG_WORDS {
                buf[..LONG_WORDS].fill(0);
                (&mut [][..], &mut buf[..LONG_WORDS])
            } else {
                (&mut [][..], &mut [][..])
            }
        };

        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 64 * 1024 {
            spelling.reserve_exact(64 * 1024 - spelling.len());
        }
        begin_actions(if n >= 65_536 { 1536 } else { 0 }, actions);

        let e_read = RegFlat7Elim::<L> {
            a: live,
            scratch: flat_scratch,
            nodes: nodes_used as u32,
            failed: false,
            _links: std::marker::PhantomData,
        };
        let mut cursors = [0; 256];
        let mut id = L::next(e_read.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e_read.width(id);
                let node_word = e_read.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e_read.bottom(id) + in_node;
                let code = seal_regflat7::<SHORT_DEDUP>(
                    node_word,
                    a as u8,
                    e_read.scratch,
                    actions,
                    spelling,
                    short_cache,
                    long_cache,
                );
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e_read.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        let spelling_used = spelling.len();
        // 16 zero guard bytes so `8..=16 B` words can copy 16 bytes branchlessly in bounds.
        spelling.resize(spelling_used + 16, 0);
        Some((cursors, spelling_used, scratch_used))
    }

    pub(super) fn pack_stock_to_action64(&mut self) {
        self.actions.clear();
        let nw = self.lens.len();
        if self.actions.capacity() < nw {
            self.actions.reserve(nw - self.actions.len());
        }
        for i in 0..nw {
            let len = self.lens[i];
            if len == LONG {
                let slot = &self.inline16[i];
                let start = u32::from_le_bytes(slot[0..4].try_into().unwrap());
                let end = u32::from_le_bytes(slot[4..8].try_into().unwrap());
                let wlen = end - start;
                self.actions
                    .push(SLICE_BIT | (u64::from(wlen) << 32) | u64::from(start));
            } else if len <= 7 {
                let mut buf = [0u8; 8];
                buf[..usize::from(len)].copy_from_slice(&self.inline16[i][..usize::from(len)]);
                let val = u64::from_le_bytes(buf) & MASK56;
                self.actions.push((u64::from(len) << 56) | val);
            } else {
                let start = self.spelling.len() as u32;
                let wlen = usize::from(len);
                self.spelling
                    .extend_from_slice(&self.inline16[i][..wlen]);
                self.actions
                    .push(SLICE_BIT | ((wlen as u64) << 32) | u64::from(start));
            }
        }
        self.spelling.resize(self.spelling.len() + 16, 0);
    }

    pub(super) fn induced_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_flat_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_flat_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<([usize; 256], usize)> {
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
        let mut e = FlatElim::<L> {
            a: arena,
            tape: Flat::create(spelling),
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
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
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
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let code = e.tape.seal(node_word, a as u8, inline16, lens);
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
        Some((cursors, e.tape.stop))
    }
}
