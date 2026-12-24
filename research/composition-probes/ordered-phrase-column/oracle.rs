//! Row oracle. None of these arrays is available to the constructor.
use crate::phrase::{Column, Parse};

fn prefix(counts: &mut [usize]) {
    let mut acc = 0;
    for x in counts {
        let t = *x;
        *x = acc;
        acc += t;
    }
}
pub struct Original {
    pub l: Vec<u8>,
    pub f: Vec<u8>,
    pub lf: Vec<usize>,
    pub psi: Vec<usize>,
    pub p: usize,
}
impl Original {
    pub fn new(records: &[u16], p: usize) -> Self {
        let mut occ = [0; 256];
        let mut l = Vec::new();
        for &v in records {
            let a = (v >> 8) as u8;
            let w = (v & 255) as usize;
            occ[a as usize] += w;
            l.resize(l.len() + w, a);
        }
        let mut f = Vec::with_capacity(l.len());
        for (a, &n) in occ.iter().enumerate() {
            f.resize(f.len() + n, a as u8);
        }
        prefix(&mut occ);
        let mut lf = Vec::with_capacity(l.len());
        let mut psi = vec![0; l.len()];
        for (z, &a) in l.iter().enumerate() {
            let y = &mut occ[a as usize];
            lf.push(*y);
            psi[*y] = z;
            *y += 1;
        }
        Self { l, f, lf, psi, p }
    }
    pub fn walk(&self) -> Vec<u8> {
        let mut x = self.p;
        (0..self.f.len())
            .map(|_| {
                let a = self.f[x];
                x = self.psi[x];
                a
            })
            .collect()
    }

    /// Full induced-permutation equality, end bytes, order and anchor.
    /// Includes rows outside the primary component.
    pub fn check(&self, u: &Column, parse: Parse) {
        let n = self.l.len();
        let delete: Vec<_> = (0..n).map(|z| parse.delete(self.l[z], self.f[z])).collect();
        self.check_edges(u, &delete);
        self.check_cuts(u, &delete);
    }

    pub fn check_edges(&self, u: &Column, delete: &[bool]) {
        let n = self.l.len();
        let keep: Vec<_> = (0..n).filter(|&z| !delete[z]).collect();
        assert_eq!(keep.len(), u.n);
        let mut yp = self.p;
        let mut h = 0;
        while delete[yp] {
            yp = self.lf[yp];
            h += 1;
            assert!(h <= 255);
        }
        assert_eq!((keep[u.p], u.skip), (yp, h));
        // Check the LF columns before taking any walk.
        let mut occ = vec![0; u.words.len()];
        for r in &u.runs {
            occ[r.id] += r.width;
        }
        prefix(&mut occ);
        let mut slot = 0;
        for r in &u.runs {
            let word = &u.words[r.id];
            for &z in &keep[slot..slot + r.width] {
                let mut y = z;
                for (d, &a) in word.iter().rev().enumerate() {
                    assert_eq!(delete[y], d != 0);
                    assert_eq!(self.l[y], a);
                    y = self.lf[y];
                }
                assert_eq!(keep[occ[r.id]], y);
                occ[r.id] += 1;
            }
            slot += r.width;
        }
        assert_eq!(slot, u.n);
    }
    fn check_cuts(&self, u: &Column, delete: &[bool]) {
        let n = self.l.len();
        // Independent adjacent-row predicate for P boundaries.
        // If both prefixes are nonempty and end with the same byte,
        // LF sends the adjacent rows to consecutive ranks in one F slice.
        let prefix_change = |mut y: usize| -> bool {
            while delete[y] && delete[y - 1] && self.l[y] == self.l[y - 1] {
                y = self.lf[y];
            }
            delete[y] || delete[y - 1]
        };
        let (mut f, mut holes, mut d, mut k, mut s, mut aligned) = (0, 0, 0, 0, 0, 0);
        for z in 0..n {
            let new_f = z == 0 || self.f[z] != self.f[z - 1];
            let cut = new_f || self.l[z] != self.l[z - 1];
            f += usize::from(cut);
            holes += usize::from(!delete[z] && (new_f || delete[z - 1]));
            let y = self.lf[z];
            let start = y == 0 || self.f[y] != self.f[y - 1];
            let pcut = start || prefix_change(y);
            s += usize::from(pcut);
            aligned += usize::from(!start && pcut && cut);
            if cut || pcut {
                if delete[z] {
                    d += 1;
                } else {
                    k += 1;
                }
            }
        }
        let w = &u.work;
        assert_eq!(
            (f, holes, d, k, s, aligned),
            (
                w.fragments,
                w.holes,
                w.joins_d,
                w.joins_k,
                w.supply,
                w.aligned
            )
        );
    }
}
impl Column {
    /// Invert U by stable counting sort. Truncate after exactly n
    /// original bytes, even if the primary cycle is short.
    pub fn walk(&self, n: usize) -> Vec<u8> {
        let mut occ = vec![0; self.words.len()];
        for r in &self.runs {
            occ[r.id] += r.width;
        }
        prefix(&mut occ);
        let mut psi = vec![(0, 0); self.n];
        let mut z = 0;
        for r in &self.runs {
            for _ in 0..r.width {
                psi[occ[r.id]] = (r.id, z);
                occ[r.id] += 1;
                z += 1;
            }
        }
        let mut out = Vec::with_capacity(n);
        let (mut x, mut skip) = (self.p, self.skip);
        while out.len() < n {
            let (id, next) = psi[x];
            let word = &self.words[id];
            assert!(skip < word.len());
            let take = (word.len() - skip).min(n - out.len());
            out.extend_from_slice(&word[skip..skip + take]);
            x = next;
            skip = 0;
        }
        out
    }
}
