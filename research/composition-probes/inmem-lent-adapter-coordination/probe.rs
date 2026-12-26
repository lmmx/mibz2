//! Matched internal (`par_fused::decode_into_with_stats`) vs public
//! (`BzReader::parallel_in_memory` / `BufRead::fill_buf` + `consume`) probe.
//!
//! Compares both paths on the exact same compiled `mibz2` binary with:
//! - exact same input (`Arc<[u8]>` or `Vec<u8>`)
//! - exact same consumer work (`endpoint` matching #3789/#3857, or `ab_hash` matching 0.5.38 History)
//! - both `fresh` (no prior decode in this process) and `warm` (after one discarded decode)
//! - exact byte hash, endpoint sum, block count, and stage timings.
//!
//! Usage:
//!   inmem_gap_probe <mode> <threads> <file> [expected_len] [expected_hash_hex] [expected_ends_hex] [reps]
//!
//! Modes:
//!   hash_only       - measure raw ab::Hash::update throughput on decoded bytes (outside decode)
//!   internal_ep     - par_fused::decode_into_with_stats, endpoint sink
//!   internal_hash   - par_fused::decode_into_with_stats, ab::Hash sink
//!   public_ep       - BzReader::parallel_in_memory_as (forced pool), fill_buf/consume, endpoint sink
//!   public_hash     - BzReader::parallel_in_memory_as (forced pool), fill_buf/consume, ab::Hash sink
//!   public_auto_ep  - BzReader::parallel_in_memory (auto dispatch), fill_buf/consume, endpoint sink
//!   public_auto_hash- BzReader::parallel_in_memory (auto dispatch), fill_buf/consume, ab::Hash sink
//!   public_ep_staged- same as public_ep, recording new/first/wait/sink/eof stage timings
//!   public_hash_staged- same as public_hash, recording new/first/wait/sink/eof stage timings
//!
//! Call condition: pass env `PROBE_CONDITION=fresh` (default) or `warm` or `both`.
//! Pass `PROBE_X4=1` to repeat the input 4x in memory (outside the timer).
//! Pass `PROBE_WORKERS=N` to override background worker count for `parallel_in_memory_as`
//! (default: `threads.saturating_sub(1)`).

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::env;
use std::fs;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

