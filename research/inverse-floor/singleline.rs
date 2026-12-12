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
// Independent bit-addressing of the high ten bits of one or
// more pointer words.
fn high(line: &[u8], base: usize, at: usize, width: usize) -> u32 {
    let mut out = 0;
    for i in 0..width {
        let w = item(line, base + (at + i) / 10);
        out |= ((w >> (22 + (at + i) % 10)) & 1) << i;
    }
    out
}
fn spell(line: &[u8], j: usize, word: u32, n: usize) -> [u8; 3] {
    let mode = item(line, 0) >> 30;
    let low8 = |p| (item(line, p) >> 22) & 255;
    match mode {
        0 | 1 => {
            let mut a = low8(2) * 65536 + low8(1) * 256 + low8(0);
            if mode == 1 && j != 0 {
                a += high(line, 3, (j - 1) * 8, 8);
            }
            [(a >> 16) as u8, (a >> 8) as u8, a as u8]
        }
        2 => {
            let x = (word >> 22) as u8;
            if n == 1 {
                [x, 0, 0]
            } else {
                [x, line[40 + 2 * j], line[41 + 2 * j]]
            }
        }
        3 => {
            let mut id = 0;
            let mask = low8(0) + 256 * low8(1);
            for at in 0..j {
                id += ((mask >> at) & 1) as usize;
            }
            assert!(id < 5);
            let a = high(line, 2, 24 * id, 24);
            [(a >> 16) as u8, (a >> 8) as u8, a as u8]
        }
        _ => unreachable!(),
    }
}
fn unpack(t: &[u8], n: usize, start: usize, raw: &mut Vec<u8>) -> [usize; 4] {
    let mut count = [0; 4];
    raw.clear();
    let mut cursor = start;
    let mut seen = vec![false; n];
    while raw.len() < n {
        assert!(!seen[cursor]);
        seen[cursor] = true;
        let at = 64 * (cursor / 16);
        let line = &t[at..at + 64];
        count[(item(line, 0) >> 30) as usize] += 1;
        let j = cursor % 16;
        let record = item(line, j);
        let length = 1 + ((record >> 20) & 3) as usize;
        assert!(length <= 3);
        raw.extend_from_slice(&spell(line, j, record, length)[..length]);
        cursor = (record & 0xfffff) as usize;
    }
    assert_eq!(cursor, start);
    assert_eq!(raw.len(), n);
    count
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
    assert_eq!(modes, [65759675, 5551256, 249331, 190952]);
    println!("{blocks} blocks {} streams {total} expanded; exact words, checks, returns, modes {modes:?}, fold {}",streams.get(),fold.wrapping_mul(4));
}
