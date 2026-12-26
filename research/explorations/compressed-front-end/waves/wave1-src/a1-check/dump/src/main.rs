#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
mod bz;
use std::io::Write;
// all blocks: header line text index, raw u8 symbols concatenated (symbol 256 marked by flag)
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let mut idx = std::fs::File::create(format!("{}/index.txt", a[1])).unwrap();
    let mut raw = std::io::BufWriter::new(std::fs::File::create(format!("{}/syms.bin", a[1])).unwrap());
    let mut at = 0usize;
    for (i, b) in bz::blocks(&d).iter().enumerate() {
        let big = b.syms.iter().any(|&s| s > 255);
        let v: Vec<u8> = b.syms.iter().map(|&s| s.min(255) as u8).collect();
        raw.write_all(&v).unwrap();
        let rows: u64 = bz::runs(b).iter().map(|r| r.1 as u64).sum();
        writeln!(idx, "{i} {at} {} {} {} {} {} {}", v.len(), b.orig_ptr, rows, big as u8, b.level, b.seq.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")).unwrap();
        at += v.len();
    }
}
