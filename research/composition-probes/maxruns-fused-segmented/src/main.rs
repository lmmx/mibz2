//! CLI benchmark, verification, and Callgrind target harness for
//! `decoder-composition--maxruns-fused-segmented`.

use fused_scan_mtf::corpora::{build_corpora, bzip2_compress, sha256_hex, Corpus};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode};
use fused_scan_mtf::l2_fused::{read_item_v4_l2_with_scan, V4L2Scratch};
use maxruns_fused_segmented::coloc_u24::{
    build_u24_coloc_col, build_u24_coloc_maxruns, walk_u24_coloc_flat, walk_u24_ref_2ptr,
    RefVecScratch,
};
use maxruns_fused_segmented::maxruns_u32::{build_u32_col, fill_from_maxruns_u32, walk_u32_flat};
use maxruns_fused_segmented::pipeline::{decode_1t, decode_parallel_magic, Backend, WorkerState};
use maxruns_fused_segmented::seg_arena::SegArena;
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::{Path, PathBuf};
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
    // SAFETY: `ts` is a valid stack pointer to `Timespec`.
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

fn read_vm_hwm_kib() -> usize {
    if let Ok(text) = std::fs::read_to_string("/proc/self/status") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<usize>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    let mut i = 0;
    while i < buf.len() {
        acc = acc.wrapping_add(buf[i]);
        buf[i] = acc.wrapping_add(1);
        i += 64;
    }
    black_box(acc);
}

fn median_f64(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn spread_ratio(xs: &[f64]) -> f64 {
    let mut mn = f64::INFINITY;
    let mut mx = 0.0f64;
    for &x in xs {
        if x < mn {
            mn = x;
        }
        if x > mx {
            mx = x;
        }
    }
    if mn <= 0.0 {
        f64::INFINITY
    } else {
        mx / mn
    }
}

fn paired_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    assert_eq!(cand.len(), base.len());
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(&c, &b)| c / b).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median_f64(&ratios);
    // Deterministic 2000-resample bootstrap 95% CI on median paired ratio.
    let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ (n as u64);
    let mut boots = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for s in &mut sample {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *s = ratios[(x as usize) % n];
        }
        boots.push(median_f64(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950], wins)
}

fn collect_repo_files(dir: &Path, ext: &str, max_bytes: usize) -> Vec<u8> {
    let mut paths = Vec::new();
    fn walk_dir(d: &Path, ext: &str, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(d) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    walk_dir(&p, ext, out);
                } else if p.extension().and_then(|s| s.to_str()) == Some(ext) {
                    out.push(p);
                }
            }
        }
    }
    walk_dir(dir, ext, &mut paths);
    paths.sort();
    let mut raw = Vec::new();
    for p in paths {
        if let Ok(bytes) = std::fs::read(&p) {
            raw.extend_from_slice(&bytes);
            if raw.len() >= max_bytes {
                raw.truncate(max_bytes);
                break;
            }
        }
    }
    raw
}

fn build_all_corpora(repo_root: &Path, wikidata_path: Option<&Path>) -> Vec<Corpus> {
    let mut list = build_corpora();
    // Add real repo prose (`docs_md`) and Rust source (`src_rs`) ~6 MiB each for real-text checks.
    let docs_raw = collect_repo_files(&repo_root.join("docs"), "md", 6 * 1024 * 1024);
    if docs_raw.len() >= 1_000_000 {
        let bz2 = bzip2_compress(&docs_raw, 9);
        let raw_sha256 = sha256_hex(&docs_raw);
        let bz2_sha256 = sha256_hex(&bz2);
        list.push(Corpus {
            name: "docs_md",
            raw: docs_raw,
            bz2,
            raw_sha256,
            bz2_sha256,
        });
    }
    let src_raw = collect_repo_files(&repo_root.join("src"), "rs", 6 * 1024 * 1024);
    if src_raw.len() >= 1_000_000 {
        let bz2 = bzip2_compress(&src_raw, 9);
        let raw_sha256 = sha256_hex(&src_raw);
        let bz2_sha256 = sha256_hex(&bz2);
        list.push(Corpus {
            name: "src_rs",
            raw: src_raw,
            bz2,
            raw_sha256,
            bz2_sha256,
        });
    }
    if let Some(wp) = wikidata_path {
        if let Ok(bz2) = std::fs::read(wp) {
            let raw = mibz2::decode(&bz2).expect("decode wikidata.bz2");
            let raw_sha256 = sha256_hex(&raw);
            let bz2_sha256 = sha256_hex(&bz2);
            list.push(Corpus {
                name: "wikidata",
                raw,
                bz2,
                raw_sha256,
                bz2_sha256,
            });
        }
    }
    list
}

