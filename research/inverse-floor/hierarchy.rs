#![forbid(unsafe_code)]
#![allow(dead_code)]
mod atlas;
mod chronicle;
mod cursor;
mod lap;
mod survivors;
mod tape;
use atlas::{next_width, Atlas, Flow};
use chronicle::{Diary, Protect, Scheme};
use mibz2::Kernels;
use std::time::Instant;
use survivors::Edits;
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut src = &data[..];
    let book = std::fs::read(&a[2]).unwrap();
    let mut weights = &book[..];
    let mut id = 0;
    let k = Kernels::detect();
    let mut e = Edits::default();
    let shard = if a.len() > 3 {
        a[3].parse::<usize>().unwrap()
    } else {
        0
    };
    let parts = if a.len() > 4 {
        a[4].parse::<usize>().unwrap()
    } else {
        1
    };
    println!("block\tmin\tmode\tgate\traw\tclipped\tpool\tpad\tops\tpages\tinspect\tf_ns\ta_ns\tb_ns\tfind_ns");
    while !src.is_empty() {
        let x = Diary::read(&mut src);
        let wid = next_width(&mut weights, x.bytes.len());
        let current = id;
        id += 1;
        if current % parts != shard {
            continue;
        }
        let p = Protect::build(x.bytes);
        for min in [4, 8, 16] {
            let s = Scheme::compile(x.bytes, &x.act[0], &p, min, false);
            let now = Instant::now();
            let f = Flow::new(&s, wid);
            let ft = now.elapsed().as_nanos();
            for (mode, tag) in [wid, &f.mass[..], &f.depth[..]].into_iter().enumerate() {
                let upper = [2u8, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 128];
                let depth = [1u8, 2, 3, 4, 5, 6, 8, 12, 255];
                for &gate in if mode < 2 { &upper[..] } else { &depth[..] } {
                    let now = Instant::now();
                    let atlas = Atlas::from(x.bytes, &f, tag, gate);
                    let at = now.elapsed().as_nanos();
                    let now = Instant::now();
                    let b = atlas.words(32);
                    let bt = now.elapsed().as_nanos();
                    let now = Instant::now();
                    b.find(&atlas.pool, k, &mut e);
                    let ct = now.elapsed().as_nanos();
                    b.check(&atlas.pool, &e, x.bytes, &p.counts);
                    println!("{current}\t{min}\t{mode}\t{gate}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{ft}\t{at}\t{bt}\t{ct}",s.raw,f.decreased,atlas.pool.len(),atlas.pads,b.ops.len(),b.page.len(),e.inspections);
                }
            }
        }
    }
    assert!(weights.is_empty());
    eprintln!("{id} archive blocks, shard {shard} of {parts}");
}
