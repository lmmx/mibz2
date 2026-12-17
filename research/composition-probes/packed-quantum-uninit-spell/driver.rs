//! Verification and benchmark driver for `packed-quantum-uninit-spell`.
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

/// Streaming 64-bit hash identical to `examples/ab.rs` (touches every decoded byte).
#[inline]
fn ab_hash_step(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

const FNV_INIT: u64 = 0xcbf2_9ce4_8422_2325;

fn run_pool_lent(data: Arc<[u8]>, threads: usize, workers: Option<usize>) -> (usize, u64) {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, workers);
    let mut total = 0usize;
    let mut h = FNV_INIT;
    loop {
        let buf = r.fill_buf().expect("pool_lent fill_buf");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        total += n;
        h = ab_hash_step(h, buf);
        black_box(buf);
        r.consume(n);
    }
    (total, h)
}

fn run_pool_read(data: Arc<[u8]>, threads: usize, workers: Option<usize>) -> (usize, u64) {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, workers);
    let mut total = 0usize;
    let mut h = FNV_INIT;
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let n = r.read(&mut chunk).expect("pool_read read");
        if n == 0 {
            break;
        }
        total += n;
        h = ab_hash_step(h, &chunk[..n]);
    }
    (total, h)
}

fn run_whole(data: &[u8], threads: usize) -> (usize, u64) {
    let out = mibz2::decode_parallel(data, threads).expect("decode_parallel");
    let total = out.len();
    let h = ab_hash_step(FNV_INIT, &out);
    black_box(out);
    (total, h)
}

fn run_seq(data: &[u8]) -> (usize, u64) {
    let out = mibz2::decode(data).expect("seq decode");
    let total = out.len();
    let h = ab_hash_step(FNV_INIT, &out);
    black_box(out);
    (total, h)
}

fn run_verify_one(path: &str, threads: usize, workers: Option<usize>) {
    let bytes = std::fs::read(path).expect("read corpus");
    let arc: Arc<[u8]> = Arc::from(bytes.clone());
    let (n_seq, h_seq) = run_seq(&bytes);
    let (n_lent, h_lent) = run_pool_lent(Arc::clone(&arc), threads, workers);
    let (n_read, h_read) = run_pool_read(Arc::clone(&arc), threads, workers);
    let (n_whole, h_whole) = run_whole(&bytes, threads);
    assert_eq!((n_lent, h_lent), (n_seq, h_seq), "pool_lent mismatch on {path}");
    assert_eq!((n_read, h_read), (n_seq, h_seq), "pool_read mismatch on {path}");
    assert_eq!((n_whole, h_whole), (n_seq, h_seq), "whole mismatch on {path}");
    println!("VERIFY\t{path}\t{n_seq}\t{h_seq:016x}");
}

fn run_malformed(dir: &str) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("read malformed dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    paths.sort();
    for p in paths {
        let data = std::fs::read(&p).expect("read malformed");
        let arc: Arc<[u8]> = Arc::from(data.clone());
        let e_seq = mibz2::decode(&data).err().map(|e| format!("{:?}", e.kind));
        let e_whole = mibz2::decode_parallel(&data, 2)
            .err()
            .map(|e| format!("{:?}", e.kind));
        let mut r = mibz2::BzReader::parallel_in_memory_as(arc, 3, Some(2));
        let mut sink = Vec::new();
        let e_pool = r.read_to_end(&mut sink).err().map(|e| e.to_string());
        println!(
            "MALFORMED\t{}\tseq={:?}\twhole={:?}\tpool_err={}",
            p.file_name().unwrap().to_string_lossy(),
            e_seq,
            e_whole,
            e_pool.is_some()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arm = args[1].as_str();
    let cmd = args[2].as_str();
    // PROBE_SET_ARM

    match cmd {
        "verify" => {
            for path in &args[3..] {
                run_verify_one(path, 3, Some(2));
            }
        }
        "malformed" => {
            run_malformed(&args[3]);
        }
        "bench" => {
            let route = args[3].as_str();
            let path = args[4].as_str();
            let threads: usize = args[5].parse().unwrap();
            let workers: Option<usize> = match args.get(6).map(|s| s.as_str()) {
                Some("auto") | None => None,
                Some(v) => Some(v.parse().unwrap()),
            };
            let data_vec = std::fs::read(path).expect("read corpus");
            let data: Arc<[u8]> = Arc::from(data_vec);
            let t0 = Instant::now();
            let (total, hash) = match route {
                "pool_lent" => run_pool_lent(Arc::clone(&data), threads, workers),
                "pool_read" => run_pool_read(Arc::clone(&data), threads, workers),
                "whole" => run_whole(&data, threads),
                "seq" => run_seq(&data),
                other => panic!("unknown route: {other}"),
            };
            let wall_ns = t0.elapsed().as_nanos() as u64;
            println!("BENCH\t{arm}\t{route}\t{threads}\t{total}\t{hash:016x}\t{wall_ns}");
        }
        other => panic!("unknown cmd: {other}"),
    }
}
