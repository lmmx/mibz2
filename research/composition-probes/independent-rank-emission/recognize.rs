//! E12. Only the necessary forward recognizer is charged on the new side.
#![forbid(unsafe_code)]
use crate::{
    open::Direct,
    specimen::{blocks, Block},
    Kernels,
};
use std::{hint::black_box, path::Path, time::Instant};

#[inline(never)]
fn classify(b: &Block, ok: &mut [bool]) {
    assert_eq!(ok.len(), b.bands.len());
    for (out, &(x, w, _)) in ok.iter_mut().zip(&b.bands) {
        let high = x + w - 1;
        let a = b.code(x);
        let c = b.code(b.target(x));
        *out = b.code(high) == a
            && b.code(b.target(high)) == c
            && b.lens[a] as usize + b.lens[c] as usize <= 16
            && (x + 1..high).all(|z| b.code(z) == a && b.code(b.target(z)) == c);
    }
}
struct Check {
    flags: Vec<bool>,
    answer: Vec<u8>,
    crc: u32,
    matched: usize,
}
fn check(b: &Block, k: Kernels) -> Check {
    let mut take = vec![false; b.m];
    let mut flags = Vec::new();
    for &(x, n, _) in &b.bands {
        let c = (b.code(x), b.code(b.target(x)));
        let mut pass = b.word(c.0).len() + b.word(c.1).len() <= 16;
        for p in x..x + n {
            pass &= (b.code(p), b.code(b.target(p))) == c;
        }
        flags.push(pass);
        take[x..x + n].fill(pass);
    }
    let mut pin = vec![false; b.m];
    for i in 0..96 {
        pin[(b.root + i * b.m / 96) % b.m] = true;
    }
    let mut answer = Vec::with_capacity(b.end);
    let (mut prev, mut optimum, mut p) = (0usize, 0usize, b.root);
    for _ in 0..b.m {
        answer.extend_from_slice(b.word(b.code(p)));
        let q = b.target(p);
        (prev, optimum) = (optimum, optimum.max(prev + (take[p] && !pin[q]) as usize));
        p = q;
    }
    assert_eq!((p, answer.len()), (b.root, b.end));
    let crc = crate::crc::crc32(&answer, k);
    Check {
        flags,
        answer,
        crc,
        matched: optimum,
    }
}
pub fn run() {
    let args: Vec<_> = std::env::args().collect();
    let all = blocks(Path::new(&args[1]));
    let k = Kernels::detect();
    let refs: Vec<_> = all.iter().map(|b| check(b, k)).collect();
    let mut arena = Direct::default();
    let (mut dst, mut links, mut flags) = (Vec::new(), Vec::new(), Vec::new());
    println!("layout cell round order blocks visits matched direct_ns classify_ns bytes");
    for r in 0..=8 {
        let order = (r + usize::from(args[2] == "J")) % 2;
        let (mut direct, mut test, mut visits, mut matched, mut bytes) = (0, 0, 0, 0, 0);
        for (b, oracle) in all.iter().zip(&refs) {
            dst.resize(b.end, 0);
            links.clone_from(&b.links);
            flags.resize(b.bands.len(), false);
            let mut crc = None;
            for w in 0..2 {
                if w == order {
                    let t = Instant::now();
                    crc = Some(black_box(arena.emit(black_box(b), &mut links, &mut dst, k)));
                    direct += t.elapsed().as_nanos();
                } else {
                    let t = Instant::now();
                    classify(black_box(b), black_box(&mut flags));
                    black_box(&flags);
                    test += t.elapsed().as_nanos();
                }
            }
            assert_eq!(flags, oracle.flags);
            assert_eq!(crc, Some(oracle.crc));
            assert_eq!(dst, oracle.answer);
            visits += b.m;
            matched += oracle.matched;
            bytes += b.end;
        }
        println!(
            "{} {} {r} {order} {} {visits} {matched} {direct} {test} {bytes}",
            args[2],
            args[3],
            all.len()
        );
    }
}
