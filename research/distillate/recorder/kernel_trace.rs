//! (throwaway worktree only; research/distillate/recorder) One worker's whole decode of one
//! block, for Valgrind's Lackey: the block is decoded twice with one `Scratch`, as a worker
//! reuses its scratch from block to block, and marker stores bracket the second decode.
//! `KERNEL` is replaced by `kernel_trace.sh` with the tag's worker kernel (`OpenCells` from
//! 0.5.7, `LazyCells` before). Uses only API that is the same from v0.5.0 to master:
//! `stream::Scanner`, `decode_block`, `Scratch`, `Kernels::detect`.
//!
//!   kernel_trace ONE.bz2        (prints the marker addresses and the output's length)
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::sync::atomic::{AtomicU64, Ordering};

type K = mibz2::bwt::KERNEL;

#[repr(align(64))]
struct Marks([AtomicU64; 24]);
static MARKS: Marks = Marks([const { AtomicU64::new(0) }; 24]);

#[inline(never)]
fn marker(k: usize) {
    MARKS.0[8 * k].fetch_add(1, Ordering::SeqCst);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let Event::Block { symbols: b, .. } = sc.next(Vec::new()).unwrap() else { panic!("no block") };
    let mut s = Scratch::<K>::default();
    let mut warm = Vec::new();
    decode_block(&b, k, &mut s, &mut warm).unwrap();
    let mut out = Vec::with_capacity(warm.len() + 64);
    marker(0);
    decode_block(&b, k, &mut s, &mut out).unwrap();
    marker(1);
    marker(2);
    assert_eq!(out, warm);
    let addr = |i: usize| &MARKS.0[8 * i] as *const _ as usize;
    eprintln!("marks {:#x} {:#x} {:#x} out {}", addr(0), addr(1), addr(2), out.len());
}
