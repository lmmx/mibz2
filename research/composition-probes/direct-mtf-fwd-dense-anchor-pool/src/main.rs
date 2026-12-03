#![deny(unsafe_op_in_unsafe_fn)]
//! Benchmark, verification, census, and Callgrind driver for
//! `decoder-composition--direct-mtf-fwd-dense-anchor-pool`.
//!
//! Strictly distinguishes elapsed wall time (`Instant`) from CPU time (`CLOCK_THREAD_CPUTIME_ID`
//! at 1T, `CLOCK_PROCESS_CPUTIME_ID` at `t > 1`) in every measurement row (`PERFORMANCE-POLICY.md`
//! §2c). `unsafe` is confined strictly to POSIX `clock_gettime`.

use denser_anchor_quadspell_cycle_pool as da;
use direct_mtf_fwd_dense_anchor_pool::pipeline::{decode_seq_sink, ProbeEngine, RunStats};
use direct_mtf_fwd_dense_anchor_pool::pool::{decode_bounded_lifo_sink, PoolConfig};
use direct_mtf_fwd_dense_anchor_pool::stream_adapter::decode_stream_adapter_into;
use direct_mtf_openlf_reverse_simd as dm;
use fused_scan_mtf::corpora::sha256_hex;
use std::hint::black_box;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[inline]
fn cpu_ns(process_wide: bool) -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let clk = if process_wide {
        CLOCK_PROCESS_CPUTIME_ID
    } else {
        CLOCK_THREAD_CPUTIME_ID
    };
    // SAFETY: `ts` is a valid initialized stack `Timespec` pointer.
    let rc = unsafe { clock_gettime(clk, &mut ts as *mut Timespec) };
    assert_eq!(rc, 0, "clock_gettime failed");
    (ts.tv_sec as u64)
        .saturating_mul(1_000_000_000)
        .saturating_add(ts.tv_nsec as u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    P0Ship,
    P1ShipV2Kernel,
    B0DaV2,
    B0DaV2InlLong,
    B1DmC3,
    B2DmV4Lf,
    D1LfRepaired,
    V1DmtfV2InlLong,
    V2DmtfV2Dual2Inl,
    V3BatchedV2InlLong,
    V3BatchedV2Dual2Inl,
    V3BatchedV2SlotOut,
    V2SlotOutAblation,
    V2SegAblation,
}

