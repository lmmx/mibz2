//! usage: seams SECTION [N] : length sets aimed at the builder's borders, against the shipped builder.
//!
//! small: every set of three symbols, and of four; flat: every alphabet at every single length, and one odd symbol among them;
//! odd: the end symbol and 256 at every pair of lengths; counts, cells, exact (N sets each): counts beside powers of two, about 1,024
//! cells, and sets that take every pattern exactly or one more or less; over: about the first length that has too few patterns;
//! range: lengths that are none.
//!
//! What `parts` writes goes to allocations of just the size that `Parts` asks for, full of a value that changes from build to build. A
//! `Lean` table is judged by decoding every pattern with the documented formula, and not by its layout.
use cfe_tables::fast::{Made, Maker, Parts};
use cfe_tables::sets::{cells, kraft, Rng};
use cfe_tables::{Lean, Lens, Tab, Wide, BLOCK, ROOT, SPARE};
use mibz2::cfe::Table;

struct Seams {
    shipped: Table,
    maker: Maker,
    root: Vec<u32>,
    sub: Vec<u16>,
    lens: Vec<u8>,
    limit: Vec<i32>,
    base: Vec<i32>,
    perm: Vec<u16>,
    lean: Box<Tab<Lean>>,
    buf: Box<Lens>,
    builds: u64,
    over: u64,
    full: u64,
    exactly_full: u64,
    /// patterns decoded from `Lean`: literals in the root, no code, the end, 256, long codes
    kinds: [u64; 5],
    stale: u8,
}

const FLAGS: [(bool, bool); 4] = [(true, true), (true, false), (false, false), (false, true)];

impl Seams {
    fn new() -> Seams {
        Seams {
            shipped: Table::default(),
            maker: Maker::new().unwrap(),
            root: vec![0; ROOT + BLOCK],
            sub: vec![0; 1024 + SPARE],
            lens: vec![0; 256],
            limit: vec![0; 24],
            base: vec![0; 24],
            perm: vec![0; 272],
            lean: Default::default(),
            buf: Default::default(),
            builds: 0,
            over: 0,
            full: 0,
            exactly_full: 0,
            kinds: [0; 5],
            stale: 0x5a,
        }
    }

    fn wide(&mut self, n: usize, pairs: bool, triples: bool) -> Option<Made> {
        // (`perm` has room for the alphabet rounded up to 16, and no more)
        self.perm = vec![u16::from(self.stale) * 0x101; n.next_multiple_of(16)];
        let p = Parts { root: self.root.as_mut_ptr(), sub: self.sub.as_mut_ptr(), lens: self.lens.as_mut_ptr(), limit: self.limit.as_mut_ptr(), base: self.base.as_mut_ptr(), perm: self.perm.as_mut_ptr() };
        // SAFETY: the sizes above are those that `Parts` asks for
        unsafe { self.maker.parts::<Wide>(p, &self.buf, n, pairs, triples) }
    }

    fn one(&mut self, l: &[u8], pairs: bool, triples: bool) {
        let n = l.len();
        self.stale = self.stale.wrapping_mul(5).wrapping_add(0x3b);
        let x = u32::from(self.stale) * 0x0101_0101;
        self.buf.0.fill(self.stale);
        self.buf.0[..n].copy_from_slice(l);
        self.root.fill(x);
        self.sub.fill(x as u16);
        self.lens.fill(self.stale);
        self.limit.fill(x as i32);
        self.base.fill(x as i32);
        let say = |w: &str| -> ! { panic!("{w}: pairs {pairs} triples {triples} lengths {l:?}") };
        self.shipped.build(l, pairs, triples);
        let Some(made) = self.wide(n, pairs, triples) else { say("refused") };
        self.builds += 1;
        let want = cells(l);
        self.over += u64::from(kraft(l) > 1 << 20);
        self.full += u64::from(want > 1024);
        self.exactly_full += u64::from(want == 1024);
        let used = made.cells as usize;
        if used > 1024 || want <= 1024 && used != want {
            say("cells");
        }
        let s = &self.shipped;
        if self.root[..ROOT] != *s.root() {
            let i = (0..ROOT).find(|&i| self.root[i] != s.root()[i]).unwrap();
            say(&format!("root {i}: {:x} shipped {:x}", self.root[i], s.root()[i]));
        }
        if self.sub[..used] != s.sub()[..used] {
            say("second level");
        }
        if self.limit[..23] != *s.limit() || self.base[..23] != *s.base() || self.perm[..n] != s.perm()[..n] {
            say("limits, bases or order");
        }
        let k = n.min(256);
        if self.lens[..k] != l[..k] || self.lens[k..].iter().any(|&x| x != 0) || made.min != u32::from(*l.iter().min().unwrap()) {
            say("lengths");
        }
        self.decoded(l, pairs, triples);
        if !(self.maker.sound() && self.lean.sound()) {
            say("a write between the fields");
        }
    }

