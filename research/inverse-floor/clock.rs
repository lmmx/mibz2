//! Deliver unweighted fresh gaps and backward copies. Only true count
//! events carry an adjustment to the logical address. Valid plans only.
use crate::rolling::{Plan, Span};
use mibz2::{ErrorKind, Kernels};

const G: usize = 256;
const MASK: usize = (1 << 20) - 1;
#[derive(Clone, Copy, Default)]
struct Record(u64);
impl Record {
    fn new(gap: usize, pad: bool, source: usize, len: usize) -> Self {
        assert!(gap <= MASK && source <= MASK && len <= MASK);
        Self(gap as u64 | ((source as u64) << 20) | ((len as u64) << 40) | ((pad as u64) << 60))
    }
    #[inline(always)]
    fn get(self) -> (usize, usize, usize, usize) {
        let x = self.0 as usize;
        (x & MASK, x >> 60, (x >> 20) & MASK, (x >> 40) & MASK)
    }
}
#[derive(Clone, Default)]
pub struct Chain {
    seed: Vec<u8>,
    copies: Vec<Record>,
    pub n: usize,
}
impl Chain {
    pub fn make(plan: &Plan, raw: &[u8], weighted: bool, k: Kernels) -> Self {
        let mut delta = vec![0; raw.len() + 1];
        if weighted {
            let mut events = vec![];
            mibz2::scan_counts(raw, &mut events, k).unwrap();
            let (mut at, mut z) = (0, 0isize);
            for (j, _, n) in events {
                let limit = j as usize + 5;
                delta[at..limit].fill(z);
                z += n as isize - 1;
                at = limit;
            }
            delta[at..].fill(z);
        }
        let d = |i: usize| i.checked_add_signed(delta[i]).unwrap();
        let mut seed = vec![];
        let mut copies = vec![];
        let (mut gap, mut pad) = (0, false);
        let mut next = 0;
        for &Span { p, size, source } in &plan.spans {
            assert_eq!(next, p);
            next += size;
            let len = d(next) - d(p);
            if let Some(s) = source {
                assert!(s + size <= p && raw[s..s + size] == raw[p..next]);
                assert_eq!(d(s + size) - d(s), len);
                copies.push(Record::new(gap, pad, d(s), len));
                gap = 0;
                pad = false;
            } else {
                assert_eq!(gap, 0);
                pad = seed.last() == Some(&raw[p]);
                if pad {
                    seed.push(raw[p] ^ 1);
                }
                seed.extend_from_slice(&raw[p..next]);
                gap = len;
            }
        }
        assert_eq!(next, plan.n);
        copies.push(Record::new(gap, pad, 0, 0));
        seed.resize(seed.len() + 32, 0);
        Self {
            seed,
            copies,
            n: d(plan.n),
        }
    }
    pub fn bytes(&self) -> usize {
        self.seed.len() + 8 * self.copies.len()
    }
    pub fn records(&self) -> usize {
        self.copies.len()
    }
    pub fn encoded(&self) -> &[u8] {
        &self.seed[..self.seed.len() - 32]
    }

    pub fn flat(&self, dst: &mut Vec<u8>, base: usize, expanded: Option<&[u8]>) {
        let data = expanded.unwrap_or(&self.seed);
        dst.resize(base + self.n + 32, 0);
        let mut i = 0;
        let mut d = base;
        for &r in &self.copies {
            let (gap, pad, s, len) = r.get();
            i += pad;
            fresh::<true>(data, i, dst, d, gap);
            i += gap;
            d += gap;
            previous::<true>(dst, d, base + s, len);
            d += len;
        }
        assert_eq!(i + 32, data.len());
        assert_eq!(d, base + self.n);
        dst.truncate(d);
    }

