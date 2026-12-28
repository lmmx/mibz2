//! A generator of bzip2 streams at the level of the format's symbols, written from the format's definition (libbzip2 1.0.8's decompress.c).
#[derive(Clone)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_add(0x1234_5678_9abc_def1))
    }
    // splitmix64
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize * n) >> 32
    }
    pub fn range(&mut self, a: usize, b: usize) -> usize {
        a + self.below(b - a + 1)
    }
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn pick<T: Copy>(&mut self, x: &[T]) -> T {
        x[self.below(x.len())]
    }
}

pub const MAGIC: u64 = 0x3141_5926_5359;
pub const END: u64 = 0x1772_4538_5090;

#[derive(Default, Clone)]
pub struct Bits {
    pub d: Vec<u8>,
    acc: u64,
    n: u32,
}
impl Bits {
    pub fn put(&mut self, v: u64, n: u32) {
        assert!(n <= 32);
        self.acc = self.acc << n | v & ((1u64 << n) - 1);
        self.n += n;
        while self.n >= 8 {
            self.n -= 8;
            self.d.push((self.acc >> self.n) as u8);
        }
    }
    pub fn put48(&mut self, v: u64) {
        self.put(v >> 24, 24);
        self.put(v & 0xff_ffff, 24);
    }
    pub fn at(&self) -> u64 {
        self.d.len() as u64 * 8 + u64::from(self.n)
    }
    /// to a byte's border, with `pad`'s bits
    pub fn close(&mut self, pad: u64) {
        if self.n > 0 {
            let k = 8 - self.n;
            self.put(pad, k);
        }
    }
}

fn crc_table() -> &'static [u32; 256] {
    use std::sync::OnceLock;
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    T.get_or_init(|| {
        std::array::from_fn(|i| {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c >> 31 == 1 { c << 1 ^ 0x04c1_1db7 } else { c << 1 };
            }
            c
        })
    })
}
pub fn crc(d: &[u8]) -> u32 {
    let t = crc_table();
    !d.iter().fold(!0u32, |c, &b| c << 8 ^ t[(c >> 24) as usize ^ usize::from(b)])
}

/// What the symbols (without the end) give: the column; `None` where a rank is past the alphabet
pub fn column(syms: &[u16], seq: &[u8]) -> Vec<u8> {
    let mut list = seq.to_vec();
    let mut l = Vec::new();
    let mut i = 0;
    while i < syms.len() {
        if syms[i] <= 1 {
            let (mut n, mut k) = (0u64, 0);
            while i < syms.len() && syms[i] <= 1 {
                n += (1 + u64::from(syms[i])) << k;
                k += 1;
                i += 1;
            }
            l.resize(l.len() + n as usize, list[0]);
        } else {
            let r = usize::from(syms[i]) - 1;
            let b = list.remove(r);
            list.insert(0, b);
            l.push(b);
            i += 1;
        }
    }
    l
}

