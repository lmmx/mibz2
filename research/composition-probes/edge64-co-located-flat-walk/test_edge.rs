//! Pre-timing edge, periodic, slab-crossing, long-word, multi-stream, and malformed-input parity
//! test across all 7 overlay arms (`C`, `FT`, `CF`, `CF_SD`, `E64_4`, `E64_QD4`, `E64_QD8`) and
//! 3 routes (`seq`, `bz_w2`, `pool_w2`). `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{BufRead, Cursor, Write};
use std::process::{Command, Stdio};

const MODES: [&str; 7] = ["C", "FT", "CF", "CF_SD", "E64_4", "E64_QD4", "E64_QD8"];

fn bzip2_compress(raw: &[u8], level: &str) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .args([level, "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    child.stdin.take().unwrap().write_all(raw).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "bzip2 failed");
    out.stdout
}

fn decode_seq(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut blk = Vec::new();
    let mut out = Vec::new();
    loop {
        let ev = scan.next(syms).map_err(|e| format!("{e:?}"))?;
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        blk.clear();
        decode_block(&symbols, k, &mut worker, &mut blk).map_err(|e| format!("{e:?}"))?;
        out.extend_from_slice(&blk);
        syms = symbols.syms;
    }
    Ok(out)
}

fn decode_bz_w2(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(Cursor::new(bz2), 2, 8, k, true);
    let mut out = Vec::new();
    loop {
        let x = rdr.fill_buf().map_err(|e| format!("{e:?}"))?;
        if x.is_empty() {
            break;
        }
        out.extend_from_slice(x);
        let n = x.len();
        rdr.consume(n);
    }
    Ok(out)
}

fn decode_pool_w2(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    decode_pooled_with_reuse(bz2, 3, 2, false, |blk| out.extend_from_slice(blk))
        .map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn main() {
    let mut valid_cases: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut add = |name: &'static str, raw: Vec<u8>, lvl: &str| {
        let bz = bzip2_compress(&raw, lvl);
        valid_cases.push((name, raw, bz));
    };

    add("empty", vec![], "-9");
    add("one_byte", vec![b'Z'], "-9");
    add("single_run_50k", vec![b'A'; 50_000], "-9");
    add("alternating_100k", b"ab".repeat(50_000), "-9");
    add("periodic_unit_10", b"abcdefghij".repeat(25_000), "-9");
    // Structured JSON-like text (hits OpenCells with mixed 1..5, 6..16, and LONG words)
    let mut structured = Vec::with_capacity(420_000);
    for i in 0..7_000u32 {
        structured.extend_from_slice(
            format!(
                "{{\"id\":\"Q{i}\",\"type\":\"item\",\"labels\":{{\"en\":\"entity_{}\"}},\"claims\":[\"P31\",\"Q5\"]}}\n",
                i % 97
            )
            .as_bytes(),
        );
    }
    add("structured_json_l9", structured.clone(), "-9");
    add("structured_json_l1", structured, "-1");
    // Fibonacci-like quasi-periodic (stresses spiral elimination & LONG words)
    let (mut fa, mut fb) = (b"a".to_vec(), b"b".to_vec());
    while fb.len() < 300_000 {
        let mut fc = fb.clone();
        fc.extend_from_slice(&fa);
        fa = fb;
        fb = fc;
    }
    fb.truncate(300_000);
    add("fibonacci_300k", fb, "-9");
    // Pseudo-random (hits dense/Segmented fallback)
    let mut lcg = 0x1234_5678_9abc_def0u64;
    let rand_bytes: Vec<u8> = (0..180_000)
        .map(|_| {
            lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
            (lcg >> 56) as u8
        })
        .collect();
    add("random_180k", rand_bytes, "-9");
    // All 256 bytes repeated with variable runs
    let mut all256 = Vec::with_capacity(260_000);
    for r in 0..400u32 {
        for b in 0..=255u8 {
            let cnt = 1 + ((r.wrapping_mul(17) + u32::from(b)) % 5) as usize;
            all256.extend(std::iter::repeat_n(b, cnt));
        }
    }
    add("all256_mixed", all256, "-9");
    // Multi-stream concatenation
    let mut ms_raw = valid_cases[5].1.clone();
    ms_raw.extend_from_slice(&valid_cases[3].1);
    let mut ms_bz = valid_cases[5].2.clone();
    ms_bz.extend_from_slice(&valid_cases[3].2);
    valid_cases.push(("multistream", ms_raw, ms_bz));

    let mut e64_total = 0usize;
    let mut cf_total = 0usize;
    let mut tour_total = 0usize;
    for (name, raw, bz) in &valid_cases {
        for mode in MODES {
            mibz2::edge64_configure(mode);
            let s = decode_seq(bz).unwrap_or_else(|e| panic!("{name}/{mode}/seq failed: {e}"));
            assert_eq!(s, *raw, "{name}/{mode}/seq mismatch");
            let st = mibz2::edge64_stats();
            if mode == "E64_4" || mode == "E64_QD4" || mode == "E64_QD8" {
                e64_total += st[4];
            } else if mode == "CF" || mode == "CF_SD" {
                cf_total += st[1];
            } else if mode == "FT" {
                tour_total += st[5];
            }
            mibz2::edge64_configure(mode);
            let b = decode_bz_w2(bz).unwrap_or_else(|e| panic!("{name}/{mode}/bz_w2 failed: {e}"));
            assert_eq!(b, *raw, "{name}/{mode}/bz_w2 mismatch");
            mibz2::edge64_configure(mode);
            let p =
                decode_pool_w2(bz).unwrap_or_else(|e| panic!("{name}/{mode}/pool_w2 failed: {e}"));
            assert_eq!(p, *raw, "{name}/{mode}/pool_w2 mismatch");
        }
    }
    assert!(e64_total > 0, "Edge64 never engaged in valid suite");
    assert!(cf_total > 0, "CompactLongFlat never engaged in valid suite");
    assert!(tour_total > 0, "FT reference never engaged in valid suite");

    // Malformed / truncated / bit-flipped stream parity against stock `C`
    let base = &valid_cases[5].2; // structured_json_l9 (enters OpenCells)
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [0, 1, 4, 10, 16, 32, 64, 128, base.len() / 2, base.len() - 1] {
        if cut < base.len() {
            damaged.push(base[..cut].to_vec());
        }
    }
    for i in 0..35usize {
        let mut d = base.clone();
        let pos = (i * 137 + 11) % d.len();
        d[pos] ^= 1u8 << (i % 8);
        damaged.push(d);
    }

    let mut errs = 0usize;
    for (idx, d) in damaged.iter().enumerate() {
        mibz2::edge64_configure("C");
        let ref_seq = decode_seq(d).is_ok();
        mibz2::edge64_configure("C");
        let ref_bz = decode_bz_w2(d).is_ok();
        mibz2::edge64_configure("C");
        let ref_pool = decode_pool_w2(d).is_ok();
        if !ref_seq {
            errs += 1;
        }
        for mode in &MODES[1..] {
            mibz2::edge64_configure(mode);
            assert_eq!(decode_seq(d).is_ok(), ref_seq, "damaged[{idx}]/{mode}/seq");
            mibz2::edge64_configure(mode);
            assert_eq!(
                decode_bz_w2(d).is_ok(),
                ref_bz,
                "damaged[{idx}]/{mode}/bz_w2"
            );
            mibz2::edge64_configure(mode);
            assert_eq!(
                decode_pool_w2(d).is_ok(),
                ref_pool,
                "damaged[{idx}]/{mode}/pool_w2"
            );
        }
    }

    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) e64_calls={} cf_calls={} tour_calls={}",
        valid_cases.len(),
        damaged.len(),
        errs,
        e64_total,
        cf_total,
        tour_total
    );
}
