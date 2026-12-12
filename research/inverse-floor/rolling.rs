use crate::{meetings::Meetings, peaks};
use mibz2::{ErrorKind, Kernels};
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub p: usize,
    pub size: usize,
    pub source: Option<usize>,
}
#[derive(Default)]
pub struct Plan {
    pub n: usize,
    pub spans: Vec<Span>,
}
impl Plan {
    fn add(&mut self, size: usize, source: Option<usize>) {
        if size == 0 {
            return;
        }
        if let Some(q) = source {
            assert!(q + size <= self.n);
        }
        if let Some(previous) = self.spans.last_mut() {
            if previous.source.map(|i| i + previous.size) == source {
                // Coalesce copies only when the combined source remains entirely in the past.
                if source.is_none_or(|i| i + size <= previous.p) {
                    previous.size += size;
                    self.n += size;
                    return;
                }
            }
        }
        self.spans.push(Span {
            p: self.n,
            size,
            source,
        });
        self.n += size;
    }
    pub fn from_hubs(data: &Meetings, q: usize, k: usize, min: usize) -> Self {
        let w = data.words();
        let l = peaks::Path::new(&w, data.start_order.clone(), false).cover(k);
        let r = peaks::compare_ends(&w, &data.end_order, q).cover(k);
        let mut upper = vec![0; w.len()];
        for &a in &l {
            upper[a.host] = upper[a.host].max(a.reach);
        }
        let (mut left, mut right) = (vec![(0, 0); w.len()], vec![(0, 0); w.len()]);
        let mut out = Self::default();
        assert!(min >= 2);
        let cut = |s: &[u8], i: usize| i == s.len() || (s[i - 2] != s[i - 1] && s[i - 1] != s[i]);
        for (i, &s) in w.iter().enumerate() {
            let at = out.n;
            let n = s.len();
            let a = l[i].host;
            let b = r[i].host;
            let p = (min..=l[i].reach)
                .rev()
                .find(|&j| cut(s, j) && (j == upper[a] || cut(w[a], j)))
                .unwrap_or(0);
            let max = r[i].reach.saturating_sub(2).min(n - p);
            let t = (min..=max).rev().find(|&j| cut(s, n - j)).unwrap_or(0);
            let (al, lr) = left[a];
            let (bl, rr) = right[b];
            let first = p.min(al);
            let last = t.min(bl);
            out.add(first, Some(lr));
            out.add(n - first - last, None);
            out.add(last, Some(rr - last));
            if p > al {
                left[a] = (p, at);
            }
            if t > bl {
                right[b] = (t, at + n);
            }
        }
        assert_eq!(out.n, data.raw.len());
        // Nested updates supply exactly the final maximum on each side;
        // everything not assigned to one of the two classes is literal.
        out
    }
}
#[derive(Clone, Default)]
pub struct Picture {
    pub ops: Vec<u32>,
    pub size: usize,
    pub start: usize,
}
#[derive(Clone, Default)]
pub struct Roll {
    pub n: usize,
    pub seed: Vec<u8>,
    pub map: Picture,
}
fn coordinates(raw: &[u8], k: Kernels) -> Vec<usize> {
    let mut counts = vec![];
    mibz2::scan_counts(raw, &mut counts, k).unwrap();
    let mut a = vec![0usize; raw.len() + 1];
    let mut pos = 0;
    let mut from = 0;
    for (j, _, n) in counts {
        let end = j as usize + 4;
        for x in &mut a[from..=end] {
            *x = pos;
            pos += 1;
        }
        pos = pos - 1 + n as usize;
        from = end + 1;
    }
    for x in &mut a[from..] {
        *x = pos;
        pos += 1;
    }
    a
}
impl Plan {
    // Oracle only. Coordinate costs are restored separately.
    pub fn compile(
        &self,
        raw: &[u8],
        weighted: bool,
        apart: bool,
        k: Kernels,
    ) -> (Roll, usize, usize) {
        let c = if weighted {
            coordinates(raw, k)
        } else {
            (0..=raw.len()).collect()
        };
        let mut seed = vec![];
        let mut dummy = 0;
        for &Span { p, size, source } in &self.spans {
            if let Some(s) = source {
                assert!(raw[p..p + size] == raw[s..s + size]);
                assert_eq!(c[p + size] - c[p], c[s + size] - c[s]);
            } else {
                if seed.last() == Some(&raw[p]) {
                    seed.push(raw[p] ^ 1);
                    dummy += 1;
                }
                seed.extend_from_slice(&raw[p..p + size]);
            }
        }
        let m = if weighted {
            *coordinates(&seed, k).last().unwrap()
        } else {
            seed.len()
        };
        let size = c[self.n];
        assert!(m <= size);
        let start = if apart { size + 32 } else { size + 32 - m };
        let mut pos = 0;
        let mut at = 0;
        let mut prev = None;
        let mut ops = vec![];
        for &Span { p, size, source } in &self.spans {
            assert_eq!(pos, c[p]);
            let n = c[p + size] - pos;
            let q = if let Some(s) = source {
                assert!(c[s] + n <= pos);
                c[s]
            } else {
                if prev == Some(raw[p]) {
                    at += 1;
                }
                prev = Some(raw[p + size - 1]);
                let q = at;
                at += n;
                start + q
            };
            for i in (0..n).step_by(32) {
                assert!(q + i < 1 << 26);
                assert!(source.is_some() || q + i >= pos + 32);
                ops.push((((q + i) as u32) << 6) | (n - i).min(32) as u32);
                pos += (n - i).min(32);
            }
        }
        assert_eq!(at, m);
        assert_eq!(pos, size);
        (
            Roll {
                seed,
                map: Picture { ops, start, size },
                n: self.n,
            },
            m,
            dummy,
        )
    }
}
impl Roll {
    pub fn bytes(&self) -> usize {
        self.seed.len() + self.map.ops.len() * 4
    }
    pub fn place<const WEIGHTED: bool>(
        &self,
        dst: &mut Vec<u8>,
        base: usize,
        k: Kernels,
    ) -> Result<(), ErrorKind> {
        dst.resize(base + self.map.start, 0);
        if WEIGHTED {
            mibz2::rle::unrle(&self.seed, dst, k)?;
        } else {
            dst.extend_from_slice(&self.seed);
        }
        let len = dst.len();
        assert!(len >= base + self.map.size + 32);
        dst.resize(len + 32, 0);
        self.map.fill(&mut dst[base..]);
        dst.truncate(base + self.map.size);
        Ok(())
    }
}
impl Picture {
    #[inline(never)]
    pub fn fill(&self, dst: &mut [u8]) {
        let mut d = 0;
        for &op in &self.ops {
            let p = (op >> 6) as usize;
            dst.copy_within(p..p + 32, d);
            d += (op & 63) as usize;
        }
        assert_eq!(d, self.size);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn exercise(data: &Meetings, k: Kernels) {
        let mut oracle = vec![72];
        mibz2::rle::unrle_scalar(&data.raw, &mut oracle, 0).unwrap();
        for q in [0, usize::MAX] {
            for threshold in [2, 3, 6] {
                let b = Plan::from_hubs(data, q, threshold, 2);
                for (weight, apart) in [(true, false), (true, true), (false, false)] {
                    let (r, _, _) = b.compile(&data.raw, weight, apart, k);
                    let mut got = vec![72];
                    if weight {
                        r.place::<true>(&mut got, 1, k).unwrap();
                        assert_eq!(got, oracle);
                    } else {
                        r.place::<false>(&mut got, 1, k).unwrap();
                        assert_eq!(&got[1..], data.raw);
                    }
                }
            }
        }
    }
    #[test]
    fn grow_and_spill() {
        let k = Kernels::detect();
        for value in 0u8..=255 {
            let mut raw = vec![];
            let mut ends = vec![0];
            for &n in &[2, 3, 8, 2, 12, 18, 33, 0, 1, 40, 64, 90, 3, 8, 2, 1, 3] {
                let mut a = vec![80, 92, 92, 92, 92, value, 50, 7];
                for j in 0..n {
                    a.extend([((j % 6) + 20) as u8, 4]);
                }
                if n % 2 == 0 {
                    a.extend([0, 9, 8, 13, 13, 13, 13, value, 20, 11]);
                }
                a.push(3);
                raw.extend(a);
                ends.push(raw.len());
            }
            let count = ends.len() - 1;
            let mut order: Vec<_> = (0..count).collect();
            order.sort_by_key(|&i| &raw[ends[i]..ends[i + 1]]);
            exercise(
                &Meetings {
                    raw,
                    ends,
                    start_order: order,
                    end_order: (0..count).rev().collect(),
                    crc: 0,
                },
                k,
            );
        }
    }
    #[test]
    fn all_short() {
        let k = Kernels::detect();
        for code in 0..4096 {
            let mut raw = vec![];
            let mut ends = vec![0];
            for j in 0..8 {
                let x = if j % 3 == 0 { code } else { code >> 4 };
                let mut a = vec![19];
                for i in 0..j + 2 {
                    a.push(8 + ((x >> i) & 1) as u8);
                }
                a.extend_from_slice(&[1, 2, 1]);
                raw.extend(a);
                ends.push(raw.len());
            }
            exercise(
                &Meetings {
                    raw,
                    ends,
                    start_order: (0..8).collect(),
                    end_order: (0..8).rev().collect(),
                    crc: 0,
                },
                k,
            );
        }
        let mut bad = Roll::default();
        bad.seed = vec![3; 4];
        assert!(bad.place::<true>(&mut vec![], 0, k).is_err());
    }
}
