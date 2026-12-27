//! usage: seams PART [SEED]    (built with `--features guards`)
//! The kernel at the borders of its arrays. The block's symbols, the places of symbol 256 and the records each end against a page that nobody
//! may touch, and 4 KiB of a known byte stand between the arrays of `State` and `Batch`, where no other tool sees a store that goes too far: they
//! are looked at after every block. The shipped front is the judge of the output, as in `made`. Each block is taken twice, the second time with
//! a new buffer for the records.
//!
//! 0: a run of 0 to 23 run symbols from every place about a chunk's border, and every kind of end after it
//! 1: literals one either side of the borders of windows and batches; runs over 127 rows on whole windows and at their ends
//! 2: a long run on every literal up to the bound: the most records there can be
//! 3: symbol 256 at every place of 32 and about the ends of chunks, runs of 0 to 22 after it, plain 255s beside it
//! 4: anything at all: bytes, places, lists, alphabet sizes, bounds
use cfe_windows::{front, Rnd};
use mibz2::cfe::{block, Records};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

extern "C" {
    fn mmap(a: *mut u8, n: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, p: i32) -> i32;
    fn madvise(a: *mut u8, n: usize, p: i32) -> i32;
}

/// While it is on, every allocation has pages of its own, ends where they end (but for its alignment) and is followed by one that is not mapped
/// for use; none is given twice.
struct Paged;
const SPACE: usize = 1 << 41;
static BASE: AtomicUsize = AtomicUsize::new(0);
static NEXT: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
// SAFETY: a layout's pages are taken from the reserved space once, are readable and writable from here to `dealloc`, and hold the layout; what
// did not come from there goes to the system's allocator, which it came from
unsafe impl GlobalAlloc for Paged {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !ON.load(Relaxed) || l.size() < 16 || l.align() > 4096 {
            return System.alloc(l);
        }
        let n = l.size().next_multiple_of(4096);
        let at = NEXT.fetch_add(n + 4096, Relaxed);
        if at + n + 4096 > SPACE {
            return std::ptr::null_mut();
        }
        let p = (BASE.load(Relaxed) + at) as *mut u8;
        if mprotect(p, n, 3) != 0 {
            return std::ptr::null_mut();
        }
        p.add((n - l.size()) & !(l.align() - 1))
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let (b, a) = (BASE.load(Relaxed), p as usize);
        if b != 0 && (b..b + SPACE).contains(&a) {
            let q = (a & !4095) as *mut u8;
            madvise(q, l.size().next_multiple_of(4096), 4);
            mprotect(q, l.size().next_multiple_of(4096), 0);
        } else {
            System.dealloc(p, l)
        }
    }
}
#[global_allocator]
static A: Paged = Paged;

#[derive(Default)]
struct Test {
    shipped: Records,
    kernel: front::Front,
    r: Option<Rnd>,
    blocks: u64,
    same: u64,
    refused: u64,
    left: u64,
}

/// A block in the making
#[derive(Default)]
struct Made {
    v: Vec<u8>,
    w: Vec<u32>,
}
impl Made {
    fn literal(&mut self, rank: usize) {
        if rank == 255 {
            self.w.push(self.v.len() as u32);
        }
        self.v.push((rank + 1).min(255) as u8);
    }
    fn rows(&self) -> usize {
        rows(&self.v)
    }
}
fn rows(v: &[u8]) -> usize {
    let (mut n, mut k) = (0, 0u32);
    for &s in v {
        if s < 2 {
            n += (1 + usize::from(s)) << k.min(40);
            k += 1;
        } else {
            n += 1;
            k = 0;
        }
    }
    n
}

