//! Copied as an example into a disposable release export.
#![forbid(unsafe_code)]
use mibz2::{BzReader, Kernels};
use std::io::{Cursor, Read};
use std::time::Instant;

fn main() {
    let a: Vec<_> = std::env::args().collect();
    let src = std::fs::read(&a[1]).unwrap();
    let oracle = std::fs::read(&a[2]).unwrap();
    if a[3] == "shape" {
        let mut reader = BzReader::new(Cursor::new(src.as_slice()));
        let mut offset = 0;
        for item in mibz2::scan(&src) {
            let b = item.unwrap();
            println!("{} {} {}", b.index, b.start_bit, b.end_bit);
            offset += 1;
        }
        assert!(offset > 0);
        let mut out = Vec::new();
        reader.read_to_end(&mut out).unwrap();
        assert!(out == oracle);
        return;
    }
    let w = a[3].parse::<usize>().unwrap();
    let slots = a[4].parse::<usize>().unwrap();
    let mut out = vec![1u8; oracle.len() + (4 << 20)];
    std::hint::black_box(&mut out);
    let mut total = 0;
    let mut reads = 0;
    let input = Cursor::new(src);
    #[cfg(feature = "trace")]
    {
        mibz2::dose_model::configure(&a[5]);
        if a[6] == "trace" {
            mibz2::trace::set_level(2);
        }
    }
    let start = Instant::now();
    let mut reader = BzReader::parallel_workers(input, w, slots, Kernels::detect(), true);
    let dec = reader.parallel_decoder().unwrap();
    assert_eq!((w, slots as u64), (dec.threads(), dec.window()));
    let built = start.elapsed().as_nanos();
    let mut last = 0;
    loop {
        let n = reader.read(&mut out[total..total + (4 << 20)]).unwrap();
        if n == 0 { break; }
        total += n;
        reads += 1;
        #[cfg(feature = "trace")]
        mibz2::dose_model::consume();
        last = start.elapsed().as_nanos();
    }
    let eof = start.elapsed().as_nanos();
    drop(reader);
    let wall = start.elapsed().as_nanos();
    assert!(out[..total] == oracle);
    println!("wall {built} {last} {eof} {wall} {total} {reads}");
    #[cfg(feature = "trace")]
    {
        mibz2::dose_model::report();
        if a[6] == "trace" {
            while mibz2::trace::finished() < w + 2 {
                assert!(start.elapsed().as_secs() < 10);
                std::thread::yield_now();
            }
            for t in mibz2::trace::take() {
                for m in t.marks {
                    println!("{} {:?} {} {} {} {} {} {}", t.name, m.kind, m.place, m.ns,
                             m.cpu_ns, m.wait_ns, m.len, m.cap);
                }
            }
        }
    }
}
