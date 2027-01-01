//! One input, one fresh API call. No timer includes reference reads or freeing the answer.
#![forbid(unsafe_code)]
use mibz2::parallel::{with_general_from, with_machine, Machine};
use mibz2::placed::contiguous::decode_direct_within;
use std::io::{Cursor, Read};
use std::{env, fs, time::Instant};

fn stats() -> [u64; 4] {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let v: Vec<_> = s
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_ascii_whitespace()
        .collect();
    [10, 12, 14, 15].map(|i| v[i - 3].parse().unwrap())
}
fn peak() -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .unwrap()
        .split_ascii_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

fn main() {
    let a: Vec<_> = env::args().collect();
    let data = fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    let mode = a[3].as_str();
    let top = Machine::of(w, 2, 20 << 20);
    let x = stats();
    let t = Instant::now();
    let result = match mode {
        "whole" => with_machine(top, || {
            with_general_from(1, || mibz2::decode_parallel(&data, w))
        })
        .map(|v| (v, false)),
        "direct" => decode_direct_within(&data, w, usize::MAX, usize::MAX),
        "grow" => decode_direct_within(&data, w, 32768, usize::MAX),
        "limit" => decode_direct_within(&data, w, 1 << 20, 1 << 20),
        "native" => mibz2::decode_parallel(&data, w).map(|v| (v, false)),
        "one" => mibz2::decode(&data).map(|v| (v, false)),
        "stream" | "memory" => {
            // Ordinary Read through EOF and drop. Keep all bytes for differential checking.
            let mut v = Vec::new();
            let r = if mode == "stream" {
                mibz2::BzReader::parallel(Cursor::new(data), w).read_to_end(&mut v)
            } else {
                mibz2::BzReader::parallel_in_memory(data, w).read_to_end(&mut v)
            };
            if let Err(e) = r {
                if let Some(file) = a.get(5) {
                    fs::write(file, &v).unwrap();
                }
                println!("ERROR {} {e:?}", v.len());
                return;
            }
            Ok((v, false))
        }
        _ => panic!("unknown mode"),
    };
    let ns = t.elapsed().as_nanos();
    let y = stats();
    let rss = peak();
    match result {
        Ok((out, fallback)) => {
            if let Some(file) = a.get(5) {
                fs::write(file, &out).unwrap();
            } else {
                let mut f = fs::File::open(&a[4]).unwrap();
                let mut check = vec![0; 1 << 20];
                for bytes in out.chunks(check.len()) {
                    f.read_exact(&mut check[..bytes.len()]).unwrap();
                    assert!(bytes == &check[..bytes.len()]);
                }
                assert_eq!(f.read(&mut check).unwrap(), 0);
            }
            println!(
                "{ns} {} {} {} {} {rss} {} {}",
                y[0] - x[0],
                y[1] - x[1],
                y[2] - x[2],
                y[3] - x[3],
                out.len(),
                u8::from(fallback)
            );
        }
        Err(e) => println!("ERROR {e:?}"),
    }
}
