//! Breadth harness for `bench-par-fused-lowt-i9` (1-4T pinned & unpinned + all_6t).
//!
//! Compares shipped `stream_default` and `inmem_default` against:
//! - strict `par_fused_into` / `par_fused_inmem` (`threads` total OS threads: `threads - 1`
//!   background + calling thread), and
//! - spare-core parity `par_fused_spare_into` / `par_fused_spare_inmem` (`spare_cores` total
//!   OS threads, `(threads + 1).min(phys_cores)` on unpinned `2 <= threads < phys_cores`,
//!   matching `StreamDecoder`'s `threads` workers + 1 dedicated scanner thread).
//!
//! Measures wall time, process CPU time (`user + sys`), minor page faults, peak RSS (`VmHWM`),
//! exact decoded SHA-256, deterministic malformed-input error parity (strict and spare worker
//! counts), and live OS thread count (`Threads:` in `/proc/self/status`, sampled only in the
//! untimed `--verify-sha` pass so timed rounds have zero extra syscalls).

use std::hint::black_box;
use std::io::{self, BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

use mibz2::{BzReader, Kernels, StreamDecoder};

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
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let rem = data.len() % 64;
    let pad_len = if rem < 56 { 56 - rem } else { 120 - rem };
    let total_chunks = (data.len() + pad_len + 8) / 64;
    let full = data.len() - rem;
    let mut tail = Vec::with_capacity(rem + pad_len + 8);
    tail.extend_from_slice(&data[full..]);
    tail.push(0x80);
    tail.resize(tail.len() + pad_len - 1, 0);
    tail.extend_from_slice(&bit_len.to_be_bytes());

    let mut compress = |chunk: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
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
        let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
            return ProcUsage::default();
        };
        let Some(rparen) = stat.rfind(')') else {
            return ProcUsage::default();
        };
        let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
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

fn read_status_field(prefix: &str) -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn read_vm_hwm_kb() -> u64 {
    read_status_field("VmHWM:")
}

fn read_os_threads() -> u64 {
    read_status_field("Threads:")
}

fn run_stream(data: &[u8], threads: usize, keep_bytes: bool) -> (usize, Option<Vec<u8>>, u64) {
    let dec = StreamDecoder::new(threads, 4 * threads.max(1), Kernels::detect());
    let mut total = 0usize;
    let mut collected = if keep_bytes { Some(Vec::new()) } else { None };
    let mut peak_threads = 0u64;
    let mut sampled = 0usize;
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
            if keep_bytes && sampled < 8 {
                peak_threads = peak_threads.max(read_os_threads());
                sampled += 1;
            }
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
    (total, collected, peak_threads)
}

fn run_inmem_lent(
    data: Arc<[u8]>,
    threads: usize,
    pool_workers: Option<usize>,
    force_dispatch: bool,
    keep_bytes: bool,
) -> (usize, Option<Vec<u8>>, u64) {
    let mut reader = if force_dispatch {
        BzReader::parallel_in_memory_as(data, threads, pool_workers)
    } else {
        BzReader::parallel_in_memory(data, threads)
    };
    let mut total = 0usize;
    let mut collected = if keep_bytes { Some(Vec::new()) } else { None };
    let mut peak_threads = 0u64;
    let mut sampled = 0usize;
    loop {
        let buf = reader.fill_buf().expect("parallel_in_memory failed");
        if buf.is_empty() {
            break;
        }
        if keep_bytes && sampled < 8 {
            peak_threads = peak_threads.max(read_os_threads());
            sampled += 1;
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
    (total, collected, peak_threads)
}

#[cfg(feature = "par-fused")]
fn drain_reader_err<R: Read>(mut r: BzReader<R>) -> (Vec<u8>, Option<(io::ErrorKind, String)>) {
    let mut out = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return (out, None),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) => return (out, Some((e.kind(), e.to_string()))),
        }
    }
}

