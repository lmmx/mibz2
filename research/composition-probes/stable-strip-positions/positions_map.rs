// Sparse RLE1 discovery, before the first elimination. The projections need
// only the stable strip entries and the already-computed retained counts.
use crate::open::interval_rle::{Hit, RleMeta};

struct Images<'a> {
    records: &'a [[u32; WORDS]],
    n: u32,
    m: u32,
    // ORDINAL_FIELDS
}

impl Images<'_> {
    // ACCESSORS

    // Index immediately after the Y interval that can contain z.
    #[inline(always)]
    fn after(&self, z: u32) -> usize {
        let mut i = 0;
        let mut count = self.records.len();
        if count == 0 {
            return 0;
        }
        while count > 1 {
            let half = count / 2;
            let next = i + half;
            i = if self.y(next) <= z { next } else { i };
            count -= half;
        }
        i + usize::from(self.y(i) <= z)
    }
}

struct Project<'a> {
    images: Images<'a>,
    hits: &'a mut Vec<Hit>,
    queries: usize,
    rows: u32,
}

impl Project<'_> {
    // tag 2 = suffix-2, 1 = suffix-3, 0 = suffix-4.
    // h>0 on a projected triple means a fully interior quartet at len-h.
    #[inline]
    fn record(&mut self, k: u32, width: u32, byte: u8, tag: u32) -> Option<()> {
        if self.hits.len() >= 128 || width > 4095 - self.rows {
            return None;
        }
        if tag > 2 {
            // The original interior search advances five places on a
            // match. Only disjoint or well separated windows are free
            // of this ordering dependence. Otherwise use the old scan.
            for v in &*self.hits {
                let other = v.j & 65535;
                if other > 2
                    && tag.abs_diff(other) < 5
                    && k < v.row + (v.j >> 16)
                    && v.row < k + width
                {
                    return None;
                }
            }
        }
        self.rows += width;
        self.hits.push(Hit {
            row: k,
            letter: byte,
            j: (width << 16) | tag,
        });
        Some(())
    }

    // Splits carry only the suffix of the currently examined interval.
    // No recursion. Unrooted cycles also consume the finite search budget.
    #[inline(never)]
    fn inverse(&mut self, mut z: u32, mut width: u32, c: u8, suffix: u32) -> Option<()> {
        let mut saved = [(0u32, 0u32, 0u32); 16];
        let mut sp = 0;
        let mut h = 0;
        loop {
            if self.queries == 1024 {
                return None;
            }
            self.queries += 1;
            let g = &self.images;
            let i = g.after(z);
            let (part, dst, inside) = if i > 0 && {
                let (_, w) = g.source(i - 1);
                z - g.y(i - 1) < w
            } {
                let (x, w) = g.source(i - 1);
                let off = z - g.y(i - 1);
                (width.min(w - off), x + off, true)
            } else {
                let (next, rank) = if i == g.records.len() {
                    (g.n, g.m)
                } else {
                    (g.y(i), g.rank(i))
                };
                let left = next - z;
                (width.min(left), rank.checked_sub(left)?, false)
            };
            if part == 0 {
                return None;
            }
            if part < width {
                *saved.get_mut(sp)? = (z + part, width - part, h);
                sp += 1;
            }
            if !inside {
                let tag = if h == 0 { suffix } else { 2 + h };
                self.record(dst, part, c, tag)?;
            } else if suffix == 0 {
                z = dst;
                width = part;
                h += 1;
                continue;
            }
            if sp == 0 {
                return Some(());
            }
            sp -= 1;
            (z, width, h) = saved[sp];
        }
    }

    #[inline(never)]
    fn gather(&mut self, first: &[u32; 256], active: &[u32; 256]) -> Option<()> {
        // (left, right, translated left). Local to one byte, ordered on both
        // axes. No permanent or block-sized interval list.
        let mut scratch = [(0u32, 0u32, 0u32); 256];
        for (c, &window) in active.iter().enumerate() {
            let start = (window & 65535) as usize;
            let stop = (window >> 16) as usize;
            if start == stop {
                continue;
            }
            let f = first[c];
            let end = first.get(c + 1).copied().unwrap_or(self.images.n);
            let d = scratch.get_mut(..stop.checked_sub(start)?)?;
            let mut lo = f;
            let mut hi = end;
            if start > 0 {
                let (_, w) = self.images.source(start - 1);
                lo = lo.max(self.images.y(start - 1) + w);
            }
            if stop < self.images.records.len() {
                hi = hi.min(self.images.y(stop));
            }
            let (left, _) = self.images.source(start);
            if left < f {
                lo = self.images.y(start) + (f - left);
            }
            let (right, w) = self.images.source(stop - 1);
            if right + w > end {
                hi = self.images.y(stop - 1) + (end - right);
            }
            let c = c as u8;
            for (offset, item) in d.iter_mut().enumerate() {
                let a = start + offset;
                let (x, w) = self.images.source(a);
                let (l, r) = (f.max(x), end.min(x + w));
                *item = (l, r, self.images.y(a) + (l - x));
                let (u, v) = (l.max(lo), r.min(hi));
                if u < v {
                    self.inverse(u, v - u, c, 2)?;
                }
            }
            let (mut i, mut j, mut k) = (0, 0, 0);
            while i < d.len() && j < d.len() {
                let (x, e, y) = d[i];
                let (a, b, t) = d[j];
                let last = t + (b - a);
                let (l, r) = (x.max(t), e.min(last));
                if l < r {
                    // Preimage in j has at least two thick occurrences.
                    let p = a + (l - t);
                    let length = r - l;
                    let (u, v) = (p.max(lo), (p + length).min(hi));
                    if u < v {
                        self.inverse(u, v - u, c, 1)?;
                    }
                    let low = y + (l - x);
                    let high = low + length;
                    while k < d.len() {
                        let (xk, ek, _) = d[k];
                        if xk >= high {
                            break;
                        }
                        let (u, v) = (low.max(xk), high.min(ek));
                        if u < v {
                            self.inverse(p + (u - low), v - u, c, 0)?;
                        }
                        if ek > high {
                            break;
                        }
                        k += 1;
                    }
                }
                i += usize::from(e <= last);
                j += usize::from(last <= e);
            }
        }
        Some(())
    }
}
