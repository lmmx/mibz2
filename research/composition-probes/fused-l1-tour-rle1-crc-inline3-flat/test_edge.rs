//! Comprehensive exactness, RLE1 tile-seam, Inline3 boundary, and malformed-input suite
//! across all 6 overlay modes (`C`, `FT`, `PT`, `T_L1`, `IF_PT`, `IFT_L1`) and all route families.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode, decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};

const ALL_MODES: [(&str, u8); 6] = [
    ("C", mibz2::MODE_C),
    ("FT", mibz2::MODE_FT),
    ("PT", mibz2::MODE_PT),
    ("T_L1", mibz2::MODE_T_L1),
    ("IF_PT", mibz2::MODE_IF_PT),
    ("IFT_L1", mibz2::MODE_IFT_L1),
];

fn bzip2_compress(raw: &[u8], level: u8) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .arg(format!("-{level}"))
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    child.stdin.take().unwrap().write_all(raw).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "bzip2 failed");
    out.stdout
}

fn decode_seq_open(bz: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    loop {
        let ev = scan.next(syms).map_err(|e| format!("{e:?}"))?;
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        // Intentionally append into `out` (non-empty base_len on multi-block streams!)
        decode_block(&symbols, k, &mut worker, &mut out).map_err(|e| format!("{e:?}"))?;
        syms = symbols.syms;
    }
    Ok(out)
}