impl Test {
    fn n(&mut self, n: usize) -> usize {
        self.r.as_mut().unwrap().n(n)
    }
    fn list(&mut self) -> [u8; 256] {
        let mut s: [u8; 256] = std::array::from_fn(|x| x as u8);
        for i in 0..255 {
            s.swap(i, i + self.n(256 - i));
        }
        s
    }
    /// A rank where the kernel's arithmetic turns
    fn edge(&mut self, bytes: usize) -> usize {
        let l = bytes - 1;
        let e = [1, 2, 31, 32, 33, 62, 63, 64, 65, 127, 128, 129, 190, 191, 192, 193, l, l.max(2) - 1, l.saturating_sub(63), l.saturating_sub(64), l.saturating_sub(65)];
        e[self.n(e.len())].clamp(1, l)
    }
    fn digits(&mut self, m: &mut Made, k: usize) {
        for _ in 0..k {
            let d = self.n(2) as u8;
            m.v.push(d);
        }
    }
    /// Both fronts on one block; `sound`: the kernel has to take it
    fn go(&mut self, m: &Made, seq: &[u8; 256], eob: u16, max_len: usize, sound: bool, what: &dyn Fn() -> String) {
        self.blocks += 1;
        let want = self.shipped.front(&block(m.v.clone(), m.w.clone(), *seq, eob, max_len));
        ON.store(true, Relaxed);
        // (as long as what they hold, so that they end at the page's end)
        let (v, w) = (m.v.as_slice().to_vec(), m.w.as_slice().to_vec());
        for again in [false, true] {
            if again {
                self.kernel.runs = Vec::new();
            }
            self.kernel.arm();
            let got = self.kernel.front(&front::Block { syms: &v, pos256: &w, seq, eob, max_len });
            let broken = self.kernel.broken();
            assert!(broken.is_empty(), "{}: stored past an array, into {broken:?}", what());
            match (&want, got) {
                (Ok(n), Some(k)) => {
                    let (runs, counts, _, len, _) = self.shipped.left();
                    assert!(*n == k && len == k, "{}: length {n} {k}", what());
                    assert!(runs == &self.kernel.runs[..], "{}: records, the first at {:?}", what(), runs.iter().zip(&self.kernel.runs).position(|(a, b)| a != b));
                    assert!(counts == &self.kernel.counts, "{}: rows of a byte", what());
                    self.same += 1;
                }
                (Err(e), Some(_)) => panic!("{}: taken where the shipped front says {e}", what()),
                (Ok(_), None) => {
                    assert!(!sound, "{}: a sound block was left", what());
                    self.left += 1;
                }
                (Err(_), None) => self.refused += 1,
            }
        }
        ON.store(false, Relaxed);
    }

    fn chunk_borders(&mut self) {
        for start in 2048 - 26..2048 + 3 {
            for k in 0..=23usize {
                for kind in 0..3 {
                    for after in [0usize, 1, 2, 63, 64, 71, 72, 73, 94, 95, 96, 97, 98, 126, 127, 128, 129, 159, 160, 161, 2047, 2048, 2049] {
                        let bytes = [2, 16, 17, 190, 192, 193, 208, 256][self.n(8)];
                        let (seq, mut m) = (self.list(), Made::default());
                        (0..start).for_each(|_| m.literal(self.edge(bytes)));
                        match kind {
                            2 => self.digits(&mut m, k),
                            d => m.v.extend(std::iter::repeat(d).take(k)),
                        }
                        (0..after).for_each(|_| m.literal(self.edge(bytes)));
                        let n = m.rows();
                        for max in [4 << 20, n, n - 1] {
                            self.go(&m, &seq, bytes as u16 + 1, max, k <= 21 && max >= n && max <= 4 << 20, &|| format!("start {start}, {k} of kind {kind}, {after} after, {bytes} bytes, bound {max}"));
                        }
                    }
                }
            }
        }
    }

    fn window_borders(&mut self) {
        let about = |x: usize| [x - 1, x, x + 1];
        let counts = [1usize, 2].into_iter().chain([64, 128, 1792, 1856, 1920, 1984, 2048, 2112, 4096, 6144, 14336, 16384].into_iter().flat_map(about)).chain([18433]);
        for lits in counts {
            for how in 0..12 {
                for bytes in [2usize, 3, 65, 129, 161, 192, 193, 209, 255, 256] {
                    let (seq, mut m) = (self.list(), Made::default());
                    if self.n(3) == 0 {
                        let k = self.n(9);
                        self.digits(&mut m, k);
                    }
                    let one = 1 + self.n(bytes - 1);
                    for i in 0..lits {
                        let rank = match how % 4 {
                            0 => self.edge(bytes),
                            1 => one,
                            2 => 1 + self.n(bytes - 1),
                            _ => 1 + self.n(2).min(bytes - 2),
                        };
                        m.literal(rank);
                        let long = match how / 2 {
                            0 => i % 2048 < 64,
                            1 => i % 64 == 63 || i % 64 == 0,
                            2 => i % 2048 == 2047 || i % 2048 == 0 || i + 1 == lits,
                            3 => (1728..1920).contains(&(i % 2048)),
                            4 => i / 64 == (lits - 1) / 64,
                            _ => self.n(20) == 0,
                        };
                        let k = if long { 6 + self.n(3) } else { [0, 0, 1, 2, 5][self.n(5)] };
                        self.digits(&mut m, k);
                    }
                    let n = m.rows();
                    for max in [4 << 20, n, n - 1] {
                        self.go(&m, &seq, bytes as u16 + 1, max, max >= n && n <= 4 << 20, &|| format!("{lits} literals, how {how}, {bytes} bytes, {n} rows, bound {max}"));
                    }
                }
            }
        }
    }

