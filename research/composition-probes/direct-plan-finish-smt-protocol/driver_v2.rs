use mibz2::candidate_smt_v2::{attempt_smt_v2, attempt_smt_v2_within, Protocol};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Instant;

fn bzip2(raw: &[u8], level: &str) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .arg(level)
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("bzip2 installed");
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        s.spawn(move || {
            let _ = stdin.write_all(raw);
        });
        child.wait_with_output().unwrap()
    });
    assert!(out.status.success());
    out.stdout
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn make_text(n: usize) -> Vec<u8> {
    let vocab = [
        "the ", "quick ", "brown ", "fox ", "jumps ", "over ", "lazy ", "dog\n",
        "alpha ", "beta ", "gamma ", "delta ", "epsilon ", "sigma ", "omega ", "vector ",
        "cache ", "sibling ", "finish ", "planner ", "block ", "offset ", "stream ", "decode\n",
    ];
    let mut out = Vec::with_capacity(n);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    while out.len() < n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(vocab[(x as usize) % vocab.len()].as_bytes());
    }
    out.truncate(n);
    out
}

fn make_records(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0u64;
    while out.len() < n {
        let s = format!(
            "{{\"id\":{i},\"name\":\"entity_{}\",\"score\":{},\"ok\":{}}}\n",
            i % 997,
            (i * 37) % 10000,
            i % 2 == 0
        );
        out.extend_from_slice(s.as_bytes());
        i += 1;
    }
    out.truncate(n);
    out
}

fn make_random(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut x = 0xdead_beef_cafe_babeu64;
    while out.len() < n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push((x >> 24) as u8);
    }
    out
}

fn make_pattern(n: usize) -> Vec<u8> {
    b"abcdefghij0123456789".iter().copied().cycle().take(n).collect()
}

fn make_runs(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut c = b'a';
    while out.len() < n {
        let len = 500 + ((c as usize) * 17) % 2000;
        out.extend(std::iter::repeat_n(c, len.min(n - out.len())));
        c = if c == b'z' { b'a' } else { c + 1 };
    }
    out
}

fn all_protocols() -> [Protocol; 5] {
    [
        Protocol::GlobalFifoStrict,
        Protocol::GlobalFifoElastic,
        Protocol::PeelLptElastic,
        Protocol::SiblingAffineElastic,
        Protocol::SiblingAffineSoloProtect,
    ]
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "verify".into());
    match cmd.as_str() {
        "verify" => run_verify(),
        "bench_residency" => run_bench_residency(),
        other => panic!("unknown cmd: {other}"),
    }
}

