//! Unregistered context only: whole-corpus single-thread `mibz2::decode` wall, so the run-front
//! stage can be read as a share of a full decode on the same host. Not part of the frozen rule.
#![forbid(unsafe_code)]
use std::time::Instant;
fn main() {
    let path = std::env::args().nth(1).expect("WIKIDATA.bz2");
    let data = std::fs::read(path).unwrap();
    let _ = mibz2::decode(&data).unwrap();
    let mut v = Vec::new();
    for _ in 0..7 {
        let s = Instant::now();
        let out = mibz2::decode(&data).unwrap();
        v.push(s.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(out.len());
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "decode_1t_ms median {:.2} min {:.2} max {:.2} (n=7)",
        v[3], v[0], v[6]
    );
}
