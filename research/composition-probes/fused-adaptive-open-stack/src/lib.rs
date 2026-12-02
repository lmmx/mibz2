//! Standalone paid decoder composition probe:
//! `decoder-composition--fused-adaptive-open-stack`.
//!
//! Safety boundary:
//! - `#![forbid(unsafe_code)]`: `open_core/{mod,endpoint,outq,lanes,decoupled_lanes}.rs`,
//!   `fast_seg.rs`, `stream_open.rs`, `pipeline.rs`.
//! - `#![deny(unsafe_op_in_unsafe_fn)]` with explicit `// SAFETY:` invariants and safe scalar
//!   differential parity: `direct_mtf.rs`, `huff_2l.rs`.

pub mod direct_mtf;
pub mod fast_seg;
pub mod huff_2l;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use huff_2l::TwoLaneGate;
use open_core::{DecoupledMode, EndpointMode, OpenConfig, WalkMode};
use pipeline::StackConfig;

const fn mk_cfg(
    limit: u32,
    walk: WalkMode,
    direct_mtf: bool,
    huff_2l: TwoLaneGate,
) -> StackConfig {
    StackConfig {
        open: OpenConfig {
            limit,
            slot8: true,
            endpoint: EndpointMode::OverlaidAos6,
            walk,
        },
        direct_mtf,
        huff_2l,
    }
}

/// All registered controls, ablations, and composed stack arms.
pub const REGISTERED_ARMS: &[(&str, StackConfig)] = &[
    // Primary SOTA control (`wide-overlaid-pipelined-open` V2b_L16_S8_E2a_W4)
    ("C1_v2b", mk_cfg(16, WalkMode::W4, false, TwoLaneGate::OFF)),
    // M1 ablation: Adaptive 2-lane chunk Huffman only
    (
        "M1_H2L_T8",
        mk_cfg(16, WalkMode::W4, false, TwoLaneGate::T8_UNIFORM),
    ),
    (
        "M1_H2L_T6",
        mk_cfg(16, WalkMode::W4, false, TwoLaneGate::T6_UNIFORM),
    ),
    // M2 ablation: Direct AVX2-MTF -> Slot4 OutQ16 only
    ("M2_DMTF", mk_cfg(16, WalkMode::W4, true, TwoLaneGate::OFF)),
    // M3 ablation: OverlaidAos6 + Decoupled K-lane walk sweep (K, B, u16_fb vs u32, LIMIT)
    (
        "M3_DW8_B64_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B64U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW8_B128_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW8_B128_U32_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U32),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW12_B64_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B64U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW12_B128_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW12_B128_U32_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U32),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW8_B128_L24",
        mk_cfg(
            24,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW12_B128_L24",
        mk_cfg(
            24,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "M3_DW12_B128_L32",
        mk_cfg(
            32,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            false,
            TwoLaneGate::OFF,
        ),
    ),
    // Composed M2 + M3 (1-lane Huffman)
    (
        "S_DMTF_DW8_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U16),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "S_DMTF_DW12_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "S_DMTF_DW12_L24",
        mk_cfg(
            24,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "S_DMTF_DW12_L32",
        mk_cfg(
            32,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    // Full end-to-end M1 + M2 + M3 composed stack
    (
        "S_FULL_T8_DW8_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U16),
            true,
            TwoLaneGate::T8_UNIFORM,
        ),
    ),
    (
        "S_FULL_T8_DW12_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::T8_UNIFORM,
        ),
    ),
    (
        "S_FULL_T8_DW12_L24",
        mk_cfg(
            24,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::T8_UNIFORM,
        ),
    ),
    (
        "S_FULL_T8_DW12_L32",
        mk_cfg(
            32,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U16),
            true,
            TwoLaneGate::T8_UNIFORM,
        ),
    ),
    // V2 composed raw-edge U32 decoupled walk + DirectMtf + diagnostic T12 2-lane
    (
        "M1_H2L_T12",
        mk_cfg(16, WalkMode::W4, false, TwoLaneGate::T12_ALL),
    ),
    (
        "S_DMTF_DW8_U32_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U32),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "S_DMTF_DW12_U32_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw12B128U32),
            true,
            TwoLaneGate::OFF,
        ),
    ),
    (
        "S_FULL_T12_DW8_U32_L16",
        mk_cfg(
            16,
            WalkMode::Decoupled(DecoupledMode::Dw8B128U32),
            true,
            TwoLaneGate::T12_ALL,
        ),
    ),
];

