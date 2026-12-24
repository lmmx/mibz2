//! G3a. A level is just the sufficiently wide text intervals, in original
//! Psi source order. The index is transient and references only that level.
const B: u32 = 32;
#[derive(Clone, Copy)]
struct Word<const W: usize> {
    s: u32,
    t: u32,
    w: u32,
    text: [u8; W],
}
impl<const W: usize> Word<W> {
    const EMPTY: Self = Self {
        s: 0,
        t: 0,
        w: 0,
        text: [0; W],
    };
}
#[derive(Default, Clone, Copy)]
struct Rank {
    bits: u64,
    base: u32,
}
#[derive(Clone, Copy)]
struct Large {
    offset: u32,
    dest: u32,
    w: u32,
    symbol: u8,
}
#[derive(Default)]
pub struct Product {
    raw: Vec<(u32, u8)>,
    large: Vec<Large>,
    first: Vec<Word<1>>,
    second: Vec<Word<2>>,
    fourth: Vec<Word<4>>,
    eighth: Vec<Word<8>>,
    last: Vec<Word<16>>,
    rank: Vec<Rank>,
    thin: Vec<u32>,
    hist: Vec<u32>,
    pos: Vec<u32>,
    rows: u32,
    origin: u32,
    pub corrections: u32,
}
#[inline(never)]
fn fold<const M: usize, const N: usize>(
    source: &[Word<M>],
    dest: &mut Vec<Word<N>>,
    rank: &mut [Rank],
) -> u32 {
    debug_assert_eq!(N, 2 * M);
    rank.fill(Rank::default());
    dest.clear();
    if source.is_empty() {
        return 0;
    }
    for z in source {
        let bin = (z.s + z.w - B) >> 5;
        let a = &mut rank[(bin >> 6) as usize];
        debug_assert_eq!(a.bits & (1u64 << (bin & 63)), 0);
        a.bits |= 1u64 << (bin & 63)
    }
    let mut prefix = 0;
    for z in rank.iter_mut() {
        z.base = prefix;
        prefix += z.bits.count_ones();
    }
    debug_assert_eq!(prefix as usize, source.len());
    let mut fixes = 0;
    for z in source {
        let cell = z.t >> 5;
        let a = rank[(cell >> 6) as usize];
        let mut j = (a.base + (a.bits & ((1u64 << (cell & 63)) - 1)).count_ones()) as usize;
        if j == source.len() {
            continue;
        }
        let y = source[j];
        let advance = u32::from(y.s + y.w - B < z.t);
        j += advance as usize;
        fixes += advance;
        let end = z.t + z.w - B;
        while let Some(q) = source.get(j) {
            if q.s > end {
                break;
            }
            let lo = q.s.max(z.t);
            let hi = (q.s + q.w).min(z.t + z.w);
            debug_assert!(hi - lo >= B);
            let mut text = [0u8; N];
            text[..M].copy_from_slice(&z.text);
            text[M..].copy_from_slice(&q.text);
            dest.push(Word {
                s: z.s + lo - z.t,
                t: q.t + lo - q.s,
                w: hi - lo,
                text,
            });
            j += 1;
        }
    }
    fixes
}
impl Product {
    pub fn memory(&self) -> usize {
        fn size<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        size(&self.raw)
            + size(&self.large)
            + size(&self.first)
            + size(&self.second)
            + size(&self.fourth)
            + size(&self.eighth)
            + size(&self.last)
            + size(&self.rank)
            + size(&self.thin)
            + size(&self.hist)
            + size(&self.pos)
    }
    pub fn fingerprint(&self) -> [usize; 6] {
        [
            self.thin.len(),
            self.first.len(),
            self.second.len(),
            self.fourth.len(),
            self.eighth.len(),
            self.last.len(),
        ]
    }
    pub fn final_width(&self) -> u32 {
        self.last.iter().map(|z| z.w).sum()
    }
    #[inline(never)]
    pub fn parse(&mut self, records: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || records.len() > n as usize {
            return false;
        }
        self.rows = n;
        self.origin = p;
        self.raw.clear();
        self.large.clear();
        self.raw.reserve(records.len());
        let mut sums = [0u64; 256];
        let mut s = 0;
        let mut i = 0;
        while i < records.len() {
            let word = records[i];
            i += 1;
            let c = (word >> 8) as usize;
            let mut w = (word & 255) as u32;
            if w == 127 {
                while i < records.len() && records[i] >> 8 == word >> 8 {
                    w += (records[i] & 255) as u32;
                    i += 1;
                }
            }
            if w == 0 {
                return false;
            }
            let a = sums[c];
            if w < B {
                self.raw.push((s << 5 | w, c as u8));
                sums[c] = a + w as u64 + (1 << 20);
            } else {
                self.large.push(Large {
                    offset: (a & 0xfffff) as u32,
                    dest: s,
                    w,
                    symbol: c as u8,
                });
                sums[c] = a + w as u64 + (1 << 40);
            }
            s += w;
        }
        if s != n {
            return false;
        }
        self.hist.resize(257, 0);
        self.pos.resize(256, 0);
        let (mut rows, mut small, mut big) = (0u32, 0u32, 0u32);
        let mut large = [0u32; 256];
        for (c, &a) in sums.iter().enumerate() {
            self.hist[c] = rows;
            self.pos[c] = small;
            large[c] = big;
            rows += (a & 0xfffff) as u32;
            small += ((a >> 20) & 0xfffff) as u32;
            big += (a >> 40) as u32;
        }
        self.hist[256] = rows;
        self.first.resize(big as usize, Word::EMPTY);
        for z in &self.large {
            let c = z.symbol as usize;
            let j = large[c];
            large[c] += 1;
            self.first[j as usize] = Word {
                s: self.hist[c] + z.offset,
                t: z.dest,
                w: z.w,
                text: [z.symbol],
            };
        }
        true
    }
    #[inline(never)]
    pub fn base(&mut self, records: &[u16], n: u32, p: u32) -> bool {
        if !self.parse(records, n, p) {
            return false;
        }
        self.thin.resize(self.raw.len(), 0);
        for &(code, c) in &self.raw {
            let idx = &mut self.pos[c as usize];
            self.thin[*idx as usize] = code;
            *idx += 1
        }
        self.rank
            .resize(n.div_ceil(B * 64) as usize, Rank::default());
        true
    }
    pub fn build(&mut self, records: &[u16], n: u32, p: u32) -> bool {
        if !self.base(records, n, p) {
            return false;
        }
        self.corrections = fold(&self.first, &mut self.second, &mut self.rank)
            + fold(&self.second, &mut self.fourth, &mut self.rank)
            + fold(&self.fourth, &mut self.eighth, &mut self.rank)
            + fold(&self.eighth, &mut self.last, &mut self.rank);
        true
    }

