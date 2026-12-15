#![forbid(unsafe_code)]
use std::{fs, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let threads: usize = args[2].parse().unwrap();
    let mode = args[3].as_str();
    let start = Instant::now();
    let (out, accepted) = match mode {
        "stream" => (mibz2::decode_parallel(&data,threads).unwrap(), false),
        #[cfg(packetgrid)]
        "open" | "open0" => (mibz2::matched(&data,threads,mode == "open0").unwrap(),false),
        #[cfg(packetgrid)]
        "base0" => mibz2::pooled::parallel_copy::inline(&data,threads).unwrap(),
        #[cfg(dispatch)]
        "prefix" | "rescan" => mibz2::pooled::parallel_copy::prefix(&data,threads,mode=="prefix").unwrap(),
        #[cfg(dispatch)]
        "open" => (mibz2::open_control(&data,threads).unwrap(),false),
        #[cfg(dispatchslots)]
        "d2c2" | "d3c1" | "d3c2" => {
            assert_eq!(usize::from(mode.as_bytes()[1] - b'0'),threads);
            let copiers = usize::from(mode.as_bytes()[3] - b'0');
            mibz2::pooled::parallel_copy::slots(&data,threads,copiers).unwrap()
        }
        #[cfg(packet)]
        "base" | "pair" => {
            mibz2::pooled::set_packets(mode == "pair");
            mibz2::pooled::parallel_copy::decode(&data,threads).unwrap()
        }
        _ => panic!("unknown mode"),
    };
    std::hint::black_box(&out);
    let wall = start.elapsed().as_nanos();
    if let Some(reference) = args.get(4) {
        assert!(out.as_slice() == fs::read(reference).unwrap().as_slice());
    }
    println!("{wall} {} {accepted}",out.len());
}
