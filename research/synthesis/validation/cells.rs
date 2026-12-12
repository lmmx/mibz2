#![forbid(unsafe_code)]
use super::ribbon::Ribbon;
use mibz2::Sheet;
use safe_arch::*;

#[derive(Clone, Default)]
pub struct Adjacent {
    pub n: usize,
    pub bank: Vec<u8>,
    pub ops: Vec<u32>,
}
#[derive(Clone, Default)]
pub struct Units {
    pub n: usize,
    pub bank: Vec<u8>,
    pub ops: Vec<u16>,
    pub cut: usize,
}

#[inline(always)]
fn read(v: &[u8], p: usize) -> m256i {
    let x: [u8; 32] = v[p..p + 32].try_into().unwrap();
    x.into()
}

pub trait Input {
    fn length(&self) -> usize;
    fn at(&self, j: usize) -> m256i;
}

impl Adjacent {
    pub fn new(r: &Ribbon) -> Self {
        assert_eq!(r.plan.len(), r.n.div_ceil(32));
        let mut bank = vec![0; 32];
        bank.extend_from_slice(&r.pool);
        let ops = r
            .plan
            .iter()
            .map(|&z| {
                let (p, s) = (z >> 6, z & 63);
                assert!(s < 32);
                ((p + 32 - s) << 5) | s
            })
            .collect();
        Self { n: r.n, bank, ops }
    }
}
const fn masks() -> [u8; 64] {
    let mut m = [0; 64];
    let mut i = 0;
    while i < 32 {
        m[i] = 255;
        i += 1;
    }
    m
}
static PREFIX: [u8; 64] = masks();
impl Input for Adjacent {
    fn length(&self) -> usize {
        self.n
    }
    #[inline(always)]
    fn at(&self, j: usize) -> m256i {
        let z = self.ops[j];
        let curr = (z >> 5) as usize;
        let prev = (self.ops[j.saturating_sub(1)] >> 5) as usize;
        let r = (z & 31) as usize;
        blend_varying_i8_m256i(
            read(&self.bank, curr),
            read(&self.bank, prev + 32),
            read(&PREFIX, 32 - r),
        )
    }
}

impl Units {
    // Only a frequency tally and the unordered words enter this choice.
    fn select(&mut self, c: &Sheet) -> Vec<usize> {
        let max = (1usize << 16) - c.n.div_ceil(32);
        let mut f = vec![0usize; c.lens.len()];
        for &i in &c.ids {
            f[i as usize] += 1;
        }
        let mut list: Vec<_> = f
            .iter()
            .enumerate()
            .filter_map(|(i, &u)| {
                let d = c.lookup(i).len();
                if d >= 32 && u * (d - 31) > d {
                    Some((u * (d - 31) * 1024 / d, i))
                } else {
                    None
                }
            })
            .collect();
        list.sort_unstable_by(|a, b| b.cmp(a));
        let mut pos = vec![usize::MAX; f.len()];
        for (_, i) in list {
            let x = c.lookup(i);
            if self.bank.len() + x.len() <= max {
                pos[i] = self.bank.len();
                self.bank.extend_from_slice(x);
            }
        }
        self.cut = self.bank.len();
        pos
    }
    fn fresh(&mut self, x: &[u8]) {
        let start = (self.bank.len() - self.cut) / 32;
        self.bank.extend_from_slice(x);
        let stop = (self.bank.len() - self.cut) / 32;
        for j in start..stop {
            self.ops.push((self.cut + j) as u16);
        }
    }
    pub fn new(c: &Sheet) -> Self {
        assert!(c.n <= 32 * 65536);
        let mut t = Self {
            n: c.n,
            ..Self::default()
        };
        let dict = t.select(c);
        t.ops.reserve_exact(c.n.div_ceil(32));
        for &id in &c.ids {
            let i = id as usize;
            let x = c.lookup(i);
            if dict[i] == usize::MAX {
                t.fresh(x);
                continue;
            }
            let pre = (t.bank.len() - t.cut).wrapping_neg() % 32;
            let cnt = (x.len() - pre) / 32;
            t.fresh(&x[..pre]);
            for j in 0..cnt {
                t.ops.push((dict[i] + pre + 32 * j) as u16);
            }
            t.fresh(&x[pre + 32 * cnt..]);
        }
        t.fresh(&[0; 32][..c.n.wrapping_neg() % 32]);
        assert_eq!(t.ops.len(), c.n.div_ceil(32));
        t
    }
}
impl Input for Units {
    fn length(&self) -> usize {
        self.n
    }
    #[inline(always)]
    fn at(&self, j: usize) -> m256i {
        let a = self.ops[j] as usize;
        read(&self.bank, 32 * a - 31 * self.cut.min(a))
    }
}

const fn power(n: usize) -> u64 {
    let mut x = 1u64;
    let mut i = 0;
    while i < n {
        x <<= 1;
        if x >> 32 != 0 {
            x ^= 0x104c11db7;
        }
        i += 1;
    }
    x
}
#[inline(always)]
fn reverse(x: m128i) -> m128i {
    shuffle_av_i8z_all_m128i(
        x,
        m128i::from([15u8, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]),
    )
}

#[inline(always)]
fn put(out: &mut [u8], i: usize, v: m256i) {
    let z: [u8; 32] = v.into();
    out[i..i + 32].copy_from_slice(&z);
}
#[inline(always)]
fn fold(x: m128i, y: m128i) -> m128i {
    const H: u64 = power(576);
    const L: u64 = power(512);
    let k = m128i::from([L, H]);
    mul_i64_carryless_m128i::<0x11>(x, k) ^ mul_i64_carryless_m128i::<0>(x, k) ^ reverse(y)
}
#[inline(never)]
pub fn render<S: Input, const CRC: bool>(s: &S, out: &mut Vec<u8>, base: usize) -> Option<u32> {
    let n = s.length();
    let full = n / 64;
    out.resize(base + n + 32, 0);
    let dst = &mut out[base..];
    let mut x = [m128i::default(); 4];
    if CRC && full > 0 {
        let a = s.at(0);
        let b = s.at(1);
        put(dst, 0, a);
        put(dst, 32, b);
        x[0] = reverse(cast_to_m128i_from_m256i(a)) ^ m128i::from([0u32, 0, 0, !0]);
        x[1] = reverse(extract_m128i_from_m256i::<1>(a));
        x[2] = reverse(cast_to_m128i_from_m256i(b));
        x[3] = reverse(extract_m128i_from_m256i::<1>(b));
    }
    for i in usize::from(CRC)..full {
        let a = s.at(2 * i);
        let b = s.at(2 * i + 1);
        put(dst, 64 * i, a);
        put(dst, 64 * i + 32, b);
        if CRC {
            x[0] = fold(x[0], cast_to_m128i_from_m256i(a));
            x[1] = fold(x[1], extract_m128i_from_m256i::<1>(a));
            x[2] = fold(x[2], cast_to_m128i_from_m256i(b));
            x[3] = fold(x[3], extract_m128i_from_m256i::<1>(b));
        }
    }
    for j in 2 * full..n.div_ceil(32) {
        put(dst, 32 * j, s.at(j));
    }
    out.truncate(base + n);
    if !CRC {
        return None;
    }
    let mut c = !0;
    if full > 0 {
        let mut tail = [0; 64];
        for (v, a) in x.into_iter().zip(tail.chunks_exact_mut(16)) {
            let word: [u8; 16] = reverse(v).into();
            a.copy_from_slice(&word);
        }
        c = mibz2::crc::update(0, &tail);
    }
    Some(!mibz2::crc::update(c, &out[base + 64 * full..]))
}
