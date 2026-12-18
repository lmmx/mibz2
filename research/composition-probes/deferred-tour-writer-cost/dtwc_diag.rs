//! Diagnostic census & isolated finish-time decomposition driver (instrumented copies only;
//! never used for headline uninstrumented comparisons).

use mibz2::placed::contiguous::{budget::dtwc_decode, dtwc_diag as diag};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus = std::fs::read(&args[1]).unwrap();
    let copies: usize = args[2].parse().unwrap();
    let workers: usize = args[3].parse().unwrap();
    let reps: usize = args[4].parse().unwrap();
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&corpus);
    }

    for rep in 0..reps {
        diag::reset();
        let t0 = Instant::now();
        let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
        let api_ms = t0.elapsed().as_secs_f64() * 1e3;
        assert!(used > 0, "direct route refused");
        let bytes = out.len();
        drop(out);
        let progs = diag::PROGRAMS.load(Relaxed);
        let finish_ms = diag::FINISH_NS.load(Relaxed) as f64 / 1e6;
        let crc_ms = diag::CRC_NS.load(Relaxed) as f64 / 1e6;
        println!(
            "{{\"rep\":{rep},\"workers\":{workers},\"bytes\":{bytes},\"programs\":{progs},\"api_ms\":{api_ms:.4},\"finish_ms\":{finish_ms:.4},\"crc_ms\":{crc_ms:.4},\"codes_total\":{},\"codes_lit\":{},\"codes_short\":{},\"codes_zero\":{},\"codes_long\":{},\"bytes_lit\":{},\"bytes_short\":{},\"bytes_long\":{},\"groups_16\":{},\"groups_mask0\":{},\"redundant_low\":{},\"long_16_32\":{},\"long_33_64\":{},\"long_65_plus\":{}}}",
            diag::CODES_TOTAL.load(Relaxed),
            diag::CODES_LIT.load(Relaxed),
            diag::CODES_SHORT.load(Relaxed),
            diag::CODES_ZERO.load(Relaxed),
            diag::CODES_LONG.load(Relaxed),
            diag::BYTES_LIT.load(Relaxed),
            diag::BYTES_SHORT.load(Relaxed),
            diag::BYTES_LONG.load(Relaxed),
            diag::GROUPS_16.load(Relaxed),
            diag::GROUPS_MASK0.load(Relaxed),
            diag::REDUNDANT_LOW.load(Relaxed),
            diag::LONG_16_32.load(Relaxed),
            diag::LONG_33_64.load(Relaxed),
            diag::LONG_65_PLUS.load(Relaxed),
        );
    }
}
