//! Full-buffer Rust decode_parallel (direct contiguous Qbase route with exact fallback)
//! verification and timing driver for open-prebuild-node-skip.
//!
//! Usage:
//!   bench_x4 verify CORPUS COPIES WORKERS
//!   bench_x4 bench  CORPUS COPIES WORKERS WARMUP REPS
use mibz2::placed::contiguous::budget::qwb_attempt_with_fallback;
use std::time::Instant;

fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

fn vmhwm_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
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
    // SAFETY: plain out-parameter matching Linux LP64 struct rusage.
    unsafe { getrusage(0, &mut r) };
    let t = |x: [i64; 2]| x[0] as f64 + x[1] as f64 * 1e-6;
    (t(r.utime), t(r.stime))
}

fn check_malformed_and_edge(corpus: &[u8], workers: usize) {
    // 1. Truncated prefix cases must match serial decode error kind
    for cut in [1usize, 7, 100, corpus.len() / 3, corpus.len() - 1] {
        let slice = &corpus[..corpus.len() - cut];
        let want = mibz2::decode(slice).map_err(|e| std::mem::discriminant(&e.kind));
        let got = qwb_attempt_with_fallback(slice, workers)
            .map(|(v, _)| v)
            .map_err(|e| std::mem::discriminant(&e.kind));
        assert_eq!(got, want, "truncation mismatch cut={cut}");
    }
    // 2. Bit-flipped corruption cases (header, block magic, CRC, payload)
    for at in [0usize, 3, 10, 11, 12, 13, 100, 5000, corpus.len() / 2, corpus.len() - 5] {
        let mut bad = corpus.to_vec();
        bad[at] ^= 0x5A;
        let want = mibz2::decode(&bad).map_err(|e| std::mem::discriminant(&e.kind));
        let got = qwb_attempt_with_fallback(&bad, workers)
            .map(|(v, _)| v)
            .map_err(|e| std::mem::discriminant(&e.kind));
        assert_eq!(got, want, "bit-flip mismatch at={at}");
    }
    // 3. Empty and header-only inputs
    for tiny in [&[][..], b"BZh9", b"not-bz2"] {
        let want = mibz2::decode(tiny).map_err(|e| std::mem::discriminant(&e.kind));
        let got = qwb_attempt_with_fallback(tiny, workers)
            .map(|(v, _)| v)
            .map_err(|e| std::mem::discriminant(&e.kind));
        assert_eq!(got, want, "tiny input mismatch");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mode = a[1].as_str();
    let corpus = std::fs::read(&a[2]).expect("read corpus");
    let copies: usize = a[3].parse().unwrap();
    let workers: usize = a[4].parse().unwrap();

    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&corpus);
    }

    if mode == "verify" {
        let one = mibz2::decode(&corpus).expect("serial decode");
        let (out, used) = qwb_attempt_with_fallback(&data, workers).expect("direct decode");
        assert!(used > 0, "expected direct contiguous route to accept wikidata");
        assert_eq!(out.len(), one.len() * copies, "len mismatch");
        for (idx, chunk) in out.chunks(one.len()).enumerate() {
            assert!(chunk == one.as_slice(), "byte mismatch in copy {idx}");
        }
        check_malformed_and_edge(&corpus, workers);
        println!(
            "VERIFY_OK bytes={} workers={} copies={} malformed_checks=18",
            out.len(),
            used,
            copies
        );
        return;
    }

    if mode == "bench" {
        let warmup: usize = a[5].parse().unwrap();
        let reps: usize = a[6].parse().unwrap();
        let one = mibz2::decode(&corpus).expect("serial decode");
        // Always check one untimed full decode byte-exact before timing
        {
            let (out, used) = qwb_attempt_with_fallback(&data, workers).expect("direct decode");
            assert!(used > 0, "expected direct route");
            assert_eq!(out.len(), one.len() * copies);
            for chunk in out.chunks(one.len()) {
                assert!(chunk == one.as_slice(), "pre-bench byte mismatch");
            }
        }
        drop(one);

        for _ in 0..warmup {
            let (out, used) = qwb_attempt_with_fallback(&data, workers).expect("warmup");
            assert!(used > 0);
            std::hint::black_box(out.len());
            drop(out);
        }

        for rep in 0..reps {
            #[cfg(stage_diag)]
            mibz2::open::stage_diag::reset();
            let f0 = minflt();
            let (u0, s0) = rusage();
            let t0 = Instant::now();
            let (out, used) = qwb_attempt_with_fallback(&data, workers).expect("bench");
            let t1 = Instant::now();
            let (u1, s1) = rusage();
            let f1 = minflt();
            assert!(used > 0);
            let out_len = out.len();
            std::hint::black_box(out[0] ^ out[out_len - 1]);
            drop(out);
            let api_ms = t1.duration_since(t0).as_secs_f64() * 1e3;
            let user_ms = (u1 - u0) * 1e3;
            let sys_ms = (s1 - s0) * 1e3;
            let core_ms = user_ms + sys_ms;
            let hwm = vmhwm_kb();
            #[cfg(stage_diag)]
            let diag = mibz2::open::stage_diag::summary_json();
            #[cfg(not(stage_diag))]
            let diag = String::from("null");
            println!(
                "{{\"rep\":{rep},\"workers\":{workers},\"used\":{used},\"out\":{out_len},\"api_ms\":{api_ms:.3},\"user_ms\":{user_ms:.3},\"sys_ms\":{sys_ms:.3},\"core_ms\":{core_ms:.3},\"minflt\":{},\"vmhwm_kb\":{hwm},\"diag\":{diag}}}",
                f1 - f0
            );
        }
        return;
    }

    panic!("unknown mode: {mode}");
}
