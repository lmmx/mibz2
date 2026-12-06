#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--packed-word-direct-slab-open`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use open_core::{CycleWalkMode, OpenConfig};

/// Registered Track B full-pipeline arms (controls + ablations + full compositions).
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    ("C1_v2b_w4", OpenConfig::C1_V2B_W4),
    (
        "C2_co12_s16_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16Slab8, false),
    ),
    (
        "A1_co12_s32_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S32Slab8, false),
    ),
    (
        "A1b_co12_s64_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S64Slab8, false),
    ),
    (
        "A2_pw16_b4_slab",
        OpenConfig::with_cycle_walk(CycleWalkMode::Pw16K12S16Slab8, false),
    ),
    (
        "A3_direct_out_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::DirectOutK12S16W8, false),
    ),
    (
        "P1_full_k8_s32_w8",
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK8S32W8, true),
    ),
    (
        "P2_full_k12_s32_w8",
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W8, true),
    ),
    (
        "P3_full_k12_s32_w16",
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, true),
    ),
    (
        "P4_full_k12_s64_w16",
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S64W16, true),
    ),
];

/// Track A isolated Walk + RLE1 + CRC32 ablation arms.
pub const TRACK_A_ARMS: &[(&str, Option<CycleWalkMode>)] = &[
    ("C1_v2b_w4", None),
    ("C2_co12_s16_s8", Some(CycleWalkMode::CoK12S16Slab8)),
    ("A1_co12_s32_s8", Some(CycleWalkMode::CoK12S32Slab8)),
    ("A1b_co12_s64_s8", Some(CycleWalkMode::CoK12S64Slab8)),
    ("A2_pw16_b4_slab", Some(CycleWalkMode::Pw16K12S16Slab8)),
    ("A3_direct_out_s16", Some(CycleWalkMode::DirectOutK12S16W8)),
    ("P1_full_k8_s32_w8", Some(CycleWalkMode::FullK8S32W8)),
    ("P2_full_k12_s32_w8", Some(CycleWalkMode::FullK12S32W8)),
    ("P3_full_k12_s32_w16", Some(CycleWalkMode::FullK12S32W16)),
    ("P4_full_k12_s64_w16", Some(CycleWalkMode::FullK12S64W16)),
];

