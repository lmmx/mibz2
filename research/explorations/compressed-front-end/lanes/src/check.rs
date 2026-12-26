//! The lanes against the shipped stage: symbols, places of symbol 256, header fields, end bit, error.
//!
//! check file FILE.bz2 [EVERY] [DAMAGED] : all blocks in two lanes and in three, each lane taking the next block as it ends; every EVERY-th block alone, with one
//!   other, with two others, and in DAMAGED spoilt copies of all three kinds; on every 40th of those blocks, the input cut at each of the last 200 bytes
//! check list FILE.bz2 : each block's number, level, first bit, end bit, symbols
//! check KIND CASES [SEED] : made blocks (`check/made.rs`), alone and among others: `odd` codebooks, run `ends`, `heads`, `wide` blocks, a `climb` in the lengths
//!
//! Inputs lie against a page that may not be read. `guarded after|before ...` is the same program with every large buffer against such a page. The
//! table builder works on a table full of junk and leaves junk wherever `tree.rs` allows it.
pub mod fence;
mod made;

use crate::tree::{Build, Tree};
use crate::{differ, Block, Decoder, LANES};
use fence::Fence;
use mibz2::cfe::Stage;

struct Rnd(u64);
impl Rnd {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }
}

/// `B`, with junk in the table before it, and after it in every byte that the contract leaves free; and the lengths it was given
struct Junk<B> {
    b: B,
    r: Rnd,
    seen: Vec<Vec<u8>>,
}

impl<B: Default> Default for Junk<B> {
    fn default() -> Junk<B> {
        Junk { b: B::default(), r: Rnd(99), seen: Vec::new() }
    }
}

