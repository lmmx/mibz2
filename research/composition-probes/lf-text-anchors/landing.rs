//! Turn sampled pre-RLE addresses into disjoint final destination slices.
use super::{go, Cuts, Jump, Runs};
const T: usize = 32;
const PAGE: usize = 256 * T;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edit {
    at: usize, // position of the count in the marked stream
    byte: u8,
    count: u8,
}
#[derive(Clone, Copy, Debug)]
struct Start {
    dst: usize,
    edit: usize,
}
pub struct Plan {
    n: usize,
    pub bytes: usize,
    edits: Vec<Edit>,
    pages: Vec<Start>,
    pub quartets: usize,
    pub flagged: usize,
    pub dense: bool,
}
#[derive(Clone, Copy)]
struct Dict<'a> {
    words: &'a [[u8; T]],
    ids: &'a [u32],
}
impl Dict<'_> {
    fn at(self, p: usize) -> u8 {
        self.words[self.ids[p / T] as usize][p % T]
    }
    // Copy every byte exactly once, including at clipped and unaligned ends.
    fn copy(self, mut src: usize, mut dst: &mut [u8]) {
        if src % T != 0 {
            let word = &self.words[self.ids[src / T] as usize][src % T..];
            let len = word.len().min(dst.len());
            dst[..len].copy_from_slice(&word[..len]);
            src += len;
            dst = &mut dst[len..];
        }
        if dst.is_empty() {
            return;
        }
        let ids = &self.ids[src / T..];
        let mut chunks = dst.chunks_exact_mut(T);
        let n = chunks.len();
        for (out, &id) in chunks.by_ref().zip(&ids[..n]) {
            out.copy_from_slice(&self.words[id as usize]);
        }
        let tail = chunks.into_remainder();
        if !tail.is_empty() {
            tail.copy_from_slice(&self.words[ids[n] as usize][..tail.len()]);
        }
    }
}
fn lower(r: &Runs, lo: usize, hi: usize, end: u32, z: u32) -> u32 {
    // Within a single F bucket, P(x) is increasing. Find the first x
    // whose image is >= z, including a possible gap between L runs.
    let mut a = lo;
    let mut b = hi;
    while a < b {
        let mid = (a + b) / 2;
        if go(r.xs[mid], r.psi[mid]) < z {
            a = mid + 1;
        } else {
            b = mid;
        }
    }
    if a == lo {
        return r.xs[lo];
    }
    let x = r.xs[a - 1];
    let y = go(x, r.psi[a - 1]);
    let right = if a == hi { end } else { r.xs[a] };
    (x + (z - y)).min(right)
}
fn intervals(r: &Runs, n: u32) -> Vec<(u32, u32)> {
    let mut hits = Vec::new();
    let mut lo = 0;
    while lo < r.xs.len() {
        let byte = r.psi[lo] >> 24;
        let hi = lo + r.psi[lo..].partition_point(|&e| e >> 24 == byte);
        let end = r.xs.get(hi).copied().unwrap_or(n);
        let (mut a, mut b) = (r.xs[lo], end);
        for _ in 0..3 {
            a = lower(r, lo, hi, end, a);
            b = lower(r, lo, hi, end, b);
            if a == b {
                break;
            }
        }
        if a < b {
            hits.push((a, b));
        }
        lo = hi;
    }
    hits
}
fn flagged(r: &Runs, cuts: &Cuts, k: usize, ranges: &[(u32, u32)]) -> Vec<u64> {
    let mut bits = vec![0; k.div_ceil(64)];
    for &(lo, hi) in ranges {
        for end in lo..hi {
            let mut x = end;
            for i in 0..T {
                let j = cuts.id(x);
                bits[j >> 6] |= 1u64 << (j & 63);
                if i + 1 < T {
                    x = r.back(x).0;
                }
            }
        }
    }
    bits
}
impl Plan {
    pub fn make(r: &Runs, a: &Jump<T>, ids: &[u32], n: usize) -> Option<Self> {
        let ranges = intervals(r, n as u32);
        let q = ranges.iter().map(|&(a, b)| (b - a) as usize).sum::<usize>();
        let dense = q * T > n / 4;
        let marks = if dense || q == 0 {
            Vec::new()
        } else {
            flagged(r, &a.cuts, a.words.len(), &ranges)
        };
        Self::analyse(&a.words, ids, n, &marks, q, dense)
    }
    fn analyse(
        words: &[[u8; T]],
        ids: &[u32],
        n: usize,
        marks: &[u64],
        quartets: usize,
        dense: bool,
    ) -> Option<Self> {
        assert_eq!(ids.len(), n.div_ceil(T));
        let dict = Dict { words, ids };
        let mut used = 0;
        let mut edits = Vec::new();
        let mut bytes = n;
        let mut next = 0usize;
        if dense || !marks.is_empty() {
            for (i, &id) in ids.iter().enumerate() {
                let j = id as usize;
                if !dense && marks[j >> 6] & (1 << (j & 63)) == 0 {
                    continue;
                }
                used += 1;
                let mut p = next.max(i * T);
                let stop = ((i + 1) * T).min(n.saturating_sub(3));
                while p < stop {
                    let x = dict.at(p);
                    if x == dict.at(p + 1) && x == dict.at(p + 2) && x == dict.at(p + 3) {
                        if p + 4 >= n {
                            return None;
                        }
                        let count = dict.at(p + 4);
                        bytes = bytes - 1 + count as usize;
                        edits.push(Edit {
                            at: p + 4,
                            byte: x,
                            count,
                        });
                        p += 5;
                        next = p;
                    } else {
                        p += 1;
                    }
                }
            }
        }
        let mut pages = Vec::with_capacity(n.div_ceil(PAGE) + 1);
        let mut e = 0;
        let mut d = 0;
        for i in (0..n).step_by(PAGE) {
            pages.push(Start { dst: d, edit: e });
            let end = (i + PAGE).min(n);
            d += end - i;
            while e < edits.len() && edits[e].at < end {
                d = d - 1 + edits[e].count as usize;
                e += 1;
            }
        }
        pages.push(Start { dst: d, edit: e });
        assert_eq!((d, e), (bytes, edits.len()));
        Some(Self {
            n,
            bytes,
            edits,
            pages,
            quartets,
            flagged: used,
            dense,
        })
    }
    pub fn write(&self, words: &[[u8; T]], ids: &[u32], dst: &mut [u8]) {
        assert_eq!(self.bytes, dst.len());
        let dict = Dict { words, ids };
        for (i, seam) in self.pages.windows(2).enumerate().rev() {
            let a = seam[0];
            let b = seam[1];
            let mut src = i * PAGE;
            let mut rest = &mut dst[a.dst..b.dst];
            for change in &self.edits[a.edit..b.edit] {
                let (before, tail) = rest.split_at_mut(change.at - src);
                dict.copy(src, before);
                let (fill, after) = tail.split_at_mut(change.count as usize);
                fill.fill(change.byte);
                rest = after;
                src = change.at + 1;
            }
            assert_eq!(src + rest.len(), self.n.min((i + 1) * PAGE));
            dict.copy(src, rest);
        }
    }
    pub fn changes(&self) -> usize {
        self.edits.len()
    }
    pub fn memory(&self) -> usize {
        self.edits.capacity() * std::mem::size_of::<Edit>()
            + self.pages.capacity() * std::mem::size_of::<Start>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compare(maybe: Option<Plan>, words: &[[u8; T]], ids: &[u32], pre: &[u8]) {
        let mut expected = vec![];
        let ok = mibz2::rle::unrle_scalar(pre, &mut expected, 0).is_ok();
        assert_eq!(maybe.is_some(), ok);
        if let Some(plan) = maybe {
            let mut output = vec![0xcc; plan.bytes];
            plan.write(words, ids, &mut output);
            assert_eq!(output, expected);
            let mut edits = vec![];
            let mut i = 0;
            while i + 4 < pre.len() {
                if pre[i..i + 4] == [pre[i]; 4] {
                    edits.push(Edit {
                        at: i + 4,
                        byte: pre[i],
                        count: pre[i + 4],
                    });
                    i += 5;
                } else {
                    i += 1;
                }
            }
            assert_eq!(edits, plan.edits);
        }
    }
    fn case(l: &[u8]) {
        let n = l.len();
        let r = Runs::new(
            &l.iter().map(|&c| u16::from(c) << 8 | 1).collect::<Vec<_>>(),
            n,
        );
        let a = Jump::<T>::make(&r);
        let mut psi: Vec<_> = (0..n).collect();
        psi.sort_by_key(|&i| l[i]);
        let ranges = intervals(&r, n as u32);
        let flags = flagged(&r, &a.cuts, a.words.len(), &ranges);
        let count = ranges.iter().map(|(a, b)| (b - a) as usize).sum();
        for i in 0..n as u32 {
            let mut x = i as usize;
            let mut pre = vec![];
            for _ in 0..n.max(4) {
                x = psi[x];
                pre.push(l[x]);
            }
            assert_eq!(
                ranges.iter().any(|&(a, b)| a <= i && i < b),
                pre[..4] == [pre[0]; 4]
            );
            let ids = a.sample(i, n);
            compare(Plan::make(&r, &a, &ids, n), &a.words, &ids, &pre[..n]);
            compare(
                Plan::analyse(&a.words, &ids, n, &flags, count, false),
                &a.words,
                &ids,
                &pre[..n],
            );
        }
    }
    #[test]
    fn all_marks() {
        for (alphabet, nmax) in [(2usize, 10), (3, 7)] {
            for n in 1..=nmax {
                for mut code in 0..alphabet.pow(n) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let c = code % alphabet;
                            code /= alphabet;
                            c as u8
                        })
                        .collect();
                    case(&l);
                }
            }
        }
        case(&vec![0; 257]);
        case(&[vec![33; 155], vec![255; 130], vec![44; 88], vec![7; 40]].concat());
    }
    #[test]
    fn seams() {
        for seam in [T, PAGE, 2 * PAGE] {
            for start in (seam - 7)..=(seam + 3) {
                for c in [0, 1, 4, 21, 255] {
                    for count in [0, 1, 4, 21, 254, 255] {
                        let mut pre: Vec<_> = (0..start).map(|i| 100 + (i % 11) as u8).collect();
                        pre.extend([c, c, c, c, count, c, c, c, c, 0, c, c, c, c, c, 10, 11]);
                        let mut words = vec![[255; T]; pre.len().div_ceil(T)];
                        let mut flags = vec![0; words.len().div_ceil(64)];
                        for (i, p) in pre.chunks(T).enumerate() {
                            words[i][..p.len()].copy_from_slice(p);
                        }
                        let ids: Vec<u32> = (0..words.len() as u32).collect();
                        for (i, w) in pre.windows(4).enumerate() {
                            if w == [w[0]; 4] {
                                flags[i / T / 64] |= 1u64 << (i / T % 64);
                            }
                        }
                        for len in [start + 4, start + 5, start + 8, start + 13, pre.len()] {
                            let sub = &ids[..len.div_ceil(T)];
                            compare(
                                Plan::analyse(&words, sub, len, &flags, 1, false),
                                &words,
                                sub,
                                &pre[..len],
                            );
                            compare(
                                Plan::analyse(&words, sub, len, &[], 1, true),
                                &words,
                                sub,
                                &pre[..len],
                            );
                        }
                    }
                }
            }
        }
    }
}
