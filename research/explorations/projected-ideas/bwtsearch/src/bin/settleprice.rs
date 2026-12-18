//! Price part of the walk's fixed per-output-byte cost (research/distillate step 4: 71 us a block
//! on the VM beyond the per-row slope): the settlement's quartet filter and CRC over each block's
//! decoded bytes in 8 KiB pieces, L1-hot (each piece read once before timing, as the walk has
//! just written it), against the CRC alone. One thread, minimum of REPS.
//!
//!   settleprice FILE.bz2 REPS
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<mibz2::bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut spent = Vec::new();
    println!("block\tn\tsettle_ns\tcrc_ns\tclean_pieces\tpieces");
    let mut idx = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut spent)).unwrap() {
        out.clear();
        decode_block(&b, k, &mut s, &mut out).unwrap();
        let (mut best_settle, mut best_crc) = (u128::MAX, u128::MAX);
        let mut clean = 0;
        for _ in 0..reps {
            let mut ns = 0u128;
            let mut state = !0u32;
            clean = 0;
            for piece in out.chunks(8192) {
                std::hint::black_box(piece.iter().step_by(64).fold(0u8, |x, y| x ^ y)); // warm the piece
                let t = Instant::now();
                match mibz2::crc::try_update_clean_rle1_with(state, piece, k) {
                    Some(x) => {
                        state = x;
                        clean += 1;
                    }
                    None => state = mibz2::crc::update_with(state, piece, k),
                }
                ns += t.elapsed().as_nanos();
            }
            std::hint::black_box(state);
            best_settle = best_settle.min(ns);
            let mut ns = 0u128;
            let mut state = !0u32;
            for piece in out.chunks(8192) {
                std::hint::black_box(piece.iter().step_by(64).fold(0u8, |x, y| x ^ y));
                let t = Instant::now();
                state = mibz2::crc::update_with(state, piece, k);
                ns += t.elapsed().as_nanos();
            }
            std::hint::black_box(state);
            best_crc = best_crc.min(ns);
        }
        println!(
            "{idx}\t{}\t{best_settle}\t{best_crc}\t{clean}\t{}",
            out.len(),
            out.len().div_ceil(8192)
        );
        spent = b.syms;
        idx += 1;
    }
}
