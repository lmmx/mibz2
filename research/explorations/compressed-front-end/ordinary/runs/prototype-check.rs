//! usage: find check FILE BLOCKS | find made CASES | find old|new FILE BLOCKS INDEX...
use mibz2::cfe::{mark, on, Records, Syms};
use var::find;
fn pre(d: &[u8], bit: u64, level: u32) -> Option<Vec<u8>> {
    let s = Syms::read(d, bit, level)?;
    if !Records::takes(&s) { return None }
    let mut r = Records::default();
    r.front(&s)?;
    let p = s.orig_ptr() as usize;
    let n = r.n;
    let t = r.fill();
    let mut v = vec![0u8; n];
    let mut at = p;
    for x in v.iter_mut().rev() { let e = t[at]; *x = e as u8; at = (e >> 8) as usize; }
    Some(v)
}
fn both(v: &[u8]) -> usize {
    let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
    let x = find::scalar(v, &mut a, 0);
    let y = unsafe { find::listed(v, &mut b) };
    let z = unsafe { find::shipped(v, &mut c) };
    assert_eq!((x, x), (y, z));
    if x.is_ok() { assert!(a == b && a == c, "{} bytes", v.len()); }
    a.len()
}
fn main() {
    assert_eq!(std::mem::size_of::<find::Run>(), 8);
    let one: [find::Run; 1] = [(0x01020304, 5, 6)];
    assert_eq!(unsafe { *one.as_ptr().cast::<u64>() } & 0xffff_ffff_ffff, 0x0605_01020304);
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "made" {
        let mut z = 7u64;
        let mut g = |n: u64| { z ^= z << 13; z ^= z >> 7; z ^= z << 17; (z >> 9) % n };
        for case in 0..a[1].parse::<usize>().unwrap() {
            let n = [g(70), 60 + g(20), g(300), 3900 + g(200), 9000][case % 5] as usize;
            let few = 1 + g(4);
            let mut v = vec![];
            while v.len() < n { let c = g(few) as u8; let k = [1, 3, 4, 5, 9, 1 + g(12)][g(6) as usize]; v.extend(std::iter::repeat(c).take(k as usize)); }
            v.truncate(n);
            both(&v);
        }
        println!("made: same");
        return;
    }
    let d = std::fs::read(&a[1]).unwrap();
    let list: Vec<Vec<u64>> = std::fs::read_to_string(&a[2]).unwrap().lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    if a[0] == "check" {
        let (mut k, mut r) = (0, 0);
        for x in &list { if let Some(v) = pre(&d, x[2], x[1] as u32) { r += both(&v); k += 1; } }
        println!("{k} blocks, {r} runs, same");
        return;
    }
    let vs: Vec<Vec<u8>> = a[3..].iter().map(|b| { let x = &list[b.parse::<usize>().unwrap()]; pre(&d, x[2], x[1] as u32).unwrap() }).collect();
    let mut runs: Vec<find::Run> = Vec::with_capacity(900_000 / 4);
    for (i, v) in vs.iter().enumerate() {
        on(true, if i + 1 == vs.len() { 0 } else { 100 });
        let s: u64 = v.iter().step_by(64).map(|&x| x as u64).sum();
        runs.clear();
        mark(9);
        unsafe { if a[0] == "old" { find::shipped(v, &mut runs).unwrap() } else { find::listed(v, &mut runs).unwrap() } }
        mark(0);
        println!("{} runs {s}", runs.len());
    }
}
