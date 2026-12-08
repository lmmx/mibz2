#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--rle2-collapsed-huff-mtf-compose`.
//!
//! Evaluates two tightly coupled front-end mechanisms over `#2391`'s proven physical-i9
//! dense-anchor slab-SIMD Open backend (`V2_a32_k12_{dual2inl,inllong}`):
//! - M1 (`rle2-collapsed-multisym-huff`): `4 KiB/table` (`LUT_BITS = 10`) RLE2-collapsing
//!   multi-symbol Huffman decoder folding up to 8 `RUNA`/`RUNB` digits, `run + lit`, `lit + run`,
//!   or `1..=3` literals per lookup across 50-symbol group boundaries with `0 B` `Patches`.
//! - M2 (`zero-rle2-branch-u128-mtf-compose`): zero-RLE2-branch safe `u128` register-resident
//!   MTF (`f0`/`f1`) + chunk-0 adaptive high-entropy `[u8; 256]` switch + branchless 8-byte
//!   run-splat (`[c; 8]`) on Non-Open blocks + direct L1d-batched `StreamPass` emission.

pub mod pipeline;
pub mod pool;
pub mod rle2_huff;
pub mod u128_mtf;

#[cfg(test)]
mod tests {
    use crate::pipeline::{decode_seq_sink, ArmKind, REGISTERED_ARMS};
    use crate::pool::decode_parallel_sink;
    use mibz2::ErrorKind;
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};

    fn bzip2_compress(input: &[u8], level: u8) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .arg(format!("-{}", level))
            .arg("-c")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        let mut stdin = child.stdin.take().unwrap();
        let out = std::thread::scope(|s| {
            s.spawn(move || {
                stdin.write_all(input).expect("write stdin");
            });
            child.wait_with_output().expect("wait bzip2")
        });
        assert!(out.status.success(), "bzip2 failed");
        out.stdout
    }

    fn decode_reference(bz2: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut rdr = mibz2::BzReader::new(bz2);
        let mut out = Vec::new();
        match rdr.read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(inner) = e.get_ref().and_then(|e| e.downcast_ref::<mibz2::Error>()) {
                    Err(inner.kind.clone())
                } else {
                    Err(ErrorKind::Truncated)
                }
            }
        }
    }

    fn verify_all_arms(bz2: &[u8], expected: &[u8]) {
        for &(name, arm) in REGISTERED_ARMS {
            let mut got = Vec::new();
            decode_seq_sink(bz2, arm, |s| got.extend_from_slice(s))
                .unwrap_or_else(|e| panic!("1T arm {name} failed: {e:?}"));
            assert_eq!(got, expected, "1T arm {name} output mismatch");

            let mut got2 = Vec::new();
            decode_parallel_sink(bz2, 2, arm, |s| got2.extend_from_slice(s))
                .unwrap_or_else(|e| panic!("2T arm {name} failed: {e:?}"));
            assert_eq!(got2, expected, "2T arm {name} output mismatch");
        }
    }

    #[test]
    fn exact_empty_onebyte_and_runs() {
        verify_all_arms(&bzip2_compress(b"", 1), b"");
        verify_all_arms(&bzip2_compress(b"A", 1), b"A");
        verify_all_arms(
            &bzip2_compress(&vec![b'Z'; 100_000], 1),
            &vec![b'Z'; 100_000],
        );
        verify_all_arms(&bzip2_compress(&vec![0u8; 300_000], 9), &vec![0u8; 300_000]);
    }

    #[test]
    fn exact_alpha258_all_256_bytes_and_literal_256() {
        // Every byte 0..=255 present => alpha == 258 => literal symbol 256 (`mtf_idx == 255`).
        let mut data = Vec::with_capacity(260_000);
        let mut x = 0x9e37_79b9u32;
        for i in 0..260_000usize {
            if i < 256 {
                data.push(i as u8);
            } else {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                data.push((x >> 24) as u8);
            }
        }
        let bz2 = bzip2_compress(&data, 1);
        verify_all_arms(&bz2, &data);
    }

    #[test]
    fn exact_open_and_chimeric_and_rle1_boundaries() {
        // Structured Open-regime block + RLE1 quads + high-entropy chimeric suffix in one block.
        let mut data = Vec::with_capacity(220_000);
        for i in 0..3500usize {
            data.extend_from_slice(b"{\"id\":\"Q");
            data.extend_from_slice(format!("{:06}", i % 97).as_bytes());
            data.extend_from_slice(b"\",\"val\":\"aaaa");
            if i % 5 == 0 {
                data.push(b'a');
                data.push(b'a');
            }
            data.extend_from_slice(b"\"}\n");
        }
        // Append high-entropy tail so block transitions regimes mid-block.
        let mut x = 0x1234_5678u32;
        for _ in 0..40_000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            data.push((x >> 24) as u8);
        }
        let bz2 = bzip2_compress(&data, 9);
        verify_all_arms(&bz2, &data);
    }

    #[test]
    fn exact_multistream_and_planted_false_magic() {
        let mut part1 = Vec::new();
        for i in 0..4000usize {
            part1.extend_from_slice(format!("record_{:04}: alpha beta gamma\n", i % 61).as_bytes());
        }
        // Include literal block magic bytes inside payload to stress false-magic rejection.
        part1.extend_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
        let part2: Vec<u8> = (0..180_000usize)
            .map(|i| b"the quick brown fox jumps over the lazy dog\n"[i % 44])
            .collect();
        let mut combined_bz2 = bzip2_compress(&part1, 1);
        combined_bz2.extend_from_slice(&bzip2_compress(&part2, 2));
        let mut combined_raw = part1;
        combined_raw.extend_from_slice(&part2);
        verify_all_arms(&combined_bz2, &combined_raw);
    }

    #[test]
    fn exact_malformed_input_errorkind_parity() {
        let valid = bzip2_compress(b"hello world! ".repeat(500).as_slice(), 1);
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("bad_stream_magic", b"NOTBZ2".to_vec()),
            ("bad_block_size_0", b"BZh0".to_vec()),
            ("truncated_header", b"BZh".to_vec()),
            ("truncated_mid_block", valid[..valid.len() / 2].to_vec()),
            ("truncated_near_end", valid[..valid.len() - 2].to_vec()),
            ("trailing_garbage", {
                let mut v = valid.clone();
                v.extend_from_slice(b"JUNK");
                v
            }),
            ("bad_block_magic", {
                let mut v = valid.clone();
                v[4] ^= 0xFF;
                v
            }),
            ("bad_block_crc", {
                let mut v = valid.clone();
                v[11] ^= 0x01;
                v
            }),
            ("randomised_flag", {
                let mut v = valid.clone();
                // Bit 80 is randomised flag (byte 14, bit 7).
                v[14] ^= 0x80;
                v
            }),
            ("bad_stream_crc", {
                let mut v = valid.clone();
                let n = v.len();
                v[n - 1] ^= 0xFF;
                v
            }),
            ("bad_orig_ptr", {
                let mut v = valid.clone();
                v[15] = 0xFF;
                v[16] = 0xFF;
                v
            }),
            ("corrupted_huffman_body", {
                let mut v = valid.clone();
                let mid = (v.len() * 2) / 3;
                for b in &mut v[mid..mid + 8] {
                    *b ^= 0xAA;
                }
                v
            }),
        ];
        // Also test zero in-use symbols (all 16 bitmap bits zero).
        let mut zero_syms = valid.clone();
        zero_syms[17] = 0;
        zero_syms[18] = 0;
        zero_syms[19] = 0;
        cases.push(("zero_in_use", zero_syms));

        for (label, bad) in cases {
            let want = decode_reference(&bad);
            assert!(want.is_err(), "reference unexpectedly accepted {label}");
            let want_err = want.unwrap_err();
            for &(name, arm) in REGISTERED_ARMS {
                if matches!(arm, ArmKind::Shipped) {
                    continue;
                }
                let mut sink_buf = Vec::new();
                let got_1t = decode_seq_sink(&bad, arm, |s| sink_buf.extend_from_slice(s));
                assert_eq!(
                    got_1t.err(),
                    Some(want_err.clone()),
                    "1T malformed ErrorKind mismatch on {label} for arm {name}"
                );
                sink_buf.clear();
                let got_2t = decode_parallel_sink(&bad, 2, arm, |s| sink_buf.extend_from_slice(s));
                assert_eq!(
                    got_2t.err(),
                    Some(want_err.clone()),
                    "2T malformed ErrorKind mismatch on {label} for arm {name}"
                );
            }
        }
    }
}
