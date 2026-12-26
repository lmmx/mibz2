//! usage: made SEED N : N whole blocks written here, through the Huffman stage: two to six tables with any code lengths (complete, incomplete,
//! over-subscribed), selector counts at the gates and limits, a random payload, one in four cut short. Prints a digest of output, end bit and error
//! now and then and how the blocks ended: the same from two decoders, the same stage
use mibz2::cfe::Stage;
mod sets;
use sets::{random, Rng};

/// Bits, first one highest
#[derive(Default)]
struct Out(Vec<u8>, u64);
impl Out {
    fn put(&mut self, x: u64, n: u32) {
        for i in (0..n).rev() {
            if self.1 % 8 == 0 {
                self.0.push(0);
            }
            if x >> i & 1 != 0 {
                *self.0.last_mut().unwrap() |= 0x80 >> (self.1 % 8);
            }
            self.1 += 1;
        }
    }
}

fn fold(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
}

/// A block from bit `off` on
fn block(g: &mut Rng, i: u64, off: u32) -> Vec<u8> {
    let mut w = Out::default();
    w.put(0, off);
    w.put(0x3141_5926_5359, 48);
    w.put(g.below(1 << 32), 32);
    w.put(0, 1);
    w.put(g.below(900_000), 24);
    let kind = i % 8;
    let mut l: Vec<Vec<u8>> = vec![random(g, kind)];
    let alpha = l[0].len();
    let groups = 2 + g.below(5) as usize;
    while l.len() < groups {
        // the same alphabet, mostly the same kind of lengths, cut or filled up
        let k = if g.below(3) == 0 { g.below(8) } else { kind };
        let mut v = random(g, k);
        v.resize(alpha, 20);
        l.push(v);
    }
    // often the end's code is the longest, so that much is decoded
    if g.below(2) == 0 {
        for v in &mut l {
            let k = (0..alpha).max_by_key(|&k| v[k]).unwrap();
            v.swap(k, alpha - 1);
        }
    }
    let (mut map, mut n) = ([false; 256], 0);
    while n < alpha - 2 {
        let b = g.below(256) as usize;
        n += usize::from(!std::mem::replace(&mut map[b], true));
    }
    let row = |r: usize| (0..16).fold(0, |x, c| x << 1 | u64::from(map[16 * r + c]));
    w.put((0..16).fold(0, |x, r| x << 1 | u64::from(row(r) != 0)), 16);
    (0..16).filter(|&r| row(r) != 0).for_each(|r| w.put(row(r), 16));
    w.put(groups as u64, 3);
    let sel = [1, 2, 63, 64, 65, 1023, 1024, 1025, 3000, 18002, 18003, 32767][g.below(if i % 16 == 0 { 12 } else { 9 }) as usize];
    w.put(sel, 15);
    for _ in 0..sel {
        let k = if g.below(3) == 0 { g.below(groups as u64) } else { 0 };
        w.put((1 << (k + 1)) - 2, k as u32 + 1);
    }
    for v in &l {
        let mut c = v[0];
        w.put(u64::from(c), 5);
        for &x in v {
            while c != x {
                w.put(if c < x { 2 } else { 3 }, 2);
                c = if c < x { c + 1 } else { c - 1 };
            }
            w.put(0, 1);
        }
    }
    let head = w.0.len();
    for _ in 0..[8, 300, 5000, 40000][g.below(4) as usize] {
        w.put(g.below(1 << 32), 32);
    }
    let mut d = w.0;
    if g.below(4) == 0 {
        d.truncate(head - 1 + g.below((d.len() - head) as u64 + 1) as usize);
    }
    d
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let mut g = Rng(0x2545_f491_4f6c_dd1d ^ a[0]);
    let mut s = Stage::default();
    let mut ends: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
    let mut all = 1;
    for i in 0..a[1] {
        let off = g.below(8) as u32;
        let d = block(&mut g, i, off);
        let (r, at) = s.read(&d, u64::from(off), 9);
        let mut h = fold(1, at);
        let (name, n) = match r {
            Some(Ok(b)) => {
                h = b.bytes().chunks(8).fold(h, |h, c| fold(h, c.iter().fold(0, |x, &b| x << 8 | u64::from(b))));
                h = b.pos256().iter().fold(h, |h, &p| fold(h, u64::from(p)));
                let n = b.bytes().len() as u64;
                h = fold(fold(h, n), u64::from(b.eob()) << 32 | u64::from(b.orig_ptr()));
                s.give(b);
                ("read".into(), n)
            }
            Some(Err(e)) => {
                h = e.bytes().fold(h, |h, b| fold(h, u64::from(b)));
                (e, 0)
            }
            None => ("end".into(), 0),
        };
        let e = ends.entry(name).or_default();
        *e = (e.0 + 1, e.1 + n);
        all = fold(all, h);
        if i % (a[1] / 20).max(1) == 0 {
            println!("{i} {all:016x}");
        }
    }
    println!("all {all:016x}; (blocks, symbols) by end: {ends:?}");
}
