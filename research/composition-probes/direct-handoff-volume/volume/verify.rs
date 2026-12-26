//! One checked, untimed call per process. Never sample a clock.
#![forbid(unsafe_code)]

use mibz2::parallel::{self, Machine};
use mibz2::placed::contiguous::decode_direct_within;
use std::io::Read;

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let width: usize = args[3].to_str().unwrap().parse().unwrap();
    let out = match width {
        10 | 20 => parallel::with_machine(Machine::of(10, 2, 20 << 20), || {
            mibz2::decode_parallel(&bytes, width).unwrap()
        }),
        1 | 8 => {
            let (v, refused) = decode_direct_within(&bytes, width, usize::MAX, usize::MAX).unwrap();
            assert!(!refused);
            v
        }
        _ => panic!("unexpected request"),
    };
    let mut f = std::fs::File::open(&args[2]).unwrap();
    assert_eq!(f.metadata().unwrap().len(), out.len() as u64);
    let mut b = [0; 65536];
    for chunk in out.chunks(b.len()) {
        let block = &mut b[..chunk.len()];
        f.read_exact(block).unwrap();
        assert_eq!(block, chunk);
    }
    assert_eq!(f.read(&mut [0]).unwrap(), 0);
    println!("checked {width} {}", out.len());
}
