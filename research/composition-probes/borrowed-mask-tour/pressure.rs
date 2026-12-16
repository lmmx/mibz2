//! Same whole-output boundary and external hashing as #3430's pressure witness.
#![forbid(unsafe_code)]
use std::io::{self, Write};

fn main() {
    let mut args = std::env::args().skip(1);
    let arm = args.next().unwrap();
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let (out, used) = match arm.as_str() {
        "plain" => (mibz2::decode_parallel(&data, 4).unwrap(), false),
        #[cfg(dispatch)]
        "prefix" => mibz2::pooled::parallel_copy::prefix(&data, 4, true).unwrap(),
        _ => panic!("unknown arm"),
    };
    eprintln!("pool={used} size={}", out.len());
    io::stdout().lock().write_all(&out).unwrap();
}
