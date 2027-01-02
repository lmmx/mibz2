// lp FILE THREADS WORKERS REPS : in-memory lent reader with exactly WORKERS background workers
use std::{io::BufRead, sync::Arc, time::Instant};
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru {
    t: [i64; 4],
    r: [i64; 14],
}
extern "C" {
    fn getrusage(w: i32, r: *mut Ru) -> i32;
}
fn ru() -> Ru {
    let mut r = Ru::default();
    unsafe { getrusage(0, &mut r) };
    r
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d: Arc<[u8]> = Arc::from(std::fs::read(&a[1]).unwrap());
    let (t, w, n): (usize, usize, usize) = (
        a[2].parse().unwrap(),
        a[3].parse().unwrap(),
        a[4].parse().unwrap(),
    );
    for _ in 0..n {
        let (r0, t0) = (ru(), Instant::now());
        let mut r = mibz2::BzReader::parallel_in_memory_as(d.clone(), t, Some(w));
        let (mut h, mut len) = ([1u64, 2, 3, 4], 0usize);
        loop {
            let b = r.fill_buf().unwrap();
            if b.is_empty() {
                break;
            }
            for c in b.chunks_exact(32) {
                for i in 0..4 {
                    h[i] = (h[i] ^ u64::from_le_bytes(c[i * 8..i * 8 + 8].try_into().unwrap()))
                        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                        .rotate_left(31);
                }
            }
            let k = b.len();
            len += k;
            r.consume(k);
        }
        let last = t0.elapsed().as_secs_f64() * 1e3;
        drop(r);
        let all = t0.elapsed().as_secs_f64() * 1e3;
        let r1 = ru();
        let us = |i: usize| {
            (r1.t[i * 2] - r0.t[i * 2]) as f64 * 1e3
                + (r1.t[i * 2 + 1] - r0.t[i * 2 + 1]) as f64 / 1e3
        };
        println!("{{\"wall\":{all:.3},\"last\":{last:.3},\"user\":{:.3},\"sys\":{:.3},\"flt\":{},\"rss\":{},\"len\":{len},\"h\":\"{:x}\"}}", us(0), us(1), r1.r[4]-r0.r[4], r1.r[0], h[0]^h[1]^h[2]^h[3]);
    }
}
