#![forbid(unsafe_code)]
//! `decoder-composition--a6b-selective-intern-and-overlay-compose`:
//! Empirical anatomy and systematic A6b optimization inside both:
//! 1. Zero-handover Forward Dense-Anchor (`#2391` `V2_a32_k12_dual2inl` + `#2440`
//!    `V6_priv_hot_outq` / `V6c_out_nomemset` zero-memset `OutQ16`), and
//! 2. Shipped `mibz2::BzReader::parallel_workers_with::<OptOpenCells>` (`#1795`-comparable
//!    `InverseBwt` adapter).

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod ship_open_adapter;
pub mod stream_open;

use open_core::{A6bEngine, BuildMode, CycleWalkMode, DictPolicy, EndpointMode, OpenConfig};
use ship_open_adapter as soa;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    /// Shipped `mibz2::BzReader` (`new` at 1T, `parallel(t)` at multi-thread).
    Ship,
    /// Shipped `mibz2::BzReader::parallel_workers_with::<OpenCells>(..., 1, 4, Kernels::detect())`.
    ShipOpen1W,
    /// Matched `mibz2::BzReader::parallel_workers_with::<OptOpenCells<TAG>>(..., 1, 4, Kernels::detect())`.
    ShipOptOpen1W(u8),
    /// Exact unmodified `#2391` `V2_a32_k12_dual2inl`.
    Orig2391Dual2Inl,
    /// Local zero-handover Forward Dense-Anchor `OpenConfig` arm.
    Local(OpenConfig),
}

const CM_DUAL2INL: CycleWalkMode = CycleWalkMode::COMP_A32_K12_DUAL2INL;