    /// Untimed decoder checks every interval's supporting letters and
    /// destination at every level. Dense scratch is made only here.
    pub fn test(&self) -> (Vec<u8>, usize, usize) {
        let n = self.rows as usize;
        let mut letters = vec![0u8; n];
        for c in 0..256 {
            letters[self.hist[c] as usize..self.hist[c + 1] as usize].fill(c as u8)
        }
        let mut single = Vec::with_capacity(n);
        let (mut i, mut j) = (0, 0);
        while single.len() < n {
            let (target, width) =
                if i < self.first.len() && self.first[i].s as usize == single.len() {
                    let z = self.first[i];
                    i += 1;
                    (z.t, z.w)
                } else {
                    let z = self.thin[j];
                    j += 1;
                    (z >> 5, z & 31)
                };
            single.extend(target..target + width)
        }
        assert_eq!((single.len(), i, j), (n, self.first.len(), self.thin.len()));
        let mut steps = vec![(0u32, 1u32); n];
        let mut text = Vec::new();
        fn apply<const M: usize>(
            v: &[Word<M>],
            a: &[u32],
            b: &[u8],
            steps: &mut [(u32, u32)],
            text: &mut Vec<u8>,
        ) {
            let mut prev = 0;
            for w in v {
                assert!(w.s >= prev && w.w >= B);
                prev = w.s + w.w;
                let index = text.len() as u32;
                text.extend_from_slice(&w.text);
                for q in w.s..w.s + w.w {
                    let mut x = q;
                    for &c in &w.text {
                        assert_eq!(b[x as usize], c);
                        x = a[x as usize]
                    }
                    assert_eq!(x, w.t + q - w.s);
                    steps[q as usize] = (index, M as u32)
                }
            }
        }
        apply(&self.first, &single, &letters, &mut steps, &mut text);
        apply(&self.second, &single, &letters, &mut steps, &mut text);
        apply(&self.fourth, &single, &letters, &mut steps, &mut text);
        apply(&self.eighth, &single, &letters, &mut steps, &mut text);
        apply(&self.last, &single, &letters, &mut steps, &mut text);
        let (mut literal, mut visits) = (0, 0);
        let mut out = Vec::with_capacity(n);
        let mut q = self.origin as usize;
        while out.len() < n {
            let (base, w) = steps[q];
            visits += 1;
            let count = (w as usize).min(n - out.len());
            literal += usize::from(count == 1);
            if w == 1 {
                out.push(letters[q])
            } else {
                out.extend_from_slice(&text[base as usize..base as usize + count])
            }
            // Fetch the actual destination from the product. Dense reference
            // above has checked every translated destination against Psi.
            fn advance<const M: usize>(v: &[Word<M>], q: usize) -> usize {
                let j = v.partition_point(|z| z.s as usize <= q) - 1;
                (v[j].t + q as u32 - v[j].s) as usize
            }
            q = match w {
                16 => advance(&self.last, q),
                8 => advance(&self.eighth, q),
                4 => advance(&self.fourth, q),
                2 => advance(&self.second, q),
                _ => single[q] as usize,
            };
        }
        (out, visits, literal)
    }
    pub fn check(&self, n: usize) -> Vec<u8> {
        assert_eq!(n, self.rows as usize);
        self.test().0
    }
}

#[cfg(mask_census)]
#[path = "maskcounts.rs"]
pub mod maskcounts;

#[cfg(residue)]
#[path = "residue.rs"]
pub mod residue;
