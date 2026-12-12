//! A private stack of destination addresses, in a research archive.
#![forbid(unsafe_code)]
use super::*;
use std::arch::x86_64::*;

const SMALL: bool = cfg!(small);
const P: usize = if SMALL { 64 } else { 256 };
const PACK: usize = 65536 / P;
#[repr(align(32))]
#[derive(Clone, Copy)]
struct Block([u8; 32]);

const fn prepare() -> [Block; 1024] {
    let mut t = [Block([0; 32]); 1024];
    let mut j = 0;
    while j < 1024 {
        let x = j >> 5;
        let y = j & 31;
        let mut i = 0;
        while i < 32 {
            let mut h = if i == 0 {
                y
            } else if i <= y {
                i - 1
            } else {
                i
            };
            h = if h == 0 {
                x
            } else if h <= x {
                h - 1
            } else {
                h
            };
            t[j].0[i] = ((h & 15) | (((h ^ i) & 16) << 3)) as u8;
            i += 1;
        }
        j += 1;
    }
    t
}
static MASKS: [Block; 1024] = prepare();

#[target_feature(enable = "avx2")]
#[inline]
fn rd(p: &[u8]) -> __m256i {
    let d = |i: usize| i64::from_le_bytes(p[i..i + 8].try_into().unwrap());
    _mm256_setr_epi64x(d(0), d(8), d(16), d(24))
}
#[target_feature(enable = "avx2")]
#[inline]
fn wr(p: &mut [u8], v: __m256i) {
    p[..8].copy_from_slice(&_mm256_extract_epi64::<0>(v).to_le_bytes());
    p[8..16].copy_from_slice(&_mm256_extract_epi64::<1>(v).to_le_bytes());
    p[16..24].copy_from_slice(&_mm256_extract_epi64::<2>(v).to_le_bytes());
    p[24..32].copy_from_slice(&_mm256_extract_epi64::<3>(v).to_le_bytes());
}
#[target_feature(enable = "avx2")]
#[inline]
fn shift(x: __m256i, z: __m256i) -> __m256i {
    _mm256_or_si256(
        _mm256_shuffle_epi8(x, z),
        _mm256_shuffle_epi8(
            _mm256_permute2x128_si256::<1>(x, x),
            _mm256_xor_si256(z, _mm256_set1_epi8(-128)),
        ),
    )
}
#[inline(always)]
fn emit(v: &mut [u16], k: usize, a: u16) {
    let t = &mut v[k..k + 16];
    t.copy_from_slice(&std::array::from_fn::<_, 16, _>(|i| {
        a.wrapping_add(i as u16)
    }));
}