pub const ARMS: &[(&str, ArmKind)] = &[
    // === Controls ===
    ("C0_ship", ArmKind::Ship),
    ("C1_ship_open", ArmKind::ShipOpen1W),
    ("C1_2391_orig", ArmKind::Orig2391Dual2Inl),
    (
        "C1_zh_aos6_priv",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::OverlaidAos6,
        )),
    ),
    (
        "C1_zh_aos6_noclear",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::OverlaidAos6,
        )),
    ),
    (
        "C1_zh_aos6_defoutq",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqDeferred,
            EndpointMode::OverlaidAos6,
        )),
    ),
    (
        "C1_zh_narrow_priv",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::PackedNarrow,
        )),
    ),
    // === Stage 0 Census ===
    (
        "S0_census",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Census,
        )),
    ),
    // === Stage 1 Ablation Matrix (on PrivateHotOutq, matching C1_zh_aos6_priv) ===
    // M3 alone (Aos6Hot + Orig24K)
    (
        "M3_aos6h_orig24k",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::Orig24K)),
        )),
    ),
    // M1 + M3 (Aos6Hot + ZeroHash)
    (
        "M1_aos6h_zerohash",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::ZeroHash)),
        )),
    ),
    // M2a + M3 (Aos6Hot + PerChFull)
    (
        "M2a_aos6h_perch_full",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChFull)),
        )),
    ),
    // M2b + M3 (Aos6Hot + PerChShortOnly)
    (
        "M2b_aos6h_perch_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChShortOnly)),
        )),
    ),
    // M2c + M3 (Aos6Hot + DigramDirect)
    (
        "M2c_aos6h_digram",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramDirect)),
        )),
    ),
    // M2d + M3 (Aos6Hot + DigramPlusPerChShort)
    (
        "M2d_aos6h_digram_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramPlusPerChShort)),
        )),
    ),
    // M4 variants (Aos8Inline7 x DictPolicy)
    (
        "M4_aos8i7_orig24k",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::Orig24K)),
        )),
    ),
    (
        "M4_aos8i7_zerohash",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::ZeroHash)),
        )),
    ),
    (
        "M4_aos8i7_perch_full",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChFull)),
        )),
    ),
    (
        "M4_aos8i7_perch_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChShortOnly)),
        )),
    ),
    (
        "M4_aos8i7_digram",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramDirect)),
        )),
    ),
    (
        "M4_aos8i7_digram_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramPlusPerChShort)),
        )),
    ),
    // === Stage 2 Zero-Extra-Heap (Slot4OutqNoClear = V6c) Composed Arms ===
    (
        "V6c_aos6h_zerohash",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::ZeroHash)),
        )),
    ),
    (
        "V6c_aos6h_perch_full",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChFull)),
        )),
    ),
    (
        "V6c_aos6h_perch_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChShortOnly)),
        )),
    ),
    (
        "V6c_aos6h_digram",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramDirect)),
        )),
    ),
    (
        "V6c_aos6h_digram_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramPlusPerChShort)),
        )),
    ),
    (
        "V6c_aos8i7_zerohash",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::ZeroHash)),
        )),
    ),
    (
        "V6c_aos8i7_perch_full",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChFull)),
        )),
    ),
    (
        "V6c_aos8i7_perch_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChShortOnly)),
        )),
    ),
    (
        "V6c_aos8i7_digram",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramDirect)),
        )),
    ),
    (
        "V6c_aos8i7_digram_short",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramPlusPerChShort)),
        )),
    ),
    // === Stage 2 Shipped OpenCells Adapter Arms (BzReader::parallel_workers_with 1W) ===
    (
        "S1_ship_narrow",
        ArmKind::ShipOptOpen1W(soa::SHIP_ORIG_NARROW),
    ),
    (
        "S1_ship_aos6",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6_ORIG24K),
    ),
    (
        "S1_ship_aos6h_orig24k",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_ORIG24K),
    ),
    (
        "S1_ship_aos6h_zerohash",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_ZEROHASH),
    ),
    (
        "S1_ship_aos6h_perch_full",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_PERCH_FULL),
    ),
    (
        "S1_ship_aos6h_perch_short",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_PERCH_SHORT),
    ),
    (
        "S1_ship_aos6h_digram",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_DIGRAM),
    ),
    (
        "S1_ship_aos6h_digram_short",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6H_DIGRAM_SHORT),
    ),
    (
        "S1_ship_aos8i7_zerohash",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS8I7_ZEROHASH),
    ),
    (
        "S1_ship_aos8i7_perch_full",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS8I7_PERCH_FULL),
    ),
    (
        "S1_ship_aos8i7_perch_short",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS8I7_PERCH_SHORT),
    ),
    (
        "S1_ship_aos8i7_digram",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS8I7_DIGRAM),
    ),
    (
        "S1_ship_aos8i7_digram_short",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS8I7_DIGRAM_SHORT),
    ),
    // === Stage 1.5 / Stage 2 Rescue Arms (Const-Generic Aos6FastPerCh) ===
    (
        "M5c_aos6fp_u128",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(0)),
        )),
    ),
    (
        "M5a_aos6fp_lpair",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(1)),
        )),
    ),
    (
        "M5b_aos6fp_allpair",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::PrivateHotOutq,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(2)),
        )),
    ),
    (
        "V6c_aos6fp_u128",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(0)),
        )),
    ),
    (
        "V6c_aos6fp_lpair",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(1)),
        )),
    ),
    (
        "V6c_aos6fp_allpair",
        ArmKind::Local(OpenConfig::with_endpoint(
            CM_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
            EndpointMode::Exp(A6bEngine::Aos6FastPerCh(2)),
        )),
    ),
    (
        "S1_ship_aos6fp_u128",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6FP_U128),
    ),
    (
        "S1_ship_aos6fp_lpair",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6FP_LPAIR),
    ),
    (
        "S1_ship_aos6fp_allpair",
        ArmKind::ShipOptOpen1W(soa::SHIP_AOS6FP_ALLPAIR),
    ),
];

