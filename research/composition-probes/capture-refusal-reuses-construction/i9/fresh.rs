//! fresh FILE THREADS: one public `decode_parallel` call in a new process. Prints one JSON line.
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let t = Instant::now();
    let out = mibz2::decode_parallel(&data, a[2].parse().unwrap()).expect("decode");
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in out.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
    }
    println!("{{\"api_ms\": {ms:.4}, \"bytes\": {}, \"hash\": \"{h:016x}\"}}", out.len());
}
