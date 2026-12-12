#![forbid(unsafe_code)]
#![allow(dead_code)]
// Independent receiver for the two-step stream with ordinary framing
// checks. Compare all raw messages to the stock column construction.
mod lap;
use mibz2::Kernels;
use std::{
    cell::Cell,
    fs::File,
    io::{BufReader, Read},
};
mod perms;
use perms::*;
fn unpack(
    t: &[u8],
    n: usize,
    start: [usize; 2],
    steps: usize,
    sense: usize,
    power: usize,
    raw: &mut Vec<u8>,
) -> [usize; 4] {
    let mut counts = [0; 4];
    let mut seen = vec![false; n];
    raw.clear();
    let mut lane = start;
    for step in 0..steps {
        let x = lane[step % power];
        assert!(!seen[x]);
        seen[x] = true;
        let base = 64 * (x >> 4);
        let line = &t[base..base + 64];
        let (word, count) = localized(line, x & 15, &mut counts, x >> 4, sense);
        raw.extend_from_slice(&word[..count]);
        lane[step % power] = (item(line, x & 15) & 0x3fffffff) as usize;
        if power == 1 && step == 0 {
            assert_eq!(lane[0], start[1]);
        }
    }
    for j in 0..power {
        assert_eq!(lane[j], start[(j + steps) % power]);
    }
    assert_eq!(raw.len(), n);
    counts
}
fn main() {
    let paths: Vec<_> = std::env::args().collect();
    let sense = paths.get(4).map_or(0, |s| s.parse::<usize>().unwrap());
    assert!(sense <= 2);
    // Optional fifth argument selects a capacity-only mask and an
    // explicit power. Its wire format includes both starts either way.
    let power = paths.get(5).map_or(2, |s| s.parse::<usize>().unwrap());
    assert!((1..=2).contains(&power));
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
            let start = [load(&mut read) as usize, load(&mut read) as usize];
            let steps = load(&mut read) as usize;
            assert!(steps <= n && n <= 3 * steps);
            assert_eq!(load(&mut read), blk.crc);
            buf.resize(n.div_ceil(16) * 64, 0);
            read.read_exact(&mut buf).unwrap();
            let counts = unpack(&buf, n, start, steps, sense, power, &mut raw);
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
    if paths.len() > 5 {
        assert_eq!(modes.iter().sum::<usize>(), 71778467);
    } else {
        assert_eq!(modes.iter().sum::<usize>(), 71778529);
        assert_eq!(modes[3], 556647);
    }
    println!("{blocks} blocks {} streams {total} expanded; exact words, checks, returns, modes {modes:?}, fold {}",streams.get(),fold.wrapping_mul(4));
}
