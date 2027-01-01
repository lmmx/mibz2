#![forbid(unsafe_code)]
#[path = "../tests/common/mod.rs"]
mod common;
use common::{compress, craft, Spec};
use mibz2::{decode, decode_parallel, decode_recycling, Error};
use std::path::Path;
fn same(got: Result<Vec<u8>, Error>, want: &Result<Vec<u8>, Error>) {
    match (got, want) {
        (Ok(g), Ok(w)) => assert!(g == *w, "different output"),
        (Err(g), Err(w)) => assert_eq!(&g, w),
        (a, b) => panic!(
            "different result {:?} {:?}",
            a.map(|v| v.len()),
            b.as_ref().map(Vec::len)
        ),
    }
}
fn check(data: &[u8], parallel: bool, cap: usize) -> usize {
    let want = decode(data);
    for fuse in [false, true] {
        same(decode_recycling(data, 0, vec![0x3c; cap], fuse), &want);
    }
    if parallel {
        for w in [1, 2, 3, 4, 10] {
            let reference = decode_parallel(data, w);
            same(
                decode_recycling(data, w, vec![0xaa; cap], false),
                &reference,
            );
        }
    }
    usize::from(want.is_err())
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    for name in &args[2..] {
        let input = std::fs::read(dir.join(format!("{name}.bz2"))).unwrap();
        let raw = std::fs::read(dir.join(format!("{name}.raw"))).unwrap();
        let n = raw.len();
        let want = Ok(raw);
        same(decode(&input), &want);
        for (w, fuse) in [
            (0, false),
            (0, true),
            (1, false),
            (2, false),
            (3, false),
            (4, false),
            (10, false),
        ] {
            same(decode_recycling(&input, w, vec![0x5a; n - 1], fuse), &want);
        }
        println!("exact {name} {n}");
    }
    let good = compress(&b"Good data with RLE1 ---- and 66666".repeat(187), 9);
    let mut cases = vec![
        vec![],
        compress(b"", 1),
        good.clone(),
        good.repeat(3),
        [&good[..], b"junk"].concat(),
    ];
    for i in 0..good.len() {
        cases.push(good[..i].to_vec());
    }
    let mut bad = Spec::of(vec![1, 2, 3], 0);
    bad.randomised = true;
    cases.push(craft(9, &[bad], None));
    cases.push(craft(1, &[Spec::of(vec![1, 2], 2)], None));
    cases.push(craft(9, &[Spec::of(vec![7; 4], 0)], None));
    cases.push(craft(9, &[Spec::of(vec![1, 2, 3], 0)], Some(1)));
    for i in [
        0, 3, 4, 5, 31, 32, 61, 62, 63, 64, 95, 96, 8191, 8192, 8193, 65535, 65536, 899980,
    ] {
        let mut raw: Vec<u8> = (0..i).map(|j| (j % 251) as u8).collect();
        raw.extend_from_slice(&[255; 259]);
        cases.push(compress(&raw, 9));
    }
    // Late and early damage in ordinary high-rank blocks.
    let text = std::fs::read(dir.join("text.bz2")).unwrap();
    for p in [10, 14, 500, text.len() / 2, text.len() - 5] {
        let mut damaged = text.clone();
        damaged[p] ^= 1;
        cases.push(damaged);
    }
    for (i, x) in cases.iter().enumerate() {
        check(x, true, [1, 64, 900000][i % 3]);
    }
    println!(
        "structured & truncations {} x S,F and parallel 1,2,3,4,10",
        cases.len()
    );
    let mut seed = 20270101u64;
    let mut errors = 0;
    for i in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut x = good.repeat(1 + i % 3);
        let bit = seed as usize % (x.len() * 8);
        x[bit / 8] ^= 1 << (bit % 8);
        errors += check(&x, i % 127 == 0, [1, 63, 4095, 8192, 16384][i % 5]);
    }
    println!("4096 mutants {errors} errors, {} successes", 4096 - errors);
    let x = decode_recycling(&good, 0, vec![0; 8 << 20], true).unwrap();
    assert!(x.capacity() <= 1 << 20);
    let over = Vec::with_capacity((1 << 30) + 1);
    same(decode_recycling(&good, 0, over, false), &decode(&good));
    println!("shrink and over-limit bypass passed");
}
