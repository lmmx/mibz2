//! literal-gap-packets: lgp_probe DUMP [rounds]
use mibz2::open::out_tail_tour::lgp::{Blk, Tape};
use std::time::Instant;
fn load(p: &str) -> Vec<Blk> {
    let d = std::fs::read(p).unwrap();
    let (mut i, mut v) = (0, vec![]);
    while i < d.len() {
        let h: Vec<usize> = (0..9).map(|k| u32::from_le_bytes(d[i + 4 * k..i + 4 * k + 4].try_into().unwrap()) as usize).collect();
        i += 36;
        let links = d[i..i + 4 * h[0]].chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect(); i += 4 * h[0];
        let slots = d[i..i + 16 * h[6]].chunks(16).map(|c| c.try_into().unwrap()).collect(); i += 16 * h[6];
        let widths = d[i..i + h[7]].to_vec(); i += h[7];
        let long = d[i..i + h[8]].to_vec(); i += h[8];
        v.push(Blk { links, root: h[1] as u32, bits: h[2] as u32, stop: h[3] as u32, n: h[4], len: h[5], slots, widths, long });
    }
    v
}
fn med(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }
fn ablate(bl: &mut [Blk], rounds: usize) {
    let mut t = Tape::default();
    let names = ["S", "copy", "+mask", "+stream", "+stream, one flush late"];
    let mut r = vec![[0f64; 5]; rounds + 1];
    for (q, row) in r.iter_mut().enumerate() {
        for (i, b) in bl.iter_mut().enumerate() {
            for z in 0..5 {
                let arm = (z + q + i) % 5;
                let t0 = Instant::now();
                match arm { 0 => t.chase_s(b), 1 => t.chase_c::<0>(b), 2 => t.chase_c::<1>(b), 3 => t.chase_c::<2>(b), _ => t.chase_c::<3>(b) }
                row[arm] += t0.elapsed().as_secs_f64() * 1e3;
            }
        }
    }
    r.remove(0);
    for k in 0..5 {
        println!("chase {:<24} {:.2} ms  ratio {:.4}", names[k], med(r.iter().map(|x| x[k]).collect()), med(r.iter().map(|x| x[k] / x[0]).collect()));
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut bl = load(&a[1]);
    let rounds: usize = a.get(2).map_or(15, |s| s.parse().unwrap());
    if a.get(3).is_some() { return ablate(&mut bl, rounds); }
    let (mut ts, mut tc) = (Tape::default(), Tape::default());
    let mut out = vec![0u8; 2_000_000];
    let mut out2 = vec![0u8; 2_000_000];
    let mut c = [0usize; 3];
    let mut bytes = 0;
    for b in bl.iter_mut() {
        let l0 = b.links.clone();
        ts.chase_s(b); tc.chase_c::<2>(b);
        assert_eq!(l0, b.links);
        let len = b.len;
        assert_eq!(ts.spell_s(b, &mut out[..len]), len);
        out2.fill(0xAA);
        assert_eq!(tc.spell_c(b, &mut out2[..len]), len);
        assert!(out[..len] == out2[..len] && out2[len..].iter().all(|&x| x == 0xAA));
        for (x, y) in c.iter_mut().zip(tc.census()) { *x += y; }
        bytes += len;
    }
    println!("exact {} blocks {bytes} bytes; codes {} nonliteral {} ({:.2}%) stops {} ({:.2}%)", bl.len(), c[0], c[1], 100.0 * c[1] as f64 / c[0] as f64, c[2], 100.0 * c[2] as f64 / c[0] as f64);
    // per round, per block: S then C or C then S; ms summed over blocks
    let mut r = vec![[0f64; 4]; rounds + 1];
    for (q, row) in r.iter_mut().enumerate() {
        for (i, b) in bl.iter_mut().enumerate() {
            let len = b.len;
            for z in 0..2 {
                let arm = (z + q + i) % 2;
                let t0 = Instant::now();
                if arm == 0 { ts.chase_s(b) } else { tc.chase_c::<2>(b) }
                let t1 = Instant::now();
                let d = if arm == 0 { ts.spell_s(b, &mut out[..len]) } else { tc.spell_c(b, &mut out[..len]) };
                let t2 = Instant::now();
                assert_eq!(d, len);
                row[arm * 2] += (t1 - t0).as_secs_f64() * 1e3;
                row[arm * 2 + 1] += (t2 - t1).as_secs_f64() * 1e3;
            }
        }
    }
    r.remove(0);
    let col = |k: usize| med(r.iter().map(|x| x[k]).collect());
    println!("ms median: S chase {:.2} spell {:.2} | C chase {:.2} spell {:.2}", col(0), col(1), col(2), col(3));
    let pr = |name: &str, f: &dyn Fn(&[f64; 4]) -> f64| {
        let v: Vec<f64> = r.iter().map(f).collect();
        let (lo, hi) = v.iter().fold((9f64, 0f64), |(l, h), &x| (l.min(x), h.max(x)));
        println!("{name} {:.4} [{lo:.4}, {hi:.4}] below1 {}/{}", med(v.clone()), v.iter().filter(|&&x| x < 1.0).count(), v.len());
    };
    pr("spell C/S", &|x| x[3] / x[1]);
    pr("chase C/S", &|x| x[2] / x[0]);
    pr("chase+spell C/S", &|x| (x[2] + x[3]) / (x[0] + x[1]));
}
