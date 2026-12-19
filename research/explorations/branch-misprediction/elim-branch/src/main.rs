//! Branch-misprediction copied-kernel screen for Open Narrow elimination (`induction`).
//!
//! Coordinates with `elimination-chain-production` (PR #3724, V6): every variant is measured
//! against BOTH verbatim safe `A` and the `V6` keeper baseline on all 233 Open Wikidata blocks.
//!
//! Arms (all exact against A on final lists, node words, steps, and tape bytes):
//!   A    verbatim safe copy of `FlatSliceElim::<Narrow>::eliminate::<false>`
//!   V6   `elimination-chain-production` keeper (register-hoisted tails/widths/words, u16 links,
//!        equal-width replacement, by-value outlined `put_slow_val`)
//!   BM1  V6 + side-symmetric `aw < bw` / `aw > bw` collapse (`side = (aw > bw) as usize`, cmov)
//!        + sentinel-store elimination (`ny != 0` / `nx != 0` / `ny0 != 0` dropped; `nl == 0` cmov)
//!   BM2  V6 + full 3-way branchless step (`aw < bw`, `aw > bw`, `aw == bw` all unified via cmov
//!        + stack dummy u16 slot for conditional `eq` pop)
//!   BM3  V6 + `aw <= bw` unified 76.3% fast path (`aw < bw` + `aw == bw` via cmov) vs `aw > bw`
//!   BM4  BM1 + single combined empty-word check `(wx == 0) | (wy == 0)` -> `wx | wy`
//!   BM5  BM2 + branchless empty-word handling inside inline `put` (`both = (wx != 0) & (wy != 0)`)
//!   BM6  BM1 + branchless empty-word handling inside inline `put`
//!
//! Usage:
//!   elim-branch DUMP [ROUNDS] [ARMS_CSV]
//!   elim-branch --census DUMP
//!   KERNEL_BENCH_COUNTER_ARM=V6 KERNEL_BENCH_COUNTER_REPS=5 elim-branch DUMP

use std::time::Instant;

const INLINE: usize = 16;
const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

struct Block {
    _nodes: u32,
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
            _nodes: nodes,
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
            let p = prev(self.a, id, side);
            set_next(self.a, p, side, 0);
            set_prev(self.a, 0, side, p);
        }
        #[inline(always)]
        fn insert(&mut self, at: u32, id: u32, side: usize) {
            let n = next(self.a, at, side);
            set_prev(self.a, id, side, at);
            set_next(self.a, id, side, n);
            set_next(self.a, at, side, id);
            set_prev(self.a, n, side, id);
        }
        #[inline(never)]
        pub fn eliminate(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 && !self.tape.failed {
                let (x, y) = (prev(self.a, 0, 0), prev(self.a, 0, 1));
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
    }
}

// ---------------- V6 + branch-misprediction variants ----------------
mod v {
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

