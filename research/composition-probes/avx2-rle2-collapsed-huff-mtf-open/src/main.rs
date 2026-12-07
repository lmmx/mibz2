#![deny(unsafe_op_in_unsafe_fn)]
//! Verification, paired 1T (`WARM`/`COLD64M`) & 2T benchmark, Callgrind single-arm runner,
//! worker heap breakdown, and isolated-process `VmHWM` (`--mode rss`) driver for
//! `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`.

use std::env;
use std::fs;
use std::hint::black_box;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Instant;

use avx2_rle2_collapsed_huff_mtf_open::pipeline::{
    decode_seq_sink, find_arm, ArmKind, PipelineStats, ARMS,
};
use avx2_rle2_collapsed_huff_mtf_open::pool::decode_parallel_sink;
use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::BzReader;

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn clock_ns(clk_id: std::ffi::c_int) -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: std::ffi::c_long,
        tv_nsec: std::ffi::c_long,
    }
    extern "C" {
        fn clock_gettime(clk_id: std::ffi::c_int, tp: *mut Timespec) -> std::ffi::c_int;
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot matching 64-bit Linux
    // `struct timespec` ABI passed to POSIX `clock_gettime`.
    let rc = unsafe { clock_gettime(clk_id, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn thread_cpu_ns() -> u64 {
    clock_ns(3) // CLOCK_THREAD_CPUTIME_ID
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn process_cpu_ns() -> u64 {
    clock_ns(2) // CLOCK_PROCESS_CPUTIME_ID
}

#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
fn thread_cpu_ns() -> u64 {
    0
}

#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
fn process_cpu_ns() -> u64 {
    0
}

fn read_vm_hwm_kib() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(num) = rest.split_whitespace().next() {
                    if let Ok(v) = num.parse::<u64>() {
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

fn collect_bz2_files(dir: &Path, filter: Option<&[String]>) -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut scan = |d: &Path| {
        if let Ok(rd) = fs::read_dir(d) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("bz2") {
                    let stem = p.file_stem().unwrap().to_string_lossy().to_string();
                    files.push((stem, p));
                }
            }
        }
    };
    scan(dir);
    let regime = dir.join("regime");
    if regime.is_dir() {
        scan(&regime);
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(f) = filter {
        files.retain(|(name, _)| f.iter().any(|k| k == name));
    }
    files
}

fn cmd_gen_regime(out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    for c in build_corpora() {
        if c.name == "keyed_r08" || c.name == "keyed_r13" {
            let p = out_dir.join(format!("{}.bz2", c.name));
            fs::write(&p, &c.bz2).expect("write regime bz2");
            println!(
                "{}\tbz2_bytes={}\traw_bytes={}\tbz2_sha256={}\traw_sha256={}",
                c.name,
                c.bz2.len(),
                c.raw.len(),
                c.bz2_sha256,
                c.raw_sha256
            );
        }
    }
}

fn cmd_verify(dir: &Path, filter: Option<&[String]>) {
    let files = collect_bz2_files(dir, filter);
    assert!(
        !files.is_empty(),
        "no .bz2 files found in {}",
        dir.display()
    );
    println!(
        "corpus\tarm\tthreads\tmode\tbytes\tsha256_ok\topen_str\topen_max\tcol_init\tcol_bail\tchimeric\topen_heap_kib\tfront_heap_kib"
    );
    let mut mismatches = 0usize;
    let mut total_checks = 0usize;
    for (name, path) in &files {
        let bz2 = fs::read(path).expect("read bz2");
        let mut expected = Vec::new();
        BzReader::new(Cursor::new(&bz2))
            .read_to_end(&mut expected)
            .expect("shipped BzReader ref");
        let want_sha = sha256_hex(&expected);

        for &(aname, arm) in ARMS {
            for &t in &[1usize, 2usize] {
                let mut got = Vec::with_capacity(expected.len());
                let st: PipelineStats = if t == 1 {
                    decode_seq_sink(&bz2, arm, false, |s| got.extend_from_slice(s))
                        .unwrap_or_else(|e| panic!("verify 1T {name}/{aname}: {e:?}"))
                } else {
                    decode_parallel_sink(&bz2, t, arm, false, |s| got.extend_from_slice(s))
                        .unwrap_or_else(|e| panic!("verify {t}T {name}/{aname}: {e:?}"))
                };
                let got_sha = sha256_hex(&got);
                let ok = got.len() == expected.len() && got_sha == want_sha;
                if !ok {
                    mismatches += 1;
                    eprintln!("MISMATCH {name} {aname} {t}T: got {got_sha} want {want_sha}");
                }
                total_checks += 1;
                println!(
                    "{}\t{}\t{}\tsimd\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}",
                    name,
                    aname,
                    t,
                    got.len(),
                    if ok { "OK" } else { "FAIL" },
                    st.routes.blocks_open_streamed,
                    st.routes.blocks_open_maxruns,
                    st.routes.blocks_col_initial,
                    st.routes.blocks_col_early_bailout,
                    st.routes.blocks_chimeric_replay,
                    st.open_heap.total() as f64 / 1024.0,
                    st.front_heap_bytes as f64 / 1024.0
                );
            }
        }
    }
    println!(
        "VERIFY_SUMMARY: mismatches={} checks={} corpora={}",
        mismatches,
        total_checks,
        files.len()
    );
    assert_eq!(mismatches, 0, "verification had mismatches");
}

fn cmd_bench(
    dir: &Path,
    arm_names: &[String],
    rounds: usize,
    cold: bool,
    threads: usize,
    filter: Option<&[String]>,
) {
    let arms: Vec<(String, ArmKind)> = arm_names
        .iter()
        .map(|n| {
            (
                n.clone(),
                find_arm(n).unwrap_or_else(|| panic!("unknown arm {n}")),
            )
        })
        .collect();
    let files = collect_bz2_files(dir, filter);
    assert!(
        !files.is_empty(),
        "no .bz2 files found in {}",
        dir.display()
    );

    let mut llc_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let c1_idx = arms.iter().position(|(n, _)| n == "C1_2391_base");
    let c2_idx = arms.iter().position(|(n, _)| n == "C2_defoutq_base");

    println!(
        "corpus\tarm\tthreads\tregime\trounds\tcpu_med_ms\tcpu_iqr_med\tcpu_flag\twall_med_ms\twall_iqr_med\tvs_c1_med\tvs_c1_lo\tvs_c1_hi\tvs_c1_wins\tvs_c2_med\tvs_c2_lo\tvs_c2_hi\tvs_c2_wins"
    );

    let regime = if cold { "COLD64M" } else { "WARM" };

    for (cname, path) in &files {
        let bz2 = fs::read(path).expect("read bz2");
        let n_arms = arms.len();
        let mut cpu_ms = vec![vec![0.0f64; rounds]; n_arms];
        let mut wall_ms = vec![vec![0.0f64; rounds]; n_arms];

        // Warmup 1 pass per arm (verifies exact length on first pass).
        let mut ref_len: Option<usize> = None;
        for (ai, (aname, arm)) in arms.iter().enumerate() {
            let mut nbytes = 0usize;
            if threads == 1 {
                decode_seq_sink(&bz2, *arm, false, |s| {
                    nbytes += s.len();
                    black_box(s.as_ptr());
                })
                .unwrap_or_else(|e| panic!("warmup {cname}/{aname}: {e:?}"));
            } else {
                decode_parallel_sink(&bz2, threads, *arm, false, |s| {
                    nbytes += s.len();
                    black_box(s.as_ptr());
                })
                .unwrap_or_else(|e| panic!("warmup {cname}/{aname}: {e:?}"));
            }
            if let Some(rl) = ref_len {
                assert_eq!(
                    nbytes, rl,
                    "byte count mismatch in bench warmup for {cname}/{aname}"
                );
            } else {
                ref_len = Some(nbytes);
            }
            let _ = ai;
        }

        // Rotated-and-reversed round order to cancel drift and thermal bias.
        for r in 0..rounds {
            let mut order: Vec<usize> = (0..n_arms).map(|k| (k + r) % n_arms).collect();
            if r % 2 == 1 {
                order.reverse();
            }
            for ai in order {
                let arm = arms[ai].1;
                if cold {
                    flush_llc(&mut llc_buf);
                }
                let t_wall = Instant::now();
                let t_cpu = if threads == 1 {
                    thread_cpu_ns()
                } else {
                    process_cpu_ns()
                };
                let mut nbytes = 0usize;
                if threads == 1 {
                    decode_seq_sink(&bz2, arm, false, |s| {
                        nbytes += s.len();
                        black_box(s.as_ptr());
                    })
                    .expect("bench 1t");
                } else {
                    decode_parallel_sink(&bz2, threads, arm, false, |s| {
                        nbytes += s.len();
                        black_box(s.as_ptr());
                    })
                    .expect("bench par");
                }
                let dt_cpu = if threads == 1 {
                    thread_cpu_ns().saturating_sub(t_cpu)
                } else {
                    process_cpu_ns().saturating_sub(t_cpu)
                };
                let dt_wall = t_wall.elapsed().as_nanos() as u64;
                black_box(nbytes);
                cpu_ms[ai][r] = dt_cpu as f64 / 1e6;
                wall_ms[ai][r] = dt_wall as f64 / 1e6;
            }
        }

        for (ai, (aname, _)) in arms.iter().enumerate() {
            let c_med = median(&cpu_ms[ai]);
            let c_iqr = iqr_over_med(&cpu_ms[ai]);
            let c_flag = if c_iqr <= 0.05 { "VALID" } else { "NOISY" };
            let w_med = median(&wall_ms[ai]);
            let w_iqr = iqr_over_med(&wall_ms[ai]);

            let (r1, lo1, hi1, w1) = if let Some(b) = c1_idx {
                boot_ci_ratio(&cpu_ms[ai], &cpu_ms[b], (ai as u64 + 1) * 131)
            } else {
                (1.0, 1.0, 1.0, 0)
            };
            let (r2, lo2, hi2, w2) = if let Some(b) = c2_idx {
                boot_ci_ratio(&cpu_ms[ai], &cpu_ms[b], (ai as u64 + 1) * 997)
            } else {
                (1.0, 1.0, 1.0, 0)
            };

            println!(
                "{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.4}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                cname,
                aname,
                threads,
                regime,
                rounds,
                c_med,
                c_iqr,
                c_flag,
                w_med,
                w_iqr,
                r1,
                lo1,
                hi1,
                w1,
                rounds,
                r2,
                lo2,
                hi2,
                w2,
                rounds
            );
        }
    }
}

fn cmd_callgrind(file: &Path, arm_name: &str) {
    let arm = find_arm(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let bz2 = fs::read(file).expect("read bz2");
    let mut nbytes = 0usize;
    let st = decode_seq_sink(&bz2, arm, false, |s| {
        nbytes += s.len();
        black_box(s.as_ptr());
    })
    .expect("callgrind decode");
    println!(
        "CALLGRIND_DONE\tarm={}\tbytes={}\tblocks={}\topen_str={}\tcol_init={}\tcol_bail={}\topen_heap_kib={:.1}\tfront_heap_kib={:.1}",
        arm_name,
        nbytes,
        st.real_blocks,
        st.routes.blocks_open_streamed,
        st.routes.blocks_col_initial,
        st.routes.blocks_col_early_bailout,
        st.open_heap.total() as f64 / 1024.0,
        st.front_heap_bytes as f64 / 1024.0
    );
}

fn cmd_rss(file: &Path, arm_name: &str, threads: usize) {
    let arm = find_arm(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let bz2 = fs::read(file).expect("read bz2");
    let t_wall = Instant::now();
    let t_cpu = process_cpu_ns();
    let mut nbytes = 0usize;
    if threads == 1 {
        decode_seq_sink(&bz2, arm, false, |s| {
            nbytes += s.len();
            black_box(s.as_ptr());
        })
        .expect("rss 1t");
    } else {
        decode_parallel_sink(&bz2, threads, arm, false, |s| {
            nbytes += s.len();
            black_box(s.as_ptr());
        })
        .expect("rss par");
    }
    let dt_cpu = process_cpu_ns().saturating_sub(t_cpu) as f64 / 1e6;
    let dt_wall = t_wall.elapsed().as_nanos() as f64 / 1e6;
    let hwm = read_vm_hwm_kib();
    println!(
        "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}",
        file.file_stem().unwrap().to_string_lossy(),
        arm_name,
        threads,
        nbytes,
        dt_cpu,
        dt_wall,
        hwm
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let get_arg = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let mode = get_arg("--mode").unwrap_or_else(|| "verify".to_string());
    let filter: Option<Vec<String>> = get_arg("--filter").map(|s| {
        s.split(',')
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string())
            .collect()
    });

    match mode.as_str() {
        "gen-regime" => {
            let out = get_arg("--out").unwrap_or_else(|| "corpora/regime".to_string());
            cmd_gen_regime(Path::new(&out));
        }
        "verify" => {
            let dir = get_arg("--corpora").unwrap_or_else(|| "corpora".to_string());
            cmd_verify(Path::new(&dir), filter.as_deref());
        }
        "bench" => {
            let dir = get_arg("--corpora").unwrap_or_else(|| "corpora".to_string());
            let arms_str = get_arg("--arms").unwrap_or_else(|| {
                "C1_2391_base,C2_defoutq_base,M1_rle2_avx2_vec,M1_rle2_avx2_direct,M1_rle2_avx2_direct_hot,M2_k3_zvu_direct_0b,M2_k3_zvu_direct_hot".to_string()
            });
            let arm_names: Vec<String> = arms_str
                .split(',')
                .filter(|x| !x.is_empty())
                .map(|x| x.to_string())
                .collect();
            let rounds: usize = get_arg("--rounds")
                .and_then(|s| s.parse().ok())
                .unwrap_or(9);
            let cold: bool = get_arg("--cold")
                .map(|s| s == "1" || s == "true")
                .unwrap_or(true);
            let threads: usize = get_arg("--threads")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            cmd_bench(
                Path::new(&dir),
                &arm_names,
                rounds,
                cold,
                threads,
                filter.as_deref(),
            );
        }
        "callgrind" => {
            let file = get_arg("--file").expect("--file required");
            let arm = get_arg("--arm").expect("--arm required");
            cmd_callgrind(Path::new(&file), &arm);
        }
        "rss" => {
            let file = get_arg("--file").expect("--file required");
            let arm = get_arg("--arm").expect("--arm required");
            let threads: usize = get_arg("--threads")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            cmd_rss(Path::new(&file), &arm, threads);
        }
        other => panic!("unknown --mode {other}"),
    }
}
