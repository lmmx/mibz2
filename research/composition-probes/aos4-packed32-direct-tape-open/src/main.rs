#![forbid(unsafe_code)]
//! Verification, Track A Callgrind driver, Track B paired 1T COLD64M / cold16 benchmark,
//! and Track C paired parallel + isolated VmHWM & heap accounting CLI for
//! `decoder-composition--aos4-packed32-direct-tape-open`.
//!
//! 100% `#![forbid(unsafe_code)]`: steal-free nanosecond thread CPU time is read directly from
//! Linux `/proc/thread-self/schedstat` (`sum_exec_runtime`, exact match to `CLOCK_THREAD_CPUTIME_ID`),
//! process CPU time from `/proc/self/stat`, and peak RSS (`VmHWM`) from `/proc/self/status`.

use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

use aos4_packed32_direct_tape_open::open_core::HeapBreakdown;
use aos4_packed32_direct_tape_open::{
    decode_arm_par_sink, decode_arm_seq_sink, find_arm, verify_aos4_vs_aos6_edges_exact, ArmKind,
    ARMS, PROTOCOL_ARMS,
};
use fused_scan_mtf::corpora::sha256_hex;

fn thread_cpu_ns() -> u64 {
    fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .unwrap_or(0)
}

fn process_cpu_ms() -> f64 {
    // /proc/self/stat fields after last ')': index 11 = utime, index 12 = stime (100 Hz jiffies on Linux).
    if let Ok(s) = fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = s.rfind(')') {
            let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
            if fields.len() > 12 {
                let ut: u64 = fields[11].parse().unwrap_or(0);
                let st: u64 = fields[12].parse().unwrap_or(0);
                return (ut + st) as f64 * 10.0;
            }
        }
    }
    0.0
}

