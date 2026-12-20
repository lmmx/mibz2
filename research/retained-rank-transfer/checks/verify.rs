//! Compiled once per arm against its own release rlib. No timing.
use mibz2::pooled::par_fused::{decode_into, decode_into_with_stats};
use std::io::{self, Read, Write};

fn whole(path: &str) {
    let data = std::fs::read(path).unwrap();
    let mut reference = Vec::new();
    io::stdin().read_to_end(&mut reference).unwrap();
    for t in [1, 4, 10] {
        let mut pos = 0;
        let stats = decode_into_with_stats(&data, t, |chunk| {
            assert_eq!(Some(chunk), reference.get(pos..pos + chunk.len()));
            pos += chunk.len();
        })
        .unwrap();
        assert_eq!(pos, reference.len());
        let name = std::path::Path::new(path)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        println!(
            "{name}\t{t}\t{pos}\t{}\t{}",
            stats.blocks_delivered, stats.fallback
        );
    }
}

fn record(name: &str, d: &[u8], t: usize) {
    let mut prefix = Vec::new();
    let res = decode_into(d, t, |part| prefix.extend_from_slice(part));
    // Save the exact prefix for comparison. The length and digest in the
    // transcript locate it in this binary stream. Compare errors separately.
    io::stderr().write_all(&prefix).unwrap();
    if res.is_ok() {
        assert!(prefix == mibz2::decode(d).unwrap());
    }
    let fingerprint = prefix
        .iter()
        .fold(0u64, |x, &b| x.wrapping_mul(257).wrapping_add(b as u64));
    println!("{name}\t{t}\t{}\t{fingerprint:016x}\t{res:?}", prefix.len());
}

fn damage(path: &str) {
    let orig = std::fs::read(path).unwrap();
    let sz = orig.len();
    for (i, len) in [
        0,
        1,
        2,
        3,
        4,
        5,
        9,
        10,
        11,
        14,
        17,
        19,
        31,
        sz / 2,
        sz - 11,
        sz - 1,
    ]
    .into_iter()
    .enumerate()
    {
        for t in [1, 4] {
            record(&format!("cut-{i}"), &orig[..len], t);
        }
    }
    for (i, at) in [
        0,
        3,
        4,
        6,
        9,
        10,
        13,
        14,
        15,
        16,
        17,
        18,
        19,
        sz / 3,
        sz / 2,
        sz - 10,
        sz - 3,
        sz - 1,
    ]
    .into_iter()
    .enumerate()
    {
        let mut d = orig.clone();
        d[at] ^= 0x80;
        for t in [1, 4] {
            record(&format!("flip-{i}"), &d, t);
        }
    }
    // Fuzz the first block's bitstream, including CRC, primary and table boundaries.
    let mut state = 0x6de2213ccu64;
    for i in 0..256 {
        let mut d = orig.clone();
        for _ in 0..=i % 3 {
            state ^= state << 7;
            state ^= state >> 9;
            state ^= state << 8;
            let a = match i % 4 {
                0 => 10 + (state as usize % 8),
                1 => 18 + (state as usize % 512),
                _ => 4 + (state as usize % (sz - 4)),
            };
            d[a] ^= 1 << ((state >> 43) & 7);
        }
        record(&format!("seed-{i}"), &d, 4);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "whole" => whole(&args[2]),
        "damage" => damage(&args[2]),
        _ => panic!("verify whole|damage FILE"),
    }
}
