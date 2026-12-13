//! Standalone driver for `decoder-composition--sparse-seed-hungry-entropy`.
//! Subcommands:
//!   build-wikidata <win_dir> <out_12stream.bz2> <out_1stream.bz2>
//!   exact <corpus_dir>
//!   grid-a <corpus_dir> <rounds>
//!   run <arm> <kernel> <workers> <corpus_path> <repeat>
#![forbid(unsafe_code)]

use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::pooled::decode_pooled_with;
use mibz2::sparse_entropy::{
    bench_discovery, decode_hungry, decode_seed_pool, find_all_block_magics_f4_blk,
    find_all_block_magics_ref, find_first_block_magic, plausible_block_header,
    thread_schedstat_ns, HungryMode, RunStats,
};
use mibz2::{decode_block, decode_parallel, BzReader, Kernels, Scratch};

/// Ordered little-endian u64 stream fold (matches `pool-vs-reader-regime` & `flat-spelling-tour-factorial`).
struct StreamFold {
    acc: u64,
    bytes: u64,
    tail: [u8; 8],
    tlen: usize,
}

impl StreamFold {
    fn new() -> Self {
        Self {
            acc: 0,
            bytes: 0,
            tail: [0; 8],
            tlen: 0,
        }
    }

    #[inline]
    fn update(&mut self, mut chunk: &[u8]) {
        self.bytes += chunk.len() as u64;
        if self.tlen > 0 {
            let need = 8 - self.tlen;
            let take = need.min(chunk.len());
            self.tail[self.tlen..self.tlen + take].copy_from_slice(&chunk[..take]);
            self.tlen += take;
            chunk = &chunk[take..];
            if self.tlen == 8 {
                let w = u64::from_le_bytes(self.tail);
                self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ w;
                self.tlen = 0;
            }
        }
        let mut chunks = chunk.chunks_exact(8);
        for c in &mut chunks {
            let w = u64::from_le_bytes(c.try_into().unwrap());
            self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ w;
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tlen = rem.len();
        }
    }

    fn finish(mut self) -> (u64, u64) {
        if self.tlen > 0 {
            for b in &mut self.tail[self.tlen..] {
                *b = 0;
            }
            let w = u64::from_le_bytes(self.tail);
            self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ w;
        }
        (self.bytes, self.acc)
    }
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.acc >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn cmd_build_wikidata(win_dir: &Path, out_12: &Path, out_1: &Path) {
    let mut all_12 = Vec::new();
    let mut one = BitWriter::default();
    for &c in b"BZh9" {
        one.put(c as u64, 8);
    }
    let mut all_crcs = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_raw = 0usize;

    for idx in 0..12 {
        let p = win_dir.join(format!("w{idx:02}.bin"));
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            panic!("no block magic in {}", p.display());
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        let mut want = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("w{idx:02} bit {bit}: {k}"));
                    total_raw += want.len();
                    want.clear();
                    blocks.push((bit, end, crc));
                    all_crcs.push(crc);
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("w{idx:02} bit {bit}: {k}"),
            }
        }
        total_blocks += blocks.len();

        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                let bits = br.bits(n) as u64;
                w.put(bits, n);
                one.put(bits, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        all_12.extend_from_slice(&w.finish());
    }

    one.put(0x1772_4538_5090, 48);
    one.put(mibz2::combine(all_crcs.iter().copied()) as u64, 32);
    let all_1 = one.finish();

    std::fs::write(out_12, &all_12).unwrap();
    std::fs::write(out_1, &all_1).unwrap();
    println!(
        "BUILT wikidata: blocks={total_blocks} raw={total_raw} 12stream={}B 1stream={}B",
        all_12.len(),
        all_1.len()
    );
}

fn configure_kernel(kernel: &str) {
    #[cfg(overlay)]
    match kernel {
        "C" => mibz2::open::sentinel_tour::configure(false, false),
        "FT" => mibz2::open::sentinel_tour::configure(true, true),
        other => panic!("unknown kernel {other}"),
    }
    #[cfg(not(overlay))]
    {
        assert_eq!(kernel, "C", "stock binary only supports kernel C");
    }
}

