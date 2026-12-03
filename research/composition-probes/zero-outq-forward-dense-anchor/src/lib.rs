#![forbid(unsafe_code)]
//! `decoder-composition--zero-outq-forward-dense-anchor`:
//! Zero-`OutQ16` Forward Sequential-Tape (`SeqDirect`, `SeqL1Buf`) and 16-Bucket Coarse-Radix
//! (`Radix16`, `Radix16Cl64`) construction composed with `#2391` Forward Dense-Anchor `V2`
//! (`A=32/adaptive, K=12, Dual2Inl/InlLong`).

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use open_core::{BuildMode, CycleWalkMode, OpenConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    /// Shipped `mibz2::BzReader`.
    Ship,
    /// Exact unmodified `#2391` `V2_a32_k12_dual2inl` (with `out.resize` before Huffman).
    Orig2391Dual2Inl,
    /// Exact unmodified `#2391` `V2_a32_k12_inllong` (with `out.resize` before Huffman).
    Orig2391InlLong,
    /// Local `OpenConfig` arm (either `Slot4OutqDeferred` fair control or Zero-`OutQ16` challenger).
    Local(OpenConfig),
}

pub const ARMS: &[(&str, ArmKind)] = &[
    ("C0_ship", ArmKind::Ship),
    ("C1_2391_orig", ArmKind::Orig2391Dual2Inl),
    ("C1_2391_orig_inllong", ArmKind::Orig2391InlLong),
    (
        "C2_defoutq",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::Slot4OutqDeferred,
        )),
    ),
    (
        "C2_defoutq_inllong",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_INLLONG,
            BuildMode::Slot4OutqDeferred,
        )),
    ),
    (
        "V1_seq_direct",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::SeqDirect,
        )),
    ),
    (
        "V1_seq_direct_inllong",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_INLLONG,
            BuildMode::SeqDirect,
        )),
    ),
    (
        "V2_seq_l1buf",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::SeqL1Buf,
        )),
    ),
    (
        "V3_radix16",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::Radix16,
        )),
    ),
    (
        "V3_radix16_inllong",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_INLLONG,
            BuildMode::Radix16,
        )),
    ),
    (
        "V3b_radix16_cl64",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::Radix16Cl64,
        )),
    ),
    (
        "V4_seq_direct_adapt",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_ADAPT_K12_DUAL2INL,
            BuildMode::SeqDirect,
        )),
    ),
    (
        "V4_radix16_adapt",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_ADAPT_K12_DUAL2INL,
            BuildMode::Radix16,
        )),
    ),
    (
        "V5a_seq_b4",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::SeqB4,
        )),
    ),
    (
        "V5b_seq_b8",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::SeqB8,
        )),
    ),
    (
        "V5b_seq_b8_inllong",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_INLLONG,
            BuildMode::SeqB8,
        )),
    ),
    (
        "V5c_seq_b16",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::SeqB16,
        )),
    ),
    (
        "V5d_radix16_b8",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::Radix16B8,
        )),
    ),
    (
        "V6_priv_hot_outq",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::PrivateHotOutq,
        )),
    ),
    (
        "V6_priv_hot_outq_inllong",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_INLLONG,
            BuildMode::PrivateHotOutq,
        )),
    ),
    (
        "V6_priv_hot_outq_adapt",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_ADAPT_K12_DUAL2INL,
            BuildMode::PrivateHotOutq,
        )),
    ),
    (
        "V6c_out_nomemset",
        ArmKind::Local(OpenConfig::with_cycle_walk(
            CycleWalkMode::COMP_A32_K12_DUAL2INL,
            BuildMode::Slot4OutqNoClear,
        )),
    ),
];

pub fn find_arm(name: &str) -> Option<ArmKind> {
    ARMS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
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
    fn bit_exact_edges_and_full_output_on_builtin_corpora() {
        let corpora = build_corpora();
        let mut total_open = 0usize;
        for c in &corpora {
            let n_open = pipeline::verify_edges_exact(&c.bz2)
                .unwrap_or_else(|e| panic!("edges mismatch on {}: {e}", c.name));
            total_open += n_open;

            let expected = ref_decode(&c.bz2).expect("ref decode");
            for (name, kind) in ARMS {
                if let ArmKind::Local(cfg) = *kind {
                    let mut got = Vec::new();
                    pipeline::decode_seq_sink(&c.bz2, cfg, |ch| got.extend_from_slice(ch))
                        .unwrap_or_else(|e| panic!("seq {name} on {} failed: {e:?}", c.name));
                    assert_eq!(got, expected, "seq output mismatch {name} on {}", c.name);

                    let mut got16 = Vec::new();
                    pipeline::decode_seq_cold16_sink(&c.bz2, cfg, |ch| got16.extend_from_slice(ch))
                        .unwrap_or_else(|e| panic!("cold16 {name} on {} failed: {e:?}", c.name));
                    assert_eq!(got16, expected, "cold16 mismatch {name} on {}", c.name);

                    let mut got2 = Vec::new();
                    pipeline::decode_overlapping_sink(&c.bz2, 2, cfg, |ch| {
                        got2.extend_from_slice(ch)
                    })
                    .unwrap_or_else(|e| panic!("par2 {name} on {} failed: {e:?}", c.name));
                    assert_eq!(got2, expected, "par2 mismatch {name} on {}", c.name);
                }
            }
        }
        assert!(total_open > 0, "expected Open blocks in builtin corpora");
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
        // Flip block CRC byte
        let mut bad_crc = valid.clone();
        bad_crc[12] ^= 0xFF;
        cases.push(("corrupt_block", bad_crc));
        // Flip final stream CRC byte
        let mut bad_scrc = valid.clone();
        let len = bad_scrc.len();
        bad_scrc[len - 2] ^= 0xFF;
        cases.push(("corrupt_stream_crc", bad_scrc));
        // Non-zero trailing garbage after stream
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"XXXX");
        cases.push(("trailing_bad_hdr", trailing));
        // Multi-stream truncated second header
        let mut trunc_ms = valid.clone();
        trunc_ms.extend_from_slice(b"BZh");
        cases.push(("trunc_second_stream", trunc_ms));
        // Bad block magic after valid header
        let mut bad_blk_magic = b"BZh9".to_vec();
        bad_blk_magic.extend_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]);
        cases.push(("bad_block_magic", bad_blk_magic));

        for (label, data) in &cases {
            let want = ref_decode(data).expect_err(label);
            for arm_name in [
                "C2_defoutq",
                "V1_seq_direct",
                "V2_seq_l1buf",
                "V3_radix16",
                "V3b_radix16_cl64",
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
        }
    }
}
