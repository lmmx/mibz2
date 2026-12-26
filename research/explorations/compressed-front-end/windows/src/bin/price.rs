//! usage: price KERNEL FILE.bz2 LEVEL TRACED BIT... : one pass of a front over each block, mark 2 around it, for `trace` and `sim`.
//! KERNEL: `windows`, `shipped` (the records front), `column` (the plain front of blocks with few run symbols).
use cfe_windows::{block, front::Front};
use mibz2::cfe::{column, mark, on, Records, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (level, traced): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let b: Vec<Syms> = a[4..].iter().map(|x| Syms::read(&d, x.parse().unwrap(), level).unwrap()).collect();
    let (mut s, mut k, mut ll, mut counts) = (Records::default(), Front::default(), Vec::new(), [0; 256]);
    for (i, b) in b.iter().enumerate() {
        on(i >= traced, if i + 1 == a.len() - 4 { 0 } else { 100 });
        // the symbols come from the stage before, and are warm in L2
        let sum: u64 = b.bytes().iter().map(|&x| u64::from(x)).sum();
        mark(2);
        let n = match a[0].as_str() {
            "windows" => k.front(&block(b)),
            "shipped" => s.front(b).ok(),
            "column" => column(b, &mut ll, &mut counts).ok(),
            _ => panic!("no kernel {}", a[0]),
        };
        mark(0);
        println!("{n:?} {sum}");
    }
}
