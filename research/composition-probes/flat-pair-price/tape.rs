//! Nonzero zero-length handles name exactly two flat views. A second
//! nonempty join discharges a pair. Only bottom assignment caches aliases.
use super::{hill, FlatSlice, FlatSliceElim, Links, Meta, Narrow, FLAT_ESC, FLAT_MASK, FLAT_SPACE};

#[inline(always)]
fn pair(h: u32) -> bool {
    h.wrapping_sub(1) < FLAT_MASK
}

#[inline(always)]
fn put32(v: &mut [u8], from: usize, to: usize) {
    let bytes: [u8; 32] = v[from..from + 32].try_into().unwrap();
    v[to..to + 32].copy_from_slice(&bytes);
}

// BM8. All logical sources end at or before the initial append position.
// Overstores are at the free end with 32 bytes of headroom. As in the
// original loop, the last 32 may overlap a previous chunk of this copy.
#[inline(always)]
fn bm8(v: &mut [u8], from: usize, to: usize, n: usize) {
    if n <= 32 {
        put32(v, from, to);
    } else {
        let mut i = 0;
        while i + 32 <= n {
            put32(v, from + i, to + i);
            i += 32;
        }
        put32(v, from + n - 32, to + n - 32);
    }
}

#[inline(never)]
fn append<const COPY: usize, const N: usize>(t: &mut FlatSlice<'_>, words: [u32; N]) -> u32 {
    let spans = words.map(|w| t.get(w));
    let len = spans.iter().map(|&(_, n)| n).sum::<usize>();
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let p = t.stop + prefix;
    assert!(p + len <= t.limit);
    if prefix != 0 {
        t.v[t.stop..p].copy_from_slice(&(len as u32).to_le_bytes());
    }
    let mut dst = p;
    for (src, n) in spans {
        if n > 0 {
            if COPY == 32 {
                bm8(t.v, src, dst, n);
            } else {
                t.v.copy_within(src..src + n, dst);
            }
            dst += n;
        }
    }
    t.stop = dst;
    ((len.min(FLAT_ESC) as u32) << 19) | p as u32
}

#[inline(never)]
fn discharge<const COPY: usize>(t: &mut FlatSlice<'_>, meta: &Meta, x: u32, y: u32) -> u32 {
    let parts = |w: u32| {
        if pair(w) {
            meta.pairs[w as usize - 1]
        } else {
            [w, 0]
        }
    };
    let [a, b] = parts(x);
    let [c, d] = parts(y);
    append::<COPY, 4>(t, [a, b, c, d])
}

#[inline(always)]
pub(super) fn join<const CUT: usize, const COPY: usize, const DAG: bool>(
    t: &mut FlatSlice<'_>,
    meta: &mut Meta,
    x: u32,
    y: u32,
) -> u32 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }
    let (m, n) = ((x >> 19) as usize, (y >> 19) as usize);
    if CUT != 0 {
        if m == 0 || n == 0 {
            return discharge::<COPY>(t, meta, x, y);
        }
        // Even an escaped length exceeds every finite threshold.
        if m + n >= CUT {
            meta.pairs.push([x, y]);
            assert!(meta.pairs.len() < FLAT_SPACE);
            return meta.pairs.len() as u32;
        }
    }
    let p = t.stop;
    let end = p + m + n;
    if m <= COPY && n <= COPY && end <= t.limit {
        let mask = if DAG { hill::DAG_MASK } else { FLAT_MASK };
        let (a, b) = ((x & mask) as usize, (y & mask) as usize);
        // Two vector loads, then two stores. On 1.99.1 the by-value
        // zips avoid a temporary stack round trip for the second vector.
        let u = *t.v[a..].first_chunk::<COPY>().unwrap();
        let v = *t.v[b..].first_chunk::<COPY>().unwrap();
        for (dst, src) in t.v[p..p + COPY].iter_mut().zip(u) {
            *dst = src;
        }
        for (dst, src) in t.v[p + m..p + m + COPY].iter_mut().zip(v) {
            *dst = src;
        }
        t.stop = end;
        (((m + n) as u32) << 19) | (p as u32)
    } else if DAG {
        // On this population only the threshold selects the DAG. Refuse
        // a low-space case which would make a short child look flat.
        assert!(m > COPY || n > COPY);
        hill::defer(meta, t.v, x, y)
    } else {
        append::<COPY, 2>(t, [x, y])
    }
}

type Elim<'a, 'b> = FlatSliceElim<'a, 'b, Narrow>;

impl Elim<'_, '_> {
    #[inline(always)]
    pub(super) fn prev(&self, id: u32, side: usize) -> u32 {
        Narrow::prev(self.a, id, side)
    }

    #[inline(always)]
    pub(super) fn next(&self, id: u32, side: usize) -> u32 {
        Narrow::next(self.a, id, side)
    }

    #[inline(always)]
    pub(super) fn set_prev(&mut self, id: u32, side: usize, to: u32) {
        Narrow::set_prev(self.a, id, side, to);
    }

    #[inline(always)]
    pub(super) fn set_next(&mut self, id: u32, side: usize, to: u32) {
        Narrow::set_next(self.a, id, side, to);
    }

    #[inline(always)]
    fn place<const COPY: usize>(&mut self, meta: &mut Meta, id: u32, dst: u32) {
        self.set_bottom(id, dst);
        let h = self.word(id);
        if pair(h) {
            let slot = &mut meta.pairs[h as usize - 1];
            if slot[1] != 0 {
                *slot = [append::<COPY, 2>(&mut self.tape, *slot), 0];
            }
            self.set_word(id, slot[0]);
        }
    }

    // #3812's two-ended assignment loop. No extra pass, even for aliases.
    #[inline(never)]
    pub(super) fn assign_pairs<const COPY: usize>(&mut self, meta: &mut Meta, rows: u32) {
        let (mut first, mut last) = (self.next(0, 1), self.prev(0, 1));
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let (next, prev) = (self.next(first, 1), self.prev(last, 1));
            let width = self.width(first);
            hi -= self.width(last);
            self.place::<COPY>(meta, first, lo);
            self.place::<COPY>(meta, last, hi);
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.place::<COPY>(meta, first, lo);
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }
}
