//! usage: price (one|two) FILE.bz2 LEVEL TRACED BIT... : the stage over each block, or over each pair of them, for
//! `trace` and `sim`. Marks: 1 the header and the rest, 7 the tables, 6 the lookup loop with its set-up.
//! TRACED: how many calls warm up untraced.
use cfe_lanes::{Block, Decoder};
use mibz2::cfe::{mark, on};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (level, traced): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let bits: Vec<u64> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
    let mut s = Decoder::<cfe_lanes::tree::Plain>::default();
    let mut o = [Block::default(), Block::default()];
    let n = if a[0] == "two" { 2 } else { 1 };
    let calls = bits.len() / n;
    for (i, b) in bits.chunks_exact(n).enumerate() {
        on(i >= traced, if i + 1 == calls { 0 } else { 100 });
        mark(1);
        match b {
            &[x, y] => s.two([&d, &d], [x, y], level, &mut o),
            &[x] => s.one(&d, x, level, &mut o[0]),
            _ => unreachable!(),
        }
        mark(0);
        for o in &o[..n] {
            println!("{} symbols, end bit {}, {} runs, shipped asked: {}, {:?}", o.bytes.len(), o.end, o.head.as_ref().map_or(0, |h| h.runs), o.shipped.is_some(), o.exits);
        }
    }
}
