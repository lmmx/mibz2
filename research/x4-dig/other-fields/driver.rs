//! x4-dig other-fields driver (research only). usage: x4 FILE REPEAT WORKERS ROUNDS
//! Checks one attempt against mibz2::decode byte for byte, then prints per round the
//! process user/sys/minflt deltas around the direct whole-output call and its wall.
use std::time::Instant;
#[repr(C)] #[derive(Default, Clone, Copy)] struct Tv { s: i64, us: i64 }
#[repr(C)] #[derive(Default, Clone, Copy)] struct Ru { utime: Tv, stime: Tv, rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, r: *mut Ru) -> i32; }
fn ru() -> Ru { let mut r = Ru::default(); unsafe { getrusage(0, &mut r) }; r }
fn us(t: Tv) -> f64 { t.s as f64 * 1e6 + t.us as f64 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (file, repeat, workers, rounds) = (&a[1], a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap(), a[4].parse::<usize>().unwrap());
    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    let reference = mibz2::decode(&data).unwrap();
    let out = mibz2::research_attempt(&data, workers).expect("attempt accepted");
    assert!(out == reference, "attempt differs from mibz2::decode");
    eprintln!("exact: {} bytes", out.len());
    drop((out, reference));
    for round in 0..rounds {
        mibz2::research_hook_reset();
        let r0 = ru();
        let t0 = Instant::now();
        let out = mibz2::research_attempt(&data, workers).unwrap();
        let api = t0.elapsed().as_secs_f64();
        let r1 = ru();
        let n = out.len();
        let user = (us(r1.utime) - us(r0.utime)) / 1e3;
        let sys = (us(r1.stime) - us(r0.stime)) / 1e3;
        let minflt = r1.rest[4] - r0.rest[4];
        println!("round {round} api_ms {:.2} user_ms {user:.1} sys_ms {sys:.1} core_ms {:.1} minflt {minflt} out {n} {}", api * 1e3, user + sys, mibz2::research_hook_report());
        drop(out);
    }
}
