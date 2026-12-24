//! literal-gap-packets, whole decoder: lgp_whole FILE THREADS PAIRS. Arms alternate in one binary.
use mibz2::open::out_tail_tour::lgp::{ARM, HITS};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let (th, pairs): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let run = |arm: bool| {
        ARM.store(arm, Relaxed);
        HITS.store(0, Relaxed);
        let t = Instant::now();
        let v = mibz2::decode_parallel(&data, th).unwrap();
        let dt = t.elapsed().as_secs_f64() * 1e3;
        (dt, v, HITS.load(Relaxed))
    };
    let (s, c) = (run(false), run(true));
    assert!(s.1 == c.1 && s.2 == 0);
    let hits = c.2;
    drop((s, c));
    let (mut r, mut x, mut y) = (vec![], vec![], vec![]);
    // each unit is S C C S, so drift cancels to first order
    for _ in 0..pairs {
        let (s1, c1, c2, s2) = (run(false).0, run(true).0, run(true).0, run(false).0);
        r.push((c1 + c2) / (s1 + s2));
        x.push((s1 + s2) / 2.0);
        y.push((c1 + c2) / 2.0);
    }
    for v in [&mut r, &mut x, &mut y] { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
    // distribution-free 95% interval of the median from binomial order statistics
    let n = r.len() as f64;
    let k = ((n / 2.0 - 0.98 * n.sqrt()).floor().max(0.0)) as usize;
    println!("threads {th} packet blocks {hits} S {:.1} ms C {:.1} ms ratio {:.4} [{:.4}, {:.4}] n={}", x[x.len() / 2], y[y.len() / 2], r[r.len() / 2], r[k], r[r.len() - 1 - k], r.len());
}