pub fn find_arm(name: &str) -> Option<StackConfig> {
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
        b"alpha ", b"beta ", b"gamma ", b"delta ", b"epsilon ", b"zeta ", b"theta ", b"lambda ",
        b"sigma ", b"omega ", b"permute ", b"interval ", b"return ", b"stream ", b"vector ",
        b"decode ", b"window ", b"anchor ", b"symbol ", b"prefix ", b"suffix ", b"kernel ",
        b"bridge ", b"matrix ", b"memory ", b"scalar ", b"buffer ", b"header ", b"footer ",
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
        build_chimeric_open_to_random, build_chimeric_open_to_text, find_arm, REGISTERED_ARMS,
    };
    use crate::pipeline::{
        decode_parallel, decode_parallel_sink, decode_seq, decode_seq_sink, BlockEngine,
        FusedWorker, MagicFinder,
    };
    use crate::stream_open::RouteStats;
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, bzip2_compress,
        sha256_hex,
    };

    fn assert_all_arms_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: shipped decode mismatch");
        let want_hash = sha256_hex(raw);

        for &(arm_name, scfg) in REGISTERED_ARMS {
            let engine = BlockEngine::Stack(scfg);
            let (out_seq, st) = decode_seq(bz2, engine)
                .unwrap_or_else(|e| panic!("{name} ({arm_name}): {e:?}"));
            assert_eq!(sha256_hex(&out_seq), want_hash, "{name}: seq {arm_name}");
            assert!(
                st.peak_heap.lanes_bytes <= 82 * 1024,
                "{name}: {arm_name} lanes arena {} exceeded 82 KiB",
                st.peak_heap.lanes_bytes
            );
            let mut sink_out = Vec::with_capacity(raw.len());
            decode_seq_sink(bz2, engine, |c| sink_out.extend_from_slice(c)).expect(name);
            assert_eq!(
                sha256_hex(&sink_out),
                want_hash,
                "{name}: seq_sink {arm_name}"
            );
        }

        for arm_name in [
            "C1_v2b",
            "M1_H2L_T8",
            "M2_DMTF",
            "M3_DW12_B128_L16",
            "S_DMTF_DW12_L16",
            "S_FULL_T8_DW12_L16",
            "S_FULL_T8_DW12_L32",
        ] {
            let scfg = find_arm(arm_name).unwrap();
            let engine = BlockEngine::Stack(scfg);
            let (out_par, _) = decode_parallel(bz2, 2, engine, MagicFinder::SafeF4).expect(name);
            assert_eq!(sha256_hex(&out_par), want_hash, "{name}: par2 {arm_name}");
            let mut par_sink = Vec::with_capacity(raw.len());
            decode_parallel_sink(bz2, 2, engine, MagicFinder::SafeF4, |c| {
                par_sink.extend_from_slice(c)
            })
            .expect(name);
            assert_eq!(
                sha256_hex(&par_sink),
                want_hash,
                "{name}: par2_sink {arm_name}"
            );
        }
    }

    #[test]
    fn exactness_all_eight_corpora_all_arms() {
        let corpora = build_corpora();
        for c in &corpora {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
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

        let scfg = find_arm("S_FULL_T8_DW12_L16").unwrap();
        let (out, st) =
            decode_parallel(&b4, 2, BlockEngine::Stack(scfg), MagicFinder::SafeF4).unwrap();
        assert_eq!(out, r4);
        assert!(st.false_magics_rejected >= 8);
    }

    #[test]
    fn adversarial_chimeric_blocks() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r1, &b1);
        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r2, &b2);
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
    fn direct_mtf_scalar_vs_avx2_differential_parity() {
        let corpora = build_corpora();
        let scfg = find_arm("S_DMTF_DW12_L16").unwrap();
        let mut fw_avx = FusedWorker::default();
        let mut fw_sca = FusedWorker::default();
        fw_sca.force_scalar_dm = true;
        let mut out_a = Vec::new();
        let mut out_s = Vec::new();
        let mut ra = RouteStats::default();
        let mut rs = RouteStats::default();
        for c in &corpora {
            let lvl = (c.bz2[3] - b'0') as u32;
            let ma = fw_avx
                .decode_block(&c.bz2, 32, lvl, scfg, &mut out_a, &mut ra)
                .unwrap();
            let ms = fw_sca
                .decode_block(&c.bz2, 32, lvl, scfg, &mut out_s, &mut rs)
                .unwrap();
            assert_eq!(ma.crc, ms.crc, "{}: crc mismatch", c.name);
            assert_eq!(ma.end_bit, ms.end_bit, "{}: end_bit mismatch", c.name);
            assert_eq!(out_a, out_s, "{}: byte mismatch", c.name);
        }
    }

    #[test]
    fn malformed_errorkind_parity_all_thirteen_cases() {
        let arm_names = [
            "C1_v2b",
            "M1_H2L_T8",
            "M2_DMTF",
            "M3_DW12_B128_L16",
            "S_DMTF_DW12_L16",
            "S_FULL_T8_DW12_L16",
            "S_FULL_T8_DW12_L32",
        ];
        for (label, bytes) in build_malformed_cases() {
            let want = mibz2::decode(&bytes).expect_err(label).kind;
            for arm_name in arm_names {
                let scfg = find_arm(arm_name).unwrap();
                let engine = BlockEngine::Stack(scfg);
                let got_seq = decode_seq(&bytes, engine).expect_err(label);
                assert_eq!(want, got_seq, "{label}: seq {arm_name}");
                let got_par =
                    decode_parallel(&bytes, 2, engine, MagicFinder::SafeF4).expect_err(label);
                assert_eq!(want, got_par, "{label}: par {arm_name}");
            }
        }
    }
}
