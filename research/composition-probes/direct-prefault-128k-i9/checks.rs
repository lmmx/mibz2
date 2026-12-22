//! Verification binary for `bench-direct-prefault-128k-i9` (research staging only).
//!
//! Subcommands:
//!   checks exact <path>...     exact byte/CRC parity across arms 0/1/2 + provision checks
//!   checks reuse <path>...     prove `try_decode_into` issues 0 madvise calls under arms 1 and 2
//!   checks refusal <path>      run arms 1/2 under LD_PRELOAD refuse_madvise.so and verify fallback
//!   checks mutants <path> <n>  seeded malformed-input parity across arms 0/1/2 vs `mibz2::decode`
//!   checks single <arm> <path> single decode for RLIMIT_AS or Docker cgroup v2 memory-limit runs

use mibz2::prov128;
use std::fs;
use std::sync::atomic::Ordering::Relaxed;

fn fnv1a_64(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn peak_rss_kib() -> Option<u64> {
    fs::read_to_string("/proc/self/status").ok()?.lines().find_map(|l| {
        l.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse().ok()
    })
}

fn arm_id(name: &str) -> u8 {
    match name {
        "direct-plain" | "0" => 0,
        "direct-mpw-block" | "1" => 1,
        "direct-mpw-128k" | "2" => 2,
        other => panic!("unknown arm: {other}"),
    }
}

fn arm_name(mode: u8) -> &'static str {
    match mode {
        0 => "direct-plain",
        1 => "direct-mpw-block",
        2 => "direct-mpw-128k",
        _ => "unknown",
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("");
    let workers: usize = std::env::var("PROV128_FORCE_WORKERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);

    match cmd {
        "exact" => {
            for path in &args[2..] {
                let data = fs::read(path).expect("read corpus");
                let ref_out = mibz2::decode(&data).expect("reference mibz2::decode");
                let ref_hash = fnv1a_64(&ref_out);
                let mut calls = [0u64; 3];
                let mut bytes = [0u64; 3];
                let mut direct = [false; 3];
                for mode in [0u8, 1u8, 2u8] {
                    prov128::reset_counters();
                    prov128::ARM.store(mode, Relaxed);
                    let got = mibz2::decode_parallel(&data, workers).expect("decode_parallel");
                    assert_eq!(got.len(), ref_out.len(), "len mismatch {path} arm={mode}");
                    assert_eq!(fnv1a_64(&got), ref_hash, "hash mismatch {path} arm={mode}");
                    assert!(got == ref_out, "byte mismatch {path} arm={mode}");
                    calls[mode as usize] = prov128::CALLS.load(Relaxed);
                    bytes[mode as usize] = prov128::BYTES.load(Relaxed);
                    direct[mode as usize] = prov128::DIRECT.load(Relaxed);
                    assert_eq!(calls[0], 0, "direct-plain called madvise on {path}");
                    assert_eq!(prov128::FAILED.load(Relaxed), 0, "unexpected failure on {path} arm={mode}");
                }
                println!(
                    "exact PASS {path} out={} hash={ref_hash} direct={direct:?} calls={calls:?} bytes={bytes:?}",
                    ref_out.len()
                );
            }
        }
        "reuse" => {
            for path in &args[2..] {
                let data = fs::read(path).expect("read corpus");
                let ref_out = mibz2::decode(&data).expect("reference mibz2::decode");
                let ref_hash = fnv1a_64(&ref_out);
                let mut dst = vec![0u8; ref_out.len() + (4 << 20)];
                for mode in [1u8, 2u8] {
                    for pass in 0..3 {
                        prov128::reset_counters();
                        prov128::ARM.store(mode, Relaxed);
                        let n = mibz2::placed::contiguous::try_decode_into(&data, &mut dst, workers)
                            .expect("try_decode_into must accept direct corpus");
                        assert_eq!(n, ref_out.len(), "reuse len mismatch {path} arm={mode} pass={pass}");
                        assert_eq!(fnv1a_64(&dst[..n]), ref_hash, "reuse hash mismatch {path} arm={mode} pass={pass}");
                        assert_eq!(
                            prov128::CALLS.load(Relaxed),
                            0,
                            "try_decode_into issued madvise on {path} arm={mode} pass={pass}"
                        );
                        assert_eq!(
                            prov128::BYTES.load(Relaxed),
                            0,
                            "try_decode_into provisioned bytes on {path} arm={mode} pass={pass}"
                        );
                    }
                }
                println!("reuse PASS {path} out={} hash={ref_hash} calls=0 bytes=0 (arms 1,2 x 3 passes)", ref_out.len());
            }
        }
        "refusal" => {
            let path = &args[2];
            let data = fs::read(path).expect("read corpus");
            let ref_out = mibz2::decode(&data).expect("reference mibz2::decode");
            let ref_hash = fnv1a_64(&ref_out);
            let label = std::env::var("REFUSAL_LABEL").unwrap_or_else(|_| "refusal".into());
            for mode in [1u8, 2u8] {
                prov128::reset_counters();
                prov128::ARM.store(mode, Relaxed);
                let got = mibz2::decode_parallel(&data, workers).expect("decode_parallel under refusal");
                assert_eq!(got.len(), ref_out.len(), "refusal len mismatch");
                assert_eq!(fnv1a_64(&got), ref_hash, "refusal hash mismatch");
                assert!(got == ref_out, "refusal byte mismatch");
                let calls = prov128::CALLS.load(Relaxed);
                let bytes = prov128::BYTES.load(Relaxed);
                let failed = prov128::FAILED.load(Relaxed);
                let errno = prov128::ERRNO.load(Relaxed);
                let unsup = prov128::UNSUPPORTED.load(Relaxed);
                assert!(failed > 0, "expected >=1 refused madvise call in {label} arm={mode}");
                println!(
                    "refusal PASS {label} arm={} out={} hash={ref_hash} calls={calls} bytes={bytes} failed={failed} errno={errno} unsupported={unsup}",
                    arm_name(mode),
                    got.len()
                );
            }
        }
        "mutants" => {
            let path = &args[2];
            let count: usize = args[3].parse().expect("mutant count");
            let base = fs::read(path).expect("read seed corpus");
            let mut rng: u64 = 0x9e3779b97f4a7c15;
            let mut next = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            let mut ok_count = 0usize;
            let mut err_count = 0usize;
            let mut total_calls = [0u64; 3];
            for i in 0..count {
                let mut m = base.clone();
                let kind = next() % 4;
                if kind == 0 && m.len() > 16 {
                    let cut = (next() as usize) % m.len();
                    m.truncate(cut);
                } else if kind == 1 && !m.is_empty() {
                    let flips = 1 + ((next() as usize) % 4);
                    for _ in 0..flips {
                        let idx = (next() as usize) % m.len();
                        m[idx] ^= 1u8 << (next() % 8);
                    }
                } else if kind == 2 && m.len() > 32 {
                    let a = (next() as usize) % (m.len() - 8);
                    let b = (next() as usize) % (m.len() - 8);
                    m[a] = m[b];
                } else {
                    m.extend_from_slice(&next().to_le_bytes());
                }
                let ref_res = mibz2::decode_parallel(&m, 1);
                let want_err = ref_res.as_ref().err().map(|e| e.to_string());
                let want_bytes = ref_res.ok();
                for mode in [0u8, 1u8, 2u8] {
                    prov128::reset_counters();
                    prov128::ARM.store(mode, Relaxed);
                    let got = mibz2::decode_parallel(&m, workers);
                    match (&want_bytes, &want_err, got) {
                        (Some(wb), None, Ok(gb)) => {
                            assert_eq!(gb, *wb, "mutant {i} ok bytes mismatch arm={mode}");
                        }
                        (None, Some(we), Err(e)) => {
                            assert_eq!(
                                e.to_string(),
                                *we,
                                "mutant {i} err string mismatch arm={mode}: got={e} want={we}"
                            );
                        }
                        (w, _, g) => panic!(
                            "mutant {i} status mismatch arm={mode}: ref_ok={} got_ok={}",
                            w.is_some(),
                            g.is_ok()
                        ),
                    }
                    total_calls[mode as usize] += prov128::CALLS.load(Relaxed);
                }
                if want_bytes.is_some() {
                    ok_count += 1;
                } else {
                    err_count += 1;
                }
            }
            assert_eq!(total_calls[0], 0, "plain arm called madvise during mutants");
            println!(
                "mutants PASS {path} total={count} ok={ok_count} err={err_count} calls={total_calls:?}"
            );
        }
        "targeted" => {
            // Deterministic targeted malformed cases for large (>16 MiB) streams so block/128k
            // madvise actually executes on malformed inputs before discarding on late failure.
            let path = &args[2];
            let base = fs::read(path).expect("read large seed corpus");
            let n = base.len();
            assert!(n > 256, "corpus too small for targeted cases");
            let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();

            let mut c = base.clone(); c[0] ^= 0x01; cases.push(("header_magic_flip", c));
            let mut c = base.clone(); c[3] ^= 0x01; cases.push(("header_level_flip", c));
            let mut c = base.clone(); c[4] ^= 0x80; cases.push(("block0_magic_flip", c));
            let mut c = base.clone(); c[n / 4] ^= 0x40; cases.push(("quarter_payload_flip", c));
            let mut c = base.clone(); c[n / 2] ^= 0x20; cases.push(("mid_payload_flip", c));
            let mut c = base.clone(); c[(3 * n) / 4] ^= 0x10; cases.push(("late_quarter_payload_flip", c));
            let mut c = base.clone(); c[n - 20] ^= 0x08; cases.push(("near_end_payload_flip", c));
            let mut c = base.clone(); c[n - 8] ^= 0x04; cases.push(("late_crc_or_tail_flip", c));
            let mut c = base.clone(); c[n - 3] ^= 0x02; cases.push(("combined_crc_flip", c));
            let mut c = base.clone(); c[n - 1] ^= 0x01; cases.push(("final_byte_flip", c));
            let mut c = base.clone(); c.truncate(n / 2); cases.push(("truncate_half", c));
            let mut c = base.clone(); c.truncate((9 * n) / 10); cases.push(("truncate_90pct", c));
            let mut c = base.clone(); c.truncate(n - 16); cases.push(("truncate_minus_16", c));
            let mut c = base.clone(); c.truncate(n - 1); cases.push(("truncate_minus_1", c));
            let mut c = base.clone(); c.extend_from_slice(b"GARBAGE!"); cases.push(("trailing_garbage", c));
            let mut c = base.clone(); c.extend_from_slice(&base[..128]); cases.push(("trailing_partial_stream", c));

            let mut total_calls = [0u64; 3];
            let mut ok_count = 0usize;
            let mut err_count = 0usize;
            for (label, m) in cases {
                let ref_res = mibz2::decode_parallel(&m, 1);
                let want_err = ref_res.as_ref().err().map(|e| e.to_string());
                let want_bytes = ref_res.ok();
                let mut calls = [0u64; 3];
                for mode in [0u8, 1u8, 2u8] {
                    prov128::reset_counters();
                    prov128::ARM.store(mode, Relaxed);
                    let got = mibz2::decode_parallel(&m, workers);
                    match (&want_bytes, &want_err, got) {
                        (Some(wb), None, Ok(gb)) => {
                            assert_eq!(gb.len(), wb.len(), "{label} len mismatch arm={mode}");
                            assert_eq!(fnv1a_64(&gb), fnv1a_64(wb), "{label} hash mismatch arm={mode}");
                        }
                        (None, Some(we), Err(e)) => {
                            assert_eq!(
                                e.to_string(),
                                *we,
                                "{label} err mismatch arm={mode}: got={e} want={we}"
                            );
                        }
                        (w, _, g) => panic!(
                            "{label} status mismatch arm={mode}: ref_ok={} got_ok={}",
                            w.is_some(),
                            g.is_ok()
                        ),
                    }
                    calls[mode as usize] = prov128::CALLS.load(Relaxed);
                    total_calls[mode as usize] += calls[mode as usize];
                }
                if want_bytes.is_some() {
                    ok_count += 1;
                } else {
                    err_count += 1;
                }
                println!(
                    "targeted case={label} status={} calls={calls:?}",
                    if want_bytes.is_some() { "OK" } else { "ERR" }
                );
            }
            assert_eq!(total_calls[0], 0, "plain arm called madvise during targeted mutants");
            assert!(total_calls[1] > 0, "block arm did not invoke madvise on large malformed corpus {path}");
            assert!(total_calls[2] > 0, "128k arm did not invoke madvise on large malformed corpus {path}");
            println!(
                "targeted PASS {path} total={} ok={ok_count} err={err_count} calls={total_calls:?}",
                ok_count + err_count
            );
        }
        "single" => {
            let mode = arm_id(&args[2]);
            let path = &args[3];
            let data = fs::read(path).expect("read corpus");
            prov128::reset_counters();
            prov128::ARM.store(mode, Relaxed);
            match mibz2::decode_parallel(&data, workers) {
                Ok(out) => {
                    let h = fnv1a_64(&out);
                    println!(
                        "single OK arm={} out={} hash={h} direct={} calls={} bytes={} failed={} errno={} vmhwm_kib={}",
                        arm_name(mode),
                        out.len(),
                        prov128::DIRECT.load(Relaxed),
                        prov128::CALLS.load(Relaxed),
                        prov128::BYTES.load(Relaxed),
                        prov128::FAILED.load(Relaxed),
                        prov128::ERRNO.load(Relaxed),
                        peak_rss_kib().unwrap_or(0),
                    );
                }
                Err(e) => {
                    println!(
                        "single ERR arm={} err={e:?} direct={} calls={} bytes={} failed={} errno={} vmhwm_kib={}",
                        arm_name(mode),
                        prov128::DIRECT.load(Relaxed),
                        prov128::CALLS.load(Relaxed),
                        prov128::BYTES.load(Relaxed),
                        prov128::FAILED.load(Relaxed),
                        prov128::ERRNO.load(Relaxed),
                        peak_rss_kib().unwrap_or(0),
                    );
                    std::process::exit(3);
                }
            }
        }
        _ => {
            eprintln!("usage: checks <exact|reuse|refusal|mutants|single> ...");
            std::process::exit(2);
        }
    }
}
