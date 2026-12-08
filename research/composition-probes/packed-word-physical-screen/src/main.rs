#![forbid(unsafe_code)]
//! One isolated sample: untimed byte parity, then a paid full decode, consumption and drop.
use fused_scan_mtf::corpora::sha256_hex;
use packed_word_direct_slab_open::{
    build_rle_dense_open_corpus, find_arm,
    pipeline::{decode_parallel_vec, decode_seq, BlockEngine, MagicFinder},
};
use std::{hint::black_box, time::Instant};

fn decode(input: &[u8], arm: &str, threads: usize) -> Vec<u8> {
    let config = match arm {
        "base" | "aa" => "C2_co12_s16_s8",
        "cand" => "P1_full_k8_s32_w8",
        _ => panic!("unknown arm"),
    };
    let engine = BlockEngine::FusedStream(find_arm(config).unwrap());
    if threads == 1 {
        decode_seq(input, engine).expect("sequential decode").0
    } else {
        decode_parallel_vec(input, threads, engine, MagicFinder::SafeF4)
            .expect("parallel decode")
            .0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("gen-rle") {
        let (_, compressed) = build_rle_dense_open_corpus(4_500_000);
        std::fs::write(&args[1], compressed).unwrap();
        return;
    }
    assert_eq!(args.len(), 5, "FILE ARM THREADS RAW_BYTES SHA256");
    let input = std::fs::read(&args[0]).unwrap();
    let threads: usize = args[2].parse().unwrap();
    assert!([1, 4, 8, 12].contains(&threads));
    let want: usize = args[3].parse().unwrap();
    let verify = decode(&input, &args[1], threads);
    assert_eq!(verify.len(), want, "parity length");
    assert_eq!(sha256_hex(&verify), args[4], "parity SHA-256");
    drop(verify);
    let start = Instant::now();
    let output = decode(&input, &args[1], threads);
    let n = black_box(output.as_slice()).len();
    drop(output);
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(n, want, "timed length");
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|line| line.split_whitespace().next())
        .unwrap();
    println!("{elapsed}\t{rss}\t{n}\t{}", args[4]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use fused_scan_mtf::corpora::bzip2_compress;
    #[test]
    fn both_arms_and_aa_cover_serial_and_parallel() {
        let raw: Vec<u8> = (0..120_000)
            .map(|i| ((i * 37 + i / 31) & 255) as u8)
            .collect();
        let input = bzip2_compress(&raw, 1);
        for arm in ["base", "aa", "cand"] {
            for threads in [1, 4, 8, 12] {
                assert_eq!(decode(&input, arm, threads), raw);
            }
        }
    }
}
