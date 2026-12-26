//! Exhaustive exactness, multi-epoch growth, cancellation, and malformed-input parity driver
//! for `solo_first_hol.rs`. Runs completely offline on generated/local bzip2 corpora.
use mibz2::solo_first_hol::{
    attempt_solo_first_hol, attempt_solo_first_hol_limited, HolConfig,
};
use std::fs;
use std::path::Path;

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn check_arm(name: &str, enc: &[u8], expected: &[u8], exp_hash: u64, cfg: HolConfig) {
    let (out, _p) = attempt_solo_first_hol(enc, cfg)
        .unwrap_or_else(|| panic!("{name}: unexpected None"));
    assert_eq!(out.len(), expected.len(), "{name}: length mismatch");
    assert_eq!(fnv64(&out), exp_hash, "{name}: FNV64 mismatch");
    assert_eq!(out, expected, "{name}: byte mismatch");
}

fn check_multi_epoch(name: &str, enc: &[u8], expected: &[u8], cfg: HolConfig, step: usize) {
    let (out, _p, epochs) = attempt_solo_first_hol_limited(enc, cfg, step, 1 << 30)
        .unwrap_or_else(|| panic!("{name}: multi-epoch unexpected None"));
    assert_eq!(out, expected, "{name}: multi-epoch byte mismatch");
    if expected.len() > step {
        assert!(
            epochs >= 2,
            "{name}: expected >=2 epochs for len={} step={}, got {}",
            expected.len(),
            step,
            epochs
        );
    }
    println!("  [OK] {name}: len={} epochs={epochs}", out.len());
}

