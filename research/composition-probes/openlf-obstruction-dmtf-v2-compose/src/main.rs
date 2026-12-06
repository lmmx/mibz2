use std::env;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

use fused_scan_mtf::corpora::sha256_hex;
use openlf_obstruction_dmtf_v2_compose::dissect::print_route_comparison;
use openlf_obstruction_dmtf_v2_compose::{decode_arm, parse_arm, BenchArm};

fn thread_cpu_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned pointer to `libc::timespec`.
    unsafe {
        libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn process_cpu_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned pointer to `libc::timespec`.
    unsafe {
        libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn thrash_l3(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage:\n  {} dissect <corpus...>\n  {} run-one <arm> <corpus>\n  {} verify <corpus...>\n  {} bench1t <rounds> <cold_mb> <corpus> <arm...>\n  {} bench2t <rounds> <cold_mb> <corpus> <arm...>",
            args[0], args[0], args[0], args[0], args[0]
        );
        std::process::exit(1);
    }

    match args[1].as_str() {
        "dissect" => {
            for path in &args[2..] {
                let data = fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
                let name = Path::new(path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(path);
                print_route_comparison(name, &data).expect("dissect");
                println!();
            }
        }
        "run-one" => {
            let arm_name = &args[2];
            let arm = parse_arm(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
            let data: std::sync::Arc<[u8]> = fs::read(&args[3])
                .unwrap_or_else(|e| panic!("read {}: {e}", args[3]))
                .into();
            let mut out = Vec::with_capacity(24 * 1024 * 1024);
            let info = decode_arm(arm, 1, &data, &mut out).expect("decode");
            eprintln!("{arm_name}: {} bytes ({info})", out.len());
        }
        "verify" => {
            let all_arms = [
                "C2_co16",
                "C2_v2_inllong",
                "C2_v2_dual2inl",
                "C3_orig_dmtf",
                "V4_orig_openlf",
                "M1_clean_dmtf_fwd",
                "M2_lf_w4cold_inllong",
                "M2_lf_w4inl_inllong",
                "M2_lf_w4inl_dual2inl",
                "M2_lf_w8inl_inllong",
                "M2_lf_w8inl_dual2inl",
                "M2_lf_w16bl_dual2inl",
            ];
            let mut checks = 0usize;
            for path in &args[2..] {
                let data: std::sync::Arc<[u8]> = fs::read(path)
                    .unwrap_or_else(|e| panic!("read {path}: {e}"))
                    .into();
                let name = Path::new(path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(path);
                let mut ref_out = Vec::new();
                decode_arm(BenchArm::Ship, 1, &data, &mut ref_out).expect("ship oracle");
                let ref_sha = sha256_hex(&ref_out);
                let ref_len = ref_out.len();
                println!("ORACLE {name}: {ref_len} bytes sha256={ref_sha}");

                let mut out = Vec::with_capacity(ref_len + 1024);
                for arm_name in all_arms {
                    let arm = parse_arm(arm_name).unwrap();
                    for t in [1usize, 2usize] {
                        let info = decode_arm(arm, t, &data, &mut out)
                            .unwrap_or_else(|e| panic!("{name} {arm_name} t={t}: {e:?}"));
                        let got_sha = sha256_hex(&out);
                        assert_eq!(out.len(), ref_len, "len mismatch {name} {arm_name} t={t}");
                        assert_eq!(got_sha, ref_sha, "sha256 mismatch {name} {arm_name} t={t}");
                        checks += 1;
                        if t == 1 {
                            println!("  OK {arm_name:<22} t=1,2 ({info})");
                        }
                    }
                }
            }
            println!("VERIFY PASS: {checks}/{checks} exact SHA-256 parity checks");
        }
        "bench1t" | "bench2t" => {
            let threads = if args[1] == "bench1t" { 1usize } else { 2usize };
            let rounds: usize = args[2].parse().expect("rounds");
            let cold_mb: usize = args[3].parse().expect("cold_mb");
            let path = &args[4];
            let arm_names: Vec<&str> = args[5..].iter().map(String::as_str).collect();
            let arms: Vec<(&str, BenchArm)> = arm_names
                .iter()
                .map(|&n| (n, parse_arm(n).unwrap_or_else(|| panic!("unknown arm {n}"))))
                .collect();

            let data: std::sync::Arc<[u8]> = fs::read(path)
                .unwrap_or_else(|e| panic!("read {path}: {e}"))
                .into();
            let cname = Path::new(path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(path)
                .trim_end_matches(".bz2");

            let mut ref_out = Vec::new();
            decode_arm(BenchArm::Ship, 1, &data, &mut ref_out).expect("oracle");
            let ref_sha = sha256_hex(&ref_out);
            let ref_len = ref_out.len();
            drop(ref_out);

            let mut out = Vec::with_capacity(ref_len + 4096);
            // Warmup & parity verification pass
            for &(aname, arm) in &arms {
                decode_arm(arm, threads, &data, &mut out)
                    .unwrap_or_else(|e| panic!("warmup {aname}: {e:?}"));
                assert_eq!(out.len(), ref_len, "len mismatch {aname}");
                assert_eq!(sha256_hex(&out), ref_sha, "sha mismatch {aname}");
            }

            let mut thrash = vec![0u8; cold_mb * 1024 * 1024];
            println!("corpus\tthreads\tround\tarm\tcpu_ms\twall_ms\tbytes");
            let k = arms.len();
            for r in 0..rounds {
                let rot = r % k;
                for j in 0..k {
                    let (aname, arm) = arms[(rot + j) % k];
                    thrash_l3(&mut thrash);
                    let c0 = if threads == 1 {
                        thread_cpu_ns()
                    } else {
                        process_cpu_ns()
                    };
                    let w0 = Instant::now();
                    decode_arm(arm, threads, &data, &mut out).expect("timed decode");
                    let wall_ns = w0.elapsed().as_nanos() as u64;
                    let c1 = if threads == 1 {
                        thread_cpu_ns()
                    } else {
                        process_cpu_ns()
                    };
                    assert_eq!(out.len(), ref_len);
                    let cpu_ms = (c1 - c0) as f64 / 1e6;
                    let wall_ms = wall_ns as f64 / 1e6;
                    println!(
                        "{cname}\t{threads}\t{r}\t{aname}\t{cpu_ms:.4}\t{wall_ms:.4}\t{ref_len}"
                    );
                }
            }
        }
        _ => {
            eprintln!("unknown subcommand {}", args[1]);
            std::process::exit(1);
        }
    }
}
