#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--wide-overlaid-pipelined-open`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use open_core::{EndpointMode, OpenConfig, WalkMode};

/// Registered Stage 1 / Stage 2 factorial arms.
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    (
        "C1_L16_E0_W4",
        OpenConfig {
            limit: 16,
            slot8: false,
            endpoint: EndpointMode::PackedNarrow,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L16_E2_W4",
        OpenConfig {
            limit: 16,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L24_E2_W4",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L32_E2_W4",
        OpenConfig {
            limit: 32,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L16_E2_WP4",
        OpenConfig {
            limit: 16,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::WP4,
        },
    ),
    (
        "A_L24_E2_WP4",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::WP4,
        },
    ),
    (
        "A_L32_E2_WP4",
        OpenConfig {
            limit: 32,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::WP4,
        },
    ),
    (
        "A_L24_E2_W6",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W6,
        },
    ),
    (
        "A_L32_E2_W6",
        OpenConfig {
            limit: 32,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W6,
        },
    ),
    (
        "A_L24_E2_W8",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W8,
        },
    ),
    (
        "A_L32_E2_W8",
        OpenConfig {
            limit: 32,
            slot8: false,
            endpoint: EndpointMode::OverlaidSoa,
            walk: WalkMode::W8,
        },
    ),
    (
        "A_L16_E2a_W4",
        OpenConfig {
            limit: 16,
            slot8: false,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L24_E2a_W4",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L32_E2a_W4",
        OpenConfig {
            limit: 32,
            slot8: false,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W4,
        },
    ),
    (
        "A_L16_E2a_W8B",
        OpenConfig {
            limit: 16,
            slot8: false,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W8B,
        },
    ),
    (
        "A_L24_E2a_W8B",
        OpenConfig {
            limit: 24,
            slot8: false,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W8B,
        },
    ),
    (
        "V2b_L16_S8_E0_W4",
        OpenConfig {
            limit: 16,
            slot8: true,
            endpoint: EndpointMode::PackedNarrow,
            walk: WalkMode::W4,
        },
    ),
    (
        "V2b_L16_S8_E2a_W4",
        OpenConfig {
            limit: 16,
            slot8: true,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W4,
        },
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
    use super::{build_chimeric_open_to_random, build_chimeric_open_to_text, REGISTERED_ARMS};
    use crate::open_core::{EndpointMode, OpenConfig, WalkMode};
    use crate::pipeline::{
        decode_parallel_sink, decode_parallel_vec, decode_seq, decode_seq_sink, BlockEngine,
        MagicFinder,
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
            assert!(
                st.peak_heap.lanes_bytes <= 88 * 1024,
                "{name}: {arm_name} lanes arena {} exceeded 88 KiB",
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

        // Parallel verification on representative arms including V2b composed candidate.
        for cfg in [
            OpenConfig::C1_FUSED_L16_W4,
            OpenConfig {
                limit: 16,
                slot8: true,
                endpoint: EndpointMode::OverlaidAos6,
                walk: WalkMode::W4,
            },
            OpenConfig {
                limit: 32,
                slot8: false,
                endpoint: EndpointMode::OverlaidSoa,
                walk: WalkMode::WP4,
            },
            OpenConfig {
                limit: 32,
                slot8: false,
                endpoint: EndpointMode::OverlaidSoa,
                walk: WalkMode::W6,
            },
            OpenConfig {
                limit: 32,
                slot8: false,
                endpoint: EndpointMode::OverlaidSoa,
                walk: WalkMode::W8,
            },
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
    fn exactness_all_eight_corpora_all_eleven_arms() {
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
        let cfg = OpenConfig {
            limit: 16,
            slot8: true,
            endpoint: EndpointMode::OverlaidAos6,
            walk: WalkMode::W4,
        };
        let (out, st) =
            decode_parallel_vec(&b4, 2, BlockEngine::FusedStream(cfg), MagicFinder::SafeF4)
                .unwrap();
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
    fn malformed_errorkind_parity_all_thirteen_cases() {
        let cfgs = [
            OpenConfig::C1_FUSED_L16_W4,
            OpenConfig {
                limit: 16,
                slot8: true,
                endpoint: EndpointMode::OverlaidAos6,
                walk: WalkMode::W4,
            },
            OpenConfig {
                limit: 32,
                slot8: false,
                endpoint: EndpointMode::OverlaidSoa,
                walk: WalkMode::WP4,
            },
            OpenConfig {
                limit: 32,
                slot8: false,
                endpoint: EndpointMode::OverlaidSoa,
                walk: WalkMode::W8,
            },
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
