//! Isolated verification and timing driver for zero-outq-transfer.
//!
//! Modes:
//!   verify <file> <workers>  — decode via `zot_decode`, print byte count, workers, LE64 fold, and SHA-256-like hash (or emit raw to stdout if `--raw`)
//!   malformed <file> <workers> — run deterministic truncations, bit flips, and CRC flips, printing exact Debug results
//!   time <file> <workers>    — single timed `zot_decode` call printing JSON with `api_s`, `wall_s`, `user_s`, `sys_s`, `minflt`, `rss_kb`, `bytes`, `workers`, `fold`

use std::env;
use std::fs;
use std::io::Write;
use std::time::Instant;

fn fold_le64(data: &[u8]) -> u64 {
    let mut h = 0u64;
    for chunk in data.chunks_exact(8) {
        h = h.wrapping_add(u64::from_le_bytes(chunk.try_into().unwrap()));
    }
    let rem = data.chunks_exact(8).remainder();
    if !rem.is_empty() {
        let mut last = [0u8; 8];
        last[..rem.len()].copy_from_slice(rem);
        h = h.wrapping_add(u64::from_le_bytes(last));
    }
    h
}

fn rusage_now() -> (f64, f64, i64, i64) {
    #[repr(C)]
    #[derive(Default)]
    struct Timeval {
        tv_sec: i64,
        tv_usec: i64,
    }
    #[repr(C)]
    #[derive(Default)]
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
    unsafe extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut ru = Rusage::default();
    let rc = unsafe { getrusage(0, &mut ru) };
    assert_eq!(rc, 0);
    let u = ru.ru_utime.tv_sec as f64 + ru.ru_utime.tv_usec as f64 * 1e-6;
    let s = ru.ru_stime.tv_sec as f64 + ru.ru_stime.tv_usec as f64 * 1e-6;
    (u, s, ru.ru_minflt, ru.ru_maxrss)
}

fn vm_hwm_kb() -> i64 {
    if let Ok(text) = fs::read_to_string("/proc/self/status") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<i64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: zot_bench <verify|dump|malformed|time> <file> <workers>");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let path = &args[2];
    let workers: usize = args[3].parse().expect("workers");
    let data = fs::read(path).expect("read input");

    match mode {
        "verify" => {
            let (out, used) = mibz2::zot_decode(&data, workers).expect("zot_decode");
            let fold = fold_le64(&out);
            println!("bytes={} workers={} fold={}", out.len(), used, fold);
        }
        "dump" => {
            let (out, _used) = mibz2::zot_decode(&data, workers).expect("zot_decode");
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(&out).expect("write stdout");
        }
        "malformed" => {
            // 5 truncations
            for frac in [1usize, 7, data.len() / 5, data.len() / 2, data.len() - 1] {
                let cut = data.len().saturating_sub(frac);
                let res = mibz2::zot_decode(&data[..cut], workers);
                println!("trunc:{cut}:{:?}", res.map(|(v, _)| v.len()));
            }
            // 24 deterministic bit flips
            let n = data.len();
            for i in 0..24usize {
                let pos = (i * 9973 + 17) % n;
                let mut bad = data.clone();
                bad[pos] ^= 1u8 << (i % 8);
                let res = mibz2::zot_decode(&bad, workers);
                println!("flip:{i}:{pos}:{:?}", res.map(|(v, _)| v.len()));
            }
            // Block CRC flip (bytes 10..14 of first block after BZh9 + 6-byte magic)
            {
                let mut bad = data.clone();
                if bad.len() > 12 {
                    bad[11] ^= 0x01;
                }
                let res = mibz2::zot_decode(&bad, workers);
                println!("block_crc:{:?}", res.map(|(v, _)| v.len()));
            }
            // Stream CRC flip (last 4 bytes)
            {
                let mut bad = data.clone();
                if bad.len() >= 4 {
                    let idx = bad.len() - 2;
                    bad[idx] ^= 0x01;
                }
                let res = mibz2::zot_decode(&bad, workers);
                println!("stream_crc:{:?}", res.map(|(v, _)| v.len()));
            }
        }
        "time" => {
            let t_proc = Instant::now();
            let (u0, s0, f0, _) = rusage_now();
            let t_api = Instant::now();
            let (out, used) = mibz2::zot_decode(&data, workers).expect("zot_decode");
            let api_s = t_api.elapsed().as_secs_f64();
            let (u1, s1, f1, maxrss) = rusage_now();
            let fold = fold_le64(&out);
            let bytes = out.len();
            drop(out);
            let wall_s = t_proc.elapsed().as_secs_f64();
            let hwm = vm_hwm_kb().max(maxrss);
            println!(
                "{{\"api_s\":{:.6},\"wall_s\":{:.6},\"user_s\":{:.6},\"sys_s\":{:.6},\"cpu_s\":{:.6},\"minflt\":{},\"rss_kb\":{},\"bytes\":{},\"workers\":{},\"fold\":{}}}",
                api_s,
                wall_s,
                u1 - u0,
                s1 - s0,
                (u1 - u0) + (s1 - s0),
                f1 - f0,
                hwm,
                bytes,
                used,
                fold,
            );
        }
        _ => {
            eprintln!("unknown mode: {mode}");
            std::process::exit(2);
        }
    }
}
