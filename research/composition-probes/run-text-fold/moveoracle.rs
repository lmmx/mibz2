//! Offline only. Compares each recovered word and its true extent with I2.
use super::{Fold, Part, Word, MASK};
#[derive(Default, Clone, Copy)]
struct Decision {
    lo: u32,
    hi: u32,
    right: u32,
    shift: u32,
    removed: u32,
    addr: u32,
    len: u32,
    hint: usize,
}
fn emit(range: Decision, cut: u32, v: &mut Vec<Decision>) {
    let mut lo = range.lo;
    while lo < range.hi {
        let hi = if cut < 2 {
            range.hi
        } else {
            range.hi.min(lo + cut)
        };
        v.push(Decision { lo, hi, ..range });
        lo = hi;
    }
}
fn raw<const B: u32>(f: Part, x: u32, y: u32, cut: u32, v: &mut Vec<Decision>) {
    let a = Decision {
        lo: x,
        hi: y,
        shift: f.shift,
        removed: f.stamp & MASK,
        right: f.hi,
        addr: f.stamp >> 24,
        ..Decision::default()
    };
    if cut == 0 || f.hi - f.lo <= 2 * (B - 1) {
        emit(a, cut, v)
    } else {
        emit(
            Decision {
                hi: y.min(f.lo + B - 1),
                ..a
            },
            cut,
            v,
        );
        emit(
            Decision {
                lo: x.max(f.hi - (B - 1)),
                ..a
            },
            cut,
            v,
        );
    }
}
#[derive(Default)]
struct Count {
    raw: usize,
    wide: usize,
    advance: usize,
    max: usize,
    clipped: usize,
    fast: usize,
    big: usize,
    atstart: usize,
    fromwide: usize,
    touched: Vec<bool>,
}
impl<const B: u32, const T: u32> Fold<B, T> {
    fn follow(
        &self,
        v: &[Decision],
        c: &mut Count,
        mut x: u32,
        mut w: u32,
        mark: bool,
        expected: super::Found,
        mut j: usize,
    ) {
        let mut at = expected.at as usize;
        let mut clip = w;
        if mark {
            if let Some(z) = self.coarse.initial {
                let b = (at + z.len as usize).min(self.output.words.len());
                assert_eq!(
                    &self.output.words[at..b],
                    &self.coarse.words[z.addr as usize..(z.addr + z.len) as usize]
                );
                x = x.wrapping_add(z.shift);
                at = b;
            }
            j = v.partition_point(|z| z.hi <= x);
        }
        loop {
            let z = v[j];
            assert!(z.hi > x);
            if z.lo > x {
                assert_eq!(
                    (x - z.removed, w.min(z.lo - x), at as u32 - expected.at),
                    (expected.to, expected.width, expected.len)
                );
                c.clipped += usize::from(clip < expected.width);
                break;
            }
            c.touched[j] = true;
            clip = clip.min(z.hi - x);
            w = w.min(z.right - x);
            if z.len == 0 {
                assert_eq!(self.output.words[at], z.addr as u8);
                at += 1;
                c.raw += 1;
            } else {
                let n = z.len as usize;
                assert_eq!(
                    &self.output.words[at..at + n],
                    &self.coarse.words[z.addr as usize..z.addr as usize + n]
                );
                at += n;
                c.wide += 1;
            }
            x = x.wrapping_add(z.shift);
            j = z.hint;
            while v[j].hi <= x {
                j += 1
            }
            let a = j - z.hint;
            c.advance += a;
            c.fast += usize::from(a == 0);
            c.big += usize::from(a > 1);
            c.max = c.max.max(a);
            c.fromwide += usize::from(z.len > 0) * a;
        }
    }
    pub fn move_counts(&self, id: usize, mark: u32, cut: u32) {
        let mut v = Vec::new();
        let mut j = 0;
        let mut fat = 0;
        for &a in &self.detail.rows[..self.input.len()] {
            let mut x = a.lo;
            while self.coarse.pieces[j].lo < a.hi {
                let Word {
                    lo,
                    hi,
                    shift,
                    addr,
                    len,
                    right,
                } = self.coarse.pieces[j];
                assert!(lo >= x && hi <= a.hi);
                raw::<B>(a, x, lo, cut, &mut v);
                let u = v.len();
                emit(
                    Decision {
                        lo,
                        hi,
                        right,
                        shift,
                        removed: a.stamp & MASK,
                        addr,
                        len,
                        hint: 0,
                    },
                    cut,
                    &mut v,
                );
                fat += v.len() - u;
                j += 1;
                x = hi;
            }
            raw::<B>(a, x, a.hi, cut, &mut v);
        }
        let m = v.len();
        v.push(Decision {
            lo: self.n,
            hi: self.n + 1,
            removed: self.n - self.m,
            ..Decision::default()
        });
        let (mut possible, mut maxspan, mut huge, mut area) = (0, 0, 0, 0);
        for k in 0..m {
            let z = v[k];
            let lo = z.lo.wrapping_add(z.shift);
            let last = (z.hi - 1).wrapping_add(z.shift);
            let a = v.partition_point(|s| s.hi <= lo);
            let b = v.partition_point(|s| s.hi <= last);
            v[k].hint = a;
            possible += b - a;
            maxspan = maxspan.max(b - a);
            huge += usize::from(b - a > 1);
            area += z.hi - z.lo;
        }
        let mut c = Count {
            touched: vec![false; m],
            ..Count::default()
        };
        let (mut q, mut idx, mut i) = (0, 0, 0);
        for g in 0..=self.input.len() {
            let (s, w) = if g < self.input.len() {
                let a = self.input[g];
                (a.s, a.w)
            } else {
                (self.n, 0)
            };
            while q < s {
                while v[idx].hi <= q {
                    idx += 1
                }
                let z = self.equations[i];
                self.follow(&v, &mut c, q, s - q, false, z, idx);
                q += z.width;
                i += 1;
            }
            q = s + w;
        }
        self.follow(&v, &mut c, mark, 1, true, self.initial, 0);
        c.atstart = idx;
        let a = [
            id,
            cut as usize,
            self.n as usize,
            self.m as usize,
            m,
            fat,
            area as usize,
            possible,
            maxspan,
            huge,
            c.raw,
            c.wide,
            c.advance,
            c.max,
            c.clipped,
            c.fast,
            c.big,
            c.atstart,
            c.fromwide,
            c.touched.iter().filter(|x| **x).count(),
            self.equations.len(),
            self.output.words.len(),
            self.coarse.initial.map_or(0, |z| z.len as usize),
        ];
        println!(
            "{}",
            a.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
    }
}
