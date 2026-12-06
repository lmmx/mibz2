#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--denser-anchor-quadspell-cycle-pool`.
//!
//! Evaluates three complementary cross-stage mechanisms over `OverlaidAos6 + Slot4`:
//! - M1 (`denser-decoupled-cycle-anchors`): `A in {32, 64, 128}`, `K in {8, 12, 16}`, flat
//!   `run_pool` (zero per-anchor `Vec`), `O(1)` modular anchor inverse.
//! - M2 (`quad-inline-deferred-flush-cycle-spell`): deferred `total_bwt` + overrun-padded
//!   `1x / 2x-dual / 4x-quad` safe inline slab spelling.
//! - M3 (`zero-handover-overlapping-scanner-pool`): persistent streaming worker pool + chunked
//!   safe SWAR magic discovery + bounded output-buffer recycling.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod pool;
pub mod stream_open;

use open_core::{CycleWalkMode, OpenConfig};

/// Registered Track B full-pipeline arms (matched controls + M1/M2 ablations + composed).
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    ("C1_v2b", OpenConfig::P1_V2B_W4),
    (
        "C2_co16_k8",
        OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K8),
    ),
    (
        "C2_co16_k12",
        OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12),
    ),
    (
        "M1_a32_k12_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_A32_K12_ORIG),
    ),
    (
        "M1_a64_k12_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_A64_K12_ORIG),
    ),
    (
        "M1_a128_k12_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_A128_K12_ORIG),
    ),
    (
        "M1_a64_k16_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_A64_K16_ORIG),
    ),
    (
        "M1_a128_k16_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_A128_K16_ORIG),
    ),
    (
        "M2_a16_k12_defer1",
        OpenConfig::with_cycle_walk(CycleWalkMode::M2_A16_K12_DEFER1),
    ),
    (
        "M2_a16_k12_dual2",
        OpenConfig::with_cycle_walk(CycleWalkMode::M2_A16_K12_DUAL2),
    ),
    (
        "M2_a16_k12_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::M2_A16_K12_QUAD4),
    ),
    (
        "V_a32_k12_dual2",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A32_K12_DUAL2),
    ),
    (
        "V_a64_k12_defer1",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_DEFER1),
    ),
    (
        "V_a64_k12_dual2",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_DUAL2),
    ),
    (
        "V_a64_k12_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_QUAD4),
    ),
    (
        "V_a64_k8_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K8_QUAD4),
    ),
    (
        "V_a64_k12_s8_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_S8_QUAD4),
    ),
    (
        "V_a128_k12_dual2",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K12_DUAL2),
    ),
    (
        "V_a128_k12_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K12_QUAD4),
    ),
    (
        "V_a64_k16_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K16_QUAD4),
    ),
    (
        "V_a128_k16_quad4",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K16_QUAD4),
    ),
    (
        "M1_adapt_k12_orig",
        OpenConfig::with_cycle_walk(CycleWalkMode::M1_ADAPT_K12_ORIG),
    ),
    (
        "M2_a16_k12_inllong",
        OpenConfig::with_cycle_walk(CycleWalkMode::M2_A16_K12_INLLONG),
    ),
    (
        "M2_a16_k12_dual2inl",
        OpenConfig::with_cycle_walk(CycleWalkMode::M2_A16_K12_DUAL2INL),
    ),
    (
        "V2_a32_k12_inllong",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A32_K12_INLLONG),
    ),
    (
        "V2_a64_k12_inllong",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_INLLONG),
    ),
    (
        "V2_adapt_k12_inllong",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_ADAPT_K12_INLLONG),
    ),
    (
        "V2_a32_k12_dual2inl",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A32_K12_DUAL2INL),
    ),
    (
        "V2_a64_k12_dual2inl",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_DUAL2INL),
    ),
    (
        "V2_adapt_k12_dual2inl",
        OpenConfig::with_cycle_walk(CycleWalkMode::COMP_ADAPT_K12_DUAL2INL),
    ),
];

