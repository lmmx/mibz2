#![forbid(unsafe_code)]
//! `decoder-composition--l2-tiled-frontend-outq-compose`:
//! L2-tiled 2-phase & 3-phase `Huffman -> AVX2 MTF -> Slot4 OutQ16` front-end composition
//! with `#2391 V2` dense-anchor cycle chase/spell, zero-memset `OutQ16`, and L3-bounded
//! zero-handover parallel pooling.

pub mod pipeline;
pub mod tiled_frontend;

use std::io::Read;

use mibz2::{BzReader, ErrorKind};
use pipeline::{decode_stream_l3_pool, decode_stream_seq, PipelineStats, TiledConfig, TiledWorker};
use tiled_frontend::{OutqStorage, TileSchedule};
use zero_outq_forward_dense_anchor::open_core::CycleWalkMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    Ship,
    Orig2391,
    Tiled(TiledConfig),
}

pub const ARMS: &[(&str, ArmKind)] = &[
    ("C0_ship", ArmKind::Ship),
    ("C1_2391_orig", ArmKind::Orig2391),
    (
        "C2_defoutq",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::Coupled4K,
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 0,
        }),
    ),
    (
        "C2_defoutq_col42",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::Coupled4K,
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "C3_priv_hot",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::Coupled4K,
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t16_sub",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 4 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t32_sub",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 8 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t64_sub",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 16 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t128_sub",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 32 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_whole_sub",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub {
                max_slots: usize::MAX,
            },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t32_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 8 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t64_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 16 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t128_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 32 },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_whole_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch {
                max_slots: usize::MAX,
            },
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_v4l2_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Whole,
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t32_3ph_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 8 },
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t64_3ph_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 16 },
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_v4l2_3ph_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Whole,
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_t64_3ph_nomem",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::ThreePhaseBatch { max_slots: 16 },
            outq: OutqStorage::RecycledNoMemset,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_v4l2_3ph_nomem",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Whole,
            outq: OutqStorage::RecycledNoMemset,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    // Stage-2 Callgrind-driven refinements:
    // R1: Compose M1 (lowest L2/L3 traffic + largest D1mr win) with PrivateHotOutq / RecycledNoMemset.
    (
        "M1_t32_sub_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 8 },
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t64_sub_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 16 },
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M1_t32_sub_nomem",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::TwoPhaseSub { max_slots: 8 },
            outq: OutqStorage::RecycledNoMemset,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    // R2: V4L2Opt (exact lo..=hi open_cap sandwich eliminating 6.55M Ir cap127 scan + header n_sel col42).
    (
        "M2_v4l2_opt_3ph",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Opt,
            outq: OutqStorage::DeferredOut,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_v4l2_opt_priv",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Opt,
            outq: OutqStorage::PrivateHotOutq,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
    (
        "M2_v4l2_opt_nomem",
        ArmKind::Tiled(TiledConfig {
            schedule: TileSchedule::V4L2Opt,
            outq: OutqStorage::RecycledNoMemset,
            walk: CycleWalkMode::COMP_A32_K12_DUAL2INL,
            col_direct_pct: 42,
        }),
    ),
];

pub fn find_arm(name: &str) -> Option<ArmKind> {
    ARMS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

pub fn decode_ship_1t(data: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    out.clear();
    let mut r = BzReader::new(data);
    r.read_to_end(out).map_err(io_to_kind)?;
    Ok(())
}

pub fn decode_ship_par(
    data: &std::sync::Arc<[u8]>,
    workers: usize,
    out: &mut Vec<u8>,
) -> Result<(), ErrorKind> {
    out.clear();
    let mut r = BzReader::parallel(std::io::Cursor::new(std::sync::Arc::clone(data)), workers);
    r.read_to_end(out).map_err(io_to_kind)?;
    Ok(())
}

fn io_to_kind(e: std::io::Error) -> ErrorKind {
    if let Some(inner) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
        return inner.kind.clone();
    }
    ErrorKind::Truncated
}

pub fn decode_arm_1t(
    arm: ArmKind,
    data: &[u8],
    worker: &mut TiledWorker,
    out: &mut Vec<u8>,
) -> Result<PipelineStats, ErrorKind> {
    match arm {
        ArmKind::Ship => {
            decode_ship_1t(data, out)?;
            Ok(PipelineStats::default())
        }
        ArmKind::Orig2391 => {
            out.clear();
            let cfg = denser_anchor_quadspell_cycle_pool::open_core::OpenConfig::with_cycle_walk(
                denser_anchor_quadspell_cycle_pool::open_core::CycleWalkMode::COMP_A32_K12_DUAL2INL,
            );
            let _st = denser_anchor_quadspell_cycle_pool::pipeline::decode_seq_sink(
                data,
                denser_anchor_quadspell_cycle_pool::pipeline::BlockEngine::FusedStream(cfg),
                |chunk| out.extend_from_slice(chunk),
            )?;
            Ok(PipelineStats::default())
        }
        ArmKind::Tiled(tcfg) => decode_stream_seq(data, tcfg, worker, out),
    }
}

