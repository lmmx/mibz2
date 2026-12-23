//! Elimination lineage abstract-cost equivalence & per-block timing harness (`research/cost-map`).
//!
//! Arms compared on all 233 Open Wikidata arenas (`/tmp/cost-map/elim.dump`):
//!   A  verbatim safe copy of `FlatSliceElim::<Narrow>::eliminate::<false>`
//!   B  unchecked indexing (#3696)
//!   V6 register-hoisted 16-bit link single-callsite kernel (#3724 / research/elimination-chain)
//!   Z  B + Zorich batching of same-type strict runs (#3696)
//!
//! Verifies:
//!   1. Exact state & tape equivalence across A, B, V6, Z on all 233 Open blocks.
//!   2. Exact abstract-cost trace equivalence (`steps`, 4-case counts, FNV-1a hash of every
//!      `(kind, rowsRemoved)` pair) across A, B, and V6.
//!   3. Exact abstract-cost delta of Z (`z_batches`, `z_spirals`, `z_splices`, `z_prev_reads`,
//!      `z_puts`).
//!   4. Clean paired per-block VM timings (15 interleaved rotated rounds) for A, B, V6, Z.

use std::io::Write;
use std::time::Instant;

const INLINE: usize = 16;
const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

struct Block {
    block: u32,
    nodes: u32,
    n: u32,
    m: u32,
    tape_len: usize,
    arena: Vec<u32>,
}

