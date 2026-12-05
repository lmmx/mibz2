//! Paid decoder composition probe: `decoder-composition--direct-mtf-rolling-slab-open`.
//!
//! All library modules except the isolated, B5-documented AVX2 fast path in `src/direct_mtf.rs`
//! enforce `#![forbid(unsafe_code)]`.

pub mod direct_mtf;
pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use open_core::{CycleWalkMode, OpenConfig, RollingWalkMode};

/// Registered Track B full-pipeline arms (controls + isolated & composed treatments).
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    // Controls
    ("P1_v2b_w4", OpenConfig::P1_V2B_W4),
    (
        "C1_co16_k8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8, false, false),
    ),
    (
        "C1_co16_k12",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S8, false, false),
    ),
    // M1 only: Zero-Copy Pooled Dense-Anchor Batch-All (still V2MaximalSink)
    (
        "T1_zcp_s32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS32K8, false, false),
    ),
    (
        "T1_zcp_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, false, false),
    ),
    (
        "T1_zcp_s64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K12, false, false),
    ),
    // M1 + M2: Zero-Copy Pooled Dense-Anchor Online Cycle-Front Rolling Drain (still V2MaximalSink)
    (
        "T2_rd_s32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS32K8, false, false),
    ),
    (
        "T2_rd_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, false, false),
    ),
    (
        "T2_rd_s64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K12, false, false),
    ),
    // M3 only: Direct AVX2-MTF -> Slot4 + ColumnDirect text rescue over C1_co16
    (
        "T3_dmtf_co16_k8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8, true, true),
    ),
    (
        "T3_dmtf_co16_k12",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S8, true, true),
    ),
    // M1 + M3 composed: Direct AVX2-MTF -> Slot4 + OverlaidAos6 + ZCP-CO + ColumnDirect
    (
        "T4_full_zcp_s32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS32K8, true, true),
    ),
    (
        "T4_full_zcp_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, true, true),
    ),
    (
        "T4_full_zcp_s64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K12, true, true),
    ),
    // M1 + M2 + M3 composed (V1 direct pool chase): preserved for honest V1 -> V2 causal ledger
    (
        "T5_full_rd_s32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS32K8, true, true),
    ),
    (
        "T5_full_rd_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, true, true),
    ),
    (
        "T5_full_rd_s64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K12, true, true),
    ),
    // V2 Rescue: 1-base register-resident chase_batch_reg + dense S=32/64 + O(1) anchor_idx + 204-insn speller
    (
        "V2_cod32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K8, false, false),
    ),
    (
        "V2_cod64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K8, false, false),
    ),
    (
        "V2_cod32_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K12, false, false),
    ),
    (
        "V2_cod64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K12, false, false),
    ),
    (
        "V2_rdd64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K8, false, false),
    ),
    (
        "V2_rdd64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K12, false, false),
    ),
    // V2 Full Composed Stack (Direct AVX2-MTF->Slot4 + OverlaidAos6 + V2 Dense/Rolling CO-L1RC + ColumnDirect)
    (
        "V2_full_cod32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K8, true, true),
    ),
    (
        "V2_full_cod64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K8, true, true),
    ),
    (
        "V2_full_cod32_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K12, true, true),
    ),
    (
        "V2_full_cod64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K12, true, true),
    ),
    (
        "V2_full_rdd32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS32K8, true, true),
    ),
    (
        "V2_full_rdd64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K8, true, true),
    ),
    (
        "V2_full_rdd64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K12, true, true),
    ),
];

