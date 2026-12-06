//! Runner for `decoder-composition--move-band-squaring`:
//! - `--stage build-corpora`: builds pinned `corpora/wikidata.bz2`, dense corpora, and synthetic guards
//! - `--stage census`: Stage 0 structural census (`B_k`, `d`-balancing splits/max-span, `M_1` cursor steps, footprint)
//! - `--stage dev`: Stage 1 iterative variant screen on `wikidata_train` (117 Open blocks) + dense corpora
//! - `--stage confirm`: Stage 2 frozen confirmation on `wikidata_heldout` (116 Open blocks) + dense + guards
//! - `--stage callgrind --arm <ARM> --blocks <N>`: single-arm deterministic Callgrind workload

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::Kernels;
use move_band_squaring::corpus::{
    build_repo_corpus, build_synthetic_guards, build_wikidata_bz2, load_corpus,
    load_corpus_limited, LoadedBlock,
};
use move_band_squaring::emit::{AnchorPlan, EmitScratch};
use move_band_squaring::fast_aos::{
    construct_fast_aos_l, construct_fast_aos_records, emit_fast_aos, emit_v5_aos8_u64,
    FastAosConfig, FastAosScratch,
};
use move_band_squaring::move_table::{
    balance_d_128, balance_d_64, build_m1_from_l, build_m1_from_records, max_span_64, square_64,
    square_8_to_16, table128_live_bytes, table64_live_bytes, BuildStats, MoveScratch,
};
use move_band_squaring::{construct_from_l, construct_from_records, emit_constructed, MoveConfig};
use std::path::PathBuf;
use std::time::Instant;

/// Thread CPU nanoseconds from Linux `/proc/thread-self/schedstat` (field 0).
/// Immune to shared-devbox preemption; falls back to wall if unavailable.
fn thread_cpu_ns() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let first = s.split_whitespace().next()?;
    first.parse::<u64>().ok()
}