/// The column with neighbours exchanged until all its rows are on one way: then it is the sorted column of some text
pub fn one_way(l: &mut [u8]) {
    let n = l.len();
    let mut c = [0u32; 257];
    for &b in l.iter() {
        c[usize::from(b) + 1] += 1;
    }
    for i in 0..256 {
        c[i + 1] += c[i];
    }
    let to: Vec<u32> = l
        .iter()
        .map(|&b| {
            c[usize::from(b)] += 1;
            c[usize::from(b)] - 1
        })
        .collect();
    let mut of = vec![u32::MAX; n];
    let mut ways = 0u32;
    for i in 0..n {
        if of[i] == u32::MAX {
            let mut j = i;
            while of[j] == u32::MAX {
                of[j] = ways;
                j = to[j] as usize;
            }
            ways += 1;
        }
    }
    let mut up: Vec<u32> = (0..ways).collect();
    fn top(up: &mut [u32], mut x: u32) -> u32 {
        while up[x as usize] != x {
            up[x as usize] = up[up[x as usize] as usize];
            x = up[x as usize];
        }
        x
    }
    // (from both ends' middle, so that a run is not carried along)
    let mut i = 0;
    while i + 1 < n && ways > 1 {
        if l[i] != l[i + 1] {
            let (a, b) = (top(&mut up, of[i]), top(&mut up, of[i + 1]));
            if a != b {
                up[a as usize] = b;
                l.swap(i, i + 1);
                ways -= 1;
                i += 1;
            }
        }
        i += 1;
    }
    WAYS.store(ways as usize, std::sync::atomic::Ordering::Relaxed);
}
pub static WAYS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Text of some form: records with fields, words, or a piece of `real`
pub fn text(rng: &mut Rng, n: usize, real: &[Vec<u8>]) -> Vec<u8> {
    let mut t = Vec::with_capacity(n + 1000);
    match rng.below(if real.is_empty() { 3 } else { 6 }) {
        0 => {
            // records of one form, their fields drawn from few or many
            let part = |rng: &mut Rng, lo: usize, hi: usize| -> Vec<u8> {
                let k = rng.range(lo, hi);
                let top = rng.pick(&[6, 26, 26, 200]);
                (0..k).map(|_| 40 + rng.below(top) as u8).collect()
            };
            let fixed: Vec<Vec<u8>> = (0..rng.range(1, 9)).map(|_| part(rng, 1, 60)).collect();
            let many = rng.pick(&[3, 30, 1000]);
            let words: Vec<Vec<u8>> = (0..many).map(|_| part(rng, 1, 9)).collect();
            while t.len() < n {
                for f in &fixed {
                    t.extend(f);
                    let k = rng.below(many);
                    t.extend(&words[k]);
                    if rng.one_in(12) {
                        t.extend(format!("{}", rng.next() % 100_000).bytes());
                    }
                }
            }
        }
        1 => {
            let many = rng.pick(&[20, 300, 3000]);
            let words: Vec<Vec<u8>> = (0..many)
                .map(|_| (0..rng.range(1, 10)).map(|_| 97 + (26.0 * rng.unit() * rng.unit()) as u8).collect())
                .collect();
            while t.len() < n {
                let k = (many as f64 * rng.unit() * rng.unit()) as usize;
                t.extend(&words[k]);
                t.push(b' ');
            }
        }
        2 => {
            // copies of what came before, with changes
            t.extend((0..64).map(|_| rng.next() as u8));
            let top = rng.pick(&[4, 60, 255]);
            while t.len() < n {
                let k = rng.range(4, 400);
                let from = rng.below(t.len());
                for i in 0..k {
                    t.push(t[from + i]);
                }
                if rng.one_in(2) {
                    t.push(rng.below(top) as u8);
                }
            }
        }
        _ => {
            let d = &real[rng.below(real.len())];
            let from = rng.below(d.len().saturating_sub(n).max(1));
            t.extend(&d[from..(from + n).min(d.len())]);
        }
    }
    if rng.one_in(5) {
        // runs in it
        for _ in 0..rng.range(1, 50) {
            let (i, k, b) = (rng.below(t.len()), rng.range(3, 1000), rng.next() as u8);
            let end = (i + k).min(t.len());
            t[i..end].fill(b);
        }
    }
    if rng.one_in(4) {
        // how many values it has is made 255 or 256
        for b in 0..=rng.pick(&[254u8, 255]) {
            let i = rng.below(t.len());
            t[i] = b;
        }
    }
    t.truncate(n);
    t
}

/// RLE1, at most `most` bytes of it
pub fn rle1(x: &[u8], most: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < x.len() {
        let k = x[i..].iter().take(255).take_while(|&&b| b == x[i]).count();
        if out.len() + if k < 4 { k } else { 5 } > most {
            break;
        }
        out.resize(out.len() + k.min(4), x[i]);
        if k >= 4 {
            out.push(k as u8 - 4);
        }
        i += k;
    }
    out
}

/// The last column of the sorted rotations, and the row of the text itself
pub fn sorted(x: &[u8]) -> (Vec<u8>, usize) {
    let n = x.len();
    let mut rank: Vec<u32> = x.iter().map(|&b| u32::from(b)).collect();
    let mut at: Vec<u32> = (0..n as u32).collect();
    let mut key: Vec<u64> = vec![0; n];
    let mut k = 0;
    loop {
        for i in 0..n {
            key[i] = if k == 0 { u64::from(rank[i]) } else { u64::from(rank[i]) << 32 | u64::from(rank[(i + k) % n]) };
        }
        at.sort_unstable_by_key(|&i| key[i as usize]);
        let mut r = 0;
        rank[at[0] as usize] = 0;
        for j in 1..n {
            if key[at[j] as usize] != key[at[j - 1] as usize] {
                r = j as u32;
            }
            rank[at[j] as usize] = r;
        }
        let split = (1..n).all(|j| rank[at[j] as usize] == j as u32);
        if split || k >= n {
            break;
        }
        k = (2 * k).max(1);
    }
    let p = at.iter().position(|&i| i == 0).unwrap();
    (at.iter().map(|&i| x[(i as usize + n - 1) % n]).collect(), p)
}

