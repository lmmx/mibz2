#![forbid(unsafe_code)]
use mibz2::{crc, Sheet};
use safe_arch::*;

// The high limb and a prefix of true literals. The low eight
// bytes denote a big endian polynomial. All excess bytes are zero.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[repr(C, align(16))]
pub struct Packet {
    pub literals: u64,
    pub high: u64,
}

#[inline(always)]
pub fn modulo(bytes: &[u8]) -> u32 {
    let i = bytes.len().saturating_sub(4);
    let mut stop = [0; 4];
    stop[4 - (bytes.len() - i)..].copy_from_slice(&bytes[i..]);
    crc::update(0, &bytes[..i]) ^ u32::from_be_bytes(stop)
}

pub fn header(word: &[u8], id: usize) -> u64 {
    assert!(word.len() < 16384 && id < 4096);
    let tag = (id as u32) << 20 | word.len() as u32;
    ((tag as u64) << 32) | (modulo(word) ^ crc::update(0, &tag.to_be_bytes())) as u64
}
pub fn table(s: &Sheet) -> Vec<u64> {
    (0..s.lens.len())
        .map(|i| if i < 256 { 0 } else { header(s.lookup(i), i) })
        .collect()
}

#[inline(always)]
const fn byte(mut y: u32) -> u32 {
    let mut j = 0;
    while j < 8 {
        let hi = y >> 31;
        y = (y << 1) ^ crc::POLY.wrapping_mul(hi);
        j += 1;
    }
    y
}
#[inline(always)]
const fn pull(mut y: u32) -> u32 {
    let mut j = 0;
    while j < 8 {
        let lo = y & 1;
        y = ((y ^ crc::POLY.wrapping_mul(lo)) >> 1) | (lo << 31);
        j += 1;
    }
    y
}

const fn nulls() -> [u64; 9] {
    let mut r = 0;
    let mut out = [0; 9];
    while r <= 8 {
        let x = (r as u32) << 16;
        out[r] = ((x as u64) << 32) | byte(byte(byte(byte(x)))) as u64;
        r += 1;
    }
    out
}
pub const NULL: [u64; 9] = nulls();

impl Packet {
    #[inline(always)]
    pub fn id(self) -> usize {
        (self.high >> 52) as usize
    }
    #[inline(always)]
    pub fn r(self) -> usize {
        ((self.high >> 48) & 15) as usize
    }
    #[inline(always)]
    pub fn w(self) -> usize {
        ((self.high >> 32) & 65535) as usize
    }
    #[inline(always)]
    pub fn len(self) -> usize {
        self.r() + self.w()
    }
    #[inline(always)]
    pub fn reg(self) -> m128i {
        m128i::from([self.literals, self.high])
    }
    pub fn encode(head: u64, u: &[u8]) -> Self {
        let mut v = [0u8; 8];
        v[..u.len()].copy_from_slice(u);
        Self {
            literals: u64::from_be_bytes(v),
            high: head ^ NULL[u.len()],
        }
    }
}

#[derive(Clone)]
pub struct Powers(pub Vec<m128i>);
impl Powers {
    pub fn new(n: usize) -> Self {
        let mut v = Vec::with_capacity(n + 1);
        let mut lo = 1;
        let mut hi = (0..8).fold(lo, |y, _| byte(y));
        for _ in 0..=n {
            v.push(m128i::from([lo as u64, hi as u64]));
            lo = byte(lo);
            hi = byte(hi);
        }
        Self(v)
    }
    #[inline(always)]
    pub fn shift(&self, v: m128i, l: usize) -> m128i {
        let k = self.0[l];
        mul_i64_carryless_m128i::<0>(v, k) ^ mul_i64_carryless_m128i::<17>(v, k)
    }
}

#[derive(Clone, Copy)]
pub struct Carry {
    pub v: m128i,
    pub r: usize,
}
impl Carry {
    pub fn new(seed: u32) -> Self {
        Self {
            v: m128i::from([seed, 0, 0, 0]),
            r: 4,
        }
    }
    #[inline(always)]
    pub fn put(&mut self, g: &Powers, y: Packet) {
        self.v = g.shift(self.v, y.w() + self.r) ^ y.reg();
        self.r = y.r();
    }
    pub fn finish(self) -> u32 {
        let [a, b]: [u64; 2] = self.v.into();
        let mut y = modulo(&(((b as u128) << 64) | (a as u128)).to_be_bytes());
        for _ in self.r..4 {
            y = pull(y);
        }
        for _ in 4..self.r {
            y = byte(y);
        }
        y
    }
}
#[inline(never)]
pub fn check(a: &[Packet], g: &Powers) -> u32 {
    let mut cur = Carry::new(!0);
    for &v in a {
        cur.put(g, v);
    }
    !cur.finish()
}

// Keep k independent polynomials. They do not need an extra
// stored length per instruction. Distances telescope by chunk.
#[inline(never)]
pub fn lanes<const K: usize>(a: &[Packet], g: &Powers) -> u32 {
    let mut v = [m128i::default(); K];
    v[K - 1] = Carry::new(!0).v;
    let mut last = [0usize; K];
    let mut j = 0;
    let mut x = 0;
    let mut r = 4;
    for &p in a {
        x += p.w() + r;
        let h = g.shift(v[j], x - last[j]) ^ p.reg();
        r = p.r();
        last[j] = x;
        v[j] = h;
        j = (j + 1) % K;
    }
    let mut y = m128i::default();
    for i in 0..K {
        y ^= g.shift(v[i], x - last[i]);
    }
    !Carry { v: y, r }.finish()
}

pub fn compile(s: &Sheet, h: &[u64], a: &mut Vec<Packet>) {
    let mut i = 0;
    a.clear();
    while i < s.ids.len() {
        let j = s.ids[i] as usize;
        i += usize::from(j >= 256);
        let start = i;
        let mut t = [0u8; 8];
        for c in &mut t {
            if i == s.ids.len() || s.ids[i] >= 256 {
                break;
            }
            *c = s.ids[i] as u8;
            i += 1;
        }
        a.push(Packet {
            literals: u64::from_be_bytes(t),
            high: h[j] ^ NULL[i - start],
        });
    }
}
#[inline(never)]
pub fn write(s: &Sheet, a: &[Packet], out: &mut Vec<u8>) {
    out.resize(s.n + 24, 0);
    let mut j = 0;
    for &p in a {
        let w = p.w();
        if w <= 16 {
            out[j..j + 16].copy_from_slice(&s.slots[p.id()]);
        } else {
            out[j..j + w].copy_from_slice(s.lookup(p.id()));
        }
        j += w;
        out[j..j + 8].copy_from_slice(&p.literals.to_be_bytes());
        j += p.r();
    }
    assert_eq!(j, s.n);
    out.truncate(j);
}
