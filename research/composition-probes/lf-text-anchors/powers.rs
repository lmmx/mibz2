//! Exact cyclic interval exchange, stored in forward (inverse LF) order.
//! Only the external checker uses the original column and a dense inverse.
#![forbid(unsafe_code)]
mod corpus;

#[derive(Copy, Clone, Default, Debug)]
struct Piece {
    x: u32, // source
    y: u32, // target
}
struct Map {
    a: Vec<Piece>, // terminal (n,n) included
    by_y: Vec<u32>,
}
impl Map {
    fn runs(rec: &[u16]) -> (Self, Vec<u8>) {
        let mut counts = [0u32; 256];
        let mut items = [0usize; 256];
        let mut prev = None;
        for &w in rec {
            let c = (w >> 8) as usize;
            assert_ne!(w & 255, 0);
            counts[c] += u32::from(w & 255);
            items[c] += usize::from(prev != Some(c));
            prev = Some(c);
        }
        let (mut n, mut r) = (0, 0);
        for i in 0..256 {
            let (cnt, num) = (counts[i], items[i]);
            counts[i] = n;
            items[i] = r;
            n += cnt;
            r += num;
        }
        let mut a = vec![Piece::default(); r + 1];
        let mut labels = vec![0; r];
        let mut by_y = Vec::with_capacity(r);
        let mut y = 0;
        prev = None;
        for &w in rec {
            let c = (w >> 8) as usize;
            if prev != Some(c) {
                let j = items[c];
                by_y.push(j as u32);
                a[j] = Piece { x: counts[c], y };
                labels[j] = c as u8;
                items[c] += 1;
                prev = Some(c);
            }
            counts[c] += u32::from(w & 255);
            y += u32::from(w & 255);
        }
        a[r] = Piece { x: n, y: n };
        (Self { a, by_y }, labels)
    }
    fn len(&self) -> usize {
        self.by_y.len()
    }
    fn n(&self) -> u32 {
        self.a[self.len()].x
    }
    // Overlay range cuts of the first factor with domain cuts of the
    // second. Overlap children are ordered within *both* parents.
    fn square(&self) -> Self {
        let r = self.len();
        let a = &self.a;
        let mut first = vec![[0u32; 2]; r];
        let (mut i, mut j, mut k) = (0, 0, 0);
        while i < r {
            let s = self.by_y[i] as usize;
            let e = a[s].y + (a[s + 1].x - a[s].x);
            let t = a[j + 1].x;
            first[s][0] += 1;
            first[j][1] += 1;
            i += usize::from(e <= t);
            j += usize::from(e >= t);
            k += 1;
        }
        assert_eq!(j, r);
        let (mut x, mut y) = (0, 0);
        for s in 0..r {
            let d = self.by_y[s] as usize;
            let (u, v) = (first[s][0], first[d][1]);
            first[s][0] = x;
            first[d][1] = y;
            x += u;
            y += v;
        }
        assert_eq!((x, y), (k as u32, k as u32));
        let mut child = vec![Piece::default(); k + 1];
        let mut order = vec![0; k];
        i = 0;
        j = 0;
        while i < r {
            let s = self.by_y[i] as usize;
            let e = a[s].y + (a[s + 1].x - a[s].x);
            let t = a[j + 1].x;
            let z = a[s].y.max(a[j].x);
            let h = first[s][0];
            child[h as usize] = Piece {
                x: a[s].x + (z - a[s].y),
                y: a[j].y + (z - a[j].x),
            };
            order[first[j][1] as usize] = h;
            first[s][0] += 1;
            first[j][1] += 1;
            i += usize::from(e <= t);
            j += usize::from(e >= t);
        }
        child[k] = a[r];
        Self {
            a: child,
            by_y: order,
        }
    }
    fn plain(&self) -> usize {
        1 + self.a[..self.len()]
            .windows(2)
            .filter(|p| p[0].y + p[1].x - p[0].x != p[1].y)
            .count()
    }
    fn singles(&self) -> usize {
        self.a.windows(2).filter(|p| p[0].x + 1 == p[1].x).count()
    }
    fn directory(&self) -> Vec<u32> {
        let mut j = 0;
        (0..self.n())
            .step_by(16)
            .map(|x| {
                while self.a[j + 1].x <= x {
                    j += 1;
                }
                j as u32
            })
            .collect()
    }
    #[inline(always)]
    fn step(&self, p: u32, d: &[u32]) -> (u32, usize) {
        let mut j = d[(p >> 4) as usize] as usize;
        while self.a[j + 1].x <= p {
            j += 1;
        }
        let a = self.a[j];
        (a.y + (p - a.x), j)
    }
    fn samples(&self, p: u32, t: usize, d: &[u32]) -> Vec<u32> {
        let mut v = Vec::with_capacity((self.n() as usize).div_ceil(t));
        v.push(p);
        for _ in 1..(self.n() as usize).div_ceil(t) {
            v.push(self.step(*v.last().unwrap(), d).0);
        }
        v
    }
}
// Reverse segment order demonstrates no initial-state dependency. The
// encoded bytes are reassembled before settlement, even across a count.
fn emit(base: &Map, labels: &[u8], dir: &[u32], samples: &[u32], t: usize) -> Vec<u8> {
    let mut v = vec![0; base.n() as usize];
    assert_eq!(samples.len(), v.len().div_ceil(t));
    for (i, chunk) in v.chunks_mut(t).enumerate().rev() {
        let mut p = samples[i];
        for c in chunk {
            let (y, j) = base.step(p, dir);
            *c = labels[j];
            p = y;
        }
        if i + 1 < samples.len() {
            assert_eq!(p, samples[i + 1]);
        }
    }
    v
}
fn main() {
    use std::time::Instant;
    let kernels = mibz2::Kernels::detect();
    println!("id\tn\tm\tt\tlabelled\tplain\tsingle\tqueries\tbase_ns\tlayer_ns\tdir_ns\tquery_ns\temit_ns\tsettle_ns\tcrc_ns\tbytes");
    corpus::blocks(|b| {
        let now = Instant::now();
        let (base, labels) = Map::runs(&b.rec);
        let dir = base.directory();
        let init = now.elapsed().as_nanos();
        assert_eq!(base.n() as usize, b.n);
        let mut power = None;
        let mut build = 0;
        for log in 0..=8 {
            let t = 1 << log;
            let m = power.as_ref().unwrap_or(&base);
            let start = Instant::now();
            let ix = m.directory();
            let index = start.elapsed().as_nanos();
            let start = Instant::now();
            let s = m.samples(b.p, t, &ix);
            let query = start.elapsed().as_nanos();
            let start = Instant::now();
            let pre = emit(&base, &labels, &dir, &s, t);
            let spell = start.elapsed().as_nanos();
            let start = Instant::now();
            let mut out = Vec::new();
            mibz2::rle::unrle(&pre, &mut out, kernels).unwrap();
            let settle = start.elapsed().as_nanos();
            let start = Instant::now();
            let crc = mibz2::crc::crc32(&out, kernels);
            let check = start.elapsed().as_nanos();
            assert_eq!(crc, b.crc);
            assert!(pre == b.pre && out == b.out);
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                b.id,
                b.n,
                b.m,
                t,
                m.len(),
                m.plain(),
                m.singles(),
                s.len() - 1,
                init,
                build,
                index,
                query,
                spell,
                settle,
                check,
                out.len()
            );
            if log < 8 {
                let start = Instant::now();
                let next = m.square();
                build = start.elapsed().as_nanos();
                power = Some(next);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marked_columns() {
        for (alphabet, max) in [(2usize, 10usize), (3, 7)] {
            for n in 1..=max {
                for mut v in 0..alphabet.pow(n as u32) {
                    let l: Vec<u8> = (0..n)
                        .map(|_| {
                            let x = v % alphabet;
                            v /= alphabet;
                            x as u8
                        })
                        .collect();
                    let mut psi: Vec<_> = (0..n).collect();
                    psi.sort_by_key(|&j| l[j]);
                    let rec: Vec<_> = l.iter().map(|&c| ((c as u16) << 8) | 1).collect();
                    let (base, labels) = Map::runs(&rec);
                    let dir = base.directory();
                    let mut power = None;
                    for t in [1, 2, 4, 8, 16] {
                        let m = power.as_ref().unwrap_or(&base);
                        let ix = m.directory();
                        let mut last = None;
                        let mut pieces = 0;
                        let mut plain = 0;
                        for p in 0..n {
                            let mut y = p;
                            let text: Vec<_> = (0..t.max(n))
                                .map(|_| {
                                    y = psi[y];
                                    l[y]
                                })
                                .collect();
                            let q = (0..t).fold(p, |z, _| psi[z]);
                            assert_eq!(m.step(p as u32, &ix).0 as usize, q);
                            match last {
                                Some((z, word)) if q == z + 1 => {
                                    pieces += usize::from(word != text[..t]);
                                }
                                _ => {
                                    pieces += 1;
                                    plain += 1;
                                }
                            }
                            last = Some((q, text[..t].to_vec()));
                            let s = m.samples(p as u32, t, &ix);
                            assert_eq!(emit(&base, &labels, &dir, &s, t), text[..n]);
                        }
                        assert_eq!((m.len(), m.plain()), (pieces, plain));
                        power = Some(m.square());
                    }
                }
            }
        }
    }
}
