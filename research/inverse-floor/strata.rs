// A page advances by ordinary encoded bytes, then by the exact count.
// Overlapping short moves are done first. Only the bulk moves are disjoint.
use crate::{cursor::Cursor, tape::Tape};
const MAX: usize = 4095;
#[derive(Default, Clone)]
pub struct Deck {
    pub pages: Vec<[u32; 2]>,
    pub ops: Vec<u32>,
    pub counts: [usize; 4],
}
struct Compile {
    out: Deck,
    bucket: [Vec<u32>; 4],
    widths: [usize; 4],
    used: usize,
}
impl Compile {
    fn part(&mut self, mut at: usize, mut n: usize) {
        assert!(self.used + n <= MAX);
        for j in (0..4).rev() {
            let w = self.widths[j];
            if w == 0 {
                continue;
            }
            while n >= w || j == 0 && n > 0 {
                let step = w.min(n);
                self.bucket[j].push(((at << 12) + self.used) as u32);
                self.used += step;
                at += step;
                n -= step;
            }
        }
        assert_eq!(n, 0);
    }
    fn span(&mut self, mut at: usize, mut n: usize) {
        // Prefer whole spans on fresh pages, to avoid artificial tails.
        if self.used + n > MAX && self.used > 0 {
            self.page(0);
        }
        while n > MAX {
            let stripe = 3840; // divisible by all widths through 256
            self.part(at, stripe);
            self.page(0);
            at += stripe;
            n -= stripe;
        }
        if n > 0 {
            self.part(at, n);
        }
    }
    fn page(&mut self, count_plus_one: usize) {
        if self.used == 0 && count_plus_one == 0 {
            return;
        }
        assert!(self.used <= MAX && count_plus_one < 1 << 20);
        let mut v = 0u32;
        for j in 0..4 {
            let n = self.bucket[j].len();
            self.out.counts[j] += n;
            if j == 0 {
                assert!(n <= MAX);
                v = n as u32;
            } else {
                assert!(n <= 63);
                v |= (n as u32) << (6 + 6 * j);
            }
            self.out.ops.append(&mut self.bucket[j]);
        }
        self.out
            .pages
            .push([((count_plus_one << 12) | self.used) as u32, v]);
        self.used = 0;
    }
    fn interval(&mut self, ops: &[u32]) {
        let (mut p, mut n) = (0usize, 0usize);
        for &z in ops {
            let (x, h) = ((z >> 6) as usize, (z & 63) as usize);
            if n > 0 && p + n != x {
                self.span(p, n);
                n = 0;
            }
            if n == 0 {
                p = x;
            }
            n += h;
        }
        if n > 0 {
            self.span(p, n);
        }
    }
}
#[inline(always)]
pub(crate) fn layer<const W: usize>(ops: &[u32], s: &[u8], out: &mut [u8], begin: usize, n: usize) {
    if W != 0 {
        for &v in &ops[begin..begin + n] {
            let x = (v >> 12) as usize;
            let y = (v & 4095) as usize;
            out[y..y + W].copy_from_slice(&s[x..x + W]);
        }
    } else {
        debug_assert_eq!(n, 0);
    }
}
impl Deck {
    pub fn compile(t: &Tape, c: &Cursor, widths: [usize; 4]) -> Self {
        assert!(t.pool.len() <= 1 << 20);
        assert!([16, 32].contains(&widths[0]));
        let mut a = Compile {
            out: Self::default(),
            bucket: Default::default(),
            widths,
            used: 0,
        };
        let mut i = 0;
        for &(stop, p) in &c.stops {
            let to = stop as usize;
            a.interval(&t.ops[i..to]);
            a.page(p as usize + 1);
            i = to;
        }
        a.interval(&t.ops[i..]);
        a.page(0);
        a.out.pages.shrink_to_fit();
        a.out.ops.shrink_to_fit();
        a.out
    }
    pub fn size(&self) -> usize {
        4 * self.ops.len() + 8 * self.pages.len()
    }
    pub fn store(&self, widths: [usize; 4]) -> usize {
        self.counts
            .into_iter()
            .zip(widths)
            .map(|(n, w)| n * w)
            .sum()
    }
    pub fn play<const A: usize, const B: usize, const C: usize, const D: usize>(
        &self,
        t: &Tape,
        out: &mut Vec<u8>,
        begin: usize,
    ) -> usize {
        let mut need = begin + t.n + 32;
        if need > out.len() {
            out.resize(need, 0);
        }
        let mut i = 0;
        let mut at = begin;
        let v = &self.ops;
        let s = &t.pool;
        for &[h, sizes] in &self.pages {
            let n = (h & 4095) as usize;
            let a = (sizes & 4095) as usize;
            let b = ((sizes >> 12) & 63) as usize;
            let c = ((sizes >> 18) & 63) as usize;
            let d = (sizes >> 24) as usize;
            let slice = &mut out[at..at + n + 32];
            layer::<A>(v, s, slice, i, a);
            i += a;
            layer::<B>(v, s, slice, i, b);
            i += b;
            layer::<C>(v, s, slice, i, c);
            i += c;
            layer::<D>(v, s, slice, i, d);
            i += d;
            at += n;
            let e = (h >> 12) as usize;
            if e != 0 {
                let count = s[e - 1] as usize;
                let y = out[at - 1];
                need = need - 1 + count;
                if need > out.len() {
                    out.resize(need, 0);
                }
                out[at..at + count].fill(y);
                at += count;
            }
        }
        assert_eq!((i, at + 32), (v.len(), need));
        at
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts() {
        let mut out = vec![99; 5];
        let mut reference = out.clone();
        for size in [
            1, 31, 32, 33, 63, 79, 81, 126, 128, 256, 512, 4091, 4095, 4096, 4097, 5160, 19684,
        ] {
            for c in [0u8, 1, 4, 31, 32, 127, 252, 255] {
                let mut pool: Vec<u8> = (0..size).map(|x| (x % 113) as u8).collect();
                pool.extend_from_slice(&[3, 3, 3, 3, c, 6, 6, 6, 6, 255, 9, 9, 9, 9, 0, 7]);
                let n = pool.len();
                let mut ops = vec![];
                for i in (0..n).step_by(32) {
                    ops.push(((i << 6) | (n - i).min(32)) as u32);
                }
                pool.resize(n + 32, 0);
                let mut t = Tape {
                    pool,
                    ops,
                    n,
                    ..Tape::default()
                };
                let m = Cursor::attach(&mut t, &[size + 4, size + 9, size + 14]);
                let stop = crate::keep::retained(&t, &m, &mut reference, 5);
                macro_rules! check {
                    ($a:literal,$b:literal,$c:literal,$d:literal) => {
                        let p = Deck::compile(&t, &m, [$a, $b, $c, $d]);
                        let at = p.play::<$a, $b, $c, $d>(&t, &mut out, 5);
                        assert_eq!(at, stop);
                        assert_eq!(out[..at], reference[..stop]);
                    };
                }
                check!(16, 64, 128, 256);
                check!(32, 128, 512, 0);
                check!(32, 0, 0, 0);
            }
        }
    }
}
