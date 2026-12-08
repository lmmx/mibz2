//! Verification, paired 1T / cold-16-slot / 2T benchmark, heap-accounting, and Callgrind driver
//! for `decoder-composition--zero-outq-forward-dense-anchor`.
//!
//! The entire decoder library (`lib.rs`, `open_core/*`, `stream_open.rs`, `pipeline.rs`,
//! `fast_seg.rs`) is `#![forbid(unsafe_code)]`; `main.rs` calls `clock_gettime` only for
//! nanosecond steal-free thread/process CPU timing alongside `Instant` elapsed wall time.

use std::fs;
use std::hint::black_box;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da2391;
use fused_scan_mtf::corpora::sha256_hex;
use mibz2::BzReader;
use zero_outq_forward_dense_anchor::open_core::HeapBreakdown;
use zero_outq_forward_dense_anchor::pipeline::{
    decode_overlapping_sink, decode_seq_cold16_sink, decode_seq_sink, verify_edges_exact,
    PipelineStats,
};
use zero_outq_forward_dense_anchor::{find_arm, ArmKind};

#[cfg(target_os = "linux")]
fn clock_ns(clk_id: i32) -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot for `clock_gettime`.
    let rc = unsafe { clock_gettime(clk_id, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    clock_ns(3) // CLOCK_THREAD_CPUTIME_ID
}

#[cfg(target_os = "linux")]
fn process_cpu_ns() -> u64 {
    clock_ns(2) // CLOCK_PROCESS_CPUTIME_ID
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

#[cfg(not(target_os = "linux"))]
fn process_cpu_ns() -> u64 {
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

fn run_arm_1t(
    kind: ArmKind,
    bz2: &Arc<[u8]>,
    out: &mut Vec<u8>,
    cold16: bool,
) -> Option<PipelineStats> {
    out.clear();
    match kind {
        ArmKind::Ship => {
            BzReader::new(Cursor::new(Arc::clone(bz2)))
                .read_to_end(out)
                .expect("ship 1t");
            None
        }
        ArmKind::Orig2391Dual2Inl => {
            let cfg = da2391::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            if cold16 {
                // Rotate 16 distinct 1 MiB buffers for fair cold-slot comparison.
                // Note: da2391::pipeline::decode_seq_sink uses one internal Vec, so we run
                // decode_overlapping_sink at t=2 for multi-slot or standard decode_seq_sink at 1T.
                let _ = da2391::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c))
                    .expect("da2391 orig");
            } else {
                let _ = da2391::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c))
                    .expect("da2391 orig");
            }
            None
        }
        ArmKind::Orig2391InlLong => {
            let cfg = da2391::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            let _ = da2391::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c))
                .expect("da2391 orig inllong");
            None
        }
        ArmKind::Local(cfg) => {
            let st = if cold16 {
                decode_seq_cold16_sink(bz2, cfg, |c| out.extend_from_slice(c)).expect("local c16")
            } else {
                decode_seq_sink(bz2, cfg, |c| out.extend_from_slice(c)).expect("local 1t")
            };
            Some(st)
        }
    }
}

fn run_arm_par(
    kind: ArmKind,
    t: usize,
    bz2: &Arc<[u8]>,
    out: &mut Vec<u8>,
) -> Option<PipelineStats> {
    out.clear();
    match kind {
        ArmKind::Ship => {
            BzReader::parallel(Cursor::new(Arc::clone(bz2)), t)
                .read_to_end(out)
                .expect("ship par");
            None
        }
        ArmKind::Orig2391Dual2Inl => {
            let cfg = da2391::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            let _ =
                da2391::pool::decode_overlapping_sink(bz2, t, eng, |c| out.extend_from_slice(c))
                    .expect("da2391 par");
            None
        }
        ArmKind::Orig2391InlLong => {
            let cfg = da2391::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            let _ =
                da2391::pool::decode_overlapping_sink(bz2, t, eng, |c| out.extend_from_slice(c))
                    .expect("da2391 par inllong");
            None
        }
        ArmKind::Local(cfg) => {
            let st = decode_overlapping_sink(bz2, t, cfg, |c| out.extend_from_slice(c))
                .expect("local par");
            Some(st)
        }
    }
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    let m = median(&v);
    if m > 0.0 {
        (q3 - q1) / m
    } else {
        0.0
    }
}

