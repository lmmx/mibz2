//! Exhaustive edge-case, GF(2) CRC algebra, RLE1 seam/expansion, and malformed-stream parity tests
//! across all 8 overlay modes (`C, FT, FD_64, FD_128, FD_SF, FD_AM, FD_SF_AF, FD_AM_AF`) and
//! `seq`, `bz_w2`, `pool_w2`. `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    compile_long_action,
    crc::{crc32, update_bytewise, update_with},
    crc_shift, decode_block, gf2_mul_mod_p,
    pooled::decode_pooled_with_reuse,
    probe_configure, probe_stats,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
    MODE_C, MODE_FD_128, MODE_FD_64, MODE_FD_AM, MODE_FD_AM_AF, MODE_FD_SF, MODE_FD_SF_AF, MODE_FT,
};
use std::io::{BufRead, Cursor, Write};
use std::process::{Command, Stdio};

const ALL_MODES: [(usize, &str); 8] = [
    (MODE_C, "C"),
    (MODE_FT, "FT"),
    (MODE_FD_64, "FD_64"),
    (MODE_FD_128, "FD_128"),
    (MODE_FD_SF, "FD_SF"),
    (MODE_FD_AM, "FD_AM"),
    (MODE_FD_SF_AF, "FD_SF_AF"),
    (MODE_FD_AM_AF, "FD_AM_AF"),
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

fn test_gf2_algebra() {
    let k = Kernels::detect();
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for trial in 0..500 {
        let len_a = (next_u64() as usize) % 512;
        let len_b = 16 + ((next_u64() as usize) % 1024);
        let a: Vec<u8> = (0..len_a).map(|_| (next_u64() & 0xFF) as u8).collect();
        let b: Vec<u8> = (0..len_b).map(|_| (next_u64() & 0xFF) as u8).collect();
        let mut ab = a.clone();
        ab.extend_from_slice(&b);

        let reg_a = update_bytewise(!0u32, &a);
        let reg_ab_ref = update_bytewise(!0u32, &ab);
        let (word_crc, act) = compile_long_action(&b, k, true);
        assert_eq!(word_crc, update_with(0, &b, k));
        let shift = crc_shift(b.len());
        let reg_ab_got = gf2_mul_mod_p(reg_a, shift) ^ word_crc;
        assert_eq!(
            reg_ab_got, reg_ab_ref,
            "GF(2) combine mismatch at trial {trial} len_a={len_a} len_b={len_b}"
        );
        if act.clean != 0 {
            assert_eq!(act.crc_shift, shift);
            assert_eq!(act.word_crc, word_crc);
            assert!(b.windows(4).all(|w| !(w[0] == w[1] && w[1] == w[2] && w[2] == w[3])));
        }
        assert_eq!(!reg_ab_got, crc32(&ab, k));
    }
}

fn decode_seq(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    // Deliberately append directly into `out` across blocks to verify append semantics!
    loop {
        match scan.next(syms) {
            Ok(Event::Block { symbols, .. }) => {
                decode_block(&symbols, k, &mut worker, &mut out).map_err(|e| format!("{e:?}"))?;
                syms = symbols.syms;
            }
            Ok(_) => break,
            Err(e) => return Err(format!("{e:?}")),
        }
    }
    Ok(out)
}

fn decode_bz_w2(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(Cursor::new(bz2.to_vec()), 2, 8, k, true);
    let mut out = Vec::new();
    loop {
        let chunk = rdr.fill_buf().map_err(|e| format!("{e:?}"))?;
        if chunk.is_empty() {
            break;
        }
        out.extend_from_slice(chunk);
        let n = chunk.len();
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

fn make_corpus() -> Vec<(&'static str, Vec<u8>, Vec<u8>)> {
    let mut cases: Vec<(&'static str, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut add = |name: &'static str, raw: Vec<u8>, level: u8| {
        let bz2 = bzip2_compress(&raw, level);
        cases.push((name, raw, bz2));
    };

    add("empty", Vec::new(), 9);
    add("one_byte", vec![b'X'], 9);
    add("single_run_100k", vec![b'A'; 100_000], 9);

    // Heavy RLE1 crossing 8 KiB stripe boundaries and expanding >2x!
    let mut rle_seam = Vec::with_capacity(450_000);
    for i in 0..9_000usize {
        let ch = b'a' + ((i % 26) as u8);
        let cnt = 4 + (i % 70);
        for _ in 0..cnt {
            rle_seam.push(ch);
        }
        rle_seam.push(b'|');
    }
    add("rle1_seam_heavy", rle_seam, 9);

    // Alternating + periodic multi-cycle (forces Open multi-cycle fallback!)
    let mut periodic = Vec::with_capacity(300_000);
    for _ in 0..50_000 {
        periodic.extend_from_slice(b"abc123");
    }
    add("periodic_multicycle", periodic, 9);

    // Structured JSON-like payload that reliably enters Open + FrontierDrain + ActionFlat + Monoid
    let mut json_like = Vec::with_capacity(850_000);
    for i in 0..8_500usize {
        let s = format!(
            "{{\"id\":\"Q{i}\",\"type\":\"item\",\"labels\":{{\"en\":{{\"language\":\"en\",\"value\":\"Entity {i} alpha beta gamma\"}}}},\"claims\":{{\"P31\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"P31\",\"datavalue\":{{\"value\":{{\"entity-type\":\"item\",\"numeric-id\":{}}}}}}}}}]}}}}\n",
            (i * 131 + 17) % 99991
        );
        json_like.extend_from_slice(s.as_bytes());
    }
    add("json_open_heavy_l9", json_like.clone(), 9);
    add("json_open_heavy_l1", json_like, 1);

    // Fibonacci word (500k)
    let mut a = b"a".to_vec();
    let mut b = b"ab".to_vec();
    while b.len() < 500_000 {
        let mut c = b.clone();
        c.extend_from_slice(&a);
        a = b;
        b = c;
    }
    b.truncate(500_000);
    add("fibonacci_500k", b, 9);

    // Random 300k + all 256 bytes
    let mut rng = 0x1234_5678_9ABC_DEF0u64;
    let mut rand_buf = Vec::with_capacity(300_000);
    for i in 0..256 {
        rand_buf.push(i as u8);
    }
    while rand_buf.len() < 300_000 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rand_buf.push((rng & 0xFF) as u8);
    }
    add("random_300k", rand_buf, 9);

    // Multi-stream concatenation
    let s1 = bzip2_compress(b"hello world! ".repeat(5000).as_slice(), 1);
    let s2 = bzip2_compress(b"second stream AAAA BBBB CCCC ".repeat(4000).as_slice(), 9);
    let mut multi_raw = b"hello world! ".repeat(5000);
    multi_raw.extend_from_slice(b"second stream AAAA BBBB CCCC ".repeat(4000).as_slice());
    let mut multi_bz2 = s1;
    multi_bz2.extend_from_slice(&s2);
    cases.push(("multi_stream", multi_raw, multi_bz2));

    cases
}

fn main() {
    test_gf2_algebra();
    let cases = make_corpus();

    let mut total_tours = 0usize;
    let mut total_fused = 0usize;
    let mut total_drains = 0usize;
    let mut total_monoid_hits = 0usize;
    let mut total_dedup_hits = 0usize;

    for (mode, name) in ALL_MODES {
        probe_configure(mode);
        for (cname, raw, bz2) in &cases {
            let g_seq = decode_seq(bz2).unwrap_or_else(|e| panic!("{name}/{cname}/seq: {e}"));
            assert_eq!(&g_seq, raw, "mismatch {name}/{cname}/seq");
            let g_bz = decode_bz_w2(bz2).unwrap_or_else(|e| panic!("{name}/{cname}/bz_w2: {e}"));
            assert_eq!(&g_bz, raw, "mismatch {name}/{cname}/bz_w2");
            let g_pl = decode_pool_w2(bz2).unwrap_or_else(|e| panic!("{name}/{cname}/pool_w2: {e}"));
            assert_eq!(&g_pl, raw, "mismatch {name}/{cname}/pool_w2");
        }
        let st = probe_stats();
        if mode == MODE_FD_AM_AF {
            total_tours = st[3];
            total_fused = st[4];
            total_drains = st[13];
            total_dedup_hits = st[16];
            total_monoid_hits = st[17];
        }
    }
    assert!(total_tours > 0, "FD_AM_AF never engaged tours on synthetic corpus");
    assert!(total_fused > 0, "FD_AM_AF never engaged fused RLE1+CRC on synthetic corpus");
    assert!(total_monoid_hits > 0, "FD_AM_AF never hit ActionMonoid fast path");

    // Malformed-stream parity: 50 damaged streams (truncations + bit-flips) vs control `C`
    let sample_bz2 = &cases.iter().find(|c| c.0 == "json_open_heavy_l9").unwrap().2;
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [0usize, 1, 4, 10, 20, 64, 512, 4096, sample_bz2.len() / 2, sample_bz2.len() - 1] {
        damaged.push(sample_bz2[..cut].to_vec());
    }
    for k in 0..40usize {
        let mut bad = sample_bz2.clone();
        let pos = 10 + (k * 997) % (bad.len() - 12);
        bad[pos] ^= 1 << (k % 8);
        damaged.push(bad);
    }

    let mut errs_checked = 0usize;
    for bad in &damaged {
        probe_configure(MODE_C);
        let ref_seq_ok = decode_seq(bad).is_ok();
        let ref_bz_ok = decode_bz_w2(bad).is_ok();
        let ref_pl_ok = decode_pool_w2(bad).is_ok();
        assert!(!ref_seq_ok && !ref_bz_ok && !ref_pl_ok, "expected corrupt stream to fail");
        errs_checked += 1;

        for (mode, name) in ALL_MODES {
            if mode == MODE_C {
                continue;
            }
            probe_configure(mode);
            assert_eq!(decode_seq(bad).is_ok(), ref_seq_ok, "corrupt parity {name}/seq");
            assert_eq!(decode_bz_w2(bad).is_ok(), ref_bz_ok, "corrupt parity {name}/bz_w2");
            assert_eq!(decode_pool_w2(bad).is_ok(), ref_pl_ok, "corrupt parity {name}/pool_w2");
        }
    }

    println!(
        "PASS test_edge: gf2=500 valid={} damaged={} modes=8 fd_am_af_tours={} fused={} drains={} dedup_hits={} monoid_hits={}",
        cases.len(),
        errs_checked,
        total_tours,
        total_fused,
        total_drains,
        total_dedup_hits,
        total_monoid_hits
    );
}
