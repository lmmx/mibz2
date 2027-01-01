//! Controlled comparison harness for in-memory Read, lent-buffer, and direct-placement APIs.
//!
//! Usage:
//!   inmem-probe <ARM> <FILE.bz2> <THREADS> <ROUNDS> [OUT_LEN]
//!
//! Input bytes are wrapped once in `Arc<[u8]>` outside the timed region so `BzReader::parallel_in_memory`
//! and `Cursor` do not pay a spurious `data.to_vec()` copy/fault inside the timed span.
//! Pass optional `OUT_LEN` for `cachegrind-dw` to avoid running a pre-sizing decode under Valgrind.

use std::io::{BufRead, Cursor, Read};
use std::sync::Arc;
use std::time::Instant;

struct Hash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl Hash {
    fn new() -> Self {
        Hash {
            h: [1, 2, 3, 4],
            tail: [0; 32],
            nt: 0,
            n: 0,
        }
    }
    #[inline]
    fn block(&mut self, b: &[u8]) {
        for (i, w) in b.chunks_exact(8).enumerate() {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            self.h[i] = (self.h[i] ^ w)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(31);
        }
    }
    fn update(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if self.nt > 0 {
            let take = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + take].copy_from_slice(&b[..take]);
            self.nt += take;
            b = &b[take..];
            if self.nt == 32 {
                let blk = self.tail;
                self.block(&blk);
                self.nt = 0;
            }
        }
        let mut chunks = b.chunks_exact(32);
        for c in &mut chunks {
            self.block(c);
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.nt = rem.len();
        }
    }
    fn finish(mut self) -> (u64, u64) {
        if self.nt > 0 {
            self.tail[self.nt..].fill(0);
            let blk = self.tail;
            self.block(&blk);
        }
        let v = self.h[0] ^ self.h[1].rotate_left(7) ^ self.h[2].rotate_left(13) ^ self.h[3].rotate_left(19);
        (self.n, v)
    }
}

#[inline]
fn touch_lines(b: &[u8], acc: &mut u64) {
    let mut s = *acc;
    for &x in b.iter().step_by(64) {
        s = s.wrapping_add(u64::from(x));
    }
    *acc = s;
}

fn proc_cpu_ms() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(end) = s.rfind(')') else {
        return 0.0;
    };
    let fields: Vec<&str> = s[end + 2..].split_whitespace().collect();
    if fields.len() < 13 {
        return 0.0;
    }
    let utime: u64 = fields[11].parse().unwrap_or(0);
    let stime: u64 = fields[12].parse().unwrap_or(0);
    (utime + stime) as f64 * 10.0
}

fn peak_rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    0
}

