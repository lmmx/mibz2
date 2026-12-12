#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
mod perms;
use mibz2::Kernels;
use perms::{expand, item, load};
use std::{
    cell::Cell,
    fs::File,
    io::{BufReader, Read},
};

fn receive(read: &mut impl Read, power: usize, i: u32, crc: u32, order: &mut Vec<u32>) -> Vec<u8> {
    assert_eq!(load(read), i);
    let n = load(read) as usize;
    let k = load(read) as usize;
    assert!(k <= n && n <= 3 * k);
    let start = [load(read), load(read)];
    let pages = load(read) as usize;
    assert_eq!(load(read), crc);
    let mut table = vec![0u8; 64 * pages];
    read.read_exact(&mut table).unwrap();
    let mut current = start;
    let mut path = Vec::with_capacity(n);
    let mut used = vec![0u8; 16 * pages];
    for j in 0..k {
        let q = &mut current[j % power];
        if power == 1 {
            order.push(*q);
        } else {
            assert_eq!(*q, order[j]);
        }
        if j < 2 {
            assert_eq!(*q, start[j]);
        }
        let pos = (*q & 0x3fffffff) as usize;
        let head = 16 * (pos / 16) + (*q >> 30) as usize;
        assert!(head < pos && used[head] != 1 && used[pos] == 0);
        used[head] = 2;
        used[pos] = 1;
        let w = item(&table, head).to_le_bytes();
        assert!((1..=3).contains(&w[3]));
        path.extend_from_slice(&w[..usize::from(w[3])]);
        *q = item(&table, pos);
    }
    for j in 0..power {
        assert_eq!(current[j], start[(j + k) % power]);
    }
    for page in used.chunks_exact(16) {
        assert!(page[0] == 2 && page[15] == 1);
        let heads = page.iter().take_while(|&&z| z == 2).count();
        let body = page.iter().rev().take_while(|&&z| z == 1).count();
        assert!(heads <= 4 && page[heads..16 - body].iter().all(|&z| z == 0));
    }
    assert_eq!(path.len(), n);
    path
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let data = std::fs::read(&args[1]).unwrap();
    let truth = std::fs::read(&args[2]).unwrap();
    let mut f = [
        BufReader::new(File::open(&args[3]).unwrap()),
        BufReader::new(File::open(&args[4]).unwrap()),
    ];
    let (mut blocks, mut total, mut fold, mut steps) = (0, 0usize, 0u64, 0usize);
    let streams = Cell::new(0usize);
    let combined = Cell::new(0u32);
    let mut out = vec![];
    let mut order = vec![];
    lap::scan(
        &data,
        |blk| {
            order.clear();
            let v = receive(&mut f[0], 1, blocks, blk.crc, &mut order);
            let w = receive(&mut f[1], 2, blocks, blk.crc, &mut order);
            assert!(w == v && v == lap::Lap::new(blk).bytes);
            expand(&v, &mut out);
            let crc = mibz2::crc::crc32(&out, Kernels::detect());
            assert_eq!(crc, blk.crc);
            combined.set(combined.get().rotate_left(1) ^ crc);
            assert!(out == truth[total..total + out.len()]);
            let mut words = out.chunks_exact(8);
            for t in words.by_ref() {
                fold = fold.wrapping_add(u64::from_le_bytes(t.try_into().unwrap()));
            }
            for &a in words.remainder() {
                fold = fold.wrapping_add(a as u64);
            }
            steps += order.len();
            blocks += 1;
            total += out.len();
        },
        |crc| {
            assert_eq!(combined.replace(0), crc);
            streams.set(streams.get() + 1);
        },
    );
    for x in &mut f {
        assert_eq!(x.read(&mut [0; 1]).unwrap(), 0);
    }
    assert_eq!((blocks, total, streams.get()), (431, 209700196, 12));
    assert_eq!(steps, 71819967);
    assert_eq!(fold.wrapping_mul(4), 2207528678264994632);
    println!("{blocks} blocks {} streams {steps} steps {total} expanded. Both routes, all raw messages and decoded bytes, checks and fold {}",streams.get(),fold.wrapping_mul(4));
}
