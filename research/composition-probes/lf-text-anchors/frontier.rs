//! New cuts only. All lookups on the base and power are rank over cut bits.
//! No entry per text row, path sorting, or materialized intermediate powers.
#![forbid(unsafe_code)]
mod corpus;
use std::time::Instant;

#[derive(Clone)]
struct Cuts {
    bits: Vec<u64>,
    before: Vec<u32>,
}
impl Cuts {
    fn new(n: usize) -> Self {
        let size = n.div_ceil(64);
        Self {
            bits: vec![0; size],
            before: vec![0; size],
        }
    }
    fn set(&mut self, i: u32) {
        self.bits[(i >> 6) as usize] |= 1 << (i & 63);
    }
    fn clear(&mut self, i: u32) {
        self.bits[(i >> 6) as usize] &= !(1 << (i & 63));
    }
    fn has(&self, i: u32) -> bool {
        self.bits[(i >> 6) as usize] >> (i & 63) & 1 != 0
    }
    fn index(&mut self) -> usize {
        let mut n = 0;
        for (w, p) in self.bits.iter().zip(&mut self.before) {
            *p = n;
            n += w.count_ones();
        }
        n as usize
    }
    #[inline(always)]
    fn id(&self, i: u32) -> usize {
        let j = (i >> 6) as usize;
        (self.before[j] + (self.bits[j] << (63 - (i & 63))).count_ones() - 1) as usize
    }
}
struct Runs {
    f: Cuts,
    l: Cuts,
    psi: Vec<u32>,
    lf: Vec<u32>,
    xs: Vec<u32>,
}
const MASK: u32 = 0x00ff_ffff;
#[inline(always)]
fn go(x: u32, d: u32) -> u32 {
    x.wrapping_add(d) & MASK
}
impl Runs {
    fn new(rec: &[u16], n: usize) -> Self {
        let (mut f, mut l) = (Cuts::new(n), Cuts::new(n));
        let mut counts = [0u32; 256];
        let mut num = [0usize; 256];
        let mut prev = None;
        for &w in rec {
            let c = (w >> 8) as usize;
            counts[c] += (w & 255) as u32;
            num[c] += usize::from(prev != Some(c));
            prev = Some(c);
        }
        let (mut off, mut r) = (0, 0);
        for i in 0..256 {
            let (a, b) = (counts[i], num[i]);
            counts[i] = off;
            off += a;
            num[i] = r;
            r += b;
        }
        assert_eq!(off as usize, n);
        let mut psi = vec![0; r];
        let mut xs = vec![0; r];
        let mut lf = Vec::with_capacity(r);
        let mut y = 0u32;
        prev = None;
        for &w in rec {
            let c = (w >> 8) as usize;
            if prev != Some(c) {
                let x = counts[c];
                f.set(x);
                l.set(y);
                xs[num[c]] = x;
                psi[num[c]] = y.wrapping_sub(x) & MASK | ((c as u32) << 24);
                lf.push(x.wrapping_sub(y) & MASK | ((c as u32) << 24));
                num[c] += 1;
                prev = Some(c);
            }
            counts[c] += (w & 255) as u32;
            y += (w & 255) as u32;
        }
        f.index();
        l.index();
        Self { f, l, psi, lf, xs }
    }
    fn step(&self, x: u32) -> (u32, u8) {
        let w = self.psi[self.f.id(x)];
        (go(x, w), (w >> 24) as u8)
    }
    fn back(&self, x: u32) -> (u32, u8) {
        let w = self.lf[self.l.id(x)];
        (go(x, w), (w >> 24) as u8)
    }
}
struct Jump<const T: usize> {
    cuts: Cuts,
    delta: Vec<u32>,
    words: Vec<[u8; T]>,
    births: usize,
    seeds: usize,
    loops: usize,
}
impl<const T: usize> Jump<T> {
    fn make(base: &Runs) -> Self {
        let mut cuts = base.f.clone();
        let mut tails = base.f.clone();
        let mut births = 0;
        // In each gap before a base cut, visit at most the last T rows.
        for &d in &base.xs {
            let mut y = d;
            for i in 1..=T {
                y = base.back(y).0;
                births += 1;
                if base.f.has(y) {
                    tails.clear(y);
                    break;
                }
                if i < T {
                    cuts.set(y);
                }
            }
        }
        let k = cuts.index();
        assert_eq!(k, births);
        let mut todo = base.f.clone();
        let mut jump = Self {
            cuts,
            delta: vec![0; k],
            words: vec![[0; T]; k],
            births,
            seeds: 0,
            loops: 0,
        };
        for &d in &base.xs {
            if tails.has(d) {
                jump.fill(base, d, &mut todo);
            }
        }
        // A component with all gaps <= T has no tail. Seed it once.
        for &d in &base.xs {
            if todo.has(d) {
                jump.loops += 1;
                jump.fill(base, d, &mut todo);
            }
        }
        jump
    }
    fn fill(&mut self, base: &Runs, mut x: u32, todo: &mut Cuts) {
        self.seeds += 1;
        let mut history = [0; T];
        let mut word = [0; T];
        let mut dest = x;
        for j in 0..T {
            history[j] = dest;
            (dest, word[j]) = base.step(dest);
        }
        let mut phase = 0;
        let mut left = T;
        loop {
            if base.f.has(x) {
                if !todo.has(x) {
                    break;
                }
                todo.clear(x);
                left = T;
            } else if left == 0 {
                break;
            }
            let id = self.cuts.id(x);
            self.delta[id] = dest.wrapping_sub(x) & MASK;
            self.words[id] = word;
            left -= 1;
            phase = (phase + T - 1) % T;
            dest = history[phase];
            let (y, c) = base.back(x);
            word.copy_within(0..T - 1, 1);
            word[0] = c;
            history[phase] = y;
            x = y;
        }
    }
    fn sample(&self, mut p: u32, n: usize) -> Vec<u32> {
        let mut v = Vec::with_capacity(n.div_ceil(T));
        for _ in 0..n.div_ceil(T) {
            let id = self.cuts.id(p);
            v.push(id as u32);
            p = go(p, self.delta[id]);
        }
        v
    }
    fn write(&self, v: &[u32], n: usize) -> Vec<u8> {
        let mut out = vec![0; n];
        for (chunk, &i) in out.chunks_mut(T).zip(v).rev() {
            chunk.copy_from_slice(&self.words[i as usize][..chunk.len()]);
        }
        out
    }
    fn verify(&self, base: &Runs, n: usize) {
        let mut k = 0;
        for (j, &bits) in self.cuts.bits.iter().enumerate() {
            let mut z = bits;
            while z != 0 {
                let x = j as u32 * 64 + z.trailing_zeros();
                assert!((x as usize) < n);
                let mut y = x;
                for &c in &self.words[k] {
                    let step = base.step(y);
                    assert_eq!(c, step.1);
                    y = step.0;
                }
                assert_eq!(go(x, self.delta[k]), y);
                z &= z - 1;
                k += 1;
            }
        }
        assert_eq!(k, self.delta.len());
    }
}
fn run<const T: usize>(b: &corpus::Block, base: &Runs, init: u128) {
    let k = mibz2::Kernels::detect();
    let start = Instant::now();
    let jump = Jump::<T>::make(base);
    let build = start.elapsed().as_nanos();
    let start = Instant::now();
    let v = jump.sample(b.p, b.n);
    let query = start.elapsed().as_nanos();
    let start = Instant::now();
    let pre = jump.write(&v, b.n);
    let emit = start.elapsed().as_nanos();
    let start = Instant::now();
    let mut out = Vec::new();
    mibz2::rle::unrle(&pre, &mut out, k).unwrap();
    let settle = start.elapsed().as_nanos();
    let start = Instant::now();
    let crc = mibz2::crc::crc32(&out, k);
    let check = start.elapsed().as_nanos();
    assert!(pre == b.pre && out == b.out && crc == b.crc);
    let mut used = vec![false; jump.births];
    for &i in &v {
        used[i as usize] = true;
    }
    if b.id % 53 == 1 {
        jump.verify(base, b.n);
    }
    let hits = used.iter().filter(|&&u| u).count();
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        b.id,
        b.n,
        b.m,
        T,
        jump.births,
        jump.seeds,
        jump.loops,
        v.len(),
        hits,
        init,
        build,
        query,
        emit,
        settle,
        check,
        out.len(),
        base.xs.len()
    );
}
#[cfg(overlap)]
mod overlap;
#[cfg(overlap)]
fn main() {
    overlap::bench()
}
#[cfg(pruned)]
mod pruned;
#[cfg(pruned)]
fn main() {
    #[cfg(not(any(collapse, schedule)))]
    pruned::bench();
    #[cfg(collapse)]
    pruned::collapse::bench();
    #[cfg(schedule)]
    pruned::schedule::bench()
}
#[cfg(landing)]
mod check_landing;
#[cfg(landing)]
mod landing;
#[cfg(landing)]
fn main() {
    check_landing::bench()
}
#[cfg(not(any(overlap, pruned, landing)))]
fn main() {
    println!("id\tn\tm\tt\tlabelled\tseeds\tloops\tqueries\tused\tbase_ns\tlayer_ns\tquery_ns\temit_ns\tsettle_ns\tcrc_ns\tbytes\tr");
    corpus::blocks(|b| {
        let now = Instant::now();
        let base = Runs::new(&b.rec, b.n);
        let init = now.elapsed().as_nanos();
        run::<4>(b, &base, init);
        run::<8>(b, &base, init);
        run::<16>(b, &base, init);
        run::<32>(b, &base, init);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check<const T: usize>(base: &Runs, l: &[u8], psi: &[usize]) {
        let map = Jump::<T>::make(base);
        let n = l.len();
        map.verify(base, n);
        for p in 0..n {
            let mut x = p;
            let text: Vec<_> = (0..T.max(n))
                .map(|_| {
                    x = psi[x];
                    l[x]
                })
                .collect();
            let id = map.cuts.id(p as u32);
            assert_eq!(&map.words[id][..], &text[..T]);
            assert_eq!(
                go(p as u32, map.delta[id]) as usize,
                (0..T).fold(p, |y, _| psi[y])
            );
            let v = map.sample(p as u32, n);
            assert_eq!(map.write(&v, n), text[..n]);
        }
    }
    #[test]
    fn every_mark() {
        for (a, max) in [(2usize, 10usize), (3, 7)] {
            for n in 1..=max {
                for mut code in 0..a.pow(n as u32) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let b = code % a;
                            code /= a;
                            b as u8
                        })
                        .collect();
                    let rec: Vec<_> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
                    let base = Runs::new(&rec, n);
                    let mut psi: Vec<_> = (0..n).collect();
                    psi.sort_by_key(|&i| l[i]);
                    check::<1>(&base, &l, &psi);
                    check::<2>(&base, &l, &psi);
                    check::<3>(&base, &l, &psi);
                    check::<4>(&base, &l, &psi);
                    check::<8>(&base, &l, &psi);
                    check::<16>(&base, &l, &psi);
                    check::<32>(&base, &l, &psi);
                }
            }
        }
    }
    #[test]
    fn counts_and_periods() {
        for l in [
            vec![7; 129],
            [vec![98; 2048], vec![97; 2048]].concat(),
            (0..900)
                .map(|i| ((2167 * i + 3 * i * i) % 256) as u8)
                .collect(),
        ] {
            let rec: Vec<_> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
            let base = Runs::new(&rec, l.len());
            let mut psi: Vec<_> = (0..l.len()).collect();
            psi.sort_by_key(|&i| l[i]);
            check::<32>(&base, &l, &psi);
        }
    }
}
