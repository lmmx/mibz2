//! Direct, output-fed decoder for the fixed binary switch grammar in switch.md.
//! No general bzip2 support. Refuse unsupported shapes before using any hints.
#![forbid(unsafe_code)]
use std::{io::Read, path::Path};
struct Bits<'a> {
    v: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, k: usize) -> Option<u64> {
        let mut x = 0;
        for _ in 0..k {
            let i = self.at;
            x = (x << 1) | u64::from((self.v.get(i / 8)? >> (7 - i % 8)) & 1);
            self.at += 1;
        }
        Some(x)
    }
    fn expect(&mut self, k: usize, x: u64) -> Option<()> {
        (self.take(k)? == x).then_some(())
    }
}
fn window(bytes: &[u8], i: usize) -> u64 {
    u64::from_be_bytes(bytes[8 * i..8 * i + 8].try_into().unwrap())
}
struct Source<'a> {
    bytes: &'a [u8],
    start: usize,
    first: usize,
    mask: u64,
    parity: Vec<u64>,
}
impl Source<'_> {
    #[inline(always)]
    fn feedback(&self, i: usize) -> usize {
        let bit = self.start + 4 * i;
        let j = bit / 64;
        let local = j - self.first;
        let p = self.parity[local / 64] >> (local % 64);
        let mask = self.mask & (u64::MAX << (63 - bit % 64));
        ((window(self.bytes, j) & mask).count_ones() as usize ^ p as usize ^ i) & 1
    }
}
fn source<'a>(bits: &mut Bits<'a>, n: usize) -> Option<Source<'a>> {
    let start = bits.at;
    let end = start + 2 * n;
    if bits.v.len() * 8 < end + 82 {
        return None;
    }
    let first = start / 64;
    let last = (end - 1) / 64;
    let mask = 0x8888_8888_8888_8888u64 >> (start % 4);
    // Fixed bits 0010, rotated to the physical BE64 boundary.
    let ones = 0x2222_2222_2222_2222u64.rotate_right((start % 4) as u32);
    let mut parity = vec![0; (last + 1 - first).div_ceil(64)];
    let before = !(u64::MAX >> (start % 64));
    let mut prev = (window(bits.v, first) & mask & before).count_ones() as u64 & 1;
    for j in first..=last {
        let mut used = u64::MAX;
        if j == first {
            used &= !before
        }
        if j == last && end % 64 != 0 {
            used &= u64::MAX << (64 - end % 64)
        }
        let v = window(bits.v, j);
        if (v ^ ones) & used & !mask != 0 {
            return None;
        }
        let local = j - first;
        parity[local / 64] |= prev << (local % 64);
        prev ^= (v & mask).count_ones() as u64 & 1;
    }
    bits.at = end;
    Some(Source {
        bytes: bits.v,
        start,
        first,
        mask,
        parity,
    })
}
const fn table() -> [u32; 256] {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = (i as u32) << 24;
        let mut j = 0;
        while j < 8 {
            v = (v << 1) ^ if v >> 31 == 1 { 0x04c11db7 } else { 0 };
            j += 1;
        }
        t[i] = v;
        i += 1;
    }
    t
}
static T: [u32; 256] = table();
struct Writer {
    data: Vec<u8>,
    prev: u8,
    run: u8,
    crc: u32,
}
impl Writer {
    #[inline(always)]
    fn offer(&mut self, value: u8) {
        if self.run == 4 {
            self.run = 0;
            if value == 0 {
                return;
            }
        } else {
            self.run = if self.prev == value { self.run + 1 } else { 1 };
            self.prev = value;
        }
        self.data.push(self.prev);
        self.crc = (self.crc << 8) ^ T[((self.crc >> 24) as u8 ^ self.prev) as usize];
    }
}
fn decode(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    if !(36..=140_000).contains(&bytes.len()) {
        return None;
    }
    let mut b = Bits { v: bytes, at: 0 };
    b.expect(32, 0x425a6839)?;
    b.expect(48, 0x314159265359)?;
    let check = b.take(32)?;
    b.expect(1, 0)?;
    let p = b.take(24)? as usize;
    b.expect(16, 0x8000)?;
    b.expect(16, 0xc000)?;
    b.expect(3, 2)?;
    let selectors = b.take(15)? as usize;
    for _ in 0..selectors {
        b.expect(1, 0)?
    }
    for _ in 0..2 {
        b.expect(5, 2)?;
        b.expect(4, 0)?
    }
    let k = (3..=19).find(|&k| {
        let n = 1usize << k;
        selectors == (n + 1).div_ceil(50) && (b.at + 2 * n + 82).div_ceil(8) == bytes.len()
    })?;
    let n = 1 << k;
    if p >= n {
        return None;
    }
    let source = source(&mut b, n)?;
    b.expect(2, 3)?;
    b.expect(48, 0x177245385090)?;
    b.expect(32, check)?;
    b.expect(bytes.len() * 8 - b.at, 0)?;
    let mut w = Writer {
        data: Vec::with_capacity(n),
        prev: 2,
        run: 0,
        crc: u32::MAX,
    };
    let mut x = p;
    for r in (0..k).rev() {
        w.offer(((p >> r) & 1) as u8)
    }
    for _ in k..n {
        let i = x & (n / 2 - 1);
        let bit = (x >> (k - 1)) ^ source.feedback(i);
        x = 2 * i + bit;
        w.offer(bit as u8);
    }
    if w.run == 4 || u64::from(!w.crc) != check {
        return None;
    }
    Some((w.data, 8 * source.parity.len()))
}
fn main() {
    for arg in std::env::args().skip(1) {
        let path = Path::new(&arg);
        let bytes = std::fs::read(path).unwrap();
        let reference = std::fs::read(path.with_extension("out")).unwrap();
        let mut other = Vec::new();
        mibz2::BzReader::new(&bytes[..])
            .read_to_end(&mut other)
            .unwrap();
        assert!(reference == other);
        let (out, index) = decode(&bytes).expect("valid shape");
        assert!(out == reference);
        let mut bad = bytes.clone();
        bad[10] ^= 1;
        assert!(decode(&bad).is_none());
        assert!(decode(&bytes[..bytes.len() - 1]).is_none());
        let mut b = Bits {
            v: &bytes,
            at: 32 + 48 + 32 + 1 + 24 + 32 + 3,
        };
        let nsel = b.take(15).unwrap() as usize;
        let start = b.at + nsel + 18;
        let mut shifted = bytes.clone();
        let a = start + 1;
        shifted[a / 8] ^= 128 >> (a % 8);
        assert!(decode(&shifted).is_none());
        println!(
            "{} {} {} {} PASS",
            path.file_name().unwrap().to_str().unwrap(),
            bytes.len(),
            out.len(),
            index
        );
    }
}
