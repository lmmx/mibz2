use mibz2::placed::contiguous::decode_whole;
use reuse_output_slab_pool::slab::SlabPool;
use reuse_output_slab_pool::{decode_into_buf, decode_pooled, OutputBuf};
use std::env;
use std::fs;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage_self() -> Rusage {
    let mut ru = Rusage::default();
    // SAFETY: `ru` is a valid aligned `Rusage` struct for `RUSAGE_SELF` (0).
    unsafe {
        getrusage(0, &mut ru);
    }
    ru
}

fn tv_ms(tv: Timeval) -> f64 {
    tv.tv_sec as f64 * 1000.0 + tv.tv_usec as f64 / 1000.0
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn read_proc_kb(path: &str, key: &str) -> u64 {
    let text = fs::read_to_string(path).unwrap_or_default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(v) = num.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

#[derive(Default)]
struct CallMetrics {
    decode_ms: f64,
    drop_ms: f64,
    total_ms: f64,
    minflt: i64,
    utime_ms: f64,
    stime_ms: f64,
    bytes: usize,
    fnv: u64,
    fallback: bool,
    anon_huge_kb: u64,
    lazy_free_kb: u64,
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn median_i64(vals: &[i64]) -> i64 {
    let mut s = vals.to_vec();
    s.sort_unstable();
    let n = s.len();
    if n == 0 {
        0
    } else {
        s[n / 2]
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut corpus = String::new();
    let mut arm = String::new();
    let mut threads: usize = 4;
    let mut calls: usize = 5;
    let mut expected_fnv: Option<u64> = None;
    let mut expected_bytes: Option<usize> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--corpus" => {
                i += 1;
                corpus = args[i].clone();
            }
            "--arm" => {
                i += 1;
                arm = args[i].clone();
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("valid threads");
            }
            "--calls" => {
                i += 1;
                calls = args[i].parse().expect("valid calls");
            }
            "--expected-fnv" => {
                i += 1;
                expected_fnv = Some(u64::from_str_radix(&args[i], 16).expect("hex fnv64"));
            }
            "--expected-bytes" => {
                i += 1;
                expected_bytes = Some(args[i].parse().expect("valid bytes"));
            }
            "--reference" => {
                i += 1;
                let path = &args[i];
                let data = fs::read(path).expect("read corpus");
                let out = mibz2::decode(&data).expect("reference decode");
                println!(
                    "{{\"bytes\":{},\"fnv64\":\"{:016x}\"}}",
                    out.len(),
                    fnv64(&out)
                );
                return;
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    assert!(!corpus.is_empty() && !arm.is_empty(), "usage: --corpus PATH --arm ARM");
    let data = fs::read(&corpus).expect("read corpus");

    let mut results: Vec<CallMetrics> = Vec::with_capacity(calls);

    // Persistent state for reuse arms (created lazily / empty so Call 0 pays full setup)
    let mut ob_4k = OutputBuf::new_4k();
    let mut ob_thp = OutputBuf::new_thp();
    let mut pool_4k_mf = None;
    let mut pool_thp_mf = None;
    let mut pool_thp_warm = None;

    for call_idx in 0..calls {
        let ru0 = rusage_self();
        let t0 = Instant::now();

        let mut cm = CallMetrics::default();

        match arm.as_str() {
            "B0_baseline_par" => {
                let out = mibz2::decode_parallel(&data, threads).expect("B0 decode");
                let dt_dec = t0.elapsed();
                cm.bytes = out.len();
                cm.fnv = fnv64(&out);
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                drop(out);
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "B1_fresh_direct" => {
                let (out, fb) = decode_whole(&data, threads, threads).expect("B1 decode");
                let dt_dec = t0.elapsed();
                cm.bytes = out.len();
                cm.fnv = fnv64(&out);
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                drop(out);
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "O_slice_4k" => {
                let (n, fb) = decode_into_buf(&data, &mut ob_4k, threads).expect("O_slice_4k");
                let dt_dec = t0.elapsed();
                cm.bytes = n;
                cm.fnv = fnv64(ob_4k.as_slice());
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                ob_4k.clear();
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "O_slice_thp" => {
                let (n, fb) = decode_into_buf(&data, &mut ob_thp, threads).expect("O_slice_thp");
                let dt_dec = t0.elapsed();
                cm.bytes = n;
                cm.fnv = fnv64(ob_thp.as_slice());
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                ob_thp.clear();
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "P_slab_4k_madv_free" => {
                let pool = pool_4k_mf.get_or_insert_with(|| SlabPool::new(false, true, 1 << 30));
                let (buf, fb) = decode_pooled(&data, threads, pool).expect("P_slab_4k_madv_free");
                let dt_dec = t0.elapsed();
                cm.bytes = buf.len();
                cm.fnv = fnv64(&buf);
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                drop(buf);
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "P_slab_thp_madv_free" => {
                let pool = pool_thp_mf.get_or_insert_with(|| SlabPool::new(true, true, 1 << 30));
                let (buf, fb) = decode_pooled(&data, threads, pool).expect("P_slab_thp_madv_free");
                let dt_dec = t0.elapsed();
                cm.bytes = buf.len();
                cm.fnv = fnv64(&buf);
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                drop(buf);
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            "P_slab_thp_warm" => {
                let pool = pool_thp_warm.get_or_insert_with(|| SlabPool::new(true, false, 1 << 30));
                let (buf, fb) = decode_pooled(&data, threads, pool).expect("P_slab_thp_warm");
                let dt_dec = t0.elapsed();
                cm.bytes = buf.len();
                cm.fnv = fnv64(&buf);
                cm.fallback = fb;
                cm.anon_huge_kb = read_proc_kb("/proc/self/smaps_rollup", "AnonHugePages:");
                let td0 = Instant::now();
                drop(buf);
                let dt_drop = td0.elapsed();
                cm.decode_ms = dt_dec.as_secs_f64() * 1000.0;
                cm.drop_ms = dt_drop.as_secs_f64() * 1000.0;
                cm.total_ms = cm.decode_ms + cm.drop_ms;
            }
            other => panic!("unknown arm: {other}"),
        }

        let ru1 = rusage_self();
        cm.minflt = ru1.ru_minflt - ru0.ru_minflt;
        cm.utime_ms = tv_ms(ru1.ru_utime) - tv_ms(ru0.ru_utime);
        cm.stime_ms = tv_ms(ru1.ru_stime) - tv_ms(ru0.ru_stime);
        cm.lazy_free_kb = read_proc_kb("/proc/self/smaps_rollup", "LazyFree:");

        if let Some(exp_b) = expected_bytes {
            assert_eq!(cm.bytes, exp_b, "arm {arm} call {call_idx} byte length mismatch");
        }
        if let Some(exp_f) = expected_fnv {
            assert_eq!(cm.fnv, exp_f, "arm {arm} call {call_idx} FNV-64 mismatch");
        }

        results.push(cm);
    }

    let peak_rss_kb = read_proc_kb("/proc/self/status", "VmHWM:");
    let c0 = &results[0];
    let reps = &results[1..];
    let rep_dec_ms: Vec<f64> = reps.iter().map(|r| r.decode_ms).collect();
    let rep_drop_ms: Vec<f64> = reps.iter().map(|r| r.drop_ms).collect();
    let rep_tot_ms: Vec<f64> = reps.iter().map(|r| r.total_ms).collect();
    let rep_minflt: Vec<i64> = reps.iter().map(|r| r.minflt).collect();
    let rep_utime: Vec<f64> = reps.iter().map(|r| r.utime_ms).collect();
    let rep_stime: Vec<f64> = reps.iter().map(|r| r.stime_ms).collect();
    let fallbacks: usize = results.iter().filter(|r| r.fallback).count();
    let last_lazy_free = results.last().map_or(0, |r| r.lazy_free_kb);
    let max_anon_huge = results.iter().map(|r| r.anon_huge_kb).max().unwrap_or(0);

    println!(
        "{{\"arm\":\"{}\",\"threads\":{},\"calls\":{},\"bytes\":{},\"fnv64\":\"{:016x}\",\
         \"call0_decode_ms\":{:.3},\"call0_drop_ms\":{:.3},\"call0_total_ms\":{:.3},\
         \"call0_minflt\":{},\"call0_utime_ms\":{:.3},\"call0_stime_ms\":{:.3},\
         \"repeat_decode_ms\":{:.3},\"repeat_drop_ms\":{:.3},\"repeat_total_ms\":{:.3},\
         \"repeat_minflt\":{},\"repeat_utime_ms\":{:.3},\"repeat_stime_ms\":{:.3},\
         \"repeat_all_minflt\":{:?},\"peak_rss_kb\":{},\"anon_huge_kb\":{},\"lazy_free_kb\":{},\
         \"fallbacks\":{}}}",
        arm,
        threads,
        calls,
        c0.bytes,
        c0.fnv,
        c0.decode_ms,
        c0.drop_ms,
        c0.total_ms,
        c0.minflt,
        c0.utime_ms,
        c0.stime_ms,
        median(&rep_dec_ms),
        median(&rep_drop_ms),
        median(&rep_tot_ms),
        median_i64(&rep_minflt),
        median(&rep_utime),
        median(&rep_stime),
        rep_minflt,
        peak_rss_kb,
        max_anon_huge,
        last_lazy_free,
        fallbacks,
    );
}
