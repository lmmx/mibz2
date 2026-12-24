//! owned FILE ARM WORKERS [sum]: one fresh `decode_parallel` direct-route call in a new process.
use mibz2::extent;
use std::sync::atomic::Ordering::Relaxed;
extern "C" {
    fn getrusage(who: i32, r: *mut [i64; 18]) -> i32;
}
fn usage() -> [f64; 4] {
    let mut r = [0i64; 18];
    unsafe { getrusage(0, &mut r) };
    [r[0] as f64 * 1e3 + r[1] as f64 / 1e3, r[2] as f64 * 1e3 + r[3] as f64 / 1e3, r[8] as f64, r[4] as f64 / 1024.0]
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let arm = ["P", "H", "O", "V", "R", "G", "A"].iter().position(|x| a[2].starts_with(x)).unwrap();
    extent::ARM.store(arm as u8, Relaxed);
    let workers: usize = a[3].parse().unwrap();
    let u0 = usage();
    let t = std::time::Instant::now();
    let out = mibz2::direct_at(&data, workers);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let u1 = usage();
    let mut ok = if out.is_some() { "some" } else { "refused" };
    if a.get(4).is_some() {
        ok = match (&out, mibz2::decode(&data)) {
            (Some(x), Ok(y)) if *x == y => "exact",
            (Some(_), _) => "WRONG",
            _ => "refused",
        };
    }
    let t = std::time::Instant::now();
    drop(out);
    let free = t.elapsed().as_secs_f64() * 1e3;
    println!("{{\"arm\":\"{}\",\"workers\":{workers},\"ms\":{ms:.3},\"free\":{free:.3},\"user\":{:.1},\"sys\":{:.1},\"flt\":{},\"rss\":{:.1},\"waits\":{},\"wait_ms\":{:.3},\"slowest_ms\":{:.3},\"gave_up\":{},\"admitted\":{},\"out\":\"{ok}\"}}",
        a[2], u1[0]-u0[0], u1[1]-u0[1], u1[2]-u0[2], u1[3], extent::WAITS.load(Relaxed), extent::WAIT_NS.load(Relaxed) as f64/1e6,
        extent::SLOWEST_NS.load(Relaxed) as f64/1e6, extent::GAVE_UP.load(Relaxed) as i64, extent::ADMITTED.load(Relaxed));
}
