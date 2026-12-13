//! Exhaustive edge, RLE1-boundary-straddle, periodic, and malformed-stream parity test suite.
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode, decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{Cursor, Read};

fn decode_seq_open(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut all = Vec::new();
    loop {
        let ev = scan.next(syms).map_err(|e| format!("{e:?}"))?;
        match ev {
            Event::Block { symbols, .. } => {
                out.clear();
                decode_block(&symbols, k, &mut worker, &mut out).map_err(|e| format!("{e:?}"))?;
                all.extend_from_slice(&out);
                syms = symbols.syms;
            }
            Event::StreamEnd { .. } => {
                syms = Vec::new();
            }
            Event::Eof => break,
        }
    }
    Ok(all)
}

fn decode_bz_w2(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(
        Cursor::new(bz2.to_vec()),
        2,
        2 * mibz2::parallel::SLOTS_PER_THREAD,
        k,
        true,
    );
    let mut out = Vec::new();
    rdr.read_to_end(&mut out).map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn decode_pool_w2(bz2: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    decode_pooled_with_reuse(bz2, 3, 2, false, |blk| {
        out.extend_from_slice(blk);
    })
    .map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: test_edge <corpus_dir>");
        std::process::exit(2);
    }
    let dir = std::path::Path::new(&args[1]);
    let mut valid_ok = 0usize;
    let mut damaged_rejected = 0usize;

    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read_dir")
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();

    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".bz2") {
            continue;
        }
        let bz2 = std::fs::read(&path).expect("read bz2");
        if name.starts_with("valid_") {
            let raw_path = path.with_extension("raw");
            let expected = std::fs::read(&raw_path).expect("read raw");

            let r_pub = decode(&bz2).unwrap_or_else(|e| panic!("valid {name} decode() err: {e:?}"));
            assert_eq!(r_pub, expected, "valid {name} decode() mismatch");

            let r_seq = decode_seq_open(&bz2)
                .unwrap_or_else(|e| panic!("valid {name} seq_open err: {e}"));
            assert_eq!(r_seq, expected, "valid {name} seq_open mismatch");

            let r_bz =
                decode_bz_w2(&bz2).unwrap_or_else(|e| panic!("valid {name} bz_w2 err: {e}"));
            assert_eq!(r_bz, expected, "valid {name} bz_w2 mismatch");

            let r_pool = decode_pool_w2(&bz2)
                .unwrap_or_else(|e| panic!("valid {name} pool_w2 err: {e}"));
            assert_eq!(r_pool, expected, "valid {name} pool_w2 mismatch");

            valid_ok += 1;
        } else if name.starts_with("damaged_") {
            let r_pub = decode(&bz2);
            let r_seq = decode_seq_open(&bz2);
            let r_bz = decode_bz_w2(&bz2);
            let r_pool = decode_pool_w2(&bz2);
            assert!(
                r_pub.is_err() && r_seq.is_err() && r_bz.is_err() && r_pool.is_err(),
                "damaged {name} unexpectedly accepted: pub={} seq={} bz={} pool={}",
                r_pub.is_ok(),
                r_seq.is_ok(),
                r_bz.is_ok(),
                r_pool.is_ok()
            );
            damaged_rejected += 1;
        }
    }

    println!(
        "PASS test_edge: valid={} damaged_rejected={}",
        valid_ok, damaged_rejected
    );
}
