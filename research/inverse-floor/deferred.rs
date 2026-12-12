use crate::order::Segments;
use mibz2::View;
const MASK: u64 = (1 << 20) - 1;

#[inline(always)]
fn u64at(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().unwrap())
}
#[inline(always)]
fn get(slot: u64) -> (usize, usize) {
    (slot as u32 as usize, (slot >> 32) as usize)
}
fn lens(t: &View, x: &mut Vec<u32>) {
    x.clear();
    x.extend(t.lens.iter().zip(t.slots).map(|(&n, w)| {
        if n == 255 {
            let (a, b) = get(u64at(w));
            assert!(b <= MASK as usize && a < b);
            (b - a) as u32
        } else {
            n as u32
        }
    }));
    assert!(t.n <= MASK as usize);
}
#[derive(Default)]
pub struct Slots {
    sizes: Vec<u32>,
}
impl Slots {
    pub fn prepare(&mut self, t: &View) {
        lens(t, &mut self.sizes)
    }
    fn place<const STYLE: usize, const SIZE: usize>(
        &self,
        t: &View,
        out: &mut [u8],
        ids: &[u16],
        mut d: usize,
    ) -> usize {
        let mut loc = [0u32; SIZE];
        let mut log = [0u64; SIZE];
        let mut pending = 0;
        let mut head = 0;
        for &id in ids {
            let i = id as usize;
            let n = self.sizes[i] as usize;
            let long = n > 16;
            let word = &t.slots[i];
            if STYLE == 4 && long {
                let (l, h) = get(u64at(word));
                out[d..d + n].copy_from_slice(&t.spelling[l..h]);
                d += n;
                continue;
            }
            if STYLE == 2 {
                out[d..d + 8].copy_from_slice(&word[..8]);
                let data = if long { head } else { u64at(&word[8..]) };
                out[d + 8..d + 16].copy_from_slice(&data.to_le_bytes());
                head = if long { d as u64 + 1 } else { head };
            } else {
                out[d..d + 16].copy_from_slice(word);
                if STYLE == 0 {
                    loc[pending] = d as u32;
                } else if STYLE == 1 {
                    log[pending] = ((d as u64) << 16) | id as u64;
                } else if STYLE == 3 {
                    let v = u64at(word);
                    log[pending] = ((d as u64) << 40) | ((v >> 32) << 20) | (v & MASK);
                }
                if STYLE != 4 {
                    pending += long as usize
                }
            }
            d += n;
        }
        if STYLE == 2 {
            while head > 0 {
                let at = head as usize - 1;
                head = u64at(&out[at + 8..]);
                let (l, h) = get(u64at(&out[at..]));
                out[at..at + (h - l)].copy_from_slice(&t.spelling[l..h]);
            }
        } else {
            for i in 0..pending {
                let (at, l, h) = match STYLE {
                    0 => {
                        let q = loc[i] as usize;
                        let (l, h) = get(u64at(&out[q..]));
                        (q, l, h)
                    }
                    1 => {
                        let v = log[i];
                        let (l, h) = get(u64at(&t.slots[v as u16 as usize]));
                        ((v >> 16) as usize, l, h)
                    }
                    3 => {
                        let v = log[i];
                        (
                            (v >> 40) as usize,
                            (v & MASK) as usize,
                            ((v >> 20) & MASK) as usize,
                        )
                    }
                    _ => unreachable!(),
                };
                out[at..at + (h - l)].copy_from_slice(&t.spelling[l..h]);
            }
        }
        d
    }
    #[inline(never)]
    pub fn write<const STYLE: usize, const SIZE: usize>(
        &self,
        order: &Segments,
        t: &View,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(t.n + 16, 0);
        let mut d = 0;
        for a in order.get() {
            for block in a.chunks(SIZE) {
                d = self.place::<STYLE, SIZE>(t, out, block, d);
            }
        }
        out.truncate(d);
        d == t.n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        let mut lens = vec![];
        let mut slots = vec![];
        let mut spelling = vec![];
        for i in 0..=258 {
            let n = i + 1;
            let mut slot = [0u8; 16];
            let w: Vec<_> = (0..n).map(|x| (i * 7 + x * 59) as u8).collect();
            if n > 16 {
                let at = spelling.len();
                spelling.extend_from_slice(&w);
                slot[0..4].copy_from_slice(&(at as u32).to_le_bytes());
                slot[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
                lens.push(255);
            } else {
                slot[..n].copy_from_slice(&w);
                lens.push(n as u8);
            }
            slots.push(slot);
        }
        let t = View {
            edges: &[],
            extra: &[],
            slots: &slots,
            lens: &lens,
            spelling: &spelling,
            before: None,
            mark: 0,
            n: 400000,
            bits: 1,
        };
        let mut op = Slots::default();
        op.prepare(&t);
        let mut want = vec![];
        let mut v = vec![77; t.n + 16];
        for n in 1..=512usize {
            let mut ids: Vec<_> = (0..n)
                .map(|j| match (j * n) % 11 {
                    0 | 3 | 4 => ((n * 7 + j) % 259) as u16,
                    1 => 16,
                    _ => ((j + n) % 16) as u16,
                })
                .collect();
            if n % 23 == 0 {
                ids.fill(16)
            }
            if n % 19 == 0 {
                ids.fill(15)
            }
            want.clear();
            want.extend([1, 2, 3]);
            v[..3].copy_from_slice(&want);
            for &x in &ids {
                want.extend_from_slice(t.word(x as usize))
            }
            for mode in 0..5 {
                v[3..want.len() + 16].fill(77);
                let f = match mode {
                    0 => Slots::place::<0, 512>,
                    1 => Slots::place::<1, 512>,
                    2 => Slots::place::<2, 512>,
                    3 => Slots::place::<3, 512>,
                    _ => Slots::place::<4, 512>,
                };
                let end = f(&op, &t, &mut v, &ids, 3);
                assert_eq!(end, want.len());
                assert_eq!(v[..end], want);
            }
        }
    }
}
