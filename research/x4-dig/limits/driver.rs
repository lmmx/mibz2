//! x4-core-ms-ledger driver (research only): repeat the compressed corpus `REPEAT` times,
//! check one attempt against the public decoder byte for byte, then time `ROUNDS` attempts of
//! the #3481 direct placement and print, per round, process user/sys/minor-fault deltas around
//! the call and the summed per-stage thread-CPU and wall nanoseconds.
//!
//! usage: ledger FILE REPEAT WORKERS ROUNDS
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tv {
    s: i64,
    us: i64,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru {
    utime: Tv,
    stime: Tv,
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Ru) -> i32;
}
fn ru() -> Ru {
    let mut r = Ru::default();
    // SAFETY: the kernel fills one rusage
    unsafe { getrusage(0, &mut r) };
    r
}
fn us(t: Tv) -> f64 {
    t.s as f64 * 1e6 + t.us as f64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (file, repeat, workers, rounds) = (
        &a[1],
        a[2].parse::<usize>().unwrap(),
        a[3].parse::<usize>().unwrap(),
        a[4].parse::<usize>().unwrap(),
    );
    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    let reference = mibz2::decode_parallel(&data, workers).unwrap();
    let mode: u32 = std::env::var("LIMITS_MODE").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mode0: u32 = std::env::var("LIMITS_MODE").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    if mode0 & mibz2::limits::FRONTCACHE != 0 {
        mibz2::limits::MODE.store(mibz2::limits::FRONTREC, std::sync::atomic::Ordering::Relaxed);
    }
    let (out, w) = mibz2::ledger::attempt(&data, workers).expect("attempt accepted");
    mibz2::limits::MODE.store(0, std::sync::atomic::Ordering::Relaxed);
    let (fb, fr, fs) = mibz2::limits_front::stats();
    if fb > 0 { eprintln!("front cache: {fb} blocks, {fr} records, {fs} huffman symbols"); }
    assert!(out == reference, "attempt differs from the public decoder");
    eprintln!(
        "exact: {} bytes, workers used {w}, compressed {}",
        out.len(),
        data.len()
    );
    drop(out);
    if mode & mibz2::limits::SPELLCOPY != 0 {
        mibz2::limits::REF.set(reference.clone()).unwrap();
    }
    mibz2::limits::MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
    for round in 0..rounds {
        if mode & mibz2::limits::PREPROV != 0 {
            mibz2::limits::ready(mibz2::limits::CAP.load(std::sync::atomic::Ordering::Relaxed));
        }
        mibz2::ledger::reset();
        let r0 = ru();
        let t0 = Instant::now();
        let (out, _) = mibz2::ledger::attempt(&data, workers).unwrap();
        let api = t0.elapsed().as_secs_f64();
        let r1 = ru();
        let n = out.len();
        assert!(out == reference, "timed output differs from the public decoder");
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kib = |k: &str| status.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("0").to_string();
        let smaps = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
        let huge = smaps.lines().find(|l| l.starts_with("AnonHugePages:")).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("0").to_string();
        let t1 = Instant::now();
        drop(out);
        let drop_s = t1.elapsed().as_secs_f64();
        let r2 = ru();
        let user = (us(r1.utime) - us(r0.utime)) / 1e3;
        let sys = (us(r1.stime) - us(r0.stime)) / 1e3;
        let minflt = r1.rest[4] - r0.rest[4];
        let drop_sys = (us(r2.stime) - us(r1.stime)) / 1e3;
        println!(
            "round {round} api_ms {:.2} user_ms {user:.1} sys_ms {sys:.1} minflt {minflt} out {n} drop_ms {:.2} drop_sys_ms {drop_sys:.1} rss_kib {} huge_kib {}",
            api * 1e3,
            drop_s * 1e3,
            kib("VmRSS:"),
            huge
        );
        for (name, cpu, wall, count, bytes) in mibz2::ledger::snapshot() {
            println!(
                "  stage {name:12} cpu_ms {:9.2} wall_ms {:9.2} count {count:6} bytes {bytes}",
                cpu as f64 / 1e6,
                wall as f64 / 1e6
            );
        }
    }
}
