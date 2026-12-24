//! H1. Paths on starts of common B-row windows, with a monotone upper
//! envelope for constant-choice subintervals. All coordinates are biased
//! by B-1 so the first virtual origin has rank zero.
#[derive(Clone, Copy)]
struct Jump<const D: usize> {
    lo: u32,
    hi: u32,
    delta: u32,
    letters: [u8; D],
}
impl<const D: usize> Jump<D> {
    const END: Self = Self {
        lo: u32::MAX,
        hi: u32::MAX,
        delta: 0,
        letters: [0; D],
    };
}
#[derive(Default)]
struct Level<const D: usize> {
    jumps: Vec<Jump<D>>,
    dir: Vec<u16>,
}
impl<const D: usize> Level<D> {
    // The last interval is a sentinel. The last legal start in successive
    // intervals is separated by at least B, so at most one correction.
    fn index<const B: u32>(&mut self, limit: u32) {
        let n = limit.div_ceil(B) as usize;
        self.dir.clear();
        self.dir.reserve(n);
        for (i, x) in self.jumps.iter().enumerate() {
            let end = if x.hi == u32::MAX {
                n
            } else {
                x.hi.div_ceil(B) as usize
            };
            debug_assert!(end >= self.dir.len() && i <= u16::MAX as usize);
            self.dir.resize(end, i as u16);
        }
        debug_assert_eq!(self.dir.len(), n);
    }
    #[inline(always)]
    fn find<const B: u32>(&self, x: u32) -> usize {
        let i = self.dir[(x / B) as usize] as usize;
        i + usize::from(self.jumps[i].hi <= x)
    }
    fn double<const B: u32, const W: usize>(&self, dst: &mut Level<W>, limit: u32) {
        assert_eq!(W, 2 * D);
        dst.jumps.clear();
        for x in &self.jumps[..self.jumps.len() - 1] {
            let l = x.lo.wrapping_add(x.delta);
            let h = x.hi.wrapping_add(x.delta);
            let mut j = self.find::<B>(l);
            loop {
                let y = self.jumps[j];
                if y.lo >= h {
                    break;
                }
                let mut letters = [0; W];
                letters[..D].copy_from_slice(&x.letters);
                letters[D..].copy_from_slice(&y.letters);
                dst.jumps.push(Jump {
                    lo: l.max(y.lo).wrapping_sub(x.delta),
                    hi: h.min(y.hi).wrapping_sub(x.delta),
                    delta: x.delta.wrapping_add(y.delta),
                    letters,
                });
                j += 1;
            }
        }
        dst.jumps.push(Jump::END);
        dst.index::<B>(limit);
    }
    #[inline(always)]
    fn probe<const B: u32>(&self, x: &mut u32, w: &mut u32, data: &mut Vec<u8>) -> bool {
        let j = self.find::<B>(*x);
        let z = self.jumps[j];
        if z.lo > *x {
            *w = (*w).min(z.lo - *x);
            return false;
        }
        *w = (*w).min(z.hi - *x);
        data.extend_from_slice(&z.letters);
        *x = x.wrapping_add(z.delta);
        true
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Choice {
    lo: u32,
    hi: u32,
    delta: u32,
    at: u32,
    len: u32,
}
impl Choice {
    fn slice(self, data: &[u8]) -> &[u8] {
        &data[self.at as usize..(self.at + self.len) as usize]
    }
}
#[derive(Default)]
pub struct Product<const B: u32> {
    cols: Vec<(u32, u32, u32, u8)>,
    hist: Vec<u32>,
    single: Level<1>,
    pair: Level<2>,
    four: Level<4>,
    eight: Level<8>,
    top: Level<16>,
    pub entries: usize,
    pub positive: usize,
    mass: u32,
    choices: Vec<Choice>,
    words: Vec<u8>,
    initial: Choice,
    mark: u32,
    limit: u32,
}
fn capacity<T>(x: &Vec<T>) -> usize {
    x.capacity() * std::mem::size_of::<T>()
}
impl<const B: u32> Product<B> {
    pub fn memory(&self) -> usize {
        capacity(&self.cols)
            + capacity(&self.hist)
            + capacity(&self.single.dir)
            + capacity(&self.single.jumps)
            + capacity(&self.pair.dir)
            + capacity(&self.pair.jumps)
            + capacity(&self.four.dir)
            + capacity(&self.four.jumps)
            + capacity(&self.eight.dir)
            + capacity(&self.eight.jumps)
            + capacity(&self.top.dir)
            + capacity(&self.top.jumps)
            + capacity(&self.choices)
            + capacity(&self.words)
    }
    pub fn counts(&self) -> [usize; 6] {
        let covered = self
            .choices
            .iter()
            .map(|z| (z.hi - z.lo.max(B - 1)) as usize)
            .sum();
        let extra = if self.initial.at as usize >= self.words.len() || self.initial.len == 0 {
            0
        } else {
            let i = self.choices.partition_point(|x| x.hi <= self.mark);
            if i == self.choices.len() || self.mark < self.choices[i].lo {
                self.initial.len as usize
            } else {
                0
            }
        };
        [
            self.entries,
            self.positive,
            self.words.len() - extra,
            covered,
            self.choices.len(),
            extra,
        ]
    }

    #[inline(never)]
    pub fn base(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || r.len() > n as usize {
            return false;
        }
        let mut hist = [0u64; 256];
        let mut s = B - 1;
        self.cols.clear();
        let mut i = 0;
        let mut mass = 0;
        while i < r.len() {
            let a = r[i];
            let c = (a >> 8) as usize;
            i += 1;
            let mut w = (a & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == a >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1;
                }
            }
            if w == 0 {
                return false;
            }
            let m = hist[c];
            hist[c] = m + w as u64;
            if w >= B {
                let u = w - (B - 1);
                self.cols.push((s, m as u32, u, c as u8));
                hist[c] += 1u64 << 32;
                mass += u;
            }
            s += w;
        }
        if s != n + B - 1 || self.cols.len() > 65535 {
            return false;
        }
        self.mark = p + B - 1;
        self.limit = s;
        self.mass = mass;
        let mut rank = B - 1;
        let mut pos = 0;
        let mut start = [0usize; 256];
        self.hist.resize(257, 0);
        for c in 0..256 {
            self.hist[c] = rank;
            start[c] = pos;
            let a = hist[c];
            rank += a as u32;
            pos += (a >> 32) as usize;
        }
        self.hist[256] = rank;
        self.single.jumps.resize(pos + 1, Jump::END);
        self.single.jumps[pos] = Jump::END;
        for &(s, u, w, c) in &self.cols {
            let i = &mut start[c as usize];
            let t = u + self.hist[c as usize];
            self.single.jumps[*i] = Jump {
                lo: t,
                hi: t + w,
                delta: s.wrapping_sub(t),
                letters: [c],
            };
            *i += 1
        }
        self.single.index::<B>(self.limit);
        true
    }
    #[inline(always)]
    fn follow<const FAST: bool>(&mut self, q: u32, mut width: u32) -> (Choice, u32) {
        let at = self.words.len() as u32;
        let mut x = q;
        if FAST {
            while self.top.probe::<B>(&mut x, &mut width, &mut self.words) {}
            self.eight.probe::<B>(&mut x, &mut width, &mut self.words);
            self.four.probe::<B>(&mut x, &mut width, &mut self.words);
            self.pair.probe::<B>(&mut x, &mut width, &mut self.words);
            self.single.probe::<B>(&mut x, &mut width, &mut self.words);
        } else {
            while self.single.probe::<B>(&mut x, &mut width, &mut self.words) {}
        }
        debug_assert!(width > 0);
        (
            Choice {
                lo: q,
                hi: (q + width + B - 1).min(self.limit),
                delta: x.wrapping_sub(q),
                at,
                len: self.words.len() as u32 - at,
            },
            width,
        )
    }
    #[inline(always)]
    fn accept(&mut self, mut z: Choice) {
        // Increasing right endpoints and starts. Equal lengths choose older.
        while let Some(prev) = self.choices.last_mut() {
            if prev.hi <= z.lo {
                break;
            }
            if prev.len >= z.len {
                z.lo = prev.hi;
                break;
            }
            if prev.lo < z.lo {
                prev.hi = z.lo;
                break;
            }
            self.choices.pop();
        }
        if z.lo < z.hi {
            self.choices.push(z)
        }
    }
    #[inline(always)]
    fn lookup(&self, x: u32) -> Option<Choice> {
        let j = self.choices.partition_point(|z| z.hi <= x);
        self.choices.get(j).copied().filter(|z| z.lo <= x)
    }
    #[inline(never)]
    pub fn build<const FAST: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.base(r, n, p) {
            return false;
        }
        if FAST {
            self.single.double::<B, 2>(&mut self.pair, self.limit);
            self.pair.double::<B, 4>(&mut self.four, self.limit);
            self.four.double::<B, 8>(&mut self.eight, self.limit);
            self.eight.double::<B, 16>(&mut self.top, self.limit);
        }
        self.entries = 0;
        self.positive = 0;
        self.words.clear();
        self.choices.clear();
        let mut q = 0;
        let mut accounted = 0u64;
        for j in 0..=self.cols.len() {
            let (s, _, u, _) = if j < self.cols.len() {
                self.cols[j]
            } else {
                (self.limit, 0, 0, 0)
            };
            while q < s {
                let (z, w) = self.follow::<FAST>(q, s - q);
                accounted += w as u64 * z.len as u64;
                self.entries += 1;
                self.positive += usize::from(z.len > 0);
                self.accept(z);
                q += w;
            }
            q = s + u;
        }
        if accounted != self.mass as u64 {
            return false;
        }
        self.initial = match self.lookup(self.mark) {
            Some(z) => z,
            None => self.follow::<FAST>(self.mark, 1).0,
        };
        true
    }
    // Untimed scalar check, deliberately computes f from the original column.
    pub fn test(&self, r: &[u16]) -> (Vec<u8>, usize) {
        let n = (self.limit - (B - 1)) as usize;
        let mut f = vec![(0, 0u8); n];
        let mut pos = self.hist.clone();
        let mut j = B - 1;
        for &z in r {
            let c = (z >> 8) as usize;
            for _ in 0..z & 255 {
                f[(pos[c] - (B - 1)) as usize] = (j, c as u8);
                pos[c] += 1;
                j += 1;
            }
        }
        let mut out = Vec::with_capacity(n);
        let mut v = 0;
        let mut x = self.mark;
        while out.len() < n {
            let z = if v == 0 {
                self.initial
            } else {
                self.lookup(x).unwrap()
            };
            out.extend_from_slice(z.slice(&self.words));
            x = x.wrapping_add(z.delta);
            let (y, c) = f[(x - (B - 1)) as usize];
            out.push(c);
            x = y;
            v += 1
        }
        out.truncate(n);
        (out, v)
    }
}

#[cfg(edge)]
#[path = "edge.rs"]
mod edges;
#[cfg(edge)]
pub use edges::Program;

#[cfg(addr)]
#[path = "sparseaddr.rs"]
mod sparseaddr;

#[cfg(multi)]
#[path = "multioracle.rs"]
pub mod multioracle;
