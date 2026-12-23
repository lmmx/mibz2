//! t4 FILE WORKERS : one fresh-output call on the direct route, milliseconds
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let z = std::fs::read(&a[1]).unwrap();
    let cap: usize = a[3].parse().unwrap();
    let t = std::time::Instant::now();
    let mut dst = vec![0u8; cap];
    let n = mibz2::placed::contiguous::try_decode_into(&z, &mut dst, a[2].parse().unwrap()).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1e3;
    println!("{ms:.3}\t{n}");
}
