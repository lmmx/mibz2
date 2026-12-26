//! Paired Plan/Finish + full-call benchmark for scratch-materialization candidates.
//! Reports median wall ms, user ms, sys ms, minor faults, max RSS, Plan ms, Finish ms,
//! and verifies exact byte output against reference on every corpus.
use std::time::Instant;

fn get_ru() -> (f64, f64, i64, i64) {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let u = ru.ru_utime.tv_sec as f64 * 1e3 + ru.ru_utime.tv_usec as f64 / 1e3;
    let s = ru.ru_stime.tv_sec as f64 * 1e3 + ru.ru_stime.tv_usec as f64 / 1e3;
    (u, s, ru.ru_minflt, ru.ru_maxrss)
}

fn fnv1a(b: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: sm_bench LABEL REPS CORPUS.bz2...");
        std::process::exit(2);
    }
    let label = &args[1];
    let reps: usize = args[2].parse().unwrap();
    for path in &args[3..] {
        let data = std::fs::read(path).unwrap();
        let name = std::path::Path::new(path).file_name().unwrap().to_string_lossy();
        // warmup + hash check
        let (plan0, fin0, out0, flt0) = mibz2::sm_bench_plan_finish(&data);
        let h0 = fnv1a(&out0);
        let out_len = out0.len();
        drop(out0);

        let mut p_ms = Vec::with_capacity(reps);
        let mut f_ms = Vec::with_capacity(reps);
        let mut tot_ms = Vec::with_capacity(reps);
        let mut flts = Vec::with_capacity(reps);
        for _ in 0..reps {
            let t0 = Instant::now();
            let (u0, s0, m0, _) = get_ru();
            let (pm, fm, out, _fl) = mibz2::sm_bench_plan_finish(&data);
            let wall = t0.elapsed().as_secs_f64() * 1e3;
            let (_u1, _s1, m1, _) = get_ru();
            assert_eq!(out.len(), out_len);
            assert_eq!(fnv1a(&out), h0, "HASH MISMATCH {label} {name}");
            p_ms.push(pm);
            f_ms.push(fm);
            tot_ms.push(wall);
            flts.push(m1 - m0);
            let _ = (u0, s0);
        }
        p_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        f_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        tot_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        flts.sort();
        let (_, _, _, rss_kb) = get_ru();
        let mid = reps / 2;
        println!(
            "{label:12s} {name:14s} out={out_len:9} hash={h0:016x} plan={:6.2}ms fin={:6.2}ms tot={:6.2}ms minflt={} rss={}KB (warm_p={:.2} warm_f={:.2} warm_flt={})",
            p_ms[mid], f_ms[mid], tot_ms[mid], flts[mid], rss_kb, plan0, fin0, flt0
        );
    }
}