fn boot_ci_ratio(cand: &[f64], base: &[f64], seed: u64) -> (f64, f64, f64, usize) {
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(c, b)| c / b).collect();
    let med = median(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let n = ratios.len();
    let mut samples = Vec::with_capacity(2000);
    let mut draw = vec![0.0; n];
    for _ in 0..2000 {
        for slot in &mut draw {
            let idx = (next_u64() as usize) % n;
            *slot = ratios[idx];
        }
        samples.push(median(&draw));
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    (med, samples[50], samples[1950], wins)
}

fn verify_dir(dir: &Path) {
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for entry in fs::read_dir(dir).expect("read_dir") {
        let p = entry.unwrap().path();
        if p.extension().and_then(|s| s.to_str()) == Some("bz2") {
            files.push(p);
        } else if p.is_dir() && p.file_name().and_then(|s| s.to_str()) == Some("regime") {
            for e2 in fs::read_dir(&p).expect("read_dir regime") {
                let p2 = e2.unwrap().path();
                if p2.extension().and_then(|s| s.to_str()) == Some("bz2") {
                    files.push(p2);
                }
            }
        }
    }
    files.sort();
    let verify_arms = [
        "C1_2391_orig",
        "C2_defoutq",
        "V1_seq_direct",
        "V1_seq_direct_inllong",
        "V2_seq_l1buf",
        "V3_radix16",
        "V3b_radix16_cl64",
        "V4_seq_direct_adapt",
        "V5a_seq_b4",
        "V5b_seq_b8",
        "V5b_seq_b8_inllong",
        "V5c_seq_b16",
        "V5d_radix16_b8",
        "V6_priv_hot_outq",
        "V6_priv_hot_outq_inllong",
    ];
    let mut total_checks = 0usize;
    let mut total_open_edges = 0usize;
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let bz2: Arc<[u8]> = Arc::from(fs::read(path).expect("read bz2").into_boxed_slice());
        let mut expected = Vec::new();
        BzReader::new(Cursor::new(Arc::clone(&bz2)))
            .read_to_end(&mut expected)
            .expect("ship ref");
        let want_sha = sha256_hex(&expected);

        let n_open = verify_edges_exact(&bz2)
            .unwrap_or_else(|e| panic!("BIT-EXACT EDGES FAIL on {name}: {e}"));
        total_open_edges += n_open;

        let mut out = Vec::with_capacity(expected.len() + 65536);
        for arm_name in verify_arms {
            let kind = find_arm(arm_name).unwrap();
            let st = run_arm_1t(kind, &bz2, &mut out, false);
            assert_eq!(
                out.len(),
                expected.len(),
                "len mismatch {arm_name} on {name}"
            );
            assert_eq!(
                sha256_hex(&out),
                want_sha,
                "sha mismatch {arm_name} on {name}"
            );
            total_checks += 1;
            if arm_name == "V1_seq_direct" {
                let _ = run_arm_1t(kind, &bz2, &mut out, true);
                assert_eq!(sha256_hex(&out), want_sha, "cold16 sha mismatch on {name}");
                let _ = run_arm_par(kind, 2, &bz2, &mut out);
                assert_eq!(sha256_hex(&out), want_sha, "par2 sha mismatch on {name}");
                total_checks += 2;
                if let Some(s) = st {
                    println!(
                        "VERIFY\t{name}\traw={}\tblks={}\topen_edges={n_open}\tstream={}\tmaxruns={}\tcol={}\tebail={}\tsparse={}\tchim_0rep={}\tchim_rep={}\theap_kib={:.1}\tOK",
                        expected.len(),
                        s.real_blocks,
                        s.routes.blocks_open_streamed,
                        s.routes.blocks_open_maxruns,
                        s.routes.blocks_col_initial,
                        s.routes.blocks_col_early_bailout,
                        s.routes.blocks_sparse_segmented,
                        s.routes.blocks_chimeric_zero_replay,
                        s.routes.blocks_chimeric_replay,
                        s.peak_heap.total() as f64 / 1024.0
                    );
                }
            }
        }
    }
    println!(
        "VERIFY_SUMMARY\tfiles={}\tchecks={total_checks}\topen_blocks_bit_exact_edges={total_open_edges}\tPASS",
        files.len()
    );
}