/// Pre-decoded per-block inputs for Stage 1 isolated inverse-BWT benchmarking.
struct PreparedBlock {
    orig_ptr: u32,
    n: usize,
    route: BlockRoute,
    counts: [u32; 256],
    ll: Vec<u8>,
    maxruns: Vec<u32>,
    cap127_runs: Runs,
    expected_bwt: Vec<u8>,
}

fn prepare_blocks(bz2: &[u8]) -> Vec<PreparedBlock> {
    prepare_blocks_limit(bz2, 0)
}

fn prepare_blocks_limit(bz2: &[u8], max_blocks: usize) -> Vec<PreparedBlock> {
    let level = (bz2[3] - b'0') as u32;
    let kernels = Kernels::detect();
    let mut br = Bits::at(bz2, 32);
    let mut scan_sc = ScanScratch::default();
    let mut f_scan = fused_scan_mtf::fused_huff::FusedScanScratch::default();
    let mut l2 = V4L2Scratch::new(RouteMode::Adaptive, true);
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut blocks = Vec::new();
    let mut bit = 32u64;

    while let Item::Block(b) = read_item_with_scratch(&mut br, level, syms, &mut scan_sc).unwrap() {
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let n = mtf::mtf(&b, &mut ll, &mut counts, kernels).unwrap();
        let mut cap127_runs = Runs::default();
        let _ = runs::front(&b, &mut cap127_runs, kernels).unwrap();

        let _ = read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scan, &mut l2).unwrap();
        assert_eq!(l2.total_rows, n);
        let route = l2.route;
        let maxruns = if route == BlockRoute::Runs {
            l2.maximal.clone()
        } else {
            Vec::new()
        };

        let mut expected_bwt = Vec::new();
        if max_blocks == 0 && n > 0 {
            seg.invert(&ll, &counts, b.orig_ptr, &mut expected_bwt);
        }

        blocks.push(PreparedBlock {
            orig_ptr: b.orig_ptr,
            n,
            route,
            counts,
            ll,
            maxruns,
            cap127_runs,
            expected_bwt,
        });
        bit = br.bit_pos();
        syms = b.syms;
        if max_blocks > 0 && blocks.len() >= max_blocks {
            break;
        }
    }
    blocks
}

fn cmd_verify(corpora: &[Corpus]) {
    let mut ws = WorkerState::default();
    let mut total_checks = 0usize;
    println!("corpus\traw_bytes\tbz2_bytes\traw_sha256\tbz2_sha256\tstatus");
    for c in corpora {
        let ref_out = mibz2::decode(&c.bz2).expect("mibz2::decode");
        assert_eq!(ref_out, c.raw, "{}: mibz2::decode", c.name);
        let rsha = sha256_hex(&c.raw);
        let bsha = sha256_hex(&c.bz2);
        for backend in [Backend::L2U32, Backend::L2U24, Backend::Bailout2316] {
            let out = decode_1t(&c.bz2, backend, &mut ws).unwrap();
            assert_eq!(out, c.raw, "{}: 1t {backend:?}", c.name);
            total_checks += 1;
        }
        for backend in [Backend::L2U32, Backend::L2U24] {
            for scalar in [false, true] {
                let out = decode_parallel_magic(&c.bz2, 2, backend, scalar).unwrap();
                assert_eq!(out, c.raw, "{}: par2 {backend:?} scalar={scalar}", c.name);
                total_checks += 1;
            }
        }
        println!(
            "{}\t{}\t{}\t{}\t{}\tPASS",
            c.name,
            c.raw.len(),
            c.bz2.len(),
            &rsha[..16],
            &bsha[..16]
        );
    }
    println!("VERIFY_PASS: 0 mismatches across {total_checks} end-to-end checks");
}

