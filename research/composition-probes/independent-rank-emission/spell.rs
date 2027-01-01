#![forbid(unsafe_code)]
use crate::{open::out_tail_tour::grouped::Pages, specimen::blocks, Kernels};
use std::{hint::black_box, path::Path};
pub fn run() {
    let args: Vec<_> = std::env::args().collect();
    let all = blocks(Path::new(&args[1]));
    let k = Kernels::detect();
    let n = if args[3] == "wiki" { 12 } else { 8 };
    let mut source = Pages::default();
    println!("layout cell round order blocks pages visits base_ns grouped_ns bytes");
    for r in 0..=n {
        let mut dst = [Vec::new(), Vec::new()];
        let (mut visits, mut bytes, mut pages) = (0, 0, 0);
        let mut sums = [0u128; 2];
        let order = (r + usize::from(args[2] == "J")) % 2;
        for b in &all {
            source.prepare(b);
            let mut crc = [0u32; 2];
            for w in 0..2 {
                let arm = w ^ order;
                dst[arm].resize(b.end, 0);
                let (check, ns) = if arm == 0 {
                    source.emit::<false>(black_box(b), &mut dst[arm], k)
                } else {
                    source.emit::<true>(black_box(b), &mut dst[arm], k)
                };
                crc[arm] = check;
                sums[arm] += ns;
            }
            assert!(dst[0] == dst[1]);
            let mut x = b.root;
            let mut at = 0;
            for _ in 0..b.m {
                let word = b.word(b.code(x));
                assert!(dst[1][at..at + word.len()] == *word);
                at += word.len();
                x = b.target(x);
            }
            assert_eq!((x, at), (b.root, b.end));
            assert_eq!(crc[0], crc[1]);
            assert_eq!(crc[1], crate::crc::crc32(&dst[1], k));
            visits += b.m;
            bytes += b.end;
            pages += source.count();
        }
        println!(
            "{} {} {r} {order} {} {pages} {visits} {} {} {bytes}",
            args[2],
            args[3],
            all.len(),
            sums[0],
            sums[1]
        );
    }
}
