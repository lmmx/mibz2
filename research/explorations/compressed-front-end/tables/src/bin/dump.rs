//! usage: dump FILE.bz2 OUT BIT... : the code lengths of the blocks at these bits, a line a table, `BLOCK LENGTH...`,
//! so that `price` need not read a whole file under the tracer
use cfe::bz;
use std::fmt::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bs = bz::blocks(&std::fs::read(&a[0]).unwrap());
    let mut s = String::new();
    for (i, x) in a[2..].iter().enumerate() {
        let x: usize = x.parse().unwrap();
        for l in &bs.iter().find(|b| b.start_bit == x).expect("a block's first bit").lens {
            write!(s, "{i}").unwrap();
            l.iter().for_each(|v| write!(s, " {v}").unwrap());
            s.push('\n');
        }
    }
    std::fs::write(&a[1], s).unwrap();
}
