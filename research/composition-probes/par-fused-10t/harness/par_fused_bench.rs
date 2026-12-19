//! Unmodified A/B benchmark driver for `bench-par-fused-i9`.
//!
//! Modes:
//!   - `10t_stream`:          `StreamDecoder::new(threads, 4 * threads, Kernels::detect())`
//!   - `10t_direct`:          `mibz2::decode_parallel(&data, threads)`
//!   - `10t_inmem`:           `BzReader::parallel_in_memory(Arc::<[u8]>::from(data), threads)` (lent)
//!   - `10t_par_fused`:       `mibz2::pooled::par_fused::decode_into(&data, threads, sink)` (`par-fused` feature)
//!   - `10t_par_fused_inmem`: `BzReader::parallel_in_memory(Arc::<[u8]>::from(data), threads)` (`par-fused` feature, lent)
//!   - `read_only`:           startup + input read control for `perf stat` accounting
//!
//! Usage:
//!   par_fused_bench --mode MODE --file PATH [--threads 10] [--verify-sha]
//!                   [--expect-bytes N] [--expect-sha HEX]

use std::hint::black_box;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

use mibz2::parallel::StreamDecoder;
use mibz2::{BzReader, Kernels};

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let rem = data.len() % 64;
    let pad_len = if rem < 56 { 56 - rem } else { 120 - rem };
    let total_chunks = (data.len() + pad_len + 8) / 64;

    let mut tail = [0u8; 128];
    let full = data.len() - rem;
    tail[..rem].copy_from_slice(&data[full..]);
    tail[rem] = 0x80;
    let tail_len = rem + pad_len + 8;
    tail[tail_len - 8..tail_len].copy_from_slice(&bit_len.to_be_bytes());

    let mut compress = |chunk: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let delta = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(delta[i]);
        }
    };

    for i in 0..full / 64 {
        compress(&data[i * 64..(i + 1) * 64]);
    }
    for i in 0..(total_chunks - full / 64) {
        compress(&tail[i * 64..(i + 1) * 64]);
    }
    let mut s = String::with_capacity(64);
    for v in h {
        s.push_str(&format!("{v:08x}"));
    }
    s
}

#[derive(Clone, Copy, Default)]
struct ProcUsage {
    user_s: f64,
    sys_s: f64,
    minflt: i64,
}

fn read_proc_usage() -> ProcUsage {
    #[cfg(target_os = "linux")]
    {
        // Read /proc/self/stat (fields 10=minflt, 14=utime, 15=stime in clock ticks) — safe std only.
        let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
            return ProcUsage::default();
        };
        let Some(rparen) = stat.rfind(')') else {
            return ProcUsage::default();
        };
        let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
        // After ") ", field index 0 is state (field 3), so field k is at index k - 3.
        let minflt = fields
            .get(7)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let utime = fields
            .get(11)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        let stime = fields
            .get(12)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        // Linux USER_HZ is 100 on x86_64/aarch64.
        ProcUsage {
            user_s: utime / 100.0,
            sys_s: stime / 100.0,
            minflt,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        ProcUsage::default()
    }
}

fn read_vm_hwm_kb() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn run_stream(data: &[u8], threads: usize, keep_bytes: bool) -> (usize, Option<Vec<u8>>) {
    let dec = StreamDecoder::new(threads, 4 * threads.max(1), Kernels::detect());
    let mut total = 0usize;
    let mut collected = if keep_bytes { Some(Vec::new()) } else { None };
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        while let Some(block) = dec.read_block(spent).transpose() {
            let block = block.expect("stream decode failed");
            total += block.len();
            if let Some(ref mut out) = collected {
                out.extend_from_slice(&block);
            } else if !block.is_empty() {
                black_box(block[0]);
                black_box(block[block.len() - 1]);
            }
            spent = block;
        }
    });
    (total, collected)
}