        /// V6: exact keeper from `elimination-chain-production` (#3724).
        #[inline(never)]
        #[no_mangle]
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
                        let u =
                            (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww =
                            (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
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

        /// BM1: V6 + side-symmetric `aw < bw` / `aw > bw` collapse (`side = (aw > bw) as usize`)
        /// + sentinel-store elimination (`ny != 0` / `nx != 0` / `ny0 != 0` unconditional store to
        /// node 0's `prev`, which is overwritten at loop exit) + `cmov` for `nl == 0`.
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm1(&mut self, remaining: &mut u32, steps: &mut usize) {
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
                        let u =
                            (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww =
                            (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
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

                if aw != bw {
                    let gt = aw > bw;
                    let side = gt as usize;
                    let short = if gt { y } else { x };
                    let long = if gt { x } else { y };
                    let ps = prev16(short, side);
                    set_next16(ps, side, 0);
                    let nl = next16(long, side);
                    set_prev16(short, side, long);
                    set_next16(short, side, nl);
                    set_next16(long, side, short);
                    // When nl == 0, writes node 0's prev (restored once at loop exit).
                    set_prev16(nl, side, short);
                    set_width(short, w);
                    set_word(short, word);
                    let diff = aw.abs_diff(bw);
                    let nl_zero = nl == 0;
                    let new_short = if nl_zero { short } else { ps };
                    let new_sw = if nl_zero { w } else { width(ps) };
                    let new_sword = if nl_zero { word } else { word_of(ps) };
                    let long_word = if gt { wx } else { wy };
                    x = if gt { long } else { new_short };
                    aw = if gt { diff } else { new_sw };
                    wx = if gt { long_word } else { new_sword };
                    y = if gt { new_short } else { long };
                    bw = if gt { new_sw } else { diff };
                    wy = if gt { new_sword } else { long_word };
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
                    let py1 = prev16(y, 1);
                    set_next16(py1, 1, 0);
                    set_width(x, aw);
                    set_word(x, word);
                    let ny_zero = ny0 == 0;
                    x = if ny_zero { x } else { px };
                    aw = if ny_zero { aw } else { width(px) };
                    wx = if ny_zero { word } else { word_of(px) };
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

        /// BM2: Full 3-way branchless step (`aw < bw`, `aw > bw`, `aw == bw` all unified via cmov
        /// and a 1-u16 stack dummy slot for the conditional `eq` side-1 pop).
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm2(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let a = self.a;
            let v = self.tape.v;
            let limit = self.tape.limit;
            let mut stop = self.tape.stop;
            let mut failed = self.tape.failed;
            let mut dummy: u16 = 0;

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
                        let u =
                            (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww =
                            (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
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

                let gt = aw > bw;
                let eq = aw == bw;
                let side = gt as usize;
                let short = if gt { y } else { x };
                let long = if gt { x } else { y };
                let ps = prev16(short, side);
                set_next16(ps, side, 0);
                // On eq, side == 0 and long == y, so prev16(long, side) == prev16(y, 0).
                let pl = if eq { prev16(long, side) } else { long };
                let nl = next16(long, side);
                set_prev16(short, side, pl);
                set_next16(short, side, nl);
                set_next16(pl, side, short);
                set_prev16(nl, side, short);
                set_width(short, w);
                set_word(short, word);

                // Side-1 pop on eq (long == y, side == 0); dummy store when !eq.
                let py1 = prev16(long, 1);
                let pop_ptr = if eq {
                    (a.add(py1 as usize * 4 + 1) as *mut u16).add(1)
                } else {
                    &mut dummy as *mut u16
                };
                *pop_ptr = 0;

                let nl_zero = nl == 0;
                let new_short = if nl_zero { short } else { ps };
                let new_sw = if nl_zero { w } else { width(ps) };
                let new_sword = if nl_zero { word } else { word_of(ps) };

                let diff = aw.abs_diff(bw);
                let long_word = if gt { wx } else { wy };
                let new_long = if eq { py1 } else { long };
                let new_lw = if eq { width(py1) } else { diff };
                let new_lword = if eq { word_of(py1) } else { long_word };

                x = if gt { new_long } else { new_short };
                aw = if gt { new_lw } else { new_sw };
                wx = if gt { new_lword } else { new_sword };
                y = if gt { new_short } else { new_long };
                bw = if gt { new_sw } else { new_lw };
                wy = if gt { new_sword } else { new_lword };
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

        /// BM3: Unified `aw <= bw` fast path (76.3% of steps, merging `aw < bw` and `aw == bw`
        /// via cmov + dummy pop slot) vs `aw > bw` (23.7% of steps), plus sentinel-store elimination.
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm3(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let a = self.a;
            let v = self.tape.v;
            let limit = self.tape.limit;
            let mut stop = self.tape.stop;
            let mut failed = self.tape.failed;
            let mut dummy: u16 = 0;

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
                        let u =
                            (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww =
                            (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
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

                if aw <= bw {
                    let eq = aw == bw;
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = if eq { prev16(y, 0) } else { y };
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
                    set_width(x, aw);
                    set_word(x, word);
                    let py1 = prev16(y, 1);
                    let pop_ptr = if eq {
                        (a.add(py1 as usize * 4 + 1) as *mut u16).add(1)
                    } else {
                        &mut dummy as *mut u16
                    };
                    *pop_ptr = 0;
                    let ny_zero = ny0 == 0;
                    x = if ny_zero { x } else { px };
                    aw = if ny_zero { aw } else { width(px) };
                    wx = if ny_zero { word } else { word_of(px) };
                    let diff = bw - w;
                    y = if eq { py1 } else { y };
                    bw = if eq { width(py1) } else { diff };
                    wy = if eq { word_of(py1) } else { wy };
                } else {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    set_prev16(nx, 1, y);
                    set_width(y, bw);
                    set_word(y, word);
                    aw -= bw;
                    let nx_zero = nx == 0;
                    y = if nx_zero { y } else { py };
                    bw = if nx_zero { bw } else { width(py) };
                    wy = if nx_zero { word } else { word_of(py) };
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

        /// BM4: BM1 + single combined empty-word branch `if wx == 0 || wy == 0 { wx | wy }`.
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm4(&mut self, remaining: &mut u32, steps: &mut usize) {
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
                let word = if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let m = (wx >> 19) as usize;
                    let n = (wy >> 19) as usize;
                    let len = m + n;
                    let p = stop;
                    let next_stop = p + len;
                    if (m | n) <= INLINE && next_stop <= limit {
                        stop = next_stop;
                        let u =
                            (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                        let ww =
                            (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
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

                if aw != bw {
                    let gt = aw > bw;
                    let side = gt as usize;
                    let short = if gt { y } else { x };
                    let long = if gt { x } else { y };
                    let ps = prev16(short, side);
                    set_next16(ps, side, 0);
                    let nl = next16(long, side);
                    set_prev16(short, side, long);
                    set_next16(short, side, nl);
                    set_next16(long, side, short);
                    set_prev16(nl, side, short);
                    set_width(short, w);
                    set_word(short, word);
                    let diff = aw.abs_diff(bw);
                    let nl_zero = nl == 0;
                    let new_short = if nl_zero { short } else { ps };
                    let new_sw = if nl_zero { w } else { width(ps) };
                    let new_sword = if nl_zero { word } else { word_of(ps) };
                    let long_word = if gt { wx } else { wy };
                    x = if gt { long } else { new_short };
                    aw = if gt { diff } else { new_sw };
                    wx = if gt { long_word } else { new_sword };
                    y = if gt { new_short } else { long };
                    bw = if gt { new_sw } else { diff };
                    wy = if gt { new_sword } else { long_word };
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
                    let py1 = prev16(y, 1);
                    set_next16(py1, 1, 0);
                    set_width(x, aw);
                    set_word(x, word);
                    let ny_zero = ny0 == 0;
                    x = if ny_zero { x } else { px };
                    aw = if ny_zero { aw } else { width(px) };
                    wx = if ny_zero { word } else { word_of(px) };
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

        /// BM5: Full 3-way branchless step (BM2) + branchless empty-word handling inside inline
        /// `put` (`both = (wx != 0) & (wy != 0)`). Almost zero data-dependent branches in the loop.
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm5(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            let a = self.a;
            let v = self.tape.v;
            let limit = self.tape.limit;
            let mut stop = self.tape.stop;
            let mut failed = self.tape.failed;
            let mut dummy: u16 = 0;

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
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                let len = m + n;
                let p = stop;
                let next_stop = p + len;
                let word = if (m | n) <= INLINE && next_stop <= limit {
                    let both = (wx != 0) & (wy != 0);
                    let u = (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    let ww = (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                    (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
                    stop = if both { next_stop } else { p };
                    let joined = ((len as u32) << 19) | (p as u32);
                    if both {
                        joined
                    } else {
                        wx | wy
                    }
                } else if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let (w_slow, s_slow, f_slow) = Self::put_slow_val(v, limit, stop, wx, wy);
                    stop = s_slow;
                    failed = f_slow;
                    w_slow
                };

                let gt = aw > bw;
                let eq = aw == bw;
                let side = gt as usize;
                let short = if gt { y } else { x };
                let long = if gt { x } else { y };
                let ps = prev16(short, side);
                set_next16(ps, side, 0);
                let pl = if eq { prev16(long, side) } else { long };
                let nl = next16(long, side);
                set_prev16(short, side, pl);
                set_next16(short, side, nl);
                set_next16(pl, side, short);
                set_prev16(nl, side, short);
                set_width(short, w);
                set_word(short, word);

                let py1 = prev16(long, 1);
                let pop_ptr = if eq {
                    (a.add(py1 as usize * 4 + 1) as *mut u16).add(1)
                } else {
                    &mut dummy as *mut u16
                };
                *pop_ptr = 0;

                let nl_zero = nl == 0;
                let new_short = if nl_zero { short } else { ps };
                let new_sw = if nl_zero { w } else { width(ps) };
                let new_sword = if nl_zero { word } else { word_of(ps) };

                let diff = aw.abs_diff(bw);
                let long_word = if gt { wx } else { wy };
                let new_long = if eq { py1 } else { long };
                let new_lw = if eq { width(py1) } else { diff };
                let new_lword = if eq { word_of(py1) } else { long_word };

                x = if gt { new_long } else { new_short };
                aw = if gt { new_lw } else { new_sw };
                wx = if gt { new_lword } else { new_sword };
                y = if gt { new_short } else { new_long };
                bw = if gt { new_sw } else { new_lw };
                wy = if gt { new_sword } else { new_lword };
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

        /// BM6: BM1 + branchless empty-word handling inside inline `put`.
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm6(&mut self, remaining: &mut u32, steps: &mut usize) {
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
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                let len = m + n;
                let p = stop;
                let next_stop = p + len;
                let word = if (m | n) <= INLINE && next_stop <= limit {
                    let both = (wx != 0) & (wy != 0);
                    let u = (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    let ww = (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                    (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
                    stop = if both { next_stop } else { p };
                    let joined = ((len as u32) << 19) | (p as u32);
                    if both {
                        joined
                    } else {
                        wx | wy
                    }
                } else if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let (w_slow, s_slow, f_slow) = Self::put_slow_val(v, limit, stop, wx, wy);
                    stop = s_slow;
                    failed = f_slow;
                    w_slow
                };

                if aw != bw {
                    let gt = aw > bw;
                    let side = gt as usize;
                    let short = if gt { y } else { x };
                    let long = if gt { x } else { y };
                    let ps = prev16(short, side);
                    set_next16(ps, side, 0);
                    let nl = next16(long, side);
                    set_prev16(short, side, long);
                    set_next16(short, side, nl);
                    set_next16(long, side, short);
                    set_prev16(nl, side, short);
                    set_width(short, w);
                    set_word(short, word);
                    let diff = aw.abs_diff(bw);
                    let nl_zero = nl == 0;
                    let new_short = if nl_zero { short } else { ps };
                    let new_sw = if nl_zero { w } else { width(ps) };
                    let new_sword = if nl_zero { word } else { word_of(ps) };
                    let long_word = if gt { wx } else { wy };
                    x = if gt { long } else { new_short };
                    aw = if gt { diff } else { new_sw };
                    wx = if gt { long_word } else { new_sword };
                    y = if gt { new_short } else { long };
                    bw = if gt { new_sw } else { diff };
                    wy = if gt { new_sword } else { long_word };
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
                    let py1 = prev16(y, 1);
                    set_next16(py1, 1, 0);
                    set_width(x, aw);
                    set_word(x, word);
                    let ny_zero = ny0 == 0;
                    x = if ny_zero { x } else { px };
                    aw = if ny_zero { aw } else { width(px) };
                    wx = if ny_zero { word } else { word_of(px) };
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

        #[cold]
        #[inline(never)]
        #[target_feature(enable = "avx2")]
        unsafe fn put_slow_avx2_val(
            v: *mut u8,
            limit: usize,
            stop_in: usize,
            x: u32,
            y: u32,
        ) -> (u32, usize, bool) {
            use std::arch::x86_64::*;
            let get = |w: u32| -> (usize, usize) {
                let p = (w & FLAT_MASK) as usize;
                let n = (w >> 19) as usize;
                if n >= FLAT_ESC {
                    let big = (v.add(p - 4) as *const u32).read_unaligned();
                    (p, big as usize)
                } else {
                    (p, n)
                }
            };
            let (a, m) = get(x);
            let (b, n) = get(y);
            let len = m + n;
            let prefix = if len >= FLAT_ESC { 4 } else { 0 };
            let stop = stop_in + len + prefix;
            if stop > limit {
                return (0, stop_in, true);
            }
            let p = stop_in + prefix;
            if prefix != 0 {
                (v.add(p - 4) as *mut u32).write_unaligned(len as u32);
            }
            #[inline(always)]
            unsafe fn copy_avx2(dst: *mut u8, src: *const u8, len: usize) {
                if len <= 32 {
                    let v0 = _mm256_loadu_si256(src as *const __m256i);
                    _mm256_storeu_si256(dst as *mut __m256i, v0);
                    return;
                }
                let mut i = 0usize;
                while i + 32 < len {
                    let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
                    _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
                    i += 32;
                }
                let vt = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
                _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vt);
            }
            // Note: tape has >= 32 bytes slack past `limit` (`tape_len >= limit + 32`),
            // and `p >= stop_in > a + m, b + n` so `src` and `dst` never overlap.
            copy_avx2(v.add(p), v.add(a), m);
            copy_avx2(v.add(p + m), v.add(b), n);
            (((len.min(FLAT_ESC) as u32) << 19) | (p as u32), stop, false)
        }

        /// BM7: V6 + ONLY branchless empty-word handling in `put` (eliminates wx==0 & wy==0
        /// branches = 33.7% of V6 Bcm without touching V6's aw/bw speculation).
        #[inline(never)]
        #[no_mangle]
        pub unsafe fn eliminate_bm7(&mut self, remaining: &mut u32, steps: &mut usize) {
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
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                let len = m + n;
                let p = stop;
                let next_stop = p + len;
                let word = if (m | n) <= INLINE && next_stop <= limit {
                    let both = (wx != 0) & (wy != 0);
                    let u = (v.add((wx & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    let ww = (v.add((wy & FLAT_MASK) as usize) as *const [u8; 16]).read_unaligned();
                    (v.add(p) as *mut [u8; 16]).write_unaligned(u);
                    (v.add(p + m) as *mut [u8; 16]).write_unaligned(ww);
                    stop = if both { next_stop } else { p };
                    let joined = ((len as u32) << 19) | (p as u32);
                    if both {
                        joined
                    } else {
                        wx | wy
                    }
                } else if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let (w_slow, s_slow, f_slow) = Self::put_slow_val(v, limit, stop, wx, wy);
                    stop = s_slow;
                    failed = f_slow;
                    w_slow
                };

                if aw < bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    set_prev16(ny, 0, x);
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
                    set_prev16(nx, 1, y);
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
                    set_prev16(ny0, 0, x);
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

        /// BM8: V6 + AVX2 32B inline `put` (`(m | n) <= 32`) + inline AVX2 `put_slow_avx2_val`.
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm8(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                    if (m | n) <= 32 && next_stop <= limit {
                        stop = next_stop;
                        let u =
                            _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                        let ww =
                            _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                        _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                        _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) =
                            Self::put_slow_avx2_val(v, limit, stop, wx, wy);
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
                    set_prev16(ny, 0, x);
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
                    set_prev16(nx, 1, y);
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
                    set_prev16(ny0, 0, x);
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

        /// BM9: BM7 + BM8 (branchless empty-word + AVX2 32B inline `put` + inline AVX2 `put_slow`).
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm9(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                let len = m + n;
                let p = stop;
                let next_stop = p + len;
                let word = if (m | n) <= 32 && next_stop <= limit {
                    let both = (wx != 0) & (wy != 0);
                    let u = _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                    let ww = _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                    _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                    stop = if both { next_stop } else { p };
                    let joined = ((len as u32) << 19) | (p as u32);
                    if both {
                        joined
                    } else {
                        wx | wy
                    }
                } else if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let (w_slow, s_slow, f_slow) = Self::put_slow_avx2_val(v, limit, stop, wx, wy);
                    stop = s_slow;
                    failed = f_slow;
                    w_slow
                };

                if aw < bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    set_prev16(ny, 0, x);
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
                    set_prev16(nx, 1, y);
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
                    set_prev16(ny0, 0, x);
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

        /// BM10: BM9 + branch-frequency-ordered `aw > bw` (39.3%) -> `aw == bw` (37.0%) -> `aw < bw` (23.7%).
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm10(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                let len = m + n;
                let p = stop;
                let next_stop = p + len;
                let word = if (m | n) <= 32 && next_stop <= limit {
                    let both = (wx != 0) & (wy != 0);
                    let u = _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                    let ww = _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                    _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                    stop = if both { next_stop } else { p };
                    let joined = ((len as u32) << 19) | (p as u32);
                    if both {
                        joined
                    } else {
                        wx | wy
                    }
                } else if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let (w_slow, s_slow, f_slow) = Self::put_slow_avx2_val(v, limit, stop, wx, wy);
                    stop = s_slow;
                    failed = f_slow;
                    w_slow
                };

                if aw > bw {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    set_prev16(nx, 1, y);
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
                } else if aw == bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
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
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    set_prev16(ny, 0, x);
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

        /// BM11: BM8 + single combined empty-word branch `if (wx == 0) | (wy == 0) { wx | wy }`
        /// (tests single branch vs fully branchless empty-word on top of AVX2 32B inline `put`).
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm11(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                let word = if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let m = (wx >> 19) as usize;
                    let n = (wy >> 19) as usize;
                    let len = m + n;
                    let p = stop;
                    let next_stop = p + len;
                    if (m | n) <= 32 && next_stop <= limit {
                        stop = next_stop;
                        let u =
                            _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                        let ww =
                            _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                        _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                        _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) =
                            Self::put_slow_avx2_val(v, limit, stop, wx, wy);
                        stop = s_slow;
                        failed = f_slow;
                        w_slow
                    }
                };

                if aw > bw {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    set_prev16(nx, 1, y);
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
                } else if aw == bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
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
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    set_prev16(ny, 0, x);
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

        /// BM12: BM8 + ONLY single combined empty-word check `(wx == 0) | (wy == 0)` (V6 aw/bw order).
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm12(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                let word = if (wx == 0) | (wy == 0) {
                    wx | wy
                } else {
                    let m = (wx >> 19) as usize;
                    let n = (wy >> 19) as usize;
                    let len = m + n;
                    let p = stop;
                    let next_stop = p + len;
                    if (m | n) <= 32 && next_stop <= limit {
                        stop = next_stop;
                        let u =
                            _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                        let ww =
                            _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                        _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                        _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) =
                            Self::put_slow_avx2_val(v, limit, stop, wx, wy);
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
                    set_prev16(ny, 0, x);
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
                    set_prev16(nx, 1, y);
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
                    set_prev16(ny0, 0, x);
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

        /// BM13: BM8 + ONLY frequency-ordered `aw > bw` -> `aw == bw` -> `aw < bw` (separate wx==0/wy==0).
        #[inline(never)]
        #[no_mangle]
        #[target_feature(enable = "avx2")]
        pub unsafe fn eliminate_bm13(&mut self, remaining: &mut u32, steps: &mut usize) {
            use std::arch::x86_64::*;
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
                    if (m | n) <= 32 && next_stop <= limit {
                        stop = next_stop;
                        let u =
                            _mm256_loadu_si256(v.add((wx & FLAT_MASK) as usize) as *const __m256i);
                        let ww =
                            _mm256_loadu_si256(v.add((wy & FLAT_MASK) as usize) as *const __m256i);
                        _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                        _mm256_storeu_si256(v.add(p + m) as *mut __m256i, ww);
                        ((len as u32) << 19) | (p as u32)
                    } else {
                        let (w_slow, s_slow, f_slow) =
                            Self::put_slow_avx2_val(v, limit, stop, wx, wy);
                        stop = s_slow;
                        failed = f_slow;
                        w_slow
                    }
                };

                if aw > bw {
                    let py = prev16(y, 1);
                    set_next16(py, 1, 0);
                    let nx = next16(x, 1);
                    set_prev16(y, 1, x);
                    set_next16(y, 1, nx);
                    set_next16(x, 1, y);
                    set_prev16(nx, 1, y);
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
                } else if aw == bw {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let py0 = prev16(y, 0);
                    let ny0 = next16(y, 0);
                    set_prev16(x, 0, py0);
                    set_next16(x, 0, ny0);
                    set_next16(py0, 0, x);
                    set_prev16(ny0, 0, x);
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
                } else {
                    let px = prev16(x, 0);
                    set_next16(px, 0, 0);
                    let ny = next16(y, 0);
                    set_prev16(x, 0, y);
                    set_next16(x, 0, ny);
                    set_next16(y, 0, x);
                    set_prev16(ny, 0, x);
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

fn run_a(blk: &Block, arena: &mut Vec<u32>, tape: &mut Vec<u8>) -> (u32, usize, usize, f64) {
    arena.clear();
    arena.extend_from_slice(&blk.arena);
    tape.resize(blk.tape_len, 0);
    for (x, b) in tape[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
    let limit = blk.tape_len.saturating_sub(32).min(FLAT_SPACE);
    let mut e = a::Elim {
        a: arena,
        tape: a::FlatSlice {
            v: tape,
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

fn run_v(
    blk: &Block,
    arena: &mut Vec<u32>,
    tape: &mut Vec<u8>,
    arm: &str,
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
            "V6" => e.eliminate_v6(&mut rem, &mut steps),
            "BM1" => e.eliminate_bm1(&mut rem, &mut steps),
            "BM2" => e.eliminate_bm2(&mut rem, &mut steps),
            "BM3" => e.eliminate_bm3(&mut rem, &mut steps),
            "BM4" => e.eliminate_bm4(&mut rem, &mut steps),
            "BM5" => e.eliminate_bm5(&mut rem, &mut steps),
            "BM6" => e.eliminate_bm6(&mut rem, &mut steps),
            "BM7" => e.eliminate_bm7(&mut rem, &mut steps),
            "BM8" => e.eliminate_bm8(&mut rem, &mut steps),
            "BM9" => e.eliminate_bm9(&mut rem, &mut steps),
            "BM10" => e.eliminate_bm10(&mut rem, &mut steps),
            "BM11" => e.eliminate_bm11(&mut rem, &mut steps),
            "BM12" => e.eliminate_bm12(&mut rem, &mut steps),
            "BM13" => e.eliminate_bm13(&mut rem, &mut steps),
            other => panic!("unknown arm {other}"),
        }
    }
    let dt = t.elapsed().as_secs_f64();
    let stop = e.tape.stop;
    assert!(!e.tape.failed);
    (rem, steps, stop, dt)
}

fn run_census(blocks: &[Block]) {
    let mut tot_steps = 0u64;
    let mut eq_xy = 0u64;
    let mut wx0 = 0u64;
    let mut wy0 = 0u64;
    let mut put_slow = 0u64;
    let mut put_inline = 0u64;
    let mut lt = 0u64;
    let mut gt = 0u64;
    let mut eq = 0u64;
    let mut ny_zero = 0u64;
    let mut nx_zero = 0u64;
    let mut ny0_zero = 0u64;
    let mut transitions = [[0u64; 3]; 3]; // prev_kind -> cur_kind (0:lt, 1:gt, 2:eq)

    let mut arena = Vec::new();
    let mut tape = Vec::new();
    for blk in blocks {
        arena.clear();
        arena.extend_from_slice(&blk.arena);
        tape.resize(blk.tape_len, 0);
        for (x, b) in tape[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        let limit = blk.tape_len.saturating_sub(32).min(FLAT_SPACE);
        let mut fs = a::FlatSlice {
            v: &mut tape,
            limit,
            stop: 256,
            failed: false,
        };
        let mut left = blk.n;
        let mut prev_k: Option<usize> = None;
        while left != 0 && !fs.failed {
            let x = arena[0] & 0xFFFF;
            let y = arena[1] & 0xFFFF;
            let aw = arena[x as usize * 4 + 2];
            let bw = arena[y as usize * 4 + 2];
            let w = aw.min(bw);
            left -= w;
            tot_steps += 1;
            if x == y {
                eq_xy += 1;
                let px = arena[x as usize * 4] & 0xFFFF;
                let py = arena[x as usize * 4 + 1] & 0xFFFF;
                arena[px as usize * 4] &= 0xFFFF;
                arena[0] = (arena[0] & 0xFFFF_0000) | px;
                arena[py as usize * 4 + 1] &= 0xFFFF;
                arena[1] = (arena[1] & 0xFFFF_0000) | py;
                continue;
            }
            let wx = arena[x as usize * 4 + 3];
            let wy = arena[y as usize * 4 + 3];
            if wx == 0 {
                wx0 += 1;
            } else if wy == 0 {
                wy0 += 1;
            } else {
                let m = (wx >> 19) as usize;
                let n = (wy >> 19) as usize;
                if (m | n) <= INLINE && fs.stop + m + n <= fs.limit {
                    put_inline += 1;
                } else {
                    put_slow += 1;
                }
            }
            let word = fs.put(wx, wy);
            let k = if aw < bw {
                lt += 1;
                let ny = arena[y as usize * 4] >> 16;
                if ny == 0 {
                    ny_zero += 1;
                }
                0
            } else if aw > bw {
                gt += 1;
                let nx = arena[x as usize * 4 + 1] >> 16;
                if nx == 0 {
                    nx_zero += 1;
                }
                1
            } else {
                eq += 1;
                let ny0 = arena[y as usize * 4] >> 16;
                if ny0 == 0 {
                    ny0_zero += 1;
                }
                2
            };
            if let Some(pk) = prev_k {
                transitions[pk][k] += 1;
            }
            prev_k = Some(k);
            // Apply step via exact safe logic
            let set_prev = |ar: &mut [u32], id: u32, side: usize, to: u32| {
                let ww = &mut ar[id as usize * 4 + side];
                *ww = (*ww & 0xFFFF_0000) | to;
            };
            let set_next = |ar: &mut [u32], id: u32, side: usize, to: u32| {
                let ww = &mut ar[id as usize * 4 + side];
                *ww = (*ww & 0xFFFF) | (to << 16);
            };
            if aw <= bw {
                let px = arena[x as usize * 4] & 0xFFFF;
                set_next(&mut arena, px, 0, 0);
                set_prev(&mut arena, 0, 0, px);
                let ny = arena[y as usize * 4] >> 16;
                set_prev(&mut arena, x, 0, y);
                set_next(&mut arena, x, 0, ny);
                set_next(&mut arena, y, 0, x);
                set_prev(&mut arena, ny, 0, x);
                arena[x as usize * 4 + 3] = word;
                if aw == bw {
                    let py0 = arena[y as usize * 4] & 0xFFFF;
                    let ny0 = arena[y as usize * 4] >> 16;
                    set_next(&mut arena, py0, 0, ny0);
                    set_prev(&mut arena, ny0, 0, py0);
                    let py1 = arena[y as usize * 4 + 1] & 0xFFFF;
                    set_next(&mut arena, py1, 1, 0);
                    set_prev(&mut arena, 0, 1, py1);
                } else {
                    arena[y as usize * 4 + 2] = bw - w;
                }
            } else {
                let py = arena[y as usize * 4 + 1] & 0xFFFF;
                set_next(&mut arena, py, 1, 0);
                set_prev(&mut arena, 0, 1, py);
                let nx = arena[x as usize * 4 + 1] >> 16;
                set_prev(&mut arena, y, 1, x);
                set_next(&mut arena, y, 1, nx);
                set_next(&mut arena, x, 1, y);
                set_prev(&mut arena, nx, 1, y);
                arena[y as usize * 4 + 3] = word;
                arena[x as usize * 4 + 2] = aw - w;
            }
        }
    }
    let non_xy = tot_steps - eq_xy;
    println!("=== Induction Branch Census (233 Open Wikidata blocks) ===");
    println!("total_steps:  {tot_steps}");
    println!(
        "x == y:       {eq_xy} ({:.2}%)",
        100.0 * eq_xy as f64 / tot_steps as f64
    );
    println!(
        "wx == 0:      {wx0} ({:.2}% of non-xy)",
        100.0 * wx0 as f64 / non_xy as f64
    );
    println!(
        "wy == 0:      {wy0} ({:.2}% of non-xy)",
        100.0 * wy0 as f64 / non_xy as f64
    );
    println!(
        "put_inline:   {put_inline} ({:.2}% of non-xy)",
        100.0 * put_inline as f64 / non_xy as f64
    );
    println!(
        "put_slow:     {put_slow} ({:.2}% of non-xy)",
        100.0 * put_slow as f64 / non_xy as f64
    );
    println!(
        "aw < bw:      {lt} ({:.2}%), ny==0: {ny_zero} ({:.2}%)",
        100.0 * lt as f64 / non_xy as f64,
        100.0 * ny_zero as f64 / lt.max(1) as f64
    );
    println!(
        "aw > bw:      {gt} ({:.2}%), nx==0: {nx_zero} ({:.2}%)",
        100.0 * gt as f64 / non_xy as f64,
        100.0 * nx_zero as f64 / gt.max(1) as f64
    );
    println!(
        "aw == bw:     {eq} ({:.2}%), ny0==0: {ny0_zero} ({:.2}%)",
        100.0 * eq as f64 / non_xy as f64,
        100.0 * ny0_zero as f64 / eq.max(1) as f64
    );
    println!("transitions (row=prev, col=cur: lt, gt, eq):");
    let names = ["lt", "gt", "eq"];
    for i in 0..3 {
        let s = (transitions[i][0] + transitions[i][1] + transitions[i][2]).max(1) as f64;
        println!(
            "  {} -> lt:{:.1}% gt:{:.1}% eq:{:.1}%",
            names[i],
            100.0 * transitions[i][0] as f64 / s,
            100.0 * transitions[i][1] as f64 / s,
            100.0 * transitions[i][2] as f64 / s
        );
    }
}

struct KbPerfCtl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}
impl KbPerfCtl {
    fn open() -> Self {
        if let (Ok(ctl_p), Ok(ack_p)) = (
            std::env::var("KERNEL_BENCH_PERF_CTL"),
            std::env::var("KERNEL_BENCH_PERF_ACK"),
        ) {
            let ctl = std::fs::OpenOptions::new()
                .write(true)
                .open(&ctl_p)
                .expect("open perf ctl fifo");
            let ack =
                std::io::BufReader::new(std::fs::File::open(&ack_p).expect("open perf ack fifo"));
            Self {
                ctl: Some(ctl),
                ack: Some(ack),
            }
        } else {
            Self {
                ctl: None,
                ack: None,
            }
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        use std::io::{BufRead, Write};
        if let (Some(ctl), Some(ack)) = (&mut self.ctl, &mut self.ack) {
            ctl.write_all(cmd).expect("write perf ctl");
            ctl.flush().expect("flush perf ctl");
            let mut line = String::new();
            let _ = ack.read_line(&mut line);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--census") {
        let blocks = load(&args[2]);
        run_census(&blocks);
        return;
    }
    let blocks = load(&args[1]);
    if let Ok(only_arm) = std::env::var("KERNEL_BENCH_COUNTER_ARM") {
        let inner_reps: usize = std::env::var("KERNEL_BENCH_COUNTER_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        let mut pctl = KbPerfCtl::open();
        let mut arena = Vec::new();
        let mut tape = Vec::new();
        let mut run_one = |blk: &Block| -> usize {
            if only_arm == "A" {
                run_a(blk, &mut arena, &mut tape).1
            } else {
                run_v(blk, &mut arena, &mut tape, &only_arm).1
            }
        };
        let mut acc = 0usize;
        for blk in &blocks {
            acc += run_one(blk);
        }
        std::hint::black_box(acc);
        pctl.send(b"enable\n");
        let mut tot = 0usize;
        for _ in 0..inner_reps {
            for blk in &blocks {
                tot += run_one(blk);
            }
        }
        pctl.send(b"disable\n");
        std::hint::black_box(tot);
        return;
    }

    let rounds: usize = args.get(2).map_or(15, |s| s.parse().unwrap());
    let arms: Vec<String> = args.get(3).map_or(
        vec![
            "A", "V6", "BM1", "BM2", "BM3", "BM4", "BM5", "BM6", "BM7", "BM8", "BM9", "BM10",
            "BM11", "BM12", "BM13",
        ]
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
    let check_arms = [
        "V6", "BM1", "BM2", "BM3", "BM4", "BM5", "BM6", "BM7", "BM8", "BM9", "BM10", "BM11",
        "BM12", "BM13",
    ];
    for (bi, blk) in blocks.iter().enumerate() {
        let (ra0, sa, stopa, _) = run_a(blk, &mut arena, &mut tape);
        let (ar_a, tp_a) = (arena.clone(), tape[..stopa].to_vec());
        let w_a = walk2(&ar_a);
        for arm in check_arms {
            let (rv, sv, stopv, _) = run_v(blk, &mut arena, &mut tape, arm);
            assert_eq!(
                (ra0, sa, stopa),
                (rv, sv, stopv),
                "{arm} steps/tape blk {bi}"
            );
            assert_eq!(&tape[..stopv], &tp_a[..], "{arm} tape bytes blk {bi}");
            assert_eq!(walk2(&arena), w_a, "{arm} final lists blk {bi}");
            for id in 0..ar_a.len() / 4 {
                assert_eq!(
                    arena[id * 4 + 3],
                    ar_a[id * 4 + 3],
                    "{arm} word of node {id} blk {bi}"
                );
            }
        }
        steps_tot += sa;
    }
    eprintln!(
        "exact: {} blocks, arms A/V6/BM1..BM11 equal (steps {}, final lists, words, tape bytes)",
        blocks.len(),
        steps_tot
    );

    let mut times: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    for r in 0..rounds {
        for j in 0..arms.len() {
            let k = (j + r) % arms.len();
            let mut tot = 0.0;
            for blk in &blocks {
                tot += if arms[k] == "A" {
                    run_a(blk, &mut arena, &mut tape).3
                } else {
                    run_v(blk, &mut arena, &mut tape, &arms[k]).3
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
    let base_name = &arms[0];
    for (k, a) in arms.iter().enumerate().skip(1) {
        let mut r: Vec<f64> = (0..rounds).map(|i| times[k][i] / times[0][i]).collect();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "paired {a}/{base_name}: min {:.4} median {:.4} max {:.4}",
            r[0],
            r[rounds / 2],
            r[rounds - 1]
        );
    }
    if arms.len() > 1 && arms[1] == "V6" {
        for (k, a) in arms.iter().enumerate().skip(2) {
            let mut r: Vec<f64> = (0..rounds).map(|i| times[k][i] / times[1][i]).collect();
            r.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "paired {a}/V6: min {:.4} median {:.4} max {:.4}",
                r[0],
                r[rounds / 2],
                r[rounds - 1]
            );
        }
    }
}