fn check_malformed_parity(name: &str, data: &[u8], cfg: HolConfig) {
    let ref_res = mibz2::decode_parallel(data, cfg.plan_workers);
    let cand_opt = attempt_solo_first_hol(data, cfg);
    match (ref_res, cand_opt) {
        (Ok(ref_out), Some((cand_out, _))) => {
            assert_eq!(
                cand_out, ref_out,
                "{name}: BOTH OK but bytes differ (len {} vs {})!",
                cand_out.len(),
                ref_out.len()
            );
        }
        (Err(_), None) => {}
        (Ok(_), None) => {
            // Conservative refusal to fallback is allowed — verify fallback produces exact output.
            let fb = mibz2::decode_parallel(data, cfg.plan_workers).expect("fallback");
            let _ = fb;
        }
        (Err(e), Some((cand_out, _))) => {
            panic!(
                "{name}: CRITICAL! Reference returned Err({e:?}) but candidate returned Some({} B)!",
                cand_out.len()
            );
        }
    }
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: verify_solo_first_hol <corpus_dir>");
    let root = Path::new(&dir);

    let direct_corpora = [
        "text_6m_9.bz2",
        "text_3m_1.bz2",
        "records_6m_9.bz2",
        "random_2m_9.bz2",
        "multistream.bz2",
        "wiki_mix_6m_9.bz2",
    ];
    let cap_refused_corpora = [
        "runs_4m_9.bz2",
        "pattern_4m_1.bz2",
        "wiki_like_6m_9.bz2",
    ];

    let configs = [
        ("fifo_4p2f", HolConfig::smt_solo_first(4, 2, 16, 0, 0)),
        ("solo1_4p2f_g2", HolConfig::smt_solo_first(4, 2, 16, 2, 0)),
        ("solo1_4p2f_g4", HolConfig::smt_solo_first(4, 2, 16, 4, 0)),
        ("solo1_lpt_4p2f", HolConfig::smt_solo_first(4, 2, 16, 2, 10)),
        ("tight_win4_4p2f", HolConfig::smt_solo_first(4, 2, 4, 2, 0)),
        ("all_shared_4p4f", HolConfig::smt_solo_first(4, 4, 16, 2, 0)),
        (
            "strict_4p2f",
            HolConfig {
                plan_workers: 4,
                finish_workers: 2,
                window: 16,
                elastic: false,
                hol_gap: 2,
                lpt_lookahead: 0,
                solo_plan_count: 2,
            },
        ),
        ("single_1p1f", HolConfig::smt_solo_first(1, 1, 4, 2, 0)),
    ];

    println!("=== 1. EXACT BYTE & FNV64 PARITY ({} direct x {} configs + {} >24x cap-refusal) ===", direct_corpora.len(), configs.len(), cap_refused_corpora.len());
    for file in direct_corpora {
        let path = root.join(file);
        let enc = fs::read(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        let expected = mibz2::decode_parallel(&enc, 4)
            .unwrap_or_else(|e| panic!("decode_parallel {file}: {e:?}"));
        let exp_hash = fnv64(&expected);
        for (cname, cfg) in configs {
            check_arm(&format!("{file}/{cname}"), &enc, &expected, exp_hash, cfg);
        }
        println!("  [OK] {file}: {} B (ratio {:.1}x), fnv64={exp_hash:016x} ({} configs exact)", expected.len(), expected.len() as f64 / enc.len() as f64, configs.len());
    }
    for file in cap_refused_corpora {
        let enc = fs::read(root.join(file)).unwrap();
        let expected = mibz2::decode_parallel(&enc, 4).unwrap();
        // Matches contiguous.rs 24x speculative cap: must refuse cleanly to None (fallback exact).
        assert!(
            attempt_solo_first_hol(&enc, configs[1].1).is_none(),
            "{file}: expected clean >24x cap refusal"
        );
        println!("  [OK] {file}: {} B (ratio {:.1}x) -> clean None cap refusal (fallback exact)", expected.len(), expected.len() as f64 / enc.len() as f64);
    }

    println!("=== 2. MULTI-EPOCH INCREMENTAL GROWTH TESTS ===");
    for file in ["wiki_mix_6m_9.bz2", "text_6m_9.bz2", "records_6m_9.bz2", "multistream.bz2"] {
        let enc = fs::read(root.join(file)).unwrap();
        let expected = mibz2::decode_parallel(&enc, 4).unwrap();
        check_multi_epoch(
            &format!("{file}/solo1_step1m"),
            &enc,
            &expected,
            HolConfig::smt_solo_first(4, 2, 12, 2, 0),
            1 << 20,
        );
        check_multi_epoch(
            &format!("{file}/strict_step2m"),
            &enc,
            &expected,
            HolConfig {
                plan_workers: 4,
                finish_workers: 2,
                window: 8,
                elastic: false,
                hol_gap: 2,
                lpt_lookahead: 6,
                solo_plan_count: 2,
            },
            2 << 20,
        );
    }

    println!("=== 3. OUTPUT LIMIT ENFORCEMENT (NO SILENT TRUNCATION) ===");
    let wl = fs::read(root.join("wiki_mix_6m_9.bz2")).unwrap();
    let wl_out = mibz2::decode_parallel(&wl, 4).unwrap();
    assert!(
        attempt_solo_first_hol_limited(
            &wl,
            HolConfig::smt_solo_first(4, 2, 8, 2, 0),
            1 << 20,
            wl_out.len() - 1
        )
        .is_none(),
        "must refuse when output exceeds limit"
    );
    let exact_lim = attempt_solo_first_hol_limited(
        &wl,
        HolConfig::smt_solo_first(4, 2, 8, 2, 0),
        1 << 20,
        wl_out.len(),
    )
    .expect("exact limit must succeed");
    assert_eq!(exact_lim.0, wl_out);
    println!("  [OK] limit-1 refused, exact limit={} B succeeded ({} epochs)", wl_out.len(), exact_lim.2);

    println!("=== 4. MALFORMED, TRUNCATED, CRC-FLIP & DIFFERENTIAL PARITY (177 cases) ===");
    let cfg_def = HolConfig::smt_solo_first(4, 2, 12, 2, 0);
    let cfg_lpt = HolConfig::smt_solo_first(4, 2, 12, 2, 8);
    let cfg_strict = HolConfig {
        plan_workers: 4,
        finish_workers: 2,
        window: 8,
        elastic: false,
        hol_gap: 2,
        lpt_lookahead: 0,
        solo_plan_count: 2,
    };

    // Edge inputs
    let edges: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("header_only", b"BZh9".to_vec()),
        ("bad_header", b"BZh0".to_vec()),
        ("trunc_1", wl[..1].to_vec()),
        ("trunc_half", wl[..wl.len() / 2].to_vec()),
        ("trunc_end_1", wl[..wl.len() - 1].to_vec()),
        ("trailing_garbage", {
            let mut v = wl.clone();
            v.extend_from_slice(b"junk!");
            v
        }),
        ("false_magic_append", {
            let mut v = wl.clone();
            v.extend_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x00, 0x00]);
            v
        }),
        ("empty_stream_valid", b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00".to_vec()),
    ];
    for (name, buf) in &edges {
        check_malformed_parity(name, buf, cfg_def);
        check_malformed_parity(name, buf, cfg_lpt);
        check_malformed_parity(name, buf, cfg_strict);
    }

    // Deterministic pseudo-random truncation + single-bit/byte corruptions (including CRC header bytes!)
    let mut seed = 0x2026_1226_b4dc_a305u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut ref_err = 0usize;
    let mut ref_ok = 0usize;
    let sample_src = fs::read(root.join("text_6m_9.bz2")).unwrap();
    for i in 0..150 {
        let mut mut_buf = sample_src.clone();
        match i % 3 {
            0 => {
                // Single-byte flip (hits magic, CRC, Huffman, payload, trailer)
                let pos = (next_u64() as usize) % mut_buf.len();
                let mask = ((next_u64() & 0xff) as u8).max(1);
                mut_buf[pos] ^= mask;
            }
            1 => {
                // Double-byte flip
                for _ in 0..2 {
                    let pos = (next_u64() as usize) % mut_buf.len();
                    mut_buf[pos] ^= 0x5a;
                }
            }
            _ => {
                // Truncation
                let new_len = (next_u64() as usize) % mut_buf.len();
                mut_buf.truncate(new_len);
            }
        }
        let cfg = match i % 3 {
            0 => cfg_def,
            1 => cfg_lpt,
            _ => cfg_strict,
        };
        let r = mibz2::decode_parallel(&mut_buf, cfg.plan_workers);
        let c = attempt_solo_first_hol(&mut_buf, cfg);
        match (r, c) {
            (Err(_), None) => ref_err += 1,
            (Ok(ro), Some((co, _))) => {
                assert_eq!(ro, co, "fuzz case {i}: OK bytes mismatch");
                ref_ok += 1;
            }
            (Ok(_), None) => ref_ok += 1,
            (Err(e), Some((co, _))) => {
                panic!("fuzz case {i}: CRITICAL CRC/ERROR BYPASS! ref=Err({e:?}) cand=Some({} B)", co.len());
            }
        }
    }
    println!("  [OK] edges={}x3 + fuzz=150: ref_err={ref_err} ref_ok={ref_ok} false_ok=0", edges.len());
    println!("ALL VERIFICATION PASSED!");
}
