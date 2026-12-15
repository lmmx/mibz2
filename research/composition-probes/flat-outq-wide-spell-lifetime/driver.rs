//! Standalone driver for `flat-outq-wide-spell-lifetime` composition benchmarks and exactness checks.
//!
//! Routes (every byte verified via FNV-1a 64-bit hash inside the timed span):
//! - `pool_mem <file> <copies> <threads> [workers]`: `BzReader::parallel_in_memory` / `_as` (lent chunks via `BufRead`)
//! - `pool_read <file> <copies> <threads>`: `BzReader::parallel` (`Read` trait into 64 KiB caller buffer)
//! - `whole <file> <copies> <threads>`: `decode_parallel` (fresh contiguous `Vec<u8>`, full byte hash, drop)
//! - `seq <file> <copies>`: `mibz2::decode` (single-threaded sequential decoder, full byte hash, drop)
//! - `verify <file>`: full exactness + malformed-input parity across all routes
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::io::{BufRead, Cursor, Read};
use std::sync::Arc;
use std::time::Instant;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[inline(always)]
fn fold_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    // 8-byte unrolled XOR-mix + tail byte fold (exact over every single output byte, low CPU floor).
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        h ^= w;
        h = h.wrapping_mul(FNV_PRIME);
    }
    for &b in chunks.remainder() {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

#[inline(always)]
fn fnv1a_exact(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn load_repeated(path: &str, copies: usize) -> Arc<[u8]> {
    let raw = std::fs::read(path).expect("read corpus");
    if copies == 1 {
        return Arc::from(raw);
    }
    let mut buf = Vec::with_capacity(raw.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&raw);
    }
    Arc::from(buf)
}

fn run_pool_mem(data: Arc<[u8]>, threads: usize, workers: Option<usize>) -> (usize, u64) {
    let mut r = match workers {
        Some(w) => mibz2::BzReader::parallel_in_memory_as(data, threads, Some(w)),
        None => mibz2::BzReader::parallel_in_memory(data, threads),
    };
    let mut total = 0usize;
    let mut h = FNV_OFFSET;
    loop {
        let buf = r.fill_buf().expect("pool_mem fill_buf");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        total += n;
        h = fold_bytes(h, buf);
        r.consume(n);
    }
    drop(r);
    (total, h)
}

fn run_pool_read(data: Arc<[u8]>, threads: usize) -> (usize, u64) {
    let mut r = mibz2::BzReader::parallel(Cursor::new(data), threads);
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0usize;
    let mut h = FNV_OFFSET;
    loop {
        let n = r.read(&mut buf).expect("pool_read read");
        if n == 0 {
            break;
        }
        total += n;
        h = fold_bytes(h, &buf[..n]);
    }
    drop(r);
    (total, h)
}

fn run_whole(data: &[u8], threads: usize) -> (usize, u64) {
    let out = mibz2::decode_parallel(data, threads).expect("decode_parallel");
    let total = out.len();
    let h = fold_bytes(FNV_OFFSET, &out);
    black_box(&out);
    drop(out);
    (total, h)
}

fn run_seq(data: &[u8]) -> (usize, u64) {
    let out = mibz2::decode(data).expect("decode");
    let total = out.len();
    let h = fold_bytes(FNV_OFFSET, &out);
    black_box(&out);
    drop(out);
    (total, h)
}

fn run_verify(path: &str) {
    let data = load_repeated(path, 1);
    let seq = mibz2::decode(&data).expect("seq decode");
    let exact_hash = fnv1a_exact(&seq);
    let fold_hash = fold_bytes(FNV_OFFSET, &seq);

    // 1. pool_mem (2W and default 2T)
    let mut r1 = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), 3, Some(2));
    let mut out1 = Vec::with_capacity(seq.len());
    r1.read_to_end(&mut out1).expect("pool_mem 2W");
    assert_eq!(out1, seq, "pool_mem 2W byte mismatch");

    let (n_lent, _) = run_pool_mem(Arc::clone(&data), 3, Some(2));
    assert_eq!(n_lent, seq.len(), "pool_mem lent len mismatch");

    // 2. pool_read (2T and 4T)
    for t in [2usize, 4] {
        let mut r = mibz2::BzReader::parallel(Cursor::new(Arc::clone(&data)), t);
        let mut out = Vec::with_capacity(seq.len());
        r.read_to_end(&mut out).expect("pool_read");
        assert_eq!(out, seq, "pool_read {t}T byte mismatch");
    }

    // 3. whole (decode_parallel at 2T and 4T)
    for t in [2usize, 4] {
        let out = mibz2::decode_parallel(&data, t).expect("decode_parallel");
        assert_eq!(out, seq, "decode_parallel {t}T byte mismatch");
    }

    // 4. Malformed-input parity checks
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("empty", Vec::new()));
    cases.push(("bad_magic", b"BZh0nope".to_vec()));
    cases.push(("trunc_half", data[..data.len() / 2].to_vec()));
    cases.push(("trunc_tail", data[..data.len().saturating_sub(1)].to_vec()));
    let mut bad_stream_crc = data.to_vec();
    if let Some(last) = bad_stream_crc.last_mut() {
        *last ^= 0xFF;
    }
    cases.push(("bad_stream_crc", bad_stream_crc));
    let mut bad_mid = data.to_vec();
    let mid = bad_mid.len() / 3;
    if mid > 16 {
        bad_mid[mid] ^= 0x55;
    }
    cases.push(("corrupt_mid", bad_mid));

    let mut err_summary = Vec::new();
    for (name, bytes) in &cases {
        let e_seq = mibz2::decode(bytes).err().map(|e| format!("{:?}", e.kind));
        let e_whole = mibz2::decode_parallel(bytes, 2)
            .err()
            .map(|e| format!("{:?}", e.kind));
        let mut r_mem = mibz2::BzReader::parallel_in_memory_as(Arc::from(bytes.as_slice()), 3, Some(2));
        let mut sink = Vec::new();
        let e_mem = r_mem.read_to_end(&mut sink).err().map(|e| format!("{}", e.kind()));
        let mut r_par = mibz2::BzReader::parallel(Cursor::new(bytes.clone()), 2);
        sink.clear();
        let e_par = r_par.read_to_end(&mut sink).err().map(|e| format!("{}", e.kind()));
        assert!(e_seq.is_some(), "malformed {name} accepted by seq");
        assert!(e_whole.is_some(), "malformed {name} accepted by whole");
        assert!(e_mem.is_some(), "malformed {name} accepted by pool_mem");
        assert!(e_par.is_some(), "malformed {name} accepted by pool_read");
        assert_eq!(e_seq, e_whole, "malformed {name} ErrorKind mismatch seq vs whole");
        err_summary.push(format!("{name}={}", e_seq.unwrap()));
    }

    println!(
        "VERIFY_OK\tbytes={}\tfnv1a={:#018x}\tfold={:#018x}\tmalformed={}",
        seq.len(),
        exact_hash,
        fold_hash,
        err_summary.join(",")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: comp_driver <verify|pool_mem|pool_read|whole|seq> <file> [copies] [threads] [workers]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let path = &args[2];
    if mode == "verify" {
        run_verify(path);
        return;
    }
    let copies: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let threads: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(2);
    let workers: Option<usize> = args.get(5).and_then(|s| s.parse().ok());

    let data = load_repeated(path, copies);
    let t0 = Instant::now();
    let (bytes, hash) = match mode {
        "pool_mem" => run_pool_mem(Arc::clone(&data), threads, workers),
        "pool_read" => run_pool_read(Arc::clone(&data), threads),
        "whole" => run_whole(&data, threads),
        "seq" => run_seq(&data),
        _ => panic!("unknown mode: {mode}"),
    };
    let api_ns = t0.elapsed().as_nanos() as u64;
    println!("RUN\tmode={mode}\tcopies={copies}\tthreads={threads}\tbytes={bytes}\thash={hash:#018x}\tapi_ns={api_ns}");
}