/// The symbols of a column
pub fn encode(l: &[u8], seq: &[u8]) -> Vec<u16> {
    let mut list = seq.to_vec();
    let mut syms = Vec::new();
    let mut zeros = 0;
    for &b in l {
        if list[0] == b {
            zeros += 1;
            continue;
        }
        digits(&mut syms, zeros);
        zeros = 0;
        let r = list.iter().position(|&x| x == b).unwrap();
        list[..=r].rotate_right(1);
        syms.push(r as u16 + 1);
    }
    digits(&mut syms, zeros);
    syms
}

/// libbzip2's inverse, for any column and any row to begin at
pub fn inverse(l: &[u8], p: usize) -> Vec<u8> {
    let mut c = [0u32; 256];
    for &b in l {
        c[usize::from(b)] += 1;
    }
    let mut s = 0;
    for x in &mut c {
        let n = *x;
        *x = s;
        s += n;
    }
    let mut tt: Vec<u32> = l.iter().map(|&b| u32::from(b)).collect();
    for (i, &b) in l.iter().enumerate() {
        let to = c[usize::from(b)];
        tt[to as usize] |= (i as u32) << 8;
        c[usize::from(b)] += 1;
    }
    let mut at = tt[p] >> 8;
    (0..l.len())
        .map(|_| {
            at = tt[at as usize];
            let b = at as u8;
            at >>= 8;
            b
        })
        .collect()
}

/// RLE1 undone. False if a run of four has no count at the end
pub fn unrle(x: &[u8], out: &mut Vec<u8>) -> bool {
    let mut i = 0;
    let mut run = 0;
    let mut last = 256;
    while i < x.len() {
        let b = x[i];
        i += 1;
        if u16::from(b) == last {
            run += 1;
        } else {
            (run, last) = (1, u16::from(b));
        }
        out.push(b);
        if run == 4 {
            if i == x.len() {
                return false;
            }
            out.resize(out.len() + usize::from(x[i]), b);
            i += 1;
            (run, last) = (0, 256);
        }
    }
    true
}

/// A set of code lengths as libbzip2 reads it: for each symbol its code, if its decoder can come to it
#[derive(Clone)]
pub struct Code {
    pub lens: Vec<u8>,
    pub code: Vec<Option<u32>>,
}
impl Code {
    pub fn new(lens: Vec<u8>) -> Code {
        let min = *lens.iter().min().unwrap() as usize;
        let max = *lens.iter().max().unwrap() as usize;
        let mut limit = [-1i64; 24];
        let mut code = vec![None; lens.len()];
        let mut c = 0i64;
        for l in min..=max {
            for (s, _) in lens.iter().enumerate().filter(|x| usize::from(*x.1) == l) {
                // is it a code of l bits at all, and does no shorter length take it?
                if c < 1 << l && (min..l).all(|k| c >> (l - k) > limit[k]) {
                    code[s] = Some(c as u32);
                }
                c += 1;
            }
            limit[l] = c - 1;
            c *= 2;
        }
        Code { lens, code }
    }
    pub fn takes(&self, used: impl Iterator<Item = usize>) -> bool {
        let mut used = used;
        used.all(|s| self.code[s].is_some())
    }
}

/// Lengths of a Huffman code, none over `most`
pub fn huffman(freq: &[u32], most: u8) -> Vec<u8> {
    let mut w: Vec<u64> = freq.iter().map(|&f| u64::from(f.max(1))).collect();
    loop {
        let n = w.len();
        let mut parent = vec![0usize; 2 * n];
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>> =
            w.iter().enumerate().map(|(i, &x)| std::cmp::Reverse((x, i))).collect();
        let mut next = n;
        while heap.len() > 1 {
            let a = heap.pop().unwrap().0;
            let b = heap.pop().unwrap().0;
            parent[a.1] = next;
            parent[b.1] = next;
            heap.push(std::cmp::Reverse((a.0 + b.0, next)));
            next += 1;
        }
        let root = next - 1;
        let mut depth = vec![0u8; next];
        for i in (0..root).rev() {
            depth[i] = depth[parent[i]].saturating_add(1);
        }
        let l: Vec<u8> = depth[..n].iter().map(|&d| d.max(1)).collect();
        if *l.iter().max().unwrap() <= most {
            return l;
        }
        for x in &mut w {
            *x = 1 + *x / 2;
        }
    }
}