impl Arm {
    fn parse(s: &str) -> Self {
        match s {
            "P0_ship" => Self::P0Ship,
            "P1_ship_v2kernel" => Self::P1ShipV2Kernel,
            "B0_da_v2" => Self::B0DaV2,
            "B0_da_v2_inllong" => Self::B0DaV2InlLong,
            "B1_dm_c3" => Self::B1DmC3,
            "B2_dm_v4_lf" => Self::B2DmV4Lf,
            "D1_lf_repaired" => Self::D1LfRepaired,
            "V1_dmtf_v2_inllong" => Self::V1DmtfV2InlLong,
            "V2_dmtf_v2_dual2inl" => Self::V2DmtfV2Dual2Inl,
            "V3_batched_v2_inllong" => Self::V3BatchedV2InlLong,
            "V3_batched_v2_dual2inl" => Self::V3BatchedV2Dual2Inl,
            "V3_batched_v2_slotout" => Self::V3BatchedV2SlotOut,
            "V2_slotout_ablation" => Self::V2SlotOutAblation,
            "V2_seg_ablation" => Self::V2SegAblation,
            _ => panic!("unknown arm: {s}"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::P0Ship => "P0_ship",
            Self::P1ShipV2Kernel => "P1_ship_v2kernel",
            Self::B0DaV2 => "B0_da_v2",
            Self::B0DaV2InlLong => "B0_da_v2_inllong",
            Self::B1DmC3 => "B1_dm_c3",
            Self::B2DmV4Lf => "B2_dm_v4_lf",
            Self::D1LfRepaired => "D1_lf_repaired",
            Self::V1DmtfV2InlLong => "V1_dmtf_v2_inllong",
            Self::V2DmtfV2Dual2Inl => "V2_dmtf_v2_dual2inl",
            Self::V3BatchedV2InlLong => "V3_batched_v2_inllong",
            Self::V3BatchedV2Dual2Inl => "V3_batched_v2_dual2inl",
            Self::V3BatchedV2SlotOut => "V3_batched_v2_slotout",
            Self::V2SlotOutAblation => "V2_slotout_ablation",
            Self::V2SegAblation => "V2_seg_ablation",
        }
    }
}

fn decode_arm(arm: Arm, threads: usize, bz2: &Arc<[u8]>, out: &mut Vec<u8>) -> Option<RunStats> {
    out.clear();
    match arm {
        Arm::P0Ship => {
            let cur = Cursor::new(Arc::clone(bz2));
            if threads <= 1 {
                mibz2::BzReader::new(cur)
                    .read_to_end(out)
                    .expect("P0_ship 1T");
            } else {
                mibz2::BzReader::parallel(cur, threads)
                    .read_to_end(out)
                    .expect("P0_ship par");
            }
            None
        }
        Arm::P1ShipV2Kernel => {
            decode_stream_adapter_into(bz2, threads, out).expect("P1_ship_v2kernel");
            None
        }
        Arm::B0DaV2 | Arm::B0DaV2InlLong => {
            let key = if arm == Arm::B0DaV2 {
                "V2_a32_k12_dual2inl"
            } else {
                "V2_a32_k12_inllong"
            };
            let cfg = da::find_arm(key).expect("da arm");
            let engine = da::pipeline::BlockEngine::FusedStream(cfg);
            if threads <= 1 {
                da::pipeline::decode_seq_sink(bz2, engine, |c| out.extend_from_slice(c))
                    .expect("B0_da_v2 seq");
            } else {
                da::pool::decode_overlapping_sink(bz2, threads, engine, |c| {
                    out.extend_from_slice(c)
                })
                .expect("B0_da_v2 ov");
            }
            None
        }
        Arm::B1DmC3 => {
            let engine = dm::find_arm("C3_fwd_dmtf_col1rc").expect("C3 arm");
            if threads <= 1 {
                dm::pipeline::decode_seq_sink(bz2, engine, |c| out.extend_from_slice(c))
                    .expect("B1_dm_c3 seq");
            } else {
                dm::pipeline::decode_parallel_sink(
                    bz2,
                    threads,
                    engine,
                    dm::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .expect("B1_dm_c3 par");
            }
            None
        }
        Arm::B2DmV4Lf => {
            let engine = dm::find_arm("V4_lf_dmtf_co_k12_s32").expect("V4 arm");
            if threads <= 1 {
                dm::pipeline::decode_seq_sink(bz2, engine, |c| out.extend_from_slice(c))
                    .expect("B2_dm_v4_lf seq");
            } else {
                dm::pipeline::decode_parallel_sink(
                    bz2,
                    threads,
                    engine,
                    dm::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .expect("B2_dm_v4_lf par");
            }
            None
        }
        Arm::D1LfRepaired
        | Arm::V1DmtfV2InlLong
        | Arm::V2DmtfV2Dual2Inl
        | Arm::V3BatchedV2InlLong
        | Arm::V3BatchedV2Dual2Inl
        | Arm::V3BatchedV2SlotOut
        | Arm::V2SlotOutAblation
        | Arm::V2SegAblation => {
            let engine = match arm {
                Arm::D1LfRepaired => ProbeEngine::D1_LF_REPAIRED,
                Arm::V1DmtfV2InlLong => ProbeEngine::V1_INLLONG,
                Arm::V2DmtfV2Dual2Inl => ProbeEngine::V2_DUAL2INL,
                Arm::V3BatchedV2InlLong => ProbeEngine::V3_BATCHED_INLLONG,
                Arm::V3BatchedV2Dual2Inl => ProbeEngine::V3_BATCHED_DUAL2INL,
                Arm::V3BatchedV2SlotOut => ProbeEngine::V3_BATCHED_DUAL2INL_SLOTOUT,
                Arm::V2SlotOutAblation => ProbeEngine::V2_DUAL2INL_SLOTOUT,
                Arm::V2SegAblation => ProbeEngine::V2_DUAL2INL_SEG,
                _ => unreachable!(),
            };
            let stats = if threads <= 1 {
                decode_seq_sink(bz2, engine, |c| out.extend_from_slice(c)).expect("probe seq")
            } else {
                decode_bounded_lifo_sink(bz2, threads, engine, PoolConfig::default(), |c| {
                    out.extend_from_slice(c)
                })
                .expect("probe pool")
            };
            Some(stats)
        }
    }
}

fn flush_llc_64m(thrash: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in thrash.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1).cloned())
}

fn median(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.total_cmp(b));
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> (f64, f64) {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let med = median(&mut v.clone());
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    (med, if med > 0.0 { (q3 - q1) / med } else { 0.0 })
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64], seed: u64) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&mut ratios.clone());
    let mut s = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut boot = Vec::with_capacity(4000);
    let mut draw = vec![0.0; n];
    for _ in 0..4000 {
        for slot in &mut draw {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((s >> 32) as usize) % n;
            *slot = ratios[idx];
        }
        boot.push(median(&mut draw));
    }
    boot.sort_by(|a, b| a.total_cmp(b));
    (med, boot[100], boot[3900], wins)
}