fn run_arm(
    arm: &str,
    workers: usize,
    data: &[u8],
) -> Result<(u64, u64, RunStats), mibz2::Error> {
    let mut fold = StreamFold::new();
    let k = Kernels::detect();
    match arm {
        "BZ" | "BZ2" => {
            let slots = if arm == "BZ2" {
                2 * workers.max(1)
            } else {
                4 * workers.max(1)
            };
            let (mr0, mw0) = thread_schedstat_ns();
            let mut rdr = BzReader::parallel_workers(Cursor::new(data.to_vec()), workers, slots, k, true);
            let mut buf = vec![0u8; 4 << 20];
            loop {
                match rdr.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => fold.update(&buf[..n]),
                    Err(e) => {
                        if let Some(inner) = e.into_inner() {
                            if let Ok(me) = inner.downcast::<mibz2::Error>() {
                                return Err(*me);
                            }
                        }
                        return Err(mibz2::Error {
                            kind: mibz2::ErrorKind::Truncated,
                            block: None,
                            bit: None,
                        });
                    }
                }
            }
            let (mr1, mw1) = thread_schedstat_ns();
            let (bytes, acc) = fold.finish();
            Ok((
                bytes,
                acc,
                RunStats {
                    main_run_ns: mr1.saturating_sub(mr0),
                    main_wait_ns: mw1.saturating_sub(mw0),
                    ..RunStats::default()
                },
            ))
        }
        "P" => {
            let (mr0, mw0) = thread_schedstat_ns();
            decode_pooled_with(data, workers, workers, |b| fold.update(b))?;
            let (mr1, mw1) = thread_schedstat_ns();
            let (bytes, acc) = fold.finish();
            Ok((
                bytes,
                acc,
                RunStats {
                    bytes_probed: data.len() as u64,
                    main_run_ns: mr1.saturating_sub(mr0),
                    main_wait_ns: mw1.saturating_sub(mw0),
                    ..RunStats::default()
                },
            ))
        }
        "SP" => {
            let stats = decode_seed_pool(data, workers, 256 << 10, 2, |b| fold.update(b))?;
            let (bytes, acc) = fold.finish();
            Ok((bytes, acc, stats))
        }
        "SP512" => {
            let stats = decode_seed_pool(data, workers, 512 << 10, 2, |b| fold.update(b))?;
            let (bytes, acc) = fold.finish();
            Ok((bytes, acc, stats))
        }
        "BZ_slice" => {
            let stats = decode_hungry(data, workers, 2 * workers.max(1), HungryMode::Control, |b| {
                fold.update(b)
            })?;
            let (bytes, acc) = fold.finish();
            Ok((bytes, acc, stats))
        }
        "HSW" => {
            let stats = decode_hungry(data, workers, 2 * workers.max(1), HungryMode::Whole, |b| {
                fold.update(b)
            })?;
            let (bytes, acc) = fold.finish();
            Ok((bytes, acc, stats))
        }
        "HSE" => {
            let stats = decode_hungry(data, workers, 2 * workers.max(1), HungryMode::Entropy, |b| {
                fold.update(b)
            })?;
            let (bytes, acc) = fold.finish();
            Ok((bytes, acc, stats))
        }
        other => panic!("unknown arm {other}"),
    }
}