/// Touch a 64 MiB buffer to evict L1/L2/L3 caches before each COLD_64M arm.
fn flush_caches(buf: &mut [u8], salt: usize) {
    let mut acc = (salt as u8).wrapping_mul(31).wrapping_add(7);
    for chunk in buf.chunks_mut(64) {
        acc = acc.wrapping_add(1);
        chunk[0] = chunk[0].wrapping_add(acc);
    }
    std::hint::black_box(acc);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arm {
    CtrlOpen,
    CtrlSeg,
    // V1 baseline arms (k sweep, d_mid=2, d_final=2, 8-lane)
    V1M1D2L8,
    V1M2D2L8,
    V1M4D2L8,
    V1M8D2L8,
    V1M16D2L8,
    // V2 balancing ablation (k=8: skip mid balance, d_final in {0, 2, 3, 4})
    V2M8Mid0Fin0L8,
    V2M8Mid0Fin2L8,
    V2M8Mid0Fin3L8,
    V2M8Mid0Fin4L8,
    // V3 layout & lane-count sweep (AoS 16B packed, 4/8/16 lanes, k=4 & k=8 & k=16)
    V3M8AosL4,
    V3M8AosL8,
    V3M8AosL16,
    V3M8SoaL16,
    V3M4Mid0Fin3L8,
    V3M16Mid0Fin3L8,
    // V4: Direct AoS + 1-pass balancing + 1-load-per-step emission
    V4AosM2D4L8,
    V4AosM4D4L8,
    V4AosM8D0L8,
    V4AosM8D4L8,
    V4AosM8D8L8,
    V4AosM8D4L16,
    V4AosM16D4L8,
    V4AosM16D4L16,
    // V5: Direct u64-slab emission + cold sentinel filtering + 48 anchors + O(1) r/n gate
    V5U64M8D4L8,
    V5U64M8D8L8,
    V5U64M8D8L4,
    V5GatedAosM8D4L8,
    V5GatedU64M8D8L8,
    V4GatedM8AosL8,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpen => "ctrl_mibz2_open",
            Arm::CtrlSeg => "ctrl_mibz2_segmented",
            Arm::V1M1D2L8 => "v1_m1_d2_l8",
            Arm::V1M2D2L8 => "v1_m2_d2_l8",
            Arm::V1M4D2L8 => "v1_m4_d2_l8",
            Arm::V1M8D2L8 => "v1_m8_d2_l8",
            Arm::V1M16D2L8 => "v1_m16_d2_l8",
            Arm::V2M8Mid0Fin0L8 => "v2_m8_mid0_fin0_l8",
            Arm::V2M8Mid0Fin2L8 => "v2_m8_mid0_fin2_l8",
            Arm::V2M8Mid0Fin3L8 => "v2_m8_mid0_fin3_l8",
            Arm::V2M8Mid0Fin4L8 => "v2_m8_mid0_fin4_l8",
            Arm::V3M8AosL4 => "v3_m8_aos_l4",
            Arm::V3M8AosL8 => "v3_m8_aos_l8",
            Arm::V3M8AosL16 => "v3_m8_aos_l16",
            Arm::V3M8SoaL16 => "v3_m8_soa_l16",
            Arm::V3M4Mid0Fin3L8 => "v3_m4_mid0_fin3_l8",
            Arm::V3M16Mid0Fin3L8 => "v3_m16_mid0_fin3_l8",
            Arm::V4AosM2D4L8 => "v4_aos_m2_d4_l8",
            Arm::V4AosM4D4L8 => "v4_aos_m4_d4_l8",
            Arm::V4AosM8D0L8 => "v4_aos_m8_d0_l8",
            Arm::V4AosM8D4L8 => "v4_aos_m8_d4_l8",
            Arm::V4AosM8D8L8 => "v4_aos_m8_d8_l8",
            Arm::V4AosM8D4L16 => "v4_aos_m8_d4_l16",
            Arm::V4AosM16D4L8 => "v4_aos_m16_d4_l8",
            Arm::V4AosM16D4L16 => "v4_aos_m16_d4_l16",
            Arm::V5U64M8D4L8 => "v5_u64_m8_d4_l8",
            Arm::V5U64M8D8L8 => "v5_u64_m8_d8_l8",
            Arm::V5U64M8D8L4 => "v5_u64_m8_d8_l4",
            Arm::V5GatedAosM8D4L8 => "v5_gated_aos_m8_d4_l8",
            Arm::V5GatedU64M8D8L8 => "v5_gated_u64_m8_d8_l8",
            Arm::V4GatedM8AosL8 => "v4_gated_m8_aos_l8",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        let all = [
            Arm::CtrlOpen,
            Arm::CtrlSeg,
            Arm::V1M1D2L8,
            Arm::V1M2D2L8,
            Arm::V1M4D2L8,
            Arm::V1M8D2L8,
            Arm::V1M16D2L8,
            Arm::V2M8Mid0Fin0L8,
            Arm::V2M8Mid0Fin2L8,
            Arm::V2M8Mid0Fin3L8,
            Arm::V2M8Mid0Fin4L8,
            Arm::V3M8AosL4,
            Arm::V3M8AosL8,
            Arm::V3M8AosL16,
            Arm::V3M8SoaL16,
            Arm::V3M4Mid0Fin3L8,
            Arm::V3M16Mid0Fin3L8,
            Arm::V4AosM2D4L8,
            Arm::V4AosM4D4L8,
            Arm::V4AosM8D0L8,
            Arm::V4AosM8D4L8,
            Arm::V4AosM8D8L8,
            Arm::V4AosM8D4L16,
            Arm::V4AosM16D4L8,
            Arm::V4AosM16D4L16,
            Arm::V5U64M8D4L8,
            Arm::V5U64M8D8L8,
            Arm::V5U64M8D8L4,
            Arm::V5GatedAosM8D4L8,
            Arm::V5GatedU64M8D8L8,
            Arm::V4GatedM8AosL8,
        ];
        all.into_iter().find(|a| a.name() == s)
    }

    fn uses_v5_u64_emit(self) -> bool {
        matches!(
            self,
            Arm::V5U64M8D4L8 | Arm::V5U64M8D8L8 | Arm::V5U64M8D8L4 | Arm::V5GatedU64M8D8L8
        )
    }

    fn fast_aos_cfg(self) -> Option<FastAosConfig> {
        Some(match self {
            Arm::V4AosM2D4L8 => FastAosConfig { k: 2, d_1pass: 4, lanes: 8, anchors: 16 },
            Arm::V4AosM4D4L8 => FastAosConfig { k: 4, d_1pass: 4, lanes: 8, anchors: 16 },
            Arm::V4AosM8D0L8 => FastAosConfig { k: 8, d_1pass: 0, lanes: 8, anchors: 16 },
            Arm::V4AosM8D4L8 => FastAosConfig { k: 8, d_1pass: 4, lanes: 8, anchors: 16 },
            Arm::V4AosM8D8L8 => FastAosConfig { k: 8, d_1pass: 8, lanes: 8, anchors: 16 },
            Arm::V4AosM8D4L16 => FastAosConfig { k: 8, d_1pass: 4, lanes: 16, anchors: 32 },
            Arm::V4AosM16D4L8 => FastAosConfig { k: 16, d_1pass: 4, lanes: 8, anchors: 16 },
            Arm::V4AosM16D4L16 => FastAosConfig { k: 16, d_1pass: 4, lanes: 16, anchors: 32 },
            Arm::V5U64M8D4L8 => FastAosConfig { k: 8, d_1pass: 4, lanes: 8, anchors: 48 },
            Arm::V5U64M8D8L8 => FastAosConfig { k: 8, d_1pass: 8, lanes: 8, anchors: 48 },
            Arm::V5U64M8D8L4 => FastAosConfig { k: 8, d_1pass: 8, lanes: 4, anchors: 32 },
            Arm::V5GatedAosM8D4L8 => FastAosConfig { k: 8, d_1pass: 4, lanes: 8, anchors: 16 },
            Arm::V5GatedU64M8D8L8 => FastAosConfig { k: 8, d_1pass: 8, lanes: 8, anchors: 48 },
            _ => return None,
        })
    }

    fn move_cfg(self) -> Option<MoveConfig> {
        Some(match self {
            Arm::V1M1D2L8 => MoveConfig { k: 1, d_mid: 0, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V1M2D2L8 => MoveConfig { k: 2, d_mid: 2, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V1M4D2L8 => MoveConfig { k: 4, d_mid: 2, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V1M8D2L8 => MoveConfig { k: 8, d_mid: 2, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V1M16D2L8 => MoveConfig { k: 16, d_mid: 2, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V2M8Mid0Fin0L8 => MoveConfig { k: 8, d_mid: 0, d_final: 0, lanes: 8, anchors: 16, aos8: false },
            Arm::V2M8Mid0Fin2L8 => MoveConfig { k: 8, d_mid: 0, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            Arm::V2M8Mid0Fin3L8 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 8, anchors: 16, aos8: false },
            Arm::V2M8Mid0Fin4L8 => MoveConfig { k: 8, d_mid: 0, d_final: 4, lanes: 8, anchors: 16, aos8: false },
            Arm::V3M8AosL4 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 4, anchors: 16, aos8: true },
            Arm::V3M8AosL8 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 8, anchors: 16, aos8: true },
            Arm::V3M8AosL16 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 16, anchors: 32, aos8: true },
            Arm::V3M8SoaL16 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 16, anchors: 32, aos8: false },
            Arm::V3M4Mid0Fin3L8 => MoveConfig { k: 4, d_mid: 0, d_final: 3, lanes: 8, anchors: 16, aos8: false },
            Arm::V3M16Mid0Fin3L8 => MoveConfig { k: 16, d_mid: 0, d_final: 3, lanes: 8, anchors: 16, aos8: false },
            Arm::V4GatedM8AosL8 => MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 8, anchors: 16, aos8: true },
            _ => return None,
        })
    }
}

