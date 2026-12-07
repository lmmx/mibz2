use std::fs;
use std::path::PathBuf;
use mibz2::{bwt::OpenCells, decode_with, Kernels};

fn main() {
    let path = PathBuf::from(std::env::args_os().nth(1).expect("expected .coded block"));
    let data = fs::read(&path).unwrap();
    let reference = fs::read(path.with_extension("block")).unwrap();
    let decoded = decode_with::<OpenCells>(&data, Kernels::detect()).unwrap();
    assert_eq!(decoded.as_slice(), &reference[4..]);
}