/// Craft a valid bzip2 block whose compressed payload literally contains 48-bit `BLOCK_MAGIC`
/// (reproduces the adversarial planted false-magic torture test).
fn craft_planted_false_magic_stream() -> Vec<u8> {
    // Build a valid bzip2 block with a literal uncompressed pattern, or embed BLOCK_MAGIC inside
    // a multi-block stream by searching a small synthetic seed that yields BLOCK_MAGIC or
    // directly constructing a valid block with 6 identical bytes? Wait: easier & 100% deterministic:
    // take a valid 1-block stream and append a crafted trailing valid block where we inject
    // BLOCK_MAGIC into the Huffman code lengths? No — a valid bzip2 block's selector MTF /
    // unused selector padding OR a literal payload! Even better: construct a 1-symbol alphabet
    // (alpha=3: RUNA, RUNB, EOB) with code lengths (1, 2, 2) where RUNA='0', RUNB='10', EOB='11'.
    // Wait: can we emit any bit string without '11' using '0' and '10'? Check BLOCK_MAGIC = 0x314159265359:
    // 0x31 = 00110001 has '11'! Instead use alpha=4 (RUNA, RUNB, sym2, EOB) with code lengths (2, 2, 2, 2):
    // 00=RUNA, 01=RUNB, 10=sym2, 11=EOB -> wait 0x314159265359 = 00 11 00 01 ... has '11'!
    // So use alpha=5 with code lengths: 00=RUNA, 01=RUNB, 10=sym2, 110=sym3, 111=EOB!
    // Check 0x314159265359 in binary:
    // 00110001 01000001 01011001 00100110 01010011 01011001
    // Longest run of 1s in 0x314159265359 is ONLY TWO 1s ('11')!! It NEVER contains '111'!!
    // So with prefix code { 0->sym_a, 10->sym_b, 110->sym_c, 111->EOB } (code lengths 1,2,3,3):
    // ANY bit string without '111' (including the exact 48 bits of BLOCK_MAGIC = 0x314159265359!)
    // is a 100% VALID sequence of Huffman codewords (zero EOBs)!!
    // Check: 0x314159265359 = 001100010100000101011001001001100101001101011001
    // Every '11' is followed by '0'! Let's double check:
    // 00 110 0 0 10 10 0 0 0 0 10 10 110 0 10 0 10 0 110 0 10 10 0 110 10 110 0 1...
    // Wait: at bit 47 it ends in '1', append '0' to close that last '10' codeword, then '111' for EOB!
    // That's 28 valid symbols in 49 bits -> fits inside ONE single 50-symbol selector group!
    let mut w = BitWriter::default();
    for &c in b"BZh9" {
        w.put(c as u64, 8);
    }
    // We'll decode the block once with crc=0 to find its real CRC, then rewrite with real CRC!
    let build_with_crc = |crc: u32| -> Vec<u8> {
        let mut bw = BitWriter::default();
        for &c in b"BZh9" {
            bw.put(c as u64, 8);
        }
        // Block 1: 48-bit BLOCK_MAGIC
        bw.put(BLOCK_MAGIC, 48);
        bw.put(crc as u64, 32);
        bw.put(0, 1); // randomised = 0
        bw.put(0, 24); // orig_ptr = 0
        // in_use: 2 bytes in use -> 'A' (65) and 'B' (66), so alpha = 2 + 2 = 4:
        // sym 0=RUNA, 1=RUNB, 2=MTF(1), 3=EOB.
        // Code lengths: RUNA=1 ('0'), RUNB=2 ('10'), MTF(1)=3 ('110'), EOB=3 ('111')!
        // in_use_16: bit 4 set (bytes 64..79, MSB-first -> bit 15-4 = 11)
        bw.put(1 << (15 - 4), 16);
        // in_use sub-bitmap for 64..79: bytes 65 ('A') and 66 ('B') -> bits 14 and 13
        bw.put((1 << 14) | (1 << 13), 16);
        // n_groups = 2 (minimum valid)
        bw.put(2, 3);
        // n_sel = 2 (100 symbols capacity; we emit ~29)
        bw.put(2, 15);
        // selectors: MTF 0, 0 -> two '0' bits
        bw.put(0, 2);
        // Code lengths for group 0 and group 1: [1, 2, 3, 3]
        for _g in 0..2 {
            // start len = 1 (5 bits), then delta-encoded
            bw.put(1, 5);
            bw.put(0, 1); // sym 0 = 1
            bw.put(0b100, 3); // +1 -> len 2, stop (0) => sym 1 = 2
            bw.put(0b100, 3); // +1 -> len 3, stop (0) => sym 2 = 3
            bw.put(0, 1); // +0 -> len 3 => sym 3 (EOB) = 3
        }
        // Payload! Emit a few normal symbols, then LITERALLY emit the 48 bits of BLOCK_MAGIC!
        bw.put(0b110, 3); // MTF(1) so block isn't all runs
        bw.put(BLOCK_MAGIC, 48); // LITERAL 48-BIT BLOCK_MAGIC INSIDE PAYLOAD!
        bw.put(0, 1); // close trailing '1' of 0x59 as '10' (RUNB)
        bw.put(0b111, 3); // EOB!
        // Stream end + combined CRC (= crc for 1-block stream)
        bw.put(0x1772_4538_5090, 48);
        bw.put(crc as u64, 32);
        bw.finish()
    };

    let probe = build_with_crc(0);
    let mut br = Bits::at(&probe, 32);
    let Item::Block(b) = read_item(&mut br, 9, Vec::new()).expect("crafted header valid") else {
        panic!("expected block");
    };
    let mut scratch = Scratch::<mibz2::bwt::OpenCells>::default();
    let mut out = Vec::new();
    let real_crc = match decode_block(&b, Kernels::detect(), &mut scratch, &mut out) {
        Ok(c) => c,
        Err(mibz2::ErrorKind::BlockCrc { computed, .. }) => computed,
        Err(other) => panic!("unexpected error crafting planted stream: {other:?}"),
    };
    let good = build_with_crc(real_crc);
    // Double-check with stock mibz2::decode!
    let decoded = mibz2::decode(&good).expect("crafted false-magic stream must be 100% valid bzip2");
    assert!(!decoded.is_empty());
    good
}