struct ArmSample {
    c_cpu_ms: f64,
    e_cpu_ms: f64,
    ce_cpu_ms: f64,
    ce_wall_ms: f64,
    persist_bytes: usize,
    peak_scratch_bytes: usize,
}

fn run_arm_once(arm: Arm, blocks: &[LoadedBlock], verify: bool) -> ArmSample {
    let kernels = Kernels::detect();
    let mut out = Vec::with_capacity(900_000);
    let mut c_ns_total = 0u64;
    let mut e_ns_total = 0u64;
    let mut persist_total = 0usize;
    let mut peak_scratch = 0usize;

    let wall_t0 = Instant::now();
    let cpu_t0 = thread_cpu_ns();

    match arm {
        Arm::CtrlOpen => {
            let mut open = OpenCells::default();
            for blk in blocks {
                if blk.takes_runs {
                    let ok = open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, kernels);
                    assert!(ok, "OpenCells::invert_runs failed");
                } else {
                    open.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                }
                if verify {
                    assert_eq!(out, blk.expected_bwt_out, "CtrlOpen exactness mismatch");
                }
            }
        }
        Arm::CtrlSeg => {
            let mut seg = Segmented::default();
            for blk in blocks {
                if blk.takes_runs {
                    let ok = seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, kernels);
                    assert!(ok, "Segmented::invert_runs failed");
                } else {
                    seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                }
                if verify {
                    assert_eq!(out, blk.expected_bwt_out, "CtrlSeg exactness mismatch");
                }
            }
        }
        _ if arm.fast_aos_cfg().is_some() => {
            let cfg = arm.fast_aos_cfg().unwrap();
            let gated = matches!(arm, Arm::V5GatedAosM8D4L8 | Arm::V5GatedU64M8D8L8);
            let use_v5 = arm.uses_v5_u64_emit();
            let mut scratch = FastAosScratch::default();
            let mut plan = AnchorPlan::default();
            let mut emit_s = EmitScratch::default();
            let mut seg = Segmented::default();

            for blk in blocks {
                let use_fallback = gated && (!blk.takes_runs || (blk.r_runs * 100 >= blk.n * 21));
                if use_fallback {
                    let t0 = thread_cpu_ns();
                    if blk.takes_runs {
                        seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, kernels);
                    } else {
                        seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                    }
                    let t1 = thread_cpu_ns();
                    if let (Some(a), Some(b)) = (t0, t1) {
                        e_ns_total += b.saturating_sub(a);
                    }
                    if verify {
                        assert_eq!(out, blk.expected_bwt_out, "{} fallback mismatch", arm.name());
                    }
                    continue;
                }

                let c0 = thread_cpu_ns();
                let (pers, _) = if blk.takes_runs {
                    construct_fast_aos_records(
                        blk.runs.records(),
                        blk.n,
                        blk.orig_ptr,
                        cfg,
                        &mut scratch,
                        &mut plan,
                    )
                } else {
                    construct_fast_aos_l(&blk.ll, blk.orig_ptr, cfg, &mut scratch, &mut plan)
                }
                .expect("fast_aos construct ok");
                let c1 = thread_cpu_ns();

                if use_v5 {
                    match cfg.lanes {
                        4 => emit_v5_aos8_u64::<4>(&mut scratch, blk.n, &plan, &mut out),
                        _ => emit_v5_aos8_u64::<8>(&mut scratch, blk.n, &plan, &mut out),
                    }
                    .expect("v5_u64 emit ok");
                } else {
                    emit_fast_aos(blk.n, cfg, &mut scratch, &plan, &mut emit_s, &mut out)
                        .expect("fast_aos emit ok");
                }
                let e1 = thread_cpu_ns();

                if let (Some(a), Some(b), Some(c)) = (c0, c1, e1) {
                    c_ns_total += b.saturating_sub(a);
                    e_ns_total += c.saturating_sub(b);
                }
                persist_total += pers;
                if verify {
                    assert_eq!(out, blk.expected_bwt_out, "{} exactness mismatch", arm.name());
                }
            }
            peak_scratch = scratch.peak_bytes + emit_s.peak_emit_bytes;
        }
        _ => {
            let cfg = arm.move_cfg().unwrap();
            let gated = arm == Arm::V4GatedM8AosL8;
            let mut scratch = MoveScratch::default();
            let mut plan = AnchorPlan::default();
            let mut emit_s = EmitScratch::default();
            let mut seg = Segmented::default();

            for blk in blocks {
                let use_fallback = gated && (!blk.takes_runs || (blk.r_runs * 100 >= blk.n * 21));
                if use_fallback {
                    if blk.takes_runs {
                        seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, kernels);
                    } else {
                        seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                    }
                    if verify {
                        assert_eq!(out, blk.expected_bwt_out, "{} fallback mismatch", arm.name());
                    }
                    continue;
                }

                let c0 = thread_cpu_ns();
                let res = if blk.takes_runs {
                    construct_from_records(
                        blk.runs.records(),
                        blk.n,
                        blk.orig_ptr,
                        cfg,
                        &mut scratch,
                        &mut plan,
                    )
                } else {
                    construct_from_l(&blk.ll, blk.orig_ptr, cfg, &mut scratch, &mut plan)
                }
                .expect("construct ok");
                let c1 = thread_cpu_ns();

                emit_constructed(blk.orig_ptr, cfg, &mut scratch, &plan, &mut emit_s, &mut out)
                    .expect("emit ok");
                let e1 = thread_cpu_ns();

                if let (Some(a), Some(b), Some(c)) = (c0, c1, e1) {
                    c_ns_total += b.saturating_sub(a);
                    e_ns_total += c.saturating_sub(b);
                }
                persist_total += res.persist_bytes;
                if verify {
                    assert_eq!(out, blk.expected_bwt_out, "{} exactness mismatch", arm.name());
                }
            }
            peak_scratch = scratch.peak_scratch_bytes + emit_s.peak_emit_bytes;
        }
    }

    let cpu_t1 = thread_cpu_ns();
    let wall_ms = wall_t0.elapsed().as_secs_f64() * 1e3;
    let ce_cpu_ms = match (cpu_t0, cpu_t1) {
        (Some(a), Some(b)) => (b.saturating_sub(a)) as f64 / 1e6,
        _ => wall_ms,
    };

    let (c_ms, e_ms) = if arm.move_cfg().is_some() || arm.fast_aos_cfg().is_some() {
        (c_ns_total as f64 / 1e6, e_ns_total as f64 / 1e6)
    } else {
        (0.0, ce_cpu_ms)
    };

    ArmSample {
        c_cpu_ms: c_ms,
        e_cpu_ms: e_ms,
        ce_cpu_ms,
        ce_wall_ms: wall_ms,
        persist_bytes: persist_total,
        peak_scratch_bytes: peak_scratch,
    }
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn run_census(corpus_name: &str, blocks: &[LoadedBlock]) {
    let total_n: usize = blocks.iter().map(|b| b.n).sum();
    let total_r: usize = blocks.iter().map(|b| b.r_runs).sum();
    println!(
        "\n=== CENSUS: {corpus_name} ({} blks, n={:.2} MB, r={}, r/n={:.4}) ===",
        blocks.len(),
        total_n as f64 / 1e6,
        total_r,
        total_r as f64 / total_n as f64
    );
    println!(
        "{:<10} {:>10} {:>8} {:>8} {:>9} {:>10} {:>10} {:>10}",
        "stage", "bands", "B/r1", "B/n", "max_span", "splits", "ff_remap", "live_MB"
    );

    let mut scratch = MoveScratch::default();

    // Unbalanced squaring k=1,2,4,8,16 + d-balanced (d=2,3,4) at k=1 and k=8.
    let mut b_unbal = [0usize; 5]; // k=1,2,4,8,16
    let mut max_span_unbal = [0usize; 5];
    let mut ff_unbal = [0usize; 5];
    let mut live_unbal = [0usize; 5];
    let mut m1_steps = 0usize;

    let mut b_d2_k8 = 0usize;
    let mut sp_d2_k8 = 0usize;
    let mut max_d2_k8 = 0usize;
    let mut b_d3_k8 = 0usize;
    let mut sp_d3_k8 = 0usize;
    let mut max_d3_k8 = 0usize;
    let mut b_d4_k8 = 0usize;
    let mut sp_d4_k8 = 0usize;
    let mut max_d4_k8 = 0usize;
    let mut b_d3_k16 = 0usize;
    let mut sp_d3_k16 = 0usize;

    for blk in blocks {
        let mut st = BuildStats::default();
        let mut m1 = std::mem::take(&mut scratch.ping);
        if blk.takes_runs {
            build_m1_from_records(blk.runs.records(), blk.n, &mut m1, &mut scratch, Some(&mut st))
                .unwrap();
        } else {
            build_m1_from_l(&blk.ll, &mut m1, &mut scratch, Some(&mut st)).unwrap();
        }
        scratch.ping = m1;
        m1_steps += st.m1_cursor_steps;
        b_unbal[0] += scratch.ping.num_bands;
        max_span_unbal[0] = max_span_unbal[0].max(max_span_64(&scratch.ping));
        live_unbal[0] += table64_live_bytes(&scratch.ping);

        for (lvl, &_k) in [2usize, 4, 8].iter().enumerate() {
            let mut st_sq = BuildStats::default();
            square_64(
                &mut scratch.ping,
                &mut scratch.pong,
                &mut scratch.split_start,
                &mut scratch.tmp_band,
                &mut scratch.tmp_off,
                Some(&mut st_sq),
            )
            .unwrap();
            std::mem::swap(&mut scratch.ping, &mut scratch.pong);
            b_unbal[lvl + 1] += scratch.ping.num_bands;
            max_span_unbal[lvl + 1] = max_span_unbal[lvl + 1].max(max_span_64(&scratch.ping));
            ff_unbal[lvl + 1] += st_sq.square_remap_ff_total;
            live_unbal[lvl + 1] += table64_live_bytes(&scratch.ping);
        }

        // k=16 from unbalanced k=8
        {
            let mut st16 = BuildStats::default();
            square_8_to_16(
                &mut scratch.ping,
                &mut scratch.t128,
                &mut scratch.split_start,
                &mut scratch.tmp_band,
                &mut scratch.tmp_off,
                Some(&mut st16),
            )
            .unwrap();
            b_unbal[4] += scratch.t128.num_bands;
            ff_unbal[4] += st16.square_remap_ff_total;
            live_unbal[4] += table128_live_bytes(&scratch.t128);

            let mut t16_d3 = scratch.t128.clone();
            let mut stb = BuildStats::default();
            balance_d_128(&mut t16_d3, &mut scratch.split_start, 3, Some(&mut stb));
            b_d3_k16 += t16_d3.num_bands;
            sp_d3_k16 += stb.balance_splits;
        }

        // Test d=2,3,4 balancing on k=8 clone.
        {
            let mut c2 = scratch.ping.clone();
            let mut stb = BuildStats::default();
            balance_d_64(&mut c2, &mut scratch.pong, &mut scratch.split_start, 2, Some(&mut stb));
            b_d2_k8 += c2.num_bands;
            sp_d2_k8 += stb.balance_splits;
            max_d2_k8 = max_d2_k8.max(stb.max_span_after);
        }
        {
            let mut c3 = scratch.ping.clone();
            let mut stb = BuildStats::default();
            balance_d_64(&mut c3, &mut scratch.pong, &mut scratch.split_start, 3, Some(&mut stb));
            b_d3_k8 += c3.num_bands;
            sp_d3_k8 += stb.balance_splits;
            max_d3_k8 = max_d3_k8.max(stb.max_span_after);
        }
        {
            let mut c4 = scratch.ping.clone();
            let mut stb = BuildStats::default();
            balance_d_64(&mut c4, &mut scratch.pong, &mut scratch.split_start, 4, Some(&mut stb));
            b_d4_k8 += c4.num_bands;
            sp_d4_k8 += stb.balance_splits;
            max_d4_k8 = max_d4_k8.max(stb.max_span_after);
        }
    }

    let r1 = b_unbal[0] as f64;
    let nf = total_n as f64;
    let labels = ["M_1", "M_2", "M_4", "M_8", "M_16"];
    for i in 0..5 {
        println!(
            "{:<10} {:>10} {:>8.3} {:>8.4} {:>9} {:>10} {:>10} {:>10.2}",
            labels[i],
            b_unbal[i],
            b_unbal[i] as f64 / r1,
            b_unbal[i] as f64 / nf,
            max_span_unbal[i],
            0,
            ff_unbal[i],
            live_unbal[i] as f64 / 1e6,
        );
    }
    println!(
        "{:<10} {:>10} {:>8.3} {:>8.4} {:>9} {:>10} {:>10} {:>10.2}",
        "M_8_d2",
        b_d2_k8,
        b_d2_k8 as f64 / r1,
        b_d2_k8 as f64 / nf,
        max_d2_k8,
        sp_d2_k8,
        0,
        (b_d2_k8 * 16) as f64 / 1e6,
    );
    println!(
        "{:<10} {:>10} {:>8.3} {:>8.4} {:>9} {:>10} {:>10} {:>10.2}",
        "M_8_d3",
        b_d3_k8,
        b_d3_k8 as f64 / r1,
        b_d3_k8 as f64 / nf,
        max_d3_k8,
        sp_d3_k8,
        0,
        (b_d3_k8 * 16) as f64 / 1e6,
    );
    println!(
        "{:<10} {:>10} {:>8.3} {:>8.4} {:>9} {:>10} {:>10} {:>10.2}",
        "M_8_d4",
        b_d4_k8,
        b_d4_k8 as f64 / r1,
        b_d4_k8 as f64 / nf,
        max_d4_k8,
        sp_d4_k8,
        0,
        (b_d4_k8 * 16) as f64 / 1e6,
    );
    println!(
        "{:<10} {:>10} {:>8.3} {:>8.4} {:>9} {:>10} {:>10} {:>10.2}",
        "M_16_d3",
        b_d3_k16,
        b_d3_k16 as f64 / r1,
        b_d3_k16 as f64 / nf,
        0,
        sp_d3_k16,
        0,
        (b_d3_k16 * 28) as f64 / 1e6,
    );
    println!(
        "Theorem 1 check: M_1 cursor steps = {} <= r_runs = {} (ratio {:.3})",
        m1_steps,
        b_unbal[0],
        m1_steps as f64 / r1
    );
}

