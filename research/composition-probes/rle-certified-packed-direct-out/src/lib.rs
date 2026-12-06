#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--rle-certified-packed-direct-out`.
//!
//! Evaluates two composable separable dense-anchor kernel capabilities over `#2391`
//! (`V2_a32_k12_dual2inl`) and `#2396` (`P3_full_k12_s32_w16`):
//! - M1 (`rle-certified-packed-word16-direct-out`): `RLE_DIRTY_BIT` word certification packed into
//!   byte 15 of self-describing 16B `PackedWord16` descriptors (`0 B` `lens`), eliminating
//!   `rle::unrle`, `find_stateless_cut`, and `slab` copying via direct-to-`out` emission with
//!   O(1) 2-byte `RleState` recovery and adaptive AVX2 bailout.
//! - M2 (`two-tier-dense-anchor-packed-spell`): composing M1 with `A=32` dense anchors, two-tier
//!   `K=12->4` chase, and 2-wide `Dual2` + inline fast-`LONG` + optional inline-1B fast path.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod pool;
pub mod stream_open;

use open_core::{CycleWalkMode, OpenConfig};

/// Registered Track B full-pipeline arms (matched controls + Stage 3 V3A..V3D challengers).
pub const REGISTERED_ARMS: &[(&str, OpenConfig)] = &[
    ("C1_v2b", OpenConfig::C1_V2B_W4),
    (
        "C2_co16_k12",
        OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16Slab8, false),
    ),
    (
        "C3_v2_dual2inl",
        OpenConfig::with_cycle_walk(CycleWalkMode::V2Dual2InlS32, false),
    ),
    (
        "C4_p3_packed_slab",
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, false),
    ),
    (
        "V3A_p16_chunklong_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::V3APacked16ChunkLongS16, false),
    ),
    (
        "V3B_p32_chunklong_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::V3BPacked32ChunkLongS16, false),
    ),
    (
        "V3C_p32_chunklong_s8",
        OpenConfig::with_cycle_walk(CycleWalkMode::V3CPacked32ChunkLongS8, false),
    ),
    (
        "V3D_p32_dual2_s16",
        OpenConfig::with_cycle_walk(CycleWalkMode::V3DPacked32Dual2S16, false),
    ),
];

/// Track A isolated Walk + RLE1 + CRC32 ablation arms.
pub const TRACK_A_ARMS: &[(&str, Option<CycleWalkMode>)] = &[
    ("A0_w4_stitch", None),
    ("C2_co16_k12", Some(CycleWalkMode::CoK12S16Slab8)),
    ("C3_v2_dual2inl", Some(CycleWalkMode::V2Dual2InlS32)),
    ("C4_p3_packed_slab", Some(CycleWalkMode::FullK12S32W16)),
    (
        "V3A_p16_chunklong_s16",
        Some(CycleWalkMode::V3APacked16ChunkLongS16),
    ),
    (
        "V3B_p32_chunklong_s16",
        Some(CycleWalkMode::V3BPacked32ChunkLongS16),
    ),
    (
        "V3C_p32_chunklong_s8",
        Some(CycleWalkMode::V3CPacked32ChunkLongS8),
    ),
    (
        "V3D_p32_dual2_s16",
        Some(CycleWalkMode::V3DPacked32Dual2S16),
    ),
];

