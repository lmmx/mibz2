//! usage: price KERNEL FILE.bz2 LEVEL TRACED BIT... : one pass of a front over each block, mark 2 around it, for `trace` and `sim`.
//! KERNEL: `windows`, `shipped` (the records front), `column` (the plain front of blocks with few run symbols).
//! With CUT=N in the environment the last block's symbols are cut into short blocks of N literals; 16 are done, the last 8 traced.
use cfe_windows::{block, front::Front};
use mibz2::cfe::{column, mark, on, Records, Syms};

/// Short blocks from one block's symbols, `n` literals each
fn cut(b: &Syms, n: usize) -> Vec<Syms> {
    let mut at = 0;
    (0..16)
        .map(|_| {
            let mut left = n;
            let m = b.bytes()[at..].iter().position(|&x| x > 1 && { left -= 1; left == 0 }).expect("literals") + 1;
            let v = b.bytes()[at..at + m].to_vec();
            let w = b.pos256().iter().filter(|&&p| (at..at + m).contains(&(p as usize))).map(|&p| p - at as u32).collect();
            at += m;
            mibz2::cfe::block(v, w, *b.seq(), b.eob(), b.max_len())
        })
        .collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (level, mut traced): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let mut b: Vec<Syms> = a[4..].iter().map(|x| Syms::read(&d, x.parse().unwrap(), level).unwrap()).collect();
    let short = std::env::var("CUT");
    if let Ok(n) = &short {
        b = cut(b.last().unwrap(), n.parse().unwrap());
        traced = 8;
    }
    let (mut s, mut k, mut ll, mut counts) = (Records::default(), Front::default(), Vec::new(), [0; 256]);
    for (i, x) in b.iter().enumerate() {
        on(i >= traced, if short.is_ok() || i + 1 == b.len() { 0 } else { 100 });
        // the symbols come from the stage before, and are warm in L2
        let sum: u64 = x.bytes().iter().map(|&x| u64::from(x)).sum();
        mark(2);
        let n = match a[0].as_str() {
            "windows" => k.front(&block(x)),
            "shipped" => s.front(x).ok(),
            "column" => column(x, &mut ll, &mut counts).ok(),
            _ => panic!("no kernel {}", a[0]),
        };
        mark(0);
        println!("{n:?} {sum}");
    }
}
