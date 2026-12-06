#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--blockpair-fused-open-scan`.

pub mod huff_pair;
pub mod open_core;
pub mod pipeline;
pub mod stream_fix;

use pipeline::Arm;

pub const ALL_NEW_ARMS: &[Arm] = &[
    Arm::A1StreamFix,
    Arm::A2BpU32Stream,
    Arm::A3BpHybridU16,
    Arm::A4BpU8Staged,
];

pub fn parse_arm(name: &str) -> Option<Arm> {
    ALL_NEW_ARMS.iter().copied().find(|a| a.name() == name)
}

#[cfg(test)]
mod tests {
    use super::ALL_NEW_ARMS;
    use crate::pipeline::{decode_parallel_sink, decode_seq_sink, MagicFinder};
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, bzip2_compress,
        sha256_hex,
    };
    use wide_overlaid_pipelined_open::{
        build_chimeric_open_to_random, build_chimeric_open_to_text,
    };

    fn decode_vec_seq(
        bz2: &[u8],
        arm: crate::pipeline::Arm,
        l1_gate: u8,
        finder: MagicFinder,
    ) -> Result<(Vec<u8>, crate::pipeline::DecodeStats), mibz2::ErrorKind> {
        let mut out = Vec::new();
        let st = decode_seq_sink(bz2, arm, l1_gate, finder, |blk| out.extend_from_slice(blk))?;
        Ok((out, st))
    }

    fn decode_vec_par(
        bz2: &[u8],
        threads: usize,
        arm: crate::pipeline::Arm,
        l1_gate: u8,
        finder: MagicFinder,
    ) -> Result<(Vec<u8>, crate::pipeline::DecodeStats), mibz2::ErrorKind> {
        let mut out = Vec::new();
        let st = decode_parallel_sink(bz2, threads, arm, l1_gate, finder, |blk| {
            out.extend_from_slice(blk);
        })?;
        Ok((out, st))
    }

    fn assert_all_arms_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: shipped decode mismatch");
        let want_hash = sha256_hex(raw);

        for &arm in ALL_NEW_ARMS {
            for &finder in &[MagicFinder::SafeF4, MagicFinder::Avx2] {
                for &l1_gate in &[8u8, 12u8] {
                    let (out_seq, _) = decode_vec_seq(bz2, arm, l1_gate, finder)
                        .unwrap_or_else(|e| panic!("{name} seq {} g={l1_gate}: {e:?}", arm.name()));
                    assert_eq!(
                        sha256_hex(&out_seq),
                        want_hash,
                        "{name}: seq {} g={l1_gate} {finder:?}",
                        arm.name()
                    );
                    if finder == MagicFinder::SafeF4 && l1_gate == 8 {
                        let (out_par, _) = decode_vec_par(bz2, 2, arm, l1_gate, finder)
                            .unwrap_or_else(|e| panic!("{name} par2 {}: {e:?}", arm.name()));
                        assert_eq!(
                            sha256_hex(&out_par),
                            want_hash,
                            "{name}: par2 {}",
                            arm.name()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn exactness_all_eight_corpora() {
        for c in build_corpora() {
            assert_all_arms_exact(c.name, &c.raw, &c.bz2);
        }
    }

    #[test]
    fn adversarial_alpha258_paired_cross_chunk_multistream_false_magic() {
        let (raw_a, bz2_a) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258_single", &raw_a, &bz2_a);

        // Two-block alpha258 stream (exercises SYM256 Patches inside 2-lane paired loop!).
        let mut raw_a2 = Vec::with_capacity(raw_a.len() * 2);
        raw_a2.extend_from_slice(&raw_a);
        raw_a2.extend_from_slice(&raw_a);
        let bz2_a2 = bzip2_compress(&raw_a2, 1);
        assert_all_arms_exact("alpha258_paired", &raw_a2, &bz2_a2);

        let (raw_c, bz2_c) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk_run", &raw_c, &bz2_c);

        let (raw_m, bz2_m) = build_multistream_fixture();
        assert_all_arms_exact("multistream_4x", &raw_m, &bz2_m);

        let (raw_f, bz2_f) = build_false_magic_stream();
        assert_all_arms_exact("false_magic_8x", &raw_f, &bz2_f);
    }

    #[test]
    fn adversarial_chimeric_and_mixed_pairs() {
        let (raw_r, bz2_r) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &raw_r, &bz2_r);

        let (raw_t, bz2_t) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &raw_t, &bz2_t);

        // Multi-block mixed-entropy stream: block 1 repetitive (multi), block 2 random (!multi),
        // block 3 repetitive (odd 3-block tail).
        let mut mixed = Vec::with_capacity(320_000);
        for i in 0..110_000u32 {
            mixed.push(b'a' + (i % 4) as u8);
        }
        let mut st = 0xdead_beef_cafe_1234u64;
        for _ in 0..110_000 {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            mixed.push((st >> 56) as u8);
        }
        for i in 0..95_000u32 {
            mixed.push(b'0' + (i % 10) as u8);
        }
        let bz2_mixed = bzip2_compress(&mixed, 1);
        assert_all_arms_exact("mixed_3blk_multi_single_odd", &mixed, &bz2_mixed);
    }

    #[test]
    fn boundary_block_sizes_and_periodic_cycles() {
        for &sz in &[1usize, 2, 17, 255, 256, 1000, 32767, 32768, 32769] {
            let mut raw = Vec::with_capacity(sz);
            for i in 0..sz {
                raw.push(((i * 7 + (i >> 4)) % 13) as u8 + b'A');
            }
            let bz2 = bzip2_compress(&raw, 9);
            assert_all_arms_exact(&format!("boundary_{sz}"), &raw, &bz2);
        }
    }

    #[test]
    fn malformed_errorkind_parity_all_thirteen_cases() {
        for (name, bytes) in build_malformed_cases() {
            let want = mibz2::decode(&bytes)
                .expect_err(&format!("{name}: expected shipped error"))
                .kind;
            for &arm in ALL_NEW_ARMS {
                let got_seq = decode_vec_seq(&bytes, arm, 8, MagicFinder::SafeF4)
                    .expect_err(&format!("{name} seq {}", arm.name()));
                assert_eq!(
                    std::mem::discriminant(&got_seq),
                    std::mem::discriminant(&want),
                    "{name}: seq {} got {got_seq:?}, want {want:?}",
                    arm.name()
                );
                let got_par = decode_vec_par(&bytes, 2, arm, 8, MagicFinder::SafeF4)
                    .expect_err(&format!("{name} par2 {}", arm.name()));
                assert_eq!(
                    std::mem::discriminant(&got_par),
                    std::mem::discriminant(&want),
                    "{name}: par2 {} got {got_par:?}, want {want:?}",
                    arm.name()
                );
            }
        }
    }
}
