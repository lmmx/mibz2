//! Research probe (c4-fresh-output-0543): measure fresh whole output
//! (`decode_direct_within` / `attempt_budget`) vs reusable-output control
//! (`try_decode_into`), with exact `getrusage` (user/sys CPU, minor faults,
//! peak RSS) and outside-the-clock byte parity vs `mibz2::decode`.
//!
//! Usage:
//!   c4_fresh_probe FILE WORKERS ROUNDS [fresh|reuse|both|public] [WARMUP]
//!
//! Outputs TSV lines to stdout (one per round) and a JSON summary to stderr.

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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: {} FILE WORKERS ROUNDS [fresh|reuse|both|public] [WARMUP]", args[0]);
        std::process::exit(2);
    }
    let path = &args[1];
    let workers: usize = args[2].parse().unwrap();
    let rounds: usize = args[3].parse().unwrap();
    let mode = args.get(4).map(String::as_str).unwrap_or("both");
    let warmup: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(2);
    let verify = std::env::var("MIBZ2_PROBE_NO_VERIFY").is_err();

    let data = std::fs::read(path).unwrap();
    let expected = if verify {
        let want = mibz2::decode(&data).unwrap();
        Some((want.len(), fnv1a(&want)))
    } else {
        None
    };

    // Pre-size reusable buffer if needed (outside clock, pre-faulted).
    let mut reuse_buf = if matches!(mode, "reuse" | "both") {
        let len = expected
            .map(|(n, _)| n)
            .unwrap_or_else(|| mibz2::decode(&data).unwrap().len());
        let mut v = vec![0u8; len.max(1)];
        // Touch every page so the reusable control has zero first-touch faults.
        for b in v.iter_mut().step_by(4096) {
            *b = 1;
        }
        if let Some(last) = v.last_mut() {
            *last = 1;
        }
        v
    } else {
        Vec::new()
    };

    let run_fresh = |data: &[u8]| -> (f64, f64, f64, i64, i64, i64, usize, u64, bool) {
        let r0 = rusage();
        let t0 = Instant::now();
        let (out, fb) = mibz2::placed::contiguous::decode_direct_within(
            data,
            workers,
            usize::MAX,
            usize::MAX,
        )
        .unwrap();
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let r1 = rusage();
        let utime = r1.ru_utime.ms() - r0.ru_utime.ms();
        let stime = r1.ru_stime.ms() - r0.ru_stime.ms();
        let minflt = r1.ru_minflt - r0.ru_minflt;
        let maxrss = r1.ru_maxrss;
        let len = out.len();
        let h = if verify { fnv1a(&out) } else { 0 };
        let drop_t0 = Instant::now();
        drop(out);
        let _ = drop_t0;
        let r2 = rusage();
        let nvcsw = r2.ru_nvcsw - r0.ru_nvcsw;
        (wall_ms, utime, stime, minflt, maxrss, nvcsw, len, h, fb)
    };

    let run_public = |data: &[u8]| -> (f64, f64, f64, i64, i64, i64, usize, u64, bool) {
        let r0 = rusage();
        let t0 = Instant::now();
        let out = mibz2::decode_parallel(data, workers).unwrap();
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let r1 = rusage();
        let utime = r1.ru_utime.ms() - r0.ru_utime.ms();
        let stime = r1.ru_stime.ms() - r0.ru_stime.ms();
        let minflt = r1.ru_minflt - r0.ru_minflt;
        let maxrss = r1.ru_maxrss;
        let len = out.len();
        let h = if verify { fnv1a(&out) } else { 0 };
        drop(out);
        let r2 = rusage();
        let nvcsw = r2.ru_nvcsw - r0.ru_nvcsw;
        (wall_ms, utime, stime, minflt, maxrss, nvcsw, len, h, false)
    };

    let run_reuse = |data: &[u8], buf: &mut [u8]| -> (f64, f64, f64, i64, i64, i64, usize, u64, bool) {
        let r0 = rusage();
        let t0 = Instant::now();
        let n = mibz2::placed::contiguous::try_decode_into(data, buf, workers);
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let r1 = rusage();
        let utime = r1.ru_utime.ms() - r0.ru_utime.ms();
        let stime = r1.ru_stime.ms() - r0.ru_stime.ms();
        let minflt = r1.ru_minflt - r0.ru_minflt;
        let maxrss = r1.ru_maxrss;
        let (len, fb) = match n {
            Some(l) => (l, false),
            None => (0, true),
        };
        let h = if verify && !fb { fnv1a(&buf[..len]) } else { 0 };
        let r2 = rusage();
        let nvcsw = r2.ru_nvcsw - r0.ru_nvcsw;
        (wall_ms, utime, stime, minflt, maxrss, nvcsw, len, h, fb)
    };

    for _ in 0..warmup {
        if matches!(mode, "fresh" | "both") {
            let r = run_fresh(&data);
            if let Some((el, eh)) = expected {
                assert_eq!((r.6, r.7), (el, eh), "fresh warmup mismatch");
            }
        }
        if matches!(mode, "reuse" | "both") {
            let r = run_reuse(&data, &mut reuse_buf);
            if let Some((el, eh)) = expected {
                assert_eq!((r.6, r.7), (el, eh), "reuse warmup mismatch");
            }
        }
        if mode == "public" {
            let r = run_public(&data);
            if let Some((el, eh)) = expected {
                assert_eq!((r.6, r.7), (el, eh), "public warmup mismatch");
            }
        }
    }

    println!("mode\tround\twall_ms\tuser_ms\tsys_ms\tminflt\tmaxrss_kb\tnvcsw\tout_len\tfallback\thash");
    for i in 0..rounds {
        let kinds: &[&str] = match mode {
            "fresh" => &["fresh"],
            "reuse" => &["reuse"],
            "public" => &["public"],
            "both" => if i % 2 == 0 { &["fresh", "reuse"] } else { &["reuse", "fresh"] },
            _ => panic!("unknown mode {mode}"),
        };
        for &k in kinds {
            let r = match k {
                "fresh" => run_fresh(&data),
                "reuse" => run_reuse(&data, &mut reuse_buf),
                "public" => run_public(&data),
                _ => unreachable!(),
            };
            if let Some((el, eh)) = expected {
                assert_eq!((r.6, r.7), (el, eh), "{k} round {i} mismatch");
            }
            println!(
                "{k}\t{i}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{:016x}",
                r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.8 as u8, r.7
            );
        }
    }
}