fn read_vm_hwm_kib() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn flush_llc(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

fn format_heap(h: HeapBreakdown) -> String {
    format!(
        "tot={:.1}KiB (edges={:.1},bands={:.1},spell={:.1},inl16={:.1},w32={:.1},outq={:.1},tape={:.1}[t={:.1}],spill={:.1},ep={:.1})",
        h.total() as f64 / 1024.0,
        h.edges_bytes as f64 / 1024.0,
        h.bands_bytes as f64 / 1024.0,
        h.spelling_bytes as f64 / 1024.0,
        h.inline_bytes as f64 / 1024.0,
        h.words32_bytes as f64 / 1024.0,
        h.outq_buf_bytes as f64 / 1024.0,
        h.tape_arena_bytes as f64 / 1024.0,
        h.tape_only_bytes as f64 / 1024.0,
        h.spill_bytes as f64 / 1024.0,
        h.endpoint_bytes as f64 / 1024.0,
    )
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn iqr_ratio(vals: &[f64]) -> f64 {
    if vals.len() < 4 {
        return 0.0;
    }
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let q1 = s[s.len() / 4];
    let q3 = s[(3 * s.len()) / 4];
    let med = median(&mut s);
    if med > 0.0 {
        (q3 - q1) / med
    } else {
        0.0
    }
}

/// Deterministic 2,000-resample paired bootstrap 95% CI on median ratio `cand / base`.
fn bootstrap_ci_median_ratio(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    assert!(n > 0);
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&mut ratios.clone());
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let b_iters = 2000usize;
    let mut boot = Vec::with_capacity(b_iters);
    let mut sample = vec![0.0f64; n];
    for _ in 0..b_iters {
        for slot in &mut sample {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let idx = (state as usize) % n;
            *slot = ratios[idx];
        }
        boot.push(median(&mut sample));
    }
    boot.sort_by(|a, b| a.total_cmp(b));
    let lo = boot[(0.025 * b_iters as f64) as usize];
    let hi = boot[((0.975 * b_iters as f64) as usize).min(b_iters - 1)];
    (med, lo, hi, wins)
}

fn cmd_verify(path: &Path, check_edges: bool) {
    let bz2: std::sync::Arc<[u8]> = std::sync::Arc::from(fs::read(path).expect("read bz2"));
    let mut ref_out = Vec::new();
    decode_arm_seq_sink(ArmKind::Ship, &bz2, false, |c| ref_out.extend_from_slice(c))
        .expect("ship decode");
    let ref_sha = sha256_hex(&ref_out);
    println!(
        "verify {}: {} B compressed -> {} B raw, sha256={}",
        path.display(),
        bz2.len(),
        ref_out.len(),
        ref_sha
    );
    if check_edges {
        let n_open = verify_aos4_vs_aos6_edges_exact(&bz2).expect("Aos4 vs Aos6 edges exact");
        println!("  Aos4 vs Aos6 & DirectP32 bit-exact verified on {n_open} Open blocks");
    }
    for &(name, kind) in ARMS {
        if kind == ArmKind::Ship {
            continue;
        }
        let mut out_seq = Vec::new();
        let st_seq = decode_arm_seq_sink(kind, &bz2, false, |c| out_seq.extend_from_slice(c))
            .unwrap_or_else(|e| panic!("seq {name}: {e:?}"))
            .unwrap();
        assert_eq!(out_seq.len(), ref_out.len(), "seq len {name}");
        assert_eq!(sha256_hex(&out_seq), ref_sha, "seq sha256 {name}");

        let mut out_par = Vec::new();
        let st_par = decode_arm_par_sink(kind, &bz2, 2, |c| out_par.extend_from_slice(c))
            .unwrap_or_else(|e| panic!("par2 {name}: {e:?}"))
            .unwrap();
        assert_eq!(out_par.len(), ref_out.len(), "par2 len {name}");
        assert_eq!(sha256_hex(&out_par), ref_sha, "par2 sha256 {name}");

        println!(
            "  PASS {:<27} blks={} open={}+{} col={}+{} seg={} chim={} | {}",
            name,
            st_seq.real_blocks,
            st_seq.routes.blocks_open_streamed,
            st_seq.routes.blocks_open_maxruns,
            st_seq.routes.blocks_col_initial,
            st_seq.routes.blocks_col_early_bailout,
            st_seq.routes.blocks_sparse_segmented,
            st_seq.routes.blocks_chimeric_replay,
            format_heap(st_seq.peak_heap),
        );
        let _ = st_par;
    }
}

fn cmd_one(arm: &str, path: &Path, threads: usize, cold16: bool, print_sha: bool) {
    let kind = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let bz2: std::sync::Arc<[u8]> = std::sync::Arc::from(fs::read(path).expect("read bz2"));
    let mut total_bytes = 0usize;
    let mut full_out = Vec::new();
    let t0 = Instant::now();
    let c0 = thread_cpu_ns();
    let p0 = process_cpu_ms();
    let st = if threads <= 1 {
        decode_arm_seq_sink(kind, &bz2, cold16, |ch| {
            total_bytes += ch.len();
            if print_sha {
                full_out.extend_from_slice(ch);
            } else {
                black_box(ch.first());
            }
        })
        .expect("decode seq")
    } else {
        decode_arm_par_sink(kind, &bz2, threads, |ch| {
            total_bytes += ch.len();
            if print_sha {
                full_out.extend_from_slice(ch);
            } else {
                black_box(ch.first());
            }
        })
        .expect("decode par")
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let tcpu_ms = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
    let pcpu_ms = process_cpu_ms() - p0;
    let vm_hwm_kib = read_vm_hwm_kib();
    let heap_str = st
        .as_ref()
        .map(|s| format_heap(s.peak_heap))
        .unwrap_or_else(|| "ship".to_string());
    let sha_str = if print_sha {
        format!(" sha256={}", sha256_hex(&full_out))
    } else {
        String::new()
    };
    println!(
        "ONE arm={arm} t={threads} cold16={cold16} bytes={total_bytes} wall_ms={wall_ms:.2} tcpu_ms={tcpu_ms:.2} pcpu_ms={pcpu_ms:.1} vmhwm_kib={vm_hwm_kib} ({:.2} MiB) heap=[{heap_str}]{sha_str}",
        vm_hwm_kib as f64 / 1024.0
    );
}

fn cmd_bench_1t(path: &Path, rounds: usize, cold16: bool, arm_names: &[String]) {
    let bz2 = fs::read(path).expect("read bz2");
    let arms: Vec<(&str, ArmKind)> = arm_names
        .iter()
        .map(|n| {
            let k = find_arm(n).unwrap_or_else(|| panic!("unknown arm {n}"));
            let s: &'static str = ARMS.iter().find(|(a, _)| a == n).unwrap().0;
            (s, k)
        })
        .collect();

    // 64 MiB L3 cold-cache flush buffer (`COLD64M`).
    let mut flush_buf = vec![0xA5u8; 64 * 1024 * 1024];

    // Warmup + exact length check.
    let mut expected_len = 0usize;
    for &(name, kind) in &arms {
        let mut nbytes = 0usize;
        decode_arm_seq_sink(kind, &bz2, cold16, |c| {
            nbytes += c.len();
            black_box(c.first());
        })
        .unwrap_or_else(|e| panic!("warmup {name}: {e:?}"));
        if expected_len == 0 {
            expected_len = nbytes;
        } else {
            assert_eq!(nbytes, expected_len, "length mismatch on {name}");
        }
    }

    let m = arms.len();
    let mut cpu_ms = vec![vec![0.0f64; rounds]; m];
    let mut wall_ms = vec![vec![0.0f64; rounds]; m];
    let mut heaps = vec![HeapBreakdown::default(); m];

    for r in 0..rounds {
        // Alternating rotation order across rounds to cancel drift.
        for step in 0..m {
            let idx = if r % 2 == 0 {
                (step + r) % m
            } else {
                (m - 1 - step + r) % m
            };
            let (name, kind) = arms[idx];
            flush_llc(&mut flush_buf);
            let tw0 = Instant::now();
            let tc0 = thread_cpu_ns();
            let mut nbytes = 0usize;
            let st = decode_arm_seq_sink(kind, &bz2, cold16, |c| {
                nbytes += c.len();
                black_box(c.first());
            })
            .unwrap_or_else(|e| panic!("round {r} {name}: {e:?}"));
            let tc1 = thread_cpu_ns();
            let tw1 = tw0.elapsed();
            assert_eq!(nbytes, expected_len);
            cpu_ms[idx][r] = tc1.saturating_sub(tc0) as f64 / 1e6;
            wall_ms[idx][r] = tw1.as_secs_f64() * 1e3;
            if let Some(s) = st {
                heaps[idx] = s.peak_heap;
            }
        }
    }

    let c1_idx = arms.iter().position(|(n, _)| *n == "C1_2391");
    let c2_idx = arms.iter().position(|(n, _)| *n == "C2_prior_best");

    println!(
        "=== BENCH-1T corpus={} ({} B raw) rounds={rounds} cold16={cold16} COLD64M ===",
        path.display(),
        expected_len
    );
    println!(
        "{:<27} {:>8} {:>8} {:>6} {:>24} {:>24} {:>10}",
        "arm", "cpu_med", "wall_med", "iqr%", "cpu vs C2_prior_best", "cpu vs C1_2391", "heap_KiB"
    );
    for (i, &(name, _)) in arms.iter().enumerate() {
        let cmed = median(&mut cpu_ms[i].clone());
        let wmed = median(&mut wall_ms[i].clone());
        let iqr = iqr_ratio(&cpu_ms[i]) * 100.0;
        let vs_c2 = if let Some(b) = c2_idx {
            let (mr, lo, hi, w) = bootstrap_ci_median_ratio(&cpu_ms[i], &cpu_ms[b]);
            format!("{mr:.4} [{lo:.4},{hi:.4}] {w}/{rounds}")
        } else {
            "-".to_string()
        };
        let vs_c1 = if let Some(b) = c1_idx {
            let (mr, lo, hi, w) = bootstrap_ci_median_ratio(&cpu_ms[i], &cpu_ms[b]);
            format!("{mr:.4} [{lo:.4},{hi:.4}] {w}/{rounds}")
        } else {
            "-".to_string()
        };
        println!(
            "{:<27} {:>8.2} {:>8.2} {:>5.2}% {:>24} {:>24} {:>10.1}",
            name,
            cmed,
            wmed,
            iqr,
            vs_c2,
            vs_c1,
            heaps[i].total() as f64 / 1024.0
        );
    }
    println!("--- raw cpu_ms per round ---");
    for (i, &(name, _)) in arms.iter().enumerate() {
        let s: Vec<String> = cpu_ms[i].iter().map(|v| format!("{v:.2}")).collect();
        println!("RAW_CPU {name}: {}", s.join(","));
    }
    println!("--- raw wall_ms per round ---");
    for (i, &(name, _)) in arms.iter().enumerate() {
        let s: Vec<String> = wall_ms[i].iter().map(|v| format!("{v:.2}")).collect();
        println!("RAW_WALL {name}: {}", s.join(","));
    }
}

fn cmd_bench_par(path: &Path, threads: usize, rounds: usize, arm_names: &[String]) {
    let bz2: std::sync::Arc<[u8]> = std::sync::Arc::from(fs::read(path).expect("read bz2"));
    let arms: Vec<(&str, ArmKind)> = arm_names
        .iter()
        .map(|n| {
            let k = find_arm(n).unwrap_or_else(|| panic!("unknown arm {n}"));
            let s: &'static str = ARMS.iter().find(|(a, _)| a == n).unwrap().0;
            (s, k)
        })
        .collect();

    let mut flush_buf = vec![0x5Au8; 64 * 1024 * 1024];
    let mut expected_len = 0usize;
    for &(name, kind) in &arms {
        let mut nbytes = 0usize;
        decode_arm_par_sink(kind, &bz2, threads, |c| {
            nbytes += c.len();
            black_box(c.first());
        })
        .unwrap_or_else(|e| panic!("warmup par {name}: {e:?}"));
        if expected_len == 0 {
            expected_len = nbytes;
        } else {
            assert_eq!(nbytes, expected_len, "length mismatch on {name}");
        }
    }

    let m = arms.len();
    let mut wall_ms = vec![vec![0.0f64; rounds]; m];
    let mut pcpu_ms = vec![vec![0.0f64; rounds]; m];
    let mut heaps = vec![HeapBreakdown::default(); m];

    for r in 0..rounds {
        for step in 0..m {
            let idx = if r % 2 == 0 {
                (step + r) % m
            } else {
                (m - 1 - step + r) % m
            };
            let (name, kind) = arms[idx];
            flush_llc(&mut flush_buf);
            let tw0 = Instant::now();
            let pc0 = process_cpu_ms();
            let mut nbytes = 0usize;
            let st = decode_arm_par_sink(kind, &bz2, threads, |c| {
                nbytes += c.len();
                black_box(c.first());
            })
            .unwrap_or_else(|e| panic!("round {r} par {name}: {e:?}"));
            let pc1 = process_cpu_ms();
            let tw1 = tw0.elapsed();
            assert_eq!(nbytes, expected_len);
            wall_ms[idx][r] = tw1.as_secs_f64() * 1e3;
            pcpu_ms[idx][r] = (pc1 - pc0).max(0.0);
            if let Some(s) = st {
                heaps[idx] = s.peak_heap;
            }
        }
    }

    let c1_idx = arms.iter().position(|(n, _)| *n == "C1_2391");
    let c2_idx = arms.iter().position(|(n, _)| *n == "C2_prior_best");

    println!(
        "=== BENCH-PAR t={threads} corpus={} ({} B raw) rounds={rounds} ===",
        path.display(),
        expected_len
    );
    println!(
        "{:<27} {:>8} {:>8} {:>6} {:>24} {:>24} {:>10}",
        "arm",
        "wall_med",
        "pcpu_med",
        "iqr%",
        "wall vs C2_prior_best",
        "wall vs C1_2391",
        "heap_KiB"
    );
    for (i, &(name, _)) in arms.iter().enumerate() {
        let wmed = median(&mut wall_ms[i].clone());
        let pmed = median(&mut pcpu_ms[i].clone());
        let iqr = iqr_ratio(&wall_ms[i]) * 100.0;
        let vs_c2 = if let Some(b) = c2_idx {
            let (mr, lo, hi, w) = bootstrap_ci_median_ratio(&wall_ms[i], &wall_ms[b]);
            format!("{mr:.4} [{lo:.4},{hi:.4}] {w}/{rounds}")
        } else {
            "-".to_string()
        };
        let vs_c1 = if let Some(b) = c1_idx {
            let (mr, lo, hi, w) = bootstrap_ci_median_ratio(&wall_ms[i], &wall_ms[b]);
            format!("{mr:.4} [{lo:.4},{hi:.4}] {w}/{rounds}")
        } else {
            "-".to_string()
        };
        println!(
            "{:<27} {:>8.2} {:>8.1} {:>5.2}% {:>24} {:>24} {:>10.1}",
            name,
            wmed,
            pmed,
            iqr,
            vs_c2,
            vs_c1,
            heaps[i].total() as f64 / 1024.0
        );
    }
    println!("--- raw wall_ms per round ---");
    for (i, &(name, _)) in arms.iter().enumerate() {
        let s: Vec<String> = wall_ms[i].iter().map(|v| format!("{v:.2}")).collect();
        println!("RAW_WALL {name}: {}", s.join(","));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  verify <bz2> [--edges]");
        eprintln!("  one <arm> <bz2> [threads=1] [--cold16] [--sha]");
        eprintln!("  bench-1t <bz2> [rounds=9] [--cold16] [arms...]");
        eprintln!("  bench-par <bz2> <threads> [rounds=7] [arms...]");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "verify" => {
            let path = Path::new(&args[2]);
            let check_edges = args.iter().any(|a| a == "--edges");
            cmd_verify(path, check_edges);
        }
        "one" => {
            let arm = &args[2];
            let path = Path::new(&args[3]);
            let threads = args
                .get(4)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            let cold16 = args.iter().any(|a| a == "--cold16");
            let sha = args.iter().any(|a| a == "--sha");
            cmd_one(arm, path, threads, cold16, sha);
        }
        "bench-1t" => {
            let path = Path::new(&args[2]);
            let mut rounds = 9usize;
            let mut cold16 = false;
            let mut arms = Vec::new();
            for a in &args[3..] {
                if a == "--cold16" {
                    cold16 = true;
                } else if let Ok(r) = a.parse::<usize>() {
                    rounds = r;
                } else {
                    arms.push(a.clone());
                }
            }
            if arms.is_empty() {
                arms = PROTOCOL_ARMS.iter().map(|s| (*s).to_string()).collect();
            }
            cmd_bench_1t(path, rounds, cold16, &arms);
        }
        "bench-par" => {
            let path = Path::new(&args[2]);
            let threads: usize = args[3].parse().expect("threads");
            let mut rounds = 7usize;
            let mut arms = Vec::new();
            for a in &args[4..] {
                if let Ok(r) = a.parse::<usize>() {
                    rounds = r;
                } else {
                    arms.push(a.clone());
                }
            }
            if arms.is_empty() {
                arms = PROTOCOL_ARMS.iter().map(|s| (*s).to_string()).collect();
            }
            cmd_bench_par(path, threads, rounds, &arms);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
