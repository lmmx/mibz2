use crate::order::Segments;
use mibz2::View;

#[inline(always)]
fn word(t: &View, i: usize, d: usize, out: &mut [u8]) -> usize {
    let len = t.lens[i] as usize;
    if (1..=16).contains(&len) {
        out[d..d + 16].copy_from_slice(&t.slots[i]);
        d + len
    } else {
        let z = t.word(i);
        out[d..d + z.len()].copy_from_slice(z);
        d + z.len()
    }
}

#[inline(always)]
pub fn classify<const W: usize>(ids: &[u16], low: &mut [u8; 64]) -> u32 {
    let v: &[u16; W] = ids.try_into().unwrap();
    let mut bits = 0;
    for j in 0..W {
        low[j] = v[j] as u8;
        bits |= ((v[j] > 255) as u32) << j;
    }
    bits
}
#[inline(always)]
fn send<const W: usize>(out: &mut [u8], d: usize, low: &[u8; 64], p: usize) {
    out[d..d + W].copy_from_slice(&low[p..p + W]);
}
#[inline(never)]
pub fn write<const W: usize, const EMPTY: bool, const DENSE: bool>(
    order: &Segments,
    t: &View,
    out: &mut Vec<u8>,
) -> bool {
    out.resize(t.n + W, 0);
    let mut d = 0;
    let mut low = [0; 64];
    for a in order.get() {
        let mut groups = a.chunks_exact(W);
        for ids in groups.by_ref() {
            let mut bits = classify::<W>(ids, &mut low);
            if DENSE && bits.count_ones() >= 8 {
                for &id in ids {
                    d = word(t, id as usize, d, out)
                }
                continue;
            }
            let mut p = 0;
            while bits != 0 {
                let j = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if EMPTY || p != j {
                    send::<W>(out, d, &low, p)
                }
                d += j - p;
                d = word(t, ids[j] as usize, d, out);
                p = j + 1;
            }
            if EMPTY || p < W {
                send::<W>(out, d, &low, p)
            }
            d += W - p;
        }
        for &id in groups.remainder() {
            d = word(t, id as usize, d, out)
        }
    }
    out.truncate(d);
    d == t.n
}
#[derive(Debug)]
pub struct Counts {
    codes: usize,
    low: usize,
    longer: usize,
    high_bytes: usize,
    equal1: usize,
    spectra: [[usize; 33]; 2],
    gaps: [usize; 2],
    tails: [usize; 2],
    full: [usize; 2],
}
impl Default for Counts {
    fn default() -> Self {
        Self {
            codes: 0,
            low: 0,
            longer: 0,
            high_bytes: 0,
            equal1: 0,
            spectra: [[0; 33]; 2],
            gaps: [0; 2],
            tails: [0; 2],
            full: [0; 2],
        }
    }
}
impl Counts {
    pub fn see(&mut self, order: &Segments, t: &View) {
        for part in order.get() {
            for &id in part {
                self.codes += 1;
                let w = t.word(id as usize);
                if id < 256 {
                    self.low += 1;
                    assert_eq!(w, &[id as u8])
                } else {
                    self.longer += usize::from(w.len() > 16);
                    self.high_bytes += w.len();
                    self.equal1 += usize::from(w.len() == 1);
                }
            }
            for (k, w) in [16, 32].into_iter().enumerate() {
                let mut groups = part.chunks_exact(w);
                for g in groups.by_ref() {
                    let mut q = 0;
                    let mut p = 0;
                    for (i, &x) in g.iter().enumerate() {
                        if x > 255 {
                            q += 1;
                            self.gaps[k] += usize::from(p != i);
                            p = i + 1
                        }
                    }
                    self.gaps[k] += usize::from(p != w);
                    self.spectra[k][q] += 1;
                    self.full[k] += 1;
                }
                self.tails[k] += groups.remainder().len();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values() {
        let mut low = [0; 64];
        for i in 0..65536 {
            let codes: [u16; 16] = std::array::from_fn(|q| {
                if i >> q & 1 == 1 {
                    65535 - q as u16
                } else {
                    q as u16
                }
            });
            assert_eq!(classify::<16>(&codes, &mut low), i);
            for j in 0..16 {
                assert_eq!(low[j], codes[j] as u8)
            }
            let a: [u16; 32] =
                std::array::from_fn(|q| if q < 16 { codes[q] } else { codes[31 - q] });
            assert_eq!(classify::<32>(&a, &mut low), i | i.reverse_bits());
        }
    }
}
