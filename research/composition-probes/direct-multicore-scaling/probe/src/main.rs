use bzip2::write::BzEncoder;
use bzip2::Compression;
use std::io::Write;
use std::time::Instant;

fn bz2(data: &[u8], level: u32) -> Vec<u8> {
    let mut enc = BzEncoder::new(Vec::new(), Compression::new(level));
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

/// Deterministic Wikidata-shaped XML block (~890 KB, <255 byte values so `front-ranks` admits it).
fn wiki_block(salt: usize, pages: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity(pages * 72);
    for i in 0..pages {
        let id = (i.wrapping_mul(7_919).wrapping_add(salt.wrapping_mul(611_953))) % 99_999_989;
        let rev = (i.wrapping_mul(104_729).wrapping_add(salt.wrapping_mul(15_485_863))) % 999_999_937;
        let ns = (i + salt) % 3;
        let _ = write!(
            raw,
            "  <page>\n    <title>Q{id}</title>\n    <ns>{ns}</ns>\n    <id>{id}</id>\n    <revision><id>{rev}</id></revision>\n  </page>\n"
        );
    }
    raw
}

fn noise(len: usize, seed0: u64) -> Vec<u8> {
    let mut seed = seed0;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u8
        })
        .collect()
}

fn build_wiki_corpus(blocks: usize) -> (Vec<u8>, Vec<u8>) {
    let mut enc = Vec::new();
    let mut raw = Vec::new();
    for s in 0..blocks {
        let mut blk = wiki_block(s + 1, 8_200);
        blk.truncate(890_000);
        // Interleave a runt every 2 blocks (matching Wikidata's ~46% runt fraction).
        let b = bz2(&blk, 9);
        enc.extend_from_slice(&b);
        raw.extend_from_slice(&blk);
        if s % 2 == 0 {
            let runt = format!("<r>{s}</r>").into_bytes();
            enc.extend_from_slice(&bz2(&runt, 1));
            raw.extend_from_slice(&runt);
        }
    }
    (enc, raw)
}

fn build_slow_head_stress() -> (Vec<u8>, Vec<u8>) {
    let mut enc = Vec::new();
    let mut raw = Vec::new();
    for i in 0..2 {
        // Dense random block (non-Open fallback, slow)
        let dense = noise(880_000, 0xdead_beef_0000_0001u64 ^ (i as u64 * 9999));
        enc.extend_from_slice(&bz2(&dense, 9));
        raw.extend_from_slice(&dense);
        // 40 tiny runts
        for j in 0..40 {
            let r = format!("runt-{i}-{j}\n").into_bytes();
            enc.extend_from_slice(&bz2(&r, 1));
            raw.extend_from_slice(&r);
        }
        // 16 Open-shaped blocks
        for k in 0..16 {
            let mut blk = wiki_block(100 + i * 20 + k, 8_200);
            blk.truncate(890_000);
            enc.extend_from_slice(&bz2(&blk, 9));
            raw.extend_from_slice(&blk);
        }
    }
    (enc, raw)
}

fn build_mixed_edge_stress() -> (Vec<u8>, Vec<u8>) {
    let mut enc = Vec::new();
    let mut raw = Vec::new();
    // Empty stream
    enc.extend_from_slice(&bz2(&[], 9));
    // >900 KB RLE1 expansion block
    let mut big = noise(120_000, 0x1234_5678_9abc_def0);
    big.extend(std::iter::repeat_n(b'Z', 850_000));
    enc.extend_from_slice(&bz2(&big, 9));
    raw.extend_from_slice(&big);
    // Alternating -1 and -9 streams
    for i in 0..8 {
        let lvl = if i % 2 == 0 { 1 } else { 9 };
        let blk = wiki_block(500 + i, 4_000);
        enc.extend_from_slice(&bz2(&blk, lvl));
        raw.extend_from_slice(&blk);
    }
    (enc, raw)
}

