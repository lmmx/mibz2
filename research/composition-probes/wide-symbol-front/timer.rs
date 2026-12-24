use std::time::Instant;
fn h(b: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w))
            .wrapping_mul(0x100000001b3)
            .rotate_left(23);
    }
    h
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap();
    let r: usize = a[3].parse().unwrap();
    let mut best = f64::MAX;
    let mut hh = 0;
    for _ in 0..r {
        let s = Instant::now();
        let o = if t == 0 {
            mibz2::decode(&d).unwrap()
        } else {
            mibz2::decode_parallel(&d, t).unwrap()
        };
        best = best.min(s.elapsed().as_secs_f64() * 1e3);
        if hh == 0 {
            hh = h(&o)
        }
    }
    println!("{best:.3} {hh:016x}");
}
