#![forbid(unsafe_code)]
//! Unified verification and paid whole-contract benchmark driver for
//! `decoder-composition--cross-stage-whole-output-survival`.
//!
//! Routes:
//!   - `seq`    : `mibz2::decode(&input)` (1T)
//!   - `pool`   : `BzReader::parallel_in_memory_as(Arc, threads, Some(workers))` (borrowed pool)
//!   - `bz`     : `BzReader::parallel(Cursor::new(&input[..]), threads)` (public `Read`, #3468 4-7T OpenCells)
//!   - `whole`  : `mibz2::decode_parallel(&input, threads)` (complete contiguous `Vec<u8>`)
//!   - `direct` : `#3486` `mibz2::placed::contiguous::budget::probe(&input, threads, workers, 1 << 30)` (with `pooled-division`)

use std::hint::black_box;
use std::io::{BufRead, Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// Exact byte-order-independent chunk-invariant FNV-1a 64-bit hash (used in `verify`).
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Fast full-byte consumer (>20 GB/s): touches every single byte and cache line so the OS
/// cannot defer page faults or lazy zeroing while adding minimal consumer overhead.
#[inline]
fn consume_all_bytes(bytes: &[u8], state: &mut (u64, u64, u64, u64)) {
    let (mut s0, mut s1, mut s2, mut s3) = *state;
    let mut chunks = bytes.chunks_exact(32);
    for c in &mut chunks {
        let w0 = u64::from_le_bytes(c[0..8].try_into().unwrap());
        let w1 = u64::from_le_bytes(c[8..16].try_into().unwrap());
        let w2 = u64::from_le_bytes(c[16..24].try_into().unwrap());
        let w3 = u64::from_le_bytes(c[24..32].try_into().unwrap());
        s0 = s0.wrapping_add(w0).rotate_left(5);
        s1 = s1.wrapping_add(w1).rotate_left(7);
        s2 = s2.wrapping_add(w2).rotate_left(11);
        s3 = s3.wrapping_add(w3).rotate_left(13);
    }
    for &b in chunks.remainder() {
        s0 = s0.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(b);
    }
    *state = (s0, s1, s2, s3);
}

#[inline]
fn finish_fold(state: (u64, u64, u64, u64)) -> u64 {
    state.0 ^ state.1.rotate_left(17) ^ state.2.rotate_left(31) ^ state.3.rotate_left(47)
}

fn verify_corpus(path: &Path) -> (usize, u64) {
    let data: Arc<[u8]> = Arc::from(std::fs::read(path).expect("read corpus"));
    let seq = mibz2::decode(&data).expect("seq decode");
    let h_seq = fnv1a64(&seq);

    // 1. pool_reader (2W and 4W)
    for w in [2usize, 4usize] {
        let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), w + 1, Some(w));
        let mut out = Vec::with_capacity(seq.len());
        r.read_to_end(&mut out).expect("pool read_to_end");
        assert_eq!(out.len(), seq.len(), "pool({w}) len mismatch on {path:?}");
        assert_eq!(fnv1a64(&out), h_seq, "pool({w}) hash mismatch on {path:?}");
    }

    // 2. BzReader::parallel (2T and 4T — exercises #3468 4-7T OpenCells)
    for t in [2usize, 4usize] {
        let mut r = mibz2::BzReader::parallel(Cursor::new(Arc::clone(&data)), t);
        let mut out = Vec::with_capacity(seq.len());
        r.read_to_end(&mut out).expect("bz read_to_end");
        assert_eq!(out.len(), seq.len(), "bz({t}) len mismatch on {path:?}");
        assert_eq!(fnv1a64(&out), h_seq, "bz({t}) hash mismatch on {path:?}");
    }

    // 3. decode_parallel (2T and 4T)
    for t in [2usize, 4usize] {
        let out = mibz2::decode_parallel(&data, t).expect("decode_parallel");
        assert_eq!(out.len(), seq.len(), "whole({t}) len mismatch on {path:?}");
        assert_eq!(fnv1a64(&out), h_seq, "whole({t}) hash mismatch on {path:?}");
    }

    // 4. direct (#3486 bounded direct placement, when pooled-division is enabled)
    #[cfg(feature = "pooled-division")]
    for t in [2usize, 4usize] {
        let (out, _w) =
            mibz2::placed::contiguous::budget::probe(&data, t, t, 1 << 30).expect("direct probe");
        assert_eq!(out.len(), seq.len(), "direct({t}) len mismatch on {path:?}");
        assert_eq!(fnv1a64(&out), h_seq, "direct({t}) hash mismatch on {path:?}");
    }

    // Synthetic malformed checks on this corpus
    let trunc_err = mibz2::decode(&data[..data.len() / 2])
        .expect_err("truncated accepted")
        .kind;
    let trunc_par = mibz2::decode_parallel(&data[..data.len() / 2], 2)
        .expect_err("truncated parallel accepted")
        .kind;
    let mut bad_crc = data.to_vec();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xFF;
    let crc_err = mibz2::decode(&bad_crc)
        .expect_err("bad crc accepted")
        .kind;
    let crc_par = mibz2::decode_parallel(&bad_crc, 2)
        .expect_err("bad crc parallel accepted")
        .kind;
    let _ = (trunc_err, trunc_par, crc_err, crc_par);

    (seq.len(), h_seq)
}