/// What is wrong with a block, if something is to be
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Wrong {
    #[default]
    Nothing,
    Magic,
    Crc,
    Random,
    Origin,
    OriginFar,
    TooLong(usize),
    NoBytes,
    Tables(usize),
    NoSelectors,
    Selector,
    LengthUsed,
    LengthUnused,
    FewSelectors,
    NoCode,
    LongRun,
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub rows: usize,
    pub from: u64,
    pub to: u64,
    pub raw: Vec<u8>,
    pub crc: u32,
    pub sound: bool,
    pub what: String,
    /// a second magic stands in it
    pub twice: bool,
}

/// How many rows a run symbol sequence takes: bijective digits of `n`
fn digits(syms: &mut Vec<u16>, mut n: usize) {
    while n > 0 {
        let d = if n % 2 == 1 { 1 } else { 2 };
        syms.push(d as u16 - 1);
        n = (n - d) / 2;
    }
}

/// The widths of runs and ranks of literals
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub values: usize,
    pub rows: usize,
    pub width: u8,
    pub mean: f64,
    pub deep: u8,
    pub strips: usize,
}

/// steps up and down before the first length of all, in pairs (4 bits)
pub static PAIRS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// no output is made: only the readers are looked at
pub static QUICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static SMALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn shape(rng: &mut Rng, max: usize) -> Shape {
    if SMALL.load(std::sync::atomic::Ordering::Relaxed) && !rng.one_in(20) {
        return Shape {
            values: rng.pick(&[1, 2, 3, 30, 33, 100, 200, 254, 255, 256]),
            rows: rng.pick(&[1, 2, 40, 49, 50, 51, 99, 100, 101, 700, 3000]) + rng.below(3),
            width: rng.below(6) as u8,
            mean: rng.pick(&[1.0, 1.0, 2.0, 10.0]),
            deep: rng.below(6) as u8,
            strips: rng.pick(&[0, 0, 200, 20]),
        };
    }
    if max > 300_000 && rng.one_in(4) {
        // as many strips as may be, or nearly
        return Shape {
            values: rng.pick(&[2, 5, 30, 60, 250, 255]),
            rows: rng.range(max / 2, max),
            width: 6,
            mean: rng.pick(&[8.0, 14.0, 16.0, 17.0, 20.0, 30.0]) + 3.0 * rng.unit(),
            deep: rng.below(6) as u8,
            strips: rng.pick(&[0, 0, 100, 5]),
        };
    }
    if rng.one_in(25) {
        // a bit a symbol, and as many symbols as there may be
        return Shape { values: rng.range(2, 3), rows: max - rng.pick(&[0, 0, 1, 50]), width: 1, mean: 1.0, deep: 2, strips: 0 };
    }
    if !rng.one_in(3) {
        // one that the fronts take, or nearly
        return Shape {
            values: match rng.below(6) {
                0 => 255,
                1 => rng.range(2, 40),
                2 => rng.range(60, 70),
                _ => rng.range(30, 255),
            },
            rows: match rng.below(4) {
                0 => max,
                1 => max - rng.below(300),
                _ => rng.range((max * 3 / 5).max(65_500), max),
            },
            width: rng.below(6) as u8,
            mean: 4.5 + 14.0 * rng.unit(),
            deep: rng.below(6) as u8,
            strips: rng.pick(&[0, 0, 1000, 200, 50, 20]),
        };
    }
    let values = match rng.below(12) {
        0 => rng.range(1, 3),
        1 => rng.range(29, 36),
        2 => rng.range(60, 100),
        3 => rng.range(250, 254),
        4 | 5 => 255,
        6 => 256,
        _ => rng.range(2, 256),
    };
    let rows = match rng.below(10) {
        0 => rng.range(1, 60),
        1 => rng.range(1, max),
        2 => max,
        3 => max - rng.below(40),
        4 => 65_536 + rng.below(5) - 2,
        _ => rng.range(65_536, max),
    };
    // the mean width decides which fronts take the block
    let mean = match rng.below(8) {
        0 => 1.0 + rng.unit(),
        1 => 2.0 + 3.0 * rng.unit(),
        2..=5 => 6.0 + 10.0 * rng.unit(),
        6 => 10.0 + 60.0 * rng.unit(),
        _ => 40.0 + 1000.0 * rng.unit() * rng.unit(),
    };
    Shape {
        values,
        rows: rows.min(max),
        width: rng.below(6) as u8,
        mean,
        deep: rng.below(6) as u8,
        strips: rng.pick(&[0, 0, 200, 50, 20, 8, 3]),
    }
}

