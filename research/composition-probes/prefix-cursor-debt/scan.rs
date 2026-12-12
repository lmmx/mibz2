#![forbid(unsafe_code)]
use mibz2::stream::{Event, Scanner, SliceSource};
use std::{env, fs, hint::black_box, time::Instant};

#[inline(never)]
fn scan(input: &[u8]) -> (usize, usize) {
    let mut scan = Scanner::new(SliceSource(input));
    let mut syms = Vec::new();
    let mut n = 0;
    let mut blocks = 0;
    while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
        syms = symbols.syms;
        n += black_box(&syms).len();
        blocks += 1;
    }
    (n, blocks)
}

fn main() {
    let input = fs::read(env::args().nth(1).unwrap()).unwrap().repeat(4);
    assert_eq!(input.len(), 4 * 11854933);
    let expected = (4 * 24979299, 1724);
    assert_eq!(scan(&input), expected);
    let start = Instant::now();
    let pair = scan(&input);
    let ns = start.elapsed().as_nanos();
    assert_eq!(pair, expected);
    println!("N {ns} {} 0 0 0", pair.0);
}