// SAFETY: `B`'s entries; only bytes without a meaning are changed
unsafe impl<B: Build> Build for Junk<B> {
    const STRAIGHT: bool = B::STRAIGHT;
    fn build(&mut self, lens: &[u8], t: &mut Tree) {
        self.seen.push(lens.to_vec());
        let j = self.r.next();
        t.root.fill(j as u32);
        t.sub.fill(0xff7f);
        t.len.fill(j as u8 | 1);
        t.limit.fill(j as i32);
        t.base.fill(j as i32);
        t.perm.fill(j as u16);
        (t.min, t.alpha) = (j as u32, j as u32);
        self.b.build(lens, t);
        for e in &mut t.root {
            let free = match ((*e & 255) >> 6, B::STRAIGHT) {
                (1, true) => 0xffff_0000,
                (2, true) => 0xff00_0000,
                (1, false) => 0x00ff_ff00,
                (2, false) => 0x0000_ff00,
                _ => 0,
            };
            *e |= self.r.next() as u32 & free;
        }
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
    s: Decoder<Junk<B>>,
    /// the lanes' buffers, and the results in the blocks' order
    b: [Block; LANES],
    o: Vec<Block>,
    /// sound blocks, damaged ones
    t: [Tally; 2],
}

impl<B: Build + Default> Check<B> {
    fn new() -> Check<B> {
        Check { stage: Stage::default(), s: Decoder::default(), b: Default::default(), o: Vec::new(), t: Default::default() }
    }
    /// All of `jobs` in one call with so many lanes, then each against the shipped stage; whether the first is sound
    fn some(&mut self, lanes: usize, jobs: &[(&[u8], u64)], level: u32, damaged: bool, name: &str) -> bool {
        self.o.resize_with(jobs.len().max(self.o.len()), Block::default);
        self.s.build.seen.clear();
        let (o, mut done) = (&mut self.o, 0);
        self.s.each(level, &mut self.b[..lanes], jobs.iter().copied(), |k, b| {
            std::mem::swap(b, &mut o[k]);
            done += 1;
        });
        assert_eq!(done, jobs.len(), "{name}");
        let mut first = false;
        for (k, &(d, bit)) in jobs.iter().enumerate() {
            let (want, o, t) = (self.stage.read(d, bit, level), &self.o[k], &mut self.t[usize::from(damaged)]);
            if let Some(e) = differ(o, &want) {
                panic!("{name}, {k} of {} in {lanes} lanes: {e}", jobs.len());
            }
            // nothing of the block that the buffers held before
            if let Some(s) = &o.shipped {
                assert!(o.head.is_none() && o.bytes.is_empty() && o.pos256.is_empty() && o.end == s.1, "{name}: a refused block holds something");
            }
            let sound = matches!(want.0, Some(Ok(_)));
            *(if sound { &mut t.sound } else { &mut t.refused }) += 1;
            let asked = o.shipped.is_some() && sound;
            t.asked += u64::from(asked);
            (t.looked, t.guard, t.split, t.careful) = (t.looked + o.exits.looked, t.guard + o.exits.guard, t.split + o.exits.split, t.careful + o.exits.careful);
            t.s256 += o.pos256.len() as u64;
            first |= sound && k == 0;
            if asked {
                // only where the header ends past the input, which both read as zeros there: with those zeros written out, the lanes take it
                let (longer, seen) = ([d, &[0; 1000]].concat(), std::mem::take(&mut self.s.build.seen));
                let mut o = Block::default();
                self.s.one(&longer, bit, level, &mut o);
                assert!(o.head.is_some_and(|h| h.bit > d.len() as u64 * 8), "{name}, {k}: sound, and yet the shipped stage was asked");
                self.s.build.seen = seen;
            }
            if let Some(Ok(b)) = want.0 {
                self.stage.give(b);
            }
        }
        first
    }
    fn one(&mut self, d: &[u8], bit: u64, level: u32, damaged: bool, name: &str) -> bool {
        self.some(1, &[(d, bit)], level, damaged, name)
    }
    fn say(&self) {
        for (t, n) in self.t.iter().zip(["as written", "damaged"]) {
            println!("{n}: {} taken by both, {} of them by asking the shipped stage; {} refused alike; exits: {} looked at, {} at the guard, {} runs split, {} read with care; {} times symbol 256", t.sound, t.asked, t.refused, t.looked, t.guard, t.split, t.careful, t.s256);
        }
    }
}

/// Every block's level, first bit, end bit, symbols
fn blocks(d: &[u8]) -> Vec<(u32, u64, u64, usize)> {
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
                    v.push((level, bit, end, b.bytes().len()));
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
    let mut c = Check::<B>::new();
    let mut r = Rnd(1);
    // everything in one go (in pieces, for the memory that the results take), a lane going from block to block
    for lanes in 2..=LANES {
        for (n, v) in l.chunk_by(|a, b| a.0 == b.0).flat_map(|v| v.chunks(40)).enumerate() {
            let jobs: Vec<(&[u8], u64)> = v.iter().map(|b| (&d[..], b.1)).collect();
            c.some(lanes, &jobs, v[0].0, false, &format!("piece {n}"));
        }
    }
    c.o.clear();
    // the block cut out, its end the input's
    let cut = |k: usize| (d[(l[k].1 / 8) as usize..l[k].2.div_ceil(8) as usize].to_vec(), l[k].1 % 8);
    for (i, &(level, bit, end, _)) in l.iter().enumerate().step_by(every) {
        // in the whole file, and with the next block and one far away
        c.one(&d, bit, level, false, &format!("block {i}"));
        for j in [(i + 1) % l.len(), r.below(l.len())] {
            if l[j].0 != level {
                continue;
            }
            c.some(2, &[(&d, bit), (&d, l[j].1)], level, false, &format!("blocks {i} {j}"));
            let k = r.below(l.len());
            if l[k].0 == level {
                c.some(3, &[(&d, l[k].1), (&d, bit), (&d, l[j].1)], level, false, &format!("blocks {k} {i} {j}"));
            }
        }
        let (own, b0) = cut(i);
        c.one(Fence::new(&own).bytes(), b0, level, false, &format!("block {i} alone"));
        let p = parts(&c.o[0], b0);
        for f in 0..fuzz {
            let mut x = own.clone();
            spoil(&mut x, &mut r, f % 10, b0, p, b0 + end - bit);
            let x = Fence::new(&x);
            // alone, or among one or two others, sound ones, in as many lanes or fewer
            let o: Vec<(Fence, u64, usize)> = (0..f % 3).map(|_| r.below(l.len())).map(|j| (cut(j), j)).map(|((y, b), j)| (Fence::new(&y), b, j)).collect();
            let mut all: Vec<(&[u8], u64)> = o.iter().map(|y| (y.0.bytes(), y.1)).collect();
            all.insert(r.below(o.len() + 1), (x.bytes(), b0));
            let lanes = if r.below(4) == 0 { 1 + r.below(all.len()) } else { all.len() };
            c.some(lanes, &all, level, true, &format!("block {i} damage {f} with {:?}", o.iter().map(|y| y.2).collect::<Vec<_>>()));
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

/// The program, with the tables built by `B`
pub fn run<B: Build + Default>(a: &[String]) {
    match a[0].as_str() {
        "file" => file::<B>(&a[1..]),
        "list" => blocks(&std::fs::read(&a[1]).unwrap()).iter().enumerate().for_each(|(k, (level, bit, end, n))| println!("{k} {level} {bit} {end} {n}")),
        kind => made::run::<B>(kind, a[1].parse().unwrap(), a.get(2).map_or(1, |x| x.parse().unwrap())),
    }
}
