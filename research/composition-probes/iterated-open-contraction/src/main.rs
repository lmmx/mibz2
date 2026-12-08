#![forbid(unsafe_code)]

mod corpora;
mod open1;
mod open2;

use corpora::{
    build_guard_corpora, extract_blocks, load_or_build_wikidata_bz2, sha256_hex, BlockCase,
};
use mibz2::bwt::InverseBwt;
use mibz2::{ErrorKind, Kernels};
use open1::{walk_perm, LanesArena, Open1Kernel};
use open2::{census_strips_arr, LabelledPerm, Level2Scratch};
use std::path::PathBuf;

/// Read steal-free thread CPU time in nanoseconds from `/proc/thread-self/schedstat`
/// (100% `#![forbid(unsafe_code)]`).
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").expect("read schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

/// Read peak process resident set size (`VmHWM` in KiB) from `/proc/self/status`.
fn vm_hwm_kib() -> usize {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0]);
    }
    std::hint::black_box(acc);
}

fn verify_malformed_parity() {
    let cases: [(&str, &[u8], ErrorKind); 8] = [
        ("empty", b"", ErrorKind::Empty),
        ("short_hdr", b"BZh", ErrorKind::NotBz2),
        ("bad_magic", b"NOPE1234", ErrorKind::NotBz2),
        ("bad_level_0", b"BZh012345678", ErrorKind::NotBz2),
        (
            "bad_block_magic",
            b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00",
            ErrorKind::BadBlockMagic,
        ),
        (
            "truncated_mid",
            b"BZh9\x31\x41\x59\x26\x53\x59\x00",
            ErrorKind::Truncated,
        ),
        (
            "bad_stream_crc",
            b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x01",
            ErrorKind::StreamCrc {
                stored: 1,
                computed: 0,
            },
        ),
        (
            "trailing_garbage",
            b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00GARB",
            ErrorKind::TrailingData,
        ),
    ];
    for (name, bytes, expect) in &cases {
        let err = mibz2::decode(bytes).expect_err(name);
        assert_eq!(
            &err.kind, expect,
            "malformed case {name}: got {:?}",
            err.kind
        );
    }
    println!("MALFORMED_PARITY_OK\tcases={}", cases.len());
}

fn verify_blocks_exact(name: &str, blocks: &[BlockCase], l1_list: &[u32], l2_list: &[u32]) {
    let mut k1 = Open1Kernel::default();
    let mut k2 = Level2Scratch::default();
    let mut p1 = LabelledPerm::default();
    let mut p2 = LabelledPerm::default();
    let mut arena = LanesArena::default();
    let mut out = Vec::new();
    let mut checked = 0usize;

    for b in blocks {
        for &l1 in l1_list {
            k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
            walk_perm(&mut p1, b.n, &mut arena, &mut out);
            assert_eq!(
                sha256_hex(&out),
                b.expected_ibwt_sha256,
                "{name} block {} Open1(l1={l1}) SHA-256 mismatch",
                b.index
            );
            for &l2 in l2_list {
                k2.contract(&p1, l2, l1, &mut p2);
                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                assert_eq!(
                    sha256_hex(&out),
                    b.expected_ibwt_sha256,
                    "{name} block {} Open2(l1={l1},l2={l2}) SHA-256 mismatch",
                    b.index
                );
                k2.contract_onehop(&p1, l2, l1, &mut p2);
                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                assert_eq!(
                    sha256_hex(&out),
                    b.expected_ibwt_sha256,
                    "{name} block {} OneHop(l1={l1},l2={l2}) SHA-256 mismatch",
                    b.index
                );
                checked += 2;
            }
        }
    }
    println!(
        "EXACT_OK\t{name}\tblocks={}\tchecks={checked}",
        blocks.len()
    );
}

