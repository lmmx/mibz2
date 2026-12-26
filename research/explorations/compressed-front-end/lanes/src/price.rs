//! usage: price (one|two|three) FILE.bz2 LEVEL TRACED BIT... : the stage over each block, or over each pair or three of them, for
//! `trace` and `sim`. Marks: 1 the header and the rest, 7 the tables, 6 the lookup loop with its set-up.
//! TRACED: how many calls warm up untraced.
use crate::tree::Build;
use crate::{Block, Decoder};
use mibz2::cfe::{mark, on};

/// The program, with the tables built by `B`
pub fn run<B: Build + Default>() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (level, traced): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let bits: Vec<u64> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
    let mut s = Decoder::<B>::default();
    let mut o = [Block::default(), Block::default()];
    let mut o3 = [Block::default(), Block::default(), Block::default()];
    let n = match a[0].as_str() {
        "three" => 3,
        "two" => 2,
        _ => 1,
    };
    let calls = bits.len() / n;
    for (i, b) in bits.chunks_exact(n).enumerate() {
        on(i >= traced, if i + 1 == calls { 0 } else { 100 });
        mark(1);
        match b {
            &[x, y] => s.two([&d, &d], [x, y], level, &mut o),
            &[x, y, z] => s.three([&d, &d, &d], [x, y, z], level, &mut o3),
            &[x] => s.one(&d, x, level, &mut o[0]),
            _ => unreachable!(),
        }
        mark(0);
        for o in if n == 3 { &o3[..] } else { &o[..n] } {
            println!("{} symbols, end bit {}, {} runs, shipped asked: {}, {:?}", o.bytes.len(), o.end, o.head.as_ref().map_or(0, |h| h.runs), o.shipped.is_some(), o.exits);
        }
    }
}