fn cmd_bench_stage1(corpora: &[Corpus], build_tag: &str, rounds: usize, cold: bool) {
    let target_names = ["text", "docs_md", "src_rs", "records", "random"];
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let kernels = Kernels::detect();

    println!(
        "# Stage 1 Isolated Inverse-BWT (build={build_tag}, cache={}, rounds={rounds})",
        if cold { "COLD64M" } else { "WARM" }
    );
    println!("corpus\troute\tblocks\tbytes\tarm\tmed_total_ms\tmed_build_ms\tmed_walk_ms\tratio_vs_c0\tci_lo\tci_hi\twins\tspread\tvalid\tlf_kib\tscratch_kib");

    for c in corpora {
        if !target_names.contains(&c.name) {
            continue;
        }
        let blocks = prepare_blocks(&c.bz2);
        let is_runs = blocks.iter().all(|b| b.route == BlockRoute::Runs);
        let total_bytes: usize = blocks.iter().map(|b| b.n).sum();
        let route_str = if is_runs { "Runs" } else { "Column" };

        let arms: Vec<&str> = if is_runs {
            vec![
                "C0_ship_seg",
                "C1_ref_u24_2ptr",
                "V1_u32_maxruns",
                "V1b_u32_maxruns_hyb",
                "V2a_u24_coloc_v8_u4",
                "V2a_u24_coloc_v8_u8",
                "V2b_u24_coloc_hyb_u4",
                "V2b_u24_coloc_hyb_u8",
            ]
        } else {
            vec![
                "C0_ship_seg",
                "C1_ref_u24_2ptr",
                "V1_u32_col",
                "V2c_u24_coloc_col_u4",
                "V2c_u24_coloc_col_u8",
            ]
        };

        let mut seg_ctrl = Segmented::default();
        let mut tt_u32 = Vec::new();
        let mut buf_u24 = Vec::new();
        let mut arena = SegArena::default();
        let mut ref_s = RefVecScratch::default();
        let mut out = Vec::new();

        let n_arms = arms.len();
        let mut tot_ms = vec![Vec::with_capacity(rounds); n_arms];
        let mut bld_ms = vec![Vec::with_capacity(rounds); n_arms];
        let mut wlk_ms = vec![Vec::with_capacity(rounds); n_arms];
        let mut lf_kib = vec![0usize; n_arms];
        let mut sc_kib = vec![0usize; n_arms];

        let total_rounds = rounds + 2; // 2 warmups
        for r in 0..total_rounds {
            for step in 0..n_arms {
                let ai = (step + r) % n_arms;
                let arm = arms[ai];
                if cold {
                    evict_l3(&mut evict);
                }
                let mut sum_bld = 0u64;
                let mut sum_wlk = 0u64;
                let t0 = thread_cpu_ns();
                for blk in &blocks {
                    if blk.n == 0 {
                        continue;
                    }
                    match arm {
                        "C0_ship_seg" => {
                            let tb = thread_cpu_ns();
                            if is_runs {
                                seg_ctrl.invert_runs(
                                    &blk.cap127_runs,
                                    blk.n,
                                    blk.orig_ptr,
                                    &mut out,
                                    kernels,
                                );
                            } else {
                                seg_ctrl.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                            }
                            let te = thread_cpu_ns();
                            sum_wlk += te.saturating_sub(tb);
                        }
                        "C1_ref_u24_2ptr" => {
                            let tb = thread_cpu_ns();
                            let layout = if is_runs {
                                build_u24_coloc_maxruns(
                                    &blk.maxruns,
                                    &blk.counts,
                                    false,
                                    &mut buf_u24,
                                )
                            } else {
                                build_u24_coloc_col(&blk.ll, &blk.counts, &mut buf_u24)
                            };
                            let tw = thread_cpu_ns();
                            walk_u24_ref_2ptr(
                                &mut buf_u24,
                                blk.n,
                                blk.orig_ptr,
                                &blk.counts,
                                &layout,
                                &mut ref_s,
                                &mut out,
                            );
                            let te = thread_cpu_ns();
                            sum_bld += tw.saturating_sub(tb);
                            sum_wlk += te.saturating_sub(tw);
                            lf_kib[ai] = lf_kib[ai].max(layout.total_bytes / 1024);
                            sc_kib[ai] = sc_kib[ai].max(ref_s.allocated_bytes() / 1024);
                        }
                        "V1_u32_maxruns" | "V1b_u32_maxruns_hyb" | "V1_u32_col" => {
                            let tb = thread_cpu_ns();
                            if arm == "V1_u32_col" {
                                build_u32_col(&blk.ll, &blk.counts, &mut tt_u32);
                            } else {
                                fill_from_maxruns_u32(
                                    &blk.maxruns,
                                    &blk.counts,
                                    blk.n,
                                    arm == "V1b_u32_maxruns_hyb",
                                    &mut tt_u32,
                                );
                            }
                            let tw = thread_cpu_ns();
                            walk_u32_flat(&mut tt_u32, blk.n, blk.orig_ptr, &mut arena, &mut out);
                            let te = thread_cpu_ns();
                            sum_bld += tw.saturating_sub(tb);
                            sum_wlk += te.saturating_sub(tw);
                            lf_kib[ai] = lf_kib[ai].max((blk.n * 4) / 1024);
                            sc_kib[ai] = sc_kib[ai].max(arena.allocated_bytes() / 1024);
                        }
                        "V2a_u24_coloc_v8_u4"
                        | "V2a_u24_coloc_v8_u8"
                        | "V2b_u24_coloc_hyb_u4"
                        | "V2b_u24_coloc_hyb_u8"
                        | "V2c_u24_coloc_col_u4"
                        | "V2c_u24_coloc_col_u8" => {
                            let tb = thread_cpu_ns();
                            let layout = if arm.starts_with("V2c") {
                                build_u24_coloc_col(&blk.ll, &blk.counts, &mut buf_u24)
                            } else {
                                build_u24_coloc_maxruns(
                                    &blk.maxruns,
                                    &blk.counts,
                                    arm.starts_with("V2b"),
                                    &mut buf_u24,
                                )
                            };
                            let tw = thread_cpu_ns();
                            if arm.ends_with("u4") {
                                walk_u24_coloc_flat::<4>(
                                    &mut buf_u24,
                                    blk.n,
                                    blk.orig_ptr,
                                    &blk.counts,
                                    &layout,
                                    &mut arena,
                                    &mut out,
                                );
                            } else {
                                walk_u24_coloc_flat::<8>(
                                    &mut buf_u24,
                                    blk.n,
                                    blk.orig_ptr,
                                    &blk.counts,
                                    &layout,
                                    &mut arena,
                                    &mut out,
                                );
                            }
                            let te = thread_cpu_ns();
                            sum_bld += tw.saturating_sub(tb);
                            sum_wlk += te.saturating_sub(tw);
                            lf_kib[ai] = lf_kib[ai].max(layout.total_bytes / 1024);
                            sc_kib[ai] = sc_kib[ai].max(arena.allocated_bytes() / 1024);
                        }
                        _ => unreachable!(),
                    }
                    if r == 0 {
                        assert_eq!(out, blk.expected_bwt, "{}: {arm} mismatch", c.name);
                    }
                    black_box(out.len());
                }
                let t1 = thread_cpu_ns();
                if r >= 2 {
                    tot_ms[ai].push((t1.saturating_sub(t0)) as f64 / 1e6);
                    bld_ms[ai].push(sum_bld as f64 / 1e6);
                    wlk_ms[ai].push(sum_wlk as f64 / 1e6);
                }
            }
        }

        let base = &tot_ms[0];
        let c1_base = &tot_ms[1];
        for ai in 0..n_arms {
            let med_t = median_f64(&tot_ms[ai]);
            let med_b = median_f64(&bld_ms[ai]);
            let med_w = median_f64(&wlk_ms[ai]);
            let (rat, lo, hi, wins) = paired_ratio_ci(&tot_ms[ai], base);
            let sp = spread_ratio(&tot_ms[ai]);
            let valid = if sp <= 1.25 { "VALID" } else { "VOID" };
            println!(
                "{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.3}\t{}\t{}\t{}",
                c.name,
                route_str,
                blocks.len(),
                total_bytes,
                arms[ai],
                med_t,
                med_b,
                med_w,
                rat,
                lo,
                hi,
                wins,
                rounds,
                sp,
                valid,
                lf_kib[ai],
                sc_kib[ai]
            );
            if ai >= 4 {
                let (rc1, lo1, hi1, w1) = paired_ratio_ci(&tot_ms[ai], c1_base);
                eprintln!(
                    "  [vs C1_ref_u24_2ptr] {} {}: {:.4} [{:.4}, {:.4}] ({}/{})",
                    c.name, arms[ai], rc1, lo1, hi1, w1, rounds
                );
            }
        }
    }
}

