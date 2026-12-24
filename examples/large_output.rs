//! The direct contiguous route on an output past its first reservation (1 GiB,
//! `placed::contiguous::MAX_OUTPUT`): before growth, the attempt filled the reservation,
//! was refused at the first block past it and production decoded the whole input again;
//! with growth the same decode continues into a larger destination.
//!
//! `large_output FILE THREADS ROUNDS [reps]`: FILE repeated `reps` times (default 1) is
//! decoded `ROUNDS` times by each arm, the arms alternating within each round:
//! - `refuse`: `decode_direct_within(.., MAX_OUTPUT, MAX_OUTPUT)`, the attempt before growth;
//! - `grow`: `decode_direct_within(.., MAX_OUTPUT, usize::MAX)`, the growth fallback;
//! - `estimate`: `decode_direct_within(.., usize::MAX, usize::MAX)`, the attempt now (the
//!   whole estimate reserved at once);
//! - `stream`: production alone (`decode_parallel_shaped`; a zero limit skips the attempt).
//!
//! Every arm's output is checked byte for byte against the first and the fallback is
//! reported; one JSON line per decode, then a summary of medians.
use mibz2::placed::contiguous::{decode_direct_within, MAX_OUTPUT_BYTES};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let one = std::fs::read(&a[1]).expect("input");
    let threads: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let reps: usize = a.get(4).map_or(1, |r| r.parse().unwrap());
    let data = one.repeat(reps);
    let arms: [(&str, usize, usize); 4] = [
        ("refuse", MAX_OUTPUT_BYTES, MAX_OUTPUT_BYTES),
        ("grow", MAX_OUTPUT_BYTES, usize::MAX),
        ("estimate", usize::MAX, usize::MAX),
        ("stream", 0, 0),
    ];
    let mut times = vec![Vec::new(); arms.len()];
    let mut reference: Option<(usize, u64)> = None;
    for round in 0..rounds {
        for i in 0..arms.len() {
            // rotate the order each round so no arm always follows another
            let arm = (i + round) % arms.len();
            let (name, reserve, limit) = arms[arm];
            let t = Instant::now();
            let (out, fell_back) =
                decode_direct_within(&data, threads, reserve, limit).expect("decodes");
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let sum = out.iter().fold(0u64, |h, &b| h.rotate_left(5) ^ b as u64);
            let got = (out.len(), sum);
            match reference {
                None => reference = Some(got),
                Some(r) => assert_eq!(r, got, "{name} output differs"),
            }
            drop(out);
            println!(
                "{{\"round\":{round},\"arm\":\"{name}\",\"threads\":{threads},\"reps\":{reps},\
                 \"bytes\":{},\"ms\":{ms:.3},\"fell_back\":{fell_back}}}",
                got.0
            );
            times[arm].push(ms);
        }
    }
    for (arm, (name, ..)) in arms.iter().enumerate() {
        let mut v = times[arm].clone();
        v.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let med = v[v.len() / 2];
        let bytes = reference.unwrap().0 as f64;
        eprintln!(
            "{name:8} median {med:9.2} ms  {:.3} GB/s",
            bytes / med / 1e6
        );
    }
}
