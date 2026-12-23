//! Reuse study, staged only: `reuse_probe ARM WORKERS REPEATS [--expect HASHFILE] FILE...`.
//! One process per arm. A pass decodes every FILE once, in order; pass 0 is the first call(s),
//! passes 1.. the repeats. ARM is any of the letters B (caller-owned destination),
//! S (per-worker scratch and block buffers kept), W (threads kept), P (fresh destination, pages
//! requested in batches), or `0` (all fresh: decode_parallel's direct route). One JSON line.
use mibz2::placed::contiguous::{attempt_kept, Kept};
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
fn usage() -> (f64, f64, i64, i64) {
    let mut r = Usage::default();
    // SAFETY: an out-parameter of the size the kernel writes on LP64
    unsafe { getrusage(0, &mut r) };
    let t = |v: [i64; 2]| v[0] as f64 * 1e3 + v[1] as f64 * 1e-3;
    (t(r.utime), t(r.stime), r.rest[0], r.rest[4])
}
fn hash(b: &[u8]) -> u64 {
    let mut h = [0xcbf2_9ce4_8422_2325u64; 4];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (h, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            *h = (*h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        }
    }
    let mut x = b.len() as u64;
    for v in h.into_iter().chain(it.remainder().iter().map(|&b| b as u64)) {
        x = (x ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
    }
    x
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (arm, workers, repeats) = (a[0].as_str(), a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
    let has = |c| arm.contains(c);
    let files: Vec<Vec<u8>> = a[3..].iter().map(|f| std::fs::read(f).unwrap()).collect();
    let mut dst = Vec::new();
    let mut kept = Kept::default();
    mibz2::wop::ASKED.store(has('P'), std::sync::atomic::Ordering::Relaxed);
    let mut crew = None;
    let mut rows = Vec::new();
    let mut hashes = Vec::new();
    for pass in 0..=repeats {
        let (mut call, mut free, mut user, mut sys, mut flt) = (0.0, 0.0, 0.0, 0.0, 0);
        for (i, data) in files.iter().enumerate() {
            let u = usage();
            let t = Instant::now();
            if has('W') && crew.is_none() {
                crew = Some(mibz2::wop::Crew::new(workers));
            }
            let (own, len) = attempt_kept(
                data,
                workers,
                has('B').then_some(&mut dst),
                has('S').then_some(&mut kept),
                crew.as_ref(),
            )
            .expect("the direct route refused");
            call += t.elapsed().as_secs_f64() * 1e3;
            let v = usage();
            user += v.0 - u.0;
            sys += v.1 - u.1;
            flt += v.3 - u.3;
            let h = hash(match &own {
                Some(v) => v,
                None => &dst[..len],
            });
            if pass == 0 {
                hashes.push(h);
            }
            assert_eq!(h, hashes[i], "pass {pass} file {i}");
            let t = Instant::now();
            drop(own);
            free += t.elapsed().as_secs_f64() * 1e3;
        }
        rows.push(format!("{{\"call_ms\":{call:.3},\"free_ms\":{free:.3},\"user_ms\":{user:.1},\"sys_ms\":{sys:.1},\"minflt\":{flt}}}"));
    }
    let all = hashes.iter().fold(0u64, |x, h| x.rotate_left(7) ^ h);
    println!(
        "{{\"arm\":\"{arm}\",\"workers\":{workers},\"hash\":\"{all:016x}\",\"rss_kb\":{},\"provision_failed\":{},\"passes\":[{}]}}",
        usage().2,
        mibz2::wop::FAILED.load(std::sync::atomic::Ordering::Relaxed),
        rows.join(",")
    );
}
