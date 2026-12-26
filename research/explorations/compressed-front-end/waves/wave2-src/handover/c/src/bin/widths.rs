#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn main() { let a: Vec<String> = std::env::args().collect(); let d = std::fs::read(&a[1]).unwrap(); let b = &bz::blocks(&d)[a[2].parse::<usize>().unwrap()]; let v: Vec<u8> = bz::runs(b).iter().flat_map(|r| r.1.to_le_bytes()).collect(); std::fs::write(&a[3], v).unwrap(); }
