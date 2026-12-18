//! Staged full-buffer `decode_parallel` verification and timing driver for
//! `decoder-composition--open-strip-chain-precollapse`.
//!
//! Modes:
//!   driver verify <wikidata.bz2> <copies> <workers>
//!   driver bench  <wikidata.bz2> <copies> <workers> <reps> <arm_label>
//!
//! No production source edits in the repository; runs only inside disposable staged copies.

use std::time::Instant;

fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

fn vmhwm_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .unwrap_or("0")
                .parse()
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
    // SAFETY: plain LP64 `struct rusage` out-parameter written by libc `getrusage`.
    unsafe { getrusage(0, &mut r) };
    let t = |x: [i64; 2]| x[0] as f64 + x[1] as f64 * 1e-6;
    (t(r.utime), t(r.stime))
}

fn hash64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for chunk in bytes.chunks(8) {
        let mut buf = [0u8; 8];
        buf[..chunk.len()].copy_from_slice(chunk);
        h ^= u64::from_le_bytes(buf);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn decode_direct_or_fallback(data: &[u8], workers: usize) -> Result<Vec<u8>, mibz2::Error> {
    if let Some((out, _)) = mibz2::placed::contiguous::budget::oscp_attempt(data, workers) {
        return Ok(out);
    }
    mibz2::decode_parallel(data, workers)
}

fn check_malformed(sample: &[u8], workers: usize) {
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("not_bz2", b"not a bzip2 stream at all".to_vec()),
        ("header_only", b"BZh9".to_vec()),
        ("trunc_10", sample[..10.min(sample.len())].to_vec()),
        ("trunc_mid", sample[..sample.len() / 2].to_vec()),
        ("trunc_end1", sample[..sample.len().saturating_sub(1)].to_vec()),
        ("trailing", {
            let mut v = sample.to_vec();
            v.extend_from_slice(b"junk");
            v
        }),
    ];
    for (idx, off) in [12usize, sample.len() / 4, sample.len() / 2, sample.len().saturating_sub(8)]
        .into_iter()
        .enumerate()
    {
        if off < sample.len() {
            let mut v = sample.to_vec();
            v[off] ^= 0x24;
            cases.push((
                match idx {
                    0 => "flip_0",
                    1 => "flip_1",
                    2 => "flip_2",
                    _ => "flip_3",
                },
                v,
            ));
        }
    }
    for (name, bad) in &cases {
        let serial = mibz2::decode(bad);
        let par = decode_direct_or_fallback(bad, workers);
        match (serial, par) {
            (Err(es), Err(ep)) => {
                assert_eq!(
                    es.kind,
                    ep.kind,
                    "malformed case {name}: ErrorKind mismatch serial={:?} par={:?}",
                    es.kind,
                    ep.kind
                );
            }
            (Ok(s), Ok(p)) => {
                assert_eq!(s, p, "malformed case {name}: both Ok but bytes differ");
            }
            (s, p) => {
                panic!(
                    "malformed case {name}: status mismatch serial={} par={}",
                    s.is_ok(),
                    p.is_ok()
                );
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: driver <verify|bench> <wikidata.bz2> <copies> <workers> [reps] [label]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let corpus_path = &args[2];
    let copies: usize = args[3].parse().unwrap();
    let workers: usize = args[4].parse().unwrap();

    let corpus = std::fs::read(corpus_path).expect("read corpus");
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&corpus);
    }

    if mode == "verify" {
        let one = mibz2::decode(&corpus).expect("serial decode corpus");
        let (out, used) = mibz2::placed::contiguous::budget::oscp_attempt(&data, workers)
            .expect("Qbase direct contiguous attempt refused on valid Wikidata");
        assert_eq!(out.len(), one.len() * copies, "output length mismatch");
        for (ci, chunk) in out.chunks(one.len()).enumerate() {
            assert!(chunk == one.as_slice(), "copy {ci} output differs from serial decode");
        }
        let first_stream_end = corpus
            .windows(3)
            .enumerate()
            .skip(1)
            .find(|&(_, w)| w == b"BZh")
            .map(|(i, _)| i)
            .unwrap_or(corpus.len());
        check_malformed(&corpus[..first_stream_end], workers);
        println!(
            "VERIFY_OK copies={copies} workers={workers} used={used} out_bytes={} hash={:016x} malformed=11/11",
            out.len(),
            hash64(&one)
        );
        return;
    }

    if mode == "bench" {
        let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
        let label = args.get(6).map(String::as_str).unwrap_or("arm");
        let expected_len: usize = args
            .get(7)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let expected_h: u64 = args
            .get(8)
            .and_then(|s| u64::from_str_radix(s, 16).ok())
            .unwrap_or(0);
        let (check_len, check_h) = {
            let (warm, _) = mibz2::placed::contiguous::budget::oscp_attempt(&data, workers)
                .expect("warmup Qbase direct attempt refused");
            let wl = warm.len();
            let wh = hash64(&warm[..wl / copies]);
            if expected_len != 0 {
                assert_eq!(wl, expected_len, "warmup length mismatch");
            }
            if expected_h != 0 {
                assert_eq!(wh, expected_h, "warmup hash mismatch");
            }
            drop(warm);
            (wl, wh)
        };

        for rep in 0..reps {
            let f0 = minflt();
            let (u0, s0) = rusage();
            let t0 = Instant::now();
            let (out, used) = mibz2::placed::contiguous::budget::oscp_attempt(&data, workers)
                .expect("Qbase direct attempt refused");
            let t1 = Instant::now();
            let (u1, s1) = rusage();
            let f1 = minflt();
            let out_len = out.len();
            assert_eq!(out_len, check_len);
            let h0 = hash64(&out[..check_len / copies]);
            assert_eq!(h0, check_h, "output hash mismatch on rep {rep}");
            drop(out);
            let api_us = t1.duration_since(t0).as_nanos() as f64 / 1e3;
            let user_s = u1 - u0;
            let sys_s = s1 - s0;
            let cpu_ms = (user_s + sys_s) * 1e3;
            let flt = f1 - f0;
            let hwm = vmhwm_kb();
            println!(
                "{{\"arm\":\"{label}\",\"rep\":{rep},\"copies\":{copies},\"workers\":{workers},\"used\":{used},\"out_bytes\":{out_len},\"api_us\":{api_us:.1},\"cpu_ms\":{cpu_ms:.2},\"user_s\":{user_s:.4},\"sys_s\":{sys_s:.4},\"minflt\":{flt},\"vmhwm_kb\":{hwm}}}"
            );
        }
        return;
    }

    eprintln!("unknown mode: {mode}");
    std::process::exit(2);
}
