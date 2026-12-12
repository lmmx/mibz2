use crate::erase::Book;
use mibz2::Kernels;
const MIRROR: u32 = 1 << 31;
fn addr(x: u32) -> u32 {
    (x & !MIRROR) >> 6
}

#[derive(Clone, Default)]
pub struct Basis {
    pub raw: Vec<u8>,
    pub ops: Vec<u32>,
    pub high: Vec<u32>,
    pub later: Vec<u32>,
    pub n: usize,
}
impl Basis {
    pub fn from_book(b: &Book) -> Self {
        let mut ops = b.commands.clone();
        let mut later = Vec::new();
        for pair in b.index.windows(2) {
            let (a, u) = pair[0];
            let (z, v) = pair[1];
            assert!(v > u);
            if v > u + 1 {
                let from = b.uses[u as usize] as usize;
                for op in &mut ops[from..from + (z - a).div_ceil(32) as usize] {
                    *op |= MIRROR;
                }
                later.extend_from_slice(&b.uses[u as usize + 1..v as usize]);
            }
        }
        let mut max = 0;
        let high = ops
            .chunks(64)
            .map(|group| {
                for &op in group {
                    max = max.max(addr(op) + (op & 63));
                }
                max
            })
            .collect();
        assert_eq!(max as usize, b.master().len());
        Self {
            raw: b.raw.clone(),
            ops,
            high,
            later,
            n: b.n,
        }
    }
    pub fn bytes(&self) -> usize {
        self.raw.len() + 4 * (self.ops.len() + self.later.len() + self.high.len())
    }
    pub fn project(&self, p: u32, out: &mut Vec<u32>) {
        let g = self.high.partition_point(|&x| x <= p);
        let j = 64 * g;
        let i = j + self.ops[j..]
            .iter()
            .position(|&op| addr(op) + (op & 63) > p)
            .unwrap();
        let op = self.ops[i];
        debug_assert!(i < j + 64 && addr(op) <= p);
        out.push((i as u32) * 32 + p - addr(op));
        if op & MIRROR == 0 {
            return;
        }
        let k = self
            .later
            .partition_point(|&i| addr(self.ops[i as usize]) <= p);
        let start = addr(self.ops[self.later[k - 1] as usize]);
        for &j in self.later[..k].iter().rev() {
            if addr(self.ops[j as usize]) != start {
                break;
            }
            out.push(j * 32 + p - start);
        }
    }
    pub fn find(&self, work: &mut Scratch, k: Kernels) -> Result<(), mibz2::ErrorKind> {
        mibz2::scan_counts(&self.raw[..self.raw.len() - 32], &mut work.runs, k)?;
        work.cuts.clear();
        for &(i, _, _) in &work.runs {
            self.project(i + 4, &mut work.cuts);
        }
        work.cuts.sort_unstable();
        Ok(())
    }
    pub fn dense(&self, dst: &mut Vec<u8>) {
        dst.resize(self.n + 32, 0);
        assert_eq!(burst(&self.ops, &self.raw, dst, 0), self.n);
        dst.truncate(self.n);
    }
    pub fn expand(&self, edits: &[u32], dst: &mut Vec<u8>, base: usize) {
        let mut i = base;
        let mut next = 0;
        let mut growth = 0isize;
        dst.resize(base + self.n + 32, 0);
        let mut a = 0;
        while a < edits.len() {
            let j = (edits[a] >> 5) as usize;
            i = burst(&self.ops[next..j], &self.raw, dst, i);
            let op = self.ops[j];
            let src = &self.raw[addr(op) as usize..][..(op & 63) as usize];
            let mut lane = 0;
            while a < edits.len() && (edits[a] >> 5) as usize == j {
                let stop = (edits[a] & 31) as usize;
                dst[i..i + (stop - lane)].copy_from_slice(&src[lane..stop]);
                i += stop - lane;
                let cnt = src[stop] as usize;
                let val = dst[i - 1];
                growth += cnt as isize - 1;
                let need = base + (self.n as isize + growth) as usize + 32;
                if need > dst.len() {
                    dst.resize(need, 0);
                }
                dst[i..i + cnt].fill(val);
                i += cnt;
                a += 1;
                lane = stop + 1;
            }
            dst[i..i + (src.len() - lane)].copy_from_slice(&src[lane..]);
            i += src.len() - lane;
            next = j + 1;
        }
        i = burst(&self.ops[next..], &self.raw, dst, i);
        assert_eq!(i, base + (self.n as isize + growth) as usize);
        dst.truncate(i);
    }
}
#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = addr(op) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}
#[derive(Default)]
pub struct Scratch {
    pub runs: Vec<(u32, u8, u8)>,
    pub cuts: Vec<u32>,
    pub temp: Vec<u8>,
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{erase, lap::Lap};
    fn check(l: &Lap, min: usize) {
        let b = Book::make(l, 8, min);
        let f = Basis::from_book(&b);
        for i in 0..b.master().len() {
            let mut a = vec![];
            let mut z = vec![];
            b.positions(i, &mut a);
            f.project(i as u32, &mut z);
            z.sort_unstable();
            assert_eq!(a, z);
        }
        let mut s = Scratch::default();
        let k = Kernels::detect();
        let mut want = vec![];
        let mut got = vec![192; 7];
        assert_eq!(f.find(&mut s, k), mibz2::rle::unrle(&l.bytes, &mut want, k));
        if !erase::classify(&l.bytes).1 {
            f.expand(&s.cuts, &mut got, 7);
            assert_eq!(&got[..7], &[192; 7]);
            assert_eq!(&got[7..], &want);
        }
    }
    #[test]
    fn exhaust() {
        for n in 0..=14 {
            for bits in 0..1usize << n {
                let s = (0..n).map(|i| ((bits >> i) & 1) as u8).collect::<Vec<_>>();
                check(
                    &Lap {
                        bytes: s,
                        widths: vec![9; n],
                    },
                    1,
                );
            }
        }
    }
    #[test]
    fn repeat_and_cross() {
        for c in [0, 1, 2, 4, 255] {
            for n in 0..=130 {
                let mut w = vec![0, 1, 0, 1];
                w.extend(std::iter::repeat_n(c, n));
                w.extend([c, c, c, c, 255, 2, 1, 2, 1, 2, 1]);
                let mut l = Lap {
                    bytes: vec![],
                    widths: vec![],
                };
                for i in 0..17 {
                    l.bytes.extend_from_slice(&w);
                    l.widths.resize(l.bytes.len(), 9);
                    l.bytes.extend_from_slice(&[i, c, c, c, c, i]);
                    l.widths.resize(l.bytes.len(), 2);
                }
                check(&l, 1);
                l.bytes.extend_from_slice(&[0; 4]);
                l.widths.resize(l.bytes.len(), 2);
                check(&l, 1);
            }
        }
    }
}
