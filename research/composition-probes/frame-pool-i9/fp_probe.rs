//! The probe of `bench-frame-pool-i9`: one fresh `mibz2::decode_parallel` call in a fresh process.
//!
//! `api_ms` is the call alone, input already in memory, to its returned `Vec` (`ab`'s `api_s`). The
//! same bracket has the process's faults and CPU time and, where `TM_PERF_CTL` and `TM_PERF_ACK`
//! name `perf stat --control` FIFOs, what `perf` counts. The output is hashed, whole and in every
//! run, after the bracket. `anon_huge_kb` is this process's own `AnonHugePages` with the output
//! held and `peak_kb` its `VmHWM`, each -1 where the kernel does not say, which the scorer refuses.
//! (`getrusage`'s peak is kept across `exec`, so on a small file it is the runner's, not this one's.)
//!
//!   fp_probe FILE THREADS             one call
//!   fp_probe FILE THREADS --route     which route that call takes here, and whether it falls back
//!   fp_probe --prespin MS             one spinning thread on each CPU this process may use, as `ab` does
//!
//! From `research/composition-probes/ten-worker-memory-traffic/tm_probe.rs`, whose brackets it keeps.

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
fn rusage() -> (u64, u64, i64, i64) {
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
    )
}

#[cfg(not(unix))]
fn rusage() -> (u64, u64, i64, i64) {
    (0, 0, 0, 0)
}

/// A field of a file of this process's in `/proc/self`, in kB, or -1 if it cannot be read.
fn own_kb(file: &str, field: &str) -> i64 {
    let Ok(s) = fs::read_to_string(format!("/proc/self/{file}")) else {
        return -1;
    };
    s.lines()
        .find_map(|l| l.strip_prefix(field))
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

/// `examples/ab.rs`'s 64-bit hash of a whole output, without its incremental form, so that the
/// registered values are the ones `ab` gave the same files in other runs.
fn ab_hash(out: &[u8]) -> u64 {
    let mut h = [1u64, 2, 3, 4];
    let words = out.chunks_exact(32);
    let tail = words.remainder();
    for w in words {
        for (h, w) in h.iter_mut().zip(w.chunks_exact(8)) {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            *h = (*h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
        }
    }
    let mut x = out.len() as u64;
    for (i, h) in h.iter().enumerate() {
        x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    }
    for &b in tail {
        x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    }
    x
}

/// The route the public call takes here: the workers the direct attempt is given (0 where this
/// machine is not admitted to it), and whether that attempt alone falls back on this input.
fn route(data: &[u8], threads: usize) {
    let workers = mibz2::parallel::whole_output_workers(
        threads,
        mibz2::Kernels::detect(),
        &mibz2::parallel::Machine::here(),
    );
    let (out, fallback) = mibz2::placed::contiguous::decode_direct_within(
        data,
        workers.unwrap_or(threads),
        usize::MAX,
        usize::MAX,
    )
    .expect("decode_direct_within");
    println!(
        "{{\"threads\":{threads},\"workers\":{},\"fallback\":{fallback},\"output_bytes\":{},\"hash\":\"{:016x}\"}}",
        workers.unwrap_or(0),
        out.len(),
        ab_hash(&out),
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let usage = "usage: fp_probe FILE THREADS [--route] | --prespin MS";
    if args.get(1).is_some_and(|a| a == "--prespin") {
        prespin(args[2].parse().expect(usage));
        return;
    }
    let threads: usize = args.get(2).expect(usage).parse().expect(usage);
    let data = fs::read(&args[1]).expect("read input");
    if args.iter().any(|a| a == "--route") {
        route(&data, threads);
        return;
    }
    let mut gate = PerfGate::open();

    let (u0, s0, mf0, jf0) = rusage();
    gate.enable();
    let t0 = Instant::now();
    let out = mibz2::decode_parallel(&data, threads).expect("decode_parallel");
    let api_ns = t0.elapsed().as_nanos() as u64;
    gate.disable();
    let (u1, s1, mf1, jf1) = rusage();
    let peak_kb = own_kb("status", "VmHWM:");

    println!(
        "{{\"threads\":{threads},\"output_bytes\":{},\"api_ms\":{:.4},\"user_us\":{},\"sys_us\":{},\"minflt\":{},\"majflt\":{},\"peak_kb\":{peak_kb},\"anon_huge_kb\":{},\"hash\":\"{:016x}\"}}",
        out.len(),
        api_ns as f64 / 1e6,
        u1.saturating_sub(u0),
        s1.saturating_sub(s0),
        mf1 - mf0,
        jf1 - jf0,
        own_kb("smaps_rollup", "AnonHugePages:"),
        ab_hash(&out),
    );
    // the process ends here and the kernel takes the output back, outside every bracket
    std::mem::forget(out);
}
