//! One-pass direct component. Rotate arms and check every block after the pair.
#![forbid(unsafe_code)]
use crate::{open::out_tail_tour::timed::Runner, specimen::blocks, Kernels};
use std::{hint::black_box, path::Path};

pub fn run() {
    let args: Vec<_> = std::env::args().collect();
    let all = blocks(Path::new(&args[1]));
    let k = Kernels::detect();
    let n = if args[3] == "wiki" { 12 } else { 8 };
    println!("layout cell round order blocks eligible visits base_chase raw_chase base_total raw_total bytes");
    for r in 0..=n {
        let (mut visits, mut bytes, mut eligible) = (0, 0, 0);
        let mut sums = [0u128; 4];
        let mut pool = [Runner::default(), Runner::default()];
        let order = (r + usize::from(args[2] == "J")) % 2;
        for b in &all {
            let mut first = None;
            for w in 0..2 {
                let arm = w ^ order;
                pool[arm].prepare(b);
                let (state, crc, chase, total) = pool[arm].time(black_box(b), k, arm == 1);
                if let Some((prev, sum)) = first {
                    assert!(state == prev);
                    assert_eq!(crc, sum);
                    pool[0].verify(b, &pool[1], k, crc);
                } else {
                    first = Some((state, crc));
                }
                sums[arm] += chase;
                sums[2 + arm] += total;
            }
            visits += b.m;
            eligible += usize::from(matches!(b.bits, 17 | 18));
            bytes += b.end;
        }
        println!(
            "{} {} {r} {order} {} {eligible} {visits} {} {} {} {} {bytes}",
            args[2],
            args[3],
            all.len(),
            sums[0],
            sums[1],
            sums[2],
            sums[3]
        );
    }
}
