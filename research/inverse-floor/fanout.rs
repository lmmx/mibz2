use crate::splices::{Sheet, MASK};
use mibz2::{ErrorKind, Kernels};
pub const W: usize = 32;
#[derive(Default, Clone)]
pub struct Prime {
    pub n: usize,
    pub border: Vec<u8>,
    pub cores: Vec<u8>,
    pub ends: Vec<u32>,
}
#[derive(Default, Clone)]
pub struct Fan {
    pub literal: Vec<(u32, u32)>,
    pub dest: Vec<u32>,
    pub counts: Vec<u32>,
    pub len: usize,
}
#[derive(Default)]
pub struct Work {
    pub flat: Vec<u8>,
    pub starts: Vec<u32>,
}
impl Prime {
    pub fn raw(x: &Sheet) -> Self {
        Self {
            n: x.n,
            border: x.border.clone(),
            cores: x.pool.clone(),
            ends: x.ends.clone(),
        }
    }
    pub fn bytes(&self) -> usize {
        self.border.len() + self.cores.len() + 4 * self.ends.len()
    }
    pub fn expand(&self, x: &mut Work, k: Kernels) -> Result<(), ErrorKind> {
        x.flat.clear();
        x.starts.clear();
        mibz2::rle::unrle(&self.border, &mut x.flat, k)?;
        x.starts.push(x.flat.len().try_into().unwrap());
        for pair in self.ends.windows(2) {
            mibz2::rle::unrle(
                &self.cores[pair[0] as usize..pair[1] as usize],
                &mut x.flat,
                k,
            )?;
            x.starts.push(x.flat.len().try_into().unwrap());
        }
        x.flat.resize(x.flat.len() + W, 0);
        Ok(())
    }
}
impl Fan {
    pub fn bytes(&self) -> usize {
        8 * self.literal.len() + 4 * (self.dest.len() + self.counts.len())
    }
    pub fn oracle(x: &Sheet, a: &Work, k: Kernels) -> (Self, Vec<u32>) {
        let mut gap_events = vec![];
        mibz2::scan_counts(&x.border, &mut gap_events, k).unwrap();
        let mut f = Self::default();
        f.counts.resize(x.ends.len(), 0);
        for &site in &x.sites {
            f.counts[(site >> 20) as usize + 1] += 1;
        }
        for i in 1..f.counts.len() {
            f.counts[i] += f.counts[i - 1];
        }
        f.dest.resize(x.sites.len(), 0);
        let mut next = f.counts.clone();
        let mut ops = vec![];
        let mut add = |lo: usize, hi: usize| {
            for s in (lo..hi).step_by(W) {
                assert!(s < 1 << 26);
                ops.push(((s as u32) << 6) | (hi - s).min(W) as u32);
            }
        };
        let (mut old, mut pos, mut e, mut drift) = (0usize, 0usize, 0, 0isize);
        for &site in &x.sites {
            let end = (site & MASK) as usize;
            while e < gap_events.len() && gap_events[e].0 < end as u32 {
                let (i, _, cnt) = gap_events[e];
                assert!(i + 5 <= end as u32);
                drift += cnt as isize - 1;
                e += 1;
            }
            let p = (end as isize + drift) as usize;
            for s in (old..p).step_by(W) {
                f.literal.push((s as u32, (pos + s - old) as u32));
            }
            add(old, p);
            pos += p - old;
            old = p;
            let i = (site >> 20) as usize;
            f.dest[next[i] as usize] = pos as u32;
            next[i] += 1;
            let start = a.starts[i] as usize;
            let stop = a.starts[i + 1] as usize;
            add(start, stop);
            pos += stop - start;
        }
        let end = a.starts[0] as usize;
        for s in (old..end).step_by(W) {
            f.literal.push((s as u32, (pos + s - old) as u32));
        }
        add(old, end);
        pos += end - old;
        assert_eq!(next[..next.len() - 1], f.counts[1..]);
        f.len = pos;
        (f, ops)
    }
    pub fn scatter<const ENDS: bool>(&self, w: &Work, out: &mut Vec<u8>, base: usize) {
        out.resize(base + self.len + W, 0);
        let z = &mut out[base..];
        for &(s, d) in &self.literal {
            let (s, d) = (s as usize, d as usize);
            z[d..d + W].copy_from_slice(&w.flat[s..s + W]);
        }
        for (b, c) in w.starts.windows(2).zip(self.counts.windows(2)) {
            let word = &w.flat[b[0] as usize..b[1] as usize];
            let targets = &self.dest[c[0] as usize..c[1] as usize];
            if ENDS {
                match word.len() {
                    0 => {}
                    1 => rect::<1>(z, word, targets),
                    2..4 => rect::<2>(z, word, targets),
                    4..8 => rect::<4>(z, word, targets),
                    8..16 => rect::<8>(z, word, targets),
                    16..32 => rect::<16>(z, word, targets),
                    32..64 => rect::<32>(z, word, targets),
                    64..128 => rect::<64>(z, word, targets),
                    128..256 => rect::<128>(z, word, targets),
                    _ => copies(z, word, targets),
                }
            } else {
                copies(z, word, targets);
            }
        }
        out.truncate(base + self.len);
    }
}
#[inline(always)]
fn copies(z: &mut [u8], s: &[u8], locations: &[u32]) {
    for &p in locations {
        let d = p as usize;
        z[d..d + s.len()].copy_from_slice(s);
    }
}
#[inline(always)]
fn rect<const H: usize>(z: &mut [u8], s: &[u8], locations: &[u32]) {
    let length = s.len();
    let head = &s[..H];
    let tail = &s[length - H..];
    for &p in locations {
        let d = p as usize;
        let span = &mut z[d..d + length];
        span[..H].copy_from_slice(head);
        span[length - H..].copy_from_slice(tail);
    }
}
pub fn serial(ops: &[u32], s: &[u8], out: &mut Vec<u8>, base: usize, len: usize) {
    out.resize(base + len + W, 0);
    let mut d = base;
    for &op in ops {
        let q = (op >> 6) as usize;
        out[d..d + W].copy_from_slice(&s[q..q + W]);
        d += (op & 63) as usize;
    }
    assert_eq!(d, base + len);
    out.truncate(d);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::splices::Trim;
    #[test]
    fn boundary_overwrites() {
        let mut s = Sheet::default();
        let k = Kernels::detect();
        let mut tmp = Work::default();
        for repeat in [1, 2, 4, 31] {
            for length in 1..=260 {
                for value in [0, 2, 255] {
                    s.begin(0);
                    let mut w = vec![0, 1];
                    for i in 0..length {
                        w.push(2 + (i % 3) as u8);
                    }
                    w.extend_from_slice(&[3, 4, 3, 5]);
                    let t = s.register(&w, 1);
                    for i in 0..repeat {
                        if i % 3 == 0 {
                            s.append(&[6, 6, 6, 6, value], Trim::default());
                        }
                        s.append(&w, t);
                        s.append(&[11, 12, 13, 13, 13, 13, value, 20, 21], Trim::default());
                    }
                    let mut n = s.border.len();
                    for &site in &s.sites {
                        let j = (site >> 20) as usize;
                        n += (s.ends[j + 1] - s.ends[j]) as usize;
                    }
                    s.n = n;
                    let mut dense = vec![];
                    s.dense(&mut dense);
                    let mut want = vec![11, 98];
                    mibz2::rle::unrle_scalar(&dense, &mut want, 0).unwrap();
                    let p = Prime::raw(&s);
                    p.expand(&mut tmp, k).unwrap();
                    let (f, ops) = Fan::oracle(&s, &tmp, k);
                    let mut out = vec![11, 98];
                    serial(&ops, &tmp.flat, &mut out, 2, f.len);
                    assert_eq!(out, want);
                    out[2..].fill(99);
                    f.scatter::<false>(&tmp, &mut out, 2);
                    assert_eq!(out, want);
                    out[2..].fill(87);
                    f.scatter::<true>(&tmp, &mut out, 2);
                    assert_eq!(out, want);
                    s.border.extend_from_slice(&[103; 4]);
                    let p = Prime::raw(&s);
                    assert!(p.expand(&mut tmp, k).is_err());
                }
            }
        }
    }
}
