//! keep ROUNDS ROUTE FILE: paired whole calls, `keep::ON` alternating, one process
use mibz2::keep::*;
use std::{io::Read, sync::atomic::Ordering::Relaxed, time::Instant};
fn hash(h: u64, b: &[u8]) -> u64 {
    b.chunks(8).fold(h, |h, c| {
        let mut w = [0; 8];
        w[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(w))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(29)
    })
}
fn run(route: &str, d: &[u8]) -> (usize, u64) {
    if route == "decode" {
        let v = mibz2::decode(d).unwrap();
        return (v.len(), hash(0, &v));
    }
    let (mut r, mut b) = (mibz2::BzReader::new(d), vec![0u8; 256 << 10]);
    let (mut n, mut h) = (0, 0);
    loop {
        let k = r.read(&mut b).unwrap();
        if k == 0 {
            return (n, h);
        }
        n += k;
        h = hash(h, &b[..k]);
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (rounds, d) = (
        a[1].parse::<usize>().unwrap(),
        std::fs::read(&a[3]).unwrap(),
    );
    let mut want = None;
    let (mut q, mut t) = (vec![], [vec![], vec![]]);
    let mut z = [(0, 0); 2];
    for r in 0..=rounds {
        let mut ms = [0.0; 2];
        for i in 0..2 {
            let arm = (r + i) % 2;
            ON.store(arm == 1, Relaxed);
            ZEROED.store(0, Relaxed);
            GROWN.store(0, Relaxed);
            let at = Instant::now();
            let x = run(&a[2], &d);
            ms[arm] = at.elapsed().as_secs_f64() * 1e3;
            z[arm] = (ZEROED.load(Relaxed), GROWN.load(Relaxed));
            assert_eq!(*want.get_or_insert(x), x);
        }
        if r > 0 {
            q.push((ms[1] / ms[0]).ln());
            t[0].push(ms[0]);
            t[1].push(ms[1]);
        }
    }
    let n = q.len() as f64;
    let m = q.iter().sum::<f64>() / n;
    let e = 2.03 * (q.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
    let med = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let name = a[3].rsplit('/').next().unwrap();
    println!(
        "{name:16} {:6} n={rounds} off {:7.1} ms on {:7.1} ms ratio {:.4} [{:.4}, {:.4}] grown MB off {:.1} ({}) on {:.1} ({})",
        a[2], med(&mut t[0]), med(&mut t[1]), m.exp(), (m - e).exp(), (m + e).exp(),
        z[0].0 as f64 / 1e6, z[0].1, z[1].0 as f64 / 1e6, z[1].1
    );
}