pub fn find_arm(name: &str) -> Option<OpenConfig> {
    REGISTERED_ARMS
        .iter()
        .find(|&&(n, _)| n == name)
        .map(|&(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{decode_seq, BlockEngine};
    use crate::pool::decode_overlapping_vec;
    use mibz2::ErrorKind;

    fn compress_py(raw: &[u8], level: usize) -> Vec<u8> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("python3")
            .args([
                "-c",
                &format!(
                    "import bz2, sys; sys.stdout.buffer.write(bz2.compress(sys.stdin.buffer.read(), {}))",
                    level
                ),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn python3 bz2");
        child.stdin.take().unwrap().write_all(raw).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    fn make_open_payload(len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut x = 0x1234_5678_9abc_def0u64;
        let keys = [
            "\"id\":\"Q",
            "\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"",
            "\",\"descriptions\":{\"en\":\"",
            "\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"property\":\"P31\"}}]},",
        ];
        while out.len() < len {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let k = keys[((x >> 32) as usize) % keys.len()];
            out.extend_from_slice(k.as_bytes());
            let digits = (x >> 16) % 100000;
            out.extend_from_slice(digits.to_string().as_bytes());
            // Inject occasional 4-runs and 1-byte boundaries to stress RLE-dirty transitions!
            if (x & 63) == 0 {
                out.extend_from_slice(b"aaaa");
            } else if (x & 63) == 1 {
                out.extend_from_slice(b"ZZZZZZ");
            } else if (x & 63) == 2 {
                out.extend_from_slice(b"0000000000");
            }
            out.push(b'\n');
        }
        out.truncate(len);
        out
    }

    #[test]
    fn all_arms_exact_on_mixed_rle_and_open_streams() {
        let payload = make_open_payload(180_000);
        let bz = compress_py(&payload, 9);
        let expected = mibz2::decode(&bz).expect("mibz2 decode");
        assert_eq!(expected, payload);

        for &(name, cfg) in REGISTERED_ARMS {
            let (got, _) = decode_seq(&bz, BlockEngine::FusedStream(cfg))
                .unwrap_or_else(|e| panic!("seq {name} failed: {e:?}"));
            assert_eq!(got, expected, "seq mismatch on {name}");
            let (got_par, _) = decode_overlapping_vec(&bz, 2, cfg)
                .unwrap_or_else(|e| panic!("overlap {name} failed: {e:?}"));
            assert_eq!(got_par, expected, "overlap mismatch on {name}");
        }
    }

    #[test]
    fn all_arms_exact_on_periodic_onebyte_and_concat_streams() {
        let mut s1 = vec![b'A'; 40_000];
        s1.extend_from_slice(&vec![b'B'; 25_000]);
        let mut s2 = Vec::new();
        for i in 0..10_000u32 {
            s2.extend_from_slice(&[b'x', b'x', b'x', b'x', (i & 7) as u8, b'y', b'z']);
        }
        let mut concat = compress_py(&s1, 1);
        concat.extend_from_slice(&compress_py(&s2, 2));
        concat.extend_from_slice(&compress_py(b"", 1));
        concat.extend_from_slice(&compress_py(b"a", 1));
        concat.extend_from_slice(&compress_py(b"aaaa", 1));
        concat.extend_from_slice(&compress_py(b"aaaaa", 1));
        let expected = mibz2::decode(&concat).expect("mibz2 concat");

        for &(name, cfg) in REGISTERED_ARMS {
            let (got, _) = decode_seq(&concat, BlockEngine::FusedStream(cfg))
                .unwrap_or_else(|e| panic!("concat seq {name} failed: {e:?}"));
            assert_eq!(got, expected, "concat seq mismatch on {name}");
            let (got_par, _) = decode_overlapping_vec(&concat, 2, cfg)
                .unwrap_or_else(|e| panic!("concat overlap {name} failed: {e:?}"));
            assert_eq!(got_par, expected, "concat overlap mismatch on {name}");
        }
    }

    #[test]
    fn malformed_errorkind_parity_seq_and_overlap() {
        let valid = compress_py(&make_open_payload(40_000), 1);
        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        let mut bad_level = valid.clone();
        bad_level[3] = b'0';
        let trunc_hdr = valid[..2].to_vec();
        let trunc_mid = valid[..valid.len() / 2].to_vec();
        let mut bad_crc = valid.clone();
        let last = bad_crc.len() - 1;
        bad_crc[last] ^= 0xFF;
        let mut bad_block_magic = valid.clone();
        bad_block_magic[5] ^= 0xFF;
        let mut trailing_junk = valid.clone();
        trailing_junk.extend_from_slice(b"BZh0");

        let cases: &[(&str, &[u8])] = &[
            ("empty", &[]),
            ("bad_magic", &bad_magic),
            ("bad_level", &bad_level),
            ("trunc_hdr", &trunc_hdr),
            ("trunc_mid", &trunc_mid),
            ("bad_crc", &bad_crc),
            ("bad_block_magic", &bad_block_magic),
            ("trailing_junk", &trailing_junk),
        ];

        for &(label, input) in cases {
            let exp_err: ErrorKind = mibz2::decode(input).unwrap_err().kind;
            for &(arm, cfg) in REGISTERED_ARMS {
                let got_seq = decode_seq(input, BlockEngine::FusedStream(cfg)).unwrap_err();
                assert_eq!(
                    got_seq, exp_err,
                    "seq malformed mismatch on {label} arm {arm}"
                );
                let got_par = decode_overlapping_vec(input, 2, cfg).unwrap_err();
                assert_eq!(
                    got_par, exp_err,
                    "overlap malformed mismatch on {label} arm {arm}"
                );
            }
        }
    }
}
