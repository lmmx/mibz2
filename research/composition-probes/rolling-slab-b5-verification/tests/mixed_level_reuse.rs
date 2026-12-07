//! Independent B5 verification of #2398 at cd35284c (flag 2026-12-02-rolling-slab-column-reserve).
//!
//! Written without reusing the repair's generators. The repair's regression fixes one
//! level-1 -> level-2 transition; this sweep draws seeded multi-stream files whose levels rise
//! and fall arbitrarily (so a worker's reused `ll` scratch meets every capacity/limit ratio),
//! with block contents chosen to put long first-chunk runs, ColumnDirect entry, Open admission
//! and bails in varied orders. Every registered direct-MTF arm is decoded sequentially (AVX2 and
//! scalar twin) and in parallel (worker scratch reused across blocks), and compared byte-exactly
//! with the input and `mibz2::decode`. A malformed sweep then truncates and bit-flips the same
//! files and requires success-status and byte parity with shipped decoding wherever shipped
//! decoding succeeds, and no panic anywhere. Run under AddressSanitizer for the raw writes.

use direct_mtf_rolling_slab_open::pipeline::{
    decode_parallel_vec, decode_seq, decode_seq_scalar, BlockEngine, MagicFinder,
};
use direct_mtf_rolling_slab_open::REGISTERED_ARMS;
use fused_scan_mtf::corpora::bzip2_compress;
use std::panic::{catch_unwind, AssertUnwindSafe};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One block's raw content for `level`, sized to fill most of a block (< 100k * level bytes).
fn block_content(r: &mut Rng, level: u8) -> Vec<u8> {
    let cap = 100_000usize * level as usize;
    let target = cap / 2 + r.below((cap / 2) as u64 - 20_000) as usize;
    let mut raw = Vec::with_capacity(target);
    match r.below(5) {
        // Periodic low-byte prefix covering more rows than any smaller level's capacity, then
        // high-entropy symbols: long first-chunk runs in ColumnDirect.
        0 => {
            let period = 1 + r.below(24) as usize;
            let prefix = (target * (6 + r.below(4) as usize)) / 10;
            raw.extend((0..prefix).map(|i| 1 + (i % period) as u8));
            while raw.len() < target {
                raw.push(0x80 | (r.next() as u8 & 0x7f));
            }
        }
        // High-entropy, small or large alphabet (ColumnDirect / bails).
        1 => {
            let alpha = [2u64, 4, 16, 64, 128, 256][r.below(6) as usize];
            while raw.len() < target {
                raw.push(r.below(alpha) as u8);
            }
        }
        // Run-heavy (Open admission, thick runs, slow bridge).
        2 => {
            while raw.len() < target {
                let b = r.below(8) as u8;
                let run = match r.below(4) {
                    0 => 1,
                    1 => 2 + r.below(15) as usize,
                    2 => 17 + r.below(200) as usize,
                    _ => 1000 + r.below(5000) as usize,
                };
                let take = run.min(target - raw.len());
                raw.resize(raw.len() + take, b);
            }
        }
        // Text-like words (Open, thin runs on the Slot4 fast path).
        3 => {
            const W: [&[u8]; 12] = [
                b"the ", b"of ", b"and ", b"block ", b"decoder ", b"run ", b"slab ", b"open ",
                b"rolling ", b"column ", b"\n", b"capacity ",
            ];
            while raw.len() < target {
                raw.extend_from_slice(W[r.below(W.len() as u64) as usize]);
            }
            raw.truncate(target);
        }
        // A single byte (one maximal run per block).
        _ => raw.resize(target, r.below(256) as u8),
    }
    raw
}

fn direct_arms() -> Vec<(&'static str, BlockEngine)> {
    REGISTERED_ARMS
        .iter()
        .filter(|(_, c)| c.direct_mtf)
        .map(|&(n, c)| (n, BlockEngine::FusedStream(c)))
        .collect()
}

