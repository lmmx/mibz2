//! The lanes against the shipped stage: symbols, places of symbol 256, header fields, end bit, error.
//!
//! check file FILE.bz2 [EVERY] [DAMAGED] : every EVERY-th block alone, with one other, with two others, and in DAMAGED spoilt copies of
//!   all three kinds; then, on every 40th of those blocks, the input cut at each of the last 200 bytes
//! check odd CASES [SEED] : blocks written with random codebooks, sound and unsound, alone, with one before and with two, and cut
//!
//! Inputs lie against a page that may not be read, so that one byte too far is a fault.
use crate::tree::Build;
use crate::{differ, Block, Decoder, GROUP};
use mibz2::cfe::{Stage, Syms};

type Want = (Option<Result<Syms, String>>, u64);

struct Rnd(u64);
impl Rnd {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Bytes that end where a page without access begins
struct Fence {
    at: *mut u8,
    whole: usize,
    from: usize,
    len: usize,
}
unsafe extern "C" {
    fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut u8, n: usize) -> i32;
}
impl Fence {
    fn new(b: &[u8]) -> Fence {
        let room = b.len().div_ceil(4096) * 4096;
        // SAFETY: a private anonymous mapping of our own, one page more than the bytes take; the last page is closed
        unsafe {
            let at = mmap(std::ptr::null_mut(), room + 4096, 3, 0x22, -1, 0);
            assert!(!at.is_null() && at as isize != -1);
            assert_eq!(mprotect(at.add(room), 4096, 0), 0);
            let from = room - b.len();
            std::ptr::copy_nonoverlapping(b.as_ptr(), at.add(from), b.len());
            Fence { at, whole: room + 4096, from, len: b.len() }
        }
    }
    fn bytes(&self) -> &[u8] {
        // SAFETY: written by `new`, mapped until drop
        unsafe { std::slice::from_raw_parts(self.at.add(self.from), self.len) }
    }
}
impl Drop for Fence {
    fn drop(&mut self) {
        // SAFETY: the mapping `new` made
        unsafe { munmap(self.at, self.whole) };
    }
}

#[derive(Default)]
struct Tally {
    sound: u64,
    asked: u64,
    refused: u64,
    looked: u64,
    guard: u64,
    split: u64,
    careful: u64,
    s256: u64,
}

struct Check<B: Build> {
    stage: Stage,
    s: Decoder<B>,
    o: [Block; 3],
    /// sound blocks, damaged ones
    t: [Tally; 2],
}

impl<B: Build + Default> Check<B> {
    fn count(&mut self, k: usize, want: &Want, damaged: bool) {
        let (o, t) = (&self.o[k], &mut self.t[usize::from(damaged)]);
        match want.0 {
            Some(Ok(_)) => t.sound += 1,
            _ => t.refused += 1,
        }
        t.asked += u64::from(o.shipped.is_some() && matches!(want.0, Some(Ok(_))));
        (t.looked, t.guard, t.split, t.careful) = (t.looked + o.exits.looked, t.guard + o.exits.guard, t.split + o.exits.split, t.careful + o.exits.careful);
        t.s256 += o.pos256.len() as u64;
    }
    fn one(&mut self, d: &[u8], bit: u64, level: u32, damaged: bool, name: &str) {
        let want = self.stage.read(d, bit, level);
        self.s.one(d, bit, level, &mut self.o[0]);
        if let Some(e) = differ(&self.o[0], &want) {
            panic!("{name}: {e}");
        }
        self.count(0, &want, damaged);
        self.back(want);
    }
    /// Two together, or three
    fn some(&mut self, d: &[&[u8]], bit: &[u64], level: u32, damaged: bool, name: &str) {
        match (d, bit) {
            (&[a, b], &[x, y]) => self.s.two([a, b], [x, y], level, (&mut self.o[..2]).try_into().unwrap()),
            (&[a, b, c], &[x, y, z]) => self.s.three([a, b, c], [x, y, z], level, &mut self.o),
            _ => unreachable!(),
        }
        for k in 0..d.len() {
            let want = self.stage.read(d[k], bit[k], level);
            if let Some(e) = differ(&self.o[k], &want) {
                panic!("{name}, lane {k} of {}: {e}", d.len());
            }
            self.count(k, &want, damaged);
            self.back(want);
        }
    }
    fn back(&mut self, w: Want) {
        if let Some(Ok(b)) = w.0 {
            self.stage.give(b);
        }
    }
    fn say(&self) {
        for (t, n) in self.t.iter().zip(["as written", "damaged"]) {
            println!("{n}: {} taken by both, {} of them by asking the shipped stage; {} refused alike; exits: {} looked at, {} at the guard, {} runs split, {} read with care; {} times symbol 256", t.sound, t.asked, t.refused, t.looked, t.guard, t.split, t.careful, t.s256);
        }
    }
}

