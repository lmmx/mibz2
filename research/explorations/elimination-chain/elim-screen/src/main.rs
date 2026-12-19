//! instruction-count-ideation round 3, blind-spot micro-screen on a copied kernel.
//!
//! Question: does removing the bounds checks (and the stack traffic they force) from Open's
//! Narrow elimination step, a ~30% cut of its instructions, move its time? If not, the step is
//! bound by its data-dependent branches and store-to-load chain, and instruction cuts there do
//! not convert.
//!
//! Input: the node arena of every Open block of Wikidata x4 just before `eliminate`, dumped by
//! the throwaway patch `../census.patch` (env ICR3_DUMP). Arms, all exact against arm A:
//!   A  verbatim copy of `FlatSliceElim::<Narrow>::eliminate::<false>` and `FlatSlice::put`
//!      (src/open/endpoint/out_scratch_flat.rs at ebe048eaf6), safe Rust;
//!   B  the same algorithm with unchecked indexing (no bounds checks), nothing else changed.
//!   Z  B plus a Zorich batch: a run of same-type strict steps is executed as one scan and one
//!      splice of the run's nodes (link writes O(1) a run), its words put in the same order.
//!   E  B plus the equal-width step written as a replacement (x takes y's place on side 0).
//!
//!   icr3-elim-screen DUMP ROUNDS
use std::time::Instant;

const INLINE: usize = 16;
const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

struct Block {
    nodes: u32,
    n: u32,
    tape_len: usize,
    arena: Vec<u32>,
}

fn load(path: &str) -> Vec<Block> {
    let d = std::fs::read(path).unwrap();
    let mut i = 0;
    let rd = |i: &mut usize| -> u32 {
        let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
        *i += 4;
        v
    };
    let mut out = Vec::new();
    while i < d.len() {
        let stride = rd(&mut i);
        let nodes = rd(&mut i);
        let n = rd(&mut i);
        let tape_len = rd(&mut i) as usize;
        let spirals = rd(&mut i);
        assert_eq!(stride, 4, "screen covers Narrow only");
        assert_eq!(spirals, 0, "screen covers eliminate::<false> only");
        let words = 4 * nodes as usize;
        let arena = (0..words).map(|_| rd(&mut i)).collect();
        out.push(Block {
            nodes,
            n,
            tape_len,
            arena,
        });
    }
    out
}

// ---------------- arm A: verbatim (safe) ----------------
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
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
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
    }
}

