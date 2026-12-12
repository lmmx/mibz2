//! A follow-up that changes only two inputs to the same writer.
#![forbid(unsafe_code)]
mod program;
use program::{Grant, MASK};
use std::hint::black_box;
use std::time::Instant;

const CAP: usize = 1 << 19;
const STEP: [usize; 2] = [8, 1];
const BASE: [usize; 2] = [1, 8192];

fn aligned(data: &mut [u32]) -> &mut [u32] {
    let n = data.len() - 15;
    let off = (16 - ((data.as_ptr() as usize / 4) & 15)) & 15;
    let s = &mut data[off..][..n];
    assert_eq!(s.as_ptr() as usize % 64, 0);
    s
}

#[inline(never)]
fn deposit(words: &[u32], tags: &mut [u32], values: &mut [u32], base: usize, step: usize) {
    let mut last = 0;
    let mut high = 0u32;
    let mut at = 0;
    for (i, &word) in words.iter().enumerate() {
        let reset = i & 65535 == 0;
        if reset || word != last {
            if reset {
                high = 0;
                at = (i >> 16) * base;
            } else {
                high += 1 << 19;
                at += step;
            }
            values[at] = word;
            last = word;
        }
        tags[i] = high | (i as u32);
    }
}

#[inline(never)]
fn relink(tags: &[u32], next: &[u32], body: &mut [u32], roots: [u32; 2]) -> [u32; 2] {
    for (i, &dst) in next.iter().enumerate() {
        body[i] = tags[dst as usize];
    }
    roots.map(|i| tags[i as usize])
}

fn verify(g: &Grant, mode: usize, tags: &[u32], values: &[u32], body: &[u32], start: [u32; 2]) {
    assert_eq!(start, g.root.map(|i| tags[i as usize]));
    assert_eq!(g.raw.len(), g.exact[1].n);
    assert_eq!(g.names.len(), g.spelling.len());
    let mut serial = 0u32;
    for (i, &word) in g.spelling.iter().enumerate() {
        if i % 65536 == 0 {
            serial = 0;
        } else if g.spelling[i - 1] != word {
            serial += 1;
        }
        assert!(serial < 8192);
        let id = tags[i];
        assert_eq!(id & MASK, i as u32);
        assert_eq!(id >> 19, serial);
        let key = (id >> 16) as u16;
        let j = if mode == 0 { key } else { key.rotate_right(3) };
        assert_eq!(values[j as usize], word);
        assert_eq!(body[i], tags[g.edge[1][i] as usize]);
    }
}

fn prices(dir: &str) {
    let mut t = vec![0; CAP + 15];
    let mut d = vec![0; 65536 + 15];
    let mut b = vec![0; CAP + 15];
    let (tags, values, body) = (aligned(&mut t), aligned(&mut d), aligned(&mut b));
    println!("block pair pos mode assign link");
    program::each(dir, |block, g| {
        let mut run = |mode: usize| {
            let (base, step) = black_box((BASE[mode], STEP[mode]));
            let begin = Instant::now();
            deposit(&g.spelling, tags, values, base, step);
            let mid = Instant::now();
            let start = relink(tags, &g.edge[1], body, g.root);
            let end = Instant::now();
            verify(&g, mode, tags, values, body, start);
            ((mid - begin).as_nanos(), (end - mid).as_nanos())
        };
        run(0);
        run(1);
        let mut rows = Vec::with_capacity(12);
        for pair in 0..6 {
            for pos in 0..2 {
                let mode = (block + pair + pos) % 2;
                rows.push((pair, pos, mode, run(mode)));
            }
        }
        for (pair, pos, mode, (a, b)) in rows {
            println!("{block} {pair} {pos} {mode} {a} {b}");
        }
    });
}

fn distinct(dir: &str) {
    println!("block s unique worst overflows");
    program::each(dir, |block, g| {
        for s in 13..=19 {
            let mut unique = 0;
            let mut worst = 0;
            let mut excess = 0;
            for bank in g.spelling.chunks(1 << s) {
                let mut pool = bank.to_vec();
                pool.sort_unstable();
                pool.dedup();
                unique += pool.len();
                worst = worst.max(pool.len());
                if pool.len() > 8192 {
                    excess += 1;
                }
            }
            println!("{block} {s} {unique} {worst} {excess}");
        }
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 2 {
        prices(&args[1]);
    } else {
        assert_eq!(args[2], "distinct");
        distinct(&args[1]);
    }
}