fn run_verify(corpora_dir: &Path, malformed_dir: &Path) {
    let names = [
        "wikidata.bz2",
        "text.bz2",
        "runs.bz2",
        "pattern.bz2",
        "random.bz2",
        "records.bz2",
    ];
    for name in names {
        let p = corpora_dir.join(name);
        if p.exists() {
            let (len, h) = verify_corpus(&p);
            println!("CORPUS\t{name}\t{len}\t{h:#018x}");
        }
    }

    // Malformed fixtures: print exact ErrorKind on seq + parallel + direct
    if malformed_dir.exists() {
        let mut entries: Vec<_> = std::fs::read_dir(malformed_dir)
            .expect("read malformed dir")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "bz2"))
            .collect();
        entries.sort();
        for p in entries {
            let data = std::fs::read(&p).expect("read malformed");
            let name = p.file_name().unwrap().to_string_lossy();
            let k_seq = format!("{:?}", mibz2::decode(&data).map(|v| (v.len(), fnv1a64(&v))));
            let k_par = format!(
                "{:?}",
                mibz2::decode_parallel(&data, 2).map(|v| (v.len(), fnv1a64(&v)))
            );
            let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::from(data.as_slice()), 3, Some(2));
            let mut buf = Vec::new();
            let k_pool = match r.read_to_end(&mut buf) {
                Ok(_) => format!("Ok(({}, {}))", buf.len(), fnv1a64(&buf)),
                Err(e) => format!("Err({:?})", e.kind()),
            };
            println!("MALFORMED\t{name}\t{k_seq}\t{k_par}\t{k_pool}");
        }
    }

    // Synthetic malformed suite (empty, bad header, bad block magic, truncated header, truncated mid-block)
    let synthetics: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("bad_hdr", b"BZh0".to_vec()),
        ("bad_level", b"BZh\x30\x31\x41\x59\x26\x53\x59".to_vec()),
        ("bad_magic", b"BZh9\x00\x00\x00\x00\x00\x00".to_vec()),
        ("trunc_hdr", b"BZh9\x31\x41\x59".to_vec()),
    ];
    for (label, bytes) in synthetics {
        let k_seq = format!("{:?}", mibz2::decode(&bytes).map_err(|e| e.kind));
        let k_par = format!("{:?}", mibz2::decode_parallel(&bytes, 2).map_err(|e| e.kind));
        println!("SYNTH_MAL\t{label}\t{k_seq}\t{k_par}");
    }
}

fn run_one(path: &Path, route: &str, threads: usize, workers: usize) {
    let input: Arc<[u8]> = Arc::from(std::fs::read(path).expect("read input"));
    let mut fold_state = (0u64, 0u64, 0u64, 0u64);
    let mut total = 0usize;
    let mut actual_w = workers;

    let t0 = Instant::now();
    let api_ns: u128;
    let wall_ns: u128;

    match route {
        "seq" => {
            let out = mibz2::decode(&input).expect("seq decode");
            api_ns = t0.elapsed().as_nanos();
            total = out.len();
            consume_all_bytes(&out, &mut fold_state);
            black_box(&out);
            drop(out);
            wall_ns = t0.elapsed().as_nanos();
            actual_w = 1;
        }
        "pool" => {
            let mut r =
                mibz2::BzReader::parallel_in_memory_as(Arc::clone(&input), threads, Some(workers));
            loop {
                let buf = r.fill_buf().expect("pool fill_buf");
                if buf.is_empty() {
                    break;
                }
                let n = buf.len();
                total += n;
                consume_all_bytes(buf, &mut fold_state);
                black_box(buf);
                r.consume(n);
            }
            drop(r);
            api_ns = t0.elapsed().as_nanos();
            wall_ns = api_ns;
        }
        "bz" => {
            let mut r = mibz2::BzReader::parallel(Cursor::new(Arc::clone(&input)), threads);
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = r.read(&mut buf).expect("bz read");
                if n == 0 {
                    break;
                }
                total += n;
                consume_all_bytes(&buf[..n], &mut fold_state);
                black_box(&buf[..n]);
            }
            drop(r);
            api_ns = t0.elapsed().as_nanos();
            wall_ns = api_ns;
            actual_w = threads;
        }
        "whole" => {
            let out = mibz2::decode_parallel(&input, threads).expect("decode_parallel");
            api_ns = t0.elapsed().as_nanos();
            total = out.len();
            consume_all_bytes(&out, &mut fold_state);
            black_box(&out);
            drop(out);
            wall_ns = t0.elapsed().as_nanos();
            actual_w = threads;
        }
        #[cfg(feature = "pooled-division")]
        "direct" => {
            let (out, used_w) =
                mibz2::placed::contiguous::budget::probe(&input, threads, workers, 1 << 30)
                    .expect("direct probe");
            api_ns = t0.elapsed().as_nanos();
            total = out.len();
            consume_all_bytes(&out, &mut fold_state);
            black_box(&out);
            drop(out);
            wall_ns = t0.elapsed().as_nanos();
            actual_w = used_w;
        }
        other => panic!("unknown route: {other}"),
    }

    let h = finish_fold(fold_state);
    println!("ONE\t{total}\t{h:#018x}\t{api_ns}\t{wall_ns}\t{actual_w}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify") => {
            let corpora = Path::new(&args[2]);
            let malformed = Path::new(&args[3]);
            run_verify(corpora, malformed);
        }
        Some("one") => {
            let path = Path::new(&args[2]);
            let route = args[3].as_str();
            let threads: usize = args[4].parse().expect("threads");
            let workers: usize = args
                .get(5)
                .map(|s| s.parse().expect("workers"))
                .unwrap_or(threads);
            run_one(path, route, threads, workers);
        }
        _ => {
            eprintln!("usage: driver verify <corpora_dir> <malformed_dir>");
            eprintln!("       driver one <file> <seq|pool|bz|whole|direct> <threads> [workers]");
            std::process::exit(2);
        }
    }
}