    /// `Lean` by decoding
    fn decoded(&mut self, l: &[u8], pairs: bool, triples: bool) {
        let say = |w: String| -> ! { panic!("{w}: pairs {pairs} triples {triples} lengths {l:?}") };
        self.maker.build(&mut self.lean, &self.buf, l.len(), pairs, triples);
        let (s, t) = (&self.shipped, &*self.lean);
        // SAFETY: the table's own bytes; it has no padding but behind `min`, which no entry leads to
        let half = |i: usize| -> u16 {
            assert!(i < std::mem::offset_of!(Tab<Lean>, lens) / 2);
            unsafe { (&raw const *t).cast::<u16>().add(i).read() }
        };
        let end = l.len() as u32 - 1;
        for w in 0..ROOT {
            let (e, f) = (s.root()[w], t.root[w]);
            if e >> 30 != 0 {
                let c = e >> 30;
                let y = (0..c).fold(e & 15 | c << 6, |y, k| y | (e >> (6 + 8 * k) & 255) << (8 + 8 * k));
                if y != f {
                    say(format!("lean root {w}: {f:x} not {y:x}"));
                }
                self.kinds[0] += 1;
                continue;
            }
            if f & 255 != 0 {
                say(format!("lean root {w}: {f:x} is not exceptional"));
            }
            let (d, at) = if e >> 27 == 1 { (e >> 16 & 15, (e & 0xffff) as usize) } else { (1, 0) };
            for c in 0..1usize << d {
                for noise in [0, u64::MAX] {
                    let below = 54 - d;
                    let bits = (w as u64) << 54 | (c as u64) << below | noise & ((1 << below) - 1);
                    let cell = u32::from(half((f >> 16) as usize + ((bits << 10) >> (f >> 8 & 63)) as usize));
                    // bits used and symbol
                    let want = match e {
                        _ if e >> 27 == 1 => match s.sub()[at + c] {
                            0xffff => None,
                            k => Some((u32::from(k & 63), u32::from(k >> 6))),
                        },
                        _ if e >> 29 == 1 => Some((e & 63, end)),
                        _ if e >> 26 == 1 => Some((e & 63, 256)),
                        _ => None,
                    };
                    let got = match cell {
                        0 => None,
                        _ if cell & 64 != 0 => Some((cell & 63, cell >> 8)),
                        _ if cell >> 8 == 1 => Some((cell & 63, end)),
                        _ if cell >> 8 == 2 => Some((cell & 63, 256)),
                        _ => say(format!("lean cell {cell:x}")),
                    };
                    if got != want || cell & 64 != 0 && cell >> 8 == end {
                        say(format!("lean root {w}, then {c}: {got:?} not {want:?}"));
                    }
                    self.kinds[want.map_or(1, |x| if x.1 == end { 2 } else if x.1 == 256 { 3 } else { 4 })] += 1;
                }
            }
        }
    }

    fn all(&mut self, l: &[u8]) {
        FLAGS.iter().for_each(|&(p, t)| self.one(l, p, t));
    }
}

/// `n[l]` symbols of `l` bits, ascending, descending or in any order
fn order(r: &mut Rng, n: &[u32; 21], how: u64) -> Vec<u8> {
    let mut l: Vec<u8> = (1..21).flat_map(|k| std::iter::repeat_n(k as u8, n[k] as usize)).collect();
    match how {
        0 => {}
        1 => l.reverse(),
        _ => (1..l.len()).rev().for_each(|i| l.swap(i, r.below(i as u64 + 1) as usize)),
    }
    l
}

/// Counts chosen length by length within the patterns left
fn chosen(r: &mut Rng, what: &str, i: u64) -> Vec<u8> {
    let mut n = [0u32; 21];
    let (mut room, mut left) = (1u64 << 20, 3 + r.below(256) as u32);
    let start = if what == "cells" { 7 + r.below(6) } else { 1 + r.below(9) } as usize;
    let top = if what == "cells" { 14 + r.below(6) } else { start as u64 + r.below(21 - start as u64) } as usize;
    for l in start..=top.max(start) {
        let unit = 1u64 << (20 - l);
        let most = (room / unit).min(u64::from(left)) as u32;
        if most == 0 {
            continue;
        }
        let k = match r.below(8) {
            0 => 0,
            1 => 1,
            2 => most,
            3 => most - 1,
            4 => 1 << r.below(9),
            5 => (1 << r.below(9)) - 1,
            6 => (1 << r.below(9)) + 1,
            _ => r.below(u64::from(most) + 1) as u32,
        };
        let k = k.min(most);
        n[l] += k;
        left -= k;
        room -= u64::from(k) * unit;
        if left == 0 {
            break;
        }
    }
    if what == "exact" {
        // the patterns left go to codes as short as fit; then now and then one code more, or one less
        let mut l = 1;
        while room > 0 && l <= 20 {
            let unit = 1u64 << (20 - l);
            if room >= unit && n.iter().sum::<u32>() < 257 {
                n[l] += 1;
                room -= unit;
            } else {
                l += 1;
            }
        }
        n[20] += u32::from(r.below(4) == 0);
        n[20] -= u32::from(r.below(4) == 0 && n[20] > 0);
    }
    let mut l = order(r, &n, i % 3);
    while l.len() < 3 {
        l.push(20);
    }
    l.truncate(258);
    l
}