fn cmd_exact(corpus_dir: &Path) {
    // 1. Exhaustive finder proofs: 8 bit shifts x 4 byte alignments x 4 fills x lengths 0..96
    let fills = [0x00u8, 0xFF, 0x55, 0xAA];
    let mut finder_cases = 0usize;
    for &fill in &fills {
        for len in 0..=96usize {
            let mut buf = vec![fill; len];
            assert_eq!(find_all_block_magics_f4_blk(&buf, 1), find_all_block_magics_ref(&buf));
            finder_cases += 1;
            if len >= 6 {
                for align in 0..4usize {
                    for shift in 0..8u64 {
                        let bit = (align as u64) * 8 + shift;
                        if bit + 48 <= (len as u64) * 8 {
                            buf.fill(fill);
                            for k in 0..48u64 {
                                let b = (BLOCK_MAGIC >> (47 - k)) & 1;
                                let p = ((bit + k) / 8) as usize;
                                let off = 7 - ((bit + k) % 8);
                                if b == 1 {
                                    buf[p] |= 1 << off;
                                } else {
                                    buf[p] &= !(1 << off);
                                }
                            }
                            let expected = find_all_block_magics_ref(&buf);
                            assert_eq!(find_all_block_magics_f4_blk(&buf, 1), expected);
                            assert_eq!(find_all_block_magics_f4_blk(&buf, 2), expected);
                            // Also test find_first_block_magic on sub-ranges
                            let p = find_first_block_magic(&buf, 0, (len as u64) * 8, false);
                            assert_eq!(p.bit, expected.first().copied());
                            if let Some(&first_b) = expected.first() {
                                let p2 = find_first_block_magic(&buf, first_b, first_b + 1, false);
                                assert_eq!(p2.bit, Some(first_b));
                                let p3 = find_first_block_magic(&buf, first_b + 1, (len as u64) * 8, false);
                                assert_eq!(p3.bit, expected.get(1).copied());
                            }
                            finder_cases += 1;
                        }
                    }
                }
            }
        }
    }
    println!("PASS finder_exhaustive: cases={finder_cases}");

    // 2. Adversarial planted false-magic test
    let planted = craft_planted_false_magic_stream();
    let planted_all = find_all_block_magics_f4_blk(&planted, 1);
    assert!(
        planted_all.len() >= 2,
        "planted stream must contain >= 2 BLOCK_MAGIC occurrences (header + payload), got {}",
        planted_all.len()
    );
    // Repeat planted stream 64x (so multiple stripes land inside payloads!)
    let mut planted_multi = Vec::with_capacity(planted.len() * 64);
    for _ in 0..64 {
        planted_multi.extend_from_slice(&planted);
    }
    let ref_planted = decode_parallel(&planted_multi, 2).expect("ref planted decode");
    let mut rf = StreamFold::new();
    rf.update(&ref_planted);
    let (want_len, want_fold) = rf.finish();
    for arm in ["BZ", "BZ2", "P", "SP", "BZ_slice", "HSW", "HSE"] {
        for w in [1, 2, 4] {
            let (l, f, _st) = run_arm(arm, w, &planted_multi).unwrap_or_else(|e| {
                panic!("planted arm={arm} w={w} failed: {e:?}");
            });
            assert_eq!((l, f), (want_len, want_fold), "planted mismatch arm={arm} w={w}");
        }
    }
    // Verify header pre-validator rejects the planted payload false magic
    assert!(!plausible_block_header(&planted, planted_all[1]));
    println!(
        "PASS planted_false_magic: magics_per_stream={} rejected_by_header_prefilter=true",
        planted_all.len()
    );

    // 3. Real corpora exactness across ALL arms x BOTH kernels
    let corpora = [
        "wikidata.bz2",
        "wikidata_1stream.bz2",
        "text.bz2",
        "random.bz2",
        "runs.bz2",
        "multistream_mixed.bz2",
    ];
    let arms = ["BZ", "BZ2", "P", "SP", "SP512", "BZ_slice", "HSW", "HSE"];
    let kernels: &[&str] = if cfg!(overlay) { &["C", "FT"] } else { &["C"] };
    let mut corpus_checks = 0usize;

    for cname in corpora {
        let path = corpus_dir.join(cname);
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        configure_kernel("C");
        let ref_bytes = decode_parallel(&data, 2).expect("ref decode");
        let mut rf = StreamFold::new();
        rf.update(&ref_bytes);
        let (want_len, want_fold) = rf.finish();

        for &kern in kernels {
            configure_kernel(kern);
            for arm in arms {
                for w in [1, 2, 4] {
                    let (l, f, st) = run_arm(arm, w, &data).unwrap_or_else(|e| {
                        panic!("corpus={cname} kern={kern} arm={arm} w={w} err={e:?}");
                    });
                    assert_eq!(
                        (l, f),
                        (want_len, want_fold),
                        "mismatch corpus={cname} kern={kern} arm={arm} w={w}"
                    );
                    if arm == "SP" || arm == "SP512" || arm == "HSW" || arm == "HSE" || arm == "BZ_slice" {
                        assert!(
                            !st.fallback,
                            "unexpected fallback on valid corpus={cname} arm={arm} w={w}"
                        );
                    }
                    corpus_checks += 1;
                }
            }
        }
        println!("PASS corpus={cname:24} len={want_len:>10} fold={want_fold}");
    }

    // 4. Malformed / damaged stream parity (50+ cases)
    let sample = std::fs::read(corpus_dir.join("multistream_mixed.bz2")).unwrap();
    let mut bad_cases: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), vec![]),
        ("not_bz2".into(), b"hello world not bz2".to_vec()),
        ("bad_level_0".into(), b"BZh01AY&SY".to_vec()),
        ("header_only".into(), b"BZh9".to_vec()),
    ];
    // 20 truncation cuts across headers, selectors, payload, end-magic, CRC
    for frac in [1usize, 4, 8, 12, 16, 24, 32, 64, 128, 512, 2048, 8192, 32768] {
        if frac < sample.len() {
            bad_cases.push((format!("trunc_{frac}"), sample[..frac].to_vec()));
            bad_cases.push((
                format!("trunc_tail_{frac}"),
                sample[..sample.len() - frac].to_vec(),
            ));
        }
    }
    // Bit flips at 12 positions across the stream
    for step in 1..=12usize {
        let mut flipped = sample.clone();
        let idx = (sample.len() * step) / 13;
        flipped[idx] ^= 0x01;
        bad_cases.push((format!("flip_{step}"), flipped));
    }
    // Trailing garbage after valid stream
    let mut trailing = sample.clone();
    trailing.extend_from_slice(b"GARBAGE!");
    bad_cases.push(("trailing_garbage".into(), trailing));

    // Level-exceeded stream: take a valid BZh9 block (>100k bytes) from wikidata and change header to BZh1!
    let wd = std::fs::read(corpus_dir.join("wikidata.bz2")).unwrap();
    let mut lied_level = wd[..150_000].to_vec();
    lied_level[3] = b'1';
    bad_cases.push(("lied_level_bzh1".into(), lied_level));

    // Bad stream CRC (flip last byte of planted stream)
    let mut bad_stream_crc = planted.clone();
    *bad_stream_crc.last_mut().unwrap() ^= 0xFF;
    bad_cases.push(("bad_stream_crc".into(), bad_stream_crc));

    // Bad block CRC (flip byte 11 of planted stream)
    let mut bad_block_crc = planted.clone();
    bad_block_crc[11] ^= 0x01;
    bad_cases.push(("bad_block_crc".into(), bad_block_crc));

    // Check EVERY malformed case against decode_parallel on EVERY arm
    let mut bad_checks = 0usize;
    configure_kernel("C");
    for (name, bad) in &bad_cases {
        let want_err = decode_parallel(bad, 2).expect_err(&format!("{name} must fail"));
        for arm in ["P", "SP", "BZ_slice", "HSW", "HSE"] {
            for w in [1, 2, 4] {
                let got_err = run_arm(arm, w, bad)
                    .expect_err(&format!("malformed {name} arm={arm} w={w} unexpectedly succeeded"));
                assert_eq!(
                    got_err, want_err,
                    "Error parity mismatch on {name} arm={arm} w={w}: got {got_err:?}, want {want_err:?}"
                );
                bad_checks += 1;
            }
        }
    }
    println!(
        "PASS malformed_parity: cases={} arm_checks={} corpus_checks={}",
        bad_cases.len(),
        bad_checks,
        corpus_checks
    );
}

