//! Local, logical-clock accounting fixture. No rate or elapsed output.
#![forbid(unsafe_code)]

use mibz2::parallel::{self, Machine};
use mibz2::placed::contiguous::{decode_direct_within, meter};
use std::io::Read;

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let raw = &args[2];
    for width in [1, 8, 10, 20, 4] {
        meter::reset();
        let before = meter::stamp();
        let out = if width == 10 || width == 20 {
            parallel::with_machine(Machine::of(10, 2, 20 << 20), || {
                mibz2::decode_parallel(&bytes, width).unwrap()
            })
        } else {
            let reserve = if width == 4 { 4096 } else { usize::MAX };
            let (v, refused) = decode_direct_within(&bytes, width, reserve, usize::MAX).unwrap();
            assert!(!refused);
            v
        };
        let after = meter::stamp();
        let table = meter::make_report(before, after);
        let mut f = std::fs::File::open(raw).unwrap();
        assert_eq!(f.metadata().unwrap().len(), out.len() as u64);
        let mut b = [0; 65536];
        for chunk in out.chunks(b.len()) {
            let block = &mut b[..chunk.len()];
            f.read_exact(block).unwrap();
            assert!(block == chunk);
        }
        println!("{width} {table}");
    }
}