pub fn decode_arm_par(
    arm: ArmKind,
    data: &std::sync::Arc<[u8]>,
    workers: usize,
    out: &mut Vec<u8>,
) -> Result<PipelineStats, ErrorKind> {
    match arm {
        ArmKind::Ship => {
            decode_ship_par(data, workers, out)?;
            Ok(PipelineStats::default())
        }
        ArmKind::Orig2391 => {
            out.clear();
            let cfg = denser_anchor_quadspell_cycle_pool::open_core::OpenConfig::with_cycle_walk(
                denser_anchor_quadspell_cycle_pool::open_core::CycleWalkMode::COMP_A32_K12_DUAL2INL,
            );
            let _st = denser_anchor_quadspell_cycle_pool::pool::decode_overlapping_sink(
                data.as_ref(),
                workers,
                denser_anchor_quadspell_cycle_pool::pipeline::BlockEngine::FusedStream(cfg),
                |chunk| out.extend_from_slice(chunk),
            )?;
            Ok(PipelineStats::default())
        }
        ArmKind::Tiled(tcfg) => decode_stream_l3_pool(data.as_ref(), workers, tcfg, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fused_scan_mtf::corpora::{build_corpora, build_malformed_cases};
    use pipeline::verify_open_edges_parity;

    fn test_arms() -> &'static [&'static str] {
        &[
            "C2_defoutq",
            "C2_defoutq_col42",
            "C3_priv_hot",
            "M1_t16_sub",
            "M1_t64_sub",
            "M1_whole_sub",
            "M2_t32_3ph",
            "M2_t64_3ph",
            "M2_whole_3ph",
            "M2_v4l2_3ph",
            "M2_t64_3ph_priv",
            "M2_v4l2_3ph_priv",
            "M2_t64_3ph_nomem",
            "M1_t32_sub_priv",
            "M1_t64_sub_priv",
            "M1_t32_sub_nomem",
            "M2_v4l2_opt_3ph",
            "M2_v4l2_opt_priv",
            "M2_v4l2_opt_nomem",
        ]
    }

    #[test]
    fn exact_synthetic_and_edge_corpora_seq_and_par() {
        let corpora = build_corpora();
        let mut worker = TiledWorker::default();
        let mut ref_out = Vec::new();
        let mut cand_out = Vec::new();
        for c in &corpora {
            let bz_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(c.bz2.as_slice());
            decode_ship_1t(&c.bz2, &mut ref_out).expect("ship decode");
            assert_eq!(ref_out, c.raw, "ship mismatch on {}", c.name);
            for &name in test_arms() {
                let arm = find_arm(name).unwrap();
                decode_arm_1t(arm, &c.bz2, &mut worker, &mut cand_out)
                    .unwrap_or_else(|e| panic!("1T {name} on {}: {e:?}", c.name));
                assert_eq!(cand_out, ref_out, "1T mismatch {name} on {}", c.name);

                decode_arm_par(arm, &bz_arc, 2, &mut cand_out)
                    .unwrap_or_else(|e| panic!("par2 {name} on {}: {e:?}", c.name));
                assert_eq!(cand_out, ref_out, "par2 mismatch {name} on {}", c.name);

                if let ArmKind::Tiled(tcfg) = arm {
                    verify_open_edges_parity(&c.bz2, tcfg)
                        .unwrap_or_else(|e| panic!("edges parity {name} on {}: {e}", c.name));
                }
            }
        }
    }

    #[test]
    fn exact_malformed_errorkind_parity_13_cases() {
        let cases = build_malformed_cases();
        assert!(
            cases.len() >= 13,
            "expected >= 13 malformed cases, got {}",
            cases.len()
        );
        let mut worker = TiledWorker::default();
        let mut out_ref = Vec::new();
        let mut out_cand = Vec::new();
        for (cname, cbz2) in &cases {
            let bz_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(cbz2.as_slice());
            let expected = decode_ship_1t(cbz2, &mut out_ref).unwrap_err();
            for &name in &[
                "C2_defoutq",
                "M1_t64_sub",
                "M2_t64_3ph",
                "M2_v4l2_3ph",
                "M2_t64_3ph_priv",
                "M2_t64_3ph_nomem",
                "M1_t32_sub_priv",
                "M2_v4l2_opt_3ph",
                "M2_v4l2_opt_priv",
            ] {
                let arm = find_arm(name).unwrap();
                let got_1t = decode_arm_1t(arm, cbz2, &mut worker, &mut out_cand).unwrap_err();
                assert_eq!(
                    got_1t, expected,
                    "1T malformed ErrorKind mismatch on {cname} for {name}"
                );
                let got_par = decode_arm_par(arm, &bz_arc, 2, &mut out_cand).unwrap_err();
                assert_eq!(
                    got_par, expected,
                    "par2 malformed ErrorKind mismatch on {cname} for {name}"
                );
            }
        }
    }
}