// ---------------- arm B: unchecked indexing, same algorithm ----------------
// SAFETY (screen-only copy, not production): every id read from the arena is a node id
// < nodes (the arena's invariant, checked by arm A on the same input); tape offsets stay
// within `limit + 32 <= v.len()` by the same checks arm A makes before writing.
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
                let u = (v.add(a) as *const [u8; 16]).read_unaligned();
                let w = (v.add(b) as *const [u8; 16]).read_unaligned();
                (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                (v.add(p + m) as *mut [u8; 16]).write_unaligned(w);
            } else {
                std::ptr::copy(v.add(a), v.add(p), m);
                std::ptr::copy(v.add(b), v.add(p + m), n);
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
        pub unsafe fn link(&self, id: u32, side: usize) -> *mut u32 {
            self.a.add(id as usize * 4 + side)
        }
        #[inline(always)]
        pub unsafe fn prev(&self, id: u32, side: usize) -> u32 {
            *self.link(id, side) & 0xFFFF
        }
        #[inline(always)]
        pub unsafe fn next(&self, id: u32, side: usize) -> u32 {
            *self.link(id, side) >> 16
        }
        #[inline(always)]
        pub unsafe fn set_prev(&mut self, id: u32, side: usize, to: u32) {
            *(self.link(id, side) as *mut u16) = to as u16;
        }
        #[inline(always)]
        pub unsafe fn set_next(&mut self, id: u32, side: usize, to: u32) {
            *(self.link(id, side) as *mut u16).add(1) = to as u16;
        }
        #[inline(always)]
        pub unsafe fn width(&self, id: u32) -> u32 {
            *self.a.add(id as usize * 4 + 2)
        }
        #[inline(always)]
        pub unsafe fn set_width(&mut self, id: u32, w: u32) {
            *self.a.add(id as usize * 4 + 2) = w;
        }
        #[inline(always)]
        pub unsafe fn word(&self, id: u32) -> u32 {
            *self.a.add(id as usize * 4 + 3)
        }
        #[inline(always)]
        pub unsafe fn set_word(&mut self, id: u32, w: u32) {
            *self.a.add(id as usize * 4 + 3) = w;
        }
        #[inline(always)]
        pub unsafe fn cut(&mut self, id: u32, side: usize) {
            let (p, n) = (self.prev(id, side), self.next(id, side));
            self.set_next(p, side, n);
            self.set_prev(n, side, p);
        }
        #[inline(always)]
        pub unsafe fn pop_tail(&mut self, id: u32, side: usize) {
            let prev = self.prev(id, side);
            self.set_next(prev, side, 0);
            self.set_prev(0, side, prev);
        }
        #[inline(always)]
        pub unsafe fn insert(&mut self, at: u32, id: u32, side: usize) {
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

        /// Arm Z: same-type strict runs batched. In a run of type 1 (aw > bw), x stays the
        /// tail of side 0 and each y_i (the current tail of side 1) is moved to just after x
        /// on side 1, its word becoming word(x) + word(y_i), x losing width(y_i). Moving the
        /// tail segment y_k..y_1 to after x keeps its internal order, so the k moves are one
        /// splice, unless x itself lies inside the segment's path (x == prev of a y on side 1,
        /// the spiral), where the step-by-step rule is kept. Type 0 is the mirror (side 0).
        #[inline(never)]
        pub unsafe fn eliminate_z(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 && !self.tape.failed {
                let (x, y) = (self.prev(0, 0), self.prev(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                if x == y {
                    let w = aw;
                    left -= w;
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
                // a strict run: the long node `l` on side `s` stays; short nodes come off the
                // tail of side `t = 1 - s` while each is strictly narrower than what is left
                let (l, s, t, lw0) = if aw > bw {
                    (x, 0usize, 1usize, aw)
                } else {
                    (y, 1, 0, bw)
                };
                let lword = self.word(l);
                let mut lw = lw0;
                let mut cur = if t == 1 { y } else { x };
                let last = cur; // y_1, the segment's last node
                let mut k = 0u32;
                let mut spiral = false;
                loop {
                    let cw = self.width(cur);
                    if cw >= lw {
                        break;
                    }
                    // word: type 1 is word(x) + word(y); type 0 is word(x) + word(y) with x short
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
                        // the long node is next on this side (spiral) or the side is exhausted:
                        // stop the batch here; the splice below is still exact for k nodes
                        spiral = p == l;
                        cur = p;
                        break;
                    }
                    cur = p;
                    if self.tape.failed {
                        break;
                    }
                }
                let first = if k == 0 {
                    last
                } else {
                    cur_first(self, last, k, t)
                };
                if k > 0 {
                    // segment first..=last is the tail of side t; move it after l on side t
                    let before = self.prev(first, t);
                    if before == l {
                        // already right after l: positions unchanged (the spiral case)
                    } else {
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
                let _ = spiral;
                if k == 0 {
                    unreachable!("a strict step always moves its short node");
                }
            }
            (*remaining, *steps) = (left, taken);
        }
    }
    impl Elim {
        /// Arm L: the step without data-dependent branches on its type, its equality or an
        /// empty word (inline words only; a word over 16 bytes keeps put's branch). The two
        /// types are one update on side p = (aw > bw): short node u leaves the tail of side p
        /// and goes after long node v; on equality (always type 0) v also leaves both lists,
        /// done through a self-linked dummy node `dummy` when not equal.
        #[inline(never)]
        pub unsafe fn eliminate_l(&mut self, remaining: &mut u32, steps: &mut usize, dummy: u32) {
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
                let s = aw > bw;
                let eq = aw == bw;
                let p = s as usize;
                let u = if s { y } else { x };
                let v = if s { x } else { y };
                let w = if s { bw } else { aw };
                left -= w;
                taken += 1;
                let word = self.tape.put_bl(self.word(x), self.word(y));
                // u off the tail of side p
                let pu = self.prev(u, p);
                self.set_next(pu, p, 0);
                self.set_prev(0, p, pu);
                // u after v on side p
                let nv = self.next(v, p);
                self.set_prev(u, p, v);
                self.set_next(u, p, nv);
                self.set_next(v, p, u);
                self.set_prev(nv, p, u);
                self.set_word(u, word);
                let vw = self.width(v);
                self.set_width(v, vw - w);
                // equality: cut v (= y) from side 0, pop it from the tail of side 1
                let c = if eq { v } else { dummy };
                let (cp, cn) = (self.prev(c, 0), self.next(c, 0));
                self.set_next(cp, 0, cn);
                self.set_prev(cn, 0, cp);
                let cur1 = self.prev(0, 1);
                let nt = self.prev(v, 1);
                let t1 = if eq { nt } else { cur1 };
                self.set_prev(0, 1, t1);
                self.set_next(t1, 1, 0);
            }
            (*remaining, *steps) = (left, taken);
        }
    }
    impl Elim {
        /// Arm T: arm B with the two tails carried in registers from step to step instead of
        /// re-read from the sentinel's links (which the step has just written). The sentinel's
        /// links are still written, so the lists are unchanged; only the reload is gone.
        #[inline(never)]
        pub unsafe fn eliminate_t(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let (mut x, mut y) = (self.prev(0, 0), self.prev(0, 1));
            while left != 0 && !self.tape.failed {
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    x = self.prev(0, 0);
                    y = self.prev(0, 1);
                    continue;
                }
                let word = self.tape.put(self.word(x), self.word(y));
                if aw <= bw {
                    // x off the tail of side 0, after y on side 0
                    let px = self.prev(x, 0);
                    self.set_next(px, 0, 0);
                    self.set_prev(0, 0, px);
                    let ny = self.next(y, 0);
                    self.set_prev(x, 0, y);
                    self.set_next(x, 0, ny);
                    self.set_next(y, 0, x);
                    self.set_prev(ny, 0, x);
                    self.set_word(x, word);
                    // new tail of side 0: x again if y was the tail after the pop, else px
                    let mut t0 = if ny == 0 { x } else { px };
                    if aw == bw {
                        let (cp, cn) = (self.prev(y, 0), self.next(y, 0));
                        self.set_next(cp, 0, cn);
                        self.set_prev(cn, 0, cp);
                        if cn == 0 {
                            t0 = cp;
                        }
                        let py = self.prev(y, 1);
                        self.set_next(py, 1, 0);
                        self.set_prev(0, 1, py);
                        y = py;
                    } else {
                        self.set_width(y, bw - w);
                    }
                    x = t0;
                } else {
                    let py = self.prev(y, 1);
                    self.set_next(py, 1, 0);
                    self.set_prev(0, 1, py);
                    let nx = self.next(x, 1);
                    self.set_prev(y, 1, x);
                    self.set_next(y, 1, nx);
                    self.set_next(x, 1, y);
                    self.set_prev(nx, 1, y);
                    self.set_word(y, word);
                    self.set_width(x, aw - w);
                    y = if nx == 0 { y } else { py };
                }
                debug_assert_eq!((x, y), (self.prev(0, 0), self.prev(0, 1)));
            }
            (*remaining, *steps) = (left, taken);
        }
    }
    impl FlatSlice {
        /// put without a branch on an empty operand for inline words: the copy is always made
        /// at `stop` (inside the 32-byte slack past `limit`), and `stop` advances only when
        /// both words are non-empty; the result is selected
        #[inline(always)]
        pub unsafe fn put_bl(&mut self, x: u32, y: u32) -> u32 {
            let (a, m) = self.get(x);
            let (b, n) = self.get(y);
            if m > INLINE || n > INLINE || m + n >= FLAT_ESC {
                return self.put(x, y);
            }
            let len = m + n;
            let both = (x != 0) & (y != 0);
            let p = self.stop;
            let stop = p + len;
            if stop > self.limit {
                // (as put: only a real concatenation can fail)
                if both {
                    self.failed = true;
                    return 0;
                }
            }
            let v = self.v;
            let uu = (v.add(a) as *const [u8; 16]).read_unaligned();
            let ww = (v.add(b) as *const [u8; 16]).read_unaligned();
            (v.add(p) as *mut [u8; 16]).write_unaligned(uu);
            (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
            self.stop = if both { stop } else { p };
            let joined = ((len as u32) << 19) | (p as u32);
            let one = x | y; // one of them is 0 when not both
            if both {
                joined
            } else {
                one
            }
        }
    }
    #[inline(always)]
    unsafe fn cur_first(e: &Elim, last: u32, k: u32, t: usize) -> u32 {
        // walk k - 1 prevs back from `last` (cheap: the run just visited them)
        let mut f = last;
        for _ in 1..k {
            f = e.prev(f, t);
        }
        f
    }
}

// ---------------- variants V1..V5: breaking the elimination critical path ----------------
mod v {
    use super::*;
    use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};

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
            let v = self.v;
            if prefix != 0 {
                (v.add(p - 4) as *mut u32).write_unaligned(len as u32);
            }
            if m <= INLINE && n <= INLINE {
                let u = (v.add(a) as *const [u8; 16]).read_unaligned();
                let w = (v.add(b) as *const [u8; 16]).read_unaligned();
                (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                (v.add(p + m) as *mut [u8; 16]).write_unaligned(w);
            } else {
                std::ptr::copy(v.add(a), v.add(p), m);
                std::ptr::copy(v.add(b), v.add(p + m), n);
            }
            ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
        }

        /// Fast inline path with no `memmove` in the hot loop (cold path outlined).
        #[inline(always)]
        pub unsafe fn put_fast(&mut self, x: u32, y: u32) -> u32 {
            if x == 0 {
                return y;
            }
            if y == 0 {
                return x;
            }
            let m = (x >> 19) as usize;
            let n = (y >> 19) as usize;
            if (m | n) > INLINE {
                return self.put_slow(x, y);
            }
            let a = (x & FLAT_MASK) as usize;
            let b = (y & FLAT_MASK) as usize;
            let len = m + n;
            let p = self.stop;
            let next_stop = p + len;
            if next_stop > self.limit {
                return self.put_slow(x, y);
            }
            self.stop = next_stop;
            let v = self.v;
            let u = (v.add(a) as *const [u8; 16]).read_unaligned();
            let w = (v.add(b) as *const [u8; 16]).read_unaligned();
            (v.add(p) as *mut [u8; 16]).write_unaligned(u);
            (v.add(p + m) as *mut [u8; 16]).write_unaligned(w);
            ((len as u32) << 19) | (p as u32)
        }
    }

    pub struct Elim {
        pub a: *mut u32,
        pub tape: Tape,
    }

    impl Elim {
        #[inline(always)]
        unsafe fn link16(&self, id: u32, side: usize) -> *mut u16 {
            self.a.add(id as usize * 4 + side) as *mut u16
        }
        /// True 16-bit load: never overlaps a 16-bit store to `next` at `+2`.
        #[inline(always)]
        unsafe fn prev16(&self, id: u32, side: usize) -> u32 {
            (*self.link16(id, side)) as u32
        }
        /// True 16-bit load: never overlaps a 16-bit store to `prev` at `+0`.
        #[inline(always)]
        unsafe fn next16(&self, id: u32, side: usize) -> u32 {
            (*self.link16(id, side).add(1)) as u32
        }
        #[inline(always)]
        unsafe fn set_prev16(&mut self, id: u32, side: usize, to: u32) {
            *self.link16(id, side) = to as u16;
        }
        #[inline(always)]
        unsafe fn set_next16(&mut self, id: u32, side: usize, to: u32) {
            *self.link16(id, side).add(1) = to as u16;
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
        unsafe fn cut16(&mut self, id: u32, side: usize) {
            let (p, n) = (self.prev16(id, side), self.next16(id, side));
            self.set_next16(p, side, n);
            self.set_prev16(n, side, p);
        }
        #[inline(always)]
        unsafe fn pop_tail16(&mut self, id: u32, side: usize) {
            let prev = self.prev16(id, side);
            self.set_next16(prev, side, 0);
            self.set_prev16(0, side, prev);
        }
        #[inline(always)]
        unsafe fn insert16(&mut self, at: u32, id: u32, side: usize) {
            let next = self.next16(at, side);
            self.set_prev16(id, side, at);
            self.set_next16(id, side, next);
            self.set_next16(at, side, id);
            self.set_prev16(next, side, id);
        }

        /// V1: Narrow 16-bit link loads (eliminates 16b/32b partial STLF stalls) +
        /// outlined cold `put_slow` (eliminates stack spills and Port 4 store saturation).
        #[inline(never)]
        pub unsafe fn eliminate_v1(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut tape = self.tape;
            while left != 0 && !tape.failed {
                let (x, y) = (self.prev16(0, 0), self.prev16(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail16(x, 0);
                    self.pop_tail16(x, 1);
                    continue;
                }
                let word = tape.put_fast(self.word(x), self.word(y));
                if aw <= bw {
                    self.pop_tail16(x, 0);
                    self.insert16(y, x, 0);
                    self.set_word(x, word);
                    if aw == bw {
                        self.cut16(y, 0);
                        self.pop_tail16(y, 1);
                    } else {
                        self.set_width(y, bw - w);
                    }
                } else {
                    self.pop_tail16(y, 1);
                    self.insert16(x, y, 1);
                    self.set_word(y, word);
                    self.set_width(x, aw - w);
                }
            }
            self.tape = tape;
            (*remaining, *steps) = (left, taken);
        }

        /// V2: V1 + link/width updates hoisted BEFORE `tape.put_fast`, so the next
        /// iteration's sentinel and tail addresses are ready before tape concatenation.
        #[inline(never)]
        pub unsafe fn eliminate_v2(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut tape = self.tape;
            while left != 0 && !tape.failed {
                let (x, y) = (self.prev16(0, 0), self.prev16(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail16(x, 0);
                    self.pop_tail16(x, 1);
                    continue;
                }
                let (wx, wy) = (self.word(x), self.word(y));
                if aw <= bw {
                    self.pop_tail16(x, 0);
                    self.insert16(y, x, 0);
                    if aw == bw {
                        self.cut16(y, 0);
                        self.pop_tail16(y, 1);
                    } else {
                        self.set_width(y, bw - w);
                    }
                    let word = tape.put_fast(wx, wy);
                    self.set_word(x, word);
                } else {
                    self.pop_tail16(y, 1);
                    self.insert16(x, y, 1);
                    self.set_width(x, aw - w);
                    let word = tape.put_fast(wx, wy);
                    self.set_word(y, word);
                }
            }
            self.tape = tape;
            (*remaining, *steps) = (left, taken);
        }

        /// V3: V1 + register-hoisted `(x, y, aw, bw, wx, wy)` with NO sentinel prev
        /// writes/reads in the loop and NO per-step `set_width` store/reload on the
        /// surviving tail. Link updates hoisted before `tape.put_fast`.
        #[inline(never)]
        pub unsafe fn eliminate_v3(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut tape = self.tape;
            let mut x = self.prev16(0, 0);
            let mut y = self.prev16(0, 1);
            let mut aw = self.width(x);
            let mut bw = self.width(y);
            let mut wx = self.word(x);
            let mut wy = self.word(y);
            while left != 0 && !tape.failed {
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    let px = self.prev16(x, 0);
                    let py = self.prev16(x, 1);
                    self.set_next16(px, 0, 0);
                    self.set_next16(py, 1, 0);
                    x = px;
                    y = py;
                    aw = self.width(x);
                    bw = self.width(y);
                    wx = self.word(x);
                    wy = self.word(y);
                    continue;
                }
                if aw < bw {
                    // Type 0 strict: x moves off side-0 tail to after y on side 0; y stays.
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let ny = self.next16(y, 0);
                    self.set_prev16(x, 0, y);
                    self.set_next16(x, 0, ny);
                    self.set_next16(y, 0, x);
                    if ny != 0 {
                        self.set_prev16(ny, 0, x);
                    }
                    self.set_width(x, aw);
                    bw -= aw;
                    let word = tape.put_fast(wx, wy);
                    self.set_word(x, word);
                    if ny == 0 {
                        // spiral: x is still the tail of side 0
                        wx = word;
                    } else {
                        x = px;
                        aw = self.width(x);
                        wx = self.word(x);
                    }
                } else if aw > bw {
                    // Type 1 strict: y moves off side-1 tail to after x on side 1; x stays.
                    let py = self.prev16(y, 1);
                    self.set_next16(py, 1, 0);
                    let nx = self.next16(x, 1);
                    self.set_prev16(y, 1, x);
                    self.set_next16(y, 1, nx);
                    self.set_next16(x, 1, y);
                    if nx != 0 {
                        self.set_prev16(nx, 1, y);
                    }
                    self.set_width(y, bw);
                    aw -= bw;
                    let word = tape.put_fast(wx, wy);
                    self.set_word(y, word);
                    if nx == 0 {
                        wy = word;
                    } else {
                        y = py;
                        bw = self.width(y);
                        wy = self.word(y);
                    }
                } else {
                    // Equal width (aw == bw): x takes y's place on side 0, y leaves both sides.
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let py0 = self.prev16(y, 0);
                    let ny0 = self.next16(y, 0);
                    self.set_prev16(x, 0, py0);
                    self.set_next16(x, 0, ny0);
                    self.set_next16(py0, 0, x);
                    if ny0 != 0 {
                        self.set_prev16(ny0, 0, x);
                    }
                    let py1 = self.prev16(y, 1);
                    self.set_next16(py1, 1, 0);
                    self.set_width(x, aw);
                    let word = tape.put_fast(wx, wy);
                    self.set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                    } else {
                        x = px;
                        aw = self.width(x);
                        wx = self.word(x);
                    }
                    y = py1;
                    bw = self.width(y);
                    wy = self.word(y);
                }
            }
            // Flush deferred sentinel tails and surviving widths.
            self.set_prev16(0, 0, x);
            self.set_prev16(0, 1, y);
            if x != 0 {
                self.set_width(x, aw);
            }
            if y != 0 {
                self.set_width(y, bw);
            }
            self.tape = tape;
            (*remaining, *steps) = (left, taken);
        }

        /// V4: V3 + speculative lookahead prefetch of `arena[px]` / `arena[py]` BEFORE
        /// `tape.put_fast`, plus loading `aw_next, wx_next` BEFORE `tape.put_fast` so the
        /// L2 node fetch for iteration i+1 overlaps with iteration i's tape copy!
        #[inline(never)]
        pub unsafe fn eliminate_v4(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut tape = self.tape;
            let mut x = self.prev16(0, 0);
            let mut y = self.prev16(0, 1);
            let mut aw = self.width(x);
            let mut bw = self.width(y);
            let mut wx = self.word(x);
            let mut wy = self.word(y);
            while left != 0 && !tape.failed {
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    let px = self.prev16(x, 0);
                    let py = self.prev16(x, 1);
                    self.set_next16(px, 0, 0);
                    self.set_next16(py, 1, 0);
                    x = px;
                    y = py;
                    aw = self.width(x);
                    bw = self.width(y);
                    wx = self.word(x);
                    wy = self.word(y);
                    continue;
                }
                if aw < bw {
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let ny = self.next16(y, 0);
                    self.set_prev16(x, 0, y);
                    self.set_next16(x, 0, ny);
                    self.set_next16(y, 0, x);
                    if ny != 0 {
                        self.set_prev16(ny, 0, x);
                    }
                    self.set_width(x, aw);
                    bw -= aw;
                    let old_x = x;
                    // Hoist next-node loads & prefetch BEFORE tape.put_fast!
                    if ny != 0 {
                        let px2 = self.prev16(px, 0);
                        _mm_prefetch(self.a.add(px2 as usize * 4) as *const i8, _MM_HINT_T0);
                        let next_aw = self.width(px);
                        let next_wx = self.word(px);
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_x, word);
                        x = px;
                        aw = next_aw;
                        wx = next_wx;
                    } else {
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_x, word);
                        wx = word;
                    }
                } else if aw > bw {
                    let py = self.prev16(y, 1);
                    self.set_next16(py, 1, 0);
                    let nx = self.next16(x, 1);
                    self.set_prev16(y, 1, x);
                    self.set_next16(y, 1, nx);
                    self.set_next16(x, 1, y);
                    if nx != 0 {
                        self.set_prev16(nx, 1, y);
                    }
                    self.set_width(y, bw);
                    aw -= bw;
                    let old_y = y;
                    if nx != 0 {
                        let py2 = self.prev16(py, 1);
                        _mm_prefetch(self.a.add(py2 as usize * 4) as *const i8, _MM_HINT_T0);
                        let next_bw = self.width(py);
                        let next_wy = self.word(py);
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_y, word);
                        y = py;
                        bw = next_bw;
                        wy = next_wy;
                    } else {
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_y, word);
                        wy = word;
                    }
                } else {
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let py0 = self.prev16(y, 0);
                    let ny0 = self.next16(y, 0);
                    self.set_prev16(x, 0, py0);
                    self.set_next16(x, 0, ny0);
                    self.set_next16(py0, 0, x);
                    if ny0 != 0 {
                        self.set_prev16(ny0, 0, x);
                    }
                    let py1 = self.prev16(y, 1);
                    self.set_next16(py1, 1, 0);
                    self.set_width(x, aw);
                    let old_x = x;
                    let next_bw = self.width(py1);
                    let next_wy = self.word(py1);
                    if ny0 != 0 {
                        let next_aw = self.width(px);
                        let next_wx = self.word(px);
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_x, word);
                        x = px;
                        aw = next_aw;
                        wx = next_wx;
                        wy = if py1 == old_x { word } else { next_wy };
                    } else {
                        let word = tape.put_fast(wx, wy);
                        self.set_word(old_x, word);
                        wx = word;
                        wy = if py1 == old_x { word } else { next_wy };
                    }
                    y = py1;
                    bw = next_bw;
                }
            }
            self.set_prev16(0, 0, x);
            self.set_prev16(0, 1, y);
            if x != 0 {
                self.set_width(x, aw);
            }
            if y != 0 {
                self.set_width(y, bw);
            }
            self.tape = tape;
            (*remaining, *steps) = (left, taken);
        }

        /// V5: V3 + in-register 16-byte word payload cache (`u128`) for both tails `x` and `y`
        /// so strict runs do NOT reload the surviving tail's word from the L2 tape on each step.
        #[inline(never)]
        pub unsafe fn eliminate_v5(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut tape = self.tape;
            let v = tape.v;
            let load_inline = |w: u32| -> [u8; 16] {
                if w != 0 && (w >> 19) as usize <= INLINE {
                    (v.add((w & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned()
                } else {
                    [0u8; 16]
                }
            };
            let mut x = self.prev16(0, 0);
            let mut y = self.prev16(0, 1);
            let mut aw = self.width(x);
            let mut bw = self.width(y);
            let mut wx = self.word(x);
            let mut wy = self.word(y);
            let mut ux = load_inline(wx);
            let mut uy = load_inline(wy);

            while left != 0 && !tape.failed {
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    let px = self.prev16(x, 0);
                    let py = self.prev16(x, 1);
                    self.set_next16(px, 0, 0);
                    self.set_next16(py, 1, 0);
                    x = px;
                    y = py;
                    aw = self.width(x);
                    bw = self.width(y);
                    wx = self.word(x);
                    wy = self.word(y);
                    ux = load_inline(wx);
                    uy = load_inline(wy);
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
                    let p = tape.stop;
                    let next_stop = p + len;
                    if (m | n) <= INLINE && next_stop <= tape.limit {
                        tape.stop = next_stop;
                        (v.add(p) as *mut [u8; 16]).write_unaligned(ux);
                        (v.add(p + m) as *mut [u8; 16]).write_unaligned(uy);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        tape.put_slow(wx, wy)
                    }
                };
                if aw < bw {
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let ny = self.next16(y, 0);
                    self.set_prev16(x, 0, y);
                    self.set_next16(x, 0, ny);
                    self.set_next16(y, 0, x);
                    if ny != 0 {
                        self.set_prev16(ny, 0, x);
                    }
                    self.set_width(x, aw);
                    self.set_word(x, word);
                    bw -= aw;
                    if ny == 0 {
                        wx = word;
                        ux = load_inline(wx);
                    } else {
                        x = px;
                        aw = self.width(x);
                        wx = self.word(x);
                        ux = load_inline(wx);
                    }
                } else if aw > bw {
                    let py = self.prev16(y, 1);
                    self.set_next16(py, 1, 0);
                    let nx = self.next16(x, 1);
                    self.set_prev16(y, 1, x);
                    self.set_next16(y, 1, nx);
                    self.set_next16(x, 1, y);
                    if nx != 0 {
                        self.set_prev16(nx, 1, y);
                    }
                    self.set_width(y, bw);
                    self.set_word(y, word);
                    aw -= bw;
                    if nx == 0 {
                        wy = word;
                        uy = load_inline(wy);
                    } else {
                        y = py;
                        bw = self.width(y);
                        wy = self.word(y);
                        uy = load_inline(wy);
                    }
                } else {
                    let px = self.prev16(x, 0);
                    self.set_next16(px, 0, 0);
                    let py0 = self.prev16(y, 0);
                    let ny0 = self.next16(y, 0);
                    self.set_prev16(x, 0, py0);
                    self.set_next16(x, 0, ny0);
                    self.set_next16(py0, 0, x);
                    if ny0 != 0 {
                        self.set_prev16(ny0, 0, x);
                    }
                    let py1 = self.prev16(y, 1);
                    self.set_next16(py1, 1, 0);
                    self.set_width(x, aw);
                    self.set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                        ux = load_inline(wx);
                    } else {
                        x = px;
                        aw = self.width(x);
                        wx = self.word(x);
                        ux = load_inline(wx);
                    }
                    y = py1;
                    bw = self.width(y);
                    wy = self.word(y);
                    uy = load_inline(wy);
                }
            }
            self.set_prev16(0, 0, x);
            self.set_prev16(0, 1, y);
            if x != 0 {
                self.set_width(x, aw);
            }
            if y != 0 {
                self.set_width(y, bw);
            }
            self.tape = tape;
            (*remaining, *steps) = (left, taken);
        }

        /// V1a: Arm B with ONLY 16-bit link loads (`prev16`/`next16`), isolating the
        /// partial store-to-load forwarding (STLF) stall from `put_slow` outlining.
        #[inline(never)]
        pub unsafe fn eliminate_v1a(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let mut fs = b::FlatSlice {
                v: self.tape.v,
                limit: self.tape.limit,
                stop: self.tape.stop,
                failed: self.tape.failed,
            };
            while left != 0 && !fs.failed {
                let (x, y) = (self.prev16(0, 0), self.prev16(0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail16(x, 0);
                    self.pop_tail16(x, 1);
                    continue;
                }
                let word = fs.put(self.word(x), self.word(y));
                if aw <= bw {
                    self.pop_tail16(x, 0);
                    self.insert16(y, x, 0);
                    self.set_word(x, word);
                    if aw == bw {
                        self.cut16(y, 0);
                        self.pop_tail16(y, 1);
                    } else {
                        self.set_width(y, bw - w);
                    }
                } else {
                    self.pop_tail16(y, 1);
                    self.insert16(x, y, 1);
                    self.set_word(y, word);
                    self.set_width(x, aw - w);
                }
            }
            self.tape.stop = fs.stop;
            self.tape.failed = fs.failed;
            (*remaining, *steps) = (left, taken);
        }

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

        /// V6: Clean single-callsite register-hoisted `(x, y, aw, bw, wx, wy)` with
        /// 16-bit link loads, direct equal-width replacement, deferred sentinel/width
        /// stores, and by-value `put_slow_val` so `stop`/`v`/`limit` stay in registers
        /// with minimal spills.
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
                // Single inline `put` callsite (by-value cold path => zero address-taken tape)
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
    }
}