fn run_inmem_lent(
    data: Arc<[u8]>,
    threads: usize,
    force_pool: bool,
    keep_bytes: bool,
) -> (usize, Option<Vec<u8>>) {
    let mut reader = if force_pool {
        BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)))
    } else {
        BzReader::parallel_in_memory(data, threads)
    };
    let mut total = 0usize;
    let mut collected = if keep_bytes { Some(Vec::new()) } else { None };
    loop {
        let buf = reader.fill_buf().expect("parallel_in_memory failed");
        if buf.is_empty() {
            break;
        }
        total += buf.len();
        if let Some(ref mut out) = collected {
            out.extend_from_slice(buf);
        } else {
            black_box(buf[0]);
            black_box(buf[buf.len() - 1]);
        }
        let n = buf.len();
        reader.consume(n);
    }
    (total, collected)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = String::new();
    let mut file = String::new();
    let mut threads: usize = 10;
    let mut verify_sha = false;
    let mut force_pool = false;
    let mut expect_bytes: Option<usize> = None;
    let mut expect_sha: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" => {
                i += 1;
                mode = args[i].clone();
            }
            "--file" => {
                i += 1;
                file = args[i].clone();
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("bad --threads");
            }
            "--verify-sha" => verify_sha = true,
            "--force-pool" => force_pool = true,
            "--expect-bytes" => {
                i += 1;
                expect_bytes = Some(args[i].parse().expect("bad --expect-bytes"));
            }
            "--expect-sha" => {
                i += 1;
                expect_sha = Some(args[i].clone());
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    let data = std::fs::read(&file).expect("failed to read input file");
    let in_bytes = data.len();
    let arc_data: Option<Arc<[u8]>> = if mode == "10t_inmem" || mode == "10t_par_fused_inmem" {
        Some(Arc::<[u8]>::from(data.as_slice()))
    } else {
        None
    };

    let u0 = read_proc_usage();
    let t0 = Instant::now();
    let (out_bytes, maybe_out) = match mode.as_str() {
        "read_only" => {
            black_box(data.len());
            if !data.is_empty() {
                black_box(data[0]);
                black_box(data[data.len() - 1]);
            }
            (0usize, None)
        }
        "10t_stream" => run_stream(&data, threads, verify_sha),
        "10t_direct" => {
            let out = mibz2::decode_parallel(&data, threads).expect("decode_parallel failed");
            let n = out.len();
            if !out.is_empty() {
                black_box(out[0]);
                black_box(out[n - 1]);
            }
            (n, if verify_sha { Some(out) } else { None })
        }
        "10t_inmem" | "10t_par_fused_inmem" => {
            run_inmem_lent(arc_data.unwrap(), threads, force_pool, verify_sha)
        }
        #[cfg(feature = "par-fused")]
        "10t_par_fused" => {
            let mut total = 0usize;
            let mut collected = if verify_sha { Some(Vec::new()) } else { None };
            mibz2::pooled::par_fused::decode_into(&data, threads, |blk| {
                total += blk.len();
                if let Some(ref mut out) = collected {
                    out.extend_from_slice(blk);
                } else if !blk.is_empty() {
                    black_box(blk[0]);
                    black_box(blk[blk.len() - 1]);
                }
            })
            .expect("par_fused::decode_into failed");
            (total, collected)
        }
        other => panic!("unknown or disabled --mode {other}"),
    };
    let wall_s = t0.elapsed().as_secs_f64();
    let u1 = read_proc_usage();
    let rss_kb = read_vm_hwm_kb();

    if mode != "read_only" {
        if let Some(exp) = expect_bytes {
            assert_eq!(out_bytes, exp, "decoded byte count mismatch");
        }
    }
    let sha = maybe_out.as_deref().map(sha256_hex);
    if let (Some(got), Some(exp)) = (&sha, &expect_sha) {
        assert_eq!(got, exp, "decoded SHA-256 mismatch");
    }
    let sha_json = match sha {
        Some(s) => format!("\"{s}\""),
        None => "null".to_string(),
    };
    println!(
        "{{\"mode\":\"{mode}\",\"threads\":{threads},\"in_bytes\":{in_bytes},\"out_bytes\":{out_bytes},\"wall_s\":{wall_s:.6},\"user_s\":{:.6},\"sys_s\":{:.6},\"cpu_s\":{:.6},\"minflt\":{},\"rss_kb\":{rss_kb},\"sha256\":{sha_json}}}",
        (u1.user_s - u0.user_s).max(0.0),
        (u1.sys_s - u0.sys_s).max(0.0),
        ((u1.user_s - u0.user_s) + (u1.sys_s - u0.sys_s)).max(0.0),
        (u1.minflt - u0.minflt).max(0),
    );
}
