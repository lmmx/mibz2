//! Sequential per-block witness. No elapsed clock.
#![forbid(unsafe_code)]
fn main() {
    let mut a = std::env::args_os().skip(1);
    let data = std::fs::read(a.next().unwrap()).unwrap();
    let file = std::fs::File::open(a.next().unwrap()).unwrap();
    mibz2::placed::contiguous::audit_blocks(&data, std::io::BufReader::new(file));
}