fn benchmark_corpus(
    corpus_name: &str,
    blocks: &[LoadedBlock],
    arms: &[Arm],
    rounds: usize,
    cold: bool,
    tsv_out: &mut String,
) {
    let cache_label = if cold { "COLD_64M" } else { "WARM" };
    let total_n: usize = blocks.iter().map(|b| b.n).sum();
    let total_r: usize = blocks.iter().map(|b| b.r_runs).sum();
    let mut flush_buf = if cold { vec![0u8; 64 * 1024 * 1024] } else { Vec::new() };

    // Warmup + mandatory exactness verification on all arms.
    for &arm in arms {
        let _ = run_arm_once(arm, blocks, true);
    }

    let mut samples: Vec<Vec<ArmSample>> = (0..arms.len()).map(|_| Vec::with_capacity(rounds)).collect();

    for r in 0..rounds {
        for step in 0..arms.len() {
            let idx = (step + r) % arms.len();
            if cold {
                flush_caches(&mut flush_buf, r * arms.len() + step);
            }
            let s = run_arm_once(arms[idx], blocks, false);
            tsv_out.push_str(&format!(
                "{corpus_name}\t{cache_label}\t{}\t{r}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\n",
                arms[idx].name(),
                s.c_cpu_ms,
                s.e_cpu_ms,
                s.ce_cpu_ms,
                s.ce_wall_ms,
                s.persist_bytes,
                s.peak_scratch_bytes,
            ));
            samples[idx].push(s);
        }
    }

    // Find CtrlOpen median & spread for ratio reporting.
    let ctrl_idx = arms
        .iter()
        .position(|&a| a == Arm::CtrlOpen)
        .unwrap_or(0);
    let mut ctrl_ces: Vec<f64> = samples[ctrl_idx].iter().map(|s| s.ce_cpu_ms).collect();
    let ctrl_med = median(&mut ctrl_ces);
    let ctrl_min = ctrl_ces[0];
    let ctrl_max = *ctrl_ces.last().unwrap();
    let ctrl_spread = if ctrl_min > 0.0 { ctrl_max / ctrl_min } else { f64::INFINITY };
    let valid_str = if ctrl_spread <= 1.25 { "VALID" } else { "VOID" };

    println!(
        "\n=== {corpus_name} [{cache_label}] ({} blks, {:.2} MB, r/n={:.4}) | ctrl spread={:.3} ({valid_str}) ===",
        blocks.len(),
        total_n as f64 / 1e6,
        total_r as f64 / total_n as f64,
        ctrl_spread
    );
    println!(
        "{:<22} {:>8} {:>8} {:>8} {:>19} {:>8} {:>7} {:>8} {:>8}",
        "arm", "C_ms", "E_ms", "CE_ms", "[min..max]", "vs_open", "zo", "pers_MB", "pk_MiB"
    );

    for (idx, &arm) in arms.iter().enumerate() {
        let mut cs: Vec<f64> = samples[idx].iter().map(|s| s.c_cpu_ms).collect();
        let mut es: Vec<f64> = samples[idx].iter().map(|s| s.e_cpu_ms).collect();
        let mut ces: Vec<f64> = samples[idx].iter().map(|s| s.ce_cpu_ms).collect();
        let c_med = median(&mut cs);
        let e_med = median(&mut es);
        let ce_med = median(&mut ces);
        let ce_min = ces[0];
        let ce_max = *ces.last().unwrap();
        let ratio = if ctrl_med > 0.0 { ce_med / ctrl_med } else { 0.0 };
        let zo = if idx == ctrl_idx {
            "CTRL"
        } else if ce_max < ctrl_min {
            "FAST"
        } else if ce_min > ctrl_max {
            "SLOW"
        } else {
            "OVLP"
        };
        let pers_mb = samples[idx][0].persist_bytes as f64 / 1e6;
        let pk_mib = samples[idx][0].peak_scratch_bytes as f64 / (1024.0 * 1024.0);
        println!(
            "{:<22} {:>8.2} {:>8.2} {:>8.2} [{:>7.2}..{:>7.2}] {:>7.3}x {:>7} {:>8.2} {:>8.2}",
            arm.name(),
            c_med,
            e_med,
            ce_med,
            ce_min,
            ce_max,
            ratio,
            zo,
            pers_mb,
            pk_mib
        );
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
}

fn find_repo_root() -> PathBuf {
    let mut cur = std::env::current_dir().unwrap();
    loop {
        if cur.join("bench/wikidata.json").exists() {
            return cur;
        }
        if !cur.pop() {
            panic!("could not find repo root with bench/wikidata.json");
        }
    }
}

#[inline(never)]
fn mbs_callgrind_roi(arm: Arm, blocks: &[LoadedBlock]) -> ArmSample {
    std::hint::black_box(run_arm_once(arm, blocks, false))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = String::from("census");
    let mut out_tsv: Option<PathBuf> = None;
    let mut cg_arm = String::from("ctrl_mibz2_open");
    let mut cg_blocks = 20usize;
    let mut dev_rounds = 3usize;
    let mut suite = String::from("all");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                i += 1;
                stage = args[i].clone();
            }
            "--tsv" => {
                i += 1;
                out_tsv = Some(PathBuf::from(&args[i]));
            }
            "--arm" => {
                i += 1;
                cg_arm = args[i].clone();
            }
            "--blocks" => {
                i += 1;
                cg_blocks = args[i].parse().unwrap();
            }
            "--rounds" => {
                i += 1;
                dev_rounds = args[i].parse().unwrap();
            }
            "--suite" => {
                i += 1;
                suite = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    let root = find_repo_root();
    let corpora_dir = root.join("corpora");

    if stage == "build-corpora" {
        let win_dir = root.join("windows/wikidata-20261019");
        let wiki_out = corpora_dir.join("wikidata.bz2");
        let blks = build_wikidata_bz2(&win_dir, &wiki_out).expect("build wikidata.bz2");
        println!("built {} ({blks} blocks)", wiki_out.display());

        let docs_b = build_repo_corpus(&root, "docs", "md", 12_000_000, &corpora_dir.join("docs_md.bz2"))
            .expect("build docs_md.bz2");
        println!("built docs_md.bz2 ({docs_b} raw bytes)");

        let src_b = build_repo_corpus(&root, "src", "rs", 9_000_000, &corpora_dir.join("src_rs.bz2"))
            .expect("build src_rs.bz2");
        println!("built src_rs.bz2 ({src_b} raw bytes)");

        let json_b = build_repo_corpus(&root, "frontier", "json", 10_000_000, &corpora_dir.join("repo_json.bz2"))
            .expect("build repo_json.bz2");
        println!("built repo_json.bz2 ({json_b} raw bytes)");

        build_synthetic_guards(&corpora_dir).expect("build synthetic guards");
        println!("built synthetic guards under {}", corpora_dir.display());
        return;
    }

    let wiki_path = corpora_dir.join("wikidata.bz2");
    if !wiki_path.exists() {
        panic!("missing {}; run `--stage build-corpora` first", wiki_path.display());
    }

    if stage == "callgrind" {
        let arm = Arm::from_name(&cg_arm).unwrap_or_else(|| panic!("unknown arm {cg_arm}"));
        let slice = load_corpus_limited(&wiki_path, true, cg_blocks, false).expect("load wikidata");
        let s = mbs_callgrind_roi(arm, &slice);
        println!(
            "callgrind arm={} blks={} ce_cpu_ms={:.2} persist_MB={:.2} peak_MiB={:.2}",
            arm.name(),
            slice.len(),
            s.ce_cpu_ms,
            s.persist_bytes as f64 / 1e6,
            s.peak_scratch_bytes as f64 / (1024.0 * 1024.0)
        );
        return;
    }

    let wiki_all = load_corpus(&wiki_path, true).expect("load wikidata");
    let split = wiki_all.len().min(117);
    let wiki_train = &wiki_all[..split];
    let wiki_heldout = &wiki_all[split..];
    println!(
        "Loaded wikidata Open blocks: total={} (train={}, heldout={})",
        wiki_all.len(),
        wiki_train.len(),
        wiki_heldout.len()
    );
    {
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }

    if stage == "census" {
        run_census("wikidata_train", wiki_train);
        for name in ["docs_md", "src_rs", "repo_json"] {
            let p = corpora_dir.join(format!("{name}.bz2"));
            if p.exists() {
                let blks = load_corpus(&p, false).unwrap();
                run_census(name, &blks);
            }
        }
        return;
    }

    let mut tsv = String::from(
        "corpus\tcache\tarm\tround\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tce_wall_ms\tpersist_bytes\tpeak_scratch_bytes\n",
    );

    if stage == "dev" {
        let arms: Vec<Arm> = match suite.as_str() {
            "v1" => vec![
                Arm::CtrlOpen,
                Arm::CtrlSeg,
                Arm::V1M1D2L8,
                Arm::V1M2D2L8,
                Arm::V1M4D2L8,
                Arm::V1M8D2L8,
                Arm::V1M16D2L8,
            ],
            "v2" => vec![
                Arm::CtrlOpen,
                Arm::V1M8D2L8,
                Arm::V2M8Mid0Fin0L8,
                Arm::V2M8Mid0Fin2L8,
                Arm::V2M8Mid0Fin3L8,
                Arm::V2M8Mid0Fin4L8,
            ],
            "v3" => vec![
                Arm::CtrlOpen,
                Arm::V2M8Mid0Fin0L8,
                Arm::V2M8Mid0Fin3L8,
                Arm::V3M8AosL4,
                Arm::V3M8AosL8,
                Arm::V3M8AosL16,
                Arm::V3M8SoaL16,
                Arm::V3M4Mid0Fin3L8,
                Arm::V3M16Mid0Fin3L8,
            ],
            "v4" => vec![
                Arm::CtrlOpen,
                Arm::CtrlSeg,
                Arm::V4AosM2D4L8,
                Arm::V4AosM4D4L8,
                Arm::V4AosM8D0L8,
                Arm::V4AosM8D4L8,
                Arm::V4AosM8D8L8,
                Arm::V4AosM8D4L16,
                Arm::V4AosM16D4L8,
                Arm::V4AosM16D4L16,
            ],
            "v5" => vec![
                Arm::CtrlOpen,
                Arm::CtrlSeg,
                Arm::V4AosM4D4L8,
                Arm::V4AosM8D8L8,
                Arm::V5U64M8D4L8,
                Arm::V5U64M8D8L8,
                Arm::V5U64M8D8L4,
            ],
            _ => vec![
                Arm::CtrlOpen,
                Arm::CtrlSeg,
                Arm::V1M4D2L8,
                Arm::V1M8D2L8,
                Arm::V2M8Mid0Fin0L8,
                Arm::V2M8Mid0Fin3L8,
                Arm::V3M8AosL8,
                Arm::V3M8AosL16,
                Arm::V3M16Mid0Fin3L8,
            ],
        };
        let train_slice = &wiki_train[..wiki_train.len().min(cg_blocks)];
        let label = format!("wikidata_train{}", train_slice.len());
        benchmark_corpus(&label, train_slice, &arms, dev_rounds, false, &mut tsv);
        benchmark_corpus(&label, train_slice, &arms, dev_rounds, true, &mut tsv);
    } else if stage == "confirm" {
        let arms = [
            Arm::CtrlOpen,
            Arm::CtrlSeg,
            Arm::V4AosM4D4L8,
            Arm::V4AosM8D0L8,
            Arm::V5U64M8D8L4,
            Arm::V4AosM16D4L8,
        ];
        benchmark_corpus("wikidata_heldout", wiki_heldout, &arms, 7, false, &mut tsv);
        benchmark_corpus("wikidata_heldout", wiki_heldout, &arms, 7, true, &mut tsv);

        let guard_arms = [Arm::CtrlOpen, Arm::CtrlSeg, Arm::V5GatedU64M8D8L8];
        for name in ["docs_md", "src_rs", "guard_runs", "guard_random", "guard_periodic"] {
            let p = corpora_dir.join(format!("{name}.bz2"));
            if p.exists() {
                let blks = load_corpus(&p, false).unwrap();
                benchmark_corpus(name, &blks, &guard_arms, 5, false, &mut tsv);
            }
        }
    } else {
        panic!("unknown stage: {stage}");
    }

    if let Some(p) = out_tsv {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, &tsv).unwrap();
        println!("wrote raw TSV to {}", p.display());
    }
}
