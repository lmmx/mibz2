//! Paired rotating benchmark runner for `decoder-composition--parallel-fused-open-pipeline`.
//!
//! Measures:
//! - Part 1 (`t = 1`): steal-free `CLOCK_THREAD_CPUTIME_ID` + wall-clock across all 8 pinned
//!   corpora (`keyed_r08`, `keyed_r13`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`),
//!   comparing `C0_shipped` (`mibz2::decode`), `P1_maxruns`, `P2_stream`, and `P2_sink` in both
//!   `warm` and `32 MiB L3-cold` cache regimes, with exact route/bailout counts.
//! - Part 2 (`t = 2`): parallel end-to-end wall-clock and `VmHWM` across all 8 corpora, comparing
//!   `C0_par2_vec` (`mibz2::decode_parallel(2)`), `C0_par2_sink` (`BzReader::parallel(2)`),
//!   `C1_par2_unfused` (parallel magic + unfused `mibz2::OpenCells`), `P3_par2_vec_avx2`,
//!   `P3_par2_sink_avx2`, and `P3_par2_sink_safe` (`F4` zero-unsafe finder).

use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::BzReader;
use parallel_fused_open_pipeline::pipeline::{
    decode_parallel_sink, decode_parallel_vec, decode_seq, decode_seq_sink, BlockEngine,
    MagicFinder, PipelineStats,
};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{Read, Write};
use std::time::Instant;

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

fn read_vmhwm_kib() -> u64 {
    let Ok(text) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                return num.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn evict_l3(buf: &mut [u8], round: usize) {
    let mut acc = round as u64;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(((round & 0xff) as u8).wrapping_add(1));
        acc = acc.wrapping_add(buf[i] as u64);
    }
    black_box(acc);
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

/// Deterministic paired bootstrap 95% CI on median ratio `cand / base` (2,000 resamples).
fn paired_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64) {
    let n = cand.len().min(base.len());
    assert!(n > 0);
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let med = median(&ratios);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut boots = Vec::with_capacity(2000);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..2000 {
        sample.clear();
        for _ in 0..n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            sample.push(ratios[(x as usize) % n]);
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950])
}

