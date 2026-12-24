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
fn chase(t: &mut Tape, v: usize, b: &mut Blk) { match v { 0 => t.chase_s(b), 1 => t.chase_c::<2>(b), _ => t.chase_c::<4>(b) } }
fn spell(t: &Tape, v: usize, b: &Blk, o: &mut [u8]) -> usize { match v { 0 => t.spell_s(b, o), 1 => t.spell_c(b, o), _ => t.spell_e(b, o) } }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut bl = load(&a[1]);
    let rounds: usize = a.get(2).map_or(15, |s| s.parse().unwrap());
    if a.get(3).map_or(false, |s| s == "ablate") { return ablate(&mut bl, rounds); }
    let k: usize = a.get(3).map_or(1, |s| s.parse().unwrap()); // blocks chased before any is spelled
    let all = bl.len();
    bl.retain(|b| b.widths.len() <= 4096 && (b.bits == 17 || b.bits == 18));
    let mut out = vec![0u8; k * 1_000_000];
    let mut o2 = vec![0u8; 2_000_000];
    let (mut c, mut bytes) = ([0usize; 3], 0);
    let mut tp: Vec<Vec<Tape>> = (0..3).map(|_| (0..k).map(|_| Tape::default()).collect()).collect();
    for b in bl.iter_mut() {
        let len = b.len;
        for v in 0..3 {
            chase(&mut tp[v][0], v, b);
            o2.fill(0xAA);
            assert_eq!(spell(&tp[v][0], v, b, &mut o2[..len]), len);
            assert!(o2[len..].iter().all(|&x| x == 0xAA));
            if v == 0 { out[..len].copy_from_slice(&o2[..len]) } else { assert!(out[..len] == o2[..len]) }
        }
        for (x, y) in c.iter_mut().zip(tp[1][0].census()) { *x += y; }
        bytes += len;
    }
    println!("exact {}/{all} blocks {bytes} bytes; codes {} nonliteral {} stops(C) {}; {k} blocks chased before spelling", bl.len(), c[0], c[1], c[2]);
    let mut r = vec![[0f64; 6]; rounds + 1];
    for (q, row) in r.iter_mut().enumerate() {
        for (g, ch) in bl.chunks_mut(k).enumerate() {
            for z in 0..3 {
                let v = (z + q + g) % 3;
                let t0 = Instant::now();
                for (t, b) in tp[v].iter_mut().zip(ch.iter_mut()) { chase(t, v, b); }
                let t1 = Instant::now();
                for (i, (t, b)) in tp[v].iter().zip(ch.iter()).enumerate() {
                    assert_eq!(spell(t, v, b, &mut out[i * 1_000_000..][..b.len]), b.len);
                }
                row[v * 2] += (t1 - t0).as_secs_f64() * 1e3;
                row[v * 2 + 1] += t1.elapsed().as_secs_f64() * 1e3;
            }
        }
    }
    r.remove(0);
    for (v, nm) in ["S", "C", "E"].iter().enumerate() {
        let col = |k: usize| med(r.iter().map(|x| x[k]).collect());
        let f = |g: &dyn Fn(&[f64; 6]) -> f64| -> (f64, usize) { let w: Vec<f64> = r.iter().map(g).collect(); (med(w.clone()), w.iter().filter(|&&x| x < 1.0).count()) };
        let (s, _) = f(&|x| x[2 * v + 1] / x[1]);
        let (h, _) = f(&|x| x[2 * v] / x[0]);
        let (t, n) = f(&|x| (x[2 * v] + x[2 * v + 1]) / (x[0] + x[1]));
        println!("{nm}: chase {:.2} ms ({h:.4}) spell {:.2} ms ({s:.4}) sum ratio {t:.4} below1 {n}/{rounds}", col(2 * v), col(2 * v + 1));
    }
}
