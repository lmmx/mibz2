//! In-situ direct-route measurement probe for `ten-worker-memory-traffic`.
//!
//! Brackets a single fresh `mibz2::decode_parallel` call (or `decode_direct_within` with
//! `MAX_OUTPUT`) with:
//! - `Instant` wall timer (stops BEFORE dropping the returned `Vec<u8>`)
//! - `getrusage(RUSAGE_SELF)` delta (`user_us`, `sys_us`, `minflt`, `majflt`, `maxrss_kb`)
//! - Optional `TM_PERF_CTL` / `TM_PERF_ACK` control FIFOs so `perf stat --delay=-1 --control fifo:...`
//!   (core PMU or `uncore_imc/data_reads/,uncore_imc/data_writes/`) counts ONLY the decode call.
//!
//! Output length and a 64-bit checksum are computed AFTER the bracket
//! closes. The output allocation is kept alive until the process exits (or dropped in a separate
//! timed bracket if requested).
//!
//! `anon_huge_kb` is this process's own `AnonHugePages`, read after the bracket with the output still
//! held; it is -1 when the kernel does not report it, which the scorer refuses.
//!
//! Usage: tm_probe <input.bz2> <threads> [--verify] [--keep]
//!        tm_probe --prespin MS     one spinning thread on each CPU this process may use, as `ab` does

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::time::Instant;

struct PerfGate {
    ctl: Option<fs::File>,
    ack: Option<fs::File>,
}

impl PerfGate {
    fn open() -> Self {
        let ctl = env::var_os("TM_PERF_CTL").map(|p| {
            OpenOptions::new()
                .write(true)
                .open(p)
                .expect("open TM_PERF_CTL")
        });
        let ack = env::var_os("TM_PERF_ACK").map(|p| {
            OpenOptions::new()
                .read(true)
                .open(p)
                .expect("open TM_PERF_ACK")
        });
        Self { ctl, ack }
    }

    fn send(&mut self, msg: &[u8]) {
        if let (Some(ctl), Some(ack)) = (self.ctl.as_mut(), self.ack.as_mut()) {
            ctl.write_all(msg).expect("write perf ctl");
            ctl.flush().expect("flush perf ctl");
            let mut buf = [0u8; 64];
            let n = ack.read(&mut buf).expect("read perf ack");
            assert!(
                buf[..n].starts_with(b"ack"),
                "unexpected perf ack: {:?}",
                &buf[..n]
            );
        }
    }

    fn enable(&mut self) {
        self.send(b"enable\n");
    }

    fn disable(&mut self) {
        self.send(b"disable\n");
    }
}

#[cfg(unix)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Ru {
    ut_s: i64,
    ut_us: i64,
    st_s: i64,
    st_us: i64,
    maxrss: i64,
    ixrss: i64,
    idrss: i64,
    isrss: i64,
    minflt: i64,
    majflt: i64,
    nswap: i64,
    inblock: i64,
    oublock: i64,
    msgsnd: i64,
    msgrcv: i64,
    nsignals: i64,
    nvcsw: i64,
    nivcsw: i64,
}

#[cfg(unix)]
extern "C" {
    fn getrusage(who: i32, ru: *mut Ru) -> i32;
}

#[cfg(unix)]
fn rusage() -> (u64, u64, i64, i64, i64) {
    let mut ru = Ru::default();
    // SAFETY: `ru` is a properly sized, writable Linux x86_64 struct rusage outliving the call.
    // RUSAGE_SELF is 0 on Linux.
    let rc = unsafe { getrusage(0, &mut ru) };
    assert_eq!(rc, 0, "getrusage failed");
    let us = |s: i64, u: i64| (s.max(0) as u64) * 1_000_000 + (u.max(0) as u64);
    (
        us(ru.ut_s, ru.ut_us),
        us(ru.st_s, ru.st_us),
        ru.minflt,
        ru.majflt,
        ru.maxrss,
    )
}

#[cfg(not(unix))]
fn rusage() -> (u64, u64, i64, i64, i64) {
    (0, 0, 0, 0, 0)
}

