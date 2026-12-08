#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--cycle-ordered-slab-simd-open`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use open_core::{CycleWalkMode, OpenConfig};

/// Registered Track B full-pipeline arms (controls + cycle-ordered slab-SIMD candidates).
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    ("C1_L16_E0_W4", OpenConfig::C1_FUSED_L16_W4),
    ("P1_v2b_w4", OpenConfig::P1_V2B_W4),
    (
        "A1_d8_stitch",
        OpenConfig::with_cycle_walk(CycleWalkMode::D8Stitch),
    ),
    (
        "P2_co4_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK4S8),
    ),
    (
        "P2_co8_s4",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S4),
    ),
    (
        "P2_co8_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8),
    ),
    (
        "P2_co8_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S16),
    ),
    (
        "P2_co12_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S8),
    ),
    (
        "P2_co12_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16),
    ),
];

/// Track A isolated Walk + RLE1 + CRC32 ablation arms.
pub const TRACK_A_ARMS: &[(&str, Option<CycleWalkMode>)] = &[
    ("A0_w4_stitch", None),
    ("A1_d8_stitch", Some(CycleWalkMode::D8Stitch)),
    ("A2_co_k4_s8", Some(CycleWalkMode::CoK4S8)),
    ("A3_co_k8_s4", Some(CycleWalkMode::CoK8S4)),
    ("A3_co_k8_s8", Some(CycleWalkMode::CoK8S8)),
    ("A3_co_k8_s16", Some(CycleWalkMode::CoK8S16)),
    ("A4_co_k12_s8", Some(CycleWalkMode::CoK12S8)),
    ("A4_co_k12_s16", Some(CycleWalkMode::CoK12S16)),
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
        decode_parallel_sink, decode_parallel_vec, decode_seq, decode_seq_sink,
        prepare_open_blocks, BlockEngine, MagicFinder,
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
            OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8),
            OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16),
        ] {
            let engine = BlockEngine::FusedStream(cfg);
            for finder in [MagicFinder::Avx2, MagicFinder::SafeF4] {
                let (out_par, _) = decode_parallel_vec(bz2, 2, engine, finder).expect(name);
                assert_eq!(
                    sha256_hex(&out_par),
                    want_hash,
                    "{name}: par_vec {} {finder:?}",
                    cfg.label()
                );
                let mut par_sink = Vec::with_capacity(raw.len());
                decode_parallel_sink(bz2, 2, engine, finder, |c| par_sink.extend_from_slice(c))
                    .expect(name);
                assert_eq!(
                    sha256_hex(&par_sink),
                    want_hash,
                    "{name}: par_sink {} {finder:?}",
                    cfg.label()
                );
            }
        }
    }

    #[test]
    fn exactness_all_eight_corpora_all_arms_and_track_a() {
        let corpora = build_corpora();
        let kernels = mibz2::Kernels::detect();
        for c in &corpora {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
            let mut blocks = prepare_open_blocks(&c.bz2).expect(c.name);
            let mut k = Kernel::default();
            let mut bwt = Vec::new();
            let mut out = Vec::new();
            for blk in &mut blocks {
                let mut baseline = Vec::new();
                let mut blk_copy = blk.clone();
                let crc0 = k
                    .run_prepared_ablation(&mut blk_copy, None, &mut bwt, &mut baseline, kernels)
                    .expect("A0");
                assert_eq!(crc0, blk.stored_crc, "{}: A0 crc", c.name);
                for &(arm_name, cm) in &TRACK_A_ARMS[1..] {
                    let mut b2 = blk.clone();
                    let crc_got = k
                        .run_prepared_ablation(&mut b2, cm, &mut bwt, &mut out, kernels)
                        .expect(arm_name);
                    assert_eq!(crc_got, blk.stored_crc, "{}: {arm_name} crc", c.name);
                    assert_eq!(out, baseline, "{}: {arm_name} bytes", c.name);
                }
            }
        }
    }

    #[test]
    fn adversarial_alpha258_cross_chunk_multistream_false_magic() {
        let (r1, b1) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258", &r1, &b1);

        let (r2, b2) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk", &r2, &b2);

        let (r3, b3) = build_multistream_fixture();
        assert_all_arms_exact("multistream_4x", &r3, &b3);

        let (r4, b4) = build_false_magic_stream();
        assert_all_arms_exact("false_magic_8x", &r4, &b4);
        let cfg = OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8);
        let (out, st) =
            decode_parallel_vec(&b4, 2, BlockEngine::FusedStream(cfg), MagicFinder::SafeF4)
                .unwrap();
        assert_eq!(out, r4);
        assert!(st.false_magics_rejected >= 8);
    }

    #[test]
    fn adversarial_chimeric_and_long_word_multi_slab() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r1, &b1);
        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r2, &b2);

        // Long periodic/constant-run blocks stressing multi-slab LONG words and c==count runs.
        let mut long_ff = vec![0xFFu8; 65_536];
        long_ff[1234] = 0x11;
        long_ff[40_000] = 0x22;
        let bz_ff = bzip2_compress(&long_ff, 9);
        assert_all_arms_exact("long_ff_adversarial", &long_ff, &bz_ff);
    }

    #[test]
    fn boundary_block_sizes_and_periodic_cycles() {
        for &sz in &[1usize, 2, 17, 255, 256, 513, 1000, 32767, 32768, 32769] {
            let periodic = vec![b'A'; sz];
            let bz_p = bzip2_compress(&periodic, 1);
            assert_all_arms_exact(&format!("periodic_{sz}"), &periodic, &bz_p);

            let mut mixed = Vec::with_capacity(sz);
            for i in 0..sz {
                mixed.push(b'a' + ((i * 7 + (i >> 4)) % 26) as u8);
            }
            let bz_m = bzip2_compress(&mixed, 9);
            assert_all_arms_exact(&format!("mixed_{sz}"), &mixed, &bz_m);
        }
    }

    #[test]
    fn malformed_errorkind_parity_all_thirteen_cases() {
        let cfgs = [
            OpenConfig::P1_V2B_W4,
            OpenConfig::with_cycle_walk(CycleWalkMode::D8Stitch),
            OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S4),
            OpenConfig::with_cycle_walk(CycleWalkMode::CoK8S8),
            OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16),
        ];
        for (label, bytes) in build_malformed_cases() {
            let want = mibz2::decode(&bytes).expect_err(label).kind;
            for cfg in cfgs {
                let engine = BlockEngine::FusedStream(cfg);
                let got_seq = decode_seq(&bytes, engine).expect_err(label);
                assert_eq!(want, got_seq, "{label}: seq {}", cfg.label());
                let got_par =
                    decode_parallel_vec(&bytes, 2, engine, MagicFinder::SafeF4).expect_err(label);
                assert_eq!(want, got_par, "{label}: par {}", cfg.label());
            }
        }
    }
}
