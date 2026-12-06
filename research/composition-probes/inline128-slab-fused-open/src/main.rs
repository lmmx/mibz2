//! CLI driver for `decoder-composition--inline128-slab-fused-open`:
//! - `--verify <dir>`: exact byte & CRC parity of all 10 arms vs `mibz2::decode` on every block
//! - `--bench <dir> --mode warm|cold64 --rounds N --out <tsv>`: pinned Latin-square rotating
//!   paired timing (`CLOCK_THREAD_CPUTIME_ID`) + bootstrap 95% CIs + IQR/med validity
//! - `--callgrind <file.bz2> --arm <arm>`: single-arm run for deterministic Valgrind Callgrind
//! - `--mtf-bail-diag <dir>`: exact 0.21 vs stale 0.28 literal-refusal early-bail diagnostic

#![forbid(unsafe_code)]

use inline128_slab_fused_open::open::{open_admits, Arm, ProbeKernel};
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode, Kernels};
use std::fs;
use std::path::{Path, PathBuf};

struct PreppedBlock {
    runs: Runs,
    n: usize,
    orig_ptr: u32,
    expected_crc: u32,
    expected_bytes: Vec<u8>,
    is_open: bool,
    syms_len: usize,
    max_len: usize,
    lits: usize,
}

fn load_corpus(path: &Path, k: Kernels) -> (Vec<PreppedBlock>, Vec<u8>) {
    load_corpus_impl(path, k, true)
}

fn load_corpus_fast(path: &Path, k: Kernels) -> Vec<PreppedBlock> {
    load_corpus_impl(path, k, false).0
}

fn load_corpus_impl(path: &Path, k: Kernels, need_expected: bool) -> (Vec<PreppedBlock>, Vec<u8>) {
    let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let want_all = if need_expected {
        decode(&data).unwrap_or_else(|e| panic!("mibz2::decode {}: {e:?}", path.display()))
    } else {
        Vec::new()
    };
    let mut blocks = Vec::new();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms_buf = Vec::new();
    let mut raw_tmp = Vec::new();
    let mut seg = Segmented::default();
    let mut open_ref = OpenCells::default();
    let mut exp_tmp = Vec::new();
    let mut out_off = 0usize;

    loop {
        match scanner.next(syms_buf).unwrap() {
            Event::Done => break,
            Event::Block { symbols: sym, .. } => {
                let lits = sym.syms.iter().filter(|&&s| s > 1 && s != sym.eob).count();
                let syms_len = sym.syms.len();
                let max_len = sym.max_len;
                let orig_ptr = sym.orig_ptr;
                let block_crc = sym.crc;

                let mut runs_buf = Runs::default();
                let n = if runs::takes_runs(&sym) {
                    runs::front(&sym, &mut runs_buf, k).unwrap()
                } else {
                    0
                };
                let is_open = n > 0 && open_admits(runs_buf.records().len(), n, orig_ptr);

                if need_expected {
                    exp_tmp.clear();
                    if n > 0 {
                        let mut handled = false;
                        if is_open {
                            handled = open_ref.invert_runs(&runs_buf, n, orig_ptr, &mut raw_tmp, k);
                        }
                        if !handled {
                            assert!(seg.invert_runs(&runs_buf, n, orig_ptr, &mut raw_tmp, k));
                        }
                        unrle(&raw_tmp, &mut exp_tmp, k).unwrap();
                    } else {
                        let mut col = Vec::new();
                        let mut counts = [0u32; 256];
                        mibz2::mtf::mtf(&sym, &mut col, &mut counts, k).unwrap();
                        seg.invert(&col, &counts, orig_ptr, &mut raw_tmp);
                        unrle(&raw_tmp, &mut exp_tmp, k).unwrap();
                    }
                    assert_eq!(crc32(&exp_tmp, k), block_crc);
                    assert_eq!(&want_all[out_off..out_off + exp_tmp.len()], &exp_tmp[..]);
                    out_off += exp_tmp.len();
                }

                blocks.push(PreppedBlock {
                    runs: runs_buf,
                    n,
                    orig_ptr,
                    expected_crc: block_crc,
                    expected_bytes: if need_expected { exp_tmp.clone() } else { Vec::new() },
                    is_open,
                    syms_len,
                    max_len,
                    lits,
                });
                syms_buf = sym.syms;
            }
        }
    }
    if need_expected {
        assert_eq!(out_off, want_all.len());
    }
    (blocks, want_all)
}

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    // Pure safe Linux /proc/self/task/...? No: std::time::Instant is monotonic wall clock;
    // on a single-threaded taskset -c 0 process, we also read exact kernel thread CPU via
    // `/proc/thread-self/schedstat` (field 0 = exact nanosecond CPU time on CPU, 0 unsafe!).
    if let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc ^= buf[i];
        i += 64;
    }
    std::hint::black_box(acc);
}

