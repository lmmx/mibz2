//! Staged only: `edges ARM WORKERS FILE`: one call in this process, one JSON line.
use mibz2::edge::{self, *};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Usage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Usage) -> i32;
}
fn usage() -> (f64, f64, i64) {
    let mut r = Usage::default();
    // SAFETY: an out-parameter of the size the kernel writes on LP64
    unsafe { getrusage(0, &mut r) };
    let t = |v: [i64; 2]| v[0] as f64 * 1e3 + v[1] as f64 * 1e-3;
    (t(r.utime), t(r.stime), r.rest[4])
}
fn hash(b: &[u8]) -> u64 {
    b.chunks(8).fold(b.len() as u64, |h, c| {
        let mut w = [0; 8];
        w[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(w)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    })
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[2]).unwrap();
    let workers: usize = a[1].parse().unwrap();
    if a[0] == "ref" {
        let v = mibz2::decode(&d).unwrap();
        println!("{} {:016x}", v.len(), hash(&v));
        return;
    }
    let arm = ["base", "leak", "own"].iter().position(|x| *x == a[0]).unwrap();
    ARM.store(arm as u8, Relaxed);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                let t = Instant::now();
                while t.elapsed().as_millis() < 100 {
                    std::hint::spin_loop();
                }
            });
        }
    });
    let u = usage();
    let t0 = edge::now();
    let v = mibz2::decode_parallel(&d, workers).unwrap();
    let t1 = edge::now();
    let w = usage();
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let hwm: u64 = s.lines().find_map(|l| l.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse().ok()).unwrap();
    let (len, h) = (v.len(), hash(&v));
    let t2 = edge::now();
    drop(v);
    let t3 = edge::now();
    let ms = |x: u64| x.saturating_sub(t0) as f64 / 1e6;
    let at: Vec<f64> = AT.iter().map(|x| ms(x.load(Relaxed))).collect();
    println!(
        "{{\"arm\":\"{}\",\"wall\":{:.4},\"user\":{:.3},\"sys\":{:.3},\"faults\":{},\"hwm\":{hwm},\"len\":{len},\"hash\":\"{h:016x}\",\"buffers\":{},\"at\":{at:?},\"first_idle\":{:.4},\"last_idle\":{:.4},\"released\":{:.4},\"out_drop\":{:.4}}}",
        a[0], ms(t1), w.0 - u.0, w.1 - u.1, w.2 - u.2, BUFFERS.load(Relaxed),
        ms(FIRST_IDLE.load(Relaxed)), ms(LAST_IDLE.load(Relaxed)), ms(RELEASED.load(Relaxed)), (t3 - t2) as f64 / 1e6
    );
}
