#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` probe crate for
//! `decoder-composition--adaptive-limit-slab-stitch-open`:
//! - M1 (`per-byte-adaptive-open-limit`): sub-16 uniform `LIMIT` and zero-extra-pass chunk-0
//!   per-byte adaptive `LIMIT[c] <= 16` atop `Slot4` + `OverlaidAos6`.
//! - M2 (`unpermuted-slab-rle1-crc-assembly`): zero-permutation/zero-shift cycle-order slab
//!   assembly directly through hardware AVX2 `mibz2::rle::unrle` + PCLMULQDQ `crc::update_with`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod rle_crc_stream;
pub mod stream_open;

#[cfg(test)]
mod tests {
    use crate::open_core::{AdaptiveRule, EmitMode, LimitPolicy, OpenConfig};
    use crate::pipeline::{decode_stream_vec, BlockEngine};
    use mibz2::ErrorKind;

    fn compress_bzip2(raw: &[u8]) -> Vec<u8> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("bzip2")
            .args(["-9", "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("bzip2 available");
        child.stdin.as_mut().unwrap().write_all(raw).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    fn all_test_configs() -> Vec<OpenConfig> {
        let mut pb = [16u8; 256];
        for b in b'0'..=b'9' {
            pb[usize::from(b)] = 4;
        }
        pb[usize::from(b'"')] = 8;
        pb[usize::from(b'a')] = 0; // extreme: eliminate ALL runs of 'a' (width >= 1)
        pb[usize::from(b'b')] = 1; // width 1 kept, >= 2 eliminated
        pb[usize::from(b'c')] = 2;

        vec![
            OpenConfig::C1_V2B,
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(16),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(12),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(8),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(4),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(2),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::PerByte(pb),
                emit: EmitMode::StandardStitch,
            },
            OpenConfig {
                limit_policy: LimitPolicy::PerByte(pb),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage {
                    lo: 8,
                    hi: 16,
                    min_med_rows: 16,
                }),
                emit: EmitMode::FusedSlabRleCrc,
            },
            OpenConfig {
                limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                    lo: 4,
                    mid: 8,
                    hi: 16,
                    alpha: 10,
                }),
                emit: EmitMode::FusedSlabRleCrc,
            },
        ]
    }

    #[test]
    fn exact_parity_structured_periodic_and_boundary_streams() {
        let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
        // Structured JSON-like (OpenCells regime with digits & punctuation)
        let mut json = Vec::with_capacity(450_000);
        for i in 0..12_000u32 {
            json.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{i}\",\"labels\":{{\"en\":\"item_{:05}\"}},\"val\":{}}}\n",
                    i * 7 % 99991,
                    i.wrapping_mul(2654435761)
                )
                .as_bytes(),
            );
        }
        cases.push(("json_open", json));

        // Periodic block (short marked cycle -> tests periodic repeat in FusedSlabRleCrc!)
        let periodic: Vec<u8> = b"abacadae01234567"
            .iter()
            .copied()
            .cycle()
            .take(120_000)
            .collect();
        cases.push(("periodic_120k", periodic));

        // RLE1 boundary stress: many 4..260 byte runs spanning 4 KiB slab boundaries
        let mut rle_stress = Vec::with_capacity(200_000);
        for i in 0..1_200u32 {
            let b = b'a' + (i % 26) as u8;
            let len = (i % 35 + 1) as usize;
            rle_stress.extend(std::iter::repeat_n(b, len));
            rle_stress.extend_from_slice(format!("{:04}", i).as_bytes());
        }
        cases.push(("rle_stress", rle_stress));

        // Solid single-byte & empty & tiny boundary streams
        cases.push(("onebyte_60k", vec![b'Z'; 60_000]));
        cases.push(("empty", Vec::new()));
        cases.push(("tiny_5", b"hello".to_vec()));
        cases.push(("exact_4096", (0..4096).map(|i| (i % 7) as u8).collect()));

        for (name, raw) in &cases {
            let bz2 = compress_bzip2(raw);
            let want = mibz2::decode(&bz2).expect("mibz2 decode");
            assert_eq!(want, *raw, "{name}: reference mismatch");
            let (ship, _) = decode_stream_vec(&bz2, BlockEngine::ShippedOpen).expect("ShippedOpen");
            assert_eq!(ship, want, "{name}: ShippedOpen mismatch");
            for cfg in all_test_configs() {
                let (got, _) = decode_stream_vec(&bz2, BlockEngine::FusedStream(cfg))
                    .unwrap_or_else(|e| {
                        panic!("{name} cfg {} failed: {e:?}", cfg.label());
                    });
                assert_eq!(got, want, "{name} cfg {} mismatch", cfg.label());
            }
        }
    }

    #[test]
    fn multistream_and_malformed_errorkind_parity() {
        let s1 = compress_bzip2(b"stream one 0123456789 repeated repeated repeated\n");
        let s2 = compress_bzip2(&vec![b'A'; 10_000]);
        let mut multi = Vec::new();
        multi.extend_from_slice(&s1);
        multi.extend_from_slice(&s2);
        let want = mibz2::decode(&multi).unwrap();
        for cfg in [
            OpenConfig::C1_V2B,
            OpenConfig {
                limit_policy: LimitPolicy::Uniform(8),
                emit: EmitMode::FusedSlabRleCrc,
            },
        ] {
            let (got, _) = decode_stream_vec(&multi, BlockEngine::FusedStream(cfg)).unwrap();
            assert_eq!(got, want);
        }

        // Malformed inputs: verify exact ErrorKind parity with mibz2::decode
        let valid = compress_bzip2(b"the quick brown fox jumps over the lazy dog 0123456789");
        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        let mut bad_level = valid.clone();
        bad_level[3] = b'0';
        let mut bad_block_magic = valid.clone();
        bad_block_magic[5] ^= 0xFF;
        let mut bad_crc = valid.clone();
        bad_crc[10] ^= 0x01;
        let mut bad_stream_crc = valid.clone();
        let n = bad_stream_crc.len();
        bad_stream_crc[n - 2] ^= 0xFF;
        let mut trunc_hdr = valid[..2].to_vec();
        let trunc_mid = valid[..valid.len() / 2].to_vec();
        let empty: Vec<u8> = Vec::new();
        let mut randomised = valid.clone();
        // Bit 80 (byte 10 bit 7 in stream? No, block starts at bit 32, 48-bit magic = 80,
        // 32-bit CRC = 112, randomised bit = 112 = byte 14 bit 7).
        if randomised.len() > 14 {
            randomised[14] ^= 0x80;
        }
        let mut bad_orig = valid.clone();
        if bad_orig.len() > 17 {
            bad_orig[14] |= 0x7F;
            bad_orig[15] = 0xFF;
            bad_orig[16] = 0xFF;
        }
        // Extra cases: truncated right after header, truncated before end CRC, trailing garbage
        let trunc_after_hdr = valid[..4].to_vec();
        let trunc_end = valid[..valid.len() - 1].to_vec();
        let mut trailing_bad = valid.clone();
        trailing_bad.extend_from_slice(b"NOPE");

        let malformed: Vec<(&str, Vec<u8>)> = vec![
            ("empty", empty),
            ("trunc_hdr", std::mem::take(&mut trunc_hdr)),
            ("bad_magic", bad_magic),
            ("bad_level", bad_level),
            ("trunc_after_hdr", trunc_after_hdr),
            ("bad_block_magic", bad_block_magic),
            ("bad_crc", bad_crc),
            ("randomised", randomised),
            ("bad_orig", bad_orig),
            ("trunc_mid", trunc_mid),
            ("trunc_end", trunc_end),
            ("bad_stream_crc", bad_stream_crc),
            ("trailing_bad", trailing_bad),
        ];

        for (label, buf) in &malformed {
            let ref_err: ErrorKind = mibz2::decode(buf).expect_err(label).kind;
            for cfg in [
                OpenConfig::C1_V2B,
                OpenConfig {
                    limit_policy: LimitPolicy::Uniform(8),
                    emit: EmitMode::FusedSlabRleCrc,
                },
            ] {
                let got_err =
                    decode_stream_vec(buf, BlockEngine::FusedStream(cfg)).expect_err(label);
                assert_eq!(
                    got_err,
                    ref_err,
                    "ErrorKind mismatch on {label} for {}",
                    cfg.label()
                );
            }
        }
    }
}