    fn many_records(&mut self) {
        for c in 0..400 {
            let bytes = [2usize, 40, 192, 193, 256][c % 5];
            let (seq, mut m) = (self.list(), Made::default());
            let k = [7, 7, 8, 12, 21][self.n(5)];
            let cap = [900_000usize, 100_000, 4 << 20][self.n(3)];
            let open = self.n(22);
            self.digits(&mut m, open);
            let mut n = m.rows();
            if n > cap {
                m.v.clear();
                n = 0;
            }
            loop {
                let mut run = Made::default();
                if c % 2 == 0 { run.v = vec![0; k] } else { self.digits(&mut run, k) }
                if n + run.rows() + 1 > cap {
                    break;
                }
                n += run.rows() + 1;
                m.literal(self.edge(bytes));
                m.v.extend(run.v);
            }
            // filled up to the bound with literals
            while n < cap && m.v.len() < 900_000 && self.n(5000) != 0 {
                m.literal(1 + self.n(bytes - 1));
                n += 1;
            }
            for max in [n, cap, n - 1] {
                self.go(&m, &seq, bytes as u16 + 1, max, max >= n, &|| format!("case {c}: runs of {k}, {n} rows, bound {max}"));
            }
        }
    }

    fn symbol_256(&mut self) {
        for at in (0..70).chain(1950..2060).chain(4090..4100) {
            for k in 0..=22 {
                for tail in [0usize, 1, 40, 97, 2200] {
                    let (seq, mut m) = (self.list(), Made::default());
                    (0..at).for_each(|_| m.literal([254, 254, 1, 255, 63][self.n(5)]));
                    m.literal(255);
                    self.digits(&mut m, k);
                    (0..tail).for_each(|_| m.literal([254, 255, 255, 200, 64][self.n(5)]));
                    self.go(&m, &seq, 257, 4 << 20, k <= 21, &|| format!("symbol 256 at {at}, a run of {k}, {tail} after"));
                }
            }
        }
    }

    fn anything(&mut self) {
        for c in 0..20_000 {
            let seq: [u8; 256] = std::array::from_fn(|_| self.n(256) as u8);
            let n = [self.n(300), 2048 - 3 + self.n(6), 2208 - 3 + self.n(6), 4096 + self.n(200), self.n(9000), 16384 + self.n(3)][self.n(6)];
            // (5: one symbol throughout, most often past a small alphabet)
            let (mode, one) = (self.n(6), self.n(256) as u8);
            let v: Vec<u8> = (0..n)
                .map(|_| match mode {
                    0 => self.n(256) as u8,
                    1 => 255,
                    2 => 2 + self.n(254) as u8,
                    3 => [254, 255, 2, 65, 64, 66][self.n(6)],
                    5 if self.n(400) != 0 => one,
                    _ if self.n(3) == 0 => self.n(2) as u8,
                    _ => self.n(256) as u8,
                })
                .collect();
            let places = self.n(20);
            let mut w: Vec<u32> = (0..places).map(|_| self.n(n + 5) as u32).collect();
            if self.n(2) == 0 {
                w.sort_unstable();
                w.dedup();
            }
            if self.n(2) == 0 {
                w = (0..n).filter(|&i| v[i] == 255).map(|i| i as u32).collect();
            }
            let (eob, max) = (if self.n(2) == 0 { self.n(400) } else { self.n(140) } as u16, [1 + self.n(20_000), 900_000, 0, 4 << 20][self.n(4)]);
            self.go(&Made { v, w }, &seq, eob, max, false, &|| format!("case {c}: mode {mode}, end of block {eob}, {n} symbols, bound {max}"));
        }
    }
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (part, seed) = (a[0], a.get(1).copied().unwrap_or(1));
    // SAFETY: a new private mapping, reserved only, that nothing else uses
    let base = unsafe { mmap(std::ptr::null_mut(), SPACE, 0, 0x4022, -1, 0) };
    assert!(base as isize != -1, "no address space");
    BASE.store(base as usize, Relaxed);
    let mut t = Test { r: Some(Rnd(0x1234_5678_9abc_def1 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15))), ..Default::default() };
    match part {
        0 => t.chunk_borders(),
        1 => t.window_borders(),
        2 => t.many_records(),
        3 => t.symbol_256(),
        4 => t.anything(),
        _ => panic!("parts are 0 to 4"),
    }
    println!("part {part}, seed {seed}: {} blocks, each twice: {} the same, {} refused by both, {} left to the shipped front; no guard touched", t.blocks, t.same, t.refused, t.left);
}
