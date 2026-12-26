//! Single-worker deterministic whole-output decode runner for Cachegrind and exactness checks.
//! Calls `placed::contiguous::decode_whole(data, 1, 1)` so it executes the exact direct route
//! used by `decode_parallel(10)` on the i9-10900K (independent of the VM's 4 cores).
use std::env;
use std::time::Instant;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: bench_cg FILE [--workers N] [--public]");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).expect("read input");
    let workers: usize = args
        .windows(2)
        .find(|w| w[0] == "--workers")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(1);
    let use_public = args.iter().any(|a| a == "--public");
    let t0 = Instant::now();
    let (out, used_direct) = if use_public {
        (mibz2::decode_parallel(&data, workers).expect("decode_parallel"), false)
    } else {
        mibz2::placed::contiguous::decode_whole(&data, workers, workers).expect("decode_whole")
    };
    let dt = t0.elapsed();
    println!(
        "len={} fnv1a={:016x} direct={} workers={} ms={:.3}",
        out.len(),
        fnv1a_64(&out),
        used_direct,
        workers,
        dt.as_secs_f64() * 1e3
    );
}
