//! The busy-neighbours run's driver (README.md). It uses public items only, so it builds in the unmodified release.
//!
//! `bn_driver FILE THREADS CALLS OUT_BYTES [WORKERS]`: the in-memory reader asked for THREADS, one hashed and untimed pass and then
//! CALLS timed ones, a JSON line each with the process's processor time, its wall and the decoder the release's dispatch chose.
//! WORKERS chooses it in place of the dispatch (0 is the stream decoder), for a rehearsal on another machine.
//! `bn_driver routes` prints what the dispatch chooses on an i9-10900K for each THREADS:PROCESSORS:CORES given.
use mibz2::parallel::{pool_workers, Machine, Topology};
use mibz2::Kernels;
use std::io::BufRead;

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
extern "C" {
    fn clock_gettime(clock: i32, at: *mut Timespec) -> i32;
}

/// Nanoseconds: clock 1 is `CLOCK_MONOTONIC`, 2 `CLOCK_PROCESS_CPUTIME_ID`, every thread's
fn clock(which: i32) -> i64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is a valid `struct timespec` of 64-bit Linux, and lives across the call
    assert_eq!(unsafe { clock_gettime(which, &mut t) }, 0, "clock_gettime");
    t.sec * 1_000_000_000 + t.nsec
}

fn name(workers: Option<usize>) -> String {
    workers.map_or("stream".into(), |w| format!("pool {w}"))
}

/// Every byte hashed, or one a cache line
fn read<R: BufRead>(mut r: R, whole: bool) -> (u64, u64) {
    let (mut bytes, mut h) = (0u64, 0xcbf2_9ce4_8422_2325u64);
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            return (bytes, h);
        }
        let step = if whole { 1 } else { 64 };
        h = b.iter().step_by(step).fold(h, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3));
        bytes += n as u64;
        r.consume(n);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "routes" {
        for spec in &a[2..] {
            let v: Vec<usize> = spec.split(':').map(|x| x.parse().unwrap()).collect();
            let mut m = Machine::of(10, 2, 20 << 20);
            m.target = Some(Topology { phys: v[2], logical: v[1], l3: 20 << 20 });
            println!("{spec} {}", name(pool_workers(v[0], Kernels::detect(), &m)));
        }
        return;
    }
    let data: &'static [u8] = std::fs::read(&a[1]).expect("the file").leak();
    let (threads, calls, want): (usize, usize, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let forced: Option<Option<usize>> = a.get(5).map(|w| Some(w.parse().unwrap()).filter(|&w| w > 0));
    let route = name(forced.unwrap_or_else(|| pool_workers(threads, Kernels::detect(), &Machine::here())));
    let open = || match forced {
        None => mibz2::BzReader::parallel_in_memory(data, threads),
        Some(workers) => mibz2::BzReader::parallel_in_memory_as(data, threads, workers),
    };
    let (bytes, hash) = read(open(), true);
    assert_eq!(bytes, want, "output length");
    for _ in 0..calls {
        let (c0, t0) = (clock(2), clock(1));
        let (bytes, sum) = read(open(), false);
        let (t1, c1) = (clock(1), clock(2));
        std::hint::black_box(sum);
        assert_eq!(bytes, want, "output length");
        println!("{{\"ms\":{:.6},\"cpu\":{:.6},\"route\":\"{route}\",\"hash\":\"{hash:016x}\"}}", (t1 - t0) as f64 / 1e6, (c1 - c0) as f64 / 1e6);
    }
}