fn print_stats(label: &str, workers: usize, out_len: usize, elapsed_ms: f64, s: mibz2::direct_probe::ScalingStats) {
    let p2f_pct = if s.p2f_total > 0 { 100.0 * s.p2f_diff as f64 / s.p2f_total as f64 } else { 0.0 };
    let f2p_pct = if s.f2p_total > 0 { 100.0 * s.f2p_diff as f64 / s.f2p_total as f64 } else { 0.0 };
    let fast_pct = if s.p2f_total > 0 { 100.0 * s.fast_path as f64 / s.p2f_total as f64 } else { 0.0 };
    println!(
        "{label:14} w={workers:2} out={out_len:9} ms={elapsed_ms:7.2} | p2f_diff={p2f_pct:5.1}% ({}/{}) fast={fast_pct:4.1}% | f2p_diff={f2p_pct:5.1}% ({}/{}) | own={} steal={} | pkP={} pkH={} pkF={} bufs={} pkCapMB={:.2} diffCapMB={:.2} | notify={}/{} locks={} waits={} scopes={}",
        s.p2f_diff,
        s.p2f_total,
        s.f2p_diff,
        s.f2p_total,
        s.owner_hits,
        s.steals,
        s.peak_pending,
        s.peak_pending_heavy,
        s.peak_free,
        s.peak_live_buffers,
        s.peak_pending_cap_bytes as f64 / 1_048_576.0,
        s.sum_p2f_diff_cap_bytes as f64 / 1_048_576.0,
        s.notify_calls,
        s.notify_skipped,
        s.mutex_locks,
        s.waits,
        s.scope_waves,
    );
}

fn run_one(label: &str, enc: &[u8], expected: &[u8], workers: usize) {
    mibz2::direct_probe::reset_scaling_stats();
    let t0 = Instant::now();
    let (out, used_w) = mibz2::direct_probe::attempt(enc, workers).expect("direct attempt accepted");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let stats = mibz2::direct_probe::take_scaling_stats();
    assert_eq!(out.len(), expected.len(), "{label} w={workers} len mismatch");
    assert!(out == expected, "{label} w={workers} byte mismatch");
    let _ = used_w;
    print_stats(label, workers, out.len(), ms, stats);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");

    if mode == "cachegrind" {
        let blocks = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(16);
        let workers = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
        let (enc, raw) = build_wiki_corpus(blocks);
        run_one("cg_wiki", &enc, &raw, workers);
        return;
    }

    if mode == "wiki" || mode == "all" {
        let (enc, raw) = build_wiki_corpus(48);
        for w in [1, 2, 4, 8, 10] {
            run_one("wiki48", &enc, &raw, w);
        }
    }

    if mode == "text" || mode == "all" {
        let path = std::path::Path::new("research/composition-probes/whole-pool-parallel-copy/text-x8.bz2");
        if path.exists() {
            let enc = std::fs::read(path).unwrap();
            let raw = mibz2::decode(&enc).unwrap();
            for w in [1, 2, 4, 8, 10] {
                run_one("text_x8", &enc, &raw, w);
            }
        }
    }

    if mode == "stress" || mode == "all" {
        let (sh_enc, sh_raw) = build_slow_head_stress();
        for w in [1, 4, 10] {
            run_one("slow_head", &sh_enc, &sh_raw, w);
        }
        let (mx_enc, mx_raw) = build_mixed_edge_stress();
        for w in [1, 4, 10] {
            run_one("mixed_edge", &mx_enc, &mx_raw, w);
        }
        // Dense false-magic guardrail + malformed parity
        let dense = b"1AY&SY".repeat(16_384);
        assert!(mibz2::direct_probe::attempt(&dense.repeat(2), 10).is_none());
        let sample = bz2(&wiki_block(999, 1_500), 9);
        for i in [0, 3, 10, 50, sample.len() / 2, sample.len() - 2] {
            let mut bad = sample.clone();
            bad[i] ^= 0x55;
            let got = mibz2::direct_probe::attempt(&bad, 4);
            assert!(got.is_none(), "corrupted byte {i} unexpectedly accepted");
        }
        println!("stress malformed/dense_magic: OK");
    }
}
