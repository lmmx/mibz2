use crate::chronicle::Scheme;
use mibz2::Kernels;
const NO: u32 = u32::MAX;
pub const PAGE: usize = 256;
pub struct Cover {
    pub pool: Vec<u8>,
    at: Vec<u32>,
    pub dummy: usize,
    pub fresh: usize,
    pub touched: usize,
}
#[derive(Clone, Copy)]
pub struct Piece {
    src: usize,
    n: usize,
    identity: bool,
}
#[derive(Clone)]
pub struct Burst {
    pub ops: Vec<u32>,
    pub page: Vec<u32>,
}
#[derive(Clone)]
pub struct Data {
    pub n: usize,
    pub seed: Vec<u8>,
}
#[derive(Default)]
pub struct Edits {
    pub runs: Vec<(u32, u8, u8)>,
    pub map: Vec<(usize, usize)>,
    pub inspections: usize,
}
impl Cover {
    pub fn build(x: &[u8], s: &Scheme) -> Self {
        assert_eq!(s.raw, x.len());
        let mut at = vec![0; x.len()];
        let mut pos = 0;
        let mut fresh = 0;
        for z in &s.pairs {
            pos += z.raw_gap;
            fresh += z.raw_gap;
            at[pos..pos + z.n].fill(NO);
            pos += z.n;
        }
        let mut touched = 0;
        for z in &s.pairs {
            touched += z.n;
            at[z.src..z.src + z.n].fill(0);
        }
        assert_eq!(fresh + touched, x.len());
        let mut pool: Vec<u8> = vec![];
        let mut gap = false;
        let mut dummy = 0;
        for (i, w) in at.iter_mut().enumerate() {
            if *w == NO {
                gap = true;
                continue;
            }
            if gap && pool.last().is_some_and(|&a| a == x[i]) {
                pool.push(x[i] ^ 1);
                dummy += 1;
            }
            gap = false;
            *w = pool.len() as u32;
            pool.push(x[i]);
        }
        Self {
            pool,
            at,
            dummy,
            fresh,
            touched,
        }
    }
    pub fn pieces(&self, s: &Scheme, coalesce: bool) -> Vec<Piece> {
        let mut v: Vec<Piece> = vec![];
        let mut add = |i: usize, n: usize, identity: bool| {
            if n == 0 {
                return;
            }
            let src = self.at[i] as usize;
            assert!(src + n <= self.pool.len() && self.at[i + n - 1] as usize + 1 == src + n);
            if coalesce {
                if let Some(x) = v.last_mut() {
                    if x.src + x.n == src && x.identity == identity {
                        x.n += n;
                        return;
                    }
                }
            }
            v.push(Piece { src, n, identity });
        };
        let mut x = 0;
        for z in &s.pairs {
            add(x, z.raw_gap, true);
            x += z.raw_gap;
            if coalesce {
                let mut i = 0;
                while i < z.n {
                    let j = i;
                    let keep = self.at[x + i] != NO;
                    while i < z.n && (self.at[x + i] != NO) == keep {
                        i += 1;
                    }
                    add(if keep { x + j } else { z.src + j }, i - j, keep);
                }
            } else {
                add(z.src, z.n, false);
            }
            x += z.n;
        }
        assert_eq!(x, s.raw);
        v
    }
    pub fn into_data(mut self, guard: usize) -> Data {
        let n = self.at.len();
        self.pool.resize(self.pool.len() + guard, 0);
        Data { n, seed: self.pool }
    }
}
impl Burst {
    pub fn new(pieces: &[Piece], n: usize, w: usize) -> Self {
        let mut ops = Vec::new();
        let mut page = vec![NO; n.div_ceil(PAGE)];
        for &Piece { src, n, identity } in pieces {
            let mut x = src;
            while x < src + n {
                let k = w.min(src + n - x);
                if identity {
                    let a = x / PAGE;
                    let b = (x + k - 1) / PAGE;
                    if page[a] == NO {
                        page[a] = ops.len() as u32;
                    }
                    if page[b] == NO {
                        page[b] = ops.len() as u32;
                    }
                }
                assert!(x < 1 << 24 && k < 256);
                ops.push(((x as u32) << 8) | k as u32);
                x += k;
            }
        }
        Self { ops, page }
    }
    pub fn bytes(&self) -> usize {
        4 * (self.ops.len() + self.page.len())
    }
    pub fn find(&self, x: &[u8], k: Kernels, e: &mut Edits) {
        mibz2::scan_counts(x, &mut e.runs, k).unwrap();
        e.inspections = 0;
        e.map.clear();
        for &(at, _, _) in &e.runs {
            let p = at as usize + 4;
            let mut i = self.page[p / PAGE] as usize;
            loop {
                let w = self.ops[i];
                let from = (w >> 8) as usize;
                e.inspections += 1;
                if p.wrapping_sub(from) < (w & 255) as usize {
                    e.map.push((i, p - from));
                    break;
                }
                i += 1;
            }
        }
    }
    // Check the identity mapping for the *only* occurrence of each edit.
    pub fn check(&self, seed: &[u8], e: &Edits, raw: &[u8], actual: &[usize]) {
        assert_eq!(actual.len(), e.map.len());
        let mut x = 0;
        let mut i = 0;
        for (j, &op) in self.ops.iter().enumerate() {
            let src = (op >> 8) as usize;
            let n = (op & 255) as usize;
            assert!(seed[src..src + n] == raw[x..x + n]);
            while i < actual.len() && actual[i] < x + n {
                assert_eq!(e.map[i], (j, actual[i] - x));
                assert_eq!(e.runs[i].0 as usize + 4, src + actual[i] - x);
                i += 1;
            }
            x += n;
        }
        assert_eq!((x, i), (raw.len(), actual.len()));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chronicle::{Move, Protect};
    #[test]
    fn nested() {
        let k = Kernels::detect();
        for n in [4, 5, 9, 31, 63, 127, 128, 255, 256, 257] {
            for a in 0..=255u8 {
                let mut v: Vec<_> = (0..n).map(|i| i as u8).collect();
                v.extend_from_slice(&[7, 7, 7, 7, a, 7]);
                let step = v.len();
                let x = v.repeat(7);
                let mut decoded = vec![];
                if mibz2::rle::unrle(&x, &mut decoded, k).is_err() {
                    continue;
                }
                let p = Protect::build(&x);
                let z = [
                    Move {
                        dst: 0,
                        src: step * 4,
                        n: step * 3,
                    },
                    Move {
                        dst: step * 3,
                        src: step * 4,
                        n: step,
                    },
                    Move {
                        dst: step * 4,
                        src: step * 6,
                        n: step,
                    },
                ];
                let s = Scheme::compile(&x, &z, &p, 1, false);
                let c = Cover::build(&x, &s);
                for m in [true, false] {
                    let a = c.pieces(&s, m);
                    for w in [16, 32, 64] {
                        let mut e = Edits::default();
                        let t = Burst::new(&a, c.pool.len(), w);
                        t.find(&c.pool, k, &mut e);
                        t.check(&c.pool, &e, &x, &p.counts);
                    }
                }
            }
        }
    }
}