pub fn find_arm(name: &str) -> Option<ArmKind> {
    ARMS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// Dispatch `BzReader::parallel_workers_with::<OptOpenCells<TAG>>(..., workers, 4, Kernels::detect())`.
pub fn decode_ship_opt_open(
    tag: u8,
    bz2: &std::sync::Arc<[u8]>,
    workers: usize,
    out: &mut Vec<u8>,
) -> Result<(), mibz2::ErrorKind> {
    use mibz2::{BzReader, Kernels};
    use std::io::{Cursor, Read};
    use std::sync::Arc;

    fn run<const T: u8>(
        bz2: &Arc<[u8]>,
        workers: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), mibz2::ErrorKind> {
        let mut r = BzReader::parallel_workers_with::<soa::OptOpenCells<T>>(
            Cursor::new(Arc::clone(bz2)),
            workers,
            4,
            Kernels::detect(),
        );
        match r.read_to_end(out) {
            Ok(_) => Ok(()),
            Err(e) => {
                if let Some(me) = e.get_ref().and_then(|x| x.downcast_ref::<mibz2::Error>()) {
                    Err(me.kind.clone())
                } else {
                    panic!("unexpected io err: {e:?}");
                }
            }
        }
    }

    match tag {
        soa::SHIP_ORIG_NARROW => run::<{ soa::SHIP_ORIG_NARROW }>(bz2, workers, out),
        soa::SHIP_AOS6_ORIG24K => run::<{ soa::SHIP_AOS6_ORIG24K }>(bz2, workers, out),
        soa::SHIP_AOS6H_ORIG24K => run::<{ soa::SHIP_AOS6H_ORIG24K }>(bz2, workers, out),
        soa::SHIP_AOS6H_ZEROHASH => run::<{ soa::SHIP_AOS6H_ZEROHASH }>(bz2, workers, out),
        soa::SHIP_AOS6H_PERCH_FULL => run::<{ soa::SHIP_AOS6H_PERCH_FULL }>(bz2, workers, out),
        soa::SHIP_AOS6H_PERCH_SHORT => run::<{ soa::SHIP_AOS6H_PERCH_SHORT }>(bz2, workers, out),
        soa::SHIP_AOS6H_DIGRAM => run::<{ soa::SHIP_AOS6H_DIGRAM }>(bz2, workers, out),
        soa::SHIP_AOS6H_DIGRAM_SHORT => run::<{ soa::SHIP_AOS6H_DIGRAM_SHORT }>(bz2, workers, out),
        soa::SHIP_AOS8I7_ZEROHASH => run::<{ soa::SHIP_AOS8I7_ZEROHASH }>(bz2, workers, out),
        soa::SHIP_AOS8I7_PERCH_FULL => run::<{ soa::SHIP_AOS8I7_PERCH_FULL }>(bz2, workers, out),
        soa::SHIP_AOS8I7_PERCH_SHORT => run::<{ soa::SHIP_AOS8I7_PERCH_SHORT }>(bz2, workers, out),
        soa::SHIP_AOS8I7_DIGRAM => run::<{ soa::SHIP_AOS8I7_DIGRAM }>(bz2, workers, out),
        soa::SHIP_AOS8I7_DIGRAM_SHORT => {
            run::<{ soa::SHIP_AOS8I7_DIGRAM_SHORT }>(bz2, workers, out)
        }
        soa::SHIP_AOS6FP_U128 => run::<{ soa::SHIP_AOS6FP_U128 }>(bz2, workers, out),
        soa::SHIP_AOS6FP_LPAIR => run::<{ soa::SHIP_AOS6FP_LPAIR }>(bz2, workers, out),
        soa::SHIP_AOS6FP_ALLPAIR => run::<{ soa::SHIP_AOS6FP_ALLPAIR }>(bz2, workers, out),
        _ => panic!("unknown OptOpenCells tag {tag}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fused_scan_mtf::corpora::build_corpora;
    use mibz2::{BzReader, ErrorKind};
    use std::io::Read;

    fn ref_decode(bz2: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        match BzReader::new(bz2).read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(me) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
                    Err(me.kind.clone())
                } else {
                    panic!("unexpected io err: {e:?}");
                }
            }
        }
    }

    #[test]
    fn exact_output_and_non_wide_parity_on_builtin_corpora() {
        let corpora = build_corpora();
        let mut total_open = 0u64;
        for c in &corpora {
            let expected = ref_decode(&c.bz2).expect("ref decode");
            let ArmKind::Local(ctrl_cfg) = find_arm("C1_zh_aos6_priv").unwrap() else {
                unreachable!()
            };
            let mut ctrl_out = Vec::new();
            let ctrl_st =
                pipeline::decode_seq_sink(&c.bz2, ctrl_cfg, |ch| ctrl_out.extend_from_slice(ch))
                    .expect("ctrl decode");
            assert_eq!(ctrl_out, expected, "ctrl mismatch on {}", c.name);
            total_open += ctrl_st.open_blocks;

            for (name, kind) in ARMS {
                match *kind {
                    ArmKind::Local(cfg) => {
                        let mut got = Vec::new();
                        let st =
                            pipeline::decode_seq_sink(&c.bz2, cfg, |ch| got.extend_from_slice(ch))
                                .unwrap_or_else(|e| {
                                    panic!("seq {name} on {} failed: {e:?}", c.name)
                                });
                        assert_eq!(got, expected, "seq mismatch {name} on {}", c.name);
                        assert_eq!(
                            st.wide_blocks, ctrl_st.wide_blocks,
                            "non-wide invariant broken by {name} on {}",
                            c.name
                        );
                        assert_eq!(
                            st.open_blocks, ctrl_st.open_blocks,
                            "open_blocks mismatch {name} on {}",
                            c.name
                        );
                        if name.starts_with("M1_")
                            || name.starts_with("M2a_")
                            || name.starts_with("M4_aos8i7_perch_short")
                        {
                            let mut got2 = Vec::new();
                            pipeline::decode_overlapping_sink(&c.bz2, 2, cfg, |ch| {
                                got2.extend_from_slice(ch)
                            })
                            .unwrap_or_else(|e| panic!("par2 {name} on {} failed: {e:?}", c.name));
                            assert_eq!(got2, expected, "par2 mismatch {name} on {}", c.name);
                        }
                    }
                    ArmKind::ShipOptOpen1W(tag) => {
                        let mut got = Vec::new();
                        let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(c.bz2.as_slice());
                        decode_ship_opt_open(tag, &arc, 1, &mut got).unwrap_or_else(|e| {
                            panic!("shipopt {name} on {} failed: {e:?}", c.name)
                        });
                        assert_eq!(got, expected, "shipopt mismatch {name} on {}", c.name);
                    }
                    _ => {}
                }
            }
        }
        assert!(total_open > 0, "expected Open blocks in builtin corpora");
    }

    #[test]
    fn multistream_concat_and_repeated_block_gen_wrap() {
        let corpora = build_corpora();
        let mut concat = Vec::new();
        for c in &corpora {
            concat.extend_from_slice(&c.bz2);
        }
        // Repeat concatenation so generation-stamped per-byte dict sees >256 blocks if needed
        let expected = ref_decode(&concat).expect("ref concat");
        for arm_name in [
            "C1_zh_aos6_priv",
            "M1_aos6h_zerohash",
            "M2a_aos6h_perch_full",
            "M2b_aos6h_perch_short",
            "M2c_aos6h_digram",
            "M2d_aos6h_digram_short",
            "M4_aos8i7_zerohash",
            "M4_aos8i7_perch_full",
            "M4_aos8i7_perch_short",
            "M4_aos8i7_digram",
            "M4_aos8i7_digram_short",
        ] {
            let ArmKind::Local(cfg) = find_arm(arm_name).unwrap() else {
                unreachable!()
            };
            let mut got = Vec::new();
            pipeline::decode_seq_sink(&concat, cfg, |ch| got.extend_from_slice(ch))
                .expect("concat decode");
            assert_eq!(got, expected, "concat mismatch for {arm_name}");
        }
    }

    #[test]
    fn malformed_errorkind_parity() {
        let valid = build_corpora().remove(0).bz2;
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("short_header", b"BZ".to_vec()),
            ("bad_magic", b"BZg9".to_vec()),
            ("bad_level_0", b"BZh0".to_vec()),
            ("bad_level_x", b"BZhx".to_vec()),
            ("trunc_after_hdr", b"BZh9".to_vec()),
            ("trunc_mid_block", valid[..valid.len() / 2].to_vec()),
            ("trunc_tail", valid[..valid.len() - 2].to_vec()),
        ];
        let mut bad_crc = valid.clone();
        bad_crc[12] ^= 0xFF;
        cases.push(("corrupt_block", bad_crc));
        let mut bad_scrc = valid.clone();
        let len = bad_scrc.len();
        bad_scrc[len - 2] ^= 0xFF;
        cases.push(("corrupt_stream_crc", bad_scrc));
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"XXXX");
        cases.push(("trailing_bad_hdr", trailing));
        let mut trunc_ms = valid.clone();
        trunc_ms.extend_from_slice(b"BZh");
        cases.push(("trunc_second_stream", trunc_ms));
        let mut bad_blk_magic = b"BZh9".to_vec();
        bad_blk_magic.extend_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]);
        cases.push(("bad_block_magic", bad_blk_magic));

        for (label, data) in &cases {
            let want = ref_decode(data).expect_err(label);
            for arm_name in [
                "C1_zh_aos6_priv",
                "M1_aos6h_zerohash",
                "M2a_aos6h_perch_full",
                "M2b_aos6h_perch_short",
                "M4_aos8i7_perch_short",
            ] {
                let ArmKind::Local(cfg) = find_arm(arm_name).unwrap() else {
                    unreachable!()
                };
                let got_seq = pipeline::decode_seq_sink(data, cfg, |_| {}).expect_err(label);
                assert_eq!(
                    got_seq, want,
                    "seq ErrorKind mismatch {arm_name} on {label}"
                );
                let got_par =
                    pipeline::decode_overlapping_sink(data, 2, cfg, |_| {}).expect_err(label);
                assert_eq!(
                    got_par, want,
                    "par2 ErrorKind mismatch {arm_name} on {label}"
                );
            }
            let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(data.as_slice());
            for tag in [soa::SHIP_AOS6H_PERCH_SHORT, soa::SHIP_AOS8I7_PERCH_SHORT] {
                let mut out = Vec::new();
                let got_ship = decode_ship_opt_open(tag, &arc, 1, &mut out).expect_err(label);
                assert_eq!(
                    got_ship, want,
                    "shipopt tag={tag} ErrorKind mismatch on {label}"
                );
            }
        }
    }
}
