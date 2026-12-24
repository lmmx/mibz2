//! Decode every block of FILE.bz2 with one warm OpenCells worker. With `EOX_DUMP=PATH` set,
//! the patched pin appends each Open block's arena (header + links/widths/words) just before
//! elimination. Prints the block index of every decoded block and its output length.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<mibz2::bwt::OpenCells>::default();
    let (mut idx, mut bytes) = (0usize, 0usize);
    loop {
        match sc.next(Vec::new()).unwrap() {
            Event::Block { symbols: b, .. } => {
                let mut out = Vec::new();
                decode_block(&b, k, &mut s, &mut out).unwrap();
                bytes += out.len();
                idx += 1;
            }
            Event::Done => break,
        }
    }
    eprintln!("blocks {idx} bytes {bytes}");
}
