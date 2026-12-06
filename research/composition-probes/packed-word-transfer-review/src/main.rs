#![forbid(unsafe_code)]
//! Untimed parity review at the physical screen's proposed concurrency grid.
use fused_scan_mtf::corpora::{bzip2_compress, sha256_hex};
use packed_word_direct_slab_open::{
    build_chimeric_open_to_text, build_rle_dense_open_corpus, find_arm,
    pipeline::{decode_parallel_vec, decode_seq, BlockEngine, MagicFinder},
};

const ARMS: [&str; 2] = ["C2_co12_s16_s8", "P1_full_k8_s32_w8"];

fn check(name: &str, raw: &[u8], compressed: &[u8]) {
    assert_eq!(mibz2::decode(compressed).unwrap(), raw, "reference {name}");
    let digest = sha256_hex(raw);
    for arm in ARMS {
        let engine = BlockEngine::FusedStream(find_arm(arm).unwrap());
        for threads in [1, 4, 8, 12] {
            let out = if threads == 1 {
                decode_seq(compressed, engine).unwrap().0
            } else {
                decode_parallel_vec(compressed, threads, engine, MagicFinder::SafeF4)
                    .unwrap()
                    .0
            };
            assert_eq!(out, raw, "{name}/{arm}/{threads}");
            println!("{name}\t{arm}\t{threads}\t{}\t{digest}", out.len());
        }
    }
}

fn main() {
    println!("fixture\tarm\tthreads\tbytes\tsha256");
    // Reuse one worker over increasing/decreasing block-size headers and column-heavy
    // streams. At 4/8/12 workers, enough blocks also exercise the ordered result windows.
    let mut raw = Vec::new();
    let mut compressed = Vec::new();
    for level in [1u8, 2, 9, 1, 9] {
        let part: Vec<u8> = (0..1_000_000)
            .map(|i| ((i * 37 + i / 31) & 255) as u8)
            .collect();
        compressed.extend(bzip2_compress(&part, level));
        raw.extend(part);
    }
    check("mixed_levels_column", &raw, &compressed);
    let (raw, compressed) = build_chimeric_open_to_text();
    check("chimeric_open_to_text", &raw, &compressed);
    let (raw, compressed) = build_rle_dense_open_corpus(4_500_000);
    check("rle_dense_open", &raw, &compressed);
}