/// Every block's level, first bit, end bit
fn blocks(d: &[u8]) -> Vec<(u32, u64, u64)> {
    let mut s = Stage::default();
    let mut v = Vec::new();
    let mut at = 0usize;
    while at + 4 <= d.len() && &d[at..at + 3] == b"BZh" {
        let level = u32::from(d[at + 3] - b'0');
        let mut bit = (at as u64 + 4) * 8;
        loop {
            let (r, end) = s.read(d, bit, level);
            match r {
                Some(Ok(b)) => {
                    v.push((level, bit, end));
                    s.give(b);
                    bit = end;
                }
                Some(Err(e)) => panic!("{e} at {bit}"),
                None => {
                    at = end.div_ceil(8) as usize;
                    break;
                }
            }
        }
    }
    v
}

/// Bits of the header's parts: selectors from, code lengths from (about), symbols from
fn parts(b: &Block, bit: u64) -> [u64; 3] {
    let h = b.head.as_ref().unwrap();
    let mut rows = 0u32;
    h.seq[..h.alpha - 2].iter().for_each(|&s| rows |= 1 << (s >> 4));
    let sel = bit + 48 + 32 + 25 + 16 + 16 * u64::from(rows.count_ones()) + 18;
    [sel, (h.bit - (h.bit - sel) / 3).max(h.bit.saturating_sub(1800)), h.bit]
}

fn spoil(x: &mut Vec<u8>, r: &mut Rnd, kind: usize, bit: u64, p: [u64; 3], end: u64) {
    let n = x.len();
    let flip = |x: &mut Vec<u8>, a: u64, b: u64, r: &mut Rnd| {
        let k = a + r.next() % (b - a).max(1);
        if ((k / 8) as usize) < n {
            x[(k / 8) as usize] ^= 0x80 >> (k % 8);
        }
    };
    match kind {
        0 => flip(x, bit, p[0], r),
        1 => (0..1 + r.below(3)).for_each(|_| flip(x, p[0], p[1], r)),
        2 => (0..1 + r.below(3)).for_each(|_| flip(x, p[1], p[2], r)),
        3 => (0..1 + r.below(8)).for_each(|_| flip(x, p[2], end, r)),
        4 => x.truncate(n - r.below(200).min(n)),
        5 => {
            let k = r.below(n);
            let m = (k + 1 + r.below(300)).min(n);
            let v = r.next() as u8;
            x[k..m].fill(v);
        }
        6 => x.truncate(r.below(n)),
        // the block's end is the input's
        7 => {}
        8 => {
            let k = (p[2] / 8) as usize + r.below(n - (p[2] / 8) as usize);
            (k..n).for_each(|q| x[q] = r.next() as u8);
        }
        _ => {
            flip(x, p[1], p[2], r);
            x.truncate(n - r.below(200).min(n));
        }
    }
}

