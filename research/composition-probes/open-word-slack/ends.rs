//! Research-only, compiled inside a disposable archive.
#![forbid(unsafe_code)]

use super::{FlatSlice, FlatSliceElim, Links, FLAT_MASK};
use crate::study::ARM;

const TAG: u32 = 1 << 31;
const ROOM: usize = 16;

#[derive(Default)]
struct Count {
    joins: usize,
    cold: usize,
    extended: usize,
    prefix: usize,
    fresh: usize,
    logical: usize,
    vectors: usize,
    spared: usize,
    used: usize,
    saved: usize,
    hot: usize,
    aliases: usize,
    closed: usize,
    refused: usize,
}

#[inline(always)]
fn vector_bytes(n: usize) -> usize {
    if n <= 32 {
        32
    } else {
        32 * (n / 32 + 1)
    }
}

// One permission per allocation. A proper split never consumes the
// winner's permission. Only consumed operands can donate. A zero-word
// join drops permission on the result, preserving the original if live.
#[inline(always)]
fn join<const R: usize, const AUDIT: bool>(
    t: &mut FlatSlice<'_>,
    x: u32,
    y: u32,
    aw: u32,
    bw: u32,
    c: &mut Count,
) -> u32 {
    if x == 0 || y == 0 {
        if AUDIT && (x | y) & TAG != 0 {
            c.aliases += 1;
        }
        return (x | y) & !TAG;
    }
    let m = (x >> 19) as usize;
    let n = (y >> 19) as usize;
    let end = t.stop + m + n;
    if AUDIT {
        c.joins += 1;
    }
    if m <= 32 && n <= 32 && end <= t.limit {
        if AUDIT {
            c.hot += 1;
            c.logical += m + n;
            c.vectors += 64;
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let p = t.stop;
        let left: [u8; 32] = t.v[a..a + 32].try_into().unwrap();
        let right: [u8; 32] = t.v[b..b + 32].try_into().unwrap();
        t.v[p..p + 32].copy_from_slice(&left);
        t.v[p + m..p + m + 32].copy_from_slice(&right);
        t.stop = end;
        ((m + n) as u32) << 19 | p as u32
    } else {
        cold::<R, AUDIT>(t, x, y, aw, bw, c)
    }
}

#[cold]
#[inline(never)]
fn cold<const R: usize, const AUDIT: bool>(
    t: &mut FlatSlice<'_>,
    x: u32,
    y: u32,
    aw: u32,
    bw: u32,
    c: &mut Count,
) -> u32 {
    let (a, m) = t.get(x & !TAG);
    let (b, n) = t.get(y & !TAG);
    if m + n > 4095 {
        if AUDIT {
            c.refused = m + n;
            c.joins -= 1;
        }
        return t.fail();
    }
    let len = ((m + n) as u32) << 19;
    if AUDIT {
        c.cold += 1;
        c.logical += m + n;
        c.vectors += vector_bytes(m) + vector_bytes(n);
    }
    if R > 0 && x & TAG != 0 && aw <= bw && n <= R {
        let room = t.v[a + m] as usize;
        if room >= n {
            t.v.copy_within(b..b + n, a + m);
            t.v[a + m + n] = (room - n) as u8;
            if AUDIT {
                c.extended += 1;
                c.spared += m;
                c.used += n;
                c.saved += vector_bytes(m);
            }
            return TAG | len | a as u32;
        }
    }
    if R > 0 && y & TAG != 0 && bw <= aw && m <= R {
        let room = t.v[b - 1] as usize;
        if room >= m {
            t.v.copy_within(a..a + m, b - m);
            t.v[b - m - 1] = (room - m) as u8;
            if AUDIT {
                c.extended += 1;
                c.prefix += 1;
                c.spared += n;
                c.used += m;
                c.saved += vector_bytes(n);
            }
            return TAG | len | (b - m) as u32;
        }
    }
    let pad = if R > 0 { R + 1 } else { 0 };
    let p = t.stop + pad;
    let end = p + m + n;
    if end + pad > t.limit {
        if AUDIT {
            c.refused = end + pad;
            c.joins -= 1;
            c.cold -= 1;
            c.logical -= m + n;
            c.vectors -= vector_bytes(m) + vector_bytes(n);
        }
        return t.fail();
    }
    t.v.copy_within(a..a + m, p);
    t.v.copy_within(b..b + n, p + m);
    t.stop = end + pad;
    if AUDIT {
        c.fresh += 1;
    }
    if R > 0 {
        t.v[p - 1] = R as u8;
        t.v[end] = R as u8;
        TAG | len | p as u32
    } else {
        len | p as u32
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L> {
    #[inline(never)]
    fn checked<const R: usize, const AUDIT: bool>(
        &mut self,
        remaining: &mut u32,
        steps: &mut usize,
        c: &mut Count,
    ) {
        include!("splice.in");
    }

    pub(super) fn study(&mut self, remaining: &mut u32, steps: &mut usize) {
        let mut c = Count::default();
        match ARM.get() {
            1 => self.checked::<0, false>(remaining, steps, &mut c),
            2 => self.checked::<ROOM, false>(remaining, steps, &mut c),
            4 => {
                self.tape.limit = self.tape.limit.min(4096);
                self.checked::<ROOM, false>(remaining, steps, &mut c);
            }
            3 => {
                let mut nodes = self.a.to_vec();
                let mut tape = self.tape.v.to_vec();
                let mut reference = FlatSliceElim::<L> {
                    a: &mut nodes,
                    tape: FlatSlice::create(&mut tape).unwrap(),
                    nodes: self.nodes,
                    avx2: true,
                    _links: std::marker::PhantomData,
                };
                let (mut left, mut taken) = (*remaining, *steps);
                reference.eliminate_plain(&mut left, &mut taken);
                self.checked::<ROOM, true>(remaining, steps, &mut c);
                assert!(!reference.tape.failed);
                if self.tape.failed {
                    assert!(c.refused > 0);
                    println!(
                        "retry {} {} {} {} {} {}",
                        c.refused, *steps, c.joins, c.cold, c.logical, c.vectors
                    );
                } else {
                    assert_eq!((left, taken), (*remaining, *steps));

                    assert_eq!(reference.tape.stop, 256 + c.logical);
                    assert_eq!(c.joins, c.hot + c.cold);
                    assert_eq!(c.cold, c.extended + c.fresh);
                    for side in 0..2 {
                        let mut i = 0;
                        loop {
                            let id = L::next(self.a, i, side);
                            assert_eq!(id, L::next(reference.a, i, side));
                            if id == 0 {
                                break;
                            }
                            assert_eq!(self.width(id), reference.width(id));
                            let (a, m) = self.tape.get(self.word(id) & !TAG);
                            let (b, n) = reference.tape.get(reference.word(id));
                            assert_eq!(self.tape.bytes(a, m), reference.tape.bytes(b, n));
                            i = id;
                        }
                    }
                }
                assert_eq!(
                    self.tape.stop,
                    256 + c.logical - c.spared - c.used + 2 * (ROOM + 1) * c.fresh
                );
                println!(
                    "counts {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                    *steps,
                    self.nodes,
                    c.closed,
                    c.joins,
                    c.cold,
                    c.extended,
                    c.prefix,
                    c.fresh,
                    c.logical,
                    c.vectors,
                    c.spared,
                    c.used,
                    c.saved,
                    c.aliases,
                    reference.tape.stop,
                    self.tape.stop,
                    self.tape.limit
                );
            }
            _ => self.eliminate_plain(remaining, steps),
        }
    }
}