fn cmd_grid_a(corpus_dir: &Path, rounds: usize) {
    let corpora = [
        ("wikidata_x4", "wikidata.bz2", 4usize),
        ("wikidata_1stream", "wikidata_1stream.bz2", 1usize),
        ("text", "text.bz2", 1usize),
        ("random", "random.bz2", 1usize),
        ("runs", "runs.bz2", 1usize),
        ("multistream_mixed", "multistream_mixed.bz2", 1usize),
    ];
    let modes = ["pooled", "f4_blk", "seed_256k", "seed_512k"];
    println!("corpus\tmode\tthreads\tround\twall_ms\tcpu_ms\tbytes_probed\ttotal_bytes\tprobe_pct\tseeds\tfp_rej\teff_gbps");
    for (label, fname, rep) in corpora {
        let base = std::fs::read(corpus_dir.join(fname)).unwrap();
        let mut data = Vec::with_capacity(base.len() * rep);
        for _ in 0..rep {
            data.extend_from_slice(&base);
        }
        // 1 warmup
        let _ = bench_discovery("f4_blk", &data, 1);
        for r in 1..=rounds {
            for threads in [1usize, 2usize] {
                for &mode in &modes {
                    let b = bench_discovery(mode, &data, threads);
                    let wall_ms = b.wall_ns as f64 / 1e6;
                    let cpu_ms = b.cpu_ns as f64 / 1e6;
                    let probe_pct = 100.0 * b.bytes_probed as f64 / b.total_bytes.max(1) as f64;
                    let eff_gbps = (b.total_bytes as f64) / (b.wall_ns.max(1) as f64);
                    println!(
                        "{label}\t{mode}\t{threads}\t{r}\t{wall_ms:.4}\t{cpu_ms:.4}\t{}\t{}\t{probe_pct:.2}\t{}\t{}\t{eff_gbps:.2}",
                        b.bytes_probed, b.total_bytes, b.seeds_found, b.fp_rejected
                    );
                }
            }
        }
    }
}

