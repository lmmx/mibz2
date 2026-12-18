//! instruction-count-ideation round 3: one worker's whole decode of chosen blocks of a file,
//! for Callgrind. Each chosen block is decoded once to warm a `Scratch` (as a pool worker
//! reuses its scratch), then once more inside `measured`, the only function Callgrind is
//! told to collect (`--toggle-collect=*measured*`). Output is checked equal across the two.
//!
//!   icr3-harness FILE.bz2 FIRST LAST     (global block indices, inclusive)
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};

type K = mibz2::bwt::OpenCells;

#[inline(never)]
fn measured(b: &mibz2::block::Symbols, k: Kernels, s: &mut Scratch<K>, out: &mut Vec<u8>) {
    decode_block(b, k, s, out).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let first: usize = a[2].parse().unwrap();
    let last: usize = a[3].parse().unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<K>::default();
    let mut idx = 0usize;
    let mut buf = Vec::new();
    let mut total = 0usize;
    let mut secs = 0.0f64;
    loop {
        let ev = sc.next(std::mem::take(&mut buf)).unwrap();
        match ev {
            Event::Block { symbols: b, .. } => {
                if idx >= first && idx <= last {
                    let mut warm = Vec::new();
                    decode_block(&b, k, &mut s, &mut warm).unwrap();
                    let mut out = Vec::with_capacity(warm.len() + 64);
                    let t = std::time::Instant::now();
                    measured(&b, k, &mut s, &mut out);
                    secs += t.elapsed().as_secs_f64();
                    assert_eq!(out, warm);
                    total += out.len();
                }
                idx += 1;
                if idx > last {
                    break;
                }
            }
            Event::Done => break,
        }
    }
    eprintln!(
        "blocks {first}..={last} decoded bytes {total} measured decode {:.1} ms",
        secs * 1e3
    );
}