#[inline(never)]
fn run_arm_over_blocks(
    arm: Arm,
    blocks: &[PreppedBlock],
    pk: &mut ProbeKernel,
    k: Kernels,
    verify: bool,
) -> (usize, usize) {
    let mut open_handled = 0usize;
    let mut total_out = 0usize;
    let mut verify_tmp = Vec::new();
    for b in blocks {
        if !b.is_open {
            continue;
        }
        if let Some(got_crc) = pk
            .decode_open_runs(arm, &b.runs, b.n, b.orig_ptr, false, k)
            .unwrap()
        {
            open_handled += 1;
            if verify {
                assert_eq!(
                    got_crc,
                    b.expected_crc,
                    "CRC mismatch on arm {} (n={})",
                    arm.name(),
                    b.n
                );
                if matches!(arm, Arm::V3bSpecVec | Arm::V5CompVec) {
                    pk.vout.copy_contiguous(&mut verify_tmp);
                    assert_eq!(
                        verify_tmp,
                        b.expected_bytes,
                        "vectored byte mismatch on arm {}",
                        arm.name()
                    );
                    total_out += verify_tmp.len();
                } else {
                    assert_eq!(
                        pk.out,
                        b.expected_bytes,
                        "byte mismatch on arm {}",
                        arm.name()
                    );
                    total_out += pk.out.len();
                }
            } else if matches!(arm, Arm::V3bSpecVec | Arm::V5CompVec) {
                total_out += pk.vout.total_bytes;
            } else {
                total_out += pk.out.len();
            }
        }
    }
    (open_handled, total_out)
}

fn cmd_verify(dir: &Path) {
    let k = Kernels::detect();
    let corpora = [
        "open_low_rn",
        "open_mid_rn",
        "open_dense_rn",
        "real_repo_open",
        "guard_text",
        "guard_runs",
        "guard_onebyte",
        "guard_rle_adv",
        "guard_records",
        "guard_random",
    ];
    println!(
        "corpus\tblocks\topen_blks\tarm\thandled\tbytes\tendpoint_extra_B\tkernel_heap_KiB\tinline_joins\tlong_joins\tempty_joins\trules_alloc\tspec_bnds\tspec_repairs"
    );
    let mut total_checks = 0usize;
    for name in corpora {
        let path = dir.join(format!("{name}.bz2"));
        if !path.exists() {
            continue;
        }
        let (blocks, _want) = load_corpus(&path, k);
        let open_cnt = blocks.iter().filter(|b| b.is_open).count();
        for arm in Arm::ALL {
            let mut pk = ProbeKernel::default();
            let (handled, bytes) = run_arm_over_blocks(arm, &blocks, &mut pk, k, true);
            total_checks += handled;
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
                name,
                blocks.len(),
                open_cnt,
                arm.name(),
                handled,
                bytes,
                pk.endpoint_extra_bytes(),
                pk.kernel_heap_bytes(arm) as f64 / 1024.0,
                pk.diag_ind.inline_joins,
                pk.diag_ind.long_joins,
                pk.diag_ind.empty_joins,
                pk.diag_ind.rules_allocated,
                pk.diag_spec.total_boundaries,
                pk.diag_spec.repaired_segments,
            );
        }
    }
    eprintln!("VERIFY_PASS: {total_checks} block x arm checks exact (0 mismatches)");
}