fn run_verify() {
    println!("=== 1. EXACTNESS PARITY ACROSS CORPORA, LEVELS, PROTOCOLS, tiny_fix ===");
    let text_big = make_text(1_900_000);
    let records = make_records(1_000_000);
    let random = make_random(400_000);
    let pattern = make_pattern(1_000_000);
    let runs = make_runs(1_200_000);

    // Interleaved concat mimicking Wikidata's .OOO.O.O.O tiny-block + large-block pattern
    let tiny_enc = bzip2(b"tiny_block_30_bytes_payload!!!", "-9");
    let big_enc = bzip2(&text_big[..900_000], "-9");
    let mut interleaved = Vec::new();
    for i in 0..8 {
        interleaved.extend_from_slice(&tiny_enc);
        if i % 2 == 0 {
            interleaved.extend_from_slice(&big_enc);
        }
    }

    let corpora: Vec<(&str, Vec<u8>)> = vec![
        ("text-1", bzip2(&text_big[..400_000], "-1")),
        ("text-5", bzip2(&text_big[..500_000], "-5")),
        ("text-9", bzip2(&text_big, "-9")),
        ("records-9", bzip2(&records, "-9")),
        ("random-9", bzip2(&random, "-9")),
        ("pattern-1", bzip2(&pattern, "-1")),
        ("runs-9", bzip2(&runs, "-9")),
        ("interleaved-tiny-big", interleaved.clone()),
    ];

    let mut checks = 0usize;
    for (name, enc) in &corpora {
        let ref_out = mibz2::decode_parallel(enc, 4).expect("reference decode");
        let ref_hash = fnv64(&ref_out);
        for proto in all_protocols() {
            for tiny_fix in [false, true] {
                for &(p, f, w) in &[(4, 2, 12), (4, 4, 16), (10, 6, 24)] {
                    let (got, st) = attempt_smt_v2(enc, p, f, w, proto, tiny_fix)
                        .unwrap_or_else(|| panic!("refused {name} {} tiny_fix={tiny_fix} ({p},{f},{w})", proto.as_str()));
                    assert_eq!(got.len(), ref_out.len(), "len mismatch {name} {}", proto.as_str());
                    assert_eq!(fnv64(&got), ref_hash, "hash mismatch {name} {}", proto.as_str());
                    assert_eq!(got, ref_out, "byte mismatch {name} {}", proto.as_str());
                    assert_eq!(st.out_bytes, ref_out.len());
                    checks += 1;
                }
            }
        }
        println!("  OK {name:22}: {} B, fnv64={ref_hash:016x} (30 configs exact)", ref_out.len());
    }
    println!("  Total exactness checks passed: {checks}");

    println!("\n=== 2. MULTI-EPOCH OUTPUT GROWTH (epochs >= 2, zero re-decode) ===");
    let mut growth_raw = make_text(450_000);
    growth_raw.extend(vec![b'x'; 3 << 20]);
    growth_raw.extend_from_slice(&make_text(25_000));
    let growth_enc = bzip2(&growth_raw, "-1");
    let growth_ref = mibz2::decode_parallel(&growth_enc, 4).unwrap();
    let mut g_checks = 0usize;
    for proto in all_protocols() {
        for tiny_fix in [false, true] {
            for reserve in [0, 1, 4096, growth_raw.len() / 2, growth_raw.len() - 1] {
                let (got, st) = attempt_smt_v2_within(
                    &growth_enc, 4, 4, 12, proto, tiny_fix, reserve, usize::MAX,
                ).unwrap_or_else(|| panic!("multi-epoch refused {} reserve={reserve}", proto.as_str()));
                assert_eq!(got, growth_ref, "multi-epoch mismatch {} reserve={reserve}", proto.as_str());
                assert!(st.epochs >= 2, "expected epochs>=2 for reserve={reserve}, got {}", st.epochs);
                g_checks += 1;
            }
            // Hard limit strictly below output must refuse whole; exact output must succeed.
            assert!(attempt_smt_v2_within(&growth_enc, 4, 4, 12, proto, tiny_fix, 4096, growth_raw.len() - 1).is_none());
            let (exact, _) = attempt_smt_v2_within(&growth_enc, 4, 4, 12, proto, tiny_fix, 4096, growth_raw.len())
                .expect("exact limit accepted");
            assert_eq!(exact, growth_ref);
        }
    }
    println!("  OK all {g_checks} multi-epoch growth + 20 hard-limit boundary checks exact");

    println!("\n=== 3. MALFORMED INPUT, CANCELLATION & NO EARLY-LENGTH CRC BYPASS ===");
    let sample_raw = make_text(250_000);
    let sample_enc = bzip2(&sample_raw, "-1");
    assert!(mibz2::decode_parallel(&[], 4).is_err());
    for proto in all_protocols() {
        for tiny_fix in [false, true] {
            // Empty & header-only
            assert!(attempt_smt_v2(&[], 4, 4, 12, proto, tiny_fix).is_none());
            assert!(attempt_smt_v2(b"BZh9", 4, 4, 12, proto, tiny_fix).is_none());
            // Truncations
            for cut in [1, 7, sample_enc.len() / 3, sample_enc.len() - 1] {
                assert!(attempt_smt_v2(&sample_enc[..sample_enc.len() - cut], 4, 4, 12, proto, tiny_fix).is_none());
            }
            // Bit flips in payload / headers (exact same file length!)
            for at in [10, sample_enc.len() / 4, sample_enc.len() / 2, sample_enc.len() - 6] {
                let mut bad = sample_enc.clone();
                bad[at] ^= 0x10;
                assert!(attempt_smt_v2(&bad, 4, 4, 12, proto, tiny_fix).is_none(), "accepted flip at {at}");
            }
            // Flip stored block CRC (bits right after the 48-bit block magic at byte 10..14 — exact same decoded length!)
            {
                let mut crc_bad = sample_enc.clone();
                crc_bad[11] ^= 0x01;
                assert!(attempt_smt_v2(&crc_bad, 4, 4, 12, proto, tiny_fix).is_none(), "CRC bypass detected!");
            }
            // Flip stream combined CRC (len-2 is always inside the 32-bit combined CRC, never padding)
            {
                let mut scrc_bad = sample_enc.clone();
                let idx = scrc_bad.len() - 2;
                scrc_bad[idx] ^= 0x01;
                assert!(mibz2::decode_parallel(&scrc_bad, 4).is_err(), "expected production to reject combined CRC flip");
                assert!(attempt_smt_v2(&scrc_bad, 4, 4, 12, proto, tiny_fix).is_none(), "combined CRC bypass detected!");
            }
            // Flip final byte bit 0 (padding bit in bit-aligned trailer): must match production parity
            {
                let mut pad_flip = sample_enc.clone();
                let last = pad_flip.len() - 1;
                pad_flip[last] ^= 0x01;
                let prod = mibz2::decode_parallel(&pad_flip, 4);
                let got = attempt_smt_v2(&pad_flip, 4, 4, 12, proto, tiny_fix);
                match (got, prod) {
                    (Some((g, _)), Ok(p)) => assert_eq!(g, p, "padding-bit flip byte mismatch"),
                    (None, _) => {} // refusing speculatively falls back to production with exact parity
                    (Some(_), Err(e)) => panic!("accepted input that production rejected: {e}"),
                }
            }
            // Trailing garbage
            {
                let mut trail = sample_enc.clone();
                trail.extend_from_slice(b"junk");
                assert!(attempt_smt_v2(&trail, 4, 4, 12, proto, tiny_fix).is_none());
            }
            // Dense false-magic bytes
            {
                let mut fm = Vec::new();
                for _ in 0..1000 {
                    fm.extend_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x00, 0x00]);
                }
                assert!(attempt_smt_v2(&fm, 4, 4, 12, proto, tiny_fix).is_none());
            }
        }
    }
    // Repeated cancellation stress with 10P+6F
    let mut crc_bad = interleaved;
    let crc_len = crc_bad.len();
    crc_bad[crc_len - 2] ^= 0x01;
    for _ in 0..20 {
        assert!(attempt_smt_v2(&crc_bad, 10, 6, 24, Protocol::SiblingAffineElastic, true).is_none());
    }
    println!("  OK all malformed, stored-CRC, combined-CRC, false-magic, trailing-garbage, and 20x 10P+6F cancel checks passed (zero bypass, zero deadlock)");
}

