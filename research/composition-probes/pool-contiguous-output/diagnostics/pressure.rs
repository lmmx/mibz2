//! Drive the public control and reviewed research arm under a process address-space limit.
#![forbid(unsafe_code)]
use mibz2::{decode_parallel, placed::contiguous::decode_whole};
use std::io::{self, Write};

fn main() {
    let mut args = std::env::args().skip(1);
    let arm = args.next().unwrap();
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let (out, fallback) = match arm.as_str() {
        "shipped" => (decode_parallel(&data, 4).unwrap(), false),
        "placed" => decode_whole(&data, 4, 4).unwrap(),
        "recover" => mibz2::placed::contiguous::decode_limited(&data, 4, 4, 48 << 20).unwrap(),
        _ => panic!("unknown arm"),
    };
    assert_eq!(fallback, arm == "recover");
    eprintln!("fallback={fallback} size={}", out.len());
    io::stdout().lock().write_all(&out).unwrap();
}
