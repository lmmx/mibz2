//! Defer expansion to the end of a page. Every ordinary copy takes
//! the same physical width regardless of its contribution to the page.
use crate::{cursor::Cursor, tape::Tape};
const MAX: u32 = 4095;
const MISSING: u32 = (1 << 20) - 1;
#[derive(Default, Clone)]
pub struct PageTape {
    pub copies: Vec<u32>,
    pub pages: Vec<(u32, u32)>,
    pub joins: usize,
}
impl PageTape {
    fn seal(&mut self, base: &mut u32, count: u32) {
        assert!(*base <= MAX && count <= MISSING);
        self.pages
            .push((self.copies.len() as u32, (count << 12) | *base));
        *base = 0;
    }
    pub fn compile<const ADDRESS: bool>(t: &Tape, c: &Cursor, width: u32) -> Self {
        assert!(width > 0 && width <= MAX);
        assert!(
            t.pool.len() >= width as usize && t.pool.len() - width as usize <= MISSING as usize
        );
        let mut q = PageTape::default();
        let mut pos = 0;
        let mut raw = 0;
        let mut base = 0;
        let mut start = 0u32;
        let mut pending = 0u32;
        for &(end, count) in c
            .stops
            .iter()
            .chain(std::iter::once(&(t.ops.len() as u32, MISSING)))
        {
            assert!(count == MISSING || count < t.pool.len() as u32);
            for i in pos..=end {
                let op = if i == end { 0 } else { t.ops[i as usize] };
                let (p, n) = (op >> 6, op & 63);
                if pending > 0 && n > 0 && start + pending == p {
                    pending += n;
                    q.joins += 1;
                    continue;
                }
                while pending > 0 {
                    let k = pending.min(width);
                    if base + k > MAX {
                        q.seal(&mut base, MISSING)
                    }
                    assert!(start < MISSING);
                    q.copies
                        .push((start << 12) | (if ADDRESS { base } else { k }));
                    base += k;
                    raw += k;
                    pending -= k;
                    start += k;
                }
                pending = n;
                start = p;
            }
            pos = end;
            q.seal(&mut base, count);
        }
        assert_eq!(raw as usize + c.stops.len(), t.n);
        q
    }
    #[inline(never)]
    pub fn play<const W: usize, const ADDR: bool, const RETAIN: bool>(
        &self,
        t: &Tape,
        out: &mut Vec<u8>,
        base: usize,
    ) -> usize {
        let mut need = base + t.n + MAX as usize + W;
        if !RETAIN || out.len() < need {
            out.resize(need, 0)
        }
        let mut d = base;
        let mut i = 0;
        for &(end, x) in &self.pages {
            let n = (x & MAX) as usize;
            let part = &mut out[d..d + MAX as usize + W];
            let mut k = 0;
            for &word in &self.copies[i..end as usize] {
                let addr = (word >> 12) as usize;
                let v = (word & MAX) as usize;
                let q = if ADDR { v } else { k };
                part[q..q + W].copy_from_slice(&t.pool[addr..addr + W]);
                k += v;
            }
            d += if ADDR { n } else { k };
            let at = x >> 12;
            if at != MISSING {
                let v = out[d - 1];
                let size = t.pool[at as usize] as usize;
                need = need - 1 + size;
                if out.len() < need {
                    out.resize(need, 0)
                }
                out[d..d + size].fill(v);
                d += size;
            }
            i = end as usize;
        }
        assert_eq!(d + MAX as usize + W, need);
        if !RETAIN {
            out.truncate(d)
        }
        d
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn each<const W: usize>(t: &Tape, c: &Cursor, want: &[u8]) {
        let a = PageTape::compile::<true>(t, c, W as u32);
        let b = PageTape::compile::<false>(t, c, W as u32);
        assert_eq!(a.pages, b.pages);
        let mut state = vec![99; want.len() + 1024];
        let mut test = |mode: u8| {
            state.fill(99);
            let y = match mode {
                0 => a.play::<W, true, true>(t, &mut state, 3),
                1 => a.play::<W, true, false>(t, &mut state, 3),
                2 => b.play::<W, false, true>(t, &mut state, 3),
                _ => b.play::<W, false, false>(t, &mut state, 3),
            };
            assert_eq!(&state[..3], &[99; 3]);
            assert_eq!(&state[3..y], want);
        };
        for i in 0..4 {
            test(i)
        }
    }
    fn test(w: &[u8], k: usize) {
        let mut expected = vec![];
        if mibz2::rle::unrle_scalar(w, &mut expected, 0).is_err() {
            return;
        }
        let mut t = Tape {
            n: w.len(),
            ..Tape::default()
        };
        for (j, q) in w.chunks(k).enumerate() {
            if j % 3 == 1 {
                t.pool.push(0)
            }
            t.ops.push(((t.pool.len() as u32) << 6) + q.len() as u32);
            t.pool.extend_from_slice(q);
        }
        t.pool.resize(t.pool.len() + 128, 0);
        let c = Cursor::attach(&mut t, &Cursor::classify(w));
        each::<16>(&t, &c, &expected);
        each::<32>(&t, &c, &expected);
        each::<64>(&t, &c, &expected);
        each::<128>(&t, &c, &expected);
    }
    #[test]
    fn checks() {
        for n in 1..=10 {
            for m in 0..1 << n {
                let w: Vec<_> = (0..n).map(|j| ((m >> j) & 1) as u8).collect();
                for k in 1..=n {
                    test(&w, k)
                }
            }
        }
        for x in 0..=255u8 {
            let mut v: Vec<_> = (0..4095 + x as usize).map(|q| (q % 103) as u8).collect();
            v.extend([250, 250, 250, 250, x, 70, 70, 70, 70, 0]);
            v.extend((0..10000).map(|j| (j % 2) as u8));
            v.extend(vec![x; 200]);
            v.extend([0, 0, 0, 0, 255]);
            test(&v, 1 + x as usize % 32);
        }
    }
}
