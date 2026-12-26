//! Exactness check on held-out corpora and malformed inputs comparing:
//! - `decode_into_with_stats` (internal callback)
//! - `BzReader::parallel_in_memory_as` (`fill_buf` lending path)
//! - `BzReader::parallel` (streaming reference)

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::fs;
use std::io::{BufRead, Cursor, Read};
use std::sync::Arc;

fn drain_lent(data: Arc<[u8]>, threads: usize) -> Result<(Vec<u8>, u64), (Vec<u8>, std::io::ErrorKind, String)> {
    let workers = threads.saturating_sub(1);
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let mut out = Vec::new();
    let mut blocks = 0u64;
    loop {
        match r.fill_buf() {
            Ok([]) => return Ok((out, blocks)),
            Ok(b) => {
                out.extend_from_slice(b);
                let n = b.len();
                blocks += 1;
                r.consume(n);
            }
            Err(e) => return Err((out, e.kind(), e.to_string())),
        }
    }
}

fn drain_ref(data: Arc<[u8]>, threads: usize) -> Result<Vec<u8>, (Vec<u8>, std::io::ErrorKind, String)> {
    let mut r = BzReader::parallel(Cursor::new(data), threads);
    let mut out = Vec::new();
    match r.read_to_end(&mut out) {
        Ok(_) => Ok(out),
        Err(e) => Err((out, e.kind(), e.to_string())),
    }
}

fn hash64(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    assert!(!paths.is_empty(), "pass corpus paths");
    for path in &paths {
        let raw: Arc<[u8]> = fs::read(path).unwrap().into();
        let ref_bytes = drain_ref(raw.clone(), 4).expect("reference decode succeeds");
        let want_hash = hash64(&ref_bytes);
        for t in [1, 2, 4, 10] {
            let (got, blocks) = drain_lent(raw.clone(), t).expect("lent decode succeeds");
            assert_eq!(got.len(), ref_bytes.len(), "{path} t={t} len");
            assert_eq!(hash64(&got), want_hash, "{path} t={t} hash");
            let mut int_out = Vec::with_capacity(ref_bytes.len());
            let stats = decode_into_with_stats(&raw, t, |b| int_out.extend_from_slice(b))
                .expect("internal decode succeeds");
            assert_eq!(int_out.len(), ref_bytes.len(), "{path} t={t} int len");
            assert_eq!(hash64(&int_out), want_hash, "{path} t={t} int hash");
            assert_eq!(blocks, stats.blocks_delivered, "{path} t={t} blocks");
            // Verify malformed parity on truncated, trailing-junk, and single-bit-flip variants
            if path.ends_with("wikidata.bz2") || path.ends_with("text.bz2") || path.ends_with("runs.bz2") {
                let mut cases: Vec<(&str, Vec<u8>)> = vec![
                    ("trunc_half", raw[..raw.len() / 2].to_vec()),
                    ("trunc_end1", raw[..raw.len() - 1].to_vec()),
                ];
                let mut trail = raw.to_vec();
                trail.extend_from_slice(b"junk");
                cases.push(("trailing", trail));
                for i in 0..8 {
                    let mut flip = raw.to_vec();
                    let pos = (i * 997 + 17) % flip.len();
                    flip[pos] ^= 1 << (i % 8);
                    cases.push(("flip", flip));
                }
                for (tag, bad) in cases {
                    let bad_arc: Arc<[u8]> = bad.into();
                    let r_want = drain_ref(bad_arc.clone(), t);
                    let r_got = drain_lent(bad_arc.clone(), t).map(|(v, _)| v);
                    assert_eq!(r_got, r_want, "{path} t={t} malformed={tag}");
                }
            }
        }
        println!("PASS {path} bytes={} fnv64={want_hash:016x}", ref_bytes.len());
    }
}