fn run_bench_residency() {
    println!("=== VM-ONLY PROTOCOL & BUFFER-RESIDENCY MICRO-BENCH (4 vCPU, NO SMT) ===");
    println!("NOTE: Wall times are VM-only sanity checks; NOT i9-10900K SMT speedups.");
    // Build a 64-Open + 64-tiny interleaved stream mimicking Wikidata's .OOO.O.O.O structure
    let raw = make_text(900_000);
    let big_enc = bzip2(&raw, "-9");
    let tiny_enc = bzip2(b"x=12345;y=67890;z=abcde;w=fghij", "-9");
    let mut stream = Vec::new();
    for _ in 0..64 {
        stream.extend_from_slice(&tiny_enc);
        stream.extend_from_slice(&big_enc);
    }
    let ref_out = mibz2::decode_parallel(&stream, 4).unwrap();
    let ref_hash = fnv64(&ref_out);
    println!("Corpus: 128 interleaved blocks (64 Open + 64 tiny), compressed={} KiB, out={} MiB, fnv64={ref_hash:016x}",
        stream.len() / 1024, ref_out.len() / (1024 * 1024));
    println!(
        "{:28} {:5} {:3} | {:7} | {:6} {:5} {:6} {:6} | {:6} {:6} {:6} {:6}",
        "protocol", "tfix", "W", "wall_ms", "locks", "inlin", "same", "cross", "pkUsed", "pkPCap", "mxFree", "freePC"
    );
    for &(proto, tiny_fix, w) in &[
        (Protocol::GlobalFifoStrict, false, 24),
        (Protocol::GlobalFifoStrict, true, 24),
        (Protocol::GlobalFifoElastic, false, 24),
        (Protocol::GlobalFifoElastic, true, 24),
        (Protocol::PeelLptElastic, true, 24),
        (Protocol::SiblingAffineElastic, true, 12),
        (Protocol::SiblingAffineElastic, true, 24),
        (Protocol::SiblingAffineElastic, true, 40),
        (Protocol::SiblingAffineSoloProtect, true, 24),
    ] {
        let mut best_ms = f64::MAX;
        let mut last_st = None;
        for _ in 0..3 {
            let t0 = Instant::now();
            let (out, st) = attempt_smt_v2(&stream, 3, 2, w, proto, tiny_fix).unwrap();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(fnv64(&out), ref_hash);
            if ms < best_ms {
                best_ms = ms;
            }
            last_st = Some(st);
        }
        let st = last_st.unwrap();
        println!(
            "{:28} {:5} {:3} | {:7.2} | {:6} {:5} {:6} {:6} | {:5.2}M {:5.2}M {:6} {:5.2}M",
            proto.as_str(),
            tiny_fix,
            w,
            best_ms,
            st.locks,
            st.inline_tiny_finishes,
            st.same_core_handoffs,
            st.cross_core_handoffs,
            st.peak_live_used_bytes as f64 / 1048576.0,
            st.peak_live_pre_cap_bytes as f64 / 1048576.0,
            st.max_free_bufs,
            st.max_free_pre_cap_sum as f64 / 1048576.0,
        );
    }
}
