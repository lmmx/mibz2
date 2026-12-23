//! `ab FILE WORKERS ROUNDS ARMS`: paired calls of the staged direct route, each into a fresh
//! destination, the arms rotated and reversed by round. One JSON line a call: wall inside the call,
//! user and system CPU, minor faults. Every output is compared with the first arm's.
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru {
    ut: [i64; 2],
    st: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Ru) -> i32;
}
fn ru() -> (f64, f64, i64) {
    let mut r = Ru::default();
    // SAFETY: `Ru` has Linux x86-64's `struct rusage` layout (two timevals and fourteen longs).
    unsafe { getrusage(0, &mut r) };
    let s = |t: [i64; 2]| t[0] as f64 * 1e3 + t[1] as f64 / 1e3;
    (s(r.ut), s(r.st), r.rest[4])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let workers: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let arms: Vec<u32> = a[4].split(',').map(|x| x.parse().unwrap()).collect();
    let want = mibz2::decode_parallel(&data, 4).unwrap();
    for r in 0..=rounds {
        let mut order = arms.clone();
        order.rotate_left(r % arms.len());
        if r / arms.len() % 2 == 1 {
            order.reverse();
        }
        for &arm in &order {
            mibz2::retire::ARM.store(arm, Relaxed);
            let (u0, s0, f0) = ru();
            let t = Instant::now();
            let out = mibz2::decode_direct(&data, workers).expect("direct route");
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let (u1, s1, f1) = ru();
            assert!(out == want, "arm {arm}: output differs");
            if r > 0 {
                println!("{{\"round\":{r},\"arm\":{arm},\"ms\":{ms:.3},\"user\":{:.1},\"sys\":{:.1},\"faults\":{}}}", u1 - u0, s1 - s0, f1 - f0);
            }
        }
    }
}
