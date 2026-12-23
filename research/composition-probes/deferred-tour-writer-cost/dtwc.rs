//! Uninstrumented full-buffer decode_parallel benchmark and exactness driver
//! for `decoder-composition--deferred-tour-writer-cost` (staged copies only).
//!
//! Usage:
//!   dtwc verify CORPUS COPIES WORKERS
//!   dtwc bench  CORPUS COPIES WORKERS REPS
//!   dtwc rss    CORPUS COPIES WORKERS
//!
//! Calls `attempt_budget(data, workers, MAX_OUTPUT)` with exact fallback to
//! `decode_parallel_shaped` charged on any refusal (mirroring `decode_parallel`
//! on the measured topology).

use mibz2::placed::contiguous::budget::dtwc_decode;
use std::time::Instant;

fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

fn vm_hwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<u64>()
                .unwrap();
        }
    }
    0
}

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage() -> (f64, f64) {
    let mut r = Rusage::default();
    // SAFETY: `r` is a valid out-parameter of Linux LP64 `struct rusage`.
    unsafe { getrusage(0, &mut r) };
    let sec = |t: [i64; 2]| t[0] as f64 + t[1] as f64 * 1e-6;
    (sec(r.utime), sec(r.stime))
}

fn build_copies(corpus: &[u8], copies: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(corpus);
    }
    data
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: dtwc (verify|bench|rss) CORPUS COPIES WORKERS [REPS]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let corpus = std::fs::read(&args[2]).unwrap();
    let copies: usize = args[3].parse().unwrap();
    let workers: usize = args[4].parse().unwrap();
    let data = build_copies(&corpus, copies);

    match mode {
        "verify" => {
            let one = mibz2::decode(&corpus).expect("serial reference failed");
            let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
            assert!(used > 0, "direct route refused (fell back to shaped)");
            assert_eq!(out.len(), one.len() * copies, "output length mismatch");
            for (idx, chunk) in out.chunks(one.len()).enumerate() {
                assert!(chunk == one.as_slice(), "output mismatch at copy {idx}");
            }
            drop(out);

            // Malformed-input parity checks on first copy:
            // 1. Truncated streams
            for cut in [1usize, 17, 1024, corpus.len() / 2] {
                let trunc = &corpus[..corpus.len() - cut];
                let r_direct = dtwc_decode(trunc, workers);
                let r_serial = mibz2::decode(trunc);
                assert!(r_serial.is_err(), "expected serial error on cut={cut}");
                assert!(r_direct.is_err(), "expected direct error on cut={cut}");
            }
            // 2. Single-bit flips (payload & trailer)
            for frac in [8usize, 4, 2] {
                let mut bad = corpus.clone();
                let pos = bad.len() / frac;
                bad[pos] ^= 0x08;
                let r_direct = dtwc_decode(&bad, workers);
                let r_serial = mibz2::decode(&bad);
                assert_eq!(
                    r_direct.is_err(),
                    r_serial.is_err(),
                    "error parity mismatch on flip at {pos}"
                );
            }
            // 3. Flip final combined CRC byte
            {
                let mut bad = corpus.clone();
                let pos = bad.len() - 2;
                bad[pos] ^= 0x40;
                assert!(dtwc_decode(&bad, workers).is_err(), "CRC flip accepted");
            }
            println!(
                "{{\"mode\":\"verify\",\"ok\":true,\"copies\":{copies},\"workers\":{workers},\"used\":{used},\"bytes\":{}}}",
                one.len() * copies
            );
        }
        "bench" => {
            let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
            for rep in 0..reps {
                let f0 = minflt();
                let (u0, s0) = rusage();
                let t0 = Instant::now();
                let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
                let api_ms = t0.elapsed().as_secs_f64() * 1e3;
                let (u1, s1) = rusage();
                let f1 = minflt();
                assert!(used > 0, "direct route refused during bench");
                let len = out.len();
                // Simple checksum spot-check on first/mid/last bytes to keep `out` live until drop.
                let guard = out[0] ^ out[len / 2] ^ out[len - 1];
                let hwm = vm_hwm_kib();
                drop(out);
                let user_s = u1 - u0;
                let sys_s = s1 - s0;
                println!(
                    "{{\"rep\":{rep},\"workers\":{workers},\"used\":{used},\"bytes\":{len},\"api_ms\":{api_ms:.4},\"user_s\":{user_s:.6},\"sys_s\":{sys_s:.6},\"cpu_s\":{:.6},\"minflt\":{},\"vm_hwm_kib\":{hwm},\"guard\":{guard}}}",
                    user_s + sys_s,
                    f1 - f0
                );
            }
        }
        "rss" => {
            let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
            assert!(used > 0, "direct route refused during rss check");
            let len = out.len();
            let hwm = vm_hwm_kib();
            drop(out);
            println!(
                "{{\"mode\":\"rss\",\"workers\":{workers},\"used\":{used},\"bytes\":{len},\"vm_hwm_kib\":{hwm}}}"
            );
        }
        _ => {
            eprintln!("unknown mode: {mode}");
            std::process::exit(2);
        }
    }
}
