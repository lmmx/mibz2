//! Exercise the real decision on synthetic files. No with_machine.
#![forbid(unsafe_code)]

use mibz2::parallel::discovery_counts;
use mibz2::placed::contiguous::trial;
use std::io::{BufReader, Read, Write};
use std::path::Path;

const LEAN: bool = false;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = Path::new(&args[2]);
    let truth = Path::new(&args[3]);
    assert_eq!(discovery_counts(), (0, 0));
    if args[1] == "mutants" {
        mutants(input, truth);
        let (files, dirs) = discovery_counts();
        assert!(files > 0 && dirs > 0);
        eprintln!("mutants {files} {dirs}");
        return;
    }
    assert_eq!(args[1], "valid");
    let data = std::fs::read(input).unwrap();
    for (i, t) in args[4..].iter().enumerate() {
        let n = t.parse().unwrap();
        trial::start();
        let out = mibz2::decode_parallel(&data, n).unwrap();
        let (files, dirs) = discovery_counts();
        let mut raw = std::fs::File::open(truth).unwrap();
        eprintln!("calls {n} {files} {dirs} {}", out.len());
        if n >= 10 {
            let want = match (LEAN, i == 0) {
                (false, true) => 214,
                (true, true) => 90,
                (false, false) => 49,
                (true, false) => 8,
            };
            assert_eq!((files, dirs), (want, 4));
            trial::check(n, false, &out, raw);
        } else {
            // Actual public stream at 1 and 8, after the paired direct calls.
            let mut scratch = [0; 65536];
            for part in out.chunks(scratch.len()) {
                let check = &mut scratch[..part.len()];
                raw.read_exact(check).unwrap();
                assert_eq!(part, check);
            }
            assert_eq!(raw.read(&mut scratch).unwrap(), 0);
        }
    }
}