/// A set full at length `at`, then 1 to 9 codes more at that length and any number of longer ones
fn too_many(r: &mut Rng, i: u64) -> Vec<u8> {
    let mut n = [0u32; 21];
    let (mut room, at) = (1u64 << 20, 1 + r.below(20) as usize);
    for l in 1..at {
        let unit = 1u64 << (20 - l);
        // so many that the rest still fits in 258 symbols at `at`
        let k = r.below((room / unit).min(12) + 1);
        n[l] = k as u32;
        room -= k * unit;
        if room == 0 {
            break;
        }
    }
    let unit = 1u64 << (20 - at);
    n[at] += (room / unit).min(240) as u32 + [1, 2, 3, 4, 5, 9][r.below(6) as usize];
    for l in at + 1..=20 {
        n[l] = [0, 0, 1, 2, 9][r.below(5) as usize];
    }
    let mut l = order(r, &n, i % 3);
    l.truncate(258);
    while l.len() < 3 {
        l.push(at as u8);
    }
    l
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (what, n) = (a[0].as_str(), a.get(1).map_or(100_000, |x| x.parse::<u64>().unwrap()));
    let mut s = Seams::new();
    let mut r = Rng(0x1234_5678_9abc_def1 ^ n);
    match what {
        "small" => {
            for x in 0..20u32.pow(3) {
                s.all(&[1 + (x % 20) as u8, 1 + (x / 20 % 20) as u8, 1 + (x / 400) as u8]);
            }
            for x in 0..20u32.pow(4) {
                let f = FLAGS[(x % 7 % 4) as usize];
                s.one(&[1 + (x % 20) as u8, 1 + (x / 20 % 20) as u8, 1 + (x / 400 % 20) as u8, 1 + (x / 8000) as u8], f.0, f.1);
            }
        }
        "flat" => {
            for n in 3..=258usize {
                for l in 1..=20u8 {
                    s.all(&vec![l; n]);
                    for p in [0, n / 2, n - 1, n - 2, n - 3] {
                        for o in [1u8, 2, 5, 9, 10, 11, 12, 19, 20] {
                            let mut v = vec![l; n];
                            v[p] = o;
                            s.one(&v, true, true);
                        }
                    }
                }
            }
        }
        "odd" => {
            for n in [256usize, 257, 258] {
                for x in 1..=20u8 {
                    for y in 1..=20u8 {
                        for rest in [9u8, 10, 11, 12, 14, 20] {
                            for few in 0..4usize {
                                let mut v = vec![rest; n];
                                (v[n - 1], v[n - 2]) = (x, y);
                                (0..few).for_each(|k| v[k] = 2 + k as u8);
                                s.all(&v);
                            }
                        }
                    }
                }
            }
            for n in 3..40usize {
                for x in 1..=20u8 {
                    for y in 1..=20u8 {
                        let mut v = vec![12; n];
                        (v[n - 1], v[0]) = (x, y);
                        s.all(&v);
                    }
                }
            }
        }
        "counts" | "cells" | "exact" | "over" => {
            for i in 0..n {
                let l = if what == "over" { too_many(&mut r, i) } else { chosen(&mut r, what, i) };
                let f = FLAGS[[0, 1, 2, 0, 3][r.below(5) as usize]];
                s.one(&l, f.0, f.1);
            }
        }
        "range" => {
            for n in [3usize, 31, 32, 33, 64, 100, 257, 258] {
                for p in [0, n / 2, n - 1] {
                    for bad in (21..=255).chain([0]) {
                        s.buf.0.fill(8);
                        s.buf.0[p] = bad;
                        assert!(s.wide(n, true, true).is_none(), "{bad} taken");
                        s.builds += 1;
                    }
                }
                s.buf.0.fill(0);
                assert!(s.wide(n, true, true).is_none(), "no length taken");
            }
            println!("range: {} sets with a length that is none, all refused", s.builds);
            return;
        }
        _ => panic!("no section {what}"),
    }
    println!(
        "{what}: {} builds the same, none refused; {} over-subscribed, {} without room for all cells, {} with just 1,024; decoded from lean: literals {}, no code {}, end {}, 256 {}, long codes {}",
        s.builds, s.over, s.full, s.exactly_full, s.kinds[0], s.kinds[1], s.kinds[2], s.kinds[3], s.kinds[4]
    );
}
