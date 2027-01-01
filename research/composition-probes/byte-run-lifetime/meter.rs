//! Diagnostic only, single calling thread.
#![forbid(unsafe_code)]
use crate::{crc, rle, ErrorKind, Kernels};
use nix::sys::{
    resource::{getrusage, UsageWho},
    time::TimeValLike,
};
use std::{cell::RefCell, hint::black_box, time::Instant};
#[derive(Default, Clone, Copy)]
struct Cost {
    ns: u128,
    u: i64,
    s: i64,
    minor: i64,
    major: i64,
    count: usize,
    bytes: usize,
}
thread_local! {
    static COST: RefCell<[Cost; 16]> = RefCell::new([Cost::default();16]);
    static DATA: RefCell<Vec<Vec<u8>>> = RefCell::new(Vec::new());
    static CAPTURE: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}
const LABELS: [&str; 16] = [
    "acquire", "reserve", "append", "crc", "total", "drop", "copy", "plan", "edited", "touch",
    "zero", "bare", "same", "scan", "fills", "empty",
];
pub fn timed<T>(id: usize, bytes: usize, f: impl FnOnce() -> T) -> T {
    let read = || getrusage(UsageWho::RUSAGE_THREAD).unwrap();
    let a = read();
    let t = Instant::now();
    let x = f();
    let ns = t.elapsed().as_nanos();
    let b = read();
    COST.with(|c| {
        let r = &mut c.borrow_mut()[id];
        r.count += 1;
        r.bytes += bytes;
        r.ns += ns;
        r.u += (b.user_time() - a.user_time()).num_microseconds();
        r.s += (b.system_time() - a.system_time()).num_microseconds();
        r.minor += b.minor_page_faults() - a.minor_page_faults();
        r.major += b.major_page_faults() - a.major_page_faults();
    });
    x
}
pub fn report(tag: &str, i: usize) {
    COST.with(|c| {
        for (name, r) in LABELS.iter().zip(c.take()) {
            if r.count > 0 {
                println!(
                    "{tag},{i},{name},{},{},{},{},{},{},{}",
                    r.count, r.bytes, r.ns, r.u, r.s, r.minor, r.major
                );
            }
        }
    });
}
pub fn expand(x: &[u8], out: &mut Vec<u8>, k: Kernels) -> Result<(), ErrorKind> {
    if CAPTURE.get() {
        DATA.with(|d| d.borrow_mut().push(x.to_vec()));
    }
    let old = out.capacity();
    timed(1, x.len(), || out.reserve(x.len() + 64));
    let pre = out.capacity();
    let res = timed(2, x.len(), || rle::unrle(x, out, k));
    if old != pre || out.capacity() != pre {
        eprintln!("capacity {old} {pre} {} len {}", out.capacity(), out.len());
    }
    res
}
pub fn check(x: &[u8], k: Kernels) -> u32 {
    timed(3, x.len(), || crc::crc32(x, k))
}
pub fn capture() {
    CAPTURE.set(true);
}
pub fn replay(expected: &[u8], rounds: usize) {
    let data = DATA.with(|d| d.take());
    let k = Kernels::detect();
    let mut runs = Vec::new();
    let mut out = Vec::new();
    for i in 0..rounds {
        let mut nrun = 0;
        let mut runbytes = 0;
        let mut input = 0;
        let mut at = 0;
        for x in &data {
            input += x.len();
            let n = timed(7, x.len(), || rle::plan(x, &mut runs, k).unwrap());
            nrun += runs.len();
            runbytes += runs.iter().map(|r| 4 + r.2 as usize).sum::<usize>();
            let y = &expected[at..at + n];
            at += n;
            out.clear();
            out.reserve(n.max(x.len()) + 512);
            // Same hot destination. Rotate which pass gets the first turn.
            for j in 0..6 {
                out.clear();
                match (i + j) % 6 {
                    0 => timed(6, x.len(), || out.extend_from_slice(black_box(x))),
                    1 => timed(8, n, || {
                        let mut p = 0;
                        for &(off, c, e) in &runs {
                            let o = off as usize;
                            out.extend_from_slice(&x[p..o]);
                            out.resize(out.len() + 4 + e as usize, c);
                            p = o + 5;
                        }
                        out.extend_from_slice(&x[p..]);
                    }),
                    2 => timed(11, n, || rle::unrle(x, &mut out, k).unwrap()),
                    3 => timed(12, n, || out.extend_from_slice(black_box(y))),
                    4 => timed(14, runs.len(), || {
                        for &(_, c, e) in &runs {
                            out.resize(out.len() + 4 + e as usize, c);
                        }
                    }),
                    _ => timed(15, 0, || {
                        black_box(&runs);
                    }),
                }
                black_box(&out);
                if matches!((i + j) % 6, 1 | 2) {
                    assert_eq!(out, y);
                }
            }
            timed(13, x.len(), || rle::find_runs(x, &mut runs, k).unwrap());
        }
        assert_eq!(at, expected.len());
        eprintln!(
            "blocks {} pre {input} runs {nrun} filled {runbytes} literals {} post {at}",
            data.len(),
            at - runbytes
        );
        report("micro", i);
    }
}
