#![forbid(unsafe_code)]
#![allow(dead_code)]
mod chronicle;
mod cursor;
mod lap;
mod survivors;
mod tape;
use chronicle::{Diary, Protect, Scheme};
use mibz2::Kernels;
use std::time::Instant;
use survivors::{Burst, Cover, Edits};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut src = &data[..];
    let mut id = 0;
    let k = Kernels::detect();
    let mut e = Edits::default();
    println!("block\tmin\tco\tw\traw\tfresh\tpool\tpads\tgaps\tops\tpages\tcounts\tinspect\tsetup_ns\tsplit_ns\tcode_ns\tscan_ns");
    while !src.is_empty() {
        let x = Diary::read(&mut src);
        let p = Protect::build(x.bytes);
        for min in [4, 8, 16, 24, 32, 48, 64] {
            let s = Scheme::compile(x.bytes, &x.act[0], &p, min, false);
            let start = Instant::now();
            let c = Cover::build(x.bytes, &s);
            let pre = start.elapsed().as_nanos();
            for mode in [false, true] {
                let start = Instant::now();
                let pieces = c.pieces(&s, mode);
                let split = start.elapsed().as_nanos();
                for w in [16, 32, 64] {
                    let start = Instant::now();
                    let b = Burst::new(&pieces, c.pool.len(), w);
                    let code = start.elapsed().as_nanos();
                    let start = Instant::now();
                    b.find(&c.pool, k, &mut e);
                    let scan = start.elapsed().as_nanos();
                    b.check(&c.pool, &e, x.bytes, &p.counts);
                    println!("{id}\t{min}\t{}\t{w}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{pre}\t{split}\t{code}\t{scan}",mode as u8,s.raw,c.fresh,c.pool.len(),c.dummy,pieces.len(),b.ops.len(),b.page.len(),e.runs.len(),e.inspections);
                }
            }
        }
        id += 1;
    }
    eprintln!("{id} complete");
}
