#![forbid(unsafe_code)]

//! Emitter × Word-Representation interaction probe (`decoder-composition--packed-word-emitter-interaction`).

pub mod emitters;
pub mod ship_open;

use emitters::{
    EMIT_CHUNK8, EMIT_COUPLED4, EMIT_TAPE8, EMIT_TAPE8_V2, MODE_PACKED16, MODE_PACKED16_CL,
    MODE_PACKED32_CL, MODE_SPLIT16,
};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::{BzReader, Kernels};
use ship_open::FactorCells;
use std::io::{self, Read};
use std::sync::Arc;

pub const ALL_ARMS: &[&str] = &[
    "S0_shipped",
    "E0_W0_coupled4_split16",
    "E0_W1_coupled4_packed16",
    "E0_W2_coupled4_packed16_cl",
    "E0_W3_coupled4_packed32_cl",
    "E1_W0_chunk8_split16",
    "E1_W1_chunk8_packed16",
    "E1_W2_chunk8_packed16_cl",
    "E1_W3_chunk8_packed32_cl",
    "E2_W0_tape8_split16",
    "E2_W1_tape8_packed16",
    "E2_W2_tape8_packed16_cl",
    "E2_W3_tape8_packed32_cl",
];

pub const V2_ARMS: &[&str] = &[
    "E2v2_W0_tape8_split16",
    "E2v2_W1_tape8_packed16",
    "E2v2_W2_tape8_packed16_cl",
    "E2v2_W3_tape8_packed32_cl",
];

fn decode_with<I: InverseBwt + 'static>(
    data: &Arc<[u8]>,
    threads: usize,
    out_sink: &mut dyn FnMut(&[u8]),
) -> io::Result<(usize, usize)> {
    let input = io::Cursor::new(Arc::clone(data));
    let mut reader = BzReader::parallel_workers_with::<I>(
        input,
        threads,
        4 * threads.max(1),
        Kernels::detect(),
    );
    let workers = reader.parallel_decoder().unwrap().threads();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out_sink(&buf[..n]);
        total += n;
    }
    Ok((total, workers))
}

