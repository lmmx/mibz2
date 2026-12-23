//! Build epoch-resolved tickets while sealing. No duplicate Band stream.
#![forbid(unsafe_code)]
use super::FlatQ16;

#[derive(Default)]
pub(in crate::open) struct Widths {
    small: [Vec<Ticket>; 3],
    pub(in crate::open) active: bool,
}

pub(in crate::open) struct Cursor {
    q: u32,
    ep: usize,
    fence: u32,
}

struct Ticket {
    slot: u32,
    dst: u32,
    hi: u32,
    len: u32,
}

impl FlatQ16 {
    #[inline(always)]
    pub(in crate::open) fn begin_tickets(&mut self, active: bool) {
        self.widths.active = active;
        if active {
            for q in &mut self.widths.small {
                q.clear();
            }
        }
    }

    #[inline(always)]
    pub(in crate::open) fn first_slot(&self, a: usize) -> Cursor {
        Cursor {
            q: self.bases[a],
            ep: 0,
            fence: if self.ep_count > 0 {
                self.ep_pos[a][0]
            } else {
                u32::MAX
            },
        }
    }

    #[inline(always)]
    pub(in crate::open) fn issue(
        &mut self,
        c: &mut Cursor,
        a: usize,
        mut dst: u32,
        len: u32,
        hi: u32,
    ) {
        let end = c.q + len;
        if end <= c.fence {
            self.widths.push(c.q, dst, hi | (c.ep as u32) << 16, len);
            c.q = end;
            return;
        }
        while c.q < end {
            // Empty and coincident boundaries advance the epoch, never the source.
            while c.q >= c.fence {
                c.ep += 1;
                c.fence = if c.ep < self.ep_count {
                    self.ep_pos[a][c.ep]
                } else {
                    u32::MAX
                };
            }
            let take = end.min(c.fence) - c.q;
            self.widths.push(c.q, dst, hi | (c.ep as u32) << 16, take);
            c.q += take;
            dst += take;
        }
    }
}

impl Widths {
    #[inline(always)]
    fn push(&mut self, slot: u32, dst: u32, hi: u32, len: u32) {
        let class = usize::from(len >= 4) + usize::from(len >= 8);
        self.small[class].push(Ticket { slot, dst, hi, len });
    }

    pub(in crate::open) fn ledger(&self) -> [usize; 4] {
        let [s, m, l] = self.small.each_ref().map(Vec::len);
        let bytes = self
            .small
            .iter()
            .map(|q| q.capacity() * size_of::<Ticket>())
            .sum();
        [s, m, l, bytes]
    }

    #[inline(always)]
    pub(super) fn wire(&self, out: &[u8], edges: &mut [u32]) {
        for t in &self.small[0] {
            let (d, s) = t.extents(out, edges);
            let n = d.len();
            fill::<1>(s, d, 0, t.hi);
            fill::<1>(s, d, n / 2, t.hi);
            fill::<1>(s, d, n - 1, t.hi);
        }
        for t in &self.small[1] {
            let (d, s) = t.extents(out, edges);
            let n = d.len();
            fill::<4>(s, d, 0, t.hi);
            fill::<4>(s, d, n - 4, t.hi);
        }
        for t in &self.small[2] {
            let (d, s) = t.extents(out, edges);
            let last = d.len() - 8;
            let mut i = 0;
            while i < last {
                fill::<8>(s, d, i, t.hi);
                i += 8;
            }
            fill::<8>(s, d, last, t.hi);
        }
    }
}

impl Ticket {
    #[inline(always)]
    fn extents<'a, 'b>(&self, out: &'a [u8], edges: &'b mut [u32]) -> (&'b mut [u32], &'a [u8]) {
        let (i, j, n) = (self.slot as usize, self.dst as usize, self.len as usize);
        (&mut edges[j..j + n], &out[2 * i..2 * (i + n)])
    }
}

// This lives inside the control's AVX2 dispatch. All accesses stay slice checked.
#[inline(always)]
fn fill<const N: usize>(s: &[u8], d: &mut [u32], i: usize, hi: u32) {
    let b = &s[2 * i..2 * (i + N)];
    let e = &mut d[i..i + N];
    for k in 0..N {
        e[k] = hi | u32::from(u16::from_le_bytes([b[2 * k], b[2 * k + 1]]));
    }
}
