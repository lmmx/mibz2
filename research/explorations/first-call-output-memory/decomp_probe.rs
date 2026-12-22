//! Matched direct-route decomposition probe.
//! Usage: decomp_probe <arm> <workers> <file>
//! Arms: D0_fresh, D1_prefault_cold, D2_scratch_sink, D3_timed_fresh, D3_timed_prefault,
//!       D4_reuse, D_fallback, verify
use mibz2::placed::contiguous::budget::{probe_attempt, probe_capacity};
use mibz2::placed::contiguous::MAX_OUTPUT;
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
fn usage() -> (f64, f64, i64, i64, i64) {
    let mut r = Usage::default();
    // SAFETY: plain out-parameter matching Linux LP64 struct rusage.
    unsafe { getrusage(0, &mut r) };
    let t = |v: [i64; 2]| v[0] as f64 * 1e3 + v[1] as f64 * 1e-3;
    (t(r.utime), t(r.stime), r.rest[0], r.rest[4], r.rest[5])
}

fn anon_huge_kib() -> i64 {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("AnonHugePages:")?
                    .split_whitespace()
                    .next()?
                    .parse::<i64>()
                    .ok()
            })
        })
        .unwrap_or(-1)
}

fn hash256(b: &[u8]) -> [u64; 4] {
    let mut h = [
        0xcbf2_9ce4_8422_2325u64,
        0x9e37_79b9_7f4a_7c15u64,
        0xbf58_476d_1ce4_e5b9u64,
        0x94d0_49bb_1331_11ebu64,
    ];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (slot, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            let x = u64::from_le_bytes(w.try_into().unwrap());
            *slot = (*slot ^ x)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(29);
        }
    }
    let rem = it.remainder();
    let mut acc = b.len() as u64;
    for &byte in rem {
        acc = (acc ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(13);
    }
    for slot in &mut h {
        *slot ^= acc;
    }
    h
}

