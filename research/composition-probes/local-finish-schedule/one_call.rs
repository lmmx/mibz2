//! `one_call FILE WORKERS CALLS`: fresh direct attempts in one process, one JSON line each:
//! call and free ms, user+sys ms, minor faults, output hash.
use std::time::Instant;
extern "C" {
    fn getrusage(who: i32, r: *mut [i64; 18]) -> i32;
}
fn ru() -> [i64; 18] {
    let mut r = [0i64; 18];
    // SAFETY: the LP64 rusage is 18 words
    unsafe { getrusage(0, &mut r) };
    r
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    for i in 0..a[3].parse::<usize>().unwrap() {
        let r0 = ru();
        let t = Instant::now();
        let (out, used) =
            mibz2::placed::contiguous::budget::staged_attempt(&data, w).expect("direct route");
        let call = t.elapsed().as_secs_f64() * 1e3;
        let r1 = ru();
        let h = out.chunks(8).fold(out.len() as u64, |h, c| {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            (h ^ u64::from_le_bytes(w)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
        });
        let t = Instant::now();
        drop(out);
        let free = t.elapsed().as_secs_f64() * 1e3;
        let ms = |k: usize| (r1[k] - r0[k]) as f64;
        let cpu = (ms(0) + ms(2)) * 1e3 + (ms(1) + ms(3)) / 1e3;
        println!("{{\"call\":{i},\"ms\":{call:.4},\"free\":{free:.4},\"cpu\":{cpu:.3},\"flt\":{},\"used\":{used},\"hash\":\"{h:016x}\"}}", r1[8] - r0[8]);
    }
}
