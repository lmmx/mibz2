//! Correctness, multi-epoch growth, cancellation, malformed-error parity, and
//! deadlock-stress driver for `candidate_paired` (`#![forbid(unsafe_code)]`).
use mibz2::candidate_paired::{attempt_paired_split, PairConfig, PairMode, RecyclePolicy};
use std::io::Write;
use std::process::{Command, Stdio};

fn bzip2_encode(raw: &[u8], flag: &str) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .args([flag, "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    let mut stdin = child.stdin.take().expect("stdin");
    let out = std::thread::scope(|scope| {
        let writer = scope.spawn(move || {
            stdin.write_all(raw).expect("write bzip2");
            drop(stdin);
        });
        let out = child.wait_with_output().expect("wait bzip2");
        writer.join().expect("stdin thread");
        out
    });
    assert!(out.status.success(), "bzip2 failed");
    out.stdout
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn make_xml_corpus(blocks: usize, seed0: u64) -> Vec<u8> {
    let mut raw = Vec::with_capacity(blocks * 900_000);
    let mut seed = seed0;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut i = 0usize;
    while raw.len() < blocks * 900_000 {
        let id = next_u64() % 99_999_999;
        let ns = (next_u64() % 12) as u32;
        let rev = next_u64() % 2_000_000_000;
        let val = next_u64() % 999_983;
        let line = format!(
            "  <page>\n    <title>Q{id}</title>\n    <ns>{ns}</ns>\n    <id>{rev}</id>\n    <revision><text bytes=\"64\">{{\"id\":\"Q{id}\",\"rank\":\"normal\",\"val\":{val},\"n\":{i}}}</text></revision>\n  </page>\n"
        );
        raw.extend_from_slice(line.as_bytes());
        i += 1;
    }
    raw
}

fn make_interleaved_stream() -> (Vec<u8>, Vec<u8>) {
    let mut enc = Vec::new();
    let mut want = Vec::new();
    let xml = make_xml_corpus(4, 0x1234_5678_9abc_def1);
    let tiny1 = b"tiny block one\n".to_vec();
    let tiny2 = b"".to_vec();
    let tiny3 = b"second tiny block payload!!".to_vec();
    let mut text = Vec::new();
    for i in 0..40_000 {
        text.extend_from_slice(format!("line {i}: quick brown fox jumps over the lazy dog\n").as_bytes());
    }
    let mut rnd = Vec::with_capacity(400_000);
    let mut s = 0xfeed_face_cafe_beefu64;
    for _ in 0..400_000 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        rnd.push(s as u8);
    }
    let runs = vec![b'A'; 600_000];
    let pattern = b"ABCD1234xyzw".repeat(50_000);

    // Concat: tiny, big XML (Open), tiny, empty, text (-1), tiny, random (-5), runs (-9), pattern (-1), big XML (-9)
    let parts: Vec<(&[u8], &str)> = vec![
        (&tiny1, "-9"),
        (&xml, "-9"),
        (&tiny2, "-9"),
        (&tiny3, "-3"),
        (&text, "-1"),
        (&tiny1, "-1"),
        (&rnd, "-5"),
        (&runs, "-9"),
        (&pattern, "-1"),
        (&xml[..1_200_000], "-9"),
    ];
    for (p, lvl) in parts {
        enc.extend_from_slice(&bzip2_encode(p, lvl));
        want.extend_from_slice(p);
    }
    (enc, want)
}

fn check_exact(name: &str, enc: &[u8], want: &[u8], cfg: PairConfig) {
    let pub_out = mibz2::decode_parallel(enc, cfg.plan_workers).expect("public decode_parallel ok");
    assert_eq!(pub_out.len(), want.len(), "{name}: pub len mismatch");
    assert_eq!(fnv64(&pub_out), fnv64(want), "{name}: pub hash mismatch");
    let (got, stats) = attempt_paired_split(enc, cfg)
        .unwrap_or_else(|| panic!("{name}: attempt_paired_split returned None for valid input (cfg={cfg:?})"));
    assert_eq!(got.len(), want.len(), "{name}: len mismatch");
    assert_eq!(got, want, "{name}: byte mismatch");
    if cfg.first_reserve < want.len() && want.len() > 100_000 {
        assert!(
            stats.epochs >= 2,
            "{name}: expected multi-epoch growth (first_reserve={}, want={}), got epochs={}",
            cfg.first_reserve,
            want.len(),
            stats.epochs
        );
    }
    println!(
        "  OK {name}: {}B epochs={} same={} stolen={} inline_tiny={} elastic={} open_same={} open_stolen={} peak_blk={} peak_live={}KiB peak_precap={}KiB",
        got.len(),
        stats.epochs,
        stats.same_owner_finishes,
        stats.stolen_finishes,
        stats.inline_tiny_finishes,
        stats.elastic_finishes,
        stats.open_same_owner,
        stats.open_stolen,
        stats.peak_pending_blocks,
        stats.peak_pending_bytes / 1024,
        stats.peak_pre_cap_bytes / 1024,
    );
}

fn main() {
    println!("=== Building test corpora ===");
    let (inter_enc, inter_want) = make_interleaved_stream();
    println!("  interleaved: enc={}B out={}B", inter_enc.len(), inter_want.len());

    let xml_big = make_xml_corpus(8, 0x9e37_79b9_7f4a_7c15);
    let xml_big_enc = bzip2_encode(&xml_big, "-9");
    println!("  xml_big: enc={}B out={}B", xml_big_enc.len(), xml_big.len());

    println!("\n=== 1. Config matrix parity (modes, elastic, inline_tiny, recycle, P/F/W) ===");
    let configs = [
        ("paired_4p2f_el_tiny_sh", PairConfig { plan_workers: 4, finish_workers: 2, window: 12, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("paired_4p4f_st_tiny_sh", PairConfig { plan_workers: 4, finish_workers: 4, window: 12, mode: PairMode::SiblingPaired, elastic: false, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("paired_4p4f_el_notiny_ow", PairConfig { plan_workers: 4, finish_workers: 4, window: 12, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: false, recycle: RecyclePolicy::OwnerLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("global_4p2f_el_notiny_sh", PairConfig { plan_workers: 4, finish_workers: 2, window: 12, mode: PairMode::GlobalFifo, elastic: true, inline_tiny: false, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("global_4p6f_st_tiny_sh", PairConfig { plan_workers: 4, finish_workers: 6, window: 8, mode: PairMode::GlobalFifo, elastic: false, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("paired_1p1f_st_tiny_sh", PairConfig { plan_workers: 1, finish_workers: 1, window: 4, mode: PairMode::SiblingPaired, elastic: false, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("paired_2p3f_el_tiny_sh", PairConfig { plan_workers: 2, finish_workers: 3, window: 2, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ("paired_10p6f_el_tiny_sh", PairConfig { plan_workers: 10, finish_workers: 6, window: 40, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
    ];
    for (name, cfg) in configs {
        check_exact(&format!("inter/{name}"), &inter_enc, &inter_want, cfg);
    }
    check_exact(
        "xml_big/paired_4p4f_el_tiny_sh",
        &xml_big_enc,
        &xml_big,
        PairConfig { plan_workers: 4, finish_workers: 4, window: 16, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX },
    );

    println!("\n=== 2. Multi-epoch output growth recovery (forced tiny first_reserve!) ===");
    for (label, resv) in [("64KiB", 64 << 10), ("512KiB", 512 << 10), ("1.5MiB", 1536 << 10), ("3MiB", 3 << 20)] {
        for (mode_name, mode, elastic, inline_tiny) in [
            ("paired_el_tiny", PairMode::SiblingPaired, true, true),
            ("paired_st_notiny", PairMode::SiblingPaired, false, false),
            ("global_st_tiny", PairMode::GlobalFifo, false, true),
        ] {
            let cfg = PairConfig {
                plan_workers: 4,
                finish_workers: 3,
                window: 10,
                mode,
                elastic,
                inline_tiny,
                recycle: RecyclePolicy::SharedLifo,
                bound_assigned: true, first_reserve: resv,
                limit: usize::MAX,
            };
            check_exact(&format!("growth_{label}/{mode_name}"), &inter_enc, &inter_want, cfg);
        }
    }

    println!("\n=== 3. Cancellation, malformed, CRC mismatch, false magic, and limit parity ===");
    let bad_cfg = PairConfig {
        plan_workers: 4,
        finish_workers: 4,
        window: 8,
        mode: PairMode::SiblingPaired,
        elastic: true,
        inline_tiny: true,
        recycle: RecyclePolicy::SharedLifo,
        bound_assigned: true, first_reserve: 256 << 10,
        limit: usize::MAX,
    };
    let mut bad_cases: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), vec![]),
        ("header_only".into(), b"BZh9".to_vec()),
        ("trunc_1".into(), inter_enc[..inter_enc.len() - 1].to_vec()),
        ("trunc_half".into(), inter_enc[..inter_enc.len() / 2].to_vec()),
        ("dense_false_magic".into(), b"1AY&SY".repeat(17_000)),
        ("trailing_garbage".into(), { let mut v = inter_enc.clone(); v.extend_from_slice(b"GARB"); v }),
    ];
    // Bit flips in header, mid-stream, block CRC, combined CRC
    for frac in [0.0001, 0.05, 0.35, 0.70, 0.9999] {
        let mut v = inter_enc.clone();
        let pos = ((v.len() as f64) * frac) as usize;
        let pos = pos.min(v.len() - 1);
        v[pos] ^= 0x55;
        bad_cases.push((format!("flip_{pos}"), v));
    }
    // Flip inside exact combined CRC (last 4 bytes) and near first block end
    let mut flip_tail = inter_enc.clone();
    let flen = flip_tail.len();
    flip_tail[flen - 2] ^= 0x01;
    bad_cases.push(("flip_combined_crc".into(), flip_tail));

    for (name, bad) in bad_cases {
        let pub_res = mibz2::decode_parallel(&bad, 4);
        let cand_res = attempt_paired_split(&bad, bad_cfg);
        assert!(pub_res.is_err(), "{name}: expected public decode_parallel Err");
        assert!(cand_res.is_none(), "{name}: expected candidate None (no early-length CRC bypass / strict parity)");
        println!("  OK refused {name}");
    }
    // Hard output limit refusal (must return None cleanly with no deadlock or partial write leak)
    let lim_cfg = PairConfig { limit: 100_000, ..bad_cfg };
    assert!(attempt_paired_split(&inter_enc, lim_cfg).is_none(), "limit overflow must return None");
    println!("  OK refused hard_limit_100KB");
    // Multi-epoch error (valid prefix fits first_reserve, corrupt byte is in epoch 2!)
    let mut late_corrupt = inter_enc.clone();
    let late_idx = late_corrupt.len() * 3 / 4;
    late_corrupt[late_idx] ^= 0x80;
    assert!(mibz2::decode_parallel(&late_corrupt, 4).is_err());
    assert!(attempt_paired_split(&late_corrupt, bad_cfg).is_none());
    println!("  OK refused multi_epoch_late_corrupt");

    println!("\n=== 4. Deadlock / race stress across 64 randomized configurations ===");
    let mut rng = 0xdead_beef_1234_5678u64;
    let mut r = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for iter in 0..64 {
        let p = 1 + (r() as usize % 6);
        let f = 1 + (r() as usize % 6);
        let w = 1 + (r() as usize % 20);
        let mode = if r() % 2 == 0 { PairMode::SiblingPaired } else { PairMode::GlobalFifo };
        let elastic = r() % 2 == 0;
        let inline_tiny = r() % 2 == 0;
        let recycle = if r() % 2 == 0 { RecyclePolicy::SharedLifo } else { RecyclePolicy::OwnerLifo };
        let first_reserve = match r() % 4 {
            0 => 128 << 10,
            1 => 1 << 20,
            2 => 3 << 20,
            _ => 1 << 30,
        };
        let cfg = PairConfig {
            plan_workers: p,
            finish_workers: f,
            window: w,
            mode,
            elastic,
            inline_tiny,
            recycle,
            bound_assigned: r() % 2 == 0,
            first_reserve,
            limit: usize::MAX,
        };
        let (got, _stats) = attempt_paired_split(&inter_enc, cfg)
            .unwrap_or_else(|| panic!("stress iter {iter} returned None: {cfg:?}"));
        assert_eq!(got, inter_want, "stress iter {iter} byte mismatch: {cfg:?}");
    }
    println!("  OK 64/64 randomized stress iterations exact & deadlock-free");

    // 5. Optional external corpus verification if passed via argv
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 {
        let path = &args[1];
        let data = std::fs::read(path).expect("read corpus");
        let want = mibz2::decode_parallel(&data, 4).expect("decode_parallel corpus");
        for (label, cfg) in [
            ("ext_paired_4p2f_tiny", PairConfig { plan_workers: 4, finish_workers: 2, window: 16, mode: PairMode::SiblingPaired, elastic: true, inline_tiny: true, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
            ("ext_paired_4p4f_st_notiny", PairConfig { plan_workers: 4, finish_workers: 4, window: 16, mode: PairMode::SiblingPaired, elastic: false, inline_tiny: false, recycle: RecyclePolicy::SharedLifo, bound_assigned: true, first_reserve: 1 << 30, limit: usize::MAX }),
        ] {
            check_exact(label, &data, &want, cfg);
        }
    }

    println!("\nALL CANDIDATE_PAIRED CHECKS PASSED.");
}
