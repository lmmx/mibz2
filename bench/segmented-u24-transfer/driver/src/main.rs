//! Fresh-process full-output wall-time driver; no decoder implementation changes.
#![forbid(unsafe_code)]

use maxruns_fused_segmented::pipeline::{decode_parallel_magic, Backend};
use std::hint::black_box;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Instant;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 5, "ARM FILE THREADS RAW_BYTES SHA256");
    let arm = &args[0];
    let data = std::fs::read(&args[1]).expect("read corpus");
    let threads: usize = args[2].parse().expect("threads");
    let want_len: usize = args[3].parse().expect("raw bytes");
    assert!(threads > 0);
    let start = Instant::now();
    let out = match arm.as_str() {
        "u24" => decode_parallel_magic(&data, threads, Backend::L2U24, false).expect("u24 decode"),
        "u32" => decode_parallel_magic(&data, threads, Backend::L2U32, false).expect("u32 decode"),
        "ship" => mibz2::decode_parallel(&data, threads).expect("shipped decode"),
        _ => panic!("unknown arm {arm}"),
    };
    black_box(out.as_slice());
    let wall_ns = start.elapsed().as_nanos();
    assert_eq!(out.len(), want_len, "output length");
    // Read the decoder's high-water RSS before hashing. A streaming external digest avoids
    // copying the full output into the research crate's SHA-256 scratch buffer.
    let rss: usize = std::fs::read_to_string("/proc/self/status")
        .expect("Linux process status")
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:").map(str::trim))
        .expect("VmHWM")
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .expect("RSS KiB");
    let mut hash = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sha256sum");
    hash.stdin
        .take()
        .unwrap()
        .write_all(&out)
        .expect("hash output");
    let result = hash.wait_with_output().expect("finish SHA-256");
    assert!(result.status.success());
    let digest = String::from_utf8(result.stdout).expect("digest UTF-8");
    let digest = digest.split_whitespace().next().expect("digest");
    assert_eq!(digest, args[4], "full-output parity");
    println!("{wall_ns}\t{rss}\t{}\t{digest}", out.len());
}