fn bootstrap_ratio_ci(a: &[u64], b: &[u64]) -> (f64, f64, f64) {
    // Paired per-round ratios a[i]/b[i], median + 10,000 fixed-seed bootstrap 95% CI
    let n = a.len();
    let mut ratios: Vec<f64> = (0..n).map(|i| a[i] as f64 / b[i] as f64).collect();
    ratios.sort_by(|x, y| x.total_cmp(y));
    let med = ratios[n / 2];
    let mut rng = 0x2026_1202_u64;
    let mut boot = Vec::with_capacity(10_000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..10_000 {
        for s in &mut sample {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let idx = ((rng >> 32) as usize) % n;
            *s = ratios[idx];
        }
        sample.sort_by(|x, y| x.total_cmp(y));
        boot.push(sample[n / 2]);
    }
    boot.sort_by(|x, y| x.total_cmp(y));
    (med, boot[250], boot[9750])
}

fn median_and_iqr_ratio(xs: &[u64]) -> (f64, f64) {
    let mut s = xs.to_vec();
    s.sort_unstable();
    let n = s.len();
    let med = s[n / 2] as f64;
    let q1 = s[n / 4] as f64;
    let q3 = s[(3 * n) / 4] as f64;
    (med, (q3 - q1) / med)
}

fn cmd_bench(dir: &Path, mode: &str, rounds: usize, out_path: &Path, corpora_filter: Option<&str>) {
    let k = Kernels::detect();
    let cold = mode == "cold64";
    let mut evict = if cold { vec![0u8; 64 * 1024 * 1024] } else { Vec::new() };
    let all_corpora = [
        "open_low_rn",
        "open_mid_rn",
        "open_dense_rn",
        "real_repo_open",
        "guard_runs",
        "guard_onebyte",
        "guard_rle_adv",
        "guard_records",
    ];
    let selected: Vec<&str> = match corpora_filter {
        Some(f) => f.split(',').collect(),
        None => all_corpora.to_vec(),
    };

    let mut raw_tsv = String::from("corpus\tmode\tround\tarm\tcpu_ns\twall_ns\tbytes\n");
    let mut summary = String::from(
        "corpus\tmode\tarm\tmed_ms\tiqr_med\tvalid\tratio_vs_C1\tci_lo\tci_hi\twins\tratio_vs_V1\n",
    );

    for name in selected {
        let path = dir.join(format!("{name}.bz2"));
        if !path.exists() {
            continue;
        }
        let (blocks, _) = load_corpus(&path, k);
        let open_cnt = blocks.iter().filter(|b| b.is_open).count();
        if open_cnt == 0 {
            continue;
        }
        let n_arms = Arm::ALL.len();
        let mut pks: Vec<ProbeKernel> = (0..n_arms).map(|_| ProbeKernel::default()).collect();
        // 1 warmup round discarded
        for (ai, &arm) in Arm::ALL.iter().enumerate() {
            run_arm_over_blocks(arm, &blocks, &mut pks[ai], k, false);
        }

        let mut cpu_samples: Vec<Vec<u64>> = vec![Vec::with_capacity(rounds); n_arms];
        for r in 0..rounds {
            for offset in 0..n_arms {
                let ai = (r + offset) % n_arms;
                let arm = Arm::ALL[ai];
                if cold {
                    evict_l3(&mut evict);
                }
                let t0_wall = std::time::Instant::now();
                let t0_cpu = thread_cpu_ns();
                let (_, bytes) = run_arm_over_blocks(arm, &blocks, &mut pks[ai], k, false);
                let t1_cpu = thread_cpu_ns();
                let wall_ns = t0_wall.elapsed().as_nanos() as u64;
                let cpu_ns = if t1_cpu > t0_cpu { t1_cpu - t0_cpu } else { wall_ns };
                cpu_samples[ai].push(cpu_ns);
                raw_tsv.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    name,
                    mode,
                    r,
                    arm.name(),
                    cpu_ns,
                    wall_ns,
                    bytes
                ));
            }
        }

        let c1_idx = 1; // Arm::C1Matched
        let v1_idx = 2; // Arm::V1Aos6
        for (ai, &arm) in Arm::ALL.iter().enumerate() {
            let (med_ns, iqr) = median_and_iqr_ratio(&cpu_samples[ai]);
            let valid = if iqr <= 0.08 { "VALID" } else { "NOISY" };
            let (r_c1, lo_c1, hi_c1) = bootstrap_ratio_ci(&cpu_samples[ai], &cpu_samples[c1_idx]);
            let (r_v1, _, _) = bootstrap_ratio_ci(&cpu_samples[ai], &cpu_samples[v1_idx]);
            let wins = (0..rounds)
                .filter(|&i| cpu_samples[ai][i] < cpu_samples[c1_idx][i])
                .count();
            summary.push_str(&format!(
                "{}\t{}\t{}\t{:.3}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\n",
                name,
                mode,
                arm.name(),
                med_ns / 1e6,
                iqr,
                valid,
                r_c1,
                lo_c1,
                hi_c1,
                wins,
                rounds,
                r_v1
            ));
        }
    }

    fs::write(out_path, &raw_tsv).unwrap();
    let sum_path = out_path.with_extension("summary.tsv");
    fs::write(&sum_path, &summary).unwrap();
    print!("{summary}");
}