fn decode_bz_w2(bz: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(Cursor::new(bz.to_vec()), 2, 8, k, true);
    let mut out = Vec::new();
    rdr.read_to_end(&mut out).map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn decode_pool_w2(bz: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    decode_pooled_with_reuse(bz, 3, 2, false, |blk| out.extend_from_slice(blk))
        .map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn decode_public_api(bz: &[u8]) -> Result<Vec<u8>, String> {
    decode(bz).map_err(|e| format!("{e:?}"))
}

fn lcg(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}

fn build_rle1_seam_torture() -> Vec<u8> {
    // Engineered 360 KiB stream with dense RLE1 runs of lengths 4, 5, 6, 32, 259,
    // back-to-back runs, and runs straddling every offset around 16 KiB tile seams!
    let mut raw = Vec::with_capacity(360_000);
    let mut seed = 0xCAFE_BABE_1234_5678u64;
    // Period-7 literal generator (never accidentally forms 4-byte runs)
    let mut lit_i = 0usize;
    let mut push_lits = |v: &mut Vec<u8>, count: usize| {
        for _ in 0..count {
            v.push(b'a' + (lit_i % 7) as u8);
            lit_i += 1;
        }
    };
    // Place runs across 16 KiB seams at offsets -5..+5 with lengths 4, 5, 30, 100, 259
    for seam in 1..=16usize {
        let target = seam * 16_384;
        let shift = (seam as isize % 11) - 5;
        let at = (target as isize + shift).max(raw.len() as isize) as usize;
        if at > raw.len() {
            let need = at - raw.len();
            push_lits(&mut raw, need);
        }
        let ch = b'A' + (seam % 20) as u8;
        let run_len = match seam % 5 {
            0 => 4,
            1 => 5,
            2 => 32,
            3 => 101, // includes count == ch case
            _ => 259, // max single bzip2 RLE1 run (4 + 255)
        };
        for _ in 0..run_len {
            raw.push(ch);
        }
        // Also place back-to-back runs right after every 3rd seam
        if seam % 3 == 0 {
            raw.extend_from_slice(&[b'Z'; 4]);
            raw.extend_from_slice(&[b'Y'; 5]);
            raw.extend_from_slice(&[b'X'; 40]);
        }
    }
    // Mix in structured JSON-like repeated phrases to ensure OpenCells admits this block
    let phrase = b"{\"id\":\"Q12345\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"wikidata\"}},\"claims\":[\"0000\",\"    \",\"aaaaaaa\"]}\n";
    while raw.len() < 340_000 {
        if (lcg(&mut seed) & 7) == 0 {
            let c = b'0' + (lcg(&mut seed) % 10) as u8;
            let n = 4 + (lcg(&mut seed) % 60) as usize;
            raw.resize(raw.len() + n, c);
        } else {
            raw.extend_from_slice(phrase);
        }
    }
    raw
}

fn build_heavy_expansion_stream() -> Vec<u8> {
    // High-expansion RLE1 block (lots of 259-byte runs) mixed with structured text
    // so OpenCells admits it and final output expands >> pre-RLE1 length.
    let mut raw = Vec::with_capacity(500_000);
    for i in 0..400usize {
        let c = b'0' + (i % 10) as u8;
        raw.resize(raw.len() + 259, c);
        raw.extend_from_slice(b",\"item\":\"Q");
        raw.push(b'0' + (i % 10) as u8);
        raw.extend_from_slice(b"\",");
    }
    raw
}

fn main() {
    let mut valid_cases: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut add = |name: &'static str, raw: Vec<u8>, level: u8| {
        let bz = bzip2_compress(&raw, level);
        valid_cases.push((name, raw, bz));
    };

    add("empty", vec![], 9);
    add("one_byte", vec![b'x'], 9);
    add("single_run_100k", vec![b'A'; 100_000], 9);
    add(
        "alternating_100k",
        (0..100_000).map(|i| (i & 1) as u8).collect(),
        9,
    );
    // Fibonacci-like 400k
    {
        let (mut a, mut b) = (vec![b'a'], vec![b'b']);
        while b.len() < 400_000 {
            let mut next = b.clone();
            next.extend_from_slice(&a);
            a = b;
            b = next;
        }
        b.truncate(400_000);
        add("fibonacci_400k", b, 9);
    }
    // Periodic mixed structured (Open-admitted, crosses many 16 KiB tiles, multi-block at level 1 & 9)
    {
        let mut s = Vec::with_capacity(600_000);
        for i in 0..10_000usize {
            let line = format!(
                "{{\"k\":{i:05},\"v\":\"alpha_beta_gamma_delta_{}\",\"r\":\"0000\"}}\n",
                i % 97
            );
            s.extend_from_slice(line.as_bytes());
        }
        add("structured_lvl1_multiblock", s.clone(), 1);
        add("structured_lvl9", s, 9);
    }
    // RLE1 seam torture + heavy expansion
    add("rle1_seam_torture_lvl9", build_rle1_seam_torture(), 9);
    add("rle1_seam_torture_lvl1", build_rle1_seam_torture(), 1);
    add("rle1_heavy_expansion", build_heavy_expansion_stream(), 9);
    // All 256 bytes + random 250k
    {
        let mut s = Vec::with_capacity(250_000);
        let mut seed = 0x1234_5678_9ABC_DEF0u64;
        for i in 0..250_000usize {
            s.push(if i < 256 {
                i as u8
            } else {
                (lcg(&mut seed) >> 56) as u8
            });
        }
        add("random_all256_250k", s, 9);
    }
    // Concatenated multi-stream
    {
        let r1 = b"hello world 0000111122223333\n".repeat(4000);
        let r2 = build_rle1_seam_torture();
        let mut bz = bzip2_compress(&r1, 1);
        bz.extend_from_slice(&bzip2_compress(&r2, 9));
        let mut raw = r1;
        raw.extend_from_slice(&r2);
        valid_cases.push(("multi_stream", raw, bz));
    }

    let mut total_fused_tours = 0usize;
    let mut total_inline3 = 0usize;
    let mut total_ovf = 0usize;

    for (name, raw, bz) in &valid_cases {
        for &(mname, mcode) in &ALL_MODES {
            mibz2::probe_configure(mcode);
            let r_seq =
                decode_seq_open(bz).unwrap_or_else(|e| panic!("seq failed {name} {mname}: {e}"));
            assert_eq!(r_seq, *raw, "seq byte mismatch {name} {mname}");
            let st = mibz2::probe_stats();
            if mcode == mibz2::MODE_IFT_L1 {
                total_fused_tours += st[5];
                total_inline3 += st[2];
                total_ovf += st[3];
            }

            mibz2::probe_configure(mcode);
            let r_bz =
                decode_bz_w2(bz).unwrap_or_else(|e| panic!("bz_w2 failed {name} {mname}: {e}"));
            assert_eq!(r_bz, *raw, "bz_w2 byte mismatch {name} {mname}");

            mibz2::probe_configure(mcode);
            let r_pool =
                decode_pool_w2(bz).unwrap_or_else(|e| panic!("pool_w2 failed {name} {mname}: {e}"));
            assert_eq!(r_pool, *raw, "pool_w2 byte mismatch {name} {mname}");

            mibz2::probe_configure(mcode);
            let r_pub = decode_public_api(bz)
                .unwrap_or_else(|e| panic!("decode() failed {name} {mname}: {e}"));
            assert_eq!(r_pub, *raw, "decode() byte mismatch {name} {mname}");
        }
    }

    // Malformed / truncated / corrupted-CRC / bit-flip parity across all 6 modes
    let sample_bz = &valid_cases[5].2; // structured_lvl1_multiblock
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [
        0,
        1,
        2,
        4,
        10,
        14,
        20,
        64,
        512,
        sample_bz.len() / 2,
        sample_bz.len() - 1,
    ] {
        if cut < sample_bz.len() {
            damaged.push(sample_bz[..cut].to_vec());
        }
    }
    // 35 bit-flips including header, block CRC, payload, and footer
    for i in 0..35usize {
        let mut d = sample_bz.clone();
        let pos = (i * 97 + 12) % d.len();
        d[pos] ^= 1u8 << (i % 8);
        damaged.push(d);
    }

    let mut errs = 0usize;
    for (idx, bad) in damaged.iter().enumerate() {
        mibz2::probe_configure(mibz2::MODE_C);
        let c_seq = decode_seq_open(bad).is_ok();
        let c_bz = decode_bz_w2(bad).is_ok();
        let c_pool = decode_pool_w2(bad).is_ok();
        if !c_seq {
            errs += 1;
        }
        for &(mname, mcode) in &ALL_MODES[1..] {
            mibz2::probe_configure(mcode);
            assert_eq!(
                decode_seq_open(bad).is_ok(),
                c_seq,
                "malformed seq parity mismatch idx={idx} mode={mname}"
            );
            mibz2::probe_configure(mcode);
            assert_eq!(
                decode_bz_w2(bad).is_ok(),
                c_bz,
                "malformed bz_w2 parity mismatch idx={idx} mode={mname}"
            );
            mibz2::probe_configure(mcode);
            assert_eq!(
                decode_pool_w2(bad).is_ok(),
                c_pool,
                "malformed pool_w2 parity mismatch idx={idx} mode={mname}"
            );
        }
    }

    assert!(
        total_fused_tours > 0 && total_inline3 > 0,
        "IFT_L1 must actually engage on valid_cases! fused={total_fused_tours} inline3={total_inline3}"
    );
    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) ift_l1_inline3={} ift_l1_fused_tours={} ovf={}",
        valid_cases.len(),
        damaged.len(),
        errs,
        total_inline3,
        total_fused_tours,
        total_ovf
    );
}
