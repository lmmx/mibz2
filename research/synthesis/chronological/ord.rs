#![forbid(unsafe_code)]
use super::{starts, Band, First, INLINE};
pub(super) const LEN: usize = 16256;
pub(super) const STEP: usize = 512;
const BASE: usize = 2048;

#[derive(Default)]
pub(super) struct Dictionary {
    pub slots: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    by_source: Vec<u32>,
}

impl Dictionary {
    #[inline(never)]
    pub(super) fn init(&mut self, slots: &[[u8; INLINE]], lens: &[u8]) {
        assert!(lens.len() <= BASE && lens.len() == slots.len());
        if self.lens.is_empty() {
            self.slots.resize(LEN, [0; INLINE]);
            self.lens.resize(LEN, 2);
            for i in BASE..LEN {
                self.slots[i][0] = (i >> 7) as u8;
                self.slots[i][1] = (i & 127) as u8;
            }
        }
        self.slots[..lens.len()].copy_from_slice(slots);
        self.lens[..lens.len()].copy_from_slice(lens);
    }

    #[inline(never)]
    pub(super) fn install(
        &mut self,
        bands: &[Band],
        names: &[u32],
        e: &mut [u32],
        f: &First,
        bits: u32,
    ) -> u32 {
        let mut cur = starts(f.thin);
        let bias: [u32; 256] = std::array::from_fn(|j| cur[j].wrapping_sub((j as u32) << 24));
        let resolve = |z: u32| z.wrapping_add(bias[(z >> 24) as usize]);
        let mark = resolve(names[f.mark as usize]);
        let m = e.len();
        if cfg!(chron) {
            if self.by_source.len() < m {
                self.by_source.resize(m, 0);
            }
            for (i, &b) in bands.iter().enumerate() {
                self.by_source[b.dst() as usize] = i as u32;
            }
            let mut s = 0;
            while s < m {
                let i = self.by_source[s] as usize;
                let b = bands[i];
                let lo = if i == 0 {
                    0
                } else {
                    bands[i - 1].end() as usize
                };
                let hi = b.end() as usize;
                let a = b.code();
                debug_assert_eq!(s, b.dst() as usize);
                // The ready prefix can only be longer by the
                // time its last element is installed.
                let mid = if !cfg!(idle) && (16..127).contains(&a) {
                    (cur[a as usize] as usize).clamp(lo, hi)
                } else {
                    lo
                };
                let pack = a << bits;
                let add = pack << 7;
                let lim = 128u32 << bits;
                let n = hi - lo;
                let list = &names[s..s + n];
                for (t, &z) in (lo..mid).zip(list) {
                    let k = &mut cur[(z >> 24) as usize];
                    let p = *k as usize;
                    *k += 1;
                    debug_assert_eq!(p, resolve(z) as usize);
                    let rhs = e[t];
                    let allow = rhs < lim && (mark ^ t as u32) & (STEP as u32 - 1) != 0;
                    e[p] = if allow {
                        rhs.wrapping_add(add)
                    } else {
                        pack | t as u32
                    };
                }
                for (t, &z) in (mid..hi).zip(&list[mid - lo..]) {
                    let k = &mut cur[(z >> 24) as usize];
                    let p = *k as usize;
                    *k += 1;
                    debug_assert_eq!(p, resolve(z) as usize);
                    e[p] = pack | t as u32;
                }
                s += n;
            }
        } else {
            e.fill(!0);
            let mut lo = 0;
            for &b in bands {
                let hi = b.end() as usize;
                let s = b.dst() as usize;
                let a = b.code();
                let pack = a << bits;
                let add = pack << 7;
                let list = &names[s..s + (hi - lo)];
                if !cfg!(idle) && (16..127).contains(&a) {
                    for (t, &z) in (lo..hi).zip(list) {
                        let p = resolve(z) as usize;
                        let rhs = e[t];
                        let allow = rhs < pack && (mark ^ t as u32) & (STEP as u32 - 1) != 0;
                        e[p] = if allow {
                            rhs.wrapping_add(add)
                        } else {
                            pack | t as u32
                        };
                    }
                } else {
                    for (t, &z) in (lo..hi).zip(list) {
                        e[resolve(z) as usize] = pack | t as u32;
                    }
                }
                lo = hi;
            }
        }
        #[cfg(audit)]
        {
            let count = e.iter().filter(|&&x| x >> bits >= BASE as u32).count();
            eprintln!("sub {m} {mark} {count} {}", self.by_source.capacity());
        }
        mark
    }
}