pub fn symbols(rng: &mut Rng, s: Shape) -> Vec<u16> {
    let mut syms = Vec::new();
    let mut n = 0;
    let width = |rng: &mut Rng| -> usize {
        if s.strips > 0 && rng.one_in(s.strips) {
            return match rng.below(6) {
                0 => rng.range(15, 18),
                1 => rng.range(125, 130),
                2 => 127 * rng.range(1, 6) + rng.below(3) - 1,
                3 => rng.range(17, 5000),
                4 => (1 << rng.range(4, 14)) + rng.below(3) - 1,
                _ => rng.range(17, 60),
            };
        }
        let m = s.mean;
        let w = match s.width {
            6 => m + 6.0 * rng.unit() * rng.unit(),
            0 => m,
            1 => 1.0 + 2.0 * (m - 1.0) * rng.unit(),
            2 => 1.0 - (m - 1.0).max(0.01) * (1.0 - rng.unit()).ln(),
            // one row, or 16
            3 => {
                if rng.unit() * 15.0 < (m - 1.0).min(15.0) {
                    16.0
                } else {
                    1.0
                }
            }
            4 => {
                if rng.unit() < 0.7 {
                    1.0
                } else {
                    1.0 + (m - 1.0) / 0.3
                }
            }
            _ => 1.0 + 3.0 * (m - 1.0) * rng.unit() * rng.unit(),
        };
        (w as usize).max(1)
    };
    // the run before the first literal
    if s.values == 1 {
        digits(&mut syms, s.rows);
        return syms;
    }
    if rng.one_in(3) {
        let w = match rng.below(5) {
            0 => rng.range(1, 3),
            1 => rng.range(14, 18),
            2 => rng.range(17, 4000),
            _ => width(rng),
        }
        .min(s.rows);
        digits(&mut syms, w);
        n += w;
    }
    let top = s.values - 1;
    let mut round = 0;
    while n < s.rows {
        let r = match s.deep {
            0 => rng.range(1, top),
            1 => 1 + ((top as f64) * rng.unit().powi(4)) as usize,
            2 => 1 + ((top as f64) * rng.unit().powi(12)) as usize,
            3 => {
                if rng.one_in(30) {
                    rng.range(1, top)
                } else {
                    rng.range(1, top.min(6))
                }
            }
            4 => {
                round += 1;
                // mostly the deepest or those next to the slots' border
                match round % 5 {
                    0 => top,
                    1 => rng.range(30, 34).min(top),
                    2 => rng.range(62, 66).min(top),
                    3 => rng.range(94, 98).min(top),
                    _ => 1,
                }
            }
            _ => {
                if rng.one_in(200) {
                    rng.range(1, top)
                } else {
                    rng.range(1, top.min(30))
                }
            }
        }
        .min(top);
        let w = width(rng).min(s.rows - n);
        syms.push(r as u16 + 1);
        digits(&mut syms, w - 1);
        n += w;
    }
    syms
}