fn read_proc_self_rusage() -> (f64, f64, u64, u64) {
    // Parse /proc/self/stat (utime, stime, minflt) and /proc/self/status (VmHWM) — zero unsafe!
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after_comm = stat.rsplit_once(") ").map(|(_, s)| s).unwrap_or("");
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    // After ") ": field 0 is state (index 2 in 0-based stat); minflt is index 9 -> fields[7];
    // utime is index 13 -> fields[11]; stime is index 14 -> fields[12] (in clock ticks, 100 Hz on Linux)
    let minflt = fields.get(7).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let uticks = fields.get(11).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let sticks = fields.get(12).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut vm_hwm = 0u64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            vm_hwm = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            break;
        }
    }
    // Convert ticks (100 Hz) to ms
    ((uticks + sticks) as f64 * 10.0, sticks as f64 * 10.0, vm_hwm, minflt)
}

fn cmd_run(arm: &str, kernel: &str, workers: usize, corpus_path: &Path, repeat: usize) {
    configure_kernel(kernel);
    let base = std::fs::read(corpus_path).unwrap();
    let mut data = Vec::with_capacity(base.len() * repeat);
    for _ in 0..repeat {
        data.extend_from_slice(&base);
    }
    let (u0, s0, _, f0) = read_proc_self_rusage();
    let t0 = Instant::now();
    let (bytes, fold, st) = run_arm(arm, workers, &data).expect("decode failed");
    let wall_ms = t0.elapsed().as_nanos() as f64 / 1e6;
    let (u1, s1, hwm_kb, f1) = read_proc_self_rusage();
    let cpu_ticks_ms = (u1 - u0).max(0.0);
    let sys_ticks_ms = (s1 - s0).max(0.0);
    let minflt = f1.saturating_sub(f0);
    let probe_pct = 100.0 * st.bytes_probed as f64 / data.len().max(1) as f64;
    let total_sched_cpu_ms =
        (st.main_run_ns + st.scanner_run_ns + st.workers_run_ns) as f64 / 1e6;
    println!(
        "{arm}\t{kernel}\t{workers}\t{wall_ms:.3}\t{cpu_ticks_ms:.1}\t{sys_ticks_ms:.1}\t{total_sched_cpu_ms:.3}\t{hwm_kb}\t{minflt}\t{}\t{}\t{probe_pct:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{bytes}\t{fold}",
        st.blocks,
        st.bytes_probed,
        st.fp_rejected,
        st.spec_hits_finished,
        st.spec_hits_early_cert,
        st.spec_hits_entropy,
        st.spec_wasted,
        st.primary_scanned,
        st.worker_sleeps,
        u8::from(st.fallback),
        st.main_run_ns as f64 / 1e6,
        st.scanner_run_ns as f64 / 1e6,
        st.scanner_wait_ns as f64 / 1e6,
        st.workers_run_ns as f64 / 1e6,
        st.workers_wait_ns as f64 / 1e6,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("build-wikidata") => {
            cmd_build_wikidata(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4]));
        }
        Some("exact") => {
            cmd_exact(Path::new(&args[2]));
        }
        Some("grid-a") => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            cmd_grid_a(Path::new(&args[2]), rounds);
        }
        Some("run") => {
            let arm = &args[2];
            let kernel = &args[3];
            let workers: usize = args[4].parse().unwrap();
            let path = Path::new(&args[5]);
            let repeat: usize = args[6].parse().unwrap();
            cmd_run(arm, kernel, workers, path, repeat);
        }
        _ => {
            eprintln!("usage: driver <build-wikidata|exact|grid-a|run> ...");
            std::process::exit(2);
        }
    }
}