/// Track A isolated Walk + RLE1 + CRC32 ablation arms.
pub const TRACK_A_ARMS: &[(&str, Option<CycleWalkMode>)] = &[
    ("A0_w4_stitch", None),
    ("C2_co16_k12", Some(CycleWalkMode::C2_CO16_K12)),
    ("M1_a32_k12_orig", Some(CycleWalkMode::M1_A32_K12_ORIG)),
    ("M1_a64_k12_orig", Some(CycleWalkMode::M1_A64_K12_ORIG)),
    ("M1_adapt_k12_orig", Some(CycleWalkMode::M1_ADAPT_K12_ORIG)),
    ("M1_a128_k12_orig", Some(CycleWalkMode::M1_A128_K12_ORIG)),
    ("M2_a16_k12_defer1", Some(CycleWalkMode::M2_A16_K12_DEFER1)),
    ("M2_a16_k12_dual2", Some(CycleWalkMode::M2_A16_K12_DUAL2)),
    ("M2_a16_k12_quad4", Some(CycleWalkMode::M2_A16_K12_QUAD4)),
    (
        "M2_a16_k12_inllong",
        Some(CycleWalkMode::M2_A16_K12_INLLONG),
    ),
    (
        "M2_a16_k12_dual2inl",
        Some(CycleWalkMode::M2_A16_K12_DUAL2INL),
    ),
    (
        "V2_a32_k12_inllong",
        Some(CycleWalkMode::COMP_A32_K12_INLLONG),
    ),
    (
        "V2_a64_k12_inllong",
        Some(CycleWalkMode::COMP_A64_K12_INLLONG),
    ),
    (
        "V2_adapt_k12_inllong",
        Some(CycleWalkMode::COMP_ADAPT_K12_INLLONG),
    ),
    (
        "V2_a32_k12_dual2inl",
        Some(CycleWalkMode::COMP_A32_K12_DUAL2INL),
    ),
    (
        "V2_a64_k12_dual2inl",
        Some(CycleWalkMode::COMP_A64_K12_DUAL2INL),
    ),
    (
        "V2_adapt_k12_dual2inl",
        Some(CycleWalkMode::COMP_ADAPT_K12_DUAL2INL),
    ),
];

pub fn find_arm(name: &str) -> Option<OpenConfig> {
    REGISTERED_ARMS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

pub fn build_chimeric_open_to_random() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(280_000);
    for i in 0..20_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(3);
        raw.push(if (i & 31) == 0 { 4 } else { 2 });
    }
    let mut st = 0x1234_5678_9abc_def0u64;
    for _ in 0..180_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let b = 0x40 + (((st >> 33) as u8) % 180);
        raw.push(b);
    }
    let bz2 = fused_scan_mtf::corpora::bzip2_compress(&raw, 9);
    (raw, bz2)
}

pub fn build_chimeric_open_to_text() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(600_000);
    for i in 0..25_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(if (i & 15) == 0 { 3 } else { 1 });
        raw.push(2);
    }
    let words: &[&[u8]] = &[
        b"alpha ",
        b"beta ",
        b"gamma ",
        b"delta ",
        b"epsilon ",
        b"zeta ",
        b"theta ",
        b"lambda ",
        b"sigma ",
        b"omega ",
        b"permute ",
        b"interval ",
        b"return ",
        b"stream ",
        b"vector ",
        b"decode ",
        b"window ",
        b"anchor ",
        b"symbol ",
        b"prefix ",
        b"suffix ",
        b"kernel ",
        b"bridge ",
        b"matrix ",
        b"memory ",
        b"scalar ",
        b"buffer ",
        b"header ",
        b"footer ",
    ];
    let mut st = 0xfeed_face_cafe_beefu64;
    while raw.len() < 580_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let w = words[((st >> 32) as usize) % words.len()];
        raw.extend_from_slice(w);
        if ((st >> 24) & 7) == 0 {
            let num = format!("{} ", (st >> 16) % 997);
            raw.extend_from_slice(num.as_bytes());
        }
    }
    let bz2 = fused_scan_mtf::corpora::bzip2_compress(&raw, 9);
    (raw, bz2)
}