fn run_once(
    arm: &str,
    data_arc: &Arc<[u8]>,
    threads: usize,
    warm_dst: &mut [u8],
) -> (f64, f64, u64, u64, String) {
    let data = Arc::clone(data_arc);
    let c0 = proc_cpu_ms();
    let t0 = Instant::now();
    let mut extra = String::new();
    let (bytes, tag) = match arm {
        "lent-hash" | "cachegrind-lent-hash" => {
            let mut r = mibz2::BzReader::parallel_in_memory(data, threads);
            let mut h = Hash::new();
            loop {
                let b = r.fill_buf().expect("fill_buf");
                if b.is_empty() {
                    break;
                }
                h.update(b);
                let n = b.len();
                r.consume(n);
            }
            h.finish()
        }
        "lent-end" | "cachegrind-lent" => {
            let mut r = mibz2::BzReader::parallel_in_memory(data, threads);
            let (mut n, mut acc) = (0u64, 0u64);
            loop {
                let b = r.fill_buf().expect("fill_buf");
                if b.is_empty() {
                    break;
                }
                touch_lines(b, &mut acc);
                let len = b.len();
                n += len as u64;
                r.consume(len);
            }
            (n, acc)
        }
        "read4m-hash" => {
            let mut r = mibz2::BzReader::parallel_in_memory(data, threads);
            let mut buf = vec![0u8; 4 << 20];
            let mut h = Hash::new();
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            h.finish()
        }
        "read4m-end" => {
            let mut r = mibz2::BzReader::parallel_in_memory(data, threads);
            let mut buf = vec![0u8; 4 << 20];
            let (mut tot, mut acc) = (0u64, 0u64);
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break;
                }
                touch_lines(&buf[..n], &mut acc);
                tot += n as u64;
            }
            (tot, acc)
        }
        "read64k-hash" => {
            let mut r = mibz2::BzReader::parallel_in_memory(data, threads);
            let mut buf = vec![0u8; 64 << 10];
            let mut h = Hash::new();
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            h.finish()
        }
        "mem-lent-hash" => {
            let mut r = mibz2::BzReader::parallel(Cursor::new(data), threads);
            let mut h = Hash::new();
            loop {
                let b = r.fill_buf().expect("fill_buf");
                if b.is_empty() {
                    break;
                }
                h.update(b);
                let n = b.len();
                r.consume(n);
            }
            h.finish()
        }
        "par-fused-hash" => {
            let mut h = Hash::new();
            let stats = mibz2::pooled::par_fused::decode_into_with_stats(&data, threads, |b| h.update(b))
                .expect("decode_into");
            extra = format!(
                "blk={} main={} wkr={} hit={} miss={} small={} fb={}",
                stats.blocks_delivered, stats.main_decoded, stats.worker_decoded,
                stats.pool_hits, stats.pool_misses, stats.small_blocks, stats.fallback
            );
            h.finish()
        }
        "par-fused-end" | "cachegrind-pf" => {
            let (mut n, mut acc) = (0u64, 0u64);
            let stats = mibz2::pooled::par_fused::decode_into_with_stats(&data, threads, |b| {
                touch_lines(b, &mut acc);
                n += b.len() as u64;
            })
            .expect("decode_into");
            extra = format!(
                "blk={} main={} wkr={} hit={} miss={} small={} fb={}",
                stats.blocks_delivered, stats.main_decoded, stats.worker_decoded,
                stats.pool_hits, stats.pool_misses, stats.small_blocks, stats.fallback
            );
            (n, acc)
        }
        "direct-warm" => {
            let n = mibz2::placed::contiguous::try_decode_into(&data, warm_dst, threads)
                .expect("try_decode_into");
            (n as u64, 0)
        }
        "direct-warm-end" | "cachegrind-dw" => {
            let n = mibz2::placed::contiguous::try_decode_into(&data, warm_dst, threads)
                .expect("try_decode_into");
            let mut acc = 0u64;
            touch_lines(&warm_dst[..n], &mut acc);
            (n as u64, acc)
        }
        "direct-warm-hash" => {
            let n = mibz2::placed::contiguous::try_decode_into(&data, warm_dst, threads)
                .expect("try_decode_into");
            let mut h = Hash::new();
            h.update(&warm_dst[..n]);
            h.finish()
        }
        "direct-fresh" => {
            let v = mibz2::decode_parallel(&data, threads).expect("decode_parallel");
            (v.len() as u64, 0)
        }
        "ring-placed" => {
            let (mut n, mut acc) = (0u64, 0u64);
            let workers = threads.saturating_sub(1).max(1);
            let ring = 32 << 20;
            let st = mibz2::placed::decode_placed_with(&data, threads, workers, ring, 2, |b| {
                touch_lines(b, &mut acc);
                n += b.len() as u64;
            })
            .expect("decode_placed_with");
            extra = format!(
                "placed={} off_wait_ms={:.2} ring_wait_ms={:.2} win_wait_ms={:.2} def={} max_uncon={} fb={}",
                st.placed,
                st.offset_wait_ns as f64 / 1e6,
                st.ring_wait_ns as f64 / 1e6,
                st.window_wait_ns as f64 / 1e6,
                st.deferred,
                st.max_unconsumed,
                st.fallback
            );
            (n, acc)
        }
        other => panic!("unknown arm: {other}"),
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let cpu_ms = proc_cpu_ms() - c0;
    (wall_ms, cpu_ms, bytes, tag, extra)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: inmem-probe <ARM> <FILE> <THREADS> <ROUNDS> [OUT_LEN]");
        std::process::exit(2);
    }
    let arm = &args[1];
    let path = &args[2];
    let threads: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();
    let raw = std::fs::read(path).expect("read input");
    let data_arc: Arc<[u8]> = Arc::from(raw);

    let mut warm_dst = Vec::new();
    if arm.starts_with("direct-warm") || arm == "cachegrind-dw" {
        let out_len = match args.get(5) {
            Some(s) => s.parse::<usize>().expect("OUT_LEN"),
            None => mibz2::decode_parallel(&data_arc, threads).expect("size check").len(),
        };
        warm_dst = vec![0u8; out_len + 64];
    }

    for r in 0..rounds {
        let (wall, cpu, bytes, tag, extra) = run_once(arm, &data_arc, threads, &mut warm_dst);
        let gbps = bytes as f64 / (wall * 1e6);
        let rss = peak_rss_kb();
        println!(
            "{{\"arm\":\"{arm}\",\"file\":\"{path}\",\"threads\":{threads},\"round\":{r},\"bytes\":{bytes},\"wall_ms\":{wall:.3},\"cpu_ms\":{cpu:.1},\"gbps\":{gbps:.4},\"rss_kb\":{rss},\"tag\":\"{tag:016x}\",\"extra\":\"{extra}\"}}"
        );
    }
}
