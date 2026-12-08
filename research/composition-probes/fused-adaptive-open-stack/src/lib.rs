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

        // Every registered arm, including the V2 raw-edge U32 arms and the final winner
        // `S_DMTF_DW8_U32_L16` (2026-12-06 B5 remedy; REVIEW-2026-12-02.md).
        for &(arm_name, scfg) in REGISTERED_ARMS {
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

    /// Scalar-vs-AVX2 direct-MTF parity on every direct-MTF arm (the final winner
    /// `S_DMTF_DW8_U32_L16` included), over the eight corpora plus the adversarial and
    /// boundary fixtures that stress seams, epochs, `orig_ptr` crossings and thick runs.
    #[test]
    fn direct_mtf_scalar_vs_avx2_differential_parity() {
        let mut inputs: Vec<(String, Vec<u8>)> = build_corpora()
            .into_iter()
            .map(|c| (c.name.to_string(), c.bz2))
            .collect();
        inputs.push(("alpha258".into(), build_alpha258_fixture().1));
        inputs.push(("cross_chunk".into(), build_cross_chunk_run_fixture().1));
        inputs.push(("chimeric_random".into(), build_chimeric_open_to_random().1));
        inputs.push(("chimeric_text".into(), build_chimeric_open_to_text().1));
        for &sz in &[1usize, 255, 256, 4095, 4096, 4097, 32768, 70_000] {
            inputs.push((format!("periodic_{sz}"), bzip2_compress(&vec![b'A'; sz], 1)));
            let mixed: Vec<u8> = (0..sz).map(|i| b'a' + ((i * 7 + (i >> 4)) % 26) as u8).collect();
            inputs.push((format!("mixed_{sz}"), bzip2_compress(&mixed, 9)));
        }
        let dm_arms: Vec<_> = REGISTERED_ARMS.iter().filter(|(_, c)| c.direct_mtf).collect();
        assert!(dm_arms.iter().any(|(n, _)| *n == "S_DMTF_DW8_U32_L16"));
        for &&(arm_name, scfg) in &dm_arms {
            let mut fw_avx = FusedWorker::default();
            let mut fw_sca = FusedWorker::default();
            fw_sca.force_scalar_dm = true;
            let mut out_a = Vec::new();
            let mut out_s = Vec::new();
            let mut ra = RouteStats::default();
            let mut rs = RouteStats::default();
            for (name, bz2) in &inputs {
                let lvl = (bz2[3] - b'0') as u32;
                let ma = fw_avx
                    .decode_block(bz2, 32, lvl, scfg, &mut out_a, &mut ra)
                    .unwrap();
                let ms = fw_sca
                    .decode_block(bz2, 32, lvl, scfg, &mut out_s, &mut rs)
                    .unwrap();
                assert_eq!(ma.crc, ms.crc, "{name} ({arm_name}): crc mismatch");
                assert_eq!(ma.end_bit, ms.end_bit, "{name} ({arm_name}): end_bit mismatch");
                assert_eq!(out_a, out_s, "{name} ({arm_name}): byte mismatch");
            }
        }
    }

    /// Deterministic bounded fuzz (2026-12-06 B5 remedy): truncations and single-bit flips
    /// of a dense single-block stream and a sparse sweep of a three-block stream (so the
    /// 2-lane pair loop, seams and the parallel scan are reached), on every registered arm,
    /// sequential and 2-thread. Every result must equal shipped `mibz2::decode`: identical
    /// bytes on `Ok`, identical `ErrorKind` on `Err`, with exactly one recorded exception.
    ///
    /// Exception (inherited, classification only): shipped decode gives reader overrun
    /// precedence over any block-level error (`src/lib.rs` `decode_range`: `br.overran()` ->
    /// `Truncated`). The probe's header parsing, inherited from `research/fused-scan-mtf`,
    /// reports the first structural check instead, so an input cut inside a block header
    /// yields `BadCodeLength`/`BadSelectors` where shipped says `Truncated`. No other kind,
    /// no `Ok`/`Err` disagreement and no byte difference is accepted. A production port must
    /// restore the shipped precedence.
    #[test]
    fn fuzz_truncation_and_bitflip_parity_all_arms() {
        fn lcg(st: &mut u64) -> u64 {
            *st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *st
        }
        let mk = |n: u32, seed: u64| {
            let mut st = seed;
            let mut raw = Vec::with_capacity(n as usize);
            for i in 0..n {
                let r = lcg(&mut st);
                // Runs, a short open-like cycle, text-like words and random literals.
                raw.push(match (i / 700) % 4 {
                    0 => b'A' + ((i / 37) % 3) as u8,
                    1 => [1u8, 2, 3, 2][(i & 3) as usize],
                    2 => b"decode window anchor "[(i % 21) as usize],
                    _ => (r >> 56) as u8,
                });
            }
            bzip2_compress(&raw, 1)
        };
        let small = mk(12_000, 0x9e37_79b9_7f4a_7c15);
        let multi = mk(230_000, 0x0123_4567_89ab_cdef);
        let mut header_truncations = 0usize;
        let mut bad: Vec<String> = Vec::new();
        let mut check = |label: &str, bytes: &[u8], truncated: bool| {
            let want = mibz2::decode(bytes).map_err(|e| e.kind);
            for &(arm_name, scfg) in REGISTERED_ARMS {
                let engine = BlockEngine::Stack(scfg);
                let seq = decode_seq(bytes, engine).map(|(o, _)| o);
                let par = decode_parallel(bytes, 2, engine, MagicFinder::SafeF4).map(|(o, _)| o);
                for (mode, got) in [("seq", seq), ("par", par)] {
                    if want == got {
                        continue;
                    }
                    use mibz2::ErrorKind as K;
                    if truncated
                        && want == Err(K::Truncated)
                        && matches!(got, Err(K::BadCodeLength) | Err(K::BadSelectors))
                    {
                        header_truncations += 1;
                        continue;
                    }
                    bad.push(format!(
                        "{label}\t{mode}\t{arm_name}\t{:?}\t{:?}",
                        want.as_ref().map(|o| o.len()),
                        got.as_ref().map(|o| o.len())
                    ));
                }
            }
        };
        for (name, bz2, step) in [("small", &small, 13usize), ("multi", &multi, multi.len() / 120)] {
            for cut in (0..bz2.len()).step_by(step).chain([bz2.len() - 1]) {
                // An exact-size allocation, so a sanitizer sees any read past the cut.
                let exact: Vec<u8> = bz2[..cut].to_vec();
                check(&format!("{name}_truncate_{cut}"), &exact, true);
            }
            for byte in (4..bz2.len()).step_by(step) {
                for bit in [0u8, 3, 7] {
                    let mut m = bz2.clone();
                    m[byte] ^= 1 << bit;
                    check(&format!("{name}_flip_{byte}_{bit}"), &m, false);
                }
            }
        }
        if let Ok(path) = std::env::var("FUZZ_PARITY_OUT") {
            std::fs::write(path, format!("header_truncations\t{header_truncations}\n{}", bad.join("\n")))
                .unwrap();
        }
        assert!(bad.is_empty(), "{} divergences; first: {}", bad.len(), bad[0]);
    }

    /// Miri target for the new unsafe kernels (2026-12-06 B5 remedy). Run with
    /// `RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt' cargo +nightly miri test
    /// --lib miri_` so the AVX2 direct-MTF -> Slot4 stores and the BMI2 paired refill loop
    /// are the routes interpreted (asserted below, not assumed). Fixtures are tiny committed
    /// streams (`data/miri/`; Miri cannot spawn `bzip2`): runs of 1-70 bytes (fast, `WIDE_Q`
    /// and thick emission), an open-like cycle, words and literals, past one 4 KiB chunk
    /// seam; `pair.bz2` is two concatenated one-block streams for the 2-lane pair loop.
    #[test]
    fn miri_direct_mtf_stores_and_paired_refill() {
        const SINGLE: &[u8] = include_bytes!("../data/miri/single.bz2");
        const SINGLE_RAW: &[u8] = include_bytes!("../data/miri/single.raw");
        const PAIR: &[u8] = include_bytes!("../data/miri/pair.bz2");
        const PAIR_RAW: &[u8] = include_bytes!("../data/miri/pair.raw");
        let simd = crate::direct_mtf::has_avx2_bmi2();
        if cfg!(miri) {
            assert!(simd, "run Miri with the AVX2/BMI2 target features (see doc comment)");
        }
        // Direct-MTF arms: AVX2 route and forced scalar route, both against the raw bytes.
        for name in ["S_DMTF_DW8_U32_L16", "S_DMTF_DW12_U32_L16", "M2_DMTF"] {
            let scfg = find_arm(name).unwrap();
            for scalar in [false, true] {
                let mut fw = FusedWorker::default();
                fw.force_scalar_dm = scalar;
                let mut out = Vec::new();
                let mut routes = RouteStats::default();
                let m = fw
                    .decode_block(SINGLE, 32, 1, scfg, &mut out, &mut routes)
                    .unwrap();
                assert_eq!(out, SINGLE_RAW, "{name} scalar={scalar}");
                assert!(m.end_bit > 32);
            }
        }
        // Paired 2-lane loop on two adjacent blocks (final-arm walk + direct MTF + T12 gate).
        let split = PAIR.windows(4).skip(4).position(|w| w == b"BZh1").unwrap() + 4;
        let sb_b = (split as u64 + 4) * 8;
        for name in ["S_FULL_T12_DW8_U32_L16", "M1_H2L_T12"] {
            let scfg = find_arm(name).unwrap();
            let mut fw = FusedWorker::default();
            let (mut oa, mut ob) = (Vec::new(), Vec::new());
            let mut routes = RouteStats::default();
            let (ra, rb) =
                fw.decode_pair_blocks(PAIR, 32, 1, sb_b, 1, scfg, &mut oa, &mut ob, &mut routes);
            ra.unwrap();
            rb.unwrap();
            assert_eq!([oa, ob].concat(), PAIR_RAW, "{name}");
            if simd {
                assert_eq!(fw.pairs_interleaved(), 1, "{name}: pair loop not reached");
            }
        }
    }

    /// Crafted over-long RUNA runs (2026-12-06 B5 remedy; `data/malformed/craft_runs.py`):
    /// 30 run symbols after a literal crossing a 64-bit bitmap word (the `span` bound in
    /// `flush_chunk_direct_avx2`'s cross-word branch), wholly inside one word, and before any
    /// literal (the lead bound). Shipped decoding refuses each with `RunTooLong`; every arm,
    /// sequential and 2-thread, and the forced-scalar direct-MTF route must agree. The control
    /// has the same layout with a run of 3 and wrong CRCs, so it parses and fails only there.
    #[test]
    fn crafted_overlong_runs_errorkind_parity_all_arms() {
        let cases: [(&str, &[u8], bool); 6] = [
            ("direct_run70", include_bytes!("../data/malformed/direct_run70.bz2"), true),
            ("direct_run30", include_bytes!("../data/malformed/direct_run30.bz2"), true),
            ("cross_word", include_bytes!("../data/malformed/run30_cross_word.bz2"), true),
            ("in_word", include_bytes!("../data/malformed/run30_in_word.bz2"), true),
            ("lead", include_bytes!("../data/malformed/run30_lead.bz2"), true),
            ("control", include_bytes!("../data/malformed/control_run3_bad_crc.bz2"), false),
        ];
        for (label, bytes, overlong) in cases {
            let kind = mibz2::decode(bytes).expect_err(label).kind;
            if overlong {
                assert_eq!(kind, mibz2::ErrorKind::RunTooLong, "{label}: shipped");
            } else {
                assert!(matches!(kind, mibz2::ErrorKind::BlockCrc { .. }), "{label}: {kind:?}");
            }
            for &(arm_name, scfg) in REGISTERED_ARMS {
                let engine = BlockEngine::Stack(scfg);
                let got_seq = decode_seq(bytes, engine).expect_err(label);
                assert_eq!(kind, got_seq, "{label}: seq {arm_name}");
                let got_par =
                    decode_parallel(bytes, 2, engine, MagicFinder::SafeF4).expect_err(label);
                assert_eq!(kind, got_par, "{label}: par {arm_name}");
                if scfg.direct_mtf {
                    let mut fw = FusedWorker::default();
                    fw.force_scalar_dm = true;
                    let (mut out, mut routes) = (Vec::new(), RouteStats::default());
                    let got = fw.decode_block(bytes, 32, 1, scfg, &mut out, &mut routes);
                    if overlong {
                        assert!(got.err() == Some(kind.clone()), "{label}: scalar {arm_name}");
                    }
                }
            }
        }
    }

    /// In-test port of `data/malformed/craft_runs.py`: one level-1 block over the alphabet
    /// {RUNA, RUNB, MTF1, EOB} (all code lengths 2; used bytes 'a', 'b'), deliberately wrong CRCs.
    fn craft_block(syms: &[u8]) -> Vec<u8> {
        craft_stream(&[syms], 2)
    }

    /// Several blocks in one level-1 stream; every symbol's code is `code_len` bits
    /// (2: complete; 20: incomplete, every code the 20-bit worst case for input slack).
    fn craft_stream(blocks: &[&[u8]], code_len: u64) -> Vec<u8> {
        let mut bits: Vec<bool> = Vec::new();
        let mut put = |v: u64, n: u32| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1 == 1);
            }
        };
        put(0x425a_6831, 32);
        for syms in blocks {
            put(0x3141_5926_5359, 48);
            put(0xdead_beef, 32);
            put(0, 1);
            put(0, 24);
            put(0x8000 >> 6, 16);
            put((1 << 14) | (1 << 13), 16);
            let n_sel = syms.len().div_ceil(50) as u64;
            put(2, 3);
            put(n_sel, 15);
            for _ in 0..n_sel {
                put(0, 1);
            }
            for _ in 0..2 {
                put(code_len, 5);
                for _ in 0..4 {
                    put(0, 1);
                }
            }
            for &s in syms.iter() {
                // Canonical codes of equal length are assigned in symbol order.
                put(s as u64, code_len as u32);
            }
        }
        put(0x1772_4538_5090, 48);
        put(0, 32);
        bits.chunks(8)
            .map(|c| c.iter().enumerate().fold(0u8, |b, (i, &x)| b | ((x as u8) << (7 - i))))
            .collect()
    }

    /// Worst-case input slack for the 2-lane pair loop: two adjacent blocks whose every code
    /// is 20 bits, truncated at each byte across the second block's final groups, each as an
    /// exact-size allocation (a sanitizer sees any read past the cut). Shipped and every arm
    /// must agree; under AddressSanitizer this is the oracle for `advance_slice`'s slack.
    #[test]
    fn crafted_20bit_pair_truncation_sweep_all_arms() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..600 {
            a.push(if i % 3 == 0 { MTF1 } else { RUNA });
            b.push(if i % 4 == 0 { MTF1 } else { RUNA });
        }
        a.push(EOB);
        b.push(EOB);
        let full = craft_stream(&[&a, &b], 20);
        assert!(mibz2::decode(&full).is_err(), "crafted CRCs are deliberately wrong");
        for cut in full.len().saturating_sub(400)..full.len() {
            let bytes = full[..cut].to_vec();
            let want = mibz2::decode(&bytes).map_err(|e| e.kind);
            for &(arm_name, scfg) in REGISTERED_ARMS {
                let engine = BlockEngine::Stack(scfg);
                let got = decode_seq(&bytes, engine).map(|(o, _)| o);
                let header = matches!(
                    (&want, &got),
                    (Err(mibz2::ErrorKind::Truncated),
                     Err(mibz2::ErrorKind::BadCodeLength | mibz2::ErrorKind::BadSelectors))
                );
                assert!(want == got || header, "cut {cut}: {arm_name}: {want:?} vs {got:?}");
            }
        }
    }

    /// Several level-1 blocks over {RUNA, RUNB, MTF1, EOB} with per-symbol code lengths
    /// `lens` (each 1..=20, Kraft sum <= 1); returns the stream and each block's start bit.
    fn craft_stream_lens(blocks: &[&[u8]], lens: [u64; 4]) -> (Vec<u8>, Vec<u64>) {
        let mut bits: Vec<bool> = Vec::new();
        let mut starts = Vec::new();
        let put = |bits: &mut Vec<bool>, v: u64, n: u32| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1 == 1);
            }
        };
        // Canonical codes: by (length, symbol).
        let mut order: Vec<usize> = (0..4).collect();
        order.sort_by_key(|&s| (lens[s], s));
        let mut codes = [0u64; 4];
        let (mut code, mut prev) = (0u64, lens[order[0]]);
        for &s in &order {
            code <<= lens[s] - prev;
            prev = lens[s];
            codes[s] = code;
            code += 1;
        }
        put(&mut bits, 0x425a_6831, 32);
        for syms in blocks {
            starts.push(bits.len() as u64);
            put(&mut bits, 0x3141_5926_5359, 48);
            put(&mut bits, 0xdead_beef, 32);
            put(&mut bits, 0, 1);
            put(&mut bits, 0, 24);
            put(&mut bits, 0x8000 >> 6, 16);
            put(&mut bits, (1 << 14) | (1 << 13), 16);
            let n_sel = syms.len().div_ceil(50) as u64;
            put(&mut bits, 2, 3);
            put(&mut bits, n_sel, 15);
            for _ in 0..n_sel {
                put(&mut bits, 0, 1);
            }
            for _ in 0..2 {
                let mut curr = lens[0];
                put(&mut bits, curr, 5);
                for &l in &lens {
                    while curr < l {
                        put(&mut bits, 0b10, 2);
                        curr += 1;
                    }
                    while curr > l {
                        put(&mut bits, 0b11, 2);
                        curr -= 1;
                    }
                    put(&mut bits, 0, 1);
                }
            }
            for &s in syms.iter() {
                put(&mut bits, codes[s as usize], lens[s as usize] as u32);
            }
        }
        put(&mut bits, 0x1772_4538_5090, 48);
        put(&mut bits, 0, 32);
        let bytes = bits
            .chunks(8)
            .map(|c| c.iter().enumerate().fold(0u8, |b, (i, &x)| b | ((x as u8) << (7 - i))))
            .collect();
        (bytes, starts)
    }

    /// Independent B5 review, 7 Dec (REVIEW-2026-12-07.md): the 20-bit sweep above never
    /// reaches an unchecked refill, because a table whose every code is 20 bits sends every
    /// symbol to the bounds-checked `resolve_slow`. Here RUNA is a 1-bit LUT code and RUNB,
    /// MTF1 and EOB are 20-bit slow codes, so slow symbols advance the input pointer inside a
    /// slice and fast symbols, and the other lane's post-break refill, then run
    /// `refill_ptr_unchecked` close to `advance_slice`'s budget. Two adjacent blocks, mostly
    /// 20-bit, truncated at each byte of the final 600 as exact-size allocations, through the
    /// paired 2-lane loop directly and through every arm. Under AddressSanitizer this is the
    /// oracle for the refill slack in the mixed-length case.
    #[test]
    fn crafted_mixed_20bit_pair_truncation_sweep() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        let lens = [1, 20, 20, 20];
        let mut x: u32 = 0x9e37_79b9;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        for density in [3u32, 8, 16] {
            let mut blocks: Vec<Vec<u8>> = Vec::new();
            for _ in 0..2 {
                let mut b = Vec::new();
                for _ in 0..1200 {
                    // RUNA alone is a run of one; never two adjacent, so no run grows long.
                    let fast = next() % density == 0 && b.last() != Some(&RUNA);
                    b.push(if fast { RUNA } else { MTF1 });
                }
                b.push(EOB);
                blocks.push(b);
            }
            let refs: Vec<&[u8]> = blocks.iter().map(|b| b.as_slice()).collect();
            let (full, starts) = craft_stream_lens(&refs, lens);
            let shipped_full = mibz2::decode(&full);
            assert!(
                matches!(shipped_full.as_ref().map_err(|e| &e.kind), Err(mibz2::ErrorKind::BlockCrc { .. })),
                "density {density}: crafted CRCs are deliberately wrong, so decoding reaches them: {:?}",
                shipped_full.map_err(|e| e.kind)
            );
            let pair_arms = ["S_FULL_T12_DW8_U32_L16", "M1_H2L_T12"];
            let mut interleaved = 0usize;
            for cut in full.len().saturating_sub(600)..=full.len() {
                let bytes = full[..cut].to_vec();
                let want = mibz2::decode(&bytes).map_err(|e| e.kind);
                for &(arm_name, scfg) in REGISTERED_ARMS {
                    let got = decode_seq(&bytes, BlockEngine::Stack(scfg)).map(|(o, _)| o);
                    let header = matches!(
                        (&want, &got),
                        (Err(mibz2::ErrorKind::Truncated),
                         Err(mibz2::ErrorKind::BadCodeLength | mibz2::ErrorKind::BadSelectors))
                    );
                    assert!(want == got || header, "density {density} cut {cut}: {arm_name}: {want:?} vs {got:?}");
                }
                for name in pair_arms {
                    let scfg = find_arm(name).unwrap();
                    let mut fw = FusedWorker::default();
                    let (mut oa, mut ob) = (Vec::new(), Vec::new());
                    let mut routes = RouteStats::default();
                    let _ = fw.decode_pair_blocks(
                        &bytes, starts[0], 1, starts[1], 1, scfg, &mut oa, &mut ob, &mut routes,
                    );
                    interleaved += fw.pairs_interleaved();
                }
            }
            if std::is_x86_feature_detected!("bmi2") {
                assert!(interleaved > 0, "density {density}: pair loop never reached");
            }
        }
    }

    /// Independent B5 review, 7 Dec (REVIEW-2026-12-07.md; flag
    /// `frontier/flags/2026-12-07-pair-entry-oob-pointer.md`): two adjacent level-1 blocks
    /// (all codes 2 bits), cut 23 bytes into the second block, just after its header. The
    /// header parses, `advance_slice`'s `Reg::refill` pads past the cut (`refill_slow`), and
    /// `drive_pair_chunk_u32_bmi2` then forms `data_base.add(b.r.pos)` with `pos` 157 > len 150.
    /// The pointer is never dereferenced (the lane is in `check_overran` mode and the loop
    /// breaks to solo), so native runs and AddressSanitizer pass, but out-of-bounds `add` is
    /// undefined behaviour. Under Miri this test reports it until the entry is repaired:
    /// `RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt' cargo +nightly miri
    /// test --lib miri_pair_entry_after_header_cut`. Natively it checks shipped parity.
    #[test]
    fn miri_pair_entry_after_header_cut() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        let mut blocks: Vec<Vec<u8>> = Vec::new();
        for _ in 0..2 {
            let mut b: Vec<u8> = (0..400).map(|i| if i % 3 == 0 { RUNA } else { MTF1 }).collect();
            b.push(EOB);
            blocks.push(b);
        }
        let refs: Vec<&[u8]> = blocks.iter().map(|b| b.as_slice()).collect();
        let (full, starts) = craft_stream_lens(&refs, [2, 2, 2, 2]);
        assert_eq!((full.len(), starts.as_slice()), (260, &[32u64, 1016][..]), "fixture drifted");
        let bytes = full[..150].to_vec();
        let want = mibz2::decode(&bytes).map_err(|e| e.kind);
        let scfg = find_arm("M1_H2L_T12").unwrap();
        let mut fw = FusedWorker::default();
        let (mut oa, mut ob) = (Vec::new(), Vec::new());
        let mut routes = RouteStats::default();
        let (ra, rb) =
            fw.decode_pair_blocks(&bytes, starts[0], 1, starts[1], 1, scfg, &mut oa, &mut ob, &mut routes);
        // Crafted CRCs are deliberately wrong: the complete first block decodes to its CRC check.
        assert!(matches!(ra.err(), Some(mibz2::ErrorKind::BlockCrc { .. })), "first block");
        assert!(rb.is_err(), "second block is cut");
        if !cfg!(miri) {
            for &(arm_name, scfg) in REGISTERED_ARMS {
                let got = decode_seq(&bytes, BlockEngine::Stack(scfg)).map(|(o, _)| o);
                assert_eq!(want, got, "{arm_name}");
            }
        }
    }

    /// Repair check for flag 2026-12-07-pair-entry-oob-pointer: the same two-block fixture as
    /// `miri_pair_entry_after_header_cut`, cut at every byte from just before the second
    /// block's header to just before the footer, so either lane can enter `check_overran`
    /// at the pair-loop entry or at a later `advance_slice`. A lane in check mode must never
    /// get a pointer formed from its padded `pos`. Under Miri the sweep takes every 3rd cut
    /// (`RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt' cargo +nightly miri
    /// test --lib miri_pair_cut_sweep_after_second_header`); natively it takes every cut and
    /// checks shipped parity on every arm.
    #[test]
    fn miri_pair_cut_sweep_after_second_header() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        let mut blocks: Vec<Vec<u8>> = Vec::new();
        for _ in 0..2 {
            let mut b: Vec<u8> = (0..400).map(|i| if i % 3 == 0 { RUNA } else { MTF1 }).collect();
            b.push(EOB);
            blocks.push(b);
        }
        let refs: Vec<&[u8]> = blocks.iter().map(|b| b.as_slice()).collect();
        let (full, starts) = craft_stream_lens(&refs, [2, 2, 2, 2]);
        assert_eq!((full.len(), starts.as_slice()), (260, &[32u64, 1016][..]), "fixture drifted");
        let scfg = find_arm("M1_H2L_T12").unwrap();
        let step = if cfg!(miri) { 3 } else { 1 };
        for cut in (128..250).step_by(step) {
            let bytes = full[..cut].to_vec();
            let mut fw = FusedWorker::default();
            let (mut oa, mut ob) = (Vec::new(), Vec::new());
            let mut routes = RouteStats::default();
            let (_ra, rb) = fw.decode_pair_blocks(
                &bytes, starts[0], 1, starts[1], 1, scfg, &mut oa, &mut ob, &mut routes,
            );
            assert!(rb.is_err(), "cut {cut}: second block is cut");
            if !cfg!(miri) {
                let want = mibz2::decode(&bytes).map_err(|e| e.kind);
                for &(arm_name, scfg) in REGISTERED_ARMS {
                    let got = decode_seq(&bytes, BlockEngine::Stack(scfg)).map(|(o, _)| o);
                    assert_eq!(want, got, "cut {cut}: {arm_name}");
                }
            }
        }
    }

    /// Independent verification of the flag 2026-12-07-pair-entry-oob-pointer repair (a
    /// different agent from its implementer). Complements `miri_pair_cut_sweep_after_second_header`
    /// along two axes it does not cover under Miri: the cut residues its `step_by(3)` skips, and
    /// other complete code-length assignments, which move every bit boundary, slice budget and
    /// check-mode entry point. `VERIFY_SWEEP` selects `FIXTURE:STEP:RESIDUE` under Miri (forward it
    /// with `-Zmiri-env-forward=VERIFY_SWEEP`); natively every fixture takes every cut and checks
    /// shipped parity on every registered arm.
    #[test]
    fn miri_pair_cut_sweep_verify_code_lengths() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        const FIXTURES: [[u64; 4]; 3] = [[2, 2, 2, 2], [1, 3, 2, 3], [3, 3, 1, 2]];
        let sel = std::env::var("VERIFY_SWEEP").ok();
        let (which, step, residue): (Vec<usize>, usize, usize) = match sel.as_deref() {
            Some(s) => {
                let v: Vec<usize> = s.split(':').map(|x| x.parse().unwrap()).collect();
                (vec![v[0]], v[1], v[2])
            }
            None if cfg!(miri) => (vec![1], 6, 0),
            None => ((0..FIXTURES.len()).collect(), 1, 0),
        };
        let mut blocks: Vec<Vec<u8>> = Vec::new();
        for _ in 0..2 {
            let mut b: Vec<u8> = (0..400).map(|i| if i % 3 == 0 { RUNA } else { MTF1 }).collect();
            b.push(EOB);
            blocks.push(b);
        }
        let refs: Vec<&[u8]> = blocks.iter().map(|b| b.as_slice()).collect();
        let scfg = find_arm("M1_H2L_T12").unwrap();
        for fi in which {
            let (full, starts) = craft_stream_lens(&refs, FIXTURES[fi]);
            // From the byte holding the second block's first header bit to before the footer.
            let lo = (starts[1] / 8) as usize + 1;
            let hi = full.len() - 10;
            for cut in (lo..hi).filter(|c| (c - lo) % step == residue) {
                let bytes = full[..cut].to_vec();
                let mut fw = FusedWorker::default();
                let (mut oa, mut ob) = (Vec::new(), Vec::new());
                let mut routes = RouteStats::default();
                let (_ra, rb) = fw.decode_pair_blocks(
                    &bytes, starts[0], 1, starts[1], 1, scfg, &mut oa, &mut ob, &mut routes,
                );
                assert!(rb.is_err(), "fixture {fi} cut {cut}: second block is cut");
                if !cfg!(miri) {
                    let want = mibz2::decode(&bytes).map_err(|e| e.kind);
                    for &(arm_name, scfg) in REGISTERED_ARMS {
                        let got = decode_seq(&bytes, BlockEngine::Stack(scfg)).map(|(o, _)| o);
                        assert_eq!(want, got, "fixture {fi} cut {cut}: {arm_name}");
                    }
                }
            }
        }
    }

    /// Over-long (30-symbol) runs swept across the promoted direct path's chunk seams, so the
    /// run is carried into the next chunk's lead (`total_lead_syms` bound) at some offsets and
    /// split across bitmap words at others. Shipped refuses each with `RunTooLong`.
    #[test]
    fn crafted_overlong_run_seam_sweep_all_direct_arms() {
        const RUNA: u8 = 0;
        const MTF1: u8 = 2;
        const EOB: u8 = 3;
        let dm_arms: Vec<_> = REGISTERED_ARMS.iter().filter(|(_, c)| c.direct_mtf).collect();
        for at in (3_900..4_300).step_by(9).chain((7_900..8_400).step_by(9)) {
            let mut syms = Vec::with_capacity(at + 40);
            while syms.len() < at {
                syms.push(MTF1);
                syms.extend_from_slice(&[RUNA; 5]);
            }
            syms.push(MTF1);
            syms.extend_from_slice(&[RUNA; 30]);
            syms.extend_from_slice(&[MTF1, EOB]);
            let bytes = craft_block(&syms);
            let label = format!("seam_sweep_{at}");
            let want = mibz2::decode(&bytes).expect_err(&label).kind;
            assert_eq!(want, mibz2::ErrorKind::RunTooLong, "{label}: shipped");
            for &&(arm_name, scfg) in &dm_arms {
                let got = decode_seq(&bytes, BlockEngine::Stack(scfg)).expect_err(&label);
                assert_eq!(want, got, "{label}: seq {arm_name}");
            }
        }
    }

    #[test]
    fn malformed_errorkind_parity_all_thirteen_cases() {
        // Every registered arm (final winner `S_DMTF_DW8_U32_L16` included).
        for (label, bytes) in build_malformed_cases() {
            let want = mibz2::decode(&bytes).expect_err(label).kind;
            for &(arm_name, scfg) in REGISTERED_ARMS {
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