fn fmt_hash(h: [u64; 4]) -> String {
    format!("{:016x}{:016x}{:016x}{:016x}", h[0], h[1], h[2], h[3])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("usage: decomp_probe <arm> <workers> <file>");
        std::process::exit(2);
    }
    let arm = args[0].as_str();
    let workers: usize = args[1].parse().unwrap();
    let file = &args[2];
    let data = std::fs::read(file).expect("read corpus");

    if arm == "verify" {
        let want = mibz2::decode(&data).expect("seq decode");
        let wh = hash256(&want);
        for &(name, mode) in &[
            ("D0_fresh", 0u8),
            ("D1_prefault_cold", 1u8),
            ("D2_scratch_sink", 2u8),
            ("D3_timed_fresh", 3u8),
            ("D3_timed_prefault", 4u8),
        ] {
            let mut pre = if mode == 1 || mode == 4 {
                let cap = probe_capacity(&data, workers).expect("capacity");
                Some(vec![0x5Au8; cap])
            } else {
                None
            };
            let (out, len, wu) = probe_attempt(&data, workers, MAX_OUTPUT, mode, pre.as_mut())
                .unwrap_or_else(|| panic!("{name} refused"));
            assert_eq!(len, want.len(), "{name} length mismatch");
            assert!(wu >= 1, "{name} workers_used={wu}");
            if let Some(buf) = out {
                assert_eq!(hash256(&buf), wh, "{name} hash mismatch");
                assert_eq!(buf.len(), want.len());
            }
        }
        // Verify D4_reuse across 2 passes
        let mut reuse_buf = Vec::new();
        for pass in 0..2 {
            let (_, len, _) = probe_attempt(&data, workers, MAX_OUTPUT, 5, Some(&mut reuse_buf))
                .expect("D4_reuse refused");
            assert_eq!(len, want.len(), "D4_reuse pass {pass} len");
            assert_eq!(hash256(&reuse_buf[..len]), wh, "D4_reuse pass {pass} hash");
        }
        println!(
            "{{\"verify\":\"PASS\",\"file\":\"{file}\",\"len\":{},\"hash\":\"{}\"}}",
            want.len(),
            fmt_hash(wh)
        );
        return;
    }

    if arm == "D_fallback" {
        let u0 = usage();
        let t0 = Instant::now();
        let out = mibz2::decode_parallel_fallback(&data, workers)
            .expect("fallback decode");
        let call_ms = t0.elapsed().as_secs_f64() * 1e3;
        let u1 = usage();
        let huge = anon_huge_kib();
        let h = fmt_hash(hash256(&out));
        let len = out.len();
        let td0 = Instant::now();
        drop(out);
        let drop_ms = td0.elapsed().as_secs_f64() * 1e3;
        println!(
            "{{\"arm\":\"D_fallback\",\"workers\":{workers},\"file\":\"{file}\",\"len\":{len},\"hash\":\"{h}\",\"call_ms\":{call_ms:.3},\"drop_ms\":{drop_ms:.3},\"user_ms\":{:.2},\"sys_ms\":{:.2},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"anon_huge_kib\":{huge}}}",
            u1.0 - u0.0,
            u1.1 - u0.1,
            u1.3 - u0.3,
            u1.4 - u0.4,
            u1.2
        );
        return;
    }

    if arm == "D4_reuse" {
        let mut buf = Vec::new();
        let mut rows = Vec::new();
        for pass in 0..2 {
            let u0 = usage();
            let t0 = Instant::now();
            let (_, len, wu) = probe_attempt(&data, workers, MAX_OUTPUT, 5, Some(&mut buf))
                .expect("D4_reuse refused");
            let call_ms = t0.elapsed().as_secs_f64() * 1e3;
            let u1 = usage();
            let h = fmt_hash(hash256(&buf[..len]));
            let huge = anon_huge_kib();
            rows.push(format!(
                "{{\"arm\":\"D4_reuse\",\"pass\":{pass},\"workers\":{workers},\"file\":\"{file}\",\"len\":{len},\"workers_used\":{wu},\"hash\":\"{h}\",\"call_ms\":{call_ms:.3},\"drop_ms\":0.000,\"user_ms\":{:.2},\"sys_ms\":{:.2},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"anon_huge_kib\":{huge}}}",
                u1.0 - u0.0,
                u1.1 - u0.1,
                u1.3 - u0.3,
                u1.4 - u0.4,
                u1.2
            ));
        }
        for r in rows {
            println!("{r}");
        }
        return;
    }

    let mode = match arm {
        "D0_fresh" => 0u8,
        "D1_prefault_cold" => 1u8,
        "D2_scratch_sink" => 2u8,
        "D3_timed_fresh" => 3u8,
        "D3_timed_prefault" => 4u8,
        _ => panic!("unknown arm: {arm}"),
    };

    let mut pre = if mode == 1 || mode == 4 {
        let cap = probe_capacity(&data, workers).expect("capacity");
        Some(vec![0x5Au8; cap])
    } else {
        None
    };

    let u0 = usage();
    let t0 = Instant::now();
    let (out, len, wu) =
        probe_attempt(&data, workers, MAX_OUTPUT, mode, pre.as_mut()).expect("direct refused");
    let call_ms = t0.elapsed().as_secs_f64() * 1e3;
    let u1 = usage();
    let huge = anon_huge_kib();
    let h = match &out {
        Some(v) => fmt_hash(hash256(v)),
        None => "sink".to_string(),
    };
    let td0 = Instant::now();
    drop(out);
    let drop_ms = td0.elapsed().as_secs_f64() * 1e3;

    let extra = if mode == 3 || mode == 4 {
        format!(",{}", mibz2::decomp_stats::json())
    } else {
        String::new()
    };

    println!(
        "{{\"arm\":\"{arm}\",\"workers\":{workers},\"file\":\"{file}\",\"len\":{len},\"workers_used\":{wu},\"hash\":\"{h}\",\"call_ms\":{call_ms:.3},\"drop_ms\":{drop_ms:.3},\"user_ms\":{:.2},\"sys_ms\":{:.2},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"anon_huge_kib\":{huge}{extra}}}",
        u1.0 - u0.0,
        u1.1 - u0.1,
        u1.3 - u0.3,
        u1.4 - u0.4,
        u1.2
    );
}