struct State {
    high: [u8; 256],
    low: [u8; 256],
    epoch: usize,
    p: u32,
    wide: u32,
    records: usize,
}
#[derive(Default)]
pub(crate) struct Pages {
    pub(crate) ask: bool,
    pub(crate) ready: bool,
    shelf: Vec<u16>,
    ends: Vec<u32>,
    names: Vec<u16>,
    rods: Vec<u32>,
    first: First,
    #[cfg(audit)]
    pub(crate) hot: usize,
}
impl Pages {
    fn live(&self, s: &State, i: usize) -> bool {
        if SMALL {
            s.high[i] != 0
        } else {
            s.low[i] != 0
        }
    }
    fn offset(s: &State, i: usize) -> u32 {
        if SMALL {
            1 + (u32::from(s.low[i]) & 63)
        } else {
            u32::from(s.low[i])
        }
    }
    fn page(s: &State, i: usize) -> usize {
        s.epoch + ((usize::from(s.high[i]) * 256 + usize::from(s.low[i])) / P)
    }
    fn label(s: &State, i: usize) -> u8 {
        if SMALL {
            s.low[i]
        } else {
            s.high[i]
        }
    }
    fn close(&mut self, s: &mut State, i: usize) {
        let entry = &mut self.shelf[Self::page(s, i)];
        let a = *entry as u8;
        let off = Self::offset(s, i);
        *entry |= (off as u16) << 8;
        self.first.thin[a as usize] += off;
        if SMALL {
            s.high[i] = 0;
            s.low[i] = a;
        } else {
            s.high[i] = a;
            s.low[i] = 0;
        }
    }
    fn flush(&mut self, s: &mut State) {
        for i in 0..256 {
            if self.live(s, i) {
                self.close(s, i);
            }
        }
        self.ends.push(self.first.m);
        s.epoch = self.shelf.len();
    }
    fn put(&mut self, s: &mut State, i: usize, w: u32) {
        let live = self.live(s, i);
        let full = if SMALL {
            Self::offset(s, i) + w > 64
        } else {
            s.low[i] >= 240
        };
        let addr;
        if !live || full {
            if live {
                self.close(s, i);
            }
            if self.shelf.len() == s.epoch + PACK {
                self.flush(s);
                if SMALL {
                    self.shelf.resize(s.epoch + 4, 0);
                }
            }
            addr = ((self.shelf.len() - s.epoch) * P) as u16;
            self.shelf.push(Self::label(s, i) as u16);
            s.high[i] = (addr >> 8) as u8;
            s.low[i] = (addr as u32 + w - u32::from(SMALL)) as u8;
        } else {
            addr = (u16::from(s.high[i]) << 8) + u16::from(s.low[i]) + u16::from(SMALL);
            s.low[i] += w as u8;
        }
        emit(&mut self.names, self.first.m as usize, addr);
        self.first.m += w;
    }
    fn strip(&mut self, s: &mut State, i: usize, w: u32) {
        let (a, h) = if self.live(s, i) {
            (self.shelf[Self::page(s, i)] as u8, Self::offset(s, i))
        } else {
            (Self::label(s, i), 0)
        };
        let f = &mut self.first;
        let j = a as usize;
        self.rods.extend_from_slice(&[
            f.m + s.wide,
            f.thin[j] + h + f.thick_rows[j],
            w << 8 | u32::from(a),
        ]);
        f.thick_rows[j] += w;
        f.thick[j] += 1;
        s.wide += w;
    }
    #[inline]
    fn event(&mut self, s: &mut State, i: usize, w: u64) -> Option<()> {
        if w <= 16 {
            self.put(s, i, w as u32);
            return Some(());
        }
        if w > 900000 || s.wide > 900000 {
            return None;
        }
        let w = w as u32;
        s.records += ((w - 1) / 127) as usize;
        let x = self.first.m + s.wide;
        let p = s.p;
        if p.wrapping_sub(x) >= w {
            self.strip(s, i, w);
            if x < p {
                self.first.mark = p - s.wide;
            }
        } else {
            if x < p {
                self.strip(s, i, p - x);
            }
            self.first.mark = self.first.m;
            self.put(s, i, 1);
            if p + 1 < x + w {
                self.strip(s, i, x + w - 1 - p);
            }
        }
        Some(())
    }
    #[inline]
    fn solo(&mut self, s: &mut State, r: usize, w: u64) -> Option<()> {
        if r >= 256 {
            return None;
        }
        let hi = s.high[r];
        let lo = s.low[r];
        s.high.copy_within(..r, 1);
        s.low.copy_within(..r, 1);
        s.high[0] = hi;
        s.low[0] = lo;
        self.event(s, 0, w)
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self, n: usize) {
        self.names.resize(n.max(self.names.len() * 2).max(32768), 0);
    }
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    pub(crate) fn acquire(
        &mut self,
        b: &crate::block::Symbols,
        syms: &[u16],
        lit: &[u64],
        one: &[u64],
        end: usize,
    ) -> Option<usize> {
        if !(2048..=900_000).contains(&end) || b.max_len > 900000 {
            return None;
        }
        let mut s = State {
            high: b.seq_to_unseq,
            low: [0; 256],
            epoch: 0,
            p: b.orig_ptr,
            wide: 0,
            records: 0,
        };
        if SMALL {
            std::mem::swap(&mut s.high, &mut s.low);
        }
        self.shelf.clear();
        self.rods.clear();
        self.ends.clear();
        self.first = First::default();
        self.first.mark = s.p;
        if SMALL {
            self.shelf.resize(4, 0);
        }
        if self.names.len() < 2048 {
            self.grow(2048);
        }
        #[cfg(audit)]
        {
            self.hot = 0;
        }
        let start = lit[0].trailing_zeros();
        if start > 21 {
            return None;
        }
        if start > 0 {
            let w = _bzhi_u64(one[0], start + 1) - 1;
            self.event(&mut s, 0, w)?;
            self.first.runs += 1;
        }
        let last = end >> 6;
        for wi in 0..=last {
            let mut z = lit[wi];
            if z == 0 {
                if wi == last {
                    break;
                }
                return None;
            }
            if self.first.m + s.wide > 900_000 {
                return None;
            }
            let space = self.first.m as usize + 1040;
            if self.names.len() < space {
                self.grow(space);
            }
            self.first.runs += z.count_ones() as usize;
            let base = wi * 64;
            let after = one[wi] >> 1;
            let chunk = &syms[base..(base + 64).min(syms.len())];
            // Two consecutive positive ranks select distinct cursors.
            while z != 0 {
                let mut lo = rd(&s.low);
                let mut hi = rd(&s.high);
                let mut m = self.first.m as usize;
                loop {
                    let rest = z & (z - 1);
                    let rest2 = rest & rest.wrapping_sub(1);
                    if rest2 == 0 {
                        break;
                    }
                    let i = z.trailing_zeros();
                    let j = rest.trailing_zeros();
                    let k = rest2.trailing_zeros();
                    let x = (chunk[i as usize] - 1) as usize;
                    let y = (chunk[j as usize] - 1) as usize;
                    if (x | y) >= 32 {
                        break;
                    }
                    let selector = rd(&MASKS[(x << 5) | y].0);
                    hi = shift(hi, selector);
                    lo = shift(lo, selector);
                    let w = _bzhi_u64(after, j) >> i;
                    let u = _bzhi_u64(after, k) >> j;
                    z = rest2;
                    let words = _mm256_extract_epi32::<0>(_mm256_unpacklo_epi8(lo, hi)) as u32;
                    let v = _mm256_extract_epi16::<0>(lo) as u32;
                    let full = if SMALL {
                        words >> 24 == 0
                            || words & 0xff00 == 0
                            || u + (v & 63) as u64 >= 64
                            || w + ((v >> 8) & 63) as u64 >= 64
                    } else {
                        (v & 255).wrapping_sub(1) >= 239 || (v >> 8).wrapping_sub(1) >= 239
                    };
                    if w > 16 || u > 16 || full {
                        wr(&mut s.low, lo);
                        wr(&mut s.high, hi);
                        self.first.m = m as u32;
                        self.event(&mut s, 1, w)?;
                        self.event(&mut s, 0, u)?;
                        lo = rd(&s.low);
                        hi = rd(&s.high);
                        m = self.first.m as usize;
                        continue;
                    }
                    let inc = _mm256_zextsi128_si256(_mm_cvtsi32_si128(((w << 8) | u) as i32));
                    lo = _mm256_add_epi8(lo, inc);
                    emit(
                        &mut self.names,
                        m,
                        ((words >> 16) as u16).wrapping_add(u16::from(SMALL)),
                    );
                    emit(
                        &mut self.names,
                        m + w as usize,
                        (words as u16).wrapping_add(u16::from(SMALL)),
                    );
                    m += (w + u) as usize;
                    #[cfg(audit)]
                    {
                        self.hot += 2;
                    }
                }
                wr(&mut s.low, lo);
                wr(&mut s.high, hi);
                self.first.m = m as u32;
                let i = z.trailing_zeros();
                z &= z - 1;
                let w = if z != 0 {
                    _bzhi_u64(after, z.trailing_zeros()) >> i
                } else {
                    let q = i as usize + base;
                    let q2 = if wi == last {
                        end
                    } else {
                        end.min(base + 64 + lit[wi + 1].trailing_zeros() as usize)
                    };
                    if q2 - q > 22 {
                        return None;
                    }
                    let a = if i == 63 {
                        one[wi + 1]
                    } else {
                        (after >> i) | (one[wi + 1] << (63 - i))
                    };
                    _bzhi_u64(a, (q2 - q) as u32)
                };
                self.solo(&mut s, (chunk[i as usize] - 1) as usize, w)?;
            }
        }
        self.flush(&mut s);
        let n = (self.first.m + s.wide) as usize;
        if n > b.max_len || n < 65536 || s.p as usize >= n || self.first.m < 96 {
            return None;
        }
        let cap = OpenCells::cap(s.records + self.first.runs, n, s.p)?;
        if self.first.m > cap.m || self.rods.len() / 3 > cap.strips {
            return None;
        }
        self.ready = true;
        Some(n)
    }
}
