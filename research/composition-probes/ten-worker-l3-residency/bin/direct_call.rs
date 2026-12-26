//! Deterministic driver for placed::contiguous::decode_whole (direct route).
//! Usage: direct_call FILE WORKERS
use std::time::Instant;

fn fnv1a_words(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
        let mut b = [0u8; 8];
        b[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
    }) ^ bytes.len() as u64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    let t = Instant::now();
    let (out, fallback) = mibz2::placed::contiguous::decode_whole(&data, w.max(1), w).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1e3;
    assert!(!fallback, "unexpected fallback to stream decoder!");
    println!("{ms:.3} len={} fnv={:016x} fallback={fallback}", out.len(), fnv1a_words(&out));
}