    pub fn apply<const BULK: bool>(
        &self,
        dst: &mut Vec<u8>,
        base: usize,
        tmp: &mut Clock,
        k: Kernels,
    ) -> Result<(), ErrorKind> {
        mibz2::scan_counts(self.encoded(), &mut tmp.fresh, k)?;
        tmp.events.clear();
        tmp.events.push(Point::default()); // cumulative shift before event 1
        tmp.pages.clear();
        let mut z = 0i32;
        let limit = base + self.n + 32;
        if BULK {
            dst.resize(limit, 0);
        } else {
            dst.truncate(base);
            dst.reserve(self.n);
        }
        let (mut i, mut j, mut p, mut d) = (0, 0, 0, base);
        let mut next = tmp.fresh.first().map_or(usize::MAX, |r| r.0 as usize + 4);
        for &r in &self.copies {
            let (gap, pad, s, len) = r.get();
            i += pad;
            let end = i + gap;
            while next < end {
                let n = next - i;
                fresh::<BULK>(&self.seed, i, dst, d, n);
                d += n;
                p += n;
                let (_, c, extra) = tmp.fresh[j];
                let growth = extra as i32 - 1;
                z += growth;
                tmp.note(p, z, growth);
                if BULK {
                    grow(dst, limit, z);
                    dst[d..d + extra as usize].fill(c);
                } else {
                    dst.resize(d + extra as usize, c);
                }
                d += extra as usize;
                p += 1;
                i = next + 1;
                j += 1;
                next = tmp.fresh.get(j).map_or(usize::MAX, |r| r.0 as usize + 4);
            }
            let n = end - i;
            fresh::<BULK>(&self.seed, i, dst, d, n);
            d += n;
            p += n;
            i = end;
            // Only the terminal record has zero length.
            if len == 0 {
                break;
            }
            let mut a = tmp.lower(s);
            let src = base + s.wrapping_add_signed(tmp.events[a - 1].after as isize);
            let before = z;
            while let Some(&Point { at, jump, .. }) = tmp.events.get(a) {
                if at as usize >= s + len {
                    break;
                }
                z += jump;
                tmp.note(p + (at as usize - s), z, jump);
                a += 1;
            }
            if BULK && z != before {
                grow(dst, limit, z);
            }
            let l = len.wrapping_add_signed((z - before) as isize);
            previous::<BULK>(dst, d, src, l);
            d += l;
            p += len;
        }
        assert_eq!((p, i + 32, j), (self.n, self.seed.len(), tmp.fresh.len()));
        assert_eq!(d, (base + self.n).wrapping_add_signed(z as isize));
        dst.truncate(d);
        Ok(())
    }
}
#[inline(always)]
fn grow(dst: &mut Vec<u8>, limit: usize, z: i32) {
    let need = limit.wrapping_add_signed(z as isize);
    if need > dst.len() {
        dst.resize(need, 0);
    }
}
#[derive(Clone, Copy, Default, Debug)]
struct Point {
    at: u32,
    after: i32,
    jump: i32,
}
#[derive(Default)]
pub struct Clock {
    pub fresh: Vec<(u32, u8, u8)>,
    events: Vec<Point>,
    pages: Vec<u32>,
}
impl Clock {
    #[inline]
    fn lower(&self, s: usize) -> usize {
        let mut i = self
            .pages
            .get(s / G)
            .map_or(self.events.len(), |&j| j as usize);
        while self.events.get(i).is_some_and(|r| (r.at as usize) < s) {
            i += 1;
        }
        i
    }
    fn note(&mut self, p: usize, after: i32, jump: i32) {
        debug_assert!(self.events.len() == 1 || (self.events.last().unwrap().at as usize) < p);
        if p / G >= self.pages.len() {
            self.pages.resize(p / G + 1, self.events.len() as u32);
        }
        self.events.push(Point {
            at: p as u32,
            after,
            jump,
        });
    }
    pub fn live(&self) -> usize {
        self.events.len() * 12 + self.fresh.len() * 8 + 4 * self.pages.len()
    }
    pub fn inspect(&self, ref_events: &[(u32, u8, u8)]) {
        assert_eq!(ref_events.len() + 1, self.events.len());
        let mut z = 0;
        for (&(j, _, n), x) in ref_events.iter().zip(&self.events[1..]) {
            z += n as i32 - 1;
            assert_eq!((j + 4, n as i32 - 1, z), (x.at, x.jump, x.after));
        }
    }
}
#[inline]
fn fresh<const BULK: bool>(data: &[u8], i: usize, dst: &mut Vec<u8>, d: usize, n: usize) {
    if !BULK {
        dst.extend_from_slice(&data[i..i + n]);
    } else if n != 0 {
        if n <= 32 {
            dst[d..d + 32].copy_from_slice(&data[i..i + 32]);
        } else {
            dst[d..d + n].copy_from_slice(&data[i..i + n]);
        }
    }
}
#[inline]
fn previous<const BULK: bool>(dst: &mut Vec<u8>, d: usize, s: usize, n: usize) {
    debug_assert!(s + n <= d);
    if !BULK {
        dst.extend_from_within(s..s + n);
    } else if n != 0 {
        dst.copy_within(s..s + if n <= 32 { 32 } else { n }, d);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn examine(plan: Plan, raw: Vec<u8>) {
        let k = Kernels::detect();
        let mut original = vec![];
        let mut ans = vec![12, 4];
        mibz2::scan_counts(&raw, &mut original, k).unwrap();
        mibz2::rle::unrle_scalar(&raw, &mut ans, 0).unwrap();
        let a = Chain::make(&plan, &raw, false, k);
        let b = Chain::make(&plan, &raw, true, k);
        let mut dst = vec![12, 4];
        let mut clock = Clock::default();
        a.apply::<true>(&mut dst, 2, &mut clock, k).unwrap();
        assert_eq!(dst, ans);
        clock.inspect(&original);
        a.flat(&mut dst, 2, None);
        assert_eq!(&dst[2..], raw);
        a.apply::<false>(&mut dst, 2, &mut clock, k).unwrap();
        assert_eq!(dst, ans);
        let mut seed = vec![];
        mibz2::rle::unrle_scalar(b.encoded(), &mut seed, 0).unwrap();
        seed.resize(seed.len() + 32, 0);
        b.flat(&mut dst, 2, Some(&seed));
        assert_eq!(dst, ans);
    }
    #[test]
    fn propagates() {
        for extra in 0..=255u8 {
            let mut raw = vec![];
            let mut spans = vec![];
            let mut s = 0;
            for i in 0..32 {
                let p = raw.len();
                let r = [3, 4, 23, 23, 23, 23, extra, 5, 6];
                spans.push(Span {
                    p,
                    size: r.len(),
                    source: (i != 0).then_some(s),
                });
                s = p;
                raw.extend(r);
                if i % 3 == 0 && i > 0 {
                    let mut data = vec![7, 8, 11, 11, 11, 11, 255 - extra, 6, 7];
                    for _ in 0..(23 * i) % 91 {
                        data.extend([1, 2]);
                    }
                    data.push(7);
                    spans.push(Span {
                        p: raw.len(),
                        size: data.len(),
                        source: None,
                    });
                    raw.extend(data);
                }
            }
            examine(
                Plan {
                    spans,
                    n: raw.len(),
                },
                raw,
            );
        }
    }
    #[test]
    fn range_and_crossing() {
        for n in 0..514 {
            let mut raw: Vec<u8> = (0..n).map(|i| (i % 7) as u8).collect();
            let record = [20, 20, 20, 20, 0, 22, 23, 7, 7, 7, 7, 255, 8];
            raw.extend(record);
            raw.extend(record);
            let len = raw.len();
            let mut spans = vec![Span {
                p: 0,
                size: len,
                source: None,
            }];
            for (from, size) in [(0, len), (n + 5, 8), (len - 13, 13), (len, len), (n, 5)] {
                spans.push(Span {
                    p: raw.len(),
                    size,
                    source: Some(from),
                });
                raw.extend_from_within(from..from + size);
            }
            examine(
                Plan {
                    spans,
                    n: raw.len(),
                },
                raw,
            );
        }
        let mut bad = Chain::default();
        bad.seed = vec![2; 36];
        assert!(bad
            .apply::<true>(&mut vec![], 0, &mut Clock::default(), Kernels::detect())
            .is_err());
    }
}