fn file<B: Build + Default>(a: &[String]) {
    let d = std::fs::read(&a[0]).unwrap();
    let every: usize = a.get(1).map_or(1, |x| x.parse().unwrap());
    let fuzz: usize = a.get(2).map_or(0, |x| x.parse().unwrap());
    let l = blocks(&d);
    println!("{} blocks", l.len());
    let mut c = Check::<B> { stage: Stage::default(), s: Decoder::default(), o: Default::default(), t: Default::default() };
    let mut r = Rnd(0x9e37_79b9_7f4a_7c15);
    for (i, &(level, bit, end)) in l.iter().enumerate().step_by(every) {
        // in the whole file, and with the next block and one far away
        c.one(&d, bit, level, false, &format!("block {i}"));
        for j in [(i + 1) % l.len(), r.below(l.len())] {
            if l[j].0 != level {
                continue;
            }
            c.some(&[&d, &d], &[bit, l[j].1], level, false, &format!("blocks {i} {j}"));
            let k = r.below(l.len());
            if l[k].0 == level {
                c.some(&[&d, &d, &d], &[l[k].1, bit, l[j].1], level, false, &format!("blocks {k} {i} {j}"));
            }
        }
        // the block cut out, its end the input's
        let cut = |k: usize| (d[(l[k].1 / 8) as usize..l[k].2.div_ceil(8) as usize].to_vec(), l[k].1 % 8);
        let (own, b0) = cut(i);
        c.one(Fence::new(&own).bytes(), b0, level, false, &format!("block {i} alone"));
        let p = parts(&c.o[0], b0);
        for f in 0..fuzz {
            let mut x = own.clone();
            spoil(&mut x, &mut r, f % 10, b0, p, b0 + end - bit);
            let x = Fence::new(&x);
            let name = format!("block {i} damage {f}");
            if f % 3 < 2 {
                // with one or two others, sound ones, in any lane
                let o: Vec<(Fence, u64, usize)> = (0..1 + f % 3).map(|_| r.below(l.len())).map(|j| (cut(j), j)).map(|((y, b), j)| (Fence::new(&y), b, j)).collect();
                let mut all: Vec<(&[u8], u64)> = o.iter().map(|y| (y.0.bytes(), y.1)).collect();
                all.insert(r.below(o.len() + 1), (x.bytes(), b0));
                let (e, g): (Vec<&[u8]>, Vec<u64>) = all.into_iter().unzip();
                c.some(&e, &g, level, true, &format!("{name} with {:?}", o.iter().map(|y| y.2).collect::<Vec<_>>()));
            } else {
                c.one(x.bytes(), b0, level, true, &name);
            }
        }
        if fuzz > 0 && i / every % 40 == 0 {
            for n in 0..200.min(own.len()) {
                let x = Fence::new(&own[..own.len() - n]);
                c.one(x.bytes(), b0, level, true, &format!("block {i} less {n}"));
            }
        }
    }
    c.say();
}