/// Track A isolated Walk + RLE1 + CRC32 ablation arms.
pub const TRACK_A_ARMS: &[(&str, OpenConfig)] = &[
    ("A0_w4_stitch", OpenConfig::P1_V2B_W4),
    (
        "A1_co16_k8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8, false, false),
    ),
    (
        "A1_co16_k12",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S8, false, false),
    ),
    (
        "A2_zcp_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, false, false),
    ),
    (
        "A3_rd_s64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, false, false),
    ),
    (
        "A4_cod32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K8, false, false),
    ),
    (
        "A4_cod64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K8, false, false),
    ),
    (
        "A4_cod32_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS32K12, false, false),
    ),
    (
        "A4_cod64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::CoDenseS64K12, false, false),
    ),
    (
        "A5_rdd32_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS32K8, false, false),
    ),
    (
        "A5_rdd64_k8",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K8, false, false),
    ),
    (
        "A5_rdd64_k12",
        OpenConfig::with_rolling_walk(RollingWalkMode::RdDenseS64K12, false, false),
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
    use crate::open_core::rolling_tape::anchor_idx;
    use crate::open_core::{Kernel, OpenConfig, RollingWalkMode};
    use crate::pipeline::{
        decode_parallel_vec, decode_pipelined_chunked_vec, decode_seq, decode_seq_scalar,
        prepare_open_blocks, BlockEngine, MagicFinder, DEFAULT_CHUNK0_BYTES, DEFAULT_CHUNK_BYTES,
    };
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, bzip2_compress,
        sha256_hex,
    };

    fn assert_all_arms_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: shipped decode mismatch");
        let want_hash = sha256_hex(raw);

        for &(arm, cfg) in REGISTERED_ARMS {
            let eng = BlockEngine::FusedStream(cfg);
            let (out_seq, _) = decode_seq(bz2, eng).unwrap_or_else(|e| {
                panic!("{name}/{arm} seq failed: {e:?}");
            });
            assert_eq!(
                sha256_hex(&out_seq),
                want_hash,
                "{name}/{arm} seq hash mismatch"
            );

            // Differential AVX2 vs pure-safe scalar twin for every direct_mtf arm!
            if cfg.direct_mtf {
                let (out_sc, _) = decode_seq_scalar(bz2, eng).unwrap_or_else(|e| {
                    panic!("{name}/{arm} scalar twin failed: {e:?}");
                });
                assert_eq!(
                    sha256_hex(&out_sc),
                    want_hash,
                    "{name}/{arm} scalar twin mismatch"
                );
            }
        }

        // Verify M4 overlapped chunked SafeF4 pool across normal and adversarial 64 KiB seams
        for &(arm, cfg) in &[
            (
                "T4_full_zcp_s64_k8",
                OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, true, true),
            ),
            (
                "T5_full_rd_s64_k8",
                OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, true, true),
            ),
        ] {
            let eng = BlockEngine::FusedStream(cfg);
            for t in [1usize, 2usize] {
                let (out_par, _) = decode_parallel_vec(bz2, t, eng, MagicFinder::SafeF4)
                    .unwrap_or_else(|e| panic!("{name}/{arm} par t={t}: {e:?}"));
                assert_eq!(sha256_hex(&out_par), want_hash, "{name}/{arm} par t={t}");

                let (out_pipe, _) = decode_pipelined_chunked_vec(
                    bz2,
                    t,
                    eng,
                    MagicFinder::SafeF4,
                    DEFAULT_CHUNK0_BYTES,
                    DEFAULT_CHUNK_BYTES,
                )
                .unwrap_or_else(|e| panic!("{name}/{arm} pipe t={t}: {e:?}"));
                assert_eq!(sha256_hex(&out_pipe), want_hash, "{name}/{arm} pipe t={t}");

                // Adversarial small chunk seams (4 KiB / 8 KiB) to exercise seam overlap thoroughly.
                let (out_seam, _) =
                    decode_pipelined_chunked_vec(bz2, t, eng, MagicFinder::SafeF4, 4096, 8192)
                        .unwrap_or_else(|e| panic!("{name}/{arm} seam t={t}: {e:?}"));
                assert_eq!(sha256_hex(&out_seam), want_hash, "{name}/{arm} seam t={t}");
            }
        }
    }

    #[test]
    fn anchor_idx_exact_exhaustive() {
        for m in (64usize..=1024).step_by(7) {
            for &mark in &[0u32, 1, (m / 3) as u32, (m / 2) as u32, (m - 1) as u32] {
                for k in 0..32usize {
                    let a = ((mark as u64 + (k as u64 * m as u64) / 32) % m as u64) as u32;
                    assert_eq!(anchor_idx::<32>(a, mark, m), k, "S=32 m={m} mark={mark}");
                }
                for k in 0..64usize {
                    let a = ((mark as u64 + (k as u64 * m as u64) / 64) % m as u64) as u32;
                    assert_eq!(anchor_idx::<64>(a, mark, m), k, "S=64 m={m} mark={mark}");
                }
            }
        }
    }

    #[test]
    fn exact_corpora_and_differential_scalar_vs_avx2() {
        let corpora = build_corpora();
        for c in &corpora {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
        }
    }

    #[test]
    fn exact_adversarial_chimeric_alpha258_multistream_false_magic() {
        let (r1, b1) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258", &r1, &b1);

        let (r2, b2) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk_run", &r2, &b2);

        let (r3, b3) = build_multistream_fixture();
        assert_all_arms_exact("multistream_4x", &r3, &b3);

        let (r4, b4) = build_false_magic_stream();
        assert_all_arms_exact("false_magic_8x", &r4, &b4);

        let (r5, b5) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r5, &b5);

        let (r6, b6) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r6, &b6);
    }

    #[test]
    fn exact_homogeneous_rle1_and_periodic_stress() {
        // Adversarial RLE1 where every 4-byte run has count byte equal to repeated byte (`c == count`).
        let mut raw = Vec::with_capacity(200_000);
        for _ in 0..40_000 {
            raw.extend_from_slice(&[5u8; 5]);
        }
        let bz2 = bzip2_compress(&raw, 9);
        assert_all_arms_exact("homogeneous_rle1_c5", &raw, &bz2);

        // Periodic repeating pattern (multi-cycle BWT test for rolling drain fallback).
        let pat = b"ABCDE12345abcde!";
        let mut per = Vec::with_capacity(320_000);
        while per.len() < 320_000 {
            per.extend_from_slice(pat);
        }
        let bz2_per = bzip2_compress(&per, 9);
        assert_all_arms_exact("periodic_16b", &per, &bz2_per);
    }

    #[test]
    fn exact_malformed_errorkind_parity() {
        let cases = build_malformed_cases();
        assert!(cases.len() >= 13);
        let test_cfgs = [
            OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, true, true),
            OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, true, true),
            OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K12, true, true),
        ];
        for (name, bad) in &cases {
            let want = mibz2::decode(bad).unwrap_err().kind;
            for cfg in test_cfgs {
                let eng = BlockEngine::FusedStream(cfg);
                let got_seq = decode_seq(bad, eng).unwrap_err();
                assert_eq!(got_seq, want, "malformed {name} seq mismatch");

                let got_sc = decode_seq_scalar(bad, eng).unwrap_err();
                assert_eq!(got_sc, want, "malformed {name} scalar mismatch");

                let got_pipe =
                    decode_pipelined_chunked_vec(bad, 2, eng, MagicFinder::SafeF4, 4096, 8192)
                        .unwrap_err();
                assert_eq!(got_pipe, want, "malformed {name} pipe t=2 mismatch");
            }
        }
    }

    #[test]
    fn seeded_fuzz_b5_avx2_vs_scalar_differential() {
        // Seeded pseudo-random streams covering diverse run lengths, chunk boundaries,
        // alphabet sizes (1..256), and level 1..9 block bounds.
        let mut st = 0x9e37_79b9_7f4a_7c15u64;
        let mut next_u64 = || {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            st
        };
        let cfg_zcp = OpenConfig::with_rolling_walk(RollingWalkMode::ZcpS64K8, true, true);
        let cfg_rd = OpenConfig::with_rolling_walk(RollingWalkMode::RdS64K8, true, true);

        for case in 0..24usize {
            let alpha = match case % 6 {
                0 => 1,
                1 => 2,
                2 => 4,
                3 => 16,
                4 => 64,
                _ => 256,
            };
            let len = 500 + ((next_u64() as usize) % 60_000);
            let mut raw = Vec::with_capacity(len);
            while raw.len() < len {
                let sym = (next_u64() % alpha as u64) as u8;
                let run = match next_u64() % 10 {
                    0..=5 => 1,
                    6..=7 => 2 + (next_u64() % 16) as usize,
                    8 => 17 + (next_u64() % 40) as usize,
                    _ => 128 + (next_u64() % 200) as usize,
                };
                let take = run.min(len - raw.len());
                raw.resize(raw.len() + take, sym);
            }
            let level = (1 + (case % 9)) as u8;
            let bz2 = bzip2_compress(&raw, level);
            let want = mibz2::decode(&bz2).expect("ship");
            assert_eq!(want, raw);
            for cfg in [cfg_zcp, cfg_rd] {
                let eng = BlockEngine::FusedStream(cfg);
                let (avx, _) = decode_seq(&bz2, eng).expect("avx2");
                let (sc, _) = decode_seq_scalar(&bz2, eng).expect("scalar");
                assert_eq!(avx, raw, "fuzz case {case} avx2 mismatch");
                assert_eq!(sc, raw, "fuzz case {case} scalar mismatch");
            }
        }
    }

    #[test]
    fn track_a_all_walk_arms_exact() {
        let corpora = build_corpora();
        let kernels = mibz2::Kernels::detect();
        for c in corpora.iter().filter(|c| {
            matches!(
                c.name,
                "keyed_r08" | "keyed_r13" | "open_low_rn" | "open_mid_rn"
            )
        }) {
            let blocks = prepare_open_blocks(&c.bz2).expect("prepare");
            assert!(!blocks.is_empty(), "{} has no Open blocks", c.name);
            let mut k = Kernel::default();
            let mut bwt_scratch = Vec::new();
            let mut out = Vec::new();
            for &(arm, cfg) in TRACK_A_ARMS {
                for blk in &blocks {
                    let mut b = blk.clone();
                    let crc = k
                        .run_prepared_ablation(&mut b, cfg, &mut bwt_scratch, &mut out, kernels)
                        .unwrap_or_else(|e| panic!("{}/{arm} failed: {e:?}", c.name));
                    assert_eq!(crc, blk.stored_crc, "{}/{arm} CRC mismatch", c.name);
                }
            }
        }
    }
}