fn decode_bzreader_sink(bz2: &std::sync::Arc<[u8]>, threads: usize, scratch: &mut [u8]) -> usize {
    let cur = std::io::Cursor::new(std::sync::Arc::clone(bz2));
    let mut r = if threads <= 1 {
        BzReader::new(cur)
    } else {
        BzReader::parallel(cur, threads)
    };
    let mut total = 0usize;
    loop {
        let k = r.read(scratch).expect("BzReader read");
        if k == 0 {
            break;
        }
        total += k;
        black_box(scratch[0]);
    }
    total
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut rounds = 11usize;
    let mut warmup = 2usize;
    let mut build_tag = String::from("default");
    let mut out_tsv: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("rounds");
            }
            "--warmup" => {
                i += 1;
                warmup = args[i].parse().expect("warmup");
            }
            "--build" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--tsv" => {
                i += 1;
                out_tsv = Some(args[i].clone());
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    let corpora = build_corpora();
    let mut l3_buf = vec![0x5au8; 32 * 1024 * 1024];
    let mut read_scratch = vec![0u8; 1024 * 1024];

    let mut tsv_file = out_tsv.as_ref().map(|p| {
        if let Some(parent) = std::path::Path::new(p).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut f = File::create(p).expect("create tsv");
        writeln!(
            f,
            "build\tpart\tcorpus\tcache\tarm\tround\tcpu_ms\twall_ms\tfinder_ms\tbytes\tvmhwm_kib"
        )
        .unwrap();
        f
    });

    println!(
        "# parallel-fused-open-pipeline bench | build={build_tag} | rounds={rounds} | warmup={warmup}"
    );
    println!("# Corpora pins:");
    for c in &corpora {
        println!(
            "#   {:10} raw={:8} B ({}) bz2={:7} B ({})",
            c.name,
            c.raw.len(),
            &c.raw_sha256[..16],
            c.bz2.len(),
            &c.bz2_sha256[..16]
        );
    }

    // ==================== PART 1: t=1 steal-free CPU (fusion isolation) ====================
    println!("\n=== PART 1: SINGLE-THREAD PAID END-TO-END (steal-free CLOCK_THREAD_CPUTIME_ID) ===");
    let p1_arms = ["C0_ship", "C0_open", "C0_sink", "P1_max", "P2_vec", "P2_sink"];
    for cache in ["warm", "cold"] {
        println!("\n--- Part 1 ({build_tag}, {cache}) ---");
        println!(
            "{:10} {:>7} {:>7} {:>17} {:>17} {:>17} {:>17}  routes(P2)",
            "corpus",
            "C0_ms",
            "C0op_ms",
            "P1/C0op [95% CI]",
            "P2/C0op [95% CI]",
            "P2/C0sh [95% CI]",
            "P2sk/C0sk [95%CI]"
        );
        for c in &corpora {
            let bz2_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(c.bz2.as_slice());
            let (chk_p2, p2_stats): (Vec<u8>, PipelineStats) =
                decode_seq(&c.bz2, BlockEngine::P2StreamOpenBailout).expect("p2 seq");
            assert_eq!(sha256_hex(&chk_p2), c.raw_sha256, "{}: p2 exactness", c.name);

            let mut cpu = vec![Vec::<f64>::with_capacity(rounds); p1_arms.len()];
            let total_iters = warmup + rounds;
            for r in 0..total_iters {
                let start_arm = r % p1_arms.len();
                for step in 0..p1_arms.len() {
                    let a = (start_arm + step) % p1_arms.len();
                    if cache == "cold" {
                        evict_l3(&mut l3_buf, r * 7 + a);
                    }
                    let c0 = thread_cpu_ns();
                    let w0 = Instant::now();
                    let bytes = match a {
                        0 => black_box(mibz2::decode(&c.bz2).expect("c0")).len(),
                        1 => {
                            let (o, _) =
                                decode_seq(&c.bz2, BlockEngine::UnfusedOpen).expect("c0_open");
                            black_box(o).len()
                        }
                        2 => decode_bzreader_sink(&bz2_arc, 1, &mut read_scratch),
                        3 => {
                            let (o, _) =
                                decode_seq(&c.bz2, BlockEngine::P1MaxRunsOpen).expect("p1");
                            black_box(o).len()
                        }
                        4 => {
                            let (o, _) =
                                decode_seq(&c.bz2, BlockEngine::P2StreamOpenBailout).expect("p2");
                            black_box(o).len()
                        }
                        5 => {
                            let mut n = 0usize;
                            let _ = decode_seq_sink(
                                &c.bz2,
                                BlockEngine::P2StreamOpenBailout,
                                |chunk| {
                                    n += chunk.len();
                                    if !chunk.is_empty() {
                                        black_box(chunk[0]);
                                    }
                                },
                            )
                            .expect("p2_sink");
                            n
                        }
                        _ => unreachable!(),
                    };
                    let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                    let cpu_ms = (thread_cpu_ns() - c0) as f64 * 1e-6;
                    assert_eq!(bytes, c.raw.len());
                    if r >= warmup {
                        cpu[a].push(cpu_ms);
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_tag}\tp1_t1\t{}\t{cache}\t{}\t{}\t{cpu_ms:.4}\t{wall_ms:.4}\t0.0000\t{bytes}\t{}",
                                c.name,
                                p1_arms[a],
                                r - warmup,
                                read_vmhwm_kib()
                            )
                            .unwrap();
                        }
                    }
                }
            }
            let c0_med = median(&cpu[0]);
            let c0op_med = median(&cpu[1]);
            let (p1_m, p1_lo, p1_hi) = paired_ratio_ci(&cpu[3], &cpu[1]);
            let (p2_m, p2_lo, p2_hi) = paired_ratio_ci(&cpu[4], &cpu[1]);
            let (p2sh_m, p2sh_lo, p2sh_hi) = paired_ratio_ci(&cpu[4], &cpu[0]);
            let (ps_m, ps_lo, ps_hi) = paired_ratio_ci(&cpu[5], &cpu[2]);
            let rt = &p2_stats.routes;
            println!(
                "{:10} {:7.2} {:7.2} {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}]  {}/{}/{}/{}/{}/{}",
                c.name,
                c0_med,
                c0op_med,
                p1_m,
                p1_lo,
                p1_hi,
                p2_m,
                p2_lo,
                p2_hi,
                p2sh_m,
                p2sh_lo,
                p2sh_hi,
                ps_m,
                ps_lo,
                ps_hi,
                rt.blocks_open_streamed,
                rt.blocks_open_maxruns,
                rt.blocks_col_initial,
                rt.blocks_col_early_bailout,
                rt.blocks_sparse_segmented,
                rt.blocks_chimeric_fallback,
            );
        }
    }

    // ==================== PART 2: t=2 PARALLEL END-TO-END (wall-clock + finder) ====================
    println!("\n=== PART 2: 2-THREAD PARALLEL PAID END-TO-END (wall-clock) ===");
    let p2_arms = [
        "C0_par2_vec",
        "C0_par2_sink",
        "C1_par2_unf",
        "P3_vec_avx2",
        "P3_sink_avx2",
        "P3_sink_safe",
    ];
    for cache in ["warm", "cold"] {
        println!("\n--- Part 2 ({build_tag}, {cache}) ---");
        println!(
            "{:10} {:>7} {:>7} {:>17} {:>17} {:>17} {:>17} {:>6}",
            "corpus",
            "C0v_ms",
            "C0s_ms",
            "C1/C0v [95% CI]",
            "P3v/C0v [95% CI]",
            "P3sA/C0s [95%CI]",
            "P3sF/C0s [95%CI]",
            "fnd_ms"
        );
        for c in &corpora {
            let bz2_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(c.bz2.as_slice());
            let mut wall = vec![Vec::<f64>::with_capacity(rounds); p2_arms.len()];
            let mut finder_ms_list = Vec::<f64>::with_capacity(rounds);
            let total_iters = warmup + rounds;
            for r in 0..total_iters {
                let start_arm = r % p2_arms.len();
                for step in 0..p2_arms.len() {
                    let a = (start_arm + step) % p2_arms.len();
                    if cache == "cold" {
                        evict_l3(&mut l3_buf, r * 11 + a);
                    }
                    let w0 = Instant::now();
                    let (bytes, fnd_ms) = match a {
                        0 => (
                            black_box(mibz2::decode_parallel(&c.bz2, 2).expect("c0_p2")).len(),
                            0.0,
                        ),
                        1 => (decode_bzreader_sink(&bz2_arc, 2, &mut read_scratch), 0.0),
                        2 => {
                            let (o, st) = decode_parallel_vec(
                                &c.bz2,
                                2,
                                BlockEngine::UnfusedOpen,
                                MagicFinder::Avx2,
                            )
                            .expect("c1");
                            (black_box(o).len(), st.finder_ns as f64 * 1e-6)
                        }
                        3 => {
                            let (o, st) = decode_parallel_vec(
                                &c.bz2,
                                2,
                                BlockEngine::P2StreamOpenBailout,
                                MagicFinder::Avx2,
                            )
                            .expect("p3_vec");
                            (black_box(o).len(), st.finder_ns as f64 * 1e-6)
                        }
                        4 => {
                            let mut n = 0usize;
                            let st = decode_parallel_sink(
                                &c.bz2,
                                2,
                                BlockEngine::P2StreamOpenBailout,
                                MagicFinder::Avx2,
                                |chunk| {
                                    n += chunk.len();
                                    if !chunk.is_empty() {
                                        black_box(chunk[0]);
                                    }
                                },
                            )
                            .expect("p3_sink_avx2");
                            (n, st.finder_ns as f64 * 1e-6)
                        }
                        5 => {
                            let mut n = 0usize;
                            let st = decode_parallel_sink(
                                &c.bz2,
                                2,
                                BlockEngine::P2StreamOpenBailout,
                                MagicFinder::SafeF4,
                                |chunk| {
                                    n += chunk.len();
                                    if !chunk.is_empty() {
                                        black_box(chunk[0]);
                                    }
                                },
                            )
                            .expect("p3_sink_safe");
                            (n, st.finder_ns as f64 * 1e-6)
                        }
                        _ => unreachable!(),
                    };
                    let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                    assert_eq!(bytes, c.raw.len());
                    if r >= warmup {
                        wall[a].push(wall_ms);
                        if a == 4 {
                            finder_ms_list.push(fnd_ms);
                        }
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_tag}\tp2_t2\t{}\t{cache}\t{}\t{}\t0.0000\t{wall_ms:.4}\t{fnd_ms:.4}\t{bytes}\t{}",
                                c.name,
                                p2_arms[a],
                                r - warmup,
                                read_vmhwm_kib()
                            )
                            .unwrap();
                        }
                    }
                }
            }
            let c0v = median(&wall[0]);
            let c0s = median(&wall[1]);
            let (c1_m, c1_lo, c1_hi) = paired_ratio_ci(&wall[2], &wall[0]);
            let (p3v_m, p3v_lo, p3v_hi) = paired_ratio_ci(&wall[3], &wall[0]);
            let (p3a_m, p3a_lo, p3a_hi) = paired_ratio_ci(&wall[4], &wall[1]);
            let (p3f_m, p3f_lo, p3f_hi) = paired_ratio_ci(&wall[5], &wall[1]);
            let fnd_med = median(&finder_ms_list);
            println!(
                "{:10} {:7.2} {:7.2} {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}] {:5.3}[{:.3},{:.3}] {:6.3}",
                c.name, c0v, c0s, c1_m, c1_lo, c1_hi, p3v_m, p3v_lo, p3v_hi, p3a_m, p3a_lo, p3a_hi,
                p3f_m, p3f_lo, p3f_hi, fnd_med
            );
        }
    }

    println!("\n# Peak RSS (VmHWM): {} KiB", read_vmhwm_kib());
}