#[derive(Default)]
struct Put {
    b: Vec<u8>,
    n: u32,
}
impl Put {
    fn put(&mut self, v: u64, n: u32) {
        for k in (0..n).rev() {
            if self.n % 8 == 0 {
                self.b.push(0);
            }
            *self.b.last_mut().unwrap() |= ((v >> k & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }
}

/// Lengths of a kind: Huffman's own for random weights, complete by halving, all the same, incomplete, over-subscribed, long
fn lengths(r: &mut Rnd, alpha: usize) -> Vec<u8> {
    let mut v: Vec<u8> = match r.below(8) {
        // a complete tree: leaves split at random, the longest codes up to 20 bits
        0..=2 => {
            let mut v = vec![1u8, 1];
            let deep = r.below(3) == 0;
            while v.len() < alpha {
                let k = if deep { v.len() - 1 } else { r.below(v.len()) };
                let k = if v[k] >= 20 { (0..v.len()).min_by_key(|&k| v[k]).unwrap() } else { k };
                v[k] += 1;
                v.push(v[k]);
            }
            v
        }
        3 => vec![1 + r.below(20) as u8; alpha],
        // one short code and the rest long: the most room for repeats, and most second levels
        4 => (0..alpha).map(|k| if k == 0 { 1 } else { 11 + r.below(10) as u8 }).collect(),
        5 => (0..alpha).map(|_| 1 + r.below(20) as u8).collect(),
        6 => (0..alpha).map(|_| 8 + r.below(4) as u8).collect(),
        _ => vec![20; alpha],
    };
    for k in (1..alpha).rev() {
        v.swap(k, r.below(k + 1));
    }
    if r.below(6) == 0 {
        let k = r.below(alpha);
        v[k] = 1 + r.below(20) as u8;
    }
    v
}

fn odd<B: Build + Default>(a: &[String]) {
    let cases: usize = a[0].parse().unwrap();
    let mut r = Rnd(a.get(1).map_or(0x1234_5678_9abc_def1, |x| x.parse::<u64>().unwrap() * 2 + 1));
    let mut c = Check::<B> { stage: Stage::default(), s: Decoder::default(), o: Default::default(), t: Default::default() };
    let mut kept: Vec<(Vec<u8>, u64)> = Vec::new();
    for i in 0..cases {
        let first = r.below(8) as u32;
        let alpha = match r.below(5) { 0 => 3, 1 => 258, 2 => 257, 3 => 3 + r.below(20), _ => 3 + r.below(256) };
        let mut w = Put::default();
        w.put(r.next(), first);
        w.put(0x3141_5926_5359, 48);
        w.put(r.next() & 0xffff_ffff, 32);
        w.put(0, 1);
        w.put(r.below(900_000) as u64, 24);
        let mut used = [false; 256];
        let mut n = 0;
        while n < alpha - 2 {
            let k = r.below(256);
            n += usize::from(!used[k]);
            used[k] = true;
        }
        w.put((0..16).fold(0, |v, k| v << 1 | u64::from(used[16 * k..16 * k + 16].contains(&true))), 16);
        for q in used.chunks(16).filter(|q| q.contains(&true)) {
            w.put(q.iter().fold(0, |v, &x| v << 1 | u64::from(x)), 16);
        }
        let tables = 2 + r.below(5);
        let sels = match r.below(12) { 0 => 1, 1 => 18002, 2 => 18003 + r.below(900), 3..=5 => 1 + r.below(20), _ => 1 + r.below(1500) };
        w.put(tables as u64, 3);
        w.put(sels as u64, 15);
        let mut order: Vec<usize> = (0..tables).collect();
        let lone = r.below(4);
        let mut chosen = Vec::new();
        for _ in 0..sels {
            let j = if r.below(4) < lone { 0 } else { r.below(tables) };
            w.put((1 << j) - 1, j as u32);
            w.put(0, 1);
            let t = order.remove(j);
            order.insert(0, t);
            chosen.push(t);
        }
        let lens: Vec<Vec<u8>> = (0..tables).map(|_| lengths(&mut r, alpha)).collect();
        let mut codes = Vec::new();
        for l in &lens {
            let mut now = if r.below(4) == 0 { 1 + r.below(20) as u8 } else { l[0] };
            w.put(u64::from(now), 5);
            for &x in l {
                while now != x {
                    // (now and then a step the other way first)
                    let up = if r.below(300) == 0 && (2..20).contains(&now) { now > x } else { now < x };
                    w.put(if up { 2 } else { 3 }, 2);
                    now = if up { now + 1 } else { now - 1 };
                }
                w.put(0, 1);
            }
            let mut code = 0u64;
            let mut k = vec![0u64; alpha];
            for b in 1..=20u8 {
                for s in 0..alpha {
                    if l[s] == b {
                        k[s] = code & ((1 << b) - 1);
                        code += 1;
                    }
                }
                code <<= 1;
            }
            codes.push(k);
        }
        // the symbols: some, then the end of block or none
        let most = sels.min(18002) * GROUP;
        let count = match r.below(5) { 0 => most, 1 => most - 1, 2 => r.below(most), _ => r.below(most.min(20_000)) };
        let few = 1 + r.below(alpha - 1);
        let ends = r.below(6) != 0;
        for k in 0..count {
            let t = chosen[k / GROUP];
            let m = if r.below(20) == 0 { alpha - 1 } else { few };
            let s = r.below(m);
            w.put(codes[t][s], u32::from(lens[t][s]));
        }
        if ends && count < most {
            let t = chosen[count / GROUP];
            w.put(codes[t][alpha - 1], u32::from(lens[t][alpha - 1]));
        }
        if r.below(3) == 0 {
            (0..r.below(40)).for_each(|_| w.put(r.next() & 255, 8));
        }
        let f = Fence::new(&w.b);
        let bit = u64::from(first);
        c.one(f.bytes(), bit, 9, false, &format!("case {i}"));
        if let [y, z] = &kept[..] {
            let (y, z) = ((Fence::new(&y.0), y.1), (Fence::new(&z.0), z.1));
            c.some(&[f.bytes(), y.0.bytes()], &[bit, y.1], 9, false, &format!("case {i} and the one two before"));
            c.some(&[y.0.bytes(), z.0.bytes(), f.bytes()], &[y.1, z.1, bit], 9, false, &format!("case {i} and the two before"));
            kept.remove(0);
        }
        // cut anywhere near the end
        for _ in 0..4 {
            let n = w.b.len() - r.below(300).min(w.b.len());
            let x = Fence::new(&w.b[..n]);
            c.one(x.bytes(), bit, 9, true, &format!("case {i} cut to {n}"));
        }
        kept.push((w.b, bit));
    }
    c.say();
}

/// The program, with the tables built by `B`
pub fn run<B: Build + Default>() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "file" => file::<B>(&a[1..]),
        "odd" => odd::<B>(&a[1..]),
        x => panic!("{x}"),
    }
}
