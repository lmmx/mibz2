//! page_install FILE ARM WORKERS [TILE_KIB] [thp|4k] [FAIL] [sum]
//! One fresh call per process: call time, CPU split, faults, installs, and optionally the output's
//! FNV-free check against one-thread `decode`.
use mibz2::install;
use std::sync::atomic::Ordering::Relaxed;
extern "C" {
    fn getrusage(who: i32, r: *mut [i64; 18]) -> i32;
    fn prctl(op: i32, ...) -> i32;
}
fn usage() -> [f64; 4] {
    let mut r = [0i64; 18];
    unsafe { getrusage(0, &mut r) };
    [
        r[0] as f64 * 1e3 + r[1] as f64 / 1e3,
        r[2] as f64 * 1e3 + r[3] as f64 / 1e3,
        r[8] as f64,
        r[4] as f64 / 1024.0,
    ]
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let arm: u8 = match a[2].as_str() {
        "P" => 0,
        "T" => 1,
        "U" => 2,
        "S" => 3,
        "SU" => 4,
        _ => panic!(),
    };
    install::ARM.store(arm, Relaxed);
    let workers: usize = a[3].parse().unwrap();
    let tile: usize = a.get(4).map_or(32, |x| x.parse().unwrap());
    install::TILE_BYTES.store(tile << 10, Relaxed);
    if a.get(5).map_or(true, |x| x == "4k") {
        assert_eq!(unsafe { prctl(41, 1u64, 0u64, 0u64, 0u64) }, 0); // PR_SET_THP_DISABLE
    }
    install::FAIL.store(a.get(6).map_or(0, |x| x.parse().unwrap()), Relaxed);
    let u0 = usage();
    let t = std::time::Instant::now();
    let out = mibz2::direct_at(&data, workers);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let u1 = usage();
    let ok = if a.get(7).is_some() {
        match (&out, mibz2::decode(&data)) {
            (Some(x), Ok(y)) => {
                if *x == y {
                    "exact"
                } else {
                    "WRONG"
                }
            }
            (None, _) => "refused",
            (Some(_), Err(_)) => "ACCEPTED-BAD",
        }
    } else if out.is_some() {
        "some"
    } else {
        "refused"
    };
    println!("{{\"arm\":\"{}\",\"tile\":{tile},\"workers\":{workers},\"ms\":{ms:.3},\"user\":{:.1},\"sys\":{:.1},\"flt\":{},\"rss\":{:.1},\"reg\":{},\"calls\":{},\"mb\":{:.1},\"out\":\"{ok}\"}}",
        a[2], u1[0]-u0[0], u1[1]-u0[1], u1[2]-u0[2], u1[3],
        install::REGISTERED.load(Relaxed), install::CALLS.load(Relaxed), install::INSTALLED.load(Relaxed) as f64/1e6);
}
