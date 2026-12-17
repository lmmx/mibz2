//! x4-dig output-program driver (staged copies only). Same measurement as the #3630 `dtwc`
//! driver (rusage around one `attempt_budget` call, fallback charged), plus oracle arms that
//! share one binary: XDIG_ARM = Q | OD1 | OD2 | OB | <prototype arm name>.
//! Oracle arms first run one untimed stashing decode (MODE 1); every arm, including the
//! control Q, runs that same untimed decode so the timed call is paired.
//!
//! Usage: xdig verify CORPUS COPIES WORKERS | xdig bench CORPUS COPIES WORKERS
use mibz2::placed::contiguous::budget::dtwc_decode;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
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

fn timed_mode(arm: &str) -> u8 {
    match arm {
        "Q" => 0,
        "OD1" => 2,
        "OD2" => 3,
        "OB" => 4,
        "OC" => 5,
        "OJ" => 6,
        "OL" => 8,
        _ => 0,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args[1].as_str();
    let corpus = std::fs::read(&args[2]).unwrap();
    let copies: usize = args[3].parse().unwrap();
    let workers: usize = args[4].parse().unwrap();
    let arm = std::env::var("XDIG_ARM").unwrap_or_else(|_| "Q".into());
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&corpus);
    }
    // untimed stashing decode (every arm)
    mibz2::xdig::MODE.store(1, Relaxed);
    let (warm, used) = dtwc_decode(&data, workers).expect("warm decode failed");
    assert!(used > 0, "direct route refused (warm)");
    drop(warm);
    for c in &mibz2::xdig::C {
        c.store(0, Relaxed);
    }
    mibz2::xdig::MODE.store(timed_mode(&arm), Relaxed);
    match mode {
        "verify" => {
            let one = mibz2::decode(&corpus).expect("serial reference failed");
            let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
            assert!(used > 0, "direct route refused");
            assert_eq!(out.len(), one.len() * copies, "output length mismatch");
            for (idx, chunk) in out.chunks(one.len()).enumerate() {
                assert!(chunk == one.as_slice(), "output mismatch at copy {idx}");
            }
            let misses = mibz2::xdig::MISSES.load(Relaxed);
            drop(out);
            // malformed-input parity (normal mode: oracles are timing-only arms)
            mibz2::xdig::MODE.store(0, Relaxed);
            for cut in [1usize, 17, 1024, corpus.len() / 2] {
                let trunc = &corpus[..corpus.len() - cut];
                assert!(mibz2::decode(trunc).is_err());
                assert!(dtwc_decode(trunc, workers).is_err(), "cut {cut} accepted");
            }
            for frac in [8usize, 4, 2] {
                let mut bad = corpus.clone();
                let pos = bad.len() / frac;
                bad[pos] ^= 0x08;
                assert_eq!(dtwc_decode(&bad, workers).is_err(), mibz2::decode(&bad).is_err());
            }
            let mut bad = corpus.clone();
            let pos = bad.len() - 2;
            bad[pos] ^= 0x40;
            assert!(dtwc_decode(&bad, workers).is_err(), "CRC flip accepted");
            println!(
                "{{\"mode\":\"verify\",\"arm\":\"{arm}\",\"ok\":true,\"copies\":{copies},\"workers\":{workers},\"used\":{used},\"bytes\":{},\"oracle_misses\":{misses}}}",
                one.len() * copies
            );
        }
        "bench" => {
            let f0 = minflt();
            let (u0, s0) = rusage();
            let t0 = Instant::now();
            let (out, used) = dtwc_decode(&data, workers).expect("decode failed");
            let api_ms = t0.elapsed().as_secs_f64() * 1e3;
            let (u1, s1) = rusage();
            let f1 = minflt();
            assert!(used > 0, "direct route refused during bench");
            let len = out.len();
            let guard = out[0] ^ out[len / 2] ^ out[len - 1];
            drop(out);
            let misses = mibz2::xdig::MISSES.load(Relaxed);
            let c: Vec<u64> = mibz2::xdig::C.iter().map(|x| x.load(Relaxed)).collect();
            println!(
                "{{\"census\":{c:?},\"arm\":\"{arm}\",\"workers\":{workers},\"used\":{used},\"bytes\":{len},\"api_ms\":{api_ms:.4},\"user_s\":{:.6},\"sys_s\":{:.6},\"cpu_s\":{:.6},\"minflt\":{},\"misses\":{misses},\"guard\":{guard}}}",
                u1 - u0,
                s1 - s0,
                (u1 - u0) + (s1 - s0),
                f1 - f0
            );
        }
        _ => panic!("mode"),
    }
}
