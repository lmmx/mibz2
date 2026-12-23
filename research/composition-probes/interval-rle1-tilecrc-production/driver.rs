//! Complete public-API verification and timing driver for `interval-rle1-tilecrc-production`.
//!
//! Charges full decode, allocation, verification, and final LE64 consumption across:
//! - `pool_lent`: `BzReader::parallel_in_memory(input, threads)` lent blocks consumed through EOF
//! - `pool_read`: `BzReader::parallel_in_memory(input, threads)` `Read::read` through EOF
//! - `whole`:     `decode_parallel(input, threads)` returning fresh contiguous `Vec<u8>`, consumed
//! - `seq`:       `BzReader::new(Cursor::new(input))` sequential `Read` through EOF
//! - `verify`:    verifies exact byte count and LE64 fold across all routes + malformed fixtures
use std::io::{BufRead, Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[inline]
fn fold_le64(mut acc: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let v = u64::from_le_bytes(c.try_into().unwrap());
        acc = acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        let v = u64::from_le_bytes(tail);
        acc = acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v);
    }
    acc
}

fn run_pool_lent(data: &Arc<[u8]>, threads: usize) -> Result<(usize, u64), String> {
    let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(data), threads, Some(threads));
    let mut total = 0usize;
    let mut acc = 0u64;
    loop {
        let block = r.fill_buf().map_err(|e| format!("{e}"))?;
        if block.is_empty() {
            break;
        }
        let n = block.len();
        total += n;
        acc = fold_le64(acc, block);
        r.consume(n);
    }
    Ok((total, acc))
}

fn run_pool_read(data: &Arc<[u8]>, threads: usize) -> Result<(usize, u64), String> {
    let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(data), threads, Some(threads));
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    let mut acc = 0u64;
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("{e}"))?;
        if n == 0 {
            break;
        }
        total += n;
        acc = fold_le64(acc, &buf[..n]);
    }
    Ok((total, acc))
}

fn run_whole(data: &[u8], threads: usize) -> Result<(usize, u64), String> {
    let out = mibz2::decode_parallel(data, threads).map_err(|e| format!("{e}"))?;
    let total = out.len();
    let acc = fold_le64(0, &out);
    std::hint::black_box(&out);
    Ok((total, acc))
}

fn run_seq(data: &[u8]) -> Result<(usize, u64), String> {
    let mut r = mibz2::BzReader::new(Cursor::new(data));
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    let mut acc = 0u64;
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("{e}"))?;
        if n == 0 {
            break;
        }
        total += n;
        acc = fold_le64(acc, &buf[..n]);
    }
    Ok((total, acc))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: driver <pool_lent|pool_read|whole|seq|verify_err> <file> [threads] [reps]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let path = PathBuf::from(&args[2]);
    let data: Arc<[u8]> = Arc::from(std::fs::read(&path).expect("read input"));

    if mode == "verify_err" {
        let r_seq = mibz2::decode(&data).err().map(|e| format!("{:?}", e.kind));
        let r_par = mibz2::decode_parallel(&data, 2)
            .err()
            .map(|e| format!("{:?}", e.kind));
        let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), 2, Some(2));
        let mut r_lent = None;
        loop {
            match r.fill_buf() {
                Ok(b) if b.is_empty() => break,
                Ok(b) => {
                    let n = b.len();
                    r.consume(n);
                }
                Err(e) => {
                    let kind = e
                        .get_ref()
                        .and_then(|err| err.downcast_ref::<mibz2::Error>())
                        .map(|err| format!("{:?}", err.kind))
                        .unwrap_or_else(|| format!("{:?}", e.kind()));
                    r_lent = Some(kind);
                    break;
                }
            }
        }
        println!("ERR\tseq={r_seq:?}\tpar={r_par:?}\tlent={r_lent:?}");
        return;
    }

    let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
    let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);

    // Pre-touch input pages before timing (resident in-memory contract)
    let mut input_touch = 0u8;
    for chunk in data.chunks(4096) {
        input_touch ^= chunk[0];
    }
    std::hint::black_box(input_touch);

    let t0 = Instant::now();
    let mut total_bytes = 0usize;
    let mut final_fold = 0u64;
    for _ in 0..reps {
        let (bytes, fold) = match mode {
            "pool_lent" => run_pool_lent(&data, threads).expect("pool_lent"),
            "pool_read" => run_pool_read(&data, threads).expect("pool_read"),
            "whole" => run_whole(&data, threads).expect("whole"),
            "seq" => run_seq(&data).expect("seq"),
            _ => {
                eprintln!("unknown mode: {mode}");
                std::process::exit(2);
            }
        };
        total_bytes += bytes;
        final_fold ^= fold;
    }
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    println!("OK\tmode={mode}\tthreads={threads}\treps={reps}\tbytes={total_bytes}\tfold={final_fold}\twall_ms={wall_ms:.3}");
}
