//! End-to-end refusal, recovery and recycling tests for the opt-in worker.
#![cfg(feature = "post-mtf-dispatch")]
#![forbid(unsafe_code)]

use bzip2::{write::BzEncoder, Compression};
use mibz2::{pooled::par_fused::decode_into_with_kernels, Kernels};
use std::io::Write;

fn encode(s: &[u8], level: u32) -> Vec<u8> {
    let mut writer = BzEncoder::new(Vec::new(), Compression::new(level));
    writer.write_all(s).unwrap();
    writer.finish().unwrap()
}

fn growing(len: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(len);
    let mut state = 0xa143_f38bu32;
    while data.len() < len {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let run = 180 + (state as usize % 1600);
        data.resize((data.len() + run).min(len), (state >> 24) as u8);
    }
    data
}

#[test]
fn repeated_blocks_growing_runs_and_column_switches() {
    let period = b"cabcdbc".repeat(60_003);
    let runs = growing(2_000_047);
    let mut state = 17u32;
    let noise = (0..140_023)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect::<Vec<_>>();
    let mut encoded = Vec::new();
    let mut expected = Vec::new();
    for (input, level) in [
        (&period, 1),
        (&runs, 9),
        (&noise, 1),
        (&runs, 9),
        (&period, 3),
    ] {
        encoded.extend(encode(input, level));
        expected.extend_from_slice(input);
    }
    for kernels in [Kernels::detect(), Kernels::scalar()] {
        for threads in [1, 3, 10] {
            let mut at = 0;
            let stats = decode_into_with_kernels(&encoded, threads, kernels, |chunk| {
                assert_eq!(Some(chunk), expected.get(at..at + chunk.len()));
                at += chunk.len();
            })
            .unwrap();
            assert!(!stats.fallback);
            assert_eq!(at, expected.len());
        }
    }
}

#[test]
fn truncated_corrupt_and_unfinished_second_stream() {
    let prefix = encode(&b"zero".repeat(1000), 1);
    for raw in [b"ABCBDA".repeat(11003), growing(300_019)] {
        let full = encode(&raw, 9);
        let mut bad = vec![Vec::from(&b"BZh9"[..]), Vec::from(&b"junk"[..])];
        for pos in [
            4,
            8,
            10,
            14,
            16,
            full.len() / 2,
            full.len() - 9,
            full.len() - 1,
        ] {
            bad.push(full[..pos].to_vec());
            let mut changed = full.clone();
            changed[pos] ^= 0x80;
            bad.push(changed);
        }
        for stream in bad {
            let bytes = [prefix.as_slice(), &stream].concat();
            let want = mibz2::decode(&bytes);
            for threads in [1, 4] {
                let mut out = Vec::new();
                let got = decode_into_with_kernels(&bytes, threads, Kernels::detect(), |s| {
                    out.extend_from_slice(s);
                })
                .map(|_| out);
                assert_eq!(got, want);
            }
        }
    }
}
