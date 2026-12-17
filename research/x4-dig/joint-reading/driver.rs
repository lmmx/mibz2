//! x4-dig joint-reading driver (research only). Repeat the corpus REPEAT times, decode it once
//! with `mibz2::decode_parallel` (the reference), run one recorded attempt of the direct
//! placement (checked byte for byte), arm the oracle ARM (none|H|F|HF|HFC|C), then time ROUNDS
//! attempts: process user+sys (getrusage) and wall around the call, and the stage timers.
//! Every timed round's output is compared with the reference outside the timed region.
//!
//! usage: jr FILE REPEAT WORKERS ROUNDS ARM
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
    let (file, repeat, workers, rounds, arm) = (
        &a[1],
        a[2].parse::<usize>().unwrap(),
        a[3].parse::<usize>().unwrap(),
        a[4].parse::<usize>().unwrap(),
        a[5].clone(),
    );
    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    let reference = mibz2::decode_parallel(&data, workers).unwrap();
    mibz2::jr::start_recording();
    let (out, w) = mibz2::jr::attempt(&data, workers).expect("attempt accepted");
    let blocks = mibz2::jr::freeze(&arm);
    assert!(out == reference, "attempt differs from the public decoder");
    eprintln!("exact: {} bytes, workers {w}, recorded blocks {blocks}, arm {arm}", out.len());
    drop(out);
    for round in 0..rounds {
        mibz2::jr::reset();
        let r0 = ru();
        let t0 = Instant::now();
        let (out, _) = mibz2::jr::attempt(&data, workers).unwrap();
        let api = t0.elapsed().as_secs_f64();
        let r1 = ru();
        let exact = out == reference;
        assert!(exact, "round {round} output differs");
        drop(out);
        let user = (us(r1.utime) - us(r0.utime)) / 1e3;
        let sys = (us(r1.stime) - us(r0.stime)) / 1e3;
        let mut line = format!(
            "arm {arm} round {round} api_ms {:.2} user_ms {user:.1} sys_ms {sys:.1} core_ms {:.1} exact {exact}",
            api * 1e3,
            user + sys
        );
        for (name, cpu, count) in mibz2::jr::snapshot() {
            line += &format!(" {name}_ms {:.2} {name}_n {count}", cpu as f64 / 1e6);
        }
        println!("{line}");
    }
}