#[cfg(feature = "par-fused")]
fn run_malformed_suite(files: &[String], thread_list: &[usize]) {
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    cases.push(("empty".into(), Vec::new()));
    cases.push(("bad_magic".into(), b"NOTBZ2DATA123456".to_vec()));
    cases.push((
        "bad_level_0".into(),
        b"BZh0\x31\x41\x59\x26\x53\x59".to_vec(),
    ));
    cases.push(("truncated_header".into(), b"BZh".to_vec()));

    let mut dense = Vec::with_capacity(66_000 * 6);
    for _ in 0..66_000 {
        dense.extend_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
    }
    cases.push(("dense_false_magic".into(), dense));

    for path in files {
        let raw = std::fs::read(path).expect("failed to read corpus for malformed suite");
        let stem = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("corpus");
        let n = raw.len();
        for (tag, cut) in [
            ("trunc_hdr", 5usize.min(n.saturating_sub(1))),
            ("trunc_q1", (n / 4).max(1)),
            ("trunc_mid", (n / 2).max(1)),
            ("trunc_end7", n.saturating_sub(7).max(1)),
            ("trunc_end1", n.saturating_sub(1)),
        ] {
            if cut < n {
                cases.push((format!("{stem}__{tag}"), raw[..cut].to_vec()));
            }
        }
        for (tag, pos) in [
            ("flip_magic", 6usize.min(n.saturating_sub(1))),
            ("flip_crc", 11usize.min(n.saturating_sub(1))),
            ("flip_mid", (n / 2).min(n.saturating_sub(1))),
            ("flip_tail_crc", n.saturating_sub(3)),
        ] {
            let mut bad = raw.clone();
            bad[pos] ^= 0x55;
            cases.push((format!("{stem}__{tag}"), bad));
        }
        let mut trail = raw.clone();
        trail.extend_from_slice(b"TRAILING_GARBAGE");
        cases.push((format!("{stem}__trailing_garbage"), trail));

        if n <= 2 << 20 && n > 16 {
            let mut multi = Vec::with_capacity(n * 2);
            multi.extend_from_slice(&raw);
            multi.extend_from_slice(&raw);
            let flip_at = n + (n / 2);
            multi[flip_at] ^= 0xAA;
            cases.push((format!("{stem}__multistream_corrupt2"), multi));
        }
    }

    let mut total_checks = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for (name, bad) in &cases {
        let want_err = mibz2::decode_parallel(bad, 2);
        let arc_bad = Arc::<[u8]>::from(bad.as_slice());
        let (want_prefix, want_reader_err) =
            drain_reader_err(BzReader::parallel(io::Cursor::new(arc_bad.clone()), 2));

        for &t in thread_list {
            total_checks += 2;
            let mut into_out = Vec::new();
            let got_into = mibz2::pooled::par_fused::decode_into(bad, t, |b| {
                into_out.extend_from_slice(b);
            });
            match (&got_into, &want_err) {
                (Err(g), Err(w)) if g == w => {}
                (Ok(()), Ok(w)) if into_out == *w => {}
                _ => {
                    mismatches.push(format!(
                        "decode_into mismatch case={name} total_cores={t}: got={got_into:?} want={:?}",
                        want_err.as_ref().map(|v| v.len())
                    ));
                }
            }

            let (got_prefix, got_reader_err) = drain_reader_err(BzReader::parallel_in_memory_as(
                arc_bad.clone(),
                t,
                Some(t.saturating_sub(1)),
            ));
            if got_reader_err != want_reader_err || got_prefix != want_prefix {
                mismatches.push(format!(
                    "parallel_in_memory mismatch case={name} total_cores={t}: got_err={got_reader_err:?} want_err={want_reader_err:?} got_prefix={} want_prefix={}",
                    got_prefix.len(),
                    want_prefix.len()
                ));
            }
        }
    }

    let passed = mismatches.is_empty();
    println!(
        "{{\"malformed_suite\":true,\"cases\":{},\"threads\":{:?},\"total_checks\":{},\"mismatches\":{},\"passed\":{}}}",
        cases.len(),
        thread_list,
        total_checks,
        mismatches.len(),
        passed
    );
    if !passed {
        for m in &mismatches {
            eprintln!("MALFORMED PARITY FAILURE: {m}");
        }
        std::process::exit(2);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = String::new();
    let mut file = String::new();
    let mut threads: usize = 4;
    let mut spare_cores: Option<usize> = None;
    let mut verify_sha = false;
    let mut malformed_suite = false;
    let mut files_arg: Vec<String> = Vec::new();
    let mut threads_arg: Vec<usize> = vec![1, 2, 3, 4, 5, 6, 7];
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
                if args[i].contains(',') {
                    threads_arg = args[i]
                        .split(',')
                        .map(|s| s.parse().expect("bad --threads list"))
                        .collect();
                } else {
                    threads = args[i].parse().expect("bad --threads");
                    threads_arg = vec![threads];
                }
            }
            "--spare-cores" => {
                i += 1;
                spare_cores = Some(args[i].parse().expect("bad --spare-cores"));
            }
            "--files" => {
                i += 1;
                files_arg = args[i]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
            }
            "--verify-sha" => verify_sha = true,
            "--malformed-suite" => malformed_suite = true,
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

    if malformed_suite {
        #[cfg(feature = "par-fused")]
        {
            run_malformed_suite(&files_arg, &threads_arg);
            return;
        }
        #[cfg(not(feature = "par-fused"))]
        {
            panic!("--malformed-suite requires --features par-fused");
        }
    }

    let data: Arc<[u8]> = Arc::from(std::fs::read(&file).expect("failed to read input file"));
    let in_bytes = data.len();
    let spare_total = spare_cores.unwrap_or_else(|| threads.saturating_add(1));

    let u0 = read_proc_usage();
    let t0 = Instant::now();
    let (out_bytes, maybe_out, peak_os_threads) = match mode.as_str() {
        "stream_default" => run_stream(&data, threads, verify_sha),
        // Baseline `inmem_default` uses shipped `parallel_in_memory` (falls back to `StreamDecoder`
        // for 1-4T and all_6t; explicitly forced to `None` so it never engages `par_fused` even
        // if a future default changes).
        "inmem_default" => run_inmem_lent(data, threads, None, true, verify_sha),
        #[cfg(feature = "par-fused")]
        "par_fused_inmem" => run_inmem_lent(
            data,
            threads,
            Some(threads.saturating_sub(1)),
            true,
            verify_sha,
        ),
        #[cfg(feature = "par-fused")]
        "par_fused_spare_inmem" => run_inmem_lent(
            data,
            threads,
            Some(spare_total.saturating_sub(1)),
            true,
            verify_sha,
        ),
        #[cfg(feature = "par-fused")]
        "par_fused_into" => {
            let mut total = 0usize;
            let mut collected = if verify_sha { Some(Vec::new()) } else { None };
            let mut peak_th = 0u64;
            let mut sampled = 0usize;
            mibz2::pooled::par_fused::decode_into(&data, threads, |blk| {
                if verify_sha && sampled < 8 {
                    peak_th = peak_th.max(read_os_threads());
                    sampled += 1;
                }
                total += blk.len();
                if let Some(ref mut out) = collected {
                    out.extend_from_slice(blk);
                } else if !blk.is_empty() {
                    black_box(blk[0]);
                    black_box(blk[blk.len() - 1]);
                }
            })
            .expect("par_fused::decode_into failed");
            (total, collected, peak_th)
        }
        #[cfg(feature = "par-fused")]
        "par_fused_spare_into" => {
            let mut total = 0usize;
            let mut collected = if verify_sha { Some(Vec::new()) } else { None };
            let mut peak_th = 0u64;
            let mut sampled = 0usize;
            mibz2::pooled::par_fused::decode_into(&data, spare_total, |blk| {
                if verify_sha && sampled < 8 {
                    peak_th = peak_th.max(read_os_threads());
                    sampled += 1;
                }
                total += blk.len();
                if let Some(ref mut out) = collected {
                    out.extend_from_slice(blk);
                } else if !blk.is_empty() {
                    black_box(blk[0]);
                    black_box(blk[blk.len() - 1]);
                }
            })
            .expect("par_fused::decode_into (spare) failed");
            (total, collected, peak_th)
        }
        other => panic!("unknown or disabled --mode {other}"),
    };
    let wall_s = t0.elapsed().as_secs_f64();
    let u1 = read_proc_usage();
    let rss_kb = read_vm_hwm_kb();

    if let Some(exp) = expect_bytes {
        assert_eq!(out_bytes, exp, "decoded byte count mismatch");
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
        "{{\"mode\":\"{mode}\",\"threads\":{threads},\"in_bytes\":{in_bytes},\"out_bytes\":{out_bytes},\"wall_s\":{wall_s:.6},\"user_s\":{:.6},\"sys_s\":{:.6},\"cpu_s\":{:.6},\"minflt\":{},\"rss_kb\":{rss_kb},\"peak_os_threads\":{peak_os_threads},\"sha256\":{sha_json}}}",
        (u1.user_s - u0.user_s).max(0.0),
        (u1.sys_s - u0.sys_s).max(0.0),
        ((u1.user_s - u0.user_s) + (u1.sys_s - u0.sys_s)).max(0.0),
        (u1.minflt - u0.minflt).max(0),
    );
}
