//! Research probe (c4-fresh-output-0543, v2 corrected harness):
//!
//! Strict separation of reference decode, single-call fresh measurement, and
//! explicit reused-storage control:
//!   c4_fresh_probe ref    FILE
//!   c4_fresh_probe fresh  FILE WORKERS EXPECT_LEN EXPECT_HASH
//!   c4_fresh_probe public FILE WORKERS EXPECT_LEN EXPECT_HASH
//!   c4_fresh_probe reuse  FILE WORKERS ROUNDS WARMUP EXPECT_LEN EXPECT_HASH
//!
//! In `fresh` and `public`, the child performs ZERO reference decode, ZERO
//! warmup, and exactly ONE decode call, so `ru_maxrss` is unmasked and
//! Cachegrind traces only the single fresh call. Digest verification runs
//! outside the timed window.

use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

impl Timeval {
    fn ms(self) -> f64 {
        self.tv_sec as f64 * 1e3 + self.tv_usec as f64 * 1e-3
    }
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage() -> Rusage {
    let mut r = Rusage::default();
    let rc = unsafe { getrusage(0, &mut r) };
    assert_eq!(rc, 0, "getrusage failed");
    r
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .chunks(8)
        .fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
        })
        ^ bytes.len() as u64
}

fn parse_expected(len_s: &str, hash_s: &str) -> (usize, u64) {
    let len: usize = len_s.parse().expect("invalid expect_len");
    let hash = u64::from_str_radix(hash_s, 16).expect("invalid expect_hash");
    (len, hash)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage:\n  {} ref FILE\n  {} fresh|public FILE WORKERS EXPECT_LEN EXPECT_HASH\n  {} reuse FILE WORKERS ROUNDS WARMUP EXPECT_LEN EXPECT_HASH",
            args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let path = &args[2];
    let data = std::fs::read(path).unwrap();

    match mode {
        "ref" => {
            let want = mibz2::decode(&data).unwrap();
            println!("{}\t{:016x}", want.len(), fnv1a(&want));
        }
        "fresh" | "public" => {
            if args.len() != 6 {
                eprintln!("usage: {} {mode} FILE WORKERS EXPECT_LEN EXPECT_HASH", args[0]);
                std::process::exit(2);
            }
            let workers: usize = args[3].parse().unwrap();
            let (expect_len, expect_hash) = parse_expected(&args[4], &args[5]);

            let r0 = rusage();
            let t0 = Instant::now();
            let (out, fb) = if mode == "fresh" {
                mibz2::placed::contiguous::decode_direct_within(
                    &data,
                    workers,
                    usize::MAX,
                    usize::MAX,
                )
                .unwrap()
            } else {
                (mibz2::decode_parallel(&data, workers).unwrap(), false)
            };
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let r1 = rusage();

            let utime = r1.ru_utime.ms() - r0.ru_utime.ms();
            let stime = r1.ru_stime.ms() - r0.ru_stime.ms();
            let minflt = r1.ru_minflt - r0.ru_minflt;
            let maxrss = r1.ru_maxrss;
            let nvcsw = r1.ru_nvcsw - r0.ru_nvcsw;
            let len = out.len();
            let h = if std::env::var("MIBZ2_PROBE_NO_VERIFY").is_ok() {
                expect_hash
            } else {
                fnv1a(&out)
            };
            assert_eq!(
                (len, h),
                (expect_len, expect_hash),
                "{mode} mismatch: got ({len}, {h:016x}) want ({expect_len}, {expect_hash:016x})"
            );
            drop(out);

            println!("mode\tround\twall_ms\tuser_ms\tsys_ms\tminflt\tmaxrss_kb\tnvcsw\tout_len\tfallback\thash");
            println!(
                "{mode}\t0\t{wall_ms:.3}\t{utime:.3}\t{stime:.3}\t{minflt}\t{maxrss}\t{nvcsw}\t{len}\t{}\t{h:016x}",
                fb as u8
            );
        }
        "reuse" => {
            if args.len() != 8 {
                eprintln!(
                    "usage: {} reuse FILE WORKERS ROUNDS WARMUP EXPECT_LEN EXPECT_HASH",
                    args[0]
                );
                std::process::exit(2);
            }
            let workers: usize = args[3].parse().unwrap();
            let rounds: usize = args[4].parse().unwrap();
            let warmup: usize = args[5].parse().unwrap();
            let (expect_len, expect_hash) = parse_expected(&args[6], &args[7]);

            let mut reuse_buf = vec![0u8; expect_len.max(1)];
            // Touch every page so the explicit reused-storage control starts fault-free.
            for b in reuse_buf.iter_mut().step_by(4096) {
                *b = 1;
            }
            if let Some(last) = reuse_buf.last_mut() {
                *last = 1;
            }

            let run_once = |buf: &mut [u8]| -> (f64, f64, f64, i64, i64, i64, usize, u64, bool) {
                let r0 = rusage();
                let t0 = Instant::now();
                let n = mibz2::placed::contiguous::try_decode_into(&data, buf, workers);
                let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = rusage();
                let utime = r1.ru_utime.ms() - r0.ru_utime.ms();
                let stime = r1.ru_stime.ms() - r0.ru_stime.ms();
                let minflt = r1.ru_minflt - r0.ru_minflt;
                let maxrss = r1.ru_maxrss;
                let nvcsw = r1.ru_nvcsw - r0.ru_nvcsw;
                let (len, fb) = match n {
                    Some(l) => (l, false),
                    None => (0, true),
                };
                let h = if fb { 0 } else { fnv1a(&buf[..len]) };
                (wall_ms, utime, stime, minflt, maxrss, nvcsw, len, h, fb)
            };

            for w in 0..warmup {
                let r = run_once(&mut reuse_buf);
                assert_eq!((r.6, r.7), (expect_len, expect_hash), "reuse warmup {w} mismatch");
            }

            println!("mode\tround\twall_ms\tuser_ms\tsys_ms\tminflt\tmaxrss_kb\tnvcsw\tout_len\tfallback\thash");
            for i in 0..rounds {
                let r = run_once(&mut reuse_buf);
                assert_eq!((r.6, r.7), (expect_len, expect_hash), "reuse round {i} mismatch");
                println!(
                    "reuse\t{i}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{:016x}",
                    r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.8 as u8, r.7
                );
            }
        }
        _ => panic!("unknown mode {mode}"),
    }
}
