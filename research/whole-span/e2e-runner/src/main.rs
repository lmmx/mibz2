//! End-to-end exactness, malformed parity, and wall-time runner for `par_fused` (`--features par-fused`)
//! vs `par_fused + split-flatq` (`--features par-fused,split-flatq`).

use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn decode_par_fused_hash(data: &[u8], threads: usize) -> Result<(usize, u64), mibz2::Error> {
    let mut total = 0usize;
    let mut h: u64 = 0xcbf29ce484222325;
    mibz2::pooled::par_fused::decode_into(data, threads, |chunk: &[u8]| {
        total += chunk.len();
        for &b in chunk {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
    })?;
    Ok((total, h))
}

fn decode_par_fused_fast(data: &[u8], threads: usize) -> Result<(usize, u64), mibz2::Error> {
    let mut total = 0usize;
    let mut xor_chk = 0u64;
    mibz2::pooled::par_fused::decode_into(data, threads, |chunk: &[u8]| {
        total += chunk.len();
        if let Some(&first) = chunk.first() {
            xor_chk = xor_chk.wrapping_add(u64::from(first));
        }
        if let Some(&last) = chunk.last() {
            xor_chk = xor_chk.wrapping_add(u64::from(last));
        }
    })?;
    Ok((total, xor_chk))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: split-flatq-e2e <verify|bench|malformed> <path> [threads] [reps]");
        std::process::exit(2);
    }
    let mode = &args[1];
    let path = &args[2];
    let data = fs::read(path).expect("read input");
    match mode.as_str() {
        "verify" => {
            let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            let ref_out = mibz2::decode(&data).expect("ref decode");
            let ref_h = fnv1a_64(&ref_out);
            let (n_pf, h_pf) = decode_par_fused_hash(&data, threads).expect("par_fused decode");
            assert_eq!(n_pf, ref_out.len(), "length mismatch on {}", path);
            assert_eq!(h_pf, ref_h, "hash mismatch on {}", path);
            let (n_1t, h_1t) = decode_par_fused_hash(&data, 1).expect("par_fused 1t decode");
            assert_eq!(n_1t, ref_out.len(), "1t length mismatch on {}", path);
            assert_eq!(h_1t, ref_h, "1t hash mismatch on {}", path);
            println!("OK {} bytes={} fnv64={:#018x}", path, n_pf, h_pf);
        }
        "malformed" => {
            let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            let ref_res = mibz2::decode(&data).map(|v| (v.len(), fnv1a_64(&v)));
            let pf_res = decode_par_fused_hash(&data, threads);
            match (&ref_res, &pf_res) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(a, b, "ok mismatch on {}", path);
                    println!("OK_MATCH {} bytes={}", path, a.0);
                }
                (Err(ea), Err(eb)) => {
                    assert_eq!(ea, eb, "err mismatch on {}: {:?} vs {:?}", path, ea, eb);
                    println!("ERR_MATCH {} err={:?}", path, eb.kind);
                }
                _ => panic!("parity mismatch on {}: ref={:?} pf={:?}", path, ref_res, pf_res),
            }
        }
        "bench" => {
            let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(7);
            // Warmup + verify
            let (n0, chk0) = decode_par_fused_fast(&data, threads).expect("warmup");
            black_box(chk0);
            let mut times = Vec::with_capacity(reps);
            for _ in 0..reps {
                let t0 = Instant::now();
                let (n, chk) = decode_par_fused_fast(&data, threads).expect("bench");
                let dt = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(n, n0);
                black_box(chk);
                times.push(dt);
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med = times[times.len() / 2];
            let min = times[0];
            println!("{:.3}\t{:.3}\t{}", med, min, n0);
        }
        _ => {
            eprintln!("Unknown mode {}", mode);
            std::process::exit(2);
        }
    }
}