fn run_compare_l1_l2(name: &str, blocks: &[BlockCase]) {
    let mut k1 = Open1Kernel::default();
    let mut k2 = Level2Scratch::default();
    let mut p1 = LabelledPerm::default();
    let mut p2 = LabelledPerm::default();

    println!(
        "# COMPARE_OPEN1_VS_OPEN2 corpus={name} blocks={}",
        blocks.len()
    );
    println!("mode\tl1\tl2\tm_out\tstrips_tot\tsteps_tot\twords_out\tspell_kb\treused_pct\tnotes");

    // 1. Single-level Open^1(L) across L = 1..64
    for &l in &[1u32, 2, 4, 8, 12, 16, 24, 32, 48, 64] {
        let (mut m, mut st, mut steps, mut words, mut sp) = (0, 0, 0, 0, 0);
        for b in blocks {
            let s = k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l, &mut p1);
            m += s.m;
            st += s.thick_strips;
            steps += s.elim_steps;
            words += s.words;
            sp += s.spelling_bytes;
        }
        println!(
            "Open1\t{l}\t-\t{m}\t{st}\t{steps}\t{words}\t{:.1}\t-\tsingle-level",
            sp as f64 / 1024.0
        );
    }

    // 2. Two-level Open^2(L1, L2) with live-word pruning + V3_onehop(L1, L2)
    for &(l1, l2) in &[
        (16u32, 1u32),
        (16, 4),
        (16, 8),
        (16, 16),
        (32, 1),
        (32, 4),
        (32, 8),
        (32, 16),
        (48, 16),
        (64, 16),
    ] {
        let (mut m2, mut s_tot, mut steps_tot, mut w2, mut sp2, mut reused) = (0, 0, 0, 0, 0, 0);
        let (mut oh_m, mut oh_w, mut oh_sp, mut oh_reused) = (0, 0, 0, 0);
        for b in blocks {
            let st1 = k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
            let st2 = k2.contract(&p1, l2, l1, &mut p2);
            m2 += st2.m_out;
            s_tot += st1.thick_strips + st2.strips;
            steps_tot += st1.elim_steps + st2.elim_steps;
            w2 += st2.words_out;
            sp2 += st2.spelling_out;
            reused += st2.reused_edges;

            let soh = k2.contract_onehop(&p1, l2, l1, &mut p2);
            oh_m += soh.m_out;
            oh_w += soh.words_out;
            oh_sp += soh.spelling_out;
            oh_reused += soh.reused_edges;
        }
        println!(
            "Open2\t{l1}\t{l2}\t{m2}\t{s_tot}\t{steps_tot}\t{w2}\t{:.1}\t{:.1}\tpruned-live-dict",
            sp2 as f64 / 1024.0,
            100.0 * reused as f64 / m2.max(1) as f64
        );
        println!(
            "OneHop\t{l1}\t{l2}\t{oh_m}\t-\t-\t{oh_w}\t{:.1}\t{:.1}\t0-elim-1hop",
            oh_sp as f64 / 1024.0,
            100.0 * oh_reused as f64 / oh_m.max(1) as f64
        );
    }
    let _ = census_strips_arr;
}

fn median_f64(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.total_cmp(b));
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

/// Paired log-ratio geometric mean and 95% t-CI (df = n-1).
fn paired_ci(cand: &[f64], ctrl: &[f64]) -> (f64, f64, f64, bool) {
    let n = cand.len();
    let logs: Vec<f64> = cand
        .iter()
        .zip(ctrl.iter())
        .map(|(&a, &b)| (a / b).ln())
        .collect();
    let mean = logs.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        logs.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let se = (var / n as f64).sqrt();
    // Critical t_0.975 for df=6..14
    let t = match n.saturating_sub(1) {
        1 => 12.706,
        2 => 4.303,
        3 => 3.182,
        4 => 2.776,
        5 => 2.571,
        6 => 2.447,
        7 => 2.365,
        8 => 2.306,
        9 => 2.262,
        10 => 2.228,
        _ => 2.179,
    };
    let gm = mean.exp();
    let lo = (mean - t * se).exp();
    let hi = (mean + t * se).exp();
    let c_max = cand.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let b_min = ctrl.iter().cloned().fold(f64::INFINITY, f64::min);
    let c_min = cand.iter().cloned().fold(f64::INFINITY, f64::min);
    let b_max = ctrl.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let zero_overlap = c_max < b_min || c_min > b_max;
    (gm, lo, hi, zero_overlap)
}

#[derive(Clone, Copy)]
enum Arm {
    ShippedOpen16,
    LocalOpen(u32),
    Open2(u32, u32),
    OneHop(u32, u32),
}

