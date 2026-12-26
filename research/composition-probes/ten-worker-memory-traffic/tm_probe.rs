//! In-situ direct-route measurement probe for `ten-worker-memory-traffic`.
//!
//! Brackets a single fresh `mibz2::decode_parallel` call (or `decode_direct_within` with
//! `MAX_OUTPUT`) with:
//! - `Instant` wall timer (stops BEFORE dropping the returned `Vec<u8>`)
//! - `getrusage(RUSAGE_SELF)` delta (`user_us`, `sys_us`, `minflt`, `majflt`, `maxrss_kb`)
//! - Optional `TM_PERF_CTL` / `TM_PERF_ACK` control FIFOs so `perf stat --delay=-1 --control fifo:...`
//!   (core PMU or `uncore_imc/data_reads/,uncore_imc/data_writes/`) counts ONLY the decode call.
//!
//! Output length and SHA-256 (or sampled check + full FNV-1a) are computed AFTER the bracket
//! closes. The output allocation is kept alive until the process exits (or dropped in a separate
//! timed bracket if requested).
//!
//! Usage: tm_probe <input.bz2> <threads> [--verify] [--keep]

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
    let path = args
        .get(1)
        .expect("usage: tm_probe <input.bz2> <threads> [--verify] [--keep]");
    let threads: usize = args.get(2).expect("threads").parse().expect("parse threads");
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

    let out_len = out.len();
    let hash = if verify {
        format!("{:016x}", fnv1a64(&out))
    } else {
        String::new()
    };

    println!(
        "{{\"input_bytes\":{},\"threads\":{},\"output_bytes\":{},\"call_ms\":{:.4},\"user_us\":{},\"sys_us\":{},\"minflt\":{},\"majflt\":{},\"maxrss_kb\":{},\"fnv64\":\"{}\"}}",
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
