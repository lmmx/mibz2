#![forbid(unsafe_code)]
#![allow(dead_code)]
mod atlas;
mod chronicle;
mod cursor;
mod lap;
mod leap;
mod survivors;
mod tape;
use atlas::{next_width, Atlas, Flow};
use chronicle::{Diary, Protect, Scheme};
use leap::Tape;
use mibz2::Kernels;
use std::time::Instant;
use survivors::Edits;
fn go<const G: usize>(
    b: usize,
    m: usize,
    threshold: u8,
    data: &Atlas,
    refmap: &[(usize, usize)],
    tmp: &mut Edits,
) {
    let t = Instant::now();
    let ops = Tape::new::<G, 32>(data);
    let build = t.elapsed().as_nanos();
    let mut all = 0;
    let mut best = 0;
    let mut worst = 0;
    for &(p, _, _) in &tmp.runs {
        let mut n = 0;
        let q = ops.locate::<G, false>(p as usize + 4, &mut all);
        assert_eq!(q, ops.locate::<G, true>(p as usize + 4, &mut n));
        worst = worst.max(n);
        best += n;
    }
    let t = Instant::now();
    ops.clocks::<G, true>(&data.pool, Kernels::detect(), tmp);
    let price = t.elapsed().as_nanos();
    assert_eq!(tmp.map, refmap);
    assert_eq!(best, tmp.inspections);
    println!(
        "{b}\t{m}\t{threshold}\t{G}\t{}\t{}\t{}\t{}\t{}\t{all}\t{best}\t{worst}\t{build}\t{price}",
        data.pool.len(),
        ops.ops.len(),
        ops.starts.len(),
        ops.size() + data.pool.len() + 32,
        tmp.runs.len()
    );
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let source = std::fs::read(&a[1]).unwrap();
    let book = std::fs::read(&a[2]).unwrap();
    let mut text = &source[..];
    let mut mass = &book[..];
    let mut e = Edits::default();
    let mut id = 0;
    let k = Kernels::detect();
    println!(
        "block\tmin\tgate\tG\tpool\tops\tpages\tbytes\tcounts\tall\tjump\tpeak\tc_ns\tfind_ns"
    );
    while !text.is_empty() {
        let x = Diary::read(&mut text);
        let w = next_width(&mut mass, x.bytes.len());
        let p = Protect::build(x.bytes);
        for (m, t) in [(8, 6), (16, 6), (16, 8), (16, 12), (16, 16)] {
            let s = Scheme::compile(x.bytes, &x.act[0], &p, m, false);
            let f = Flow::new(&s, w);
            let z = Atlas::from(x.bytes, &f, w, t);
            let b = z.words(32);
            b.find(&z.pool, k, &mut e);
            b.check(&z.pool, &e, x.bytes, &p.counts);
            let refs = e.map.clone();
            go::<64>(id, m, t, &z, &refs, &mut e);
            go::<128>(id, m, t, &z, &refs, &mut e);
            go::<256>(id, m, t, &z, &refs, &mut e);
            go::<512>(id, m, t, &z, &refs, &mut e);
            go::<1024>(id, m, t, &z, &refs, &mut e);
        }
        id += 1;
    }
    assert!(mass.is_empty());
    eprintln!("{id} actions and edit projections checked");
}