fn cmd_bench_e2e(corpora: &[Corpus], build_tag: &str, rounds: usize, cold: bool) {
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let kernels = Kernels::detect();
    let mut ws = WorkerState::default();

    println!(
        "# Stage 2 Paid End-to-End 1T (build={build_tag}, cache={}, rounds={rounds})",
        if cold { "COLD64M" } else { "WARM" }
    );
    println!("corpus\traw_bytes\tarm\tmed_cpu_ms\tratio_vs_ship1t\tci_lo\tci_hi\twins\tratio_vs_seg1t\tseg_lo\tseg_hi\tspread\tvalid");

    let arms = [
        "E0_ship_1t",
        "E0_ship_seg_1t",
        "E0_bailout_2316",
        "E1_l2_u32",
        "E2_l2_u24",
    ];
    let n_arms = arms.len();

    for c in corpora {
        let mut times = vec![Vec::with_capacity(rounds); n_arms];
        let total_rounds = rounds + 2;
        for r in 0..total_rounds {
            for step in 0..n_arms {
                let ai = (step + r) % n_arms;
                let arm = arms[ai];
                if cold {
                    evict_l3(&mut evict);
                }
                let t0 = thread_cpu_ns();
                let out = match arm {
                    "E0_ship_1t" => mibz2::decode(&c.bz2).unwrap(),
                    "E0_ship_seg_1t" => mibz2::decode_with::<Segmented>(&c.bz2, kernels).unwrap(),
                    "E0_bailout_2316" => decode_1t(&c.bz2, Backend::Bailout2316, &mut ws).unwrap(),
                    "E1_l2_u32" => decode_1t(&c.bz2, Backend::L2U32, &mut ws).unwrap(),
                    "E2_l2_u24" => decode_1t(&c.bz2, Backend::L2U24, &mut ws).unwrap(),
                    _ => unreachable!(),
                };
                let t1 = thread_cpu_ns();
                if r == 0 {
                    assert_eq!(out.len(), c.raw.len(), "{}: {arm} len mismatch", c.name);
                }
                black_box(out.len());
                if r >= 2 {
                    times[ai].push((t1.saturating_sub(t0)) as f64 / 1e6);
                }
            }
        }
        let base_ship = &times[0];
        let base_seg = &times[1];
        for ai in 0..n_arms {
            let med = median_f64(&times[ai]);
            let (r0, lo0, hi0, w0) = paired_ratio_ci(&times[ai], base_ship);
            let (r1, lo1, hi1, _) = paired_ratio_ci(&times[ai], base_seg);
            let sp = spread_ratio(&times[ai]);
            let valid = if sp <= 1.25 { "VALID" } else { "VOID" };
            println!(
                "{}\t{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{}",
                c.name,
                c.raw.len(),
                arms[ai],
                med,
                r0,
                lo0,
                hi0,
                w0,
                rounds,
                r1,
                lo1,
                hi1,
                sp,
                valid
            );
        }
    }

    // Parallel t=2 wall-clock diagnostic
    println!(
        "# Stage 2 Paid End-to-End 2T Wall (build={build_tag}, cache={}, rounds={rounds})",
        if cold { "COLD64M" } else { "WARM" }
    );
    println!("corpus\traw_bytes\tarm\tmed_wall_ms\tratio_vs_par2\tci_lo\tci_hi\twins\tspread\tvalid\tvmhwm_kib");
    let par_arms = ["E0_ship_par2", "E3_par2_u32", "E3_par2_u24"];
    for c in corpora {
        let mut times = vec![Vec::with_capacity(rounds); par_arms.len()];
        let total_rounds = rounds + 2;
        for r in 0..total_rounds {
            for step in 0..par_arms.len() {
                let ai = (step + r) % par_arms.len();
                let arm = par_arms[ai];
                if cold {
                    evict_l3(&mut evict);
                }
                let t0 = Instant::now();
                let out = match arm {
                    "E0_ship_par2" => mibz2::decode_parallel(&c.bz2, 2).unwrap(),
                    "E3_par2_u32" => {
                        decode_parallel_magic(&c.bz2, 2, Backend::L2U32, false).unwrap()
                    }
                    "E3_par2_u24" => {
                        decode_parallel_magic(&c.bz2, 2, Backend::L2U24, false).unwrap()
                    }
                    _ => unreachable!(),
                };
                let dt = t0.elapsed().as_secs_f64() * 1e3;
                if r == 0 {
                    assert_eq!(out.len(), c.raw.len());
                }
                black_box(out.len());
                if r >= 2 {
                    times[ai].push(dt);
                }
            }
        }
        let base = &times[0];
        let hwm = read_vm_hwm_kib();
        for ai in 0..par_arms.len() {
            let med = median_f64(&times[ai]);
            let (rat, lo, hi, w) = paired_ratio_ci(&times[ai], base);
            let sp = spread_ratio(&times[ai]);
            let valid = if sp <= 1.25 { "VALID" } else { "VOID" };
            println!(
                "{}\t{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.3}\t{}\t{}",
                c.name,
                c.raw.len(),
                par_arms[ai],
                med,
                rat,
                lo,
                hi,
                w,
                rounds,
                sp,
                valid,
                hwm
            );
        }
    }
}

