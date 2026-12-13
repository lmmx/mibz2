//! Attempt 4's comparator: the production inverse (`bwt::Cells`, the one-thread default
//! kernel) given the same L column, primary and stored CRC per block as the acquired lanes.
//! Timed: `invert` of every block into its pre-RLE1 text. Outside the clock: RLE1 and CRC of
//! every block against the stored CRC.
//! Build: rustc --edition 2021 -C opt-level=3 -C target-cpu=native -C debuginfo=0
//!   --extern mibz2=target/release/libmibz2.rlib -L target/release/deps cells_comparator.rs
//! Run: cells_comparator LFILE REPS   (one warm-up, then REPS lines `cells ns N`)
use mibz2::bwt::InverseBwt;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let rd = |q: usize| u32::from_le_bytes(f[q..q + 4].try_into().unwrap());
    let nb = rd(0) as usize;
    let mut q = 4;
    let mut blocks = Vec::new();
    for _ in 0..nb {
        let (n, primary, crc) = (rd(q) as usize, rd(q + 4), rd(q + 8));
        q += 12;
        let l = f[q..q + n].to_vec();
        q += n;
        let mut counts = [0u32; 256];
        for &c in &l {
            counts[c as usize] += 1;
        }
        blocks.push((l, counts, primary, crc));
    }
    let k = mibz2::Kernels::detect();
    let mut kernel = mibz2::bwt::Cells::default();
    let mut outs: Vec<Vec<u8>> = blocks.iter().map(|b| Vec::with_capacity(b.0.len())).collect();
    for r in 0..=reps {
        let t0 = Instant::now();
        for (b, out) in blocks.iter().zip(outs.iter_mut()) {
            out.clear();
            kernel.invert(&b.0, &b.1, b.2, out);
        }
        let ns = t0.elapsed().as_nanos();
        for (b, out) in blocks.iter().zip(outs.iter()) {
            let mut text = Vec::new();
            mibz2::rle::unrle(out, &mut text, k).unwrap();
            assert_eq!(mibz2::crc::crc32(&text, k), b.3, "block CRC (Cells)");
        }
        if r > 0 {
            println!("cells ns {ns}");
        }
    }
}
