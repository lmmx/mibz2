//! Which decoder each contract builds on ten cores of two threads, as the release decides it: `main FILE`, against mibz2 0.5.42.
use mibz2::parallel::*;
use std::io::{BufRead, Cursor};
fn drain<R: BufRead>(mut r: R) {
    loop {
        let n = r.fill_buf().unwrap().len();
        if n == 0 {
            return;
        }
        r.consume(n)
    }
}
fn main() {
    let d: &'static [u8] = std::fs::read(std::env::args().nth(1).unwrap())
        .unwrap()
        .leak();
    let k = mibz2::Kernels::detect();
    for t in [1usize, 2, 4, 10, 20] {
        let m = || Machine::of(10, 2, 20 << 20);
        println!(
            "T={t} whole_workers={:?} pool_workers={:?} trimmed={:?} plan={:?}",
            whole_output_workers(t, k, &m()),
            pool_workers(t, k, &m()),
            trimmed(t, Plan::for_threads(t), k, &m()),
            Plan::for_threads(t)
        );
        for c in ["stream", "memory", "whole"] {
            let (_, b) = with_machine(m(), || {
                observe_builds(|| match c {
                    "stream" => drain(mibz2::BzReader::parallel(Cursor::new(d), t)),
                    "memory" => drain(mibz2::BzReader::parallel_in_memory(d, t)),
                    _ => {
                        mibz2::decode_parallel(d, t).unwrap();
                    }
                })
            });
            println!("   {c}: {b:?}");
        }
    }
}