/// How the tables of a block come to be
fn tables(rng: &mut Rng, syms: &[u16], eob: u16, groups: usize, n: usize) -> (Vec<Code>, Vec<u8>, &'static str) {
    let alpha = usize::from(eob) + 1;
    // the selectors first: each group's table, by a chain that stays a while
    let stay = rng.pick(&[0, 1, 3, 10, 100, 100_000]);
    let mut now = rng.below(groups) as u8;
    let sel: Vec<u8> = (0..n)
        .map(|_| {
            if stay == 0 || rng.one_in(stay) {
                now = rng.below(groups) as u8;
            }
            now
        })
        .collect();
    let most = rng.pick(&[17u8, 20, 20, 12, 10]).max((usize::BITS - alpha.leading_zeros()) as u8);
    let mut freq = vec![vec![0u32; alpha]; groups];
    for (g, c) in syms.chunks(50).enumerate() {
        for &s in c {
            freq[usize::from(sel[g])][usize::from(s)] += 1;
        }
    }
    freq[usize::from(sel[n - 1])][usize::from(eob)] += 1;
    let kind = rng.below(10);
    let name = ["huffman", "huffman", "huffman", "huffman", "longer", "flat", "steps", "random", "over", "mixed"][kind];
    let mut codes = Vec::new();
    for (g, f) in freq.iter().enumerate() {
        let base = huffman(f, most);
        let kind = if kind == 9 { rng.below(9) } else { kind };
        let lens = match kind {
            4 => {
                let by = rng.range(1, 3) as u8;
                base.iter().map(|&l| (l + if rng.one_in(3) { by } else { 0 }).min(20)).collect()
            }
            5 => {
                let least = (usize::BITS - (alpha - 1).leading_zeros()).max(1) as usize;
                vec![rng.range(least, 20) as u8; alpha]
            }
            6 => {
                // 1, 2, 3 and so on in the order of how often, the rest as long as need be
                let mut order: Vec<usize> = (0..alpha).collect();
                order.sort_by_key(|&s| std::cmp::Reverse(f[s]));
                let head = rng.range(1, 11.min(alpha - 1));
                let rest = usize::BITS - (alpha - head).leading_zeros();
                let mut l = vec![(head as u32 + rest).min(20) as u8; alpha];
                for (i, &s) in order[..head].iter().enumerate() {
                    l[s] = i as u8 + 1;
                }
                l
            }
            7 => (0..alpha).map(|_| rng.range(9, 20) as u8).collect(),
            8 => {
                // too many codes: the ones in use stay in reach, mostly
                let mut l = base.clone();
                for s in 0..alpha {
                    if f[s] == 0 && rng.one_in(2) {
                        l[s] = rng.range(1, 20) as u8;
                    }
                }
                let c = Code::new(l.clone());
                if !c.takes((0..alpha).filter(|&s| f[s] > 0)) {
                    // only as long as the longest in use, then
                    let top = (0..alpha).filter(|&s| f[s] > 0).map(|s| base[s]).max().unwrap_or(1);
                    for s in 0..alpha {
                        l[s] = if f[s] == 0 { rng.range(usize::from(top), 20) as u8 } else { base[s] };
                    }
                }
                l
            }
            _ => base.clone(),
        };
        let mut c = Code::new(lens);
        if !c.takes((0..alpha).filter(|&s| f[s] > 0)) {
            c = Code::new(base);
            assert!(c.takes((0..alpha).filter(|&s| f[s] > 0)), "{g}");
        }
        codes.push(c);
    }
    (codes, sel, name)
}

fn put_lengths(rng: &mut Rng, b: &mut Bits, lens: &[u8], detours: usize, wrong: bool) {
    let bad = if wrong { rng.below(lens.len()) } else { usize::MAX };
    let mut now = i32::from(lens[0]);
    if rng.one_in(4) {
        now = (now + rng.range(0, 6) as i32 - 3).clamp(1, 20);
    }
    if bad == 0 && rng.one_in(2) {
        // begins outside, and comes back
        now = rng.pick(&[0, 21, 22, 31]);
    }
    b.put(now as u64, 5);
    let pairs = PAIRS.swap(0, std::sync::atomic::Ordering::Relaxed);
    let two = if now < 20 { 0b1011 } else { 0b1110 };
    let eight = (0..8).fold(0u64, |v, _| v << 4 | two);
    for _ in 0..pairs / 8 {
        b.put(eight, 32);
    }
    for _ in 0..pairs % 8 {
        b.put(two, 4);
    }
    for (i, &l) in lens.iter().enumerate() {
        if i == bad && (1..=20).contains(&now) {
            // to 0 or 21, and back
            let (up, down) = if rng.one_in(2) { (0b10, 0b11) } else { (0b11, 0b10) };
            let n = if up == 0b10 { 21 - now } else { now };
            for _ in 0..n {
                b.put(up, 2);
            }
            for _ in 0..n {
                b.put(down, 2);
            }
        }
        if detours > 0 && rng.one_in(detours) {
            // up and down again for nothing
            for _ in 0..rng.pick(&[1, 1, 2, 5, 40]) {
                let k = rng.range(1, 19) as i32;
                let (first, then, k) = if rng.one_in(2) { (0b10, 0b11, k.min(20 - now)) } else { (0b11, 0b10, k.min(now - 1)) };
                for _ in 0..k {
                    b.put(first, 2);
                }
                for _ in 0..k {
                    b.put(then, 2);
                }
            }
        }
        let l = i32::from(l);
        while now != l {
            b.put(if now < l { 0b10 } else { 0b11 }, 2);
            now += (l - now).signum();
        }
        b.put(0, 1);
    }
}

