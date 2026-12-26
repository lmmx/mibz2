//! usage: stage FILE.bz2 LEVEL TRACED BIT... : the shipped Huffman stage alone, marks 1 (header, tables, end) and
//! 6 (lookup loop), as `price` does for the front
use mibz2::cfe::{mark, on, Stage};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let (level, traced): (u32, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let mut s = Stage::default();
    let bits: Vec<u64> = a[3..].iter().map(|x| x.parse().unwrap()).collect();
    for (i, &bit) in bits.iter().enumerate() {
        on(i >= traced, if i + 1 == bits.len() { 0 } else { 100 });
        mark(1);
        let (r, at) = s.read(&d, bit, level);
        mark(0);
        match r {
            Some(Ok(b)) => {
                println!("{} symbols, end bit {at}", b.bytes().len());
                s.give(b);
            }
            r => println!("{:?} at {at}", r.map(|x| x.err())),
        }
    }
}
