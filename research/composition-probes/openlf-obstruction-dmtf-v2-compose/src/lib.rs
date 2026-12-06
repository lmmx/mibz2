#![forbid(unsafe_code)]

pub mod cycle_v2;
pub mod dissect;
pub mod openlf_v2;
pub mod pipeline_v2;

use std::io::{Cursor, Read};

use denser_anchor_quadspell_cycle_pool::pipeline::{
    decode_parallel_sink as da_decode_par, decode_seq_sink as da_decode_seq,
    BlockEngine as DaEngine, MagicFinder as DaFinder,
};
use direct_mtf_openlf_reverse_simd::pipeline::{
    decode_parallel_sink as dm_decode_par, decode_seq_sink as dm_decode_seq,
    BlockEngine as DmEngine, MagicFinder as DmFinder,
};
use mibz2::ErrorKind;

use crate::cycle_v2::SpellMode;
use crate::openlf_v2::{OpenLfV2Config, WireMode};
use crate::pipeline_v2::{decode_parallel_sink, decode_seq_sink, V2Engine};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchArm {
    Ship,
    Da(denser_anchor_quadspell_cycle_pool::open_core::OpenConfig),
    Dm(DmEngine),
    V2(V2Engine),
}

pub fn parse_arm(name: &str) -> Option<BenchArm> {
    match name {
        "C0_ship" => Some(BenchArm::Ship),
        "C1_v2b" => Some(BenchArm::Dm(direct_mtf_openlf_reverse_simd::find_arm(
            "C1_fwd_v2b",
        )?)),
        "C2_co16" => Some(BenchArm::Da(denser_anchor_quadspell_cycle_pool::find_arm(
            "C2_co16_k12",
        )?)),
        "C2_v2_inllong" => Some(BenchArm::Da(denser_anchor_quadspell_cycle_pool::find_arm(
            "V2_a32_k12_inllong",
        )?)),
        "C2_v2_dual2inl" => Some(BenchArm::Da(denser_anchor_quadspell_cycle_pool::find_arm(
            "V2_a32_k12_dual2inl",
        )?)),
        "C3_orig_dmtf" => Some(BenchArm::Dm(direct_mtf_openlf_reverse_simd::find_arm(
            "C3_fwd_dmtf_col1rc",
        )?)),
        "V1_orig_backra" => Some(BenchArm::Dm(direct_mtf_openlf_reverse_simd::find_arm(
            "V1_lf_dmtf_backra",
        )?)),
        "V4_orig_openlf" => Some(BenchArm::Dm(direct_mtf_openlf_reverse_simd::find_arm(
            "V4_lf_dmtf_co_k12_s32",
        )?)),
        "M1_clean_dmtf_fwd" => Some(BenchArm::V2(V2Engine::M1CleanDmtfFwd)),
        "M2_lf_w4cold_inllong" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::OrigW4Cold,
            SpellMode::InlLong,
        )))),
        "M2_lf_w4inl_inllong" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::W4Inl,
            SpellMode::InlLong,
        )))),
        "M2_lf_w4inl_dual2inl" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::W4Inl,
            SpellMode::Dual2Inl,
        )))),
        "M2_lf_w8inl_inllong" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::W8Inl,
            SpellMode::InlLong,
        )))),
        "M2_lf_w8inl_dual2inl" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::W8Inl,
            SpellMode::Dual2Inl,
        )))),
        "M2_lf_w16bl_dual2inl" => Some(BenchArm::V2(V2Engine::M2OpenLfV2(OpenLfV2Config::new(
            WireMode::W16Branchless,
            SpellMode::Dual2Inl,
        )))),
        _ => None,
    }
}

pub fn decode_arm(
    arm: BenchArm,
    threads: usize,
    data: &std::sync::Arc<[u8]>,
    out: &mut Vec<u8>,
) -> Result<String, ErrorKind> {
    out.clear();
    match arm {
        BenchArm::Ship => {
            if threads <= 1 {
                mibz2::BzReader::new(Cursor::new(data.as_ref()))
                    .read_to_end(out)
                    .map_err(|_| ErrorKind::Truncated)?;
            } else {
                mibz2::BzReader::parallel(Cursor::new(std::sync::Arc::clone(data)), threads)
                    .read_to_end(out)
                    .map_err(|_| ErrorKind::Truncated)?;
            }
            Ok("ship".to_string())
        }
        BenchArm::Da(cfg) => {
            let eng = DaEngine::FusedStream(cfg);
            let st = if threads <= 1 {
                da_decode_seq(data, eng, |c| out.extend_from_slice(c))?
            } else {
                da_decode_par(data, threads, eng, DaFinder::SafeF4, |c| {
                    out.extend_from_slice(c)
                })?
            };
            Ok(format!(
                "blk={} open={}+{} col={}+{}+{}",
                st.real_blocks,
                st.routes.blocks_open_streamed,
                st.routes.blocks_open_maxruns,
                st.routes.blocks_col_initial,
                st.routes.blocks_col_early_bailout,
                st.routes.blocks_chimeric_fallback
            ))
        }
        BenchArm::Dm(eng) => {
            let st = if threads <= 1 {
                dm_decode_seq(data, eng, |c| out.extend_from_slice(c))?
            } else {
                dm_decode_par(data, threads, eng, DmFinder::SafeF4, |c| {
                    out.extend_from_slice(c)
                })?
            };
            Ok(format!(
                "blk={} open={}+{} col={}+{}+rep={}",
                st.real_blocks,
                st.routes.blocks_open_direct,
                st.routes.blocks_open_maxruns,
                st.routes.blocks_col_initial,
                st.routes.blocks_col_chimeric_merge,
                st.routes.blocks_col_replay
            ))
        }
        BenchArm::V2(eng) => {
            let st = if threads <= 1 {
                decode_seq_sink(data, eng, |c| out.extend_from_slice(c))?
            } else {
                decode_parallel_sink(data, threads, eng, |c| out.extend_from_slice(c))?
            };
            Ok(format!(
                "blk={} fwd={} lf={} col_v2={} chim={} rep={} effK={:.2}",
                st.real_blocks,
                st.routes.blocks_open_fwd,
                st.routes.blocks_open_lf,
                st.routes.blocks_col_v2,
                st.routes.blocks_col_chimeric,
                st.routes.blocks_col_replay,
                st.cycle_tel.eff_k()
            ))
        }
    }
}
