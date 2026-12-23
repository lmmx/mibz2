//! qbase-wall-budget census driver (staged copies only; see stage.py).
//!
//! usage: qwb CORPUS COPIES WORKERS REPS
//!
//! Concatenates COPIES of CORPUS in memory (as the #3604 driver builds Wikidata x4), checks
//! once that the direct contiguous attempt is accepted and byte-identical to the serial
//! decoder, then runs REPS instrumented attempts and prints one JSON object per rep on
//! stdout: serial phase stamps, every worker event, per-thread schedstat, process minor
//! faults and rusage user/system time across the call.
use mibz2::placed::contiguous::{budget::qwb_attempt, qwb};
use std::time::Instant;

fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}
fn rusage() -> (f64, f64) {
    let mut r = Rusage::default();
    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)
    unsafe { getrusage(0, &mut r) };
    let t = |x: [i64; 2]| x[0] as f64 + x[1] as f64 * 1e-6;
    (t(r.utime), t(r.stime))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let corpus = std::fs::read(&a[1]).unwrap();
    let copies: usize = a[2].parse().unwrap();
    let workers: usize = a[3].parse().unwrap();
    let reps: usize = a[4].parse().unwrap();
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&corpus);
    }
    let one = mibz2::decode(&corpus).unwrap();
    {
        let (out, _) = qwb_attempt(&data, workers).expect("direct attempt refused");
        assert_eq!(out.len(), one.len() * copies);
        for c in out.chunks(one.len()) {
            assert!(c == one.as_slice(), "output differs");
        }
    }
    drop(one);
    for rep in 0..reps {
        qwb::reset();
        let f0 = minflt();
        let (u0, s0) = rusage();
        let t0 = Instant::now();
        let r = qwb_attempt(&data, workers);
        let t1 = Instant::now();
        let (u1, s1) = rusage();
        let f1 = minflt();
        let (out, used) = r.expect("refused");
        let len = out.len();
        drop(out);
        let base = t0;
        let us = |t: Instant| t.duration_since(base).as_nanos() as f64 / 1e3;
        let phases: Vec<String> = qwb::PHASES
            .lock()
            .unwrap()
            .iter()
            .map(|(n, t)| format!("[\"{n}\",{:.1}]", us(*t)))
            .collect();
        let mut threads = Vec::new();
        for th in qwb::ALL.lock().unwrap().iter() {
            let evs: Vec<String> = th
                .evs
                .iter()
                .map(|e| {
                    let m: Vec<String> = e
                        .m
                        .iter()
                        .map(|x| x.map_or("null".into(), |t| format!("{:.1}", us(t))))
                        .collect();
                    format!(
                        "[{},{},{},{},{:.1},{:.1},[{}],{}]",
                        e.kind,
                        e.route,
                        if e.block == u32::MAX { -1i64 } else { e.block as i64 },
                        e.len,
                        us(e.t0),
                        us(e.t1),
                        m.join(","),
                        e.crc
                    )
                })
                .collect();
            threads.push(format!(
                "{{\"worker\":{},\"oncpu_ns\":{},\"runq_ns\":{},\"evs\":[{}]}}",
                th.worker,
                th.sched1.0 - th.sched0.0,
                th.sched1.1 - th.sched0.1,
                evs.join(",")
            ));
        }
        println!(
            "{{\"rep\":{rep},\"workers\":{workers},\"used\":{used},\"copies\":{copies},\"out\":{len},\"api_us\":{:.1},\"user_s\":{:.4},\"sys_s\":{:.4},\"minflt\":{},\"phases\":[{}],\"threads\":[{}]}}",
            us(t1),
            u1 - u0,
            s1 - s0,
            f1 - f0,
            phases.join(","),
            threads.join(",")
        );
    }
}
