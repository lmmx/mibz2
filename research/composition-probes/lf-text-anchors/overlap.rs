//! One discovery probe per cut. Neighbouring words share all but a byte.
use super::*;
const END: u32 = u32::MAX;
const DONE: u32 = END - 1;
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Record {
    delta: u32,
    rev: u32,
}
struct Tape<const T: usize> {
    cuts: Cuts,
    actions: Vec<Record>,
    bytes: Vec<u8>,
    seeds: usize,
}
struct Gaps {
    prior: Vec<u32>,
    offset: Vec<usize>,
    steps: Vec<u32>,
}
impl<const T: usize> Tape<T> {
    fn new(base: &Runs) -> Self {
        let r = base.xs.len();
        let mut cuts = base.f.clone();
        let mut tails = vec![true; r];
        let mut g = Gaps {
            prior: vec![END; r],
            offset: Vec::with_capacity(r + 1),
            steps: Vec::with_capacity(2 * r),
        };
        for (i, &d) in base.xs.iter().enumerate() {
            g.offset.push(g.steps.len());
            let mut y = d;
            for j in 0..T {
                let (p, c) = base.back(y);
                g.steps.push(y | ((c as u32) << 24));
                if base.f.has(p) {
                    let a = base.f.id(p);
                    tails[a] = false;
                    g.prior[i] = a as u32;
                    break;
                }
                if j + 1 < T {
                    cuts.set(p);
                }
                y = p;
            }
        }
        g.offset.push(g.steps.len());
        let k = cuts.index();
        assert_eq!(k, g.steps.len());
        let s = tails.iter().filter(|&&yes| yes).count();
        let mut this = Self {
            cuts,
            actions: vec![Record::default(); k],
            bytes: Vec::with_capacity(k + s * (T - 1)),
            seeds: 0,
        };
        for (i, &tail) in tails.iter().enumerate() {
            if tail {
                this.chain(i, base, &mut g);
            }
        }
        for i in 0..r {
            if g.prior[i] != DONE {
                this.chain(i, base, &mut g);
            }
        }
        assert_eq!(this.bytes.len(), k + this.seeds * (T - 1));
        this.bytes.reverse();
        this
    }
    fn chain(&mut self, mut i: usize, base: &Runs, g: &mut Gaps) {
        self.seeds += 1;
        let mut hist = [0; T];
        let mut seed = [0u8; T];
        let mut dest = base.xs[i];
        for j in 0..T {
            hist[j] = dest;
            (dest, seed[j]) = base.step(dest);
        }
        self.bytes.extend(seed[1..].iter().rev());
        let mut c = seed[0];
        let mut z = 0;
        while i != END as usize && g.prior[i] != DONE {
            for &w in &g.steps[g.offset[i]..g.offset[i + 1]] {
                let x = w & MASK;
                self.bytes.push(c);
                self.actions[self.cuts.id(x)] = Record {
                    delta: dest.wrapping_sub(x),
                    rev: self.bytes.len() as u32,
                };
                hist[z] = x;
                z = (z + T - 1) % T;
                dest = hist[z];
                c = (w >> 24) as u8;
            }
            i = std::mem::replace(&mut g.prior[i], DONE) as usize;
        }
    }
    #[inline(never)]
    fn expand(&self, n: usize) -> Vec<Record> {
        let mut flat = Vec::with_capacity(n);
        let mut j = 0;
        for (b, &w) in self.cuts.bits.iter().enumerate() {
            let mut w = w;
            while w != 0 {
                let x = b * 64 + w.trailing_zeros() as usize;
                if j > 0 {
                    flat.resize(x, self.actions[j - 1]);
                }
                j += 1;
                w &= w - 1;
            }
        }
        flat.resize(n, self.actions[j - 1]);
        flat
    }
    #[inline(never)]
    fn sample<const DIRECT: bool>(&self, n: usize, mut p: u32, flat: &[Record]) -> Vec<u32> {
        let mut v = Vec::with_capacity(n.div_ceil(T));
        for _ in 0..n.div_ceil(T) {
            let a = if DIRECT {
                flat[p as usize]
            } else {
                self.actions[self.cuts.id(p)]
            };
            v.push(a.rev);
            p = p.wrapping_add(a.delta);
        }
        v
    }
    fn emit(&self, n: usize, v: &[u32]) -> Vec<u8> {
        let mut out = vec![0; n];
        for (&rev, d) in v.iter().zip(out.chunks_mut(T)).rev() {
            let i = self.bytes.len() - rev as usize;
            d.copy_from_slice(&self.bytes[i..i + d.len()]);
        }
        out
    }
}
fn measure<const T: usize>(b: &corpus::Block, base: &Runs, base_ns: u128, round: usize) {
    let k = mibz2::Kernels::detect();
    let start = Instant::now();
    let a = Tape::<T>::new(base);
    let build = start.elapsed().as_nanos();
    let mut rank = 0;
    let mut post = 0;
    let mut direct = 0;
    let mut ids = Vec::new();
    for dense in [round % 2 == 0, round % 2 != 0] {
        let start = Instant::now();
        let v = if dense {
            let flat = a.expand(b.n);
            post = start.elapsed().as_nanos();
            let start = Instant::now();
            let v = a.sample::<true>(b.n, b.p, &flat);
            direct = start.elapsed().as_nanos();
            v
        } else {
            let v = a.sample::<false>(b.n, b.p, &[]);
            rank = start.elapsed().as_nanos();
            v
        };
        if ids.is_empty() {
            ids = v;
        } else {
            assert_eq!(ids, v);
        }
    }
    let start = Instant::now();
    let pre = a.emit(b.n, &ids);
    let mut out = Vec::new();
    mibz2::rle::unrle(&pre, &mut out, k).unwrap();
    let crc = mibz2::crc::crc32(&out, k);
    let rest = start.elapsed().as_nanos();
    assert!(pre == b.pre && out == b.out && crc == b.crc);
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        b.id,
        b.n,
        b.m,
        round,
        T,
        a.actions.len(),
        a.bytes.len(),
        base_ns,
        build,
        rank,
        post,
        direct,
        rest
    );
}
pub fn bench() {
    println!("id\tn\tm\tround\tt\tentries\ttape\tbase_ns\tbuild_ns\trank_ns\tpost_ns\tdirect_ns\toutput_ns");
    let rounds = std::env::args()
        .nth(4)
        .map(|s| s.parse::<usize>().unwrap())
        .unwrap_or(1);
    corpus::blocks(|b| {
        for i in 0..if b.id < 24 { rounds } else { 1 } {
            let start = Instant::now();
            let base = Runs::new(&b.rec, b.n);
            let init = start.elapsed().as_nanos();
            measure::<8>(b, &base, init, i);
            measure::<32>(b, &base, init, i);
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check<const T: usize>(base: &Runs, n: usize) {
        let a = Tape::<T>::new(base);
        let b = Jump::<T>::make(base);
        let flat = a.expand(n);
        assert_eq!(a.cuts.bits, b.cuts.bits);
        for x in 0..n {
            let i = b.cuts.id(x as u32);
            let rec = flat[x];
            assert_eq!(go(x as u32, b.delta[i]), (x as u32).wrapping_add(rec.delta));
            let start = a.bytes.len() - rec.rev as usize;
            assert_eq!(&a.bytes[start..start + T], &b.words[i]);
        }
    }
    #[test]
    fn every_row() {
        for (a, max) in [(2usize, 10), (3, 7)] {
            for n in 1..=max {
                for mut id in 0..a.pow(n as u32) {
                    let rec: Vec<_> = (0..n)
                        .map(|_| {
                            let x = id % a;
                            id /= a;
                            ((x as u16) << 8) | 1
                        })
                        .collect();
                    let r = Runs::new(&rec, n);
                    check::<1>(&r, n);
                    check::<3>(&r, n);
                    check::<8>(&r, n);
                    check::<32>(&r, n);
                }
            }
        }
    }
}
