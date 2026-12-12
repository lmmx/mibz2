#![forbid(unsafe_code)]
#![allow(dead_code)]
// Independent receiver for the same-line stream with ordinary framing
// checks. Compare all raw messages to the stock column construction.
mod lap;
use mibz2::Kernels;
use std::{
    cell::Cell,
    fs::File,
    io::{BufReader, Read},
};
fn load(r: &mut impl Read) -> u32 {
    let mut a = [0; 4];
    r.read_exact(&mut a).unwrap();
    u32::from_le_bytes(a)
}
fn item(bytes: &[u8], j: usize) -> u32 {
    u32::from_le_bytes(bytes[4 * j..4 * j + 4].try_into().unwrap())
}
// An independent unpacker. No C++ tables, marker mask, letters,
// frequency counts or rank stream are passed to the evaluator.
fn choose(n: usize, k: usize) -> usize {
    if n < k {
        return 0;
    }
    let mut y = 1;
    for d in 1..=k {
        y = y * (n - k + d) / d;
    }
    y
}
fn fact(n: usize) -> usize {
    (1..=n).product()
}
fn cuts(mut r: usize, n: usize) -> (usize, usize) {
    for i in 0..=n {
        if r <= n - i {
            return (i, i + r);
        }
        r -= n + 1 - i;
    }
    unreachable!()
}
// Ties in each length group are resolved with the low bits of
// actual target slots. No look through a target is necessary.
fn rank(line: &[u8], a: usize, b: usize) -> usize {
    let mut ord = [0u32; 16];
    for i in a..b {
        ord[i - a] = item(line, i) & 0xfffff;
    }
    let n = b - a;
    ord[..n].sort_unstable();
    let mut total = 0;
    for i in a..b {
        let j = ord[..b - i]
            .binary_search(&(item(line, i) & 0xfffff))
            .unwrap();
        total += j * fact(b - i - 1);
        ord.copy_within(j + 1..b - i, j);
    }
    total
}
#[derive(Default)]
struct Bits(Vec<u8>, usize);
impl Bits {
    fn append(&mut self, v: usize, n: usize) {
        for j in 0..n {
            self.0.push(((v >> j) & 1) as u8);
        }
    }
    fn next(&mut self, n: usize) -> usize {
        let mut v = 0;
        for j in 0..n {
            v += usize::from(self.0[self.1 + j]) << j;
        }
        self.1 += n;
        v
    }
}
fn comb(mut v: usize, n: usize, k: usize) -> [usize; 16] {
    assert!(k <= 16 && v < choose(n, k));
    let mut z = [0; 16];
    let mut i = k;
    for m in (0..n).rev() {
        if i == 0 {
            break;
        }
        let c = choose(m, i);
        if c <= v {
            i -= 1;
            z[i] = m;
            v -= c;
        }
    }
    assert_eq!((i, v), (0, 0));
    z
}
fn bytes(v: usize, n: usize) -> ([u8; 3], usize) {
    assert!(v <= 0xffffff && (1..=3).contains(&n));
    ([(v >> 16) as u8, (v >> 8) as u8, v as u8], n)
}
fn hidden(line: &[u8], h: usize, j: usize) -> ([u8; 3], usize) {
    let mut b = Bits::default();
    b.append(h, 3);
    b.append(h >> 8, 24);
    let k = if b.next(1) == 0 { 16 } else { b.next(4) };
    for i in k..16 {
        b.append(item(line, i) as usize, 30);
    }
    let t = if b.next(1) == 0 {
        2
    } else if b.next(1) == 0 {
        3
    } else {
        b.next(4) + 4
    };
    let base = choose(t + 2, 2);
    let total = choose(k - 1, t - 1) * base;
    let a = b.next((total - 1).ilog2() as usize + 1);
    let (first, second) = cuts(a % base, t);
    let mut split = comb(a / base, k - 1, t - 1);
    for s in &mut split[..t - 1] {
        *s += 1
    }
    split[t - 1] = k;
    let mut extra = 0usize;
    let mut combinations = 1usize;
    for i in (0..t).rev() {
        let begin = if i > 0 { split[i - 1] } else { 0 };
        let end = split[i];
        extra = extra * fact(end - begin) + rank(line, begin, end);
        combinations *= fact(end - begin);
    }
    b.append(extra, combinations.ilog2() as usize);
    let common = if t == 2 { 0 } else { b.next(2) };
    let high = b.next(common * 8) << ((3 - common) * 8);
    for (i, &end) in split[..t].iter().enumerate() {
        let d = 1 + usize::from(i >= first) + usize::from(i >= second);
        let word = high | b.next(d.saturating_sub(common) * 8) << ((3 - d) * 8);
        if j < end {
            return bytes(word, d);
        }
    }
    unreachable!()
}
fn message(line: &[u8], j: usize, counts: &mut [usize; 4]) -> ([u8; 3], usize) {
    let mut h = 0usize;
    for i in (0..16).rev() {
        h = (h << 2) + ((item(line, i) >> 30) as usize);
    }
    let tag = h & 255;
    if tag < 153 {
        let (a, b) = cuts(tag, 16);
        counts[0] += 1;
        return bytes(h >> 8, 1 + usize::from(j >= a) + usize::from(j >= b));
    }
    if tag >= 248 {
        counts[3] += 1;
        return hidden(line, h, j);
    }
    if let Some(q) = [153, 168, 183, 198, 213, 228, 243, 244]
        .iter()
        .position(|&x| x == tag)
    {
        counts[2] += 1;
        let v = (q << 24) + (h >> 8);
        let size = choose(26, 16);
        let group = v / size;
        let base = if group == 24 { 32 } else { group * 11 };
        let x = base + comb(v % size, 26, 16)[j] - j;
        assert!(x <= 255);
        return bytes(x << 16, 1);
    }
    counts[1] += 1;
    let k = 1 + (tag - 153) % 15;
    let mode = (tag - 153) / 15;
    assert!(mode < 6 && j < k);
    let a = (h >> 8) & 15;
    let c = (h >> 12) & 15;
    let mut z = Bits::default();
    z.append(h >> 16, 16);
    for i in k..16 {
        z.append(item(line, i) as usize, 30);
    }
    let common = mode % 3;
    let top = z.next(8 * common) << (8 * (3 - common));
    let mut last = 0;
    let mut current = top;
    for i in 0..=j {
        let d = 1 + usize::from(i >= a) + usize::from(i >= a + c);
        if d > common && (mode <= 2 || last != d || z.next(1) != 0) {
            current = top | (z.next(8 * (d - common)) << (8 * (3 - d)));
        }
        last = d;
    }
    bytes(current, last)
}
fn unpack(t: &[u8], n: usize, start: usize, raw: &mut Vec<u8>) -> [usize; 4] {
    let mut counts = [0; 4];
    let mut seen = vec![false; n];
    raw.clear();
    let mut x = start;
    while raw.len() < n {
        assert!(!seen[x]);
        seen[x] = true;
        let base = 64 * (x >> 4);
        let line = &t[base..base + 64];
        let (word, count) = message(line, x & 15, &mut counts);
        raw.extend_from_slice(&word[..count]);
        x = (item(line, x & 15) & 0x3fffffff) as usize;
    }
    assert_eq!(x, start);
    assert_eq!(raw.len(), n);
    counts
}
fn expand(raw: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let mut i = 0;
    while i < raw.len() {
        let a = raw[i];
        let mut length = 1;
        while length < 4 && raw.get(i + length) == Some(&a) {
            length += 1;
        }
        i += length;
        if length == 4 {
            length += raw[i] as usize;
            i += 1;
        }
        out.resize(out.len() + length, a);
    }
}
fn main() {
    let paths: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&paths[1]).unwrap();
    let expected = std::fs::read(&paths[2]).unwrap();
    let mut read = BufReader::new(File::open(&paths[3]).unwrap());
    let (mut buf, mut raw, mut out) = (vec![], vec![], vec![]);
    let (mut total, mut fold, mut blocks) = (0usize, 0u64, 0);
    let mut modes = [0usize; 4];
    let streams = Cell::new(0usize);
    let combined = Cell::new(0u32);
    lap::scan(
        &data,
        |blk| {
            assert_eq!(load(&mut read), blocks);
            blocks += 1;
            let n = load(&mut read) as usize;
            let start = load(&mut read) as usize;
            assert_eq!(load(&mut read), blk.crc);
            buf.resize(n.div_ceil(16) * 64, 0);
            read.read_exact(&mut buf).unwrap();
            let counts = unpack(&buf, n, start, &mut raw);
            for i in 0..4 {
                modes[i] += counts[i];
            }
            expand(&raw, &mut out);
            let crc = mibz2::crc::crc32(&out, Kernels::detect());
            assert_eq!(crc, blk.crc);
            combined.set(combined.get().rotate_left(1) ^ crc);
            assert!(out == expected[total..total + out.len()]);
            total += out.len();
            assert!(raw == lap::Lap::new(blk).bytes);
            let mut words = out.chunks_exact(8);
            for t in words.by_ref() {
                fold = fold.wrapping_add(u64::from_le_bytes(t.try_into().unwrap()));
            }
            for &a in words.remainder() {
                fold = fold.wrapping_add(a as u64);
            }
        },
        |crc| {
            assert_eq!(combined.replace(0), crc);
            streams.set(streams.get() + 1);
        },
    );
    assert_eq!(blocks, 431);
    assert_eq!(total, 209700196);
    assert_eq!(read.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(fold.wrapping_mul(4), 2207528678264994632);
    assert_eq!(modes.iter().sum::<usize>(), 71778529);
    assert_eq!(modes[3], 556647);
    println!("{blocks} blocks {} streams {total} expanded; exact words, checks, returns, modes {modes:?}, fold {}",streams.get(),fold.wrapping_mul(4));
}
