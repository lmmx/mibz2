// Cold constructor for the placements disclosed by firstwrite.hpp.
use crate::cursor::Cursor;
use mibz2::Kernels;
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub dst: usize,
    pub src: usize,
    pub n: usize,
}
pub struct Diary<'a> {
    pub bytes: &'a [u8],
    pub act: [Vec<Move>; 2],
}
fn take(a: &mut &[u8]) -> usize {
    let (w, tail) = a.split_at(4);
    *a = tail;
    u32::from_le_bytes(w.try_into().unwrap()) as usize
}
impl<'a> Diary<'a> {
    pub fn read(a: &mut &'a [u8]) -> Self {
        let mut raw: &'a [u8] = &[];
        let act = std::array::from_fn(|d| {
            let n = take(a);
            let m = take(a);
            if d == 0 {
                let (head, tail) = a.split_at(n);
                *a = tail;
                raw = head;
            } else {
                assert_eq!(n, raw.len());
            }
            let mut v = Vec::with_capacity(m);
            let mut at = 0;
            for _ in 0..m {
                let dst = take(a);
                let src = take(a);
                let n = take(a);
                assert!(at <= dst && n >= 4);
                assert!(if d == 0 {
                    dst + n <= src
                } else {
                    src + n <= dst
                });
                assert!(raw[dst..dst + n] == raw[src..src + n]);
                v.push(Move { src, dst, n });
                at = dst + n;
            }
            v
        });
        Self { bytes: raw, act }
    }
}
pub struct Protect {
    pub counts: Vec<usize>,
    pub weights: Vec<isize>,
    pub bad: Vec<(usize, usize)>,
}
impl Protect {
    pub fn build(data: &[u8]) -> Self {
        let counts = Cursor::classify(data);
        let mut weights = vec![0];
        for &x in &counts {
            weights.push(weights.last().unwrap() + data[x] as isize - 1);
        }
        let mut bad: Vec<(usize, usize)> = vec![];
        for (i, s) in data.windows(4).enumerate() {
            if s[0] == s[1] && s[0] == s[2] && s[0] == s[3] {
                let end = data.len().min(i + 5);
                if let Some(x) = bad.last_mut() {
                    if i <= x.1 {
                        x.1 = end;
                        continue;
                    }
                }
                bad.push((i, end));
            }
        }
        Self {
            counts,
            weights,
            bad,
        }
    }
    pub fn rank(&self, x: usize) -> usize {
        self.counts.partition_point(|&p| p < x)
    }
    pub fn translate(&self, x: usize) -> usize {
        x.checked_add_signed(self.weights[self.rank(x)]).unwrap()
    }
    pub fn untouched(&self, x: usize, n: usize) -> bool {
        let j = self.bad.partition_point(|&(_, b)| b <= x);
        j == self.bad.len() || self.bad[j].0 >= x + n
    }
    fn clip(&self, m: Move, min: usize, mut send: impl FnMut(Move)) {
        let mut a = self.bad.partition_point(|&(_, b)| b <= m.src);
        let mut b = self.bad.partition_point(|&(_, b)| b <= m.dst);
        let at = |i: usize, base: usize| -> (usize, usize) {
            self.bad.get(i).map_or((m.n, m.n), |&(x, y)| {
                ((x.saturating_sub(base)).min(m.n), (y - base).min(m.n))
            })
        };
        let mut start = 0;
        while start < m.n {
            let s = at(a, m.src);
            let t = at(b, m.dst);
            let (left, right) = if s.0 < t.0 {
                a += 1;
                s
            } else {
                b += 1;
                t
            };
            if left >= start + min {
                send(Move {
                    dst: m.dst + start,
                    src: m.src + start,
                    n: left - start,
                });
            }
            start = start.max(right);
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Pair {
    pub dummy: usize,
    pub raw_gap: usize,
    pub gap: usize,
    pub src: usize,
    pub weighted: usize,
    pub n: usize,
    pub phase: usize,
}
pub struct Scheme {
    pub seed: Vec<u8>,
    pub pairs: Vec<Pair>,
    pub raw: usize,
    pub n: usize,
    pub forward: bool,
}
impl Scheme {
    pub fn compile(x: &[u8], a: &[Move], protect: &Protect, min: usize, forward: bool) -> Self {
        let mut seed: Vec<u8> = vec![];
        let mut pairs = vec![];
        let mut left = 0;
        let mut push = |z: Move| {
            assert!(z.dst >= left);
            let mut dummy = 0;
            if left < z.dst && !seed.is_empty() && seed.last().unwrap() == &x[left] {
                seed.push(x[left] ^ 1);
                dummy = 1;
            }
            seed.extend_from_slice(&x[left..z.dst]);
            let earlier = protect.rank(z.src);
            let phase = if z.n == 0 {
                0
            } else if forward {
                earlier
            } else {
                protect.counts.len() - earlier
            };
            let weighted = protect.translate(z.src);
            let gap = protect.translate(z.dst) - protect.translate(left);
            pairs.push(Pair {
                dummy,
                raw_gap: z.dst - left,
                gap,
                src: z.src,
                weighted,
                n: z.n,
                phase,
            });
            left = z.dst + z.n;
        };
        for &z in a {
            if z.n >= min {
                protect.clip(z, min, &mut push);
            }
        }
        push(Move {
            dst: x.len(),
            src: 0,
            n: 0,
        });
        Self {
            seed,
            pairs,
            raw: x.len(),
            n: protect.translate(x.len()),
            forward,
        }
    }
    pub fn replay(&self, decoded: bool, k: Kernels) -> Vec<u8> {
        let mut expand = Vec::new();
        let seed = if decoded {
            mibz2::rle::unrle(&self.seed, &mut expand, k).unwrap();
            &expand
        } else {
            &self.seed
        };
        let mut out = vec![0u8; if decoded { self.n } else { self.raw }];
        let mut dst = if self.forward { 0 } else { out.len() };
        let mut src = if self.forward { 0 } else { seed.len() };
        for i in 0..self.pairs.len() {
            let z = self.pairs[if self.forward {
                i
            } else {
                self.pairs.len() - 1 - i
            }];
            let len = if decoded { z.gap } else { z.raw_gap };
            let from = if decoded { z.weighted } else { z.src };
            if self.forward {
                src += z.dummy;
                out[dst..dst + len].copy_from_slice(&seed[src..src + len]);
                src += len;
                dst += len;
                if z.n > 0 {
                    assert!(from + z.n <= dst);
                    out.copy_within(from..from + z.n, dst);
                    dst += z.n;
                }
            } else {
                if z.n > 0 {
                    assert!(from >= dst);
                    dst -= z.n;
                    out.copy_within(from..from + z.n, dst);
                }
                dst -= len;
                src -= len;
                out[dst..dst + len].copy_from_slice(&seed[src..src + len]);
                src -= z.dummy;
            }
        }
        assert_eq!(
            (dst, src),
            if self.forward {
                (out.len(), seed.len())
            } else {
                (0, 0)
            }
        );
        out
    }
    pub fn check(&self, p: &Protect, expect: &[u8], decoded: &[u8], k: Kernels) {
        let mut d = 0;
        let mut num = 0;
        let mut j = 0;
        let events = Cursor::classify(&self.seed);
        assert_eq!(events.len(), p.counts.len());
        for z in &self.pairs {
            d += z.raw_gap;
            j += z.dummy + z.raw_gap;
            while num < p.counts.len() && p.counts[num] < d {
                assert_eq!(j - events[num], d - p.counts[num]);
                assert_eq!(self.seed[events[num]], expect[p.counts[num]]);
                num += 1;
            }
            if z.n > 0 {
                assert!(p.untouched(z.src, z.n) && p.untouched(d, z.n));
                assert_eq!(p.translate(z.src + z.n), z.weighted + z.n);
                assert_eq!(
                    z.weighted,
                    z.src
                        .checked_add_signed(
                            p.weights[if self.forward {
                                z.phase
                            } else {
                                events.len() - z.phase
                            }]
                        )
                        .unwrap()
                );
            }
            d += z.n;
        }
        assert_eq!((num, d, j), (events.len(), self.raw, self.seed.len()));
        assert!(self.replay(false, k) == expect);
        assert!(self.replay(true, k) == decoded);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_runs() {
        let k = Kernels::detect();
        for n in 4..=13 {
            for b in 0..1usize << n {
                let x: Vec<u8> = (0..n).map(|i| ((b >> i) & 1) as u8).collect();
                let xx = [x.clone(), x.clone(), x].concat();
                let mut value = vec![];
                if mibz2::rle::unrle(&xx, &mut value, k).is_err() {
                    continue;
                }
                let p = Protect::build(&xx);
                for d in [false, true] {
                    let mut a = vec![];
                    for j in 0..2 {
                        a.push(Move {
                            dst: (j + d as usize) * n,
                            src: (j + usize::from(!d)) * n,
                            n,
                        });
                    }
                    for min in [1, 4, 8] {
                        Scheme::compile(&xx, &a, &p, min, d).check(&p, &xx, &value, k);
                    }
                }
            }
        }
    }
    #[test]
    fn high_counts() {
        let k = Kernels::detect();
        for a in 0..=255u8 {
            let x = [7, 7, 7, 7, a, 9, 7, 7, 7, 7, a, 9, 8, 8, 8, 8, 255];
            let mut y = vec![];
            mibz2::rle::unrle(&x, &mut y, k).unwrap();
            let p = Protect::build(&x);
            for d in [false, true] {
                Scheme::compile(
                    &x,
                    &[Move {
                        dst: if d { 6 } else { 0 },
                        src: if d { 0 } else { 6 },
                        n: 6,
                    }],
                    &p,
                    1,
                    d,
                )
                .check(&p, &x, &y, k);
            }
        }
    }
}
