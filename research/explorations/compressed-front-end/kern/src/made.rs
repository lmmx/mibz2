//! Blocks made for the checks: a generator, run digits, and a block in the making with a model of what a front keeps of it.
use std::array::from_fn;

pub struct Rnd(u64);

impl Rnd {
    pub fn new(seed: u64) -> Self {
        Rnd(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    /// Less than `n`
    pub fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as usize
    }
    pub fn of<T: Copy>(&mut self, x: &[T]) -> T {
        x[self.n(x.len())]
    }
    /// The bytes in an order of its own
    pub fn seq(&mut self) -> [u8; 256] {
        let mut seq: [u8; 256] = from_fn(|x| x as u8);
        for i in 0..255 {
            seq.swap(i, i + self.n(256 - i));
        }
        seq
    }
}

/// The run symbols of `w` rows
pub fn run(v: &mut Vec<u8>, mut w: usize) {
    while w > 0 {
        let d = if w % 2 == 1 { 1 } else { 2 };
        v.push(d as u8 - 1);
        w = (w - d) / 2;
    }
}

/// The rows that symbols stand for
pub fn rows(v: &[u8]) -> usize {
    let (mut n, mut k) = (0, 0);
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

/// A block's symbols so far
pub struct Made {
    pub v: Vec<u8>,
    /// the bytes in list order, by their place in the alphabet
    pub list: Vec<usize>,
    /// each one's retained rows
    pub len: Vec<usize>,
    /// retained rows, rows, literals, run records
    pub m: usize,
    pub n: usize,
    pub lits: usize,
    pub records: usize,
    /// first rows and rows of the runs of more than 16
    pub strips: Vec<(usize, usize)>,
    /// rows worth a primary row
    pub marks: Vec<usize>,
}

impl Made {
    pub fn new(bytes: usize) -> Self {
        Made { v: vec![], list: (0..bytes).collect(), len: vec![0; bytes], m: 0, n: 0, lits: 0, records: 0, strips: vec![], marks: vec![] }
    }
    /// The run before the first literal
    pub fn open(&mut self, w: usize) {
        if w > 0 {
            run(&mut self.v, w);
            self.count(w);
        }
    }
    /// A run of `w` rows of the byte at list position `r`, 1 at least
    pub fn run(&mut self, r: usize, w: usize) {
        // (symbol 256 has no byte: its blocks are not admitted)
        let r = r.min(254);
        let a = self.list.remove(r);
        self.list.insert(0, a);
        self.v.push(1 + r as u8);
        run(&mut self.v, w - 1);
        self.lits += 1;
        self.count(w);
    }
    fn count(&mut self, w: usize) {
        self.records += w.div_ceil(127);
        if w <= 16 {
            self.len[self.list[0]] += w;
            self.m += w;
        } else {
            self.strips.push((self.n, w));
        }
        self.n += w;
    }
}
