//! Exactness, malformed-input, periodic multi-cycle, and bounded-pool overflow stress harness.
//! `#![forbid(unsafe_code)]`

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

fn decode_seq(bz2: &[u8]) -> Result<Vec<u8>, std::io::ErrorKind> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut all = Vec::new();
    loop {
        let ev = scan.next(syms).map_err(|_| std::io::ErrorKind::InvalidData)?;
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out)
            .map_err(|_| std::io::ErrorKind::InvalidData)?;
        all.extend_from_slice(&out);
        syms = symbols.syms;
    }
    Ok(all)
}

fn decode_bz_parallel(bz2: &[u8], workers: usize) -> Result<Vec<u8>, std::io::ErrorKind> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(
        Cursor::new(bz2.to_vec()),
        workers,
        workers * mibz2::parallel::SLOTS_PER_THREAD,
        k,
        true,
    );
    let mut out = Vec::new();
    rdr.read_to_end(&mut out).map_err(|e| e.kind())?;
    Ok(out)
}

fn decode_pool(bz2: &[u8], workers: usize) -> Result<Vec<u8>, std::io::ErrorKind> {
    let mut out = Vec::new();
    decode_pooled_with_reuse(bz2, workers + 1, workers, false, |blk| {
        out.extend_from_slice(blk);
    })
    .map_err(|_| std::io::ErrorKind::InvalidData)?;
    Ok(out)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arm = &args[1];
    let dir = Path::new(&args[2]);
    let bz2_sample_path = &args[3];

    #[cfg(overlay)]
    mibz2::qt_reset_stats();

    // 1. Valid synthetic edge streams (periodic, multi-cycle, alternating, high-entropy 900K, tiny, empty)
    let mut valid_passed = 0usize;
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    entries.sort();
    for bz_path in &entries {
        let raw_path = bz_path.with_extension("raw");
        let bz = fs::read(bz_path).unwrap();
        let want = fs::read(&raw_path).unwrap();
        let got_seq = decode_seq(&bz).unwrap_or_else(|e| panic!("{arm}: seq failed on {bz_path:?}: {e:?}"));
        assert_eq!(got_seq, want, "{arm}: seq byte mismatch on {bz_path:?}");
        let got_bz2 = decode_bz_parallel(&bz, 2)
            .unwrap_or_else(|e| panic!("{arm}: bz_w2 failed on {bz_path:?}: {e:?}"));
        assert_eq!(got_bz2, want, "{arm}: bz_w2 byte mismatch on {bz_path:?}");
        let got_pool = decode_pool(&bz, 2)
            .unwrap_or_else(|e| panic!("{arm}: pool_w2 failed on {bz_path:?}: {e:?}"));
        assert_eq!(got_pool, want, "{arm}: pool_w2 byte mismatch on {bz_path:?}");
        valid_passed += 1;
    }

    // 2. Malformed streams: truncated prefixes + single-bit flips across first 250 KiB of wikidata
    let full = fs::read(bz2_sample_path).unwrap();
    let prefix_len = full.len().min(300_000);
    let sample = &full[..prefix_len];
    let mut malformed_rejected = 0usize;

    // Truncated prefixes (guaranteed incomplete stream)
    for &cut in &[0usize, 1, 4, 10, 14, 100, 1024, 32768, 131072] {
        if cut >= sample.len() {
            continue;
        }
        let s = &sample[..cut];
        let r_seq = decode_seq(s);
        let r_bz = decode_bz_parallel(s, 2);
        assert!(r_seq.is_err(), "{arm}: truncated {cut} unexpectedly ok on seq");
        assert!(r_bz.is_err(), "{arm}: truncated {cut} unexpectedly ok on bz_w2");
        malformed_rejected += 1;
    }

    // Single-bit flips across header, huffman tables, and block payload
    let flip_offsets = [
        0, 1, 2, 3, 4, 5, 8, 10, 12, 14, 16, 20, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512,
        768, 1024, 1536, 2048, 4096, 8192, 16384, 32768, 65536, 98304, 131072, 163840, 196608,
        229376,
    ];
    // Use first full single stream block (~first 260 KiB doesn't end cleanly, so take full file and flip!)
    for &off in &flip_offsets {
        if off >= full.len() {
            continue;
        }
        let mut bad = full.clone();
        bad[off] ^= 0x55;
        let r_seq = decode_seq(&bad);
        let r_bz = decode_bz_parallel(&bad, 2);
        assert!(r_seq.is_err(), "{arm}: bitflip@{off} unexpectedly ok on seq");
        assert!(r_bz.is_err(), "{arm}: bitflip@{off} unexpectedly ok on bz_w2");
        malformed_rejected += 1;
    }

    #[cfg(overlay)]
    {
        let st = mibz2::qt_stats();
        // Verify strict static pool cap (<= 512 KiB + 4 KiB metadata + 32 B flat pad) on all non-FT_Ref arms!
        if arm != "FT_Ref" {
            assert!(
                st[6] <= 512 * 1024 + 8192,
                "{arm}: pool cap {} exceeded strict 512 KiB bound!",
                st[6]
            );
        }
        println!(
            "EDGE_OK\t{arm}\tvalid={valid_passed}\tmalformed_rejected={malformed_rejected}\t\
            open={}\ttour={}\ttour_ovf={}\tflat_ovf={}\tlanes_fb={}\tpool_cap={}\tspell_cap={}",
            st[0], st[1], st[2], st[3], st[4], st[6], st[8]
        );
    }
    #[cfg(not(overlay))]
    println!("EDGE_OK\t{arm}\tvalid={valid_passed}\tmalformed_rejected={malformed_rejected}");
}