fn cmd_verify(dir: &str) {
    let all_arms = [
        Arm::P0Ship,
        Arm::P1ShipV2Kernel,
        Arm::B0DaV2,
        Arm::B0DaV2InlLong,
        Arm::B1DmC3,
        Arm::B2DmV4Lf,
        Arm::D1LfRepaired,
        Arm::V1DmtfV2InlLong,
        Arm::V2DmtfV2Dual2Inl,
        Arm::V3BatchedV2InlLong,
        Arm::V3BatchedV2Dual2Inl,
        Arm::V3BatchedV2SlotOut,
        Arm::V2SlotOutAblation,
        Arm::V2SegAblation,
    ];
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("read corpus dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    files.sort();
    let mut checks = 0usize;
    let mut out = Vec::new();
    for path in files {
        let cname = path.file_stem().unwrap().to_str().unwrap();
        let bz2: Arc<[u8]> = Arc::from(std::fs::read(&path).expect("read bz2").into_boxed_slice());
        let oracle = mibz2::decode(&bz2).expect("oracle decode");
        let want_sha = sha256_hex(&oracle);
        let want_len = oracle.len();
        for threads in [1usize, 2usize] {
            for &arm in &all_arms {
                let st = decode_arm(arm, threads, &bz2, &mut out);
                let got_sha = sha256_hex(&out);
                assert_eq!(
                    out.len(),
                    want_len,
                    "len mismatch: corpus={cname} arm={} t={threads}",
                    arm.name()
                );
                assert_eq!(
                    got_sha,
                    want_sha,
                    "sha mismatch: corpus={cname} arm={} t={threads}",
                    arm.name()
                );
                if let Some(s) = st {
                    assert_eq!(
                        s.routes.blocks_replays,
                        0,
                        "unexpected replay: corpus={cname} arm={}",
                        arm.name()
                    );
                }
                checks += 1;
            }
        }
        println!(
            "VERIFY_OK\t{cname}\tlen={want_len}\tsha256={}",
            &want_sha[..16]
        );
    }
    println!("VERIFY_TOTAL\t{checks}/{checks}\tPASS");
}

fn cmd_census(dir: &str) {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("read corpus dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    files.sort();
    println!(
        "corpus\tarm\tt\tblocks\topen_dir\tcol_v2\tchim_mid\tchim_fin\treplays\theap_kib\toutq_kib\ttape_kib\tmax_slots"
    );
    let mut out = Vec::new();
    for path in files {
        let cname = path.file_stem().unwrap().to_str().unwrap();
        let bz2: Arc<[u8]> = Arc::from(std::fs::read(&path).expect("read bz2").into_boxed_slice());
        for (arm, t) in [
            (Arm::V2DmtfV2Dual2Inl, 1),
            (Arm::V3BatchedV2Dual2Inl, 1),
            (Arm::V2SlotOutAblation, 1),
            (Arm::D1LfRepaired, 1),
            (Arm::V3BatchedV2Dual2Inl, 2),
        ] {
            let st = decode_arm(arm, t, &bz2, &mut out).expect("probe stats");
            println!(
                "{cname}\t{}\t{t}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{}",
                arm.name(),
                st.real_blocks,
                st.routes.blocks_open_direct,
                st.routes.blocks_col_v2,
                st.routes.blocks_col_chimeric_mid,
                st.routes.blocks_col_chimeric_final,
                st.routes.blocks_replays,
                st.peak_heap.total_bytes() as f64 / 1024.0,
                st.peak_heap.outq_bytes as f64 / 1024.0,
                st.peak_heap.tape_bytes as f64 / 1024.0,
                st.max_live_slots,
            );
        }
    }
}

fn cmd_callgrind(arm_str: &str, file: &str, threads: usize) {
    let arm = Arm::parse(arm_str);
    let bz2: Arc<[u8]> = Arc::from(std::fs::read(file).expect("read file").into_boxed_slice());
    let mut out = Vec::with_capacity(bz2.len().saturating_mul(6));
    let _ = decode_arm(arm, threads, &bz2, &mut out);
    black_box(out.as_slice());
    eprintln!(
        "CALLGRIND_DONE\t{}\t{}\tt={threads}\tbytes={}",
        Path::new(file).file_stem().unwrap().to_str().unwrap(),
        arm.name(),
        out.len()
    );
}

fn cmd_bench(
    corpus: &str,
    file: &str,
    threads: usize,
    rounds: usize,
    cold64m: bool,
    arm_specs: &[String],
) {
    let arms: Vec<Arm> = arm_specs.iter().map(|s| Arm::parse(s)).collect();
    let bz2: Arc<[u8]> = Arc::from(std::fs::read(file).expect("read file").into_boxed_slice());
    let mut out = Vec::with_capacity(bz2.len().saturating_mul(6));

    // Warmup + exact parity check before timing
    let oracle = mibz2::decode(&bz2).expect("oracle decode");
    let raw_bytes = oracle.len();
    let want_sha = sha256_hex(&oracle);
    drop(oracle);

    for &arm in &arms {
        decode_arm(arm, threads, &bz2, &mut out);
        assert_eq!(out.len(), raw_bytes, "len mismatch on {}", arm.name());
        assert_eq!(sha256_hex(&out), want_sha, "sha mismatch on {}", arm.name());
    }

    let mut thrash = if cold64m {
        vec![0x5Au8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let n = arms.len();
    let mut wall_ms = vec![vec![0.0f64; rounds]; n];
    let mut cpu_ms = vec![vec![0.0f64; rounds]; n];
    let process_wide = threads > 1;

    for r in 0..rounds {
        for step in 0..n {
            let ai = (r + step) % n;
            if cold64m {
                flush_llc_64m(&mut thrash);
            }
            let c0 = cpu_ns(process_wide);
            let t0 = Instant::now();
            decode_arm(arms[ai], threads, &bz2, &mut out);
            let w_ns = t0.elapsed().as_nanos() as f64;
            let c_ns = cpu_ns(process_wide).saturating_sub(c0) as f64;
            black_box(out.as_slice());
            assert_eq!(out.len(), raw_bytes);
            wall_ms[ai][r] = w_ns / 1e6;
            cpu_ms[ai][r] = c_ns / 1e6;
        }
    }

    // Print per-arm summary (wall AND CPU separately!)
    let b0_idx = arms.iter().position(|&a| a == Arm::B0DaV2);
    let b1_idx = arms.iter().position(|&a| a == Arm::B1DmC3);
    let p0_idx = arms.iter().position(|&a| a == Arm::P0Ship);

    for (ai, &arm) in arms.iter().enumerate() {
        let (w_med, w_iqr) = iqr_over_med(&wall_ms[ai]);
        let (c_med, c_iqr) = iqr_over_med(&cpu_ms[ai]);
        let w_mbs = (raw_bytes as f64 / 1e6) / (w_med / 1e3);
        let c_mbs = (raw_bytes as f64 / 1e6) / (c_med / 1e3);
        let valid_w = if w_iqr <= 0.06 { "V" } else { "X" };
        let valid_c = if c_iqr <= 0.06 { "V" } else { "X" };

        let fmt_ratio = |base_idx: Option<usize>, arr: &[Vec<f64>]| -> String {
            match base_idx {
                Some(bi) => {
                    let (m, lo, hi, wins) =
                        bootstrap_ratio_ci(&arr[ai], &arr[bi], 0x20261203 + ai as u64);
                    format!("{m:.4}[{lo:.4},{hi:.4}]({wins}/{rounds})")
                }
                None => "-".to_string(),
            }
        };

        println!(
            "SUMMARY\t{corpus}\t{}\tt={threads}\t{raw_bytes}\twall_ms={w_med:.2}\twall_iqr={w_iqr:.4}({valid_w})\twall_MBs={w_mbs:.1}\tcpu_ms={c_med:.2}\tcpu_iqr={c_iqr:.4}({valid_c})\tcpu_MBs={c_mbs:.1}\tw_vs_B0={}\tw_vs_B1={}\tw_vs_P0={}\tc_vs_B0={}\tc_vs_B1={}\tc_vs_P0={}",
            arm.name(),
            fmt_ratio(b0_idx, &wall_ms),
            fmt_ratio(b1_idx, &wall_ms),
            fmt_ratio(p0_idx, &wall_ms),
            fmt_ratio(b0_idx, &cpu_ms),
            fmt_ratio(b1_idx, &cpu_ms),
            fmt_ratio(p0_idx, &cpu_ms),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(dir) = arg(&args, "--verify") {
        cmd_verify(&dir);
    } else if let Some(dir) = arg(&args, "--census") {
        cmd_census(&dir);
    } else if let Some(arm) = arg(&args, "--callgrind-arm") {
        let file = arg(&args, "--file").expect("--file required");
        let threads: usize = arg(&args, "--threads")
            .unwrap_or_else(|| "1".into())
            .parse()
            .expect("threads");
        cmd_callgrind(&arm, &file, threads);
    } else if args.iter().any(|a| a == "--bench") {
        let corpus = arg(&args, "--corpus").expect("--corpus required");
        let file = arg(&args, "--file").expect("--file required");
        let threads: usize = arg(&args, "--threads")
            .unwrap_or_else(|| "1".into())
            .parse()
            .expect("threads");
        let rounds: usize = arg(&args, "--rounds")
            .unwrap_or_else(|| "11".into())
            .parse()
            .expect("rounds");
        let cold64m = arg(&args, "--cold64m").unwrap_or_else(|| "1".into()) != "0";
        let arms: Vec<String> = arg(&args, "--arms")
            .expect("--arms required")
            .split(',')
            .map(str::to_string)
            .collect();
        cmd_bench(&corpus, &file, threads, rounds, cold64m, &arms);
    } else {
        eprintln!(
            "usage: --verify DIR | --census DIR | --callgrind-arm ARM --file F | --bench ..."
        );
        std::process::exit(2);
    }
}
