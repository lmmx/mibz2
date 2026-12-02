//! station_balance's W statistic (sum over blocks of best-of-PASSES `decode_block` ns, one
//! thread, production `OpenCells`), with one shared scratch (`SPLIT` unset, station_balance's
//! shape) or with blocks under SMALL symbols on a scratch of their own (`SPLIT=1`, so the large
//! blocks' walk buffer keeps its length as the pooled parallel workers' does).
//! Copy into examples/ to build. Prints `w_ns_sum out_sha256-prefix`.
use mibz2::stream::{Event, Scanner, SliceSource};
use std::time::Instant;
const SMALL: usize = 1000;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let passes: usize = a.get(2).map_or(5, |s| s.parse().unwrap());
    let split = std::env::var_os("SPLIT").is_some();
    let k = mibz2::Kernels::detect();
    let mut big = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
    let mut small = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
    let mut best: Vec<u128> = Vec::new();
    let mut h: u64 = 0xcbf29ce484222325;
    for pass in 0..passes {
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut out = Vec::new();
        let mut i = 0;
        loop {
            let ev = sc.next(std::mem::take(&mut syms)).unwrap();
            let Event::Block { symbols: b, .. } = ev else { break };
            out.clear();
            let s = if split && b.syms.len() < SMALL { &mut small } else { &mut big };
            let t = Instant::now();
            mibz2::decode_block(&b, k, s, &mut out).unwrap();
            let w = t.elapsed().as_nanos();
            std::hint::black_box(&out);
            if pass == 0 {
                best.push(w);
                for &x in out.iter() { h = (h ^ x as u64).wrapping_mul(0x100000001b3); }
            } else {
                best[i] = best[i].min(w);
            }
            syms = b.syms;
            i += 1;
        }
    }
    println!("{}\t{:016x}", best.iter().sum::<u128>(), h);
}