fn load(path: &str) -> Vec<Block> {
    let d = std::fs::read(path).expect("read elim.dump");
    let mut i = 0usize;
    let rd = |i: &mut usize| -> u32 {
        let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
        *i += 4;
        v
    };
    let mut out = Vec::new();
    while i < d.len() {
        let block = rd(&mut i);
        let stride = rd(&mut i);
        let nodes = rd(&mut i);
        let n = rd(&mut i);
        let m = rd(&mut i);
        let tape_len = rd(&mut i) as usize;
        let spirals = rd(&mut i);
        assert_eq!(stride, 4, "Narrow only");
        assert_eq!(spirals, 0, "eliminate::<false> only");
        let words = 4 * nodes as usize;
        let arena = (0..words).map(|_| rd(&mut i)).collect();
        out.push(Block {
            block,
            nodes,
            n,
            m,
            tape_len,
            arena,
        });
    }
    out
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct TraceSummary {
    steps: usize,
    self_close: usize,
    bot_wins: usize,
    top_wins: usize,
    equal: usize,
    removed_sum: u64,
    puts: usize,
    trace_hash: u64,
}

impl TraceSummary {
    fn new() -> Self {
        Self {
            trace_hash: 0xcbf2_9ce4_8422_2325,
            ..Default::default()
        }
    }
    #[inline(always)]
    fn push(&mut self, kind: u8, w: u32, is_put: bool) {
        self.steps += 1;
        match kind {
            0 => self.bot_wins += 1,
            1 => self.top_wins += 1,
            2 => self.self_close += 1,
            3 => self.equal += 1,
            _ => unreachable!(),
        }
        self.removed_sum += u64::from(w);
        if is_put {
            self.puts += 1;
        }
        let v = (u64::from(kind) << 32) | u64::from(w);
        self.trace_hash ^= v;
        self.trace_hash = self.trace_hash.wrapping_mul(0x0100_0000_01b3);
    }
}

#[derive(Clone, Copy, Default, Debug)]
struct ZorichAudit {
    steps: usize,
    batches: usize,
    strict_runs: usize,
    spirals: usize,
    splices: usize,
    prev_reads: usize,
    puts: usize,
    run_exits: usize,
}

// ---------------- arm A: verbatim safe ----------------
mod a {
    use super::*;
    pub struct FlatSlice<'a> {
        pub v: &'a mut [u8],
        pub limit: usize,
        pub stop: usize,
        pub failed: bool,
    }
    impl<'a> FlatSlice<'a> {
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
        pub fn put(&mut self, x: u32, y: u32) -> u32 {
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
    }
    #[inline(always)]
    pub fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    pub fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] >> 16
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
    pub struct Elim<'a, 'b> {
        pub a: &'a mut [u32],
        pub tape: FlatSlice<'b>,
    }
    impl<'a, 'b> Elim<'a, 'b> {
        #[inline(always)]
        fn width(&self, id: u32) -> u32 {
            self.a[id as usize * 4 + 2]
        }
        #[inline(always)]
        fn set_width(&mut self, id: u32, w: u32) {
            self.a[id as usize * 4 + 2] = w;
        }
        #[inline(always)]
        fn word(&self, id: u32) -> u32 {
            self.a[id as usize * 4 + 3]
        }
        #[inline(always)]
        fn set_word(&mut self, id: u32, w: u32) {
            self.a[id as usize * 4 + 3] = w;
        }
        #[inline(always)]
        fn cut(&mut self, id: u32, side: usize) {
            let (p, n) = (prev(self.a, id, side), next(self.a, id, side));
            set_next(self.a, p, side, n);
            set_prev(self.a, n, side, p);
        }
        #[inline(always)]
        fn pop_tail(&mut self, id: u32, side: usize) {
            let prev = prev(self.a, id, side);
            set_next(self.a, prev, side, 0);
            set_prev(self.a, 0, side, prev);
        }
        #[inline(always)]
        fn insert(&mut self, at: u32, id: u32, side: usize) {
            let next = next(self.a, at, side);
            set_prev(self.a, id, side, at);
            set_next(self.a, id, side, next);
            set_next(self.a, at, side, id);
            set_prev(self.a, next, side, id);
        }
        #[inline(never)]
        pub fn eliminate(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 && !self.tape.failed {
                let (x, y) = (prev(self.a, 0, 0), prev(self.a, 0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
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
        pub fn eliminate_audit(&mut self, remaining: &mut u32, tr: &mut TraceSummary) {
            let mut left = *remaining;
            while left != 0 && !self.tape.failed {
                let (x, y) = (prev(self.a, 0, 0), prev(self.a, 0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                assert!(w > 0 && w <= left);
                left -= w;
                if x == y {
                    tr.push(2, w, false);
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                let wx = self.word(x);
                let wy = self.word(y);
                let kind = if aw < bw { 0 } else if bw < aw { 1 } else { 3 };
                tr.push(kind, w, wx != 0 && wy != 0);
                let word = self.tape.put(wx, wy);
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
}

// ---------------- arm B & arm Z ----------------
mod b {
    use super::*;
    pub struct FlatSlice {
        pub v: *mut u8,
        pub limit: usize,
        pub stop: usize,
        pub failed: bool,
    }
    impl FlatSlice {
        #[inline(always)]
        unsafe fn get(&self, x: u32) -> (usize, usize) {
            let p = (x & FLAT_MASK) as usize;
            let n = (x >> 19) as usize;
            if n >= FLAT_ESC {
                let big = (self.v.add(p - 4) as *const u32).read_unaligned();
                (p, big as usize)
            } else {
                (p, n)
            }
        }
        #[inline(always)]
        pub unsafe fn put(&mut self, x: u32, y: u32) -> u32 {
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
                self.failed = true;
                return 0;
            }
            let p = self.stop + prefix;
            self.stop = stop;
            let v = self.v;
            if prefix != 0 {
                (v.add(p - 4) as *mut u32).write_unaligned(len as u32);
            }
            if m <= INLINE && n <= INLINE {
                let u = (v.add(a) as *const [u8; INLINE]).read_unaligned();
                let w = (v.add(b) as *const [u8; INLINE]).read_unaligned();
                (v.add(p) as *mut [u8; INLINE]).write_unaligned(u);
                (v.add(p + m) as *mut [u8; INLINE]).write_unaligned(w);
            } else {
                std::ptr::copy_nonoverlapping(v.add(a), v.add(p), m);
                std::ptr::copy_nonoverlapping(v.add(b), v.add(p + m), n);
            }
            ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
        }
    }
    pub struct Elim {
        pub a: *mut u32,
        pub tape: FlatSlice,
    }
    impl Elim {
        #[inline(always)]
        unsafe fn prev(&self, id: u32, side: usize) -> u32 {
            *self.a.add(id as usize * 4 + side) & 0xFFFF
        }
        #[inline(always)]
        unsafe fn set_prev(&mut self, id: u32, side: usize, to: u32) {
            let p = self.a.add(id as usize * 4 + side);
            *p = (*p & 0xFFFF_0000) | to;
        }
        #[inline(always)]
        unsafe fn next(&self, id: u32, side: usize) -> u32 {
            *self.a.add(id as usize * 4 + side) >> 16
        }
        #[inline(always)]
        unsafe fn set_next(&mut self, id: u32, side: usize, to: u32) {
            let p = self.a.add(id as usize * 4 + side);
            *p = (*p & 0xFFFF) | (to << 16);
        }
        #[inline(always)]
        unsafe fn width(&self, id: u32) -> u32 {
            *self.a.add(id as usize * 4 + 2)
        }
        #[inline(always)]
        unsafe fn set_width(&mut self, id: u32, w: u32) {
            *self.a.add(id as usize * 4 + 2) = w;
        }
        #[inline(always)]
        unsafe fn word(&self, id: u32) -> u32 {
            *self.a.add(id as usize * 4 + 3)
        }
        #[inline(always)]
        unsafe fn set_word(&mut self, id: u32, w: u32) {
            *self.a.add(id as usize * 4 + 3) = w;
        }
        #[inline(always)]
        unsafe fn cut(&mut self, id: u32, side: usize) {
            let (p, n) = (self.prev(id, side), self.next(id, side));
            self.set_next(p, side, n);
            self.set_prev(n, side, p);
        }
        #[inline(always)]
        unsafe fn pop_tail(&mut self, id: u32, side: usize) {
            let prev = self.prev(id, side);
            self.set_next(prev, side, 0);
            self.set_prev(0, side, prev);
        }
        #[inline(always)]
        unsafe fn insert(&mut self, at: u32, id: u32, side: usize) {
            let next = self.next(at, side);
            self.set_prev(id, side, at);
            self.set_next(id, side, next);
            self.set_next(at, side, id);
            self.set_prev(next, side, id);
        }
        #[inline(never)]
        pub unsafe fn eliminate(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 && !self.tape.failed {
                let (x, y) = (self.prev(0, 0), self.prev(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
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
        pub unsafe fn eliminate_audit(&mut self, remaining: &mut u32, tr: &mut TraceSummary) {
            let mut left = *remaining;
            while left != 0 && !self.tape.failed {
                let (x, y) = (self.prev(0, 0), self.prev(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                left -= w;
                if x == y {
                    tr.push(2, w, false);
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                let wx = self.word(x);
                let wy = self.word(y);
                let kind = if aw < bw { 0 } else if bw < aw { 1 } else { 3 };
                tr.push(kind, w, wx != 0 && wy != 0);
                let word = self.tape.put(wx, wy);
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
        #[inline(always)]
        unsafe fn cur_first(&self, last: u32, k: u32, t: usize) -> u32 {
            let mut f = last;
            for _ in 1..k {
                f = self.prev(f, t);
            }
            f
        }
        #[inline(never)]
        pub unsafe fn eliminate_z(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 && !self.tape.failed {
                let (x, y) = (self.prev(0, 0), self.prev(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                if x == y {
                    left -= aw;
                    taken += 1;
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                if aw == bw {
                    left -= aw;
                    taken += 1;
                    let word = self.tape.put(self.word(x), self.word(y));
                    self.pop_tail(x, 0);
                    self.insert(y, x, 0);
                    self.set_word(x, word);
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                    continue;
                }
                let (l, s, t, lw0) = if aw > bw {
                    (x, 0usize, 1usize, aw)
                } else {
                    (y, 1, 0, bw)
                };
                let lword = self.word(l);
                let mut lw = lw0;
                let mut cur = if t == 1 { y } else { x };
                let last = cur;
                let mut k = 0u32;
                loop {
                    let cw = self.width(cur);
                    if cw >= lw {
                        break;
                    }
                    let word = if s == 0 {
                        self.tape.put(lword, self.word(cur))
                    } else {
                        self.tape.put(self.word(cur), lword)
                    };
                    self.set_word(cur, word);
                    lw -= cw;
                    left -= cw;
                    taken += 1;
                    k += 1;
                    let p = self.prev(cur, t);
                    if p == l || p == 0 {
                        break;
                    }
                    cur = p;
                    if self.tape.failed {
                        break;
                    }
                }
                let first = self.cur_first(last, k, t);
                let before = self.prev(first, t);
                if before != l {
                    self.set_next(before, t, 0);
                    self.set_prev(0, t, before);
                    let after = self.next(l, t);
                    self.set_prev(first, t, l);
                    self.set_next(l, t, first);
                    self.set_next(last, t, after);
                    self.set_prev(after, t, last);
                }
                self.set_width(l, lw);
            }
            (*remaining, *steps) = (left, taken);
        }
        pub unsafe fn eliminate_z_audit(&mut self, remaining: &mut u32, au: &mut ZorichAudit) {
            let mut left = *remaining;
            while left != 0 && !self.tape.failed {
                au.batches += 1;
                au.prev_reads += 2;
                let (x, y) = (self.prev(0, 0), self.prev(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                if x == y {
                    left -= aw;
                    au.steps += 1;
                    au.prev_reads += 2;
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                if aw == bw {
                    left -= aw;
                    au.steps += 1;
                    au.splices += 1;
                    au.prev_reads += 3;
                    let wx = self.word(x);
                    let wy = self.word(y);
                    if wx != 0 && wy != 0 {
                        au.puts += 1;
                    }
                    let word = self.tape.put(wx, wy);
                    self.pop_tail(x, 0);
                    self.insert(y, x, 0);
                    self.set_word(x, word);
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                    continue;
                }
                au.strict_runs += 1;
                let (l, s, t, lw0) = if aw > bw {
                    (x, 0usize, 1usize, aw)
                } else {
                    (y, 1, 0, bw)
                };
                let lword = self.word(l);
                let mut lw = lw0;
                let mut cur = if t == 1 { y } else { x };
                let last = cur;
                let mut k = 0u32;
                loop {
                    let cw = self.width(cur);
                    if cw >= lw {
                        au.run_exits += 1;
                        break;
                    }
                    let cword = self.word(cur);
                    if lword != 0 && cword != 0 {
                        au.puts += 1;
                    }
                    let word = if s == 0 {
                        self.tape.put(lword, cword)
                    } else {
                        self.tape.put(cword, lword)
                    };
                    self.set_word(cur, word);
                    lw -= cw;
                    left -= cw;
                    au.steps += 1;
                    k += 1;
                    au.prev_reads += 1;
                    let p = self.prev(cur, t);
                    if p == l || p == 0 {
                        if p == l {
                            au.spirals += 1;
                        }
                        break;
                    }
                    cur = p;
                    if self.tape.failed {
                        break;
                    }
                }
                // cur_first re-walk: k - 1 prev reads + 1 for `before`
                au.prev_reads += (k as usize - 1) + 1;
                let first = self.cur_first(last, k, t);
                let before = self.prev(first, t);
                if before != l {
                    au.splices += 1;
                    self.set_next(before, t, 0);
                    self.set_prev(0, t, before);
                    let after = self.next(l, t);
                    self.set_prev(first, t, l);
                    self.set_next(l, t, first);
                    self.set_next(last, t, after);
                    self.set_prev(after, t, last);
                }
                self.set_width(l, lw);
            }
            *remaining = left;
        }
    }
}

// ---------------- arm V6 ----------------
mod v6 {
    use super::*;
    #[derive(Clone, Copy)]
    pub struct Tape {
        pub v: *mut u8,
        pub limit: usize,
        pub stop: usize,
        pub failed: bool,
    }
    impl Tape {
        #[cold]
        #[inline(never)]
        unsafe fn put_slow(&mut self, x: u32, y: u32) -> u32 {
            let get = |w: u32| -> (usize, usize) {
                let p = (w & FLAT_MASK) as usize;
                let n = (w >> 19) as usize;
                if n >= FLAT_ESC {
                    let big = (self.v.add(p - 4) as *const u32).read_unaligned();
                    (p, big as usize)
                } else {
                    (p, n)
                }
            };
            let (a, m) = get(x);
            let (b, n) = get(y);
            let len = m + n;
            let prefix = if len >= FLAT_ESC { 4 } else { 0 };
            let stop = self.stop + len + prefix;
            if stop > self.limit {
                self.failed = true;
                return 0;
            }
            let p = self.stop + prefix;
            self.stop = stop;
            if prefix != 0 {
                (self.v.add(p - 4) as *mut u32).write_unaligned(len as u32);
            }
            std::ptr::copy_nonoverlapping(self.v.add(a), self.v.add(p), m);
            std::ptr::copy_nonoverlapping(self.v.add(b), self.v.add(p + m), n);
            ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
        }
    }
    pub struct Elim {
        pub a: *mut u32,
        pub tape: Tape,
    }
    impl Elim {
        #[cold]
        #[inline(never)]
        unsafe fn put_slow_val(
            v: *mut u8,
            limit: usize,
            stop_in: usize,
            x: u32,
            y: u32,
        ) -> (u32, usize, bool) {
            let mut t = Tape {
                v,
                limit,
                stop: stop_in,
                failed: false,
            };
            let w = t.put_slow(x, y);
            (w, t.stop, t.failed)
        }
        #[inline(never)]
        pub unsafe fn eliminate_v6(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let a = self.a;
            let v = self.tape.v;
            let limit = self.tape.limit;
            let mut stop = self.tape.stop;
            let mut failed = self.tape.failed;

            let prev16 = |id: u32, side: usize| -> u32 {
                (*(a.add(id as usize * 4 + side) as *const u16)) as u32
            };
            let next16 = |id: u32, side: usize| -> u32 {
                (*(a.add(id as usize * 4 + side) as *const u16).add(1)) as u32
            };
            let set_prev16 = |id: u32, side: usize, to: u32| {
                *(a.add(id as usize * 4 + side) as *mut u16) = to as u16;
            };
            let set_next16 = |id: u32, side: usize, to: u32| {
                *(a.add(id as usize * 4 + side) as *mut u16).add(1) = to as u16;
            };
            let width = |id: u32| -> u32 { *a.add(id as usize * 4 + 2) };
            let set_width = |id: u32, w: u32| {
                *a.add(id as usize * 4 + 2) = w;
            };
            let word_of = |id: u32| -> u32 { *a.add(id as usize * 4 + 3) };
            let set_word = |id: u32, w: u32| {
                *a.add(id as usize * 4 + 3) = w;
            };

            let mut x = prev16(0, 0);
            let mut y = prev16(0, 1);
            let mut aw = width(x);
            let mut bw = width(y);
            let mut wx = word_of(x);
            let mut wy = word_of(y);

            while left != 0 && !failed {
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    let px = prev16(x, 0);
                    let py = prev16(x, 1);
                    set_next16(px, 0, 0);
                    set_next16(py, 1, 0);
                    x = px;
                    y = py;
                    aw = width(x);
                    bw = width(y);
                    wx = word_of(x);
                    wy = word_of(y);
                    continue;
                }
                let word = if wx == 0 {
                    wy
                } else if wy == 0 {
                    wx
                } else {
                    let m = (wx >> 19) as usize;
                    let n = (wy >> 19) as usize;
                    let len = m + n;
                    let p = stop;
                    let next_stop = p + len;
                    if (m | n) <= INLINE && next_stop <= limit {
                        stop = next_stop;
                        let u = (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww = (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                        (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) = Self::put_slow_val(v, limit, stop, wx, wy);
                        stop = s_slow;
                        failed = f_slow;
                        w_slow
                    }
                };
                if aw < bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    if ny != 0 {
                        set_prev16(ny, 0, x);
                    }
                    set_width(x, aw);
                    set_word(x, word);
                    bw -= aw;
                    if ny == 0 {
                        wx = word;
                    } else {
                        x = px;
                        aw = width(x);
                        wx = word_of(x);
                    }
                } else if aw > bw {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    if nx != 0 {
                        set_prev16(nx, 1, y);
                    }
                    set_width(y, bw);
                    set_word(y, word);
                    aw -= bw;
                    if nx == 0 {
                        wy = word;
                    } else {
                        y = py;
                        bw = width(y);
                        wy = word_of(y);
                    }
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    if ny0 != 0 {
                        set_prev16(ny0, 0, x);
                    }
                    let py1 = prev16(y, 1);
                    set_next16(py1, 1, 0);
                    set_width(x, aw);
                    set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                    } else {
                        x = px;
                        aw = width(x);
                        wx = word_of(x);
                    }
                    y = py1;
                    bw = width(y);
                    wy = word_of(y);
                }
            }
            set_prev16(0, 0, x);
            set_prev16(0, 1, y);
            if x != 0 {
                set_width(x, aw);
            }
            if y != 0 {
                set_width(y, bw);
            }
            self.tape.stop = stop;
            self.tape.failed = failed;
            (*remaining, *steps) = (left, taken);
        }
        pub unsafe fn eliminate_v6_audit(&mut self, remaining: &mut u32, tr: &mut TraceSummary) {
            let mut left = *remaining;
            let a = self.a;
            let v = self.tape.v;
            let limit = self.tape.limit;
            let mut stop = self.tape.stop;
            let mut failed = self.tape.failed;

            let prev16 = |id: u32, side: usize| -> u32 {
                (*(a.add(id as usize * 4 + side) as *const u16)) as u32
            };
            let next16 = |id: u32, side: usize| -> u32 {
                (*(a.add(id as usize * 4 + side) as *const u16).add(1)) as u32
            };
            let set_prev16 = |id: u32, side: usize, to: u32| {
                *(a.add(id as usize * 4 + side) as *mut u16) = to as u16;
            };
            let set_next16 = |id: u32, side: usize, to: u32| {
                *(a.add(id as usize * 4 + side) as *mut u16).add(1) = to as u16;
            };
            let width = |id: u32| -> u32 { *a.add(id as usize * 4 + 2) };
            let set_width = |id: u32, w: u32| {
                *a.add(id as usize * 4 + 2) = w;
            };
            let word_of = |id: u32| -> u32 { *a.add(id as usize * 4 + 3) };
            let set_word = |id: u32, w: u32| {
                *a.add(id as usize * 4 + 3) = w;
            };

            let mut x = prev16(0, 0);
            let mut y = prev16(0, 1);
            let mut aw = width(x);
            let mut bw = width(y);
            let mut wx = word_of(x);
            let mut wy = word_of(y);

            while left != 0 && !failed {
                let w = aw.min(bw);
                left -= w;
                if x == y {
                    tr.push(2, w, false);
                    let px = prev16(x, 0);
                    let py = prev16(x, 1);
                    set_next16(px, 0, 0);
                    set_next16(py, 1, 0);
                    x = px;
                    y = py;
                    aw = width(x);
                    bw = width(y);
                    wx = word_of(x);
                    wy = word_of(y);
                    continue;
                }
                let kind = if aw < bw { 0 } else if bw < aw { 1 } else { 3 };
                tr.push(kind, w, wx != 0 && wy != 0);
                let word = if wx == 0 {
                    wy
                } else if wy == 0 {
                    wx
                } else {
                    let m = (wx >> 19) as usize;
                    let n = (wy >> 19) as usize;
                    let len = m + n;
                    let p = stop;
                    let next_stop = p + len;
                    if (m | n) <= INLINE && next_stop <= limit {
                        stop = next_stop;
                        let u = (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww = (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                        (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) = Self::put_slow_val(v, limit, stop, wx, wy);
                        stop = s_slow;
                        failed = f_slow;
                        w_slow
                    }
                };
                if aw < bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    if ny != 0 {
                        set_prev16(ny, 0, x);
                    }
                    set_width(x, aw);
                    set_word(x, word);
                    bw -= aw;
                    if ny == 0 {
                        wx = word;
                    } else {
                        x = px;
                        aw = width(x);
                        wx = word_of(x);
                    }
                } else if aw > bw {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    if nx != 0 {
                        set_prev16(nx, 1, y);
                    }
                    set_width(y, bw);
                    set_word(y, word);
                    aw -= bw;
                    if nx == 0 {
                        wy = word;
                    } else {
                        y = py;
                        bw = width(y);
                        wy = word_of(y);
                    }
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    if ny0 != 0 {
                        set_prev16(ny0, 0, x);
                    }
                    let py1 = prev16(y, 1);
                    set_next16(py1, 1, 0);
                    set_width(x, aw);
                    set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                    } else {
                        x = px;
                        aw = width(x);
                        wx = word_of(x);
                    }
                    y = py1;
                    bw = width(y);
                    wy = word_of(y);
                }
            }
            set_prev16(0, 0, x);
            set_prev16(0, 1, y);
            if x != 0 {
                set_width(x, aw);
            }
            if y != 0 {
                set_width(y, bw);
            }
            self.tape.stop = stop;
            self.tape.failed = failed;
            *remaining = left;
        }
    }
}

fn live_state(arena: &[u32]) -> (Vec<(u32, u32, u32)>, Vec<u32>) {
    let mut top = Vec::new();
    let mut id = a::next(arena, 0, 0);
    while id != 0 {
        top.push((id, arena[id as usize * 4 + 2], arena[id as usize * 4 + 3]));
        id = a::next(arena, id, 0);
    }
    let mut bot = Vec::new();
    let mut id = a::next(arena, 0, 1);
    while id != 0 {
        bot.push(id);
        id = a::next(arena, id, 1);
    }
    (top, bot)
}

fn prep(blk: &Block, arena: &mut Vec<u32>, tape: &mut Vec<u8>) -> usize {
    arena.clear();
    arena.extend_from_slice(&blk.arena);
    tape.resize(blk.tape_len, 0);
    for (x, b) in tape[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
    blk.tape_len.saturating_sub(32).min(FLAT_SPACE)
}

fn median_f64(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dump_path = &args[1];
    let out_tsv = &args[2];
    let rounds: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(15);

    let blocks = load(dump_path);
    eprintln!("loaded {} Open blocks from {dump_path}", blocks.len());
    assert_eq!(blocks.len(), 233);

    let mut arena = Vec::new();
    let mut tape = Vec::new();
    let mut z_audits = Vec::with_capacity(blocks.len());
    let mut traces = Vec::with_capacity(blocks.len());

    // 1. Audit pass: verify exact trace & state equivalence across A, B, V6, and exact state for Z
    for blk in &blocks {
        // Arm A audit
        let limit = prep(blk, &mut arena, &mut tape);
        let mut tr_a = TraceSummary::new();
        let mut rem_a = blk.n;
        let stop_a = {
            let mut e = a::Elim {
                a: &mut arena[..],
                tape: a::FlatSlice {
                    v: &mut tape[..],
                    limit,
                    stop: 256,
                    failed: false,
                },
            };
            e.eliminate_audit(&mut rem_a, &mut tr_a);
            assert!(!e.tape.failed && rem_a == 0);
            e.tape.stop
        };
        let state_a = live_state(&arena);
        let tape_a = tape[..stop_a].to_vec();

        // Arm B audit
        let limit = prep(blk, &mut arena, &mut tape);
        let mut tr_b = TraceSummary::new();
        let mut rem_b = blk.n;
        let stop_b = unsafe {
            let mut e = b::Elim {
                a: arena.as_mut_ptr(),
                tape: b::FlatSlice {
                    v: tape.as_mut_ptr(),
                    limit,
                    stop: 256,
                    failed: false,
                },
            };
            e.eliminate_audit(&mut rem_b, &mut tr_b);
            assert!(!e.tape.failed && rem_b == 0);
            e.tape.stop
        };
        assert_eq!(tr_a, tr_b, "block {}: trace A != B", blk.block);
        assert_eq!(state_a, live_state(&arena), "block {}: state A != B", blk.block);
        assert_eq!(stop_a, stop_b);
        assert_eq!(tape_a, tape[..stop_b]);

        // Arm V6 audit
        let limit = prep(blk, &mut arena, &mut tape);
        let mut tr_v6 = TraceSummary::new();
        let mut rem_v6 = blk.n;
        let stop_v6 = unsafe {
            let mut e = v6::Elim {
                a: arena.as_mut_ptr(),
                tape: v6::Tape {
                    v: tape.as_mut_ptr(),
                    limit,
                    stop: 256,
                    failed: false,
                },
            };
            e.eliminate_v6_audit(&mut rem_v6, &mut tr_v6);
            assert!(!e.tape.failed && rem_v6 == 0);
            e.tape.stop
        };
        assert_eq!(tr_a, tr_v6, "block {}: trace A != V6", blk.block);
        assert_eq!(state_a, live_state(&arena), "block {}: state A != V6", blk.block);
        assert_eq!(stop_a, stop_v6);
        assert_eq!(tape_a, tape[..stop_v6]);

        // Arm Z audit
        let limit = prep(blk, &mut arena, &mut tape);
        let mut za = ZorichAudit::default();
        let mut rem_z = blk.n;
        let stop_z = unsafe {
            let mut e = b::Elim {
                a: arena.as_mut_ptr(),
                tape: b::FlatSlice {
                    v: tape.as_mut_ptr(),
                    limit,
                    stop: 256,
                    failed: false,
                },
            };
            e.eliminate_z_audit(&mut rem_z, &mut za);
            assert!(!e.tape.failed && rem_z == 0);
            e.tape.stop
        };
        assert_eq!(za.steps, tr_a.steps);
        assert_eq!(za.puts, tr_a.puts);
        assert_eq!(state_a, live_state(&arena), "block {}: state A != Z", blk.block);
        assert_eq!(stop_a, stop_z);
        assert_eq!(tape_a, tape[..stop_z]);

        traces.push(tr_a);
        z_audits.push(za);
    }
    eprintln!("AUDIT PASSED: A == B == V6 exact step/trace/state/tape on 233/233 blocks; Z exact state/tape on 233/233 blocks!");

    // 2. Clean per-block interleaved timing across 15 rotated rounds
    let nb = blocks.len();
    let mut times_a = vec![vec![0.0f64; rounds]; nb];
    let mut times_b = vec![vec![0.0f64; rounds]; nb];
    let mut times_v6 = vec![vec![0.0f64; rounds]; nb];
    let mut times_z = vec![vec![0.0f64; rounds]; nb];

    // Warmup
    for blk in &blocks {
        let limit = prep(blk, &mut arena, &mut tape);
        let (mut rem, mut steps) = (blk.n, 0usize);
        let mut e = a::Elim {
            a: &mut arena[..],
            tape: a::FlatSlice { v: &mut tape[..], limit, stop: 256, failed: false },
        };
        e.eliminate(&mut rem, &mut steps);
    }

    for r in 0..rounds {
        let order = [
            [0usize, 1, 2, 3],
            [1, 2, 3, 0],
            [2, 3, 0, 1],
            [3, 0, 1, 2],
        ][r % 4];
        for &arm in &order {
            for (bi, blk) in blocks.iter().enumerate() {
                let limit = prep(blk, &mut arena, &mut tape);
                let (mut rem, mut steps) = (blk.n, 0usize);
                let t0 = Instant::now();
                match arm {
                    0 => {
                        let mut e = a::Elim {
                            a: &mut arena[..],
                            tape: a::FlatSlice { v: &mut tape[..], limit, stop: 256, failed: false },
                        };
                        e.eliminate(&mut rem, &mut steps);
                    }
                    1 => unsafe {
                        let mut e = b::Elim {
                            a: arena.as_mut_ptr(),
                            tape: b::FlatSlice { v: tape.as_mut_ptr(), limit, stop: 256, failed: false },
                        };
                        e.eliminate(&mut rem, &mut steps);
                    },
                    2 => unsafe {
                        let mut e = v6::Elim {
                            a: arena.as_mut_ptr(),
                            tape: v6::Tape { v: tape.as_mut_ptr(), limit, stop: 256, failed: false },
                        };
                        e.eliminate_v6(&mut rem, &mut steps);
                    },
                    3 => unsafe {
                        let mut e = b::Elim {
                            a: arena.as_mut_ptr(),
                            tape: b::FlatSlice { v: tape.as_mut_ptr(), limit, stop: 256, failed: false },
                        };
                        e.eliminate_z(&mut rem, &mut steps);
                    },
                    _ => unreachable!(),
                }
                let us = t0.elapsed().as_secs_f64() * 1e6;
                assert_eq!(rem, 0);
                assert_eq!(steps, traces[bi].steps);
                match arm {
                    0 => times_a[bi][r] = us,
                    1 => times_b[bi][r] = us,
                    2 => times_v6[bi][r] = us,
                    3 => times_z[bi][r] = us,
                    _ => unreachable!(),
                }
            }
        }
    }

    let mut f = std::fs::File::create(out_tsv).expect("create lineage-233.tsv");
    writeln!(
        f,
        "block\tn\tm\tsteps\tself_close\tbot_wins\ttop_wins\tequal\tputs\ttrace_hash\t\
         z_batches\tz_strict_runs\tz_spirals\tz_splices\tz_prev_reads\tz_run_exits\t\
         a_med_us\tb_med_us\tv6_med_us\tz_med_us\ta_min_us\tb_min_us\tv6_min_us\tz_min_us"
    )
    .unwrap();
    let (mut sum_a, mut sum_b, mut sum_v6, mut sum_z) = (0.0, 0.0, 0.0, 0.0);
    let (mut tot_steps, mut tot_zb, mut tot_zsp, mut tot_zspl, mut tot_zprev, mut tot_puts) =
        (0usize, 0, 0, 0, 0, 0);
    for bi in 0..nb {
        let blk = &blocks[bi];
        let tr = traces[bi];
        let za = z_audits[bi];
        let am = median_f64(&mut times_a[bi]);
        let bm = median_f64(&mut times_b[bi]);
        let v6m = median_f64(&mut times_v6[bi]);
        let zm = median_f64(&mut times_z[bi]);
        sum_a += am;
        sum_b += bm;
        sum_v6 += v6m;
        sum_z += zm;
        tot_steps += tr.steps;
        tot_zb += za.batches;
        tot_zsp += za.spirals;
        tot_zspl += za.splices;
        tot_zprev += za.prev_reads;
        tot_puts += tr.puts;
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:016x}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            blk.block, blk.n, blk.m, tr.steps, tr.self_close, tr.bot_wins, tr.top_wins, tr.equal, tr.puts, tr.trace_hash,
            za.batches, za.strict_runs, za.spirals, za.splices, za.prev_reads, za.run_exits,
            am, bm, v6m, zm, times_a[bi][0], times_b[bi][0], times_v6[bi][0], times_z[bi][0],
        )
        .unwrap();
    }
    eprintln!(
        "TOTALS (233 blocks): steps={tot_steps} z_batches={tot_zb} ({:.2}%) z_spirals={tot_zsp} z_splices={tot_zspl} z_prev_reads={tot_zprev} puts={tot_puts}",
        100.0 * tot_zb as f64 / tot_steps as f64
    );
    eprintln!(
        "VM SUM OF MEDIANS (ms): A={:.2}  B={:.2} ({:.4}x A)  V6={:.2} ({:.4}x A, {:.4}x B)  Z={:.2} ({:.4}x A, {:.4}x B)",
        sum_a / 1e3, sum_b / 1e3, sum_b / sum_a, sum_v6 / 1e3, sum_v6 / sum_a, sum_v6 / sum_b,
        sum_z / 1e3, sum_z / sum_a, sum_z / sum_b
    );
}
