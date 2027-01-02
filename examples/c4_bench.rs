//! Fresh whole-output (C4) benchmark driver for `decode_direct_within`.
//! Measures fresh allocation + decode (drop outside the timer), user/sys CPU,
//! minor faults, peak RSS, fallback flag, and 64-bit FNV-1a output hash.
#![forbid(unsafe_code)]

use mibz2::placed::contiguous::decode_direct_within;
use std::time::Instant;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Returns (user_ms, sys_ms, minflt, rss_hwm_kb) from Linux procfs.
fn proc_stats() -> (f64, f64, u64, u64) {
    let (mut u_ms, mut s_ms, mut minflt) = (0.0, 0.0, 0u64);
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            // After comm: field[0]=state(3), [7]=minflt(10), [11]=utime(14), [12]=stime(15)
            if fields.len() > 13 {
                minflt = fields[7].parse().unwrap_or(0);
                let uticks: u64 = fields[11].parse().unwrap_or(0);
                let sticks: u64 = fields[12].parse().unwrap_or(0);
                // Linux USER_HZ is 100 on x86_64
                u_ms = uticks as f64 * 10.0;
                s_ms = sticks as f64 * 10.0;
            }
        }
    }
    let mut rss_kb = 0u64;
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    rss_kb = tok.parse().unwrap_or(0);
                }
            }
        }
    }
    (u_ms, s_ms, minflt, rss_kb)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: c4_bench FILE THREADS ROUNDS [--warmup N]");
        std::process::exit(2);
    }
    let path = &args[1];
    let threads: usize = args[2].parse().expect("threads");
    let rounds: usize = args[3].parse().expect("rounds");
    let mut warmup: usize = 1;
    let mut i = 4;
    while i < args.len() {
        if args[i] == "--warmup" && i + 1 < args.len() {
            warmup = args[i + 1].parse().expect("warmup");
            i += 2;
        } else {
            i += 1;
        }
    }
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut expected_hash = None;
    let mut expected_len = 0usize;

    for r in 0..(warmup + rounds) {
        let (u0, s0, mf0, _) = proc_stats();
        let t0 = Instant::now();
        let (out, fell_back) =
            decode_direct_within(&data, threads, usize::MAX, usize::MAX).expect("decode failed");
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let (u1, s1, mf1, rss_kb) = proc_stats();
        let out_len = out.len();
        let hash = fnv1a(&out);
        drop(out);

        if let Some(eh) = expected_hash {
            assert_eq!(hash, eh, "hash mismatch on round {r}");
            assert_eq!(out_len, expected_len, "len mismatch on round {r}");
        } else {
            expected_hash = Some(hash);
            expected_len = out_len;
        }
        if r >= warmup {
            let rr = r - warmup;
            println!(
                "round={rr} wall_ms={wall_ms:.3} user_ms={:.1} sys_ms={:.1} minflt={} rss_kb={} fell_back={} bytes={} hash={hash:016x}",
                u1 - u0,
                s1 - s0,
                mf1.saturating_sub(mf0),
                rss_kb,
                fell_back,
                out_len
            );
        }
    }
}