#[cfg(test)]
mod tests {
    use super::{
        build_chimeric_open_to_random, build_chimeric_open_to_text, REGISTERED_ARMS, TRACK_A_ARMS,
    };
    use crate::open_core::{CycleWalkMode, Kernel, OpenConfig};
    use crate::pipeline::{
        decode_parallel_vec, decode_seq, decode_seq_sink, prepare_open_blocks, BlockEngine,
        MagicFinder,
    };
    use crate::pool::decode_overlapping_vec;
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, bzip2_compress,
        sha256_hex,
    };

    fn assert_all_arms_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: shipped decode mismatch");
        let want_hash = sha256_hex(raw);

        for &(arm_name, cfg) in REGISTERED_ARMS {
            let engine = BlockEngine::FusedStream(cfg);
            let (out_seq, st) = decode_seq(bz2, engine).expect(name);
            assert_eq!(sha256_hex(&out_seq), want_hash, "{name}: seq {arm_name}");
            if cfg.is_cycle_fused() {
                assert_eq!(
                    st.peak_heap.lanes_bytes, 0,
                    "{name}: {arm_name} should not allocate lanes arena"
                );
                if st.routes.blocks_col_initial == 0
                    && st.routes.blocks_col_early_bailout == 0
                    && st.routes.blocks_sparse_segmented == 0
                    && st.routes.blocks_chimeric_fallback == 0
                {
                    assert_eq!(
                        st.peak_heap.bwt_out_bytes, 0,
                        "{name}: {arm_name} should allocate 0 B bwt_out on Open-only stream"
                    );
                }
            }
            let mut sink_out = Vec::with_capacity(raw.len());
            decode_seq_sink(bz2, engine, |c| sink_out.extend_from_slice(c)).expect(name);
            assert_eq!(
                sha256_hex(&sink_out),
                want_hash,
                "{name}: seq_sink {arm_name}"
            );
        }

        for cfg in [
            OpenConfig::P1_V2B_W4,
            OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12),
            OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_QUAD4),
            OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K16_QUAD4),
        ] {
            let (out_ov, _) = decode_overlapping_vec(bz2, 2, cfg).expect(name);
            assert_eq!(
                sha256_hex(&out_ov),
                want_hash,
                "{name}: M3 overlap pool {}",
                cfg.label()
            );
            let (out_ov4, _) = decode_overlapping_vec(bz2, 4, cfg).expect(name);
            assert_eq!(
                sha256_hex(&out_ov4),
                want_hash,
                "{name}: M3 overlap pool 4T {}",
                cfg.label()
            );
            let engine = BlockEngine::FusedStream(cfg);
            let (out_bar, _) =
                decode_parallel_vec(bz2, 2, engine, MagicFinder::SafeF4).expect(name);
            assert_eq!(
                sha256_hex(&out_bar),
                want_hash,
                "{name}: barrier pool {}",
                cfg.label()
            );
        }
    }

    #[test]
    fn exact_parity_on_adversarial_and_chimeric_fixtures() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r1, &b1);

        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r2, &b2);

        let (r3, b3) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258", &r3, &b3);

        let (r4, b4) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk_run", &r4, &b4);

        let (r5, b5) = build_multistream_fixture();
        assert_all_arms_exact("multistream", &r5, &b5);

        let (r6, b6) = build_false_magic_stream();
        assert_all_arms_exact("false_magic", &r6, &b6);

        let r7 = vec![4u8; 250_000];
        let b7 = bzip2_compress(&r7, 9);
        assert_all_arms_exact("homogeneous_rle1_4", &r7, &b7);

        let mut r8 = Vec::with_capacity(400_000);
        for i in 0..80_000usize {
            let b = (i % 5) as u8;
            r8.extend_from_slice(&[b, b, b, b, b]);
        }
        let b8 = bzip2_compress(&r8, 9);
        assert_all_arms_exact("rle1_c_eq_count", &r8, &b8);
    }

    #[test]
    fn exact_parity_on_small_synthetic_corpora_and_track_a() {
        let corpora = build_corpora();
        let kernels = mibz2::Kernels::detect();
        let mut kernel = Kernel::default();
        let mut bwt_scratch = Vec::new();
        let mut out = Vec::new();
        for c in &corpora {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
            let blocks = prepare_open_blocks(&c.bz2).expect(c.name);
            for mut blk in blocks {
                for &(aname, cm) in TRACK_A_ARMS {
                    let crc = kernel
                        .run_prepared_ablation(&mut blk, cm, &mut bwt_scratch, &mut out, kernels)
                        .unwrap_or_else(|e| panic!("trackA {} {aname}: {e:?}", c.name));
                    assert_eq!(crc, blk.stored_crc, "trackA {} {aname} crc", c.name);
                }
            }
        }
    }

    #[test]
    fn exact_malformed_errorkind_parity() {
        let cases = build_malformed_cases();
        assert_eq!(cases.len(), 13, "expected 13 malformed parity vectors");
        for (name, bad) in &cases {
            let want = mibz2::decode(bad).unwrap_err().kind;
            for cfg in [
                OpenConfig::P1_V2B_W4,
                OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12),
                OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_QUAD4),
                OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K16_QUAD4),
            ] {
                let got_seq = decode_seq(bad, BlockEngine::FusedStream(cfg)).expect_err(name);
                assert_eq!(got_seq, want, "{name}: seq {}", cfg.label());
                let got_ov = decode_overlapping_vec(bad, 2, cfg).expect_err(name);
                assert_eq!(got_ov, want, "{name}: overlap pool {}", cfg.label());
            }
        }
    }
}