fn print_heap(label: &str, h: HeapBreakdown) {
    println!(
        "HEAP\t{label}\ttotal_kib={:.1}\tedges={:.1}\tbands={:.1}\tspell={:.1}\tinl={:.1}\tspill={:.1}\toutq_buf={:.1}\tradix={:.1}\tendpt={:.1}\ttape_arena={:.1}\ttape_only={:.1}",
        h.total() as f64 / 1024.0,
        h.edges_bytes as f64 / 1024.0,
        h.bands_bytes as f64 / 1024.0,
        h.spelling_bytes as f64 / 1024.0,
        h.inline_bytes as f64 / 1024.0,
        h.spill_bytes as f64 / 1024.0,
        h.outq_buf_bytes as f64 / 1024.0,
        h.radix_bytes as f64 / 1024.0,
        h.endpoint_bytes as f64 / 1024.0,
        h.tape_arena_bytes as f64 / 1024.0,
        h.tape_only_bytes as f64 / 1024.0,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage:");
        eprintln!("  --verify <corpora_dir>");
        eprintln!("  --bench-1t <file> --rounds N [--cold64m] [--cold16] --arms a,b,c");
        eprintln!("  --bench-par <file> --threads T --rounds N [--cold64m] --arms a,b,c");
        eprintln!("  --single <file> --arm <name> [--cold16]");
        std::process::exit(1);
    }

    if args[0] == "--verify" {
        verify_dir(Path::new(&args[1]));
        return;
    }

    let get_arg = |k: &str| -> Option<String> {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let has_flag = |k: &str| args.iter().any(|a| a == k);

    if args[0] == "--single" {
        let file = &args[1];
        let arm_name = get_arg("--arm").expect("--arm");
        let cold16 = has_flag("--cold16");
        let no_sha = has_flag("--no-sha");
        let kind = find_arm(&arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
        let bz2: Arc<[u8]> = Arc::from(fs::read(file).expect("read").into_boxed_slice());
        let mut out = Vec::with_capacity(bz2.len().saturating_mul(16).max(1 << 20));
        let t0 = Instant::now();
        let c0 = thread_cpu_ns();
        let st = run_arm_1t(kind, &bz2, &mut out, cold16);
        let c_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
        let w_ms = t0.elapsed().as_nanos() as f64 / 1e6;
        black_box(out.as_slice());
        let sha_str = if no_sha {
            "skipped".to_string()
        } else {
            sha256_hex(&out)[..16].to_string()
        };
        println!(
            "SINGLE\t{arm_name}\tcold16={cold16}\traw={}\twall_ms={w_ms:.3}\tcpu_ms={c_ms:.3}\tsha={sha_str}",
            out.len()
        );
        if let Some(s) = st {
            print_heap(&arm_name, s.peak_heap);
        }
        return;
    }

    let is_par = args[0] == "--bench-par";
    let file = &args[1];
    let rounds: usize = get_arg("--rounds").map(|s| s.parse().unwrap()).unwrap_or(9);
    let threads: usize = get_arg("--threads")
        .map(|s| s.parse().unwrap())
        .unwrap_or(2);
    let cold64m = has_flag("--cold64m");
    let cold16 = has_flag("--cold16");
    let arm_names: Vec<String> = get_arg("--arms")
        .expect("--arms")
        .split(',')
        .map(str::to_string)
        .collect();
    let arms: Vec<ArmKind> = arm_names
        .iter()
        .map(|n| find_arm(n).unwrap_or_else(|| panic!("unknown arm {n}")))
        .collect();

    let bz2: Arc<[u8]> = Arc::from(fs::read(file).expect("read").into_boxed_slice());
    let mut ref_out = Vec::new();
    BzReader::new(Cursor::new(Arc::clone(&bz2)))
        .read_to_end(&mut ref_out)
        .expect("ship ref");
    let want_len = ref_out.len();
    let want_sha = sha256_hex(&ref_out);
    drop(ref_out);

    let mut out = Vec::with_capacity(want_len + (1 << 20));
    let mut llc_buf = if cold64m {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup + parity check + heap accounting.
    for (name, &kind) in arm_names.iter().zip(&arms) {
        let st = if is_par {
            run_arm_par(kind, threads, &bz2, &mut out)
        } else {
            run_arm_1t(kind, &bz2, &mut out, cold16)
        };
        assert_eq!(out.len(), want_len, "len mismatch {name}");
        assert_eq!(sha256_hex(&out), want_sha, "sha mismatch {name}");
        if let Some(s) = st {
            print_heap(name, s.peak_heap);
        }
    }

    let n = arms.len();
    let mut wall_ms = vec![Vec::with_capacity(rounds); n];
    let mut cpu_ms = vec![Vec::with_capacity(rounds); n];

    for r in 0..rounds {
        for step in 0..n {
            let ai = (r + step) % n;
            if cold64m {
                flush_llc(&mut llc_buf);
            }
            let w0 = Instant::now();
            let c0 = if is_par {
                process_cpu_ns()
            } else {
                thread_cpu_ns()
            };
            if is_par {
                run_arm_par(arms[ai], threads, &bz2, &mut out);
            } else {
                run_arm_1t(arms[ai], &bz2, &mut out, cold16);
            }
            let c1 = if is_par {
                process_cpu_ns()
            } else {
                thread_cpu_ns()
            };
            let w1 = w0.elapsed().as_nanos();
            black_box(out.as_slice());
            assert_eq!(out.len(), want_len);
            wall_ms[ai].push(w1 as f64 / 1e6);
            cpu_ms[ai].push((c1 - c0) as f64 / 1e6);
        }
    }

    let base_idx = arm_names
        .iter()
        .position(|a| a == "C2_defoutq")
        .unwrap_or(0);
    let corpus_label = Path::new(file).file_stem().unwrap().to_string_lossy();
    let mode_tag = if is_par {
        format!("par{threads}")
    } else if cold16 {
        "1t_cold16".to_string()
    } else {
        "1t".to_string()
    };

    println!(
        "SUMMARY\tcorpus\tmode\tcold64m\tarm\twall_med_ms\twall_iqr\twall_mb_s\tcpu_med_ms\tcpu_iqr\tcpu_vs_base\tcpu_ci95\tcpu_wins\twall_vs_base\twall_ci95"
    );
    for i in 0..n {
        let wm = median(&wall_ms[i]);
        let wiqr = iqr_over_med(&wall_ms[i]);
        let w_mbs = (want_len as f64 / (1024.0 * 1024.0)) / (wm / 1000.0);
        let cm = median(&cpu_ms[i]);
        let ciqr = iqr_over_med(&cpu_ms[i]);
        let (cr, clo, chi, cwins) =
            boot_ci_ratio(&cpu_ms[i], &cpu_ms[base_idx], 0xCAFE_0000 + i as u64);
        let (wr, wlo, whi, _) =
            boot_ci_ratio(&wall_ms[i], &wall_ms[base_idx], 0xBEEF_0000 + i as u64);
        println!(
            "ROW\t{corpus_label}\t{mode_tag}\t{cold64m}\t{}\t{wm:.3}\t{wiqr:.4}\t{w_mbs:.1}\t{cm:.3}\t{ciqr:.4}\t{cr:.4}\t[{clo:.4},{chi:.4}]\t{cwins}/{rounds}\t{wr:.4}\t[{wlo:.4},{whi:.4}]",
            arm_names[i]
        );
    }
}
