#![forbid(unsafe_code)]
use mibz2::{bwt::OpenCells, decode_with, BzReader, Kernels};
use std::io::{Cursor, Read};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    #[cfg(overlay)]
    mibz2::configure(a[1] == "T" || a[1] == "L");
    let b = std::fs::read(&a[2]).unwrap();
    let mut i = 0;
    let k = Kernels::detect();
    while i < b.len() {
        let n = u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        i += 4;
        let block = &b[i..i + n];
        i += n;
        let mut out = vec![];
        let got = decode_with::<OpenCells>(block, k);
        match got {
            Ok(raw) => {
                BzReader::new(Cursor::new(block))
                    .read_to_end(&mut out)
                    .unwrap();
                assert!(raw == out);
                println!("ok\t{}\t{}", raw.len(), mibz2::crc::crc32(&raw, k));
            }
            Err(e) => println!("err\t{e:?}"),
        }
    }
    #[cfg(overlay)]
    eprintln!("guard calls tours visits peak {:?}", mibz2::stats());
}