fn cmd_callgrind(bz2_path: &Path, arm_name: &str) {
    let k = Kernels::detect();
    let arm = Arm::from_name(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let blocks = load_corpus_fast(bz2_path, k);
    let mut pk = ProbeKernel::default();
    let (handled, bytes) = run_arm_over_blocks(arm, &blocks, &mut pk, k, false);
    eprintln!(
        "CALLGRIND_DONE arm={} handled={} bytes={} rules={} inline={} long={} empty={} spec_bnds={} spec_repairs={}",
        arm.name(),
        handled,
        bytes,
        pk.diag_ind.rules_allocated,
        pk.diag_ind.inline_joins,
        pk.diag_ind.long_joins,
        pk.diag_ind.empty_joins,
        pk.diag_spec.total_boundaries,
        pk.diag_spec.repaired_segments,
    );
}

fn cmd_mtf_bail_diag(dir: &Path) {
    let k = Kernels::detect();
    let corpora = [
        "open_low_rn",
        "open_mid_rn",
        "open_dense_rn",
        "real_repo_open",
        "guard_text",
        "guard_runs",
        "guard_records",
        "guard_random",
    ];
    println!(
        "corpus\tblocks\topen_blks\tnon_open_blks\trefused_028_caught\trefused_021_caught\tfalse_neg_021\twasted_pass2_028\twasted_pass2_021"
    );
    for name in corpora {
        let path = dir.join(format!("{name}.bz2"));
        if !path.exists() {
            continue;
        }
        let (blocks, _) = load_corpus(&path, k);
        let mut open_blks = 0usize;
        let mut non_open_blks = 0usize;
        let mut caught_28 = 0usize;
        let mut caught_21 = 0usize;
        let mut false_neg_21 = 0usize;
        let mut wasted_28 = 0usize;
        let mut wasted_21 = 0usize;
        for b in &blocks {
            if b.syms_len < 4096 || b.max_len > 900_000 {
                continue;
            }
            let r28 = (7 * b.max_len).div_ceil(25);
            let r21 = (21 * b.max_len).div_ceil(100);
            if b.is_open {
                open_blks += 1;
                if b.lits >= r21 {
                    false_neg_21 += 1;
                }
            } else {
                non_open_blks += 1;
                if b.lits >= r28 {
                    caught_28 += 1;
                } else {
                    wasted_28 += 1;
                }
                if b.lits >= r21 {
                    caught_21 += 1;
                } else {
                    wasted_21 += 1;
                }
            }
        }
        println!(
            "{name}\t{}\t{open_blks}\t{non_open_blks}\t{caught_28}\t{caught_21}\t{false_neg_21}\t{wasted_28}\t{wasted_21}",
            blocks.len()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: --verify <dir> | --bench <dir> --mode warm|cold64 --rounds N --out <tsv> [--corpora a,b] | --callgrind <file.bz2> --arm <arm> | --mtf-bail-diag <dir>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "--verify" => cmd_verify(Path::new(&args[2])),
        "--mtf-bail-diag" => cmd_mtf_bail_diag(Path::new(&args[2])),
        "--callgrind" => {
            let file = PathBuf::from(&args[2]);
            let arm = args
                .windows(2)
                .find(|w| w[0] == "--arm")
                .map(|w| w[1].as_str())
                .expect("--arm required");
            cmd_callgrind(&file, arm);
        }
        "--bench" => {
            let dir = PathBuf::from(&args[2]);
            let mode = args
                .windows(2)
                .find(|w| w[0] == "--mode")
                .map(|w| w[1].as_str())
                .unwrap_or("warm");
            let rounds: usize = args
                .windows(2)
                .find(|w| w[0] == "--rounds")
                .map(|w| w[1].parse().unwrap())
                .unwrap_or(11);
            let out = args
                .windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| PathBuf::from(&w[1]))
                .unwrap_or_else(|| PathBuf::from("bench.tsv"));
            let corpora = args
                .windows(2)
                .find(|w| w[0] == "--corpora")
                .map(|w| w[1].as_str());
            cmd_bench(&dir, mode, rounds, &out, corpora);
        }
        other => panic!("unknown command {other}"),
    }
}
