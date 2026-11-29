// One decode per process: rusage delta (user, sys, minflt, vcsw, ivcsw) around decode_parallel.
use std::time::Instant;
fn ru() -> libc::rusage { unsafe { let mut r: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut r); r } }
fn us(t: libc::timeval) -> f64 { t.tv_sec as f64 * 1e3 + t.tv_usec as f64 / 1e3 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap();
    let r0 = ru(); let w0 = Instant::now();
    let out = mibz2::decode_parallel(&data, t).unwrap();
    let wall = w0.elapsed().as_secs_f64() * 1e3;
    let r1 = ru();
    println!("{{\"t\":{},\"wall\":{:.2},\"user\":{:.2},\"sys\":{:.2},\"minflt\":{},\"vcsw\":{},\"ivcsw\":{},\"out\":{}}}",
        t, wall, us(r1.ru_utime)-us(r0.ru_utime), us(r1.ru_stime)-us(r0.ru_stime),
        r1.ru_minflt - r0.ru_minflt, r1.ru_nvcsw - r0.ru_nvcsw, r1.ru_nivcsw - r0.ru_nivcsw, out.len());
}