fn run_v(
    blk: &Block,
    arena: &mut Vec<u32>,
    tape: &mut Vec<u8>,
    arm: u8,
) -> (u32, usize, usize, f64) {
    arena.clear();
    arena.extend_from_slice(&blk.arena);
    tape.resize(blk.tape_len, 0);
    for (x, b) in tape[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
    let limit = blk.tape_len.saturating_sub(32).min(FLAT_SPACE);
    let mut e = v::Elim {
        a: arena.as_mut_ptr(),
        tape: v::Tape {
            v: tape.as_mut_ptr(),
            limit,
            stop: 256,
            failed: false,
        },
    };
    let (mut rem, mut steps) = (blk.n, 0usize);
    let t = Instant::now();
    unsafe {
        match arm {
            1 => e.eliminate_v1(&mut rem, &mut steps),
            2 => e.eliminate_v2(&mut rem, &mut steps),
            3 => e.eliminate_v3(&mut rem, &mut steps),
            4 => e.eliminate_v4(&mut rem, &mut steps),
            5 => e.eliminate_v5(&mut rem, &mut steps),
            6 => e.eliminate_v6(&mut rem, &mut steps),
            7 => e.eliminate_v1a(&mut rem, &mut steps),
            _ => unreachable!(),
        }
    }
    let dt = t.elapsed().as_secs_f64();
    let stop = e.tape.stop;
    assert!(!e.tape.failed);
    (rem, steps, stop, dt)
}

fn run_a(blk: &Block, arena: &mut Vec<u32>, tape: &mut Vec<u8>) -> (u32, usize, usize, f64) {
    arena.clear();
    arena.extend_from_slice(&blk.arena);
    tape.resize(blk.tape_len, 0);
    for (x, b) in tape[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
    let limit = blk.tape_len.saturating_sub(32).min(FLAT_SPACE);
    let mut e = a::Elim {
        a: &mut arena[..],
        tape: a::FlatSlice {
            v: &mut tape[..],
            limit,
            stop: 256,
            failed: false,
        },
    };
    let (mut rem, mut steps) = (blk.n, 0usize);
    let t = Instant::now();
    e.eliminate(&mut rem, &mut steps);
    let dt = t.elapsed().as_secs_f64();
    let stop = e.tape.stop;
    assert!(!e.tape.failed);
    (rem, steps, stop, dt)
}

fn run_b(
    blk: &Block,
    arena: &mut Vec<u32>,
    tape: &mut Vec<u8>,
    z: bool,
) -> (u32, usize, usize, f64) {
    run_bx(blk, arena, tape, if z { 1 } else { 0 })
}

fn run_bx(
    blk: &Block,
    arena: &mut Vec<u32>,
    tape: &mut Vec<u8>,
    arm: u8,
) -> (u32, usize, usize, f64) {
    arena.clear();
    arena.extend_from_slice(&blk.arena);
    let dummy = (arena.len() / 4) as u32;
    assert!(dummy < 65_536);
    arena.extend_from_slice(&[dummy | (dummy << 16), dummy | (dummy << 16), 0, 0]);
    tape.resize(blk.tape_len, 0);
    for (x, b) in tape[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
    let limit = blk.tape_len.saturating_sub(32).min(FLAT_SPACE);
    let mut e = b::Elim {
        a: arena.as_mut_ptr(),
        tape: b::FlatSlice {
            v: tape.as_mut_ptr(),
            limit,
            stop: 256,
            failed: false,
        },
    };
    let (mut rem, mut steps) = (blk.n, 0usize);
    let t = Instant::now();
    unsafe {
        match arm {
            1 => e.eliminate_z(&mut rem, &mut steps),
            2 => e.eliminate_l(&mut rem, &mut steps, dummy),
            3 => e.eliminate_t(&mut rem, &mut steps),
            _ => e.eliminate(&mut rem, &mut steps),
        }
    }
    let dt = t.elapsed().as_secs_f64();
    let stop = e.tape.stop;
    assert!(!e.tape.failed);
    (rem, steps, stop, dt)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let blocks = load(&args[1]);
    let rounds: usize = args.get(2).map_or(15, |s| s.parse().unwrap());
    let arms: Vec<String> = args
        .get(3)
        .map_or(
            vec!["A", "B", "V1", "V2", "V3", "V4", "V5"]
                .into_iter()
                .map(String::from)
                .collect(),
            |s| s.split(',').map(String::from).collect(),
        );
    let mut arena = Vec::new();
    let mut tape = Vec::new();
    let walk2 = |ar: &[u32]| {
        let mut v = Vec::new();
        for side in 0..2 {
            let mut id = ar[side] >> 16;
            while id != 0 {
                v.push((side, id, ar[id as usize * 4 + 2], ar[id as usize * 4 + 3]));
                id = ar[id as usize * 4 + side] >> 16;
            }
        }
        v
    };
    let mut steps_tot = 0usize;
    for (bi, blk) in blocks.iter().enumerate() {
        let (ra0, sa, stopa, _) = run_a(blk, &mut arena, &mut tape);
        let (ar_a, tp_a) = (arena.clone(), tape[..stopa].to_vec());
        let w_a = walk2(&ar_a);
        let (rb, sb, stopb, _) = run_b(blk, &mut arena, &mut tape, false);
        assert_eq!((ra0, sa, stopa), (rb, sb, stopb), "B blk {bi}");
        assert_eq!(&arena[..ar_a.len()], &ar_a[..], "B arena blk {bi}");
        assert_eq!(&tape[..stopb], &tp_a[..], "B tape blk {bi}");
        for v_arm in 1u8..=7 {
            let (rv, sv, stopv, _) = run_v(blk, &mut arena, &mut tape, v_arm);
            assert_eq!((ra0, sa, stopa), (rv, sv, stopv), "V{v_arm} steps/tape blk {bi}");
            assert_eq!(&tape[..stopv], &tp_a[..], "V{v_arm} tape bytes blk {bi}");
            assert_eq!(walk2(&arena), w_a, "V{v_arm} final lists blk {bi}");
            for id in 0..ar_a.len() / 4 {
                assert_eq!(
                    arena[id * 4 + 3],
                    ar_a[id * 4 + 3],
                    "V{v_arm} word of node {id} blk {bi}"
                );
            }
        }
        steps_tot += sa;
    }
    eprintln!(
        "exact: {} blocks, arms A/B/V1a/V1/V2/V3/V4/V5/V6 equal (steps {}, final lists, words, tape bytes)",
        blocks.len(),
        steps_tot
    );
    // timing: arms interleaved, rotated each round; whole-corpus seconds per arm per round
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    for r in 0..rounds {
        for j in 0..arms.len() {
            let k = (j + r) % arms.len();
            let mut tot = 0.0;
            for blk in &blocks {
                tot += match arms[k].as_str() {
                    "A" => run_a(blk, &mut arena, &mut tape).3,
                    "B" => run_b(blk, &mut arena, &mut tape, false).3,
                    "Z" => run_b(blk, &mut arena, &mut tape, true).3,
                    "L" => run_bx(blk, &mut arena, &mut tape, 2).3,
                    "T" => run_bx(blk, &mut arena, &mut tape, 3).3,
                    "V1a" => run_v(blk, &mut arena, &mut tape, 7).3,
                    "V1" => run_v(blk, &mut arena, &mut tape, 1).3,
                    "V2" => run_v(blk, &mut arena, &mut tape, 2).3,
                    "V3" => run_v(blk, &mut arena, &mut tape, 3).3,
                    "V4" => run_v(blk, &mut arena, &mut tape, 4).3,
                    "V5" => run_v(blk, &mut arena, &mut tape, 5).3,
                    "V6" => run_v(blk, &mut arena, &mut tape, 6).3,
                    _ => unreachable!(),
                };
            }
            times[k].push(tot);
        }
    }
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tratio_median_vs_A\tns_per_step");
    let med = |v: &Vec<f64>| {
        let mut s = v.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    };
    let ma = med(&times[0]);
    for (k, a) in arms.iter().enumerate() {
        let m = med(&times[k]);
        let mn = times[k].iter().cloned().fold(f64::MAX, f64::min);
        let mx = times[k].iter().cloned().fold(0.0, f64::max);
        println!(
            "{a}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.2}",
            m * 1e3,
            mn * 1e3,
            mx * 1e3,
            m / ma,
            m * 1e9 / steps_tot as f64
        );
    }
    // per-round paired ratios vs A (and vs B if B is arms[1])
    for (k, a) in arms.iter().enumerate().skip(1) {
        let mut r: Vec<f64> = (0..rounds).map(|i| times[k][i] / times[0][i]).collect();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "paired {a}/A: min {:.4} median {:.4} max {:.4}",
            r[0],
            r[rounds / 2],
            r[rounds - 1]
        );
    }
    if arms.len() > 1 && arms[1] == "B" {
        for (k, a) in arms.iter().enumerate().skip(2) {
            let mut r: Vec<f64> = (0..rounds).map(|i| times[k][i] / times[1][i]).collect();
            r.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "paired {a}/B: min {:.4} median {:.4} max {:.4}",
                r[0],
                r[rounds / 2],
                r[rounds - 1]
            );
        }
    }
}