fn build_files() -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let mut r = Rng(0x6233_3938_7265_7669); // "b2398revi"
    let mut files = Vec::new();
    for f in 0..10 {
        let n_streams = 2 + r.below(4) as usize;
        let mut levels: Vec<u8> = (0..n_streams).map(|_| 1 + r.below(9) as u8).collect();
        // Force at least one small -> large transition per file.
        if levels.windows(2).all(|w| w[0] >= w[1]) {
            levels.sort_unstable();
            if levels[0] == levels[n_streams - 1] {
                levels[0] = 1;
                levels[n_streams - 1] = 9;
            }
        }
        let mut raw = Vec::new();
        let mut bz2 = Vec::new();
        for &lv in &levels {
            let b = block_content(&mut r, lv);
            bz2.extend_from_slice(&bzip2_compress(&b, lv));
            raw.extend_from_slice(&b);
        }
        files.push((format!("file{f} levels {levels:?}"), raw, bz2));
    }
    files
}

#[test]
fn mixed_level_multistream_scratch_reuse_is_exact() {
    let arms = direct_arms();
    assert!(!arms.is_empty());
    let files = build_files();
    let mut checked = 0usize;
    for (name, raw, bz2) in &files {
        assert!(mibz2::decode(bz2).expect("shipped") == *raw, "{name}: shipped mismatch");
        for (arm, eng) in &arms {
            let (a, _) = decode_seq(bz2, *eng).unwrap_or_else(|e| panic!("{arm} {name}: {e:?}"));
            assert!(a == *raw, "{arm} {name}: avx2 seq mismatch");
            let (s, _) =
                decode_seq_scalar(bz2, *eng).unwrap_or_else(|e| panic!("{arm} {name}: {e:?}"));
            assert!(s == *raw, "{arm} {name}: scalar seq mismatch");
            for t in [1usize, 2, 3] {
                let (p, _) = decode_parallel_vec(bz2, t, *eng, MagicFinder::SafeF4)
                    .unwrap_or_else(|e| panic!("{arm} {name} t={t}: {e:?}"));
                assert!(p == *raw, "{arm} {name} t={t}: parallel mismatch");
            }
            checked += 1;
        }
    }
    eprintln!("mixed-level: {} files x {} arms = {checked} exact", files.len(), arms.len());
}

#[test]
fn malformed_sweep_no_panic_and_success_parity() {
    let arms = direct_arms();
    let files = build_files();
    let mut r = Rng(0x6d61_6c66_6f72_6d64);
    let (mut cases, mut ship_ok, mut both_err, mut panics) = (0usize, 0usize, 0usize, 0usize);
    let mut divergent: Vec<String> = Vec::new();
    for (name, _raw, bz2) in files.iter().take(6) {
        let mut variants: Vec<(String, Vec<u8>)> = Vec::new();
        for _ in 0..12 {
            let cut = 4 + r.below(bz2.len() as u64 - 4) as usize;
            variants.push((format!("trunc@{cut}"), bz2[..cut].to_vec()));
        }
        for _ in 0..24 {
            let mut v = bz2.clone();
            let bit = r.below(v.len() as u64 * 8) as usize;
            v[bit / 8] ^= 1 << (bit % 8);
            variants.push((format!("flip@{bit}"), v));
        }
        for (vn, v) in &variants {
            let want = mibz2::decode(v);
            for (arm, eng) in &arms {
                cases += 1;
                let got = catch_unwind(AssertUnwindSafe(|| {
                    (decode_seq(v, *eng), decode_seq_scalar(v, *eng))
                }));
                let Ok((ga, gs)) = got else {
                    panics += 1;
                    divergent.push(format!("PANIC {arm} {name} {vn}"));
                    continue;
                };
                match &want {
                    Ok(w) => {
                        ship_ok += 1;
                        let ok_a = matches!(&ga, Ok((o, _)) if o == w);
                        let ok_s = matches!(&gs, Ok((o, _)) if o == w);
                        if !(ok_a && ok_s) {
                            divergent.push(format!("{arm} {name} {vn}: shipped Ok, research differs"));
                        }
                    }
                    Err(_) => {
                        if ga.is_ok() || gs.is_ok() {
                            divergent.push(format!("{arm} {name} {vn}: shipped Err, research Ok"));
                        } else {
                            both_err += 1;
                        }
                    }
                }
            }
        }
    }
    eprintln!(
        "malformed: {cases} arm-cases, shipped-ok {ship_ok}, both-err {both_err}, panics {panics}, divergent {}",
        divergent.len()
    );
    for d in divergent.iter().take(40) {
        eprintln!("  {d}");
    }
    assert_eq!(panics, 0, "panics on malformed input");
    assert!(divergent.is_empty(), "success-status or byte divergence on malformed input");
}
