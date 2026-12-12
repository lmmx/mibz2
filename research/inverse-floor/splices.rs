// Each insertion is (20-bit source cursor,12-bit dictionary id).
use crate::erase::interior;
use mibz2::{ErrorKind, Kernels, View};
#[derive(Default, Clone)]
pub struct Sheet {
    pub border: Vec<u8>,
    pub pool: Vec<u8>,
    pub ends: Vec<u32>,
    pub sites: Vec<u32>,
    pub n: usize,
}
pub const MASK: u32 = (1 << 20) - 1;
#[derive(Default, Clone, Copy)]
pub struct Trim {
    pub prefix: usize,
    pub end: usize,
    pub id: u32,
}
#[derive(Default)]
pub struct Workspace {
    pub temp: Vec<u8>,
    pub dict: Vec<u8>,
    pub expanded: Vec<u32>,
    pub runs: Vec<(u32, u8, u8)>,
}
impl Sheet {
    pub fn size(&self) -> usize {
        self.border.len() + self.pool.len() + 4 * (self.ends.len() + self.sites.len())
    }
    pub fn begin(&mut self, n: usize) {
        self.n = n;
        self.pool.clear();
        self.ends.clear();
        self.ends.push(0);
        self.border.clear();
        self.sites.clear();
    }
    pub fn register(&mut self, x: &[u8], min: usize) -> Trim {
        if let Some((i, j)) = interior(x, min) {
            let id = self.ends.len() as u32 - 1;
            assert!(id < 4096);
            self.pool.extend_from_slice(&x[i..j]);
            self.ends.push(self.pool.len() as u32);
            Trim {
                prefix: i,
                end: j,
                id: id << 20,
            }
        } else {
            Trim::default()
        }
    }
    pub fn append(&mut self, x: &[u8], t: Trim) {
        if t.end > 0 && x.len() > t.end {
            self.border.extend_from_slice(&x[..t.prefix]);
            assert!(self.border.len() <= MASK as usize);
            self.sites.push(self.border.len() as u32 | t.id);
            self.border.extend_from_slice(&x[t.end..]);
        } else {
            self.border.extend_from_slice(x);
        }
    }
    pub fn build(&mut self, t: &View, min: usize) {
        self.begin(t.n);
        let trims: Vec<_> = (0..t.lens.len())
            .map(|i| self.register(t.word(i), min))
            .collect();
        t.visit(|i, s| self.append(s, trims[i]));
    }
    pub fn dense(&self, temp: &mut Vec<u8>) {
        temp.clear();
        let mut at = 0;
        for &site in &self.sites {
            let i = (site >> 20) as usize;
            let limit = (site & MASK) as usize;
            temp.extend_from_slice(&self.border[at..limit]);
            temp.extend_from_slice(&self.pool[self.ends[i] as usize..self.ends[i + 1] as usize]);
            at = limit;
        }
        temp.extend_from_slice(&self.border[at..]);
        assert_eq!(temp.len(), self.n);
    }
    pub fn classify(&self, x: &mut Workspace, k: Kernels) -> Result<(), ErrorKind> {
        x.dict.clear();
        x.expanded.clear();
        x.expanded.push(0);
        for w in self.ends.windows(2) {
            mibz2::rle::unrle(&self.pool[w[0] as usize..w[1] as usize], &mut x.dict, k)?;
            x.expanded.push(x.dict.len().try_into().unwrap());
        }
        mibz2::scan_counts(&self.border, &mut x.runs, k)
    }
    // With REUSE the loan is grown lazily, prior length is stale.
    pub fn render<const REUSE: bool>(
        &self,
        x: &mut Workspace,
        k: Kernels,
        out: &mut Vec<u8>,
        base: usize,
    ) -> Result<(), ErrorKind> {
        self.classify(x, k)?;
        let mut from = 0;
        let mut pos = base;
        let mut tail = &self.sites[..];
        if REUSE {
            x.dict.resize(x.dict.len() + 32, 0);
            out.resize(out.len().max(base + self.n + 32), 0);
        } else {
            assert_eq!(pos, out.len());
        }
        for &(p, c, b) in &x.runs {
            let p = p as usize;
            // partition_point's predicate is monotone in the exterior cursor only
            let i = tail.partition_point(|&s| (s & MASK) as usize <= p);
            let (sites, rest) = tail.split_at(i);
            self.segment::<REUSE>(x, sites, &mut from, &mut pos, out);
            put::<REUSE>(out, &mut pos, &self.border[from..p]);
            let end = pos + 4 + b as usize;
            if REUSE {
                ensure(out, end);
                out[pos..end].fill(c);
            } else {
                out.resize(end, c);
            }
            pos = end;
            from = p + 5;
            tail = rest;
        }
        self.segment::<REUSE>(x, tail, &mut from, &mut pos, out);
        put::<REUSE>(out, &mut pos, &self.border[from..]);
        out.truncate(pos);
        Ok(())
    }
    #[inline(always)]
    fn segment<const REUSE: bool>(
        &self,
        x: &Workspace,
        sites: &[u32],
        from: &mut usize,
        pos: &mut usize,
        out: &mut Vec<u8>,
    ) {
        for &site in sites {
            let i = (site >> 20) as usize;
            let limit = (site & MASK) as usize;
            let a = x.expanded[i] as usize;
            let b = x.expanded[i + 1] as usize;
            if REUSE && limit - *from <= 32 && self.border.len() - *from >= 32 {
                wide(out, pos, &self.border, *from, limit - *from);
            } else {
                put::<REUSE>(out, pos, &self.border[*from..limit]);
            }
            if REUSE && b - a <= 32 {
                wide(out, pos, &x.dict, a, b - a);
            } else {
                put::<REUSE>(out, pos, &x.dict[a..b]);
            }
            *from = limit;
        }
    }
}
#[inline(always)]
fn ensure(out: &mut Vec<u8>, end: usize) {
    if out.len() < end {
        grow(out, end);
    }
}
#[cold]
fn grow(out: &mut Vec<u8>, end: usize) {
    out.resize(end + 4096, 0);
}
#[inline(always)]
fn wide(out: &mut Vec<u8>, pos: &mut usize, src: &[u8], a: usize, n: usize) {
    ensure(out, *pos + 32);
    out[*pos..*pos + 32].copy_from_slice(&src[a..a + 32]);
    *pos += n;
}
#[inline(always)]
fn put<const REUSE: bool>(out: &mut Vec<u8>, pos: &mut usize, s: &[u8]) {
    if REUSE {
        ensure(out, *pos + s.len());
        out[*pos..*pos + s.len()].copy_from_slice(s);
    } else {
        out.extend_from_slice(s);
    }
    *pos += s.len();
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(s: &[u8], p: &Sheet, x: &mut Workspace, k: Kernels) {
        let mut want = vec![123];
        let success = mibz2::rle::unrle_scalar(s, &mut want, 0).is_ok();
        let mut dense = vec![];
        p.dense(&mut dense);
        assert_eq!(s, dense);
        for reuse in [true, false] {
            let mut got = vec![123];
            let ok = if reuse {
                p.render::<true>(x, k, &mut got, 1)
            } else {
                p.render::<false>(x, k, &mut got, 1)
            };
            assert_eq!(success, ok.is_ok());
            if success {
                assert_eq!(want, got);
            }
        }
    }
    #[test]
    fn binary() {
        let mut p = Sheet::default();
        let mut x = Workspace::default();
        let k = Kernels::detect();
        let mut tested = 0;
        for n in 0..=14 {
            for word in 0..1usize << n {
                let s = (0..n).map(|i| ((word >> i) & 1) as u8).collect::<Vec<_>>();
                let legal = |i: usize| s[i - 2] != s[i - 1] && s[i - 1] != s[i];
                for i in 2..n {
                    for j in i + 1..n {
                        if legal(i) && legal(j) && s[i - 1] != s[j] {
                            p.begin(n);
                            p.pool.extend_from_slice(&s[i..j]);
                            p.ends.push((j - i) as u32);
                            p.append(
                                &s,
                                Trim {
                                    prefix: i,
                                    end: j,
                                    id: 0,
                                },
                            );
                            check(&s, &p, &mut x, k);
                            tested += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(tested, 56320);
    }
    #[test]
    fn counts() {
        let mut p = Sheet::default();
        let mut x = Workspace::default();
        let k = Kernels::detect();
        for value in 0u8..=255 {
            for inside in [0, 1, 4, 5, 13, 39] {
                let mut w = vec![1, 2, 3];
                w.extend(vec![7; inside]);
                w.extend_from_slice(&[value, 5, 4, 1, 2, 3, 4]);
                let mut raw = vec![];
                p.begin(0);
                let a = p.register(&w, 1);
                for i in 0..45 {
                    let q = [7, 7, 7, 7, value, i, 3];
                    p.append(&w, a);
                    p.append(&q, Trim::default());
                    raw.extend_from_slice(&w);
                    raw.extend_from_slice(&q);
                }
                p.n = raw.len();
                check(&raw, &p, &mut x, k);
            }
        }
    }
}
