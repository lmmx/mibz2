#![forbid(unsafe_code)]
use mibz2::{decode, decode_parallel, Error};
use std::{hash::Hasher, io::Read, time::Instant};

fn trial(mode: &str, workers: usize, src: &[u8], mut old: Vec<u8>) -> Result<Vec<u8>, Error> {
    match mode {
        "reader" => {
            old.clear();
            mibz2::BzReader::new(src).read_to_end(&mut old).unwrap();
            Ok(old)
        }
        // RESEARCH
        "base" => {
            drop(old);
            if workers == 0 {
                decode(src)
            } else {
                decode_parallel(src, workers)
            }
        }
        _ => panic!("unknown arm"),
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let arm = &args[1];
    let w = args[2].parse().unwrap();
    let n: usize = args[3].parse().unwrap();
    let inputs: Vec<_> = args[4..]
        .iter()
        .map(|p| std::fs::read(p).unwrap())
        .collect();
    let mut old = Vec::new();
    for i in 0..n {
        let input = &inputs[i % inputs.len()];
        let prior = old.capacity();
        let ptr = old.as_ptr();
        let t = Instant::now();
        let out = trial(arm, w, input, old).unwrap();
        let ns = t.elapsed().as_nanos();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        h.write(&out);
        let hash = h.finish();
        let len = out.len();
        let cap = out.capacity();
        let kept = prior != 0 && ptr == out.as_ptr();
        let d = Instant::now();
        old = if i + 1 < n && arm != "base" {
            out
        } else {
            drop(out);
            Vec::new()
        };
        let release = d.elapsed().as_nanos();
        println!("{i},{ns},{release},{len},{cap},{prior},{kept},{hash:016x}");
    }
}
