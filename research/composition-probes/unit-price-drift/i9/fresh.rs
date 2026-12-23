//! One public `decode_parallel` call a line of stdin: milliseconds, length, hash (first call only).
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let threads: usize = a[2].parse().unwrap();
    let mut line = String::new();
    let mut hash = 0u64;
    while { line.clear(); std::io::stdin().read_line(&mut line).unwrap() > 0 } {
        let t = std::time::Instant::now();
        let out = mibz2::decode_parallel(&d, threads).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if hash == 0 {
            for c in out.chunks(8) {
                let mut w = [0u8; 8];
                w[..c.len()].copy_from_slice(c);
                hash = (hash ^ u64::from_le_bytes(w)).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
            }
        }
        println!("{ms} {} {hash:x}", out.len());
    }
}