pub fn find_arm(name: &str) -> Option<OpenConfig> {
    REGISTERED_ARMS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

/// Deterministic sparse Open-routed corpus with dense RLE1 quads in every 8–16 KiB window,
/// designed to stress `DirectOutSlab`'s quad-containing slow path.
pub fn build_rle_dense_open_corpus(target_bytes: usize) -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(target_bytes + 512);
    let mut st = 0x9e37_79b9_7f4a_7c15u64;
    let mut id = 100_000u32;
    while raw.len() < target_bytes {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let q = id;
        id = id.wrapping_add(1);
        let run_len = 4 + ((st >> 58) as usize % 9); // 4..=12 repeated bytes -> guaranteed RLE1 quad
        let ch = match (st >> 50) & 3 {
            0 => b'0',
            1 => b' ',
            2 => b'A',
            _ => b'=',
        };
        let header = format!(r#"{{"id":"Q{q}","v":""#);
        raw.extend_from_slice(header.as_bytes());
        for _ in 0..run_len {
            raw.push(ch);
        }
        raw.extend_from_slice(b"\",\"ok\":true}\n");
    }
    raw.truncate(target_bytes);
    let bz2 = fused_scan_mtf::corpora::bzip2_compress(&raw, 9);
    (raw, bz2)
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
        build_chimeric_open_to_random, build_chimeric_open_to_text, build_rle_dense_open_corpus,
        REGISTERED_ARMS, TRACK_A_ARMS,
    };
    use crate::open_core::cycle_tape::{
        find_first_quad, find_stateless_cut, flush_direct_out_window, CycleTelemetry, RleState,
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

        for &(arm, cfg) in REGISTERED_ARMS {
            let (out_seq, _) = decode_seq(bz2, BlockEngine::FusedStream(cfg))
                .unwrap_or_else(|e| panic!("{name}/{arm} seq err: {e:?}"));
            assert_eq!(
                sha256_hex(&out_seq),
                want_hash,
                "{name}/{arm} seq hash mismatch"
            );
            let mut sink_buf = Vec::new();
            decode_seq_sink(bz2, BlockEngine::FusedStream(cfg), |c| {
                sink_buf.extend_from_slice(c)
            })
            .unwrap_or_else(|e| panic!("{name}/{arm} seq_sink err: {e:?}"));
            assert_eq!(
                sha256_hex(&sink_buf),
                want_hash,
                "{name}/{arm} seq_sink hash mismatch"
            );
        }
        for &(arm, cfg) in &[
            (
                "C2_co12_s16_s8",
                OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16Slab8, false),
            ),
            (
                "P2_full_k12_s32_w8",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W8, true),
            ),
            (
                "P3_full_k12_s32_w16",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, true),
            ),
        ] {
            let (out_p, _) =
                decode_parallel_vec(bz2, 2, BlockEngine::FusedStream(cfg), MagicFinder::SafeF4)
                    .unwrap_or_else(|e| panic!("{name}/{arm} t2 err: {e:?}"));
            assert_eq!(
                sha256_hex(&out_p),
                want_hash,
                "{name}/{arm} t2 hash mismatch"
            );
            let mut ps = Vec::new();
            decode_parallel_sink(
                bz2,
                2,
                BlockEngine::FusedStream(cfg),
                MagicFinder::SafeF4,
                |c| ps.extend_from_slice(c),
            )
            .unwrap_or_else(|e| panic!("{name}/{arm} t2 sink err: {e:?}"));
            assert_eq!(
                sha256_hex(&ps),
                want_hash,
                "{name}/{arm} t2 sink hash mismatch"
            );
        }
    }

    #[test]
    fn direct_out_window_exhaustive_rle1_boundaries_and_straddles() {
        let kernels = mibz2::Kernels::detect();
        // Exhaustive binary/ternary small streams + adversarial c == count + RunUnfinished + huge expansion.
        let mut cases: Vec<Vec<u8>> = Vec::new();
        // All binary streams n=1..=8
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let v: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                cases.push(v);
            }
        }
        // All ternary streams n=1..=5
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut x in 0..total {
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push((x % 3) as u8);
                    x /= 3;
                }
                cases.push(v);
            }
        }
        // Adversarial RLE1 boundary cases: quad at 0, quad at window boundary, c == count, count == 0/1/255
        cases.push(vec![0u8; 4]); // RunUnfinished
        cases.push(vec![0u8; 5]); // c == count == 0
        cases.push(vec![1u8; 5]); // c == count == 1
        cases.push(vec![b'A', b'A', b'A', b'A', 255, b'B']); // max expansion
        cases.push(vec![b'A', b'A', b'A', b'A', 0, b'A', b'A', b'A', b'A', 0]);
        cases.push(vec![b'X'; 400]); // all identical across multiple cuts (triggers stateful)
        cases.push(vec![7u8; 1029]); // 257*4 + 1 with c == count == 7
                                     // Window straddles around 64 B and 128 B
        for quad_pos in 58..=68usize {
            let mut v = Vec::with_capacity(200);
            for i in 0..200usize {
                v.push(b'a' + ((i * 7 + 3) % 23) as u8);
            }
            v[quad_pos] = b'Z';
            v[quad_pos + 1] = b'Z';
            v[quad_pos + 2] = b'Z';
            v[quad_pos + 3] = b'Z';
            v[quad_pos + 4] = 17;
            cases.push(v);
        }

        for raw in &cases {
            // Verify find_first_quad agrees with scalar definition
            let expected_q = (0..raw.len().saturating_sub(3)).find(|&i| {
                raw[i] == raw[i + 1] && raw[i + 1] == raw[i + 2] && raw[i + 2] == raw[i + 3]
            });
            assert_eq!(find_first_quad(raw), expected_q, "find_first_quad mismatch");

            let mut ref_out = Vec::new();
            let ref_res = mibz2::rle::unrle(raw, &mut ref_out, kernels);

            // Feed through DirectOutSlab at tiny window size 64 bytes (stressing every cut/straddle!)
            for &wsz in &[32usize, 64usize] {
                let mut out = vec![0xAAu8; wsz + 64]; // dirty pre-filled buffer!
                let mut win_start = 0usize;
                let mut fill = 0usize;
                let mut committed = 0usize;
                let mut state = RleState::clean();
                let mut crc = !0u32;
                let mut rle_tmp = Vec::new();
                let mut tel = CycleTelemetry::default();
                let mut err = None;
                let mut i = 0usize;
                while i < raw.len() {
                    let take = (raw.len() - i).min(wsz - fill);
                    out[win_start + fill..win_start + fill + take]
                        .copy_from_slice(&raw[i..i + take]);
                    fill += take;
                    i += take;
                    if fill >= wsz && i < raw.len() {
                        let r = if wsz == 32 {
                            flush_direct_out_window::<32>(
                                &mut out,
                                &mut win_start,
                                &mut fill,
                                &mut committed,
                                &mut state,
                                &mut crc,
                                &mut rle_tmp,
                                &mut tel,
                                kernels,
                                false,
                            )
                        } else {
                            flush_direct_out_window::<64>(
                                &mut out,
                                &mut win_start,
                                &mut fill,
                                &mut committed,
                                &mut state,
                                &mut crc,
                                &mut rle_tmp,
                                &mut tel,
                                kernels,
                                false,
                            )
                        };
                        if let Err(e) = r {
                            err = Some(e);
                            break;
                        }
                    }
                }
                if err.is_none() {
                    let r = if wsz == 32 {
                        flush_direct_out_window::<32>(
                            &mut out,
                            &mut win_start,
                            &mut fill,
                            &mut committed,
                            &mut state,
                            &mut crc,
                            &mut rle_tmp,
                            &mut tel,
                            kernels,
                            true,
                        )
                    } else {
                        flush_direct_out_window::<64>(
                            &mut out,
                            &mut win_start,
                            &mut fill,
                            &mut committed,
                            &mut state,
                            &mut crc,
                            &mut rle_tmp,
                            &mut tel,
                            kernels,
                            true,
                        )
                    };
                    if let Err(e) = r {
                        err = Some(e);
                    }
                }
                match (&ref_res, err) {
                    (Ok(()), None) => {
                        assert_eq!(committed, raw.len(), "committed mismatch");
                        assert_eq!(
                            out,
                            ref_out,
                            "DirectOutSlab bytes mismatch on len={}",
                            raw.len()
                        );
                        assert_eq!(
                            !crc,
                            mibz2::crc::crc32(&ref_out, kernels),
                            "DirectOutSlab CRC mismatch"
                        );
                    }
                    (Err(e1), Some(e2)) => {
                        assert_eq!(std::mem::discriminant(e1), std::mem::discriminant(&e2));
                    }
                    (r, e) => panic!("DirectOutSlab result mismatch: ref={r:?} got={e:?}"),
                }
            }
        }
        // Check find_stateless_cut basic property
        assert_eq!(find_stateless_cut(b"aaaa"), None);
        assert_eq!(find_stateless_cut(b"abc"), Some(2));
    }

    #[test]
    fn exhaustive_small_bwt_and_len16_spill_exact() {
        // Test all small binary/ternary BWT blocks compressed by bzip2 plus crafted len==16 word block
        for n in [1usize, 2, 3, 4, 7, 16, 17, 31, 64, 255, 256, 257, 512, 1024] {
            let mut raw = Vec::with_capacity(n);
            for i in 0..n {
                raw.push(b'A' + ((i * 5 + (i / 17)) % 3) as u8);
            }
            let bz2 = bzip2_compress(&raw, 1);
            assert_all_arms_exact(&format!("small_n{n}"), &raw, &bz2);
        }
        // Crafted periodic block with exact 16-byte repeating phrases (forces len==16 words!)
        let mut raw16 = Vec::with_capacity(200_000);
        for i in 0..12_000usize {
            raw16.extend_from_slice(b"0123456789ABCDEF");
            raw16.push(b'a' + (i % 7) as u8);
        }
        let bz2_16 = bzip2_compress(&raw16, 9);
        assert_all_arms_exact("len16_spill", &raw16, &bz2_16);
    }

    #[test]
    fn rle_dense_open_guard_exact() {
        let (raw, bz2) = build_rle_dense_open_corpus(600_000);
        assert_all_arms_exact("rle_dense_open", &raw, &bz2);
        // Verify P2_full uses 0 B lens/bwt_out and A3_direct_out_s16 exercises quad-hit path
        let (_, stats_p2) = decode_seq(
            &bz2,
            BlockEngine::FusedStream(OpenConfig::with_cycle_walk(
                CycleWalkMode::FullK12S32W8,
                true,
            )),
        )
        .unwrap();
        assert_eq!(
            stats_p2.peak_heap.lens_bytes, 0,
            "PackedWord16 must use 0 B lens"
        );
        assert_eq!(
            stats_p2.peak_heap.bwt_out_bytes, 0,
            "CO-L1RC must use 0 B bwt_out"
        );
        let (_, stats_a3) = decode_seq(
            &bz2,
            BlockEngine::FusedStream(OpenConfig::with_cycle_walk(
                CycleWalkMode::DirectOutK12S16W8,
                false,
            )),
        )
        .unwrap();
        assert!(
            stats_a3.telemetry.windows_quad_hit > 0,
            "rle_dense_open must exercise DirectOutSlab quad-hit path"
        );
    }

    #[test]
    fn track_a_prepared_all_arms_exact() {
        let mut raw = Vec::with_capacity(950_000);
        let mut st = 0x1234_5678_abcd_ef01u64;
        for i in 0..22_000u32 {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let s = format!(
                "{{\"id\":\"Q{}\",\"type\":\"item\",\"v\":{}}}\n",
                100_000 + i,
                (st >> 40) % 997
            );
            raw.extend_from_slice(s.as_bytes());
        }
        let bz2 = bzip2_compress(&raw, 9);
        let blocks_unpacked = prepare_open_blocks(&bz2, OpenConfig::C1_V2B_W4).unwrap();
        let blocks_packed = prepare_open_blocks(
            &bz2,
            OpenConfig::with_cycle_walk(CycleWalkMode::Pw16K12S16Slab8, false),
        )
        .unwrap();
        assert!(!blocks_unpacked.is_empty());
        assert_eq!(blocks_unpacked.len(), blocks_packed.len());
        let kernels = mibz2::Kernels::detect();
        let mut kern = Kernel::default();
        let mut bwt_scratch = Vec::new();
        let mut out = Vec::new();
        let mut ref_bytes = Vec::new();
        for blk in &blocks_unpacked {
            let mut b = blk.clone();
            let crc = kern
                .run_prepared_ablation(&mut b, None, &mut bwt_scratch, &mut out, kernels)
                .unwrap();
            assert_eq!(crc, blk.stored_crc);
            ref_bytes.extend_from_slice(&out);
        }
        assert_eq!(ref_bytes, raw);
        for &(name, mode) in TRACK_A_ARMS {
            let packed = matches!(mode, Some(cm) if cm.is_packed());
            let src = if packed {
                &blocks_packed
            } else {
                &blocks_unpacked
            };
            let mut got = Vec::new();
            for blk in src {
                let mut b = blk.clone();
                let crc = kern
                    .run_prepared_ablation(&mut b, mode, &mut bwt_scratch, &mut out, kernels)
                    .unwrap_or_else(|e| panic!("track_a {name} err: {e:?}"));
                assert_eq!(crc, blk.stored_crc, "track_a {name} crc mismatch");
                got.extend_from_slice(&out);
            }
            assert_eq!(got, ref_bytes, "track_a {name} bytes mismatch");
        }
    }

    #[test]
    fn chimeric_and_adversarial_fixtures_exact() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r1, &b1);
        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r2, &b2);

        let (ra, ba) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258", &ra, &ba);

        let (rc, bc) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk_run", &rc, &bc);

        let (rm, bm) = build_multistream_fixture();
        assert_all_arms_exact("multistream_4x", &rm, &bm);

        let (rf, bf) = build_false_magic_stream();
        assert_all_arms_exact("false_magic_8x", &rf, &bf);

        let mut raw_one = vec![0x42u8; 250_000];
        let bz2_one = bzip2_compress(&raw_one, 9);
        assert_all_arms_exact("onebyte_250k", &raw_one, &bz2_one);
        raw_one.clear();
        for _ in 0..40_000 {
            raw_one.extend_from_slice(b"ABCD1234");
        }
        let bz2_pat = bzip2_compress(&raw_one, 9);
        assert_all_arms_exact("pattern_320k", &raw_one, &bz2_pat);
    }

    #[test]
    fn malformed_13_cases_error_kind_parity() {
        let cases = build_malformed_cases();
        assert!(cases.len() >= 13);
        for &(arm, cfg) in &[
            ("C1_v2b_w4", OpenConfig::C1_V2B_W4),
            (
                "C2_co12_s16_s8",
                OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16Slab8, false),
            ),
            (
                "A2_pw16_b4_slab",
                OpenConfig::with_cycle_walk(CycleWalkMode::Pw16K12S16Slab8, false),
            ),
            (
                "A3_direct_out_s16",
                OpenConfig::with_cycle_walk(CycleWalkMode::DirectOutK12S16W8, false),
            ),
            (
                "P2_full_k12_s32_w8",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W8, true),
            ),
            (
                "P4_full_k12_s64_w16",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S64W16, true),
            ),
        ] {
            for (name, bytes) in &cases {
                let want = mibz2::decode(bytes).err();
                let got_seq = decode_seq(bytes, BlockEngine::FusedStream(cfg)).err();
                assert_eq!(
                    want.as_ref().map(|e| std::mem::discriminant(&e.kind)),
                    got_seq.as_ref().map(std::mem::discriminant),
                    "malformed {name}/{arm} seq mismatch: want={want:?} got={got_seq:?}"
                );
                let got_par = decode_parallel_vec(
                    bytes,
                    2,
                    BlockEngine::FusedStream(cfg),
                    MagicFinder::SafeF4,
                )
                .err();
                assert_eq!(
                    want.as_ref().map(|e| std::mem::discriminant(&e.kind)),
                    got_par.as_ref().map(std::mem::discriminant),
                    "malformed {name}/{arm} par mismatch: want={want:?} got={got_par:?}"
                );
            }
        }
    }

    #[test]
    fn small_corpora_smoke_all_arms() {
        let corpora = build_corpora();
        for c in corpora.iter().take(4) {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
        }
    }
}
