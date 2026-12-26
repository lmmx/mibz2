//! usage: price KERNEL FILE.bz2 LEVEL TRACED BIT... : one pass of a front over each block, marks 2 (and the
//! kernel's own) around it, for `trace` and `sim`. The shipped front is `shipped`.
use mibz2::cfe::{mark, on, Shipped, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (level, traced): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let b: Vec<Syms> = a[4..].iter().map(|x| Syms::read(&d, x.parse().unwrap(), level).unwrap()).collect();
    let mut s = Shipped::default();
    let mut k = (a[0] != "shipped").then(|| cfe_kern::by_name(&a[0]));
    for (i, b) in b.iter().enumerate() {
        on(i >= traced, if i + 1 == a.len() - 4 { 0 } else { 100 });
        // the symbols come from the stage before, and are warm in L2
        let sum: u64 = b.bytes().iter().map(|&x| u64::from(x)).sum();
        mark(2);
        let ok = match &mut k {
            Some(k) => k.front(b),
            None => s.front(b),
        };
        mark(0);
        println!("{ok} {sum}");
    }
}