/// Dispatch decode for any of the 13 frozen factorial arms plus the 4 Variant V2 arms.
pub fn decode_arm(
    arm: &str,
    data: &Arc<[u8]>,
    threads: usize,
    out_sink: &mut dyn FnMut(&[u8]),
) -> io::Result<(usize, usize)> {
    match arm {
        "S0_shipped" => decode_with::<OpenCells>(data, threads, out_sink),
        "E0_W0_coupled4_split16" => {
            decode_with::<FactorCells<EMIT_COUPLED4, MODE_SPLIT16>>(data, threads, out_sink)
        }
        "E0_W1_coupled4_packed16" => {
            decode_with::<FactorCells<EMIT_COUPLED4, MODE_PACKED16>>(data, threads, out_sink)
        }
        "E0_W2_coupled4_packed16_cl" => {
            decode_with::<FactorCells<EMIT_COUPLED4, MODE_PACKED16_CL>>(data, threads, out_sink)
        }
        "E0_W3_coupled4_packed32_cl" => {
            decode_with::<FactorCells<EMIT_COUPLED4, MODE_PACKED32_CL>>(data, threads, out_sink)
        }
        "E1_W0_chunk8_split16" => {
            decode_with::<FactorCells<EMIT_CHUNK8, MODE_SPLIT16>>(data, threads, out_sink)
        }
        "E1_W1_chunk8_packed16" => {
            decode_with::<FactorCells<EMIT_CHUNK8, MODE_PACKED16>>(data, threads, out_sink)
        }
        "E1_W2_chunk8_packed16_cl" => {
            decode_with::<FactorCells<EMIT_CHUNK8, MODE_PACKED16_CL>>(data, threads, out_sink)
        }
        "E1_W3_chunk8_packed32_cl" => {
            decode_with::<FactorCells<EMIT_CHUNK8, MODE_PACKED32_CL>>(data, threads, out_sink)
        }
        "E2_W0_tape8_split16" => {
            decode_with::<FactorCells<EMIT_TAPE8, MODE_SPLIT16>>(data, threads, out_sink)
        }
        "E2_W1_tape8_packed16" => {
            decode_with::<FactorCells<EMIT_TAPE8, MODE_PACKED16>>(data, threads, out_sink)
        }
        "E2_W2_tape8_packed16_cl" => {
            decode_with::<FactorCells<EMIT_TAPE8, MODE_PACKED16_CL>>(data, threads, out_sink)
        }
        "E2_W3_tape8_packed32_cl" => {
            decode_with::<FactorCells<EMIT_TAPE8, MODE_PACKED32_CL>>(data, threads, out_sink)
        }
        "E2v2_W0_tape8_split16" => {
            decode_with::<FactorCells<EMIT_TAPE8_V2, MODE_SPLIT16>>(data, threads, out_sink)
        }
        "E2v2_W1_tape8_packed16" => {
            decode_with::<FactorCells<EMIT_TAPE8_V2, MODE_PACKED16>>(data, threads, out_sink)
        }
        "E2v2_W2_tape8_packed16_cl" => {
            decode_with::<FactorCells<EMIT_TAPE8_V2, MODE_PACKED16_CL>>(data, threads, out_sink)
        }
        "E2v2_W3_tape8_packed32_cl" => {
            decode_with::<FactorCells<EMIT_TAPE8_V2, MODE_PACKED32_CL>>(data, threads, out_sink)
        }
        other => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown arm: {other}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2_compress(raw: &[u8]) -> Vec<u8> {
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

    /// Build a synthetic Open-admitted payload with words of exact lengths 14..=36,
    /// long >64B words, and periodic regions so all boundary paths (15/16/17/31/32/33,
    /// slab crossing, multi-cycle repeat) are exercised by every arm.
    fn synthetic_boundary_payload() -> Vec<u8> {
        let mut raw = Vec::with_capacity(650_000);
        let words: [&[u8]; 12] = [
            b"\"id\":\"Q123456\",",                                  // 15 B
            b"\"id\":\"Q1234567\",",                                 // 16 B exact Packed16 boundary
            b"\"id\":\"Q12345678\",",                                // 17 B
            b"\"label\":\"wikidata_item_012\",",                     // 30 B
            b"\"label\":\"wikidata_item_0123\",",                    // 31 B exact Packed32 boundary
            b"\"label\":\"wikidata_item_01234\",",                   // 32 B exact Packed32 spill
            b"\"label\":\"wikidata_item_012345\",",                  // 33 B
            b"\"description\":\"long_repeated_phrase_exceeding_64_bytes_for_chunklong_copy_test_0123456789\",", // 92 B
            b"\"type\":\"item\",",                                   // 14 B
            b"\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\"}}]},", // 59 B
            b"AAAAABBBBBCCCCCDDDDDEEEEE",                          // RLE1 quad test
            b"{\"k\":\"v\"}\n",                                      // 10 B
        ];
        let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
        for i in 0..18_000usize {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let idx = ((s >> 33) as usize) % words.len();
            raw.extend_from_slice(words[idx]);
            if i % 64 == 0 {
                // Inject periodic motif.
                for _ in 0..8 {
                    raw.extend_from_slice(b"XYZ_PERIOD_16B__");
                }
            }
        }
        raw
    }

    #[test]
    fn exact_parity_on_boundary_words_and_periodic() {
        let raw = synthetic_boundary_payload();
        let bz = Arc::<[u8]>::from(bzip2_compress(&raw));

        // Also test a pure periodic stream + tiny stream + concatenated multistream.
        let periodic_raw: Vec<u8> = b"ABCDEFGHIJKLMNOP".iter().copied().cycle().take(200_000).collect();
        let periodic_bz = Arc::<[u8]>::from(bzip2_compress(&periodic_raw));
        let tiny_raw = b"hello world! AAAA BBBB CCCC 1234567890123456".to_vec();
        let tiny_bz = Arc::<[u8]>::from(bzip2_compress(&tiny_raw));
        let mut multi = Vec::new();
        multi.extend_from_slice(&bz);
        multi.extend_from_slice(&periodic_bz);
        multi.extend_from_slice(&tiny_bz);
        let multi_bz = Arc::<[u8]>::from(multi);
        let mut multi_expected = Vec::new();
        multi_expected.extend_from_slice(&raw);
        multi_expected.extend_from_slice(&periodic_raw);
        multi_expected.extend_from_slice(&tiny_raw);

        for &arm in ALL_ARMS.iter().chain(V2_ARMS.iter()) {
            for &threads in &[1usize, 2usize] {
                ship_open::reset_stats();
                let mut got = Vec::with_capacity(multi_expected.len());
                let (n, _) = decode_arm(arm, &multi_bz, threads, &mut |chunk| {
                    got.extend_from_slice(chunk);
                })
                .unwrap_or_else(|e| panic!("{arm} t={threads} failed: {e}"));
                assert_eq!(n, multi_expected.len(), "{arm} t={threads} len mismatch");
                assert_eq!(got, multi_expected, "{arm} t={threads} byte mismatch");
                if arm != "S0_shipped" {
                    let (open, _fb, _sb) = ship_open::read_stats();
                    assert!(open >= 1, "{arm} t={threads} never engaged Open kernel!");
                }
            }
        }
    }

    #[test]
    fn malformed_stream_error_kind_parity() {
        let raw = synthetic_boundary_payload();
        let valid = bzip2_compress(&raw);

        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("bad_magic", b"NOT_BZIP2_DATA".to_vec()),
            ("bad_level", b"BZh0".to_vec()),
            ("truncated_hdr", valid[..10].to_vec()),
            ("truncated_mid", valid[..valid.len() / 2].to_vec()),
            ("truncated_end", valid[..valid.len() - 4].to_vec()),
        ];
        let mut corrupt_crc = valid.clone();
        let last = corrupt_crc.len() - 1;
        corrupt_crc[last] ^= 0xFF;
        cases.push(("corrupt_stream_crc", corrupt_crc));
        let mut corrupt_mid = valid.clone();
        let mid = corrupt_mid.len() / 2;
        corrupt_mid[mid] ^= 0x5A;
        cases.push(("corrupt_payload_byte", corrupt_mid));

        for (name, bytes) in cases {
            let arc = Arc::<[u8]>::from(bytes);
            let mut ship_out = Vec::new();
            let ship_err = decode_arm("S0_shipped", &arc, 1, &mut |c| ship_out.extend_from_slice(c))
                .expect_err(&format!("{name}: shipped should error"));
            for &arm in ALL_ARMS[1..].iter().chain(V2_ARMS.iter()) {
                let mut out = Vec::new();
                let err = decode_arm(arm, &arc, 1, &mut |c| out.extend_from_slice(c))
                    .expect_err(&format!("{name} / {arm}: should error"));
                assert_eq!(
                    err.kind(),
                    ship_err.kind(),
                    "{name} / {arm}: ErrorKind mismatch ({:?} vs {:?})",
                    err.kind(),
                    ship_err.kind()
                );
            }
        }
    }
}