/// Exact 4-lane multiply-rotate 64-bit hash from `examples/ab.rs`.
struct AbHash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl AbHash {
    fn new() -> Self {
        AbHash {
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

    #[inline]
    fn update(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if self.nt > 0 {
            let k = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + k].copy_from_slice(&b[..k]);
            self.nt += k;
            b = &b[k..];
            if self.nt < 32 {
                return;
            }
            let t = self.tail;
            self.block(&t);
            self.nt = 0;
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c {
            self.block(x);
        }
        let r = c.remainder();
        self.tail[..r.len()].copy_from_slice(r);
        self.nt = r.len();
    }

    fn finish(&self) -> u64 {
        let mut x = self.n;
        for (i, h) in self.h.iter().enumerate() {
            x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        for &b in &self.tail[..self.nt] {
            x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        x
    }
}

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn cpu_seconds() -> f64 {
    let mut r = Rusage::default();
    // SAFETY: plain LP64 struct rusage out-parameter populated by the Linux kernel.
    let rc = unsafe { getrusage(0, &mut r) };
    assert_eq!(rc, 0, "getrusage(RUSAGE_SELF) failed");
    let tv = |t: [i64; 2]| t[0] as f64 + t[1] as f64 * 1e-6;
    tv(r.utime) + tv(r.stime)
}

fn peak_kib() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[derive(Default)]
struct RunOut {
    wall_s: f64,
    cpu_s: f64,
    rss_kb: u64,
    bytes: usize,
    blocks: u64,
    ends: u64,
    hash: Option<u64>,
    t_new_ms: Option<f64>,
    t_first_ms: Option<f64>,
    t_wait_ms: Option<f64>,
    t_sink_ms: Option<f64>,
    t_eof_ms: Option<f64>,
    main_decoded: Option<u64>,
    worker_decoded: Option<u64>,
    pool_hits: Option<u64>,
    pool_misses: Option<u64>,
    small_blocks: Option<u64>,
    fallback: bool,
}

fn run_internal(data: &[u8], threads: usize, do_hash: bool) -> RunOut {
    let (mut n, mut ends, mut blocks) = (0usize, 0u64, 0u64);
    let mut h = AbHash::new();
    let c0 = cpu_seconds();
    let t0 = Instant::now();
    let stats = decode_into_with_stats(data, threads, |s| {
        blocks += 1;
        n += s.len();
        if let Some(&first) = s.first() {
            ends = ends.wrapping_add(u64::from(first));
        }
        if let Some(&last) = s.last() {
            ends = ends.wrapping_add(u64::from(last));
        }
        if do_hash {
            h.update(s);
        }
    })
    .expect("decode_into_with_stats failed");
    let wall_s = t0.elapsed().as_secs_f64();
    let cpu_s = (cpu_seconds() - c0).max(0.0);
    assert!(!stats.fallback, "unexpected fallback in internal");
    RunOut {
        wall_s,
        cpu_s,
        rss_kb: peak_kib(),
        bytes: n,
        blocks,
        ends,
        hash: do_hash.then(|| h.finish()),
        main_decoded: Some(stats.main_decoded),
        worker_decoded: Some(stats.worker_decoded),
        pool_hits: Some(stats.pool_hits),
        pool_misses: Some(stats.pool_misses),
        small_blocks: Some(stats.small_blocks),
        fallback: stats.fallback,
        ..RunOut::default()
    }
}

fn run_public(
    data: Arc<[u8]>,
    threads: usize,
    workers: Option<usize>,
    do_hash: bool,
    staged: bool,
) -> RunOut {
    let (mut n, mut ends, mut blocks) = (0usize, 0u64, 0u64);
    let mut h = AbHash::new();
    let (mut t_new, mut t_first, mut t_wait, mut t_sink, mut t_eof) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let c0 = cpu_seconds();
    let t0 = Instant::now();
    let mut r = match workers {
        Some(w) => BzReader::parallel_in_memory_as(data, threads, Some(w)),
        None => BzReader::parallel_in_memory(data, threads),
    };
    if staged {
        t_new = t0.elapsed().as_secs_f64() * 1000.0;
    }
    loop {
        let tb = if staged { Some(Instant::now()) } else { None };
        let b = r.fill_buf().expect("fill_buf failed");
        let dt = tb.map(|t| t.elapsed().as_secs_f64() * 1000.0).unwrap_or(0.0);
        if b.is_empty() {
            if staged {
                t_eof = dt;
            }
            break;
        }
        if staged {
            if blocks == 0 {
                t_first = dt;
            } else {
                t_wait += dt;
            }
        }
        blocks += 1;
        let ts = if staged { Some(Instant::now()) } else { None };
        let len = b.len();
        n += len;
        if let Some(&first) = b.first() {
            ends = ends.wrapping_add(u64::from(first));
        }
        if let Some(&last) = b.last() {
            ends = ends.wrapping_add(u64::from(last));
        }
        if do_hash {
            h.update(b);
        }
        r.consume(len);
        if let Some(t) = ts {
            t_sink += t.elapsed().as_secs_f64() * 1000.0;
        }
    }
    let wall_s = t0.elapsed().as_secs_f64();
    let cpu_s = (cpu_seconds() - c0).max(0.0);
    drop(r);
    RunOut {
        wall_s,
        cpu_s,
        rss_kb: peak_kib(),
        bytes: n,
        blocks,
        ends,
        hash: do_hash.then(|| h.finish()),
        t_new_ms: staged.then_some(t_new),
        t_first_ms: staged.then_some(t_first),
        t_wait_ms: staged.then_some(t_wait),
        t_sink_ms: staged.then_some(t_sink),
        t_eof_ms: staged.then_some(t_eof),
        ..RunOut::default()
    }
}

fn run_hash_only(data: &[u8], threads: usize) -> RunOut {
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    decode_into_with_stats(data, threads, |s| blocks.push(s.to_vec())).unwrap();
    let mut h = AbHash::new();
    let mut n = 0usize;
    let c0 = cpu_seconds();
    let t0 = Instant::now();
    for b in &blocks {
        n += b.len();
        h.update(b);
    }
    let wall_s = t0.elapsed().as_secs_f64();
    let cpu_s = (cpu_seconds() - c0).max(0.0);
    RunOut {
        wall_s,
        cpu_s,
        rss_kb: peak_kib(),
        bytes: n,
        blocks: blocks.len() as u64,
        hash: Some(h.finish()),
        ..RunOut::default()
    }
}

fn print_json(mode: &str, cond: &str, rep: usize, threads: usize, out: &RunOut) {
    let opt_f = |v: Option<f64>| match v {
        Some(x) => format!("{x:.4}"),
        None => "null".to_string(),
    };
    let opt_u = |v: Option<u64>| match v {
        Some(x) => format!("{x}"),
        None => "null".to_string(),
    };
    let hash_s = match out.hash {
        Some(x) => format!("\"{x:016x}\""),
        None => "null".to_string(),
    };
    println!(
        "{{\"mode\":\"{mode}\",\"cond\":\"{cond}\",\"rep\":{rep},\"threads\":{threads},\
         \"wall_ms\":{:.4},\"cpu_ms\":{:.4},\"rss_kb\":{},\"bytes\":{},\"blocks\":{},\
         \"ends\":\"{:016x}\",\"hash\":{hash_s},\
         \"t_new_ms\":{},\"t_first_ms\":{},\"t_wait_ms\":{},\"t_sink_ms\":{},\"t_eof_ms\":{},\
         \"main_decoded\":{},\"worker_decoded\":{},\"pool_hits\":{},\"pool_misses\":{},\"small_blocks\":{},\
         \"fallback\":{}}}",
        out.wall_s * 1000.0,
        out.cpu_s * 1000.0,
        out.rss_kb,
        out.bytes,
        out.blocks,
        out.ends,
        opt_f(out.t_new_ms),
        opt_f(out.t_first_ms),
        opt_f(out.t_wait_ms),
        opt_f(out.t_sink_ms),
        opt_f(out.t_eof_ms),
        opt_u(out.main_decoded),
        opt_u(out.worker_decoded),
        opt_u(out.pool_hits),
        opt_u(out.pool_misses),
        opt_u(out.small_blocks),
        out.fallback,
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    assert!(args.len() >= 4, "usage: inmem_gap_probe <mode> <threads> <file> [reps]");
    let mode = args[1].as_str();
    let threads: usize = args[2].parse().unwrap();
    let path = &args[3];
    let reps: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(1);

    let x4 = env::var("PROBE_X4").is_ok_and(|v| v == "1");
    let cond = env::var("PROBE_CONDITION").unwrap_or_else(|_| "fresh".to_string());
    let forced_workers = Some(
        env::var("PROBE_WORKERS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| threads.saturating_sub(1)),
    );

    let raw = fs::read(path).expect("read corpus");
    let data: Arc<[u8]> = if x4 {
        raw.repeat(4).into()
    } else {
        raw.into()
    };

    let run_one = |m: &str| -> RunOut {
        match m {
            "hash_only" => run_hash_only(&data, threads),
            "internal_ep" => run_internal(&data, threads, false),
            "internal_hash" => run_internal(&data, threads, true),
            "public_ep" => run_public(Arc::clone(&data), threads, forced_workers, false, false),
            "public_hash" => run_public(Arc::clone(&data), threads, forced_workers, true, false),
            "public_auto_ep" => run_public(Arc::clone(&data), threads, None, false, false),
            "public_auto_hash" => run_public(Arc::clone(&data), threads, None, true, false),
            "public_ep_staged" => run_public(Arc::clone(&data), threads, forced_workers, false, true),
            "public_hash_staged" => {
                run_public(Arc::clone(&data), threads, forced_workers, true, true)
            }
            _ => panic!("unknown mode: {m}"),
        }
    };

    match cond.as_str() {
        "fresh" => {
            let out = run_one(mode);
            print_json(mode, "fresh", 0, threads, &out);
        }
        "warm" => {
            let _ = run_one(mode);
            for r in 0..reps {
                let out = run_one(mode);
                print_json(mode, "warm", r, threads, &out);
            }
        }
        "both" => {
            let out = run_one(mode);
            print_json(mode, "fresh", 0, threads, &out);
            for r in 0..reps {
                let out = run_one(mode);
                print_json(mode, "warm", r, threads, &out);
            }
        }
        _ => panic!("unknown PROBE_CONDITION: {cond}"),
    }
}