fn run_bench_suite(
    name: &str,
    blocks: &[BlockCase],
    repeats: usize,
    inner_loops: usize,
    cold: bool,
    arms: &[(&str, Arm)],
) {
    let kernels = Kernels::detect();
    let mut ship_open = mibz2::bwt::OpenCells::default();
    let mut k1 = Open1Kernel::default();
    let mut k2 = Level2Scratch::default();
    let mut p1 = LabelledPerm::default();
    let mut p2 = LabelledPerm::default();
    let mut arena = LanesArena::default();
    let mut out = Vec::new();
    let mut evict_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let n_arms = arms.len();
    let mut times_ms = vec![Vec::with_capacity(repeats); n_arms];
    let mut c1_ms = vec![0.0f64; n_arms];
    let mut c2_ms = vec![0.0f64; n_arms];
    let mut e_ms = vec![0.0f64; n_arms];

    // Warmup
    for b in blocks {
        ship_open.invert_runs(&b.runs, b.n, b.orig_ptr, &mut out, kernels);
        k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, 32, &mut p1);
        k2.contract(&p1, 16, 32, &mut p2);
        walk_perm(&mut p2, b.n, &mut arena, &mut out);
    }

    for rep in 0..repeats {
        for offset in 0..n_arms {
            let ai = (rep + offset) % n_arms;
            if cold {
                evict_l3(&mut evict_buf);
            }
            let record_phases = rep == repeats - 1 && inner_loops == 1;
            let t0 = thread_cpu_ns();
            let (mut dt1, mut dt2, mut dte) = (0u64, 0u64, 0u64);
            for _ in 0..inner_loops {
                match arms[ai].1 {
                    Arm::ShippedOpen16 => {
                        for b in blocks {
                            ship_open.invert_runs(&b.runs, b.n, b.orig_ptr, &mut out, kernels);
                            std::hint::black_box(out.as_ptr());
                        }
                    }
                    Arm::LocalOpen(l1) => {
                        for b in blocks {
                            if record_phases {
                                let a0 = thread_cpu_ns();
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                let a1 = thread_cpu_ns();
                                walk_perm(&mut p1, b.n, &mut arena, &mut out);
                                let a2 = thread_cpu_ns();
                                dt1 += a1 - a0;
                                dte += a2 - a1;
                            } else {
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                walk_perm(&mut p1, b.n, &mut arena, &mut out);
                            }
                            std::hint::black_box(out.as_ptr());
                        }
                    }
                    Arm::Open2(l1, l2) => {
                        for b in blocks {
                            if record_phases {
                                let a0 = thread_cpu_ns();
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                let a1 = thread_cpu_ns();
                                k2.contract(&p1, l2, l1, &mut p2);
                                let a2 = thread_cpu_ns();
                                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                                let a3 = thread_cpu_ns();
                                dt1 += a1 - a0;
                                dt2 += a2 - a1;
                                dte += a3 - a2;
                            } else {
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                k2.contract(&p1, l2, l1, &mut p2);
                                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                            }
                            std::hint::black_box(out.as_ptr());
                        }
                    }
                    Arm::OneHop(l1, l2) => {
                        for b in blocks {
                            if record_phases {
                                let a0 = thread_cpu_ns();
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                let a1 = thread_cpu_ns();
                                k2.contract_onehop(&p1, l2, l1, &mut p2);
                                let a2 = thread_cpu_ns();
                                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                                let a3 = thread_cpu_ns();
                                dt1 += a1 - a0;
                                dt2 += a2 - a1;
                                dte += a3 - a2;
                            } else {
                                k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, l1, &mut p1);
                                k2.contract_onehop(&p1, l2, l1, &mut p2);
                                walk_perm(&mut p2, b.n, &mut arena, &mut out);
                            }
                            std::hint::black_box(out.as_ptr());
                        }
                    }
                }
            }
            let t1 = thread_cpu_ns();
            times_ms[ai].push((t1 - t0) as f64 / (1e6 * inner_loops as f64));
            if record_phases {
                c1_ms[ai] = dt1 as f64 / 1e6;
                c2_ms[ai] = dt2 as f64 / 1e6;
                e_ms[ai] = dte as f64 / 1e6;
            }
        }
    }

    let mut c0_s = times_ms[0].clone();
    let _c0_med = median_f64(&mut c0_s);
    let c0_spread = c0_s[c0_s.len() - 1] / c0_s[0].max(1e-9);
    let valid_str = if c0_spread <= 1.25 { "VALID" } else { "NOISY" };
    println!(
        "# TIMING corpus={name} blocks={} repeats={repeats} inner={inner_loops} cache={} c0_spread={c0_spread:.4} ({valid_str}) vm_hwm_kib={}",
        blocks.len(),
        if cold { "COLD64M" } else { "WARM" },
        vm_hwm_kib()
    );
    println!("arm\tmed_ms\tmin_ms\tmax_ms\tgm_vs_c0\tci95_lo\tci95_hi\tzo\tc1_ms\tc2_ms\te_ms");
    for ai in 0..n_arms {
        let mut xs = times_ms[ai].clone();
        let med = median_f64(&mut xs);
        let mn = xs[0];
        let mx = xs[xs.len() - 1];
        let (gm, lo, hi, zo) = paired_ci(&times_ms[ai], &times_ms[0]);
        println!(
            "{}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{gm:.4}\t{lo:.4}\t{hi:.4}\t{zo}\t{:.2}\t{:.2}\t{:.2}",
            arms[ai].0, c1_ms[ai], c2_ms[ai], e_ms[ai]
        );
    }
    println!(
        "# SCRATCH_BYTES k1={} k2={} arena={} walk_fast={} walk_fallback={}",
        k1.scratch_bytes(),
        k2.scratch_bytes(),
        arena.scratch_bytes(),
        open1::WALK_FAST.swap(0, std::sync::atomic::Ordering::Relaxed),
        open1::WALK_FALLBACK.swap(0, std::sync::atomic::Ordering::Relaxed)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("compare");
    let windows_dir = PathBuf::from(
        args.get(2)
            .expect("usage: iterated-open-contraction <exact|compare|bench_dev|bench_confirm> <windows_dir> <cache_bz2>"),
    );
    let cache_bz2 = PathBuf::from(args.get(3).expect("missing cache_bz2 path"));
    let repo_root = PathBuf::from("../../..");

    let wikidata_bz2 = load_or_build_wikidata_bz2(&windows_dir, &cache_bz2);
    let all_wiki = extract_blocks(&wikidata_bz2);
    let open_wiki: Vec<BlockCase> = all_wiki.into_iter().filter(|b| b.open_admitted).collect();
    assert_eq!(open_wiki.len(), 233);
    let train_wiki = &open_wiki[..117];
    let heldout_wiki = &open_wiki[117..];

    let dev_arms = [
        ("C0_shipped_open16", Arm::ShippedOpen16),
        ("C1_local_open16", Arm::LocalOpen(16)),
        ("C2_local_open32", Arm::LocalOpen(32)),
        ("C3_local_open8", Arm::LocalOpen(8)),
        ("V2_open2_32_16", Arm::Open2(32, 16)),
        ("V2_open2_64_16", Arm::Open2(64, 16)),
        ("V2_open2_32_8", Arm::Open2(32, 8)),
        ("V2_open2_16_4", Arm::Open2(16, 4)),
        ("V2_open2_16_16", Arm::Open2(16, 16)),
        ("V3_onehop_16_1", Arm::OneHop(16, 1)),
        ("V3_onehop_32_1", Arm::OneHop(32, 1)),
        ("V3_onehop_32_4", Arm::OneHop(32, 4)),
    ];

    match mode {
        "exact" => {
            verify_malformed_parity();
            let all_wiki_again = extract_blocks(&wikidata_bz2);
            verify_blocks_exact("wikidata_all_431", &all_wiki_again, &[16, 32], &[1, 4, 16]);
            for (gname, gbz2) in build_guard_corpora(&repo_root) {
                let gblocks = extract_blocks(&gbz2);
                verify_blocks_exact(gname, &gblocks, &[16, 32], &[1, 4]);
            }
        }
        "compare" => {
            run_compare_l1_l2("wikidata_train117", train_wiki);
            for (gname, gbz2) in build_guard_corpora(&repo_root) {
                if gname == "text" {
                    let gblocks = extract_blocks(&gbz2);
                    run_compare_l1_l2(gname, &gblocks);
                }
            }
        }
        "bench_dev" => {
            run_bench_suite("wikidata_train117", train_wiki, 9, 1, false, &dev_arms);
            run_bench_suite("wikidata_train117", train_wiki, 9, 1, true, &dev_arms);
        }
        "diag" => {
            let diag_arms = [
                ("C0_shipped_open16", Arm::ShippedOpen16),
                ("C1_local_open16", Arm::LocalOpen(16)),
                ("V2_open2_32_16", Arm::Open2(32, 16)),
                ("V2_open2_16_4", Arm::Open2(16, 4)),
                ("V3_onehop_16_1", Arm::OneHop(16, 1)),
            ];
            run_bench_suite("wikidata_train117", train_wiki, 3, 1, false, &diag_arms);
        }
        "bench_confirm" => {
            let confirm_arms = [
                ("C0_shipped_open16", Arm::ShippedOpen16),
                ("C1_local_open16", Arm::LocalOpen(16)),
                ("C2_local_open32", Arm::LocalOpen(32)),
                ("V2_open2_32_16", Arm::Open2(32, 16)),
                ("V2_open2_16_4", Arm::Open2(16, 4)),
                ("V3_onehop_16_1", Arm::OneHop(16, 1)),
            ];
            run_bench_suite(
                "wikidata_heldout116",
                heldout_wiki,
                11,
                1,
                false,
                &confirm_arms,
            );
            run_bench_suite(
                "wikidata_heldout116",
                heldout_wiki,
                11,
                1,
                true,
                &confirm_arms,
            );
            for (gname, gbz2) in build_guard_corpora(&repo_root) {
                let gblocks = extract_blocks(&gbz2);
                let inner = match gname {
                    "onebyte" | "runs" => 16,
                    _ => 4,
                };
                run_bench_suite(gname, &gblocks, 7, inner, false, &confirm_arms);
            }
        }
        _ => panic!("unknown mode {mode}"),
    }
}
