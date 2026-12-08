use std::io::Read;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap();
    let mut r = mibz2::BzReader::parallel(std::io::Cursor::new(data), t);
    let mut buf = vec![0u8; 4 << 20];
    let mut tot = 0usize;
    loop { let n = r.read(&mut buf).unwrap(); if n == 0 { break; } tot += n; }
    eprintln!("bytes {tot}");
}
