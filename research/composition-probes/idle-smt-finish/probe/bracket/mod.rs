//! What both probes share: one decode call between two clock and `getrusage` readings, the state of the
//! machine it ran in, and the pre-spin. Taken from `ten-worker-memory-traffic`'s `tm_probe.rs` (#4104),
//! without its counters, so that the two recipes' times can be compared.

use std::fs;
use std::time::Instant;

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

extern "C" {
    fn getrusage(who: i32, ru: *mut Ru) -> i32;
    fn sched_getaffinity(pid: i32, size: usize, mask: *mut u64) -> i32;
    fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
}

fn rusage() -> Ru {
    let mut ru = Ru::default();
    // SAFETY: `ru` is a writable Linux x86_64 struct rusage that outlives the call; 0 is RUSAGE_SELF.
    let rc = unsafe { getrusage(0, &mut ru) };
    assert_eq!(rc, 0, "getrusage failed");
    ru
}

fn us(s: i64, u: i64) -> i64 {
    s * 1_000_000 + u
}

/// This process's `AnonHugePages` in kB, or -1 if it cannot be read
fn anon_huge_kb() -> i64 {
    let Ok(s) = fs::read_to_string("/proc/self/smaps_rollup") else {
        return -1;
    };
    s.lines()
        .find_map(|l| l.strip_prefix("AnonHugePages:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(-1)
}

/// The CPUs this thread may use
pub fn allowed() -> Vec<usize> {
    let mut mask = [0u64; 16];
    // SAFETY: `mask` is 128 writable bytes and the call is told so; pid 0 is this thread.
    let rc = unsafe { sched_getaffinity(0, std::mem::size_of_val(&mask), mask.as_mut_ptr()) };
    assert!(rc >= 0, "sched_getaffinity failed");
    (0..1024)
        .filter(|c| mask[c / 64] >> (c % 64) & 1 == 1)
        .collect()
}

/// Pins the calling thread to `cpu`; whether the kernel now reports that CPU alone
pub fn pin(cpu: usize) -> bool {
    let mut one = [0u64; 16];
    one[cpu / 64] = 1 << (cpu % 64);
    // SAFETY: `one` is 128 readable bytes naming one CPU; pid 0 is this thread.
    let rc = unsafe { sched_setaffinity(0, std::mem::size_of_val(&one), one.as_ptr()) };
    rc == 0 && allowed() == [cpu]
}

/// Spins every allowed CPU for `ms`, one pinned thread each, so that each run starts from the same clock
pub fn prespin(ms: u64) {
    let cpus = allowed();
    let until = Instant::now() + std::time::Duration::from_millis(ms);
    let spin: Vec<_> = cpus
        .iter()
        .map(|&c| {
            std::thread::spawn(move || {
                let pinned = pin(c);
                while Instant::now() < until {
                    std::hint::spin_loop();
                }
                pinned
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

/// The multiply-xor checksum of `tm_probe.rs`, which made the registered values
fn checksum(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

/// One timed call, its output still held when the memory figures are read and never freed. Returns the
/// fields of its record, without the braces.
pub fn measure<T>(verify: bool, call: impl FnOnce() -> (Vec<u8>, T)) -> (String, T) {
    let a = rusage();
    let t = Instant::now();
    let (out, more) = call();
    let ns = t.elapsed().as_nanos();
    let b = rusage();
    let mut s = format!(
        "\"output_bytes\":{},\"call_ms\":{:.4},\"user_us\":{},\"sys_us\":{},\"minflt\":{},\"majflt\":{},\"nvcsw\":{},\"nivcsw\":{},\"maxrss_kb\":{},\"anon_huge_kb\":{}",
        out.len(),
        ns as f64 / 1e6,
        us(b.ut_s, b.ut_us) - us(a.ut_s, a.ut_us),
        us(b.st_s, b.st_us) - us(a.st_s, a.st_us),
        b.minflt - a.minflt,
        b.majflt - a.majflt,
        b.nvcsw - a.nvcsw,
        b.nivcsw - a.nivcsw,
        b.maxrss,
        anon_huge_kb(),
    );
    if verify {
        s += &format!(",\"fnv64\":\"{:016x}\"", checksum(&out));
    }
    std::mem::forget(out);
    (s, more)
}
