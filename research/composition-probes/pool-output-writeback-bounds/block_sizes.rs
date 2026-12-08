//! Research census (lead 0, output-line bound): each block's decoded length and Huffman
//! symbol bytes, in stream order, on a `.bz2` corpus. Usage: `pool_block_sizes FILE [--x4]`.
#![forbid(unsafe_code)]
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, decode_block, Kernels, Scratch};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&args[1]).expect("read corpus");
    let reps = if args.iter().any(|a| a == "--x4") { 4 } else { 1 };
    let data: Vec<u8> = (0..reps).flat_map(|_| raw.iter().copied()).collect();
    let expected = mibz2::decode(&data).expect("reference decode");
    let k = Kernels::detect();
    let mut s = Scratch::<bwt::Cells>::default();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut all = Vec::with_capacity(expected.len());
    println!("block\tdecoded\tsyms_bytes");
    let mut i = 0usize;
    loop {
        match scanner.next(syms) {
            Ok(Event::Block { symbols: b, .. }) => {
                let before = all.len();
                decode_block(&b, k, &mut s, &mut all).expect("block");
                println!("{i}\t{}\t{}", all.len() - before, b.syms.len() * 2);
                i += 1;
                syms = b.syms;
            }
            Ok(Event::Done) => break,
            Err(e) => panic!("{e:?}"),
        }
    }
    assert_eq!(all, expected, "census decode differs from mibz2::decode");
    eprintln!("{i} blocks, {} bytes, identical to mibz2::decode", all.len());
}