/// This process's `AnonHugePages` in kB, or -1 if it cannot be read.
fn anon_huge_kb() -> i64 {
    let Ok(s) = fs::read_to_string("/proc/self/smaps_rollup") else {
        return -1;
    };
    s.lines()
        .find_map(|l| l.strip_prefix("AnonHugePages:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(-1)
}

#[cfg(target_os = "linux")]
extern "C" {
    fn sched_getaffinity(pid: i32, size: usize, mask: *mut u64) -> i32;
    fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
}

/// Spins every allowed CPU for `ms`, one pinned thread each, so that each run starts from the same clock.
#[cfg(target_os = "linux")]
fn prespin(ms: u64) {
    let mut mask = [0u64; 16];
    // SAFETY: `mask` is 128 writable bytes and the call is told so; pid 0 is this thread.
    let rc = unsafe { sched_getaffinity(0, std::mem::size_of_val(&mask), mask.as_mut_ptr()) };
    assert!(rc >= 0, "sched_getaffinity failed");
    let cpus: Vec<usize> = (0..1024)
        .filter(|c| mask[c / 64] >> (c % 64) & 1 == 1)
        .collect();
    let until = Instant::now() + std::time::Duration::from_millis(ms);
    let spin: Vec<_> = cpus
        .iter()
        .map(|&c| {
            std::thread::spawn(move || {
                let mut one = [0u64; 16];
                one[c / 64] = 1 << (c % 64);
                // SAFETY: `one` is 128 readable bytes naming a CPU of the inherited mask.
                let rc = unsafe { sched_setaffinity(0, std::mem::size_of_val(&one), one.as_ptr()) };
                while Instant::now() < until {
                    std::hint::spin_loop();
                }
                rc == 0
            })
        })
        .collect();
    let pinned = spin
        .into_iter()
        .map(|t| t.join().unwrap())
        .filter(|&p| p)
        .count();
    println!("{{\"prespin_cpus\":{},\"pinned\":{pinned}}}", cpus.len());
}

#[cfg(not(target_os = "linux"))]
fn prespin(_ms: u64) {}

/// FNV-1a's form with a multiplier of its own (FNV's prime is 0x100_0000_01b3): a checksum to compare
/// with the registered values, which were made by this function.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|a| a == "--prespin") {
        prespin(args[2].parse().expect("parse ms"));
        return;
    }
    let path = args
        .get(1)
        .expect("usage: tm_probe <input.bz2> <threads> [--verify] [--keep]");
    let threads: usize = args
        .get(2)
        .expect("threads")
        .parse()
        .expect("parse threads");
    let verify = args.iter().any(|a| a == "--verify");
    let keep = args.iter().any(|a| a == "--keep");

    let data = fs::read(path).expect("read input");
    let mut gate = PerfGate::open();

    let (u0, s0, mf0, jf0, _) = rusage();
    gate.enable();
    let t0 = Instant::now();
    let out = mibz2::decode_parallel(&data, threads).expect("decode_parallel");
    let elapsed_ns = t0.elapsed().as_nanos() as u64;
    gate.disable();
    let (u1, s1, mf1, jf1, maxrss_kb) = rusage();

    let huge = anon_huge_kb();
    let out_len = out.len();
    let hash = if verify {
        format!("{:016x}", fnv1a64(&out))
    } else {
        String::new()
    };

    println!(
        "{{\"input_bytes\":{},\"threads\":{},\"output_bytes\":{},\"call_ms\":{:.4},\"user_us\":{},\"sys_us\":{},\"minflt\":{},\"majflt\":{},\"maxrss_kb\":{},\"anon_huge_kb\":{huge},\"fnv64\":\"{}\"}}",
        data.len(),
        threads,
        out_len,
        elapsed_ns as f64 / 1e6,
        u1.saturating_sub(u0),
        s1.saturating_sub(s0),
        mf1 - mf0,
        jf1 - jf0,
        maxrss_kb,
        hash,
    );

    if keep {
        std::mem::forget(out);
    }
}
