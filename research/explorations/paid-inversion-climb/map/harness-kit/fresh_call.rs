//! `fresh_call FILE WORKERS [CALLS] [--stdout]`: an optional v2 whole-call child (map/harness.md 3.4).
//!
//! Runs the direct route of `decode_parallel` (the cost map's `10t_direct`) at WORKERS workers,
//! CALLS times (default 1) in this process, through the crate's public benchmark entry
//! `placed::contiguous::decode_direct_within(data, WORKERS, usize::MAX, usize::MAX)`: that is
//! `attempt_budget` wherever the estimate can be reserved (src/placed/contiguous/budget.rs), so
//! it runs on a 4-vCPU VM where `decode_parallel`'s own dispatch never would (it needs
//! `DIRECT_FROM_CORES` = 8 physical cores and an SMT affinity, src/parallel.rs). Every call
//! writes a fresh output: a new `alloc_zeroed` reservation (an mmap), faulted in by the workers.
//!
//! Only the call is timed (`ms`). The drop of the output (`free_ms`), the file read and the
//! hash are outside it. CPU is getrusage(RUSAGE_SELF) around the call: exact, because the
//! workers are joined when the call returns and only this thread runs at either end. A refusal
//! (production fallback) is reported, not timed as a direct call. One JSON line per call on
//! stdout; with `--stdout` the last call's output bytes go to stdout instead and the JSON lines
//! to stderr (an untimed exactness check: `fresh_call F 4 1 --stdout | sha256sum`).
use std::io::Write;
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    // maxrss, ixrss, idrss, isrss, minflt, majflt, nswap, inblock, oublock, msgsnd, msgrcv,
    // nsignals, nvcsw, nivcsw (LP64)
    rest: [i64; 14],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn ru() -> Rusage {
    let mut r = Rusage::default();
    // SAFETY: a plain out-parameter of exactly the LP64 `struct rusage` the kernel writes
    unsafe { getrusage(0, &mut r) };
    r
}

fn tv_ms(tv: [i64; 2]) -> f64 {
    tv[0] as f64 * 1e3 + tv[1] as f64 * 1e-3
}

/// Four independent multiply-rotate lanes over 32-byte chunks, then the tail and the length:
/// several GB/s on one core, so the check costs far less than the call it follows
fn hash(b: &[u8]) -> u64 {
    let mut h = [1u64, 2, 3, 4];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (l, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            let x = u64::from_le_bytes(w.try_into().unwrap());
            *l = (*l ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
        }
    }
    let mut t = b.len() as u64;
    for &x in it.remainder() {
        t = (t ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(13);
    }
    h.iter()
        .fold(t, |a, &l| (a ^ l).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(27))
}

/// `THP_enabled` from /proc/self/status (0 under the driver's inherited PR_SET_THP_DISABLE)
fn thp_enabled() -> i64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("THP_enabled:").map(|v| v.trim().parse().ok()))
                .flatten()
        })
        .unwrap_or(-1)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: fresh_call FILE WORKERS [CALLS] [--stdout]");
        std::process::exit(2);
    }
    let to_stdout = a.iter().any(|x| x == "--stdout");
    let data = std::fs::read(&a[1]).unwrap_or_else(|e| panic!("{}: {e}", a[1]));
    let workers: usize = a[2].parse().expect("WORKERS");
    let calls: usize = a.get(3).filter(|x| *x != "--stdout").map_or(1, |x| x.parse().expect("CALLS"));
    let thp = thp_enabled();
    for call in 0..calls {
        let r0 = ru();
        let t = Instant::now();
        let res = mibz2::placed::contiguous::decode_direct_within(&data, workers, usize::MAX, usize::MAX);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let r1 = ru();
        let (out, fell_back) = res.unwrap_or_else(|e| panic!("decode error: {e}"));
        let h = hash(&out);
        let n = out.len();
        let line = format!(
            "{{\"call\":{call},\"workers\":{workers},\"ms\":{ms:.4},\"user_ms\":{:.3},\"sys_ms\":{:.3},\
             \"minflt\":{},\"majflt\":{},\"nvcsw\":{},\"nivcsw\":{},\"maxrss_kib\":{},\"thp_enabled\":{thp},\
             \"fell_back\":{fell_back},\"out\":{n},\"hash\":\"{h:016x}\"",
            tv_ms(r1.utime) - tv_ms(r0.utime),
            tv_ms(r1.stime) - tv_ms(r0.stime),
            r1.rest[4] - r0.rest[4],
            r1.rest[5] - r0.rest[5],
            r1.rest[12] - r0.rest[12],
            r1.rest[13] - r0.rest[13],
            r1.rest[0],
        );
        let last = call + 1 == calls;
        if to_stdout && last {
            std::io::stdout().lock().write_all(&out).expect("stdout");
        }
        let t = Instant::now();
        drop(out);
        let free_ms = t.elapsed().as_secs_f64() * 1e3;
        let line = format!("{line},\"free_ms\":{free_ms:.4}}}");
        if to_stdout {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
}
