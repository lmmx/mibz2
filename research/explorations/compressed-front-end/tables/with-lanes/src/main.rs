//! usage: cfe-tables-with-lanes RANDOM FILE.bz2... : `Quick`'s tables against the lanes' own slow builder's
//!        cfe-tables-with-lanes cost KIND TIMES : one set of lengths TIMES over, for callgrind; `shipped-KIND` by the shipped builder
use cfe_lanes::tree::{turn, Build, Plain, Tree};
use cfe_tables::sets::{kraft, random, Rng};
use cfe_tables_with_lanes::Quick;
use std::hint::black_box;

/// Whether every second-level cell that the root leads to is the same in both
fn cells(x: &Tree, y: &Tree) -> bool {
    let far = y.root.iter().filter(|e| **e & 255 == 0).map(|e| e >> 8);
    far.map(|e| ((e >> 8) as usize, 1 << (64 - (e & 255)))).all(|(at, n)| x.sub[at..at + n] == y.sub[at..at + n])
}

/// Sets that a hostile file may hold, and a sound one
fn cost(kind: &str, times: u32) {
    let l: Vec<u8> = match kind.trim_start_matches("shipped-") {
        "over-20" => [vec![1u8, 1], vec![20; 256]].concat(),
        "over-8" => [vec![7u8], vec![8; 257]].concat(),
        "deep" => [vec![2u8], (2..=20).collect(), vec![20; 200]].concat(),
        "sound" => [vec![8u8; 254], vec![9; 4]].concat(),
        x => panic!("no kind {x}"),
    };
    if kind.starts_with("shipped-") {
        let mut t = mibz2::cfe::Table::default();
        (0..times).for_each(|_| t.build(black_box(&l), true, true));
        black_box(t.root()[5]);
    } else {
        let (mut q, mut t) = (Quick::default(), Box::<Tree>::default());
        (0..times).for_each(|_| q.build(black_box(&l), &mut t));
        black_box(t.root[5]);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "cost" {
        return cost(&a[1], a[2].parse().unwrap());
    }
    let (mut q, mut p) = (Quick::default(), Plain);
    let (mut x, mut y) = (Box::<Tree>::default(), Box::<Tree>::default());
    let mut one = |l: &[u8]| {
        // what a table held before must not matter, but for `used`
        x.used = l.len() as u8;
        q.build(l, &mut x);
        p.build(l, &mut y);
        if !Plain::STRAIGHT {
            // SAFETY: `Quick` was made, so the processor has AVX2
            unsafe { turn(&mut y.root) };
        }
        let k = l.len();
        for (what, same) in [
            ("root", x.root == y.root),
            ("lengths", x.len == y.len),
            ("cells", cells(&x, &y)),
            ("limit", x.limit == y.limit),
            ("base", x.base == y.base),
            ("order", x.perm[..k] == y.perm[..k]),
            ("numbers", (x.min, x.alpha, x.used) == (y.min, y.alpha, l.len() as u8)),
        ] {
            assert!(same, "{what} of {l:?}: {:x?}", x.root.iter().zip(&y.root).enumerate().find(|(_, (a, b))| a != b));
        }
    };
    for f in &a[1..] {
        let bs = cfe::bz::blocks(&std::fs::read(f).unwrap());
        let n = bs.iter().flat_map(|b| &b.lens).map(|l| one(l)).count();
        println!("{f}: {n} tables the same");
    }
    let n: u64 = a[0].parse().unwrap();
    let mut g = Rng(0x2545_f491_4f6c_dd1d ^ n);
    let mut over = 0;
    for i in 0..n {
        let l = random(&mut g, i % 8);
        over += u64::from(kraft(&l) > 1 << 20);
        one(&l);
    }
    println!("random: {n} tables the same, {over} of them over-subscribed");
}
