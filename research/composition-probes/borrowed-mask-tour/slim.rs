#![forbid(unsafe_code)]
use std::{fs, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let threads: usize = args[2].parse().unwrap();
    let start = Instant::now();
    #[cfg(plain)]
    let (out, accepted) = (mibz2::decode_parallel(&data, threads).unwrap(), false);
    #[cfg(prefix)]
    let (out, accepted) = mibz2::pooled::parallel_copy::prefix(&data, threads, true).unwrap();
    #[cfg(open)]
    let (out, accepted) = (mibz2::open_control(&data, threads).unwrap(), false);
    std::hint::black_box(&out);
    let wall = start.elapsed().as_nanos();
    if let Some(reference) = args.get(4) {
        assert!(out.as_slice() == fs::read(reference).unwrap().as_slice());
    }
    println!("{wall} {} {accepted}", out.len());
}
