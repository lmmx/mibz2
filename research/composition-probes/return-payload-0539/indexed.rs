#![forbid(unsafe_code)]

// A slots use words 1..4. B slots use only word 0. They may coincide.
use super::{FlatSlice, FLAT_MASK, FLAT_SPACE};
const SLOTS: usize = 16384;
const MASK: u32 = SLOTS as u32 - 1;
type Arena = [[u32; 4]; SLOTS];

#[derive(Copy, Clone)]
struct Tip {
    a: u32,
    bw: u32,   // B slot (low), width (high)
    prev: u32, // A low, B high
    word: u32,
}
impl Tip {
    #[inline(always)]
    fn at(v: &Arena, i: u32) -> Self {
        let a = i & MASK;
        let [_, bw, prev, word] = v[a as usize];
        Self { a, bw, prev, word }
    }
    #[inline(always)]
    fn bottom(v: &Arena, k: u32) -> Self {
        Self::at(v, v[(k & MASK) as usize][0])
    }
    #[inline(always)]
    fn w(self) -> u32 {
        self.bw >> 16
    }
    #[inline(always)]
    fn b(self) -> u32 {
        self.bw & MASK
    }
    #[inline(always)]
    fn write(self, v: &mut Arena) {
        v[self.b() as usize][0] = self.a;
        v[(self.a & MASK) as usize][1..].copy_from_slice(&[self.bw, self.prev, self.word]);
    }
}

#[inline(never)]
fn cold(t: &mut FlatSlice<'_>, x: u32, y: u32) -> u32 {
    t.put(x, y)
}

#[inline(always)]
fn join(t: &mut FlatSlice<'_>, x: u32, y: u32) -> u32 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }
    let (m, n) = ((x >> 19) as usize, (y >> 19) as usize);
    let (p, q) = ((x & FLAT_MASK) as usize, (y & FLAT_MASK) as usize);
    let at = t.stop;
    let end = at + m + n;
    if m <= 32 && n <= 32 && end <= FLAT_SPACE {
        let data = t.v.first_chunk_mut::<{ FLAT_SPACE + 32 }>().unwrap();
        let a: [u8; 32] = data[p..p + 32].try_into().unwrap();
        let b: [u8; 32] = data[q..q + 32].try_into().unwrap();
        data[at..at + 32].copy_from_slice(&a);
        data[at + m..at + m + 32].copy_from_slice(&b);
        t.stop = end;
        ((m + n) as u32) << 19 | at as u32
    } else {
        cold(t, x, y)
    }
}

#[inline(never)]
pub(super) fn meet(
    raw: &mut [u32],
    t: &mut FlatSlice<'_>,
    mut left: u32,
    mut rows: u32,
) -> Option<usize> {
    let v: &mut Arena = raw.as_chunks_mut::<4>().0.first_chunk_mut()?;
    let mut steps = 0;
    let start = v[0][2];
    let mut x = Tip::at(v, start);
    let mut y = Tip::bottom(v, start >> 16);
    // CHECK_START
    while left != 0 && !t.failed {
        let (a, b) = (x.w(), y.w());
        let w = a.min(b);
        if w.wrapping_sub(1) >= left {
            return None;
        }
        // CHECK_FRONT
        steps += 1;
        left -= w;
        if x.a == y.a {
            // CHECK_SELF
            x = Tip::at(v, x.prev);
            y = Tip::bottom(v, y.prev >> 16);
            continue;
        }
        let word = join(t, x.word, y.word);
        // Both outer neighbours always keep pointing to j and k.
        // Only the two predecessors on the inside can change.
        let product = Tip {
            a: y.a,
            bw: x.b() | (w << 16),
            word,
            prev: (if a < b { x.a } else { y.prev & 65535 })
                | (if b < a {
                    y.bw << 16
                } else {
                    x.prev & 0xffff0000
                }),
        };
        product.write(v);
        // CHECK_PRODUCT
        if a < b {
            // Y stays at B's frontier. Its new A slot lies just
            // to the left of the product. No publication there.
            y.a = x.a;
            y.bw -= w << 16;
            x = Tip::at(v, x.prev);
        } else if b < a {
            x.bw = y.b() | ((a - w) << 16);
            y = Tip::bottom(v, y.prev >> 16);
        } else {
            x = Tip::at(v, x.prev);
            y = Tip::bottom(v, y.prev >> 16);
        }
    }
    if t.failed || left != 0 {
        return None;
    }
    // CHECK_END
    // Walk terminal B from right to left. The inverse index still
    // needed by B uses only the low half, so we can put A's next
    // links into the high halves in any order.
    let mut k = y.b();
    while k != 0 {
        let z = Tip::bottom(v, k);
        let w = z.w();
        if w.wrapping_sub(1) >= rows {
            return None;
        }
        rows -= w;
        v[(z.prev & MASK) as usize][0] |= z.a << 16;
        let out = &mut v[(z.a & MASK) as usize];
        out[1] = rows;
        out[2] = w;
        k = (z.prev >> 16) & MASK;
    }
    (rows == 0).then_some(steps)
}