#[inline(never)]
fn callgrind_s1_region(
    arm: &str,
    blocks: &[PreparedBlock],
    is_runs: bool,
    kernels: Kernels,
) -> usize {
    let mut seg = Segmented::default();
    let mut tt = Vec::new();
    let mut buf = Vec::new();
    let mut arena = SegArena::default();
    let mut ref_s = RefVecScratch::default();
    let mut tmp = Vec::new();
    let mut acc = 0usize;
    for blk in blocks {
        if blk.n == 0 {
            continue;
        }
        match arm {
            "S1_C0_ship_seg" => {
                if is_runs {
                    seg.invert_runs(&blk.cap127_runs, blk.n, blk.orig_ptr, &mut tmp, kernels);
                } else {
                    seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut tmp);
                }
            }
            "S1_C1_ref_u24" => {
                let l = if is_runs {
                    build_u24_coloc_maxruns(&blk.maxruns, &blk.counts, false, &mut buf)
                } else {
                    build_u24_coloc_col(&blk.ll, &blk.counts, &mut buf)
                };
                walk_u24_ref_2ptr(
                    &mut buf,
                    blk.n,
                    blk.orig_ptr,
                    &blk.counts,
                    &l,
                    &mut ref_s,
                    &mut tmp,
                );
            }
            "S1_V1_u32" => {
                if is_runs {
                    fill_from_maxruns_u32(&blk.maxruns, &blk.counts, blk.n, false, &mut tt);
                } else {
                    build_u32_col(&blk.ll, &blk.counts, &mut tt);
                }
                walk_u32_flat(&mut tt, blk.n, blk.orig_ptr, &mut arena, &mut tmp);
            }
            "S1_V2a_u24_u8" | "S1_V2b_u24_u8" => {
                let l = if is_runs {
                    build_u24_coloc_maxruns(
                        &blk.maxruns,
                        &blk.counts,
                        arm == "S1_V2b_u24_u8",
                        &mut buf,
                    )
                } else {
                    build_u24_coloc_col(&blk.ll, &blk.counts, &mut buf)
                };
                walk_u24_coloc_flat::<8>(
                    &mut buf,
                    blk.n,
                    blk.orig_ptr,
                    &blk.counts,
                    &l,
                    &mut arena,
                    &mut tmp,
                );
            }
            _ => unreachable!(),
        }
        acc = acc.wrapping_add(tmp.len());
    }
    black_box(acc)
}

