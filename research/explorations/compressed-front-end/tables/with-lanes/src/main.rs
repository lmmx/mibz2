//! usage: cfe-tables-with-lanes RANDOM FILE.bz2... : `Quick`'s tables against the lanes' own slow builder's
use cfe_lanes::tree::{Build, Plain, Tree};
use cfe_tables::sets::{random, Rng};
use cfe_tables_with_lanes::Quick;

/// Whether every second-level cell that the root leads to is the same in both
fn cells(x: &Tree, y: &Tree) -> bool {
    let far = y.root.iter().filter(|e| **e & 255 == 0).map(|e| e.swap_bytes());
    far.map(|e| ((e >> 8) as usize, 1 << (64 - (e & 255)))).all(|(at, n)| x.sub[at..at + n] == y.sub[at..at + n])
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut q, mut p) = (Quick::default(), Plain);
    let (mut x, mut y) = (Box::<Tree>::default(), Box::<Tree>::default());
    let mut one = |l: &[u8]| {
        // what a table held before must not matter, but for `used`
        x.used = l.len() as u8;
        q.build(l, &mut x);
        p.build(l, &mut y);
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
        q.refused
    };
    let mut before = 0;
    for f in &a[1..] {
        let bs = cfe::bz::blocks(&std::fs::read(f).unwrap());
        let mut n = 0;
        let mut r = before;
        for l in bs.iter().flat_map(|b| &b.lens) {
            r = one(l);
            n += 1;
        }
        println!("{f}: {n} tables the same, {} by the slow builder", r - before);
        before = r;
    }
    let n: u64 = a[0].parse().unwrap();
    let mut g = Rng(0x2545_f491_4f6c_dd1d ^ n);
    let mut r = before;
    for i in 0..n {
        r = one(&random(&mut g, i % 8));
    }
    println!("random: {n} tables the same, {} by the slow builder", r - before);
}