/// One block onto `b`, for a stream of `level`
pub fn block(rng: &mut Rng, b: &mut Bits, level: usize, wrong: Wrong, given: Option<Shape>, real: &[Vec<u8>]) -> Block {
    let max = level * 100_000;
    let mut s = given.unwrap_or_else(|| shape(rng, max));
    if let Wrong::TooLong(by) = wrong {
        s.rows = max + by;
    }
    if wrong == Wrong::LongRun {
        s.rows = max + if rng.one_in(10) { rng.range(1, 2_000_000) } else { rng.range(1, 9000) };
        s.values = 1;
    }
    let quick = QUICK.load(std::sync::atomic::Ordering::Relaxed);
    let inside = wrong == Wrong::Nothing && rng.one_in(60);
    if inside {
        s.values = 254;
    }
    let (mut syms, mut seq): (Vec<u16>, Vec<u8>) = (Vec::new(), (0..=255).collect());
    let (l, mut p, mut ways) = if !matches!(wrong, Wrong::TooLong(_) | Wrong::LongRun) && !inside && !rng.one_in(if quick { 1 } else { 3 }) {
        // text, sorted
        s.rows = s.rows.max(5);
        let small = SMALL.load(std::sync::atomic::Ordering::Relaxed);
        let most = if rng.one_in(if small { 200 } else { 4 }) { max } else { s.rows };
        let much = if rng.one_in(3) { 4 * most } else { most };
        let mut x = rle1(&text(rng, much, real), most);
        if rng.one_in(if small { 200 } else { 3 }) && x.len() < max {
            // the block is as long as it may be, or nearly
            x.extend(rle1(&text(rng, max, real), max - x.len()));
        }
        let (l, p) = sorted(&x);
        let mut has = [false; 256];
        l.iter().for_each(|&b| has[usize::from(b)] = true);
        if rng.one_in(20) {
            // bytes that the block says it has, and has not
            for _ in 0..rng.range(1, 100) {
                has[rng.below(256)] = true;
            }
        }
        seq.retain(|&b| has[usize::from(b)]);
        syms = encode(&l, &seq);
        s.values = seq.len();
        (l, p, 1)
    } else {
        while seq.len() > s.values {
            seq.remove(rng.below(seq.len()));
        }
        syms.extend(symbols(rng, s));
        if inside {
            // a magic in the codes: each is a symbol's number
            let at = rng.below(syms.len());
            if at + 6 < syms.len() {
                syms.splice(at..at + 6, [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
            }
        }
        let mut l = column(&syms, &seq);
        let mut ways = 0;
        if !inside && !quick && !rng.one_in(6) {
            one_way(&mut l);
            ways = WAYS.load(std::sync::atomic::Ordering::Relaxed);
            syms = encode(&l, &seq);
        }
        let rows = l.len();
        let p = match rng.below(6) {
            0 => 0,
            1 => rows - 1,
            2 => 65_536.min(rows - 1),
            3 => 65_535.min(rows - 1),
            _ => rng.below(rows),
        };
        (l, p, ways)
    };
    let rows = l.len();
    if rng.one_in(8) {
        // another row to begin at: the text turned
        p = rng.pick(&[0, rows - 1, 65_536.min(rows - 1), rows / 2]);
        ways += 1000;
    }
    let mut raw = Vec::new();
    let mut whole = quick;
    for _ in 0..if quick { 0 } else { 20 } {
        raw.clear();
        whole = unrle(&inverse(&l, p), &mut raw);
        if whole {
            break;
        }
        p = rng.below(rows);
    }
    let mut c = crc(&raw);
    let mut origin = p as u64;
    match wrong {
        Wrong::Origin => origin = rng.range(rows, max + 10) as u64,
        Wrong::OriginFar => origin = rng.range(max + 11, (1 << 24) - 1) as u64,
        Wrong::Random => origin |= 1 << 24,
        Wrong::Crc => c ^= 1 << rng.below(32),
        _ => {}
    }
    let from = b.at();
    b.put48(if wrong == Wrong::Magic { MAGIC ^ 1 << rng.below(48) } else { MAGIC });
    b.put(u64::from(c), 32);
    b.put(origin, 25);
    let mut use_ = [0u16; 16];
    for &x in &seq {
        use_[usize::from(x >> 4)] |= 0x8000 >> (x & 15);
    }
    if wrong == Wrong::NoBytes {
        use_ = [0; 16];
    }
    let have = (0..16).fold(0u16, |v, i| v << 1 | u16::from(use_[i] != 0));
    b.put(u64::from(have), 16);
    for x in use_.iter().filter(|&&x| x != 0) {
        b.put(u64::from(*x), 16);
    }
    let eob = seq.len() as u16 + 1;
    let groups = rng.range(2, 6);
    let need = (syms.len() + 1).div_ceil(50);
    let (mut codes, mut sel, name) = tables(rng, &syms, eob, groups, need);
    if inside {
        codes = vec![Code::new(vec![8; 256]); groups];
    }
    // more selectors than there are groups
    let more = match rng.below(14) {
        0 => rng.range(1, 3),
        1 => rng.range(1, 2000),
        2 => 18_002usize.saturating_sub(need),
        3 => 18_003usize.saturating_sub(need),
        4 => 32_767 - need.min(32_767),
        5 => rng.below(32_767 - need.min(32_766)),
        _ => 0,
    };
    let mut selectors = Vec::new();
    let few = if wrong == Wrong::FewSelectors { rng.range(1, need) } else { 0 };
    sel.truncate(need - few);
    let real = sel.len();
    if few == 0 {
        let stay = rng.pick(&[1, 4, 1000]);
        let mut now = *sel.last().unwrap();
        for _ in 0..more {
            if rng.one_in(stay) {
                now = rng.below(groups) as u8;
            }
            sel.push(now);
        }
    }
    let mut order: Vec<u8> = (0..6).collect();
    for &g in &sel {
        let j = order.iter().position(|&x| x == g).unwrap();
        order[..=j].rotate_right(1);
        selectors.push(j);
    }
    let count = match wrong {
        Wrong::NoSelectors => 0,
        _ => sel.len(),
    };
    b.put(if let Wrong::Tables(n) = wrong { n } else { groups } as u64, 3);
    b.put(count as u64, 15);
    let bad = if wrong == Wrong::Selector {
        // in the ones that are used, or in those past them
        if sel.len() > real && rng.one_in(2) {
            rng.range(real, sel.len() - 1)
        } else {
            rng.below(sel.len())
        }
    } else {
        usize::MAX
    };
    // a magic among the selectors nobody uses
    let magic = (sel.len() > real + 60 && groups >= 3 && rng.one_in(40)).then(|| rng.range(real + 1, sel.len() - 40));
    let mut skip = 0;
    for (i, &j) in selectors.iter().enumerate() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if magic == Some(i) {
            // its bits are zeros and pairs of ones at most: as many selectors as zeros. The last bit is a one
            b.put48(MAGIC);
            b.put(0, 1);
            skip = (!(MAGIC << 1) & ((1 << 49) - 1)).count_ones() as usize - 1;
            continue;
        }
        let j = if i == bad { groups + rng.below(3) } else { j };
        b.put((1 << j) - 1, j as u32);
        b.put(0, 1);
    }
    let detours = rng.pick(&[0, 0, 0, 0, 50, 3]);
    let used: Vec<bool> = (0..groups).map(|g| sel[..real.min(sel.len())].contains(&(g as u8))).collect();
    let victim = match wrong {
        Wrong::LengthUsed => (0..groups).find(|&g| used[g]),
        Wrong::LengthUnused => (0..groups).find(|&g| !used[g]),
        _ => None,
    };
    let mut sound = wrong == Wrong::Nothing && whole;
    if matches!(wrong, Wrong::LengthUnused) && victim.is_none() {
        sound = whole;
    }
    for (g, c) in codes.iter().enumerate() {
        put_lengths(rng, b, &c.lens, detours, victim == Some(g));
    }
    let body = b.at();
    let missing = (wrong == Wrong::NoCode).then(|| rng.below(syms.len()));
    for (i, &s) in syms.iter().chain([&eob]).enumerate() {
        let g = i / 50;
        let c = &codes[usize::from(sel.get(g).or(sel.last()).copied().unwrap_or(0))];
        if missing == Some(i) {
            b.put(0xffff_f, 20);
        }
        let s = usize::from(s);
        b.put(u64::from(c.code[s].unwrap_or(0)), c.lens[s].into());
    }
    let to = b.at();
    Block {
        rows,
        from,
        to,
        crc: c,
        sound,
        twice: magic.is_some() || inside,
        what: format!(
            "L{level} {wrong:?} ways {} rows {rows} syms {} values {} p {origin} groups {groups} sel {need}+{} {name} bits {} (header {}) {s:?}",
            ways,
            syms.len(),
            seq.len(),
            sel.len() as i64 - need as i64,
            to - from,
            body - from,
        ),
        raw,
    }
}