#[inline(never)]
fn callgrind_e2e_region(arm: &str, bz2: &[u8], kernels: Kernels) -> usize {
    let mut ws = WorkerState::default();
    let out = match arm {
        "E0_ship_seg_1t" => mibz2::decode_with::<Segmented>(bz2, kernels).unwrap(),
        "E0_bailout_2316" => decode_1t(bz2, Backend::Bailout2316, &mut ws).unwrap(),
        "E1_l2_u32" => decode_1t(bz2, Backend::L2U32, &mut ws).unwrap(),
        "E2_l2_u24" => decode_1t(bz2, Backend::L2U24, &mut ws).unwrap(),
        _ => panic!("unknown e2e callgrind arm {arm}"),
    };
    black_box(out.len())
}

fn cmd_callgrind_file(arm: &str, bz2_path: &str, max_blocks: usize) {
    let bz2 = std::fs::read(bz2_path).expect("read bz2 file for callgrind");
    let kernels = Kernels::detect();
    if arm.starts_with("S1_") {
        let blocks = prepare_blocks_limit(&bz2, max_blocks);
        let is_runs = blocks.iter().all(|b| b.route == BlockRoute::Runs);
        let acc = callgrind_s1_region(arm, &blocks, is_runs, kernels);
        black_box(acc);
    } else {
        let n = callgrind_e2e_region(arm, &bz2, kernels);
        black_box(n);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: maxruns-fused-segmented <verify|bench-stage1|bench-e2e|dump-bz2|callgrind-file> [opts]");
        std::process::exit(2);
    }
    if args[1] == "callgrind-file" {
        let arm = args.get(2).expect("arm");
        let bz2_path = args.get(3).expect("bz2_path");
        let max_blocks: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        cmd_callgrind_file(arm, bz2_path, max_blocks);
        return;
    }

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let wikidata_path = std::env::var("WIKIDATA_BZ2").ok().map(PathBuf::from);
    let corpora = build_all_corpora(&repo_root, wikidata_path.as_deref());

    match args[1].as_str() {
        "verify" => cmd_verify(&corpora),
        "dump-bz2" => {
            let name = args.get(2).expect("corpus name");
            let out_path = args.get(3).expect("out path");
            let c = corpora
                .iter()
                .find(|x| x.name == name)
                .unwrap_or_else(|| panic!("unknown corpus {name}"));
            std::fs::write(out_path, &c.bz2).expect("write bz2");
        }
        "bench-stage1" => {
            let build_tag = args.get(2).map(String::as_str).unwrap_or("default");
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let cold = args.get(4).map(String::as_str) == Some("cold");
            cmd_bench_stage1(&corpora, build_tag, rounds, cold);
        }
        "bench-e2e" => {
            let build_tag = args.get(2).map(String::as_str).unwrap_or("default");
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let cold = args.get(4).map(String::as_str) == Some("cold");
            cmd_bench_e2e(&corpora, build_tag, rounds, cold);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
