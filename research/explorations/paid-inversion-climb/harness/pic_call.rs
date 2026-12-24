//! `pic_call FILE WORKERS [EXPECT_LEN]`: one whole-call decode on the direct route in one fresh
//! process (paid-inversion-climb harness), so the output is fresh memory exactly as for a first
//! public `decode_parallel` call. The input is read in full before the timer; the timer covers
//! the call only (the output is dropped after it, as the 0.5.35 cost-map anchor counts it).
//! Prints one JSON line: wall ms, process CPU ms, minor faults, peak RSS KiB, output length and
//! a sampled FNV-1a hash (every 4,093rd byte and the last 64; the decoder's block and stream CRCs
//! guard the rest; full equality is the exactness suite's job, not this timer's).
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

extern "C" {
    fn clock_gettime(clock: i32, tp: *mut Timespec) -> i32;
    fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32;
}

fn cpu_ns() -> u128 {
    let mut t = Timespec::default();
    // CLOCK_PROCESS_CPUTIME_ID = 2: every thread of this process
    assert_eq!(unsafe { clock_gettime(2, &mut t) }, 0);
    t.sec as u128 * 1_000_000_000 + t.nsec as u128
}

/// (minor faults, peak RSS KiB) of this process so far
fn usage() -> (i64, i64) {
    let mut r = [0i64; 18];
    assert_eq!(unsafe { getrusage(0, &mut r) }, 0);
    // ru_utime, ru_stime (two i64 each), then maxrss, ixrss, idrss, isrss, minflt, ...
    (r[8], r[4])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len() >= 3, "usage: pic_call FILE WORKERS [EXPECT_LEN]");
    let data = std::fs::read(&a[1]).unwrap_or_else(|e| panic!("{}: {e}", a[1]));
    let workers: usize = a[2].parse().unwrap();
    let (f0, _) = usage();
    let c0 = cpu_ns();
    let t0 = Instant::now();
    let out = mibz2::pic_direct(&data, workers);
    let wall = t0.elapsed();
    let c1 = cpu_ns();
    let (f1, rss) = usage();
    let (len, hash) = match &out {
        Some(o) => {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            let tail = o.len().saturating_sub(64);
            for (i, &b) in o.iter().enumerate().step_by(4093).chain(o.iter().enumerate().skip(tail)) {
                h = (h ^ (b as u64 ^ i as u64)).wrapping_mul(0x100_0000_01b3);
            }
            (o.len() as i64, format!("{h:016x}"))
        }
        None => (-1, String::new()),
    };
    if let Some(want) = a.get(3) {
        assert_eq!(len, want.parse::<i64>().unwrap(), "output length");
    }
    drop(out);
    println!(
        "{{\"ms\": {:.3}, \"cpu_ms\": {:.3}, \"flt\": {}, \"rss\": {}, \"len\": {}, \"hash\": \"{}\", \"out\": \"{}\"}}",
        wall.as_secs_f64() * 1e3,
        (c1 - c0) as f64 / 1e6,
        f1 - f0,
        rss,
        len,
        hash,
        if len >= 0 { "some" } else { "none" }
    );
}
