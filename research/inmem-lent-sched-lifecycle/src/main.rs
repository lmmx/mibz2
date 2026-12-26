//! Matched internal (`decode_into_with_stats`) vs public (`BzReader::parallel_in_memory_as`
//! via `BufRead::fill_buf` / `Read::read`) reconciliation harness.
//!
//! Measures exact stage boundaries, warm vs fresh call conditions, minor/major page faults,
//! peak RSS, CPU time, and exact output hashes for both:
//! - `endpoints`: identical `len + first + last` work as #3786/#3789 `clock.rs`
//! - `ab_hash`: verbatim `examples/ab.rs` `Hash::update` work (4-lane u64 mul-rotate)
//!
//! Also supports `consumer_hash_only` to price `ab::Hash::update` in isolation, and
//! `scan_only` to time `candidates()` (magic scan + thread spawn/join).

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

/// Verbatim copy of `examples/ab.rs::Hash` (lines 294-360, minus optional `AB_SHA256`).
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

#[derive(Clone, Copy, Default)]
struct ProcStat {
    minflt: u64,
    majflt: u64,
    cpu_ticks: u64,
}

fn read_proc_stat() -> ProcStat {
    let text = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = text.rsplit_once(')').unwrap().1.split_whitespace().collect();
    // After ')': field 3 (state) is index 0.
    // minflt = field 10 -> index 7
    // majflt = field 12 -> index 9
    // utime  = field 14 -> index 11
    // stime  = field 15 -> index 12
    ProcStat {
        minflt: fields[7].parse().unwrap(),
        majflt: fields[9].parse().unwrap(),
        cpu_ticks: fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap(),
    }
}

fn peak_kib() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn clk_tck() -> u64 {
    let out = std::process::Command::new("getconf")
        .arg("CLK_TCK")
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[derive(Default)]
struct RunOut {
    len: usize,
    ends: u64,
    ab_hash: u64,
    blocks: u64,
    main_decoded: u64,
    worker_decoded: u64,
    pool_hits: u64,
    pool_misses: u64,
    small_blocks: u64,
    fallback: bool,
    t_construct: f64,
    t_first_block: f64,
    t_eof: f64,
    t_drop: f64,
    default_hash: u64,
}

#[inline]
fn fold_endpoints(s: &[u8], n: &mut usize, ends: &mut u64) {
    *n += s.len();
    if let Some(&first) = s.first() {
        *ends = ends.wrapping_add(u64::from(first));
    }
    if let Some(&last) = s.last() {
        *ends = ends.wrapping_add(u64::from(last));
    }
}

fn run_internal(data: &[u8], threads: usize, use_ab_hash: bool, verify: bool) -> RunOut {
    let mut out = RunOut::default();
    let mut h = AbHash::new();
    let mut dh = DefaultHasher::new();
    let t0 = Instant::now();
    let mut first_seen = false;
    let stats = decode_into_with_stats(data, threads, |s| {
        if !first_seen {
            out.t_first_block = t0.elapsed().as_secs_f64();
            first_seen = true;
        }
        fold_endpoints(s, &mut out.len, &mut out.ends);
        if use_ab_hash {
            h.update(s);
        }
        if verify {
            dh.write(s);
        }
    })
    .unwrap();
    let total = t0.elapsed().as_secs_f64();
    out.t_eof = total;
    out.t_drop = total;
    out.ab_hash = if use_ab_hash { h.finish() } else { 0 };
    out.default_hash = if verify { dh.finish() } else { 0 };
    out.blocks = stats.blocks_delivered;
    out.main_decoded = stats.main_decoded;
    out.worker_decoded = stats.worker_decoded;
    out.pool_hits = stats.pool_hits;
    out.pool_misses = stats.pool_misses;
    out.small_blocks = stats.small_blocks;
    out.fallback = stats.fallback;
    out
}

fn run_public_lent(data: Arc<[u8]>, threads: usize, use_ab_hash: bool, verify: bool) -> RunOut {
    let mut out = RunOut::default();
    let mut h = AbHash::new();
    let mut dh = DefaultHasher::new();
    let workers = threads.saturating_sub(1);
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    out.t_construct = t0.elapsed().as_secs_f64();
    let mut first_seen = false;
    loop {
        let n = match r.fill_buf() {
            Ok([]) => {
                out.t_eof = t0.elapsed().as_secs_f64();
                break;
            }
            Ok(b) => {
                if !first_seen {
                    out.t_first_block = t0.elapsed().as_secs_f64();
                    first_seen = true;
                }
                out.blocks += 1;
                fold_endpoints(b, &mut out.len, &mut out.ends);
                if use_ab_hash {
                    h.update(b);
                }
                if verify {
                    dh.write(b);
                }
                b.len()
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => panic!("fill_buf error: {e}"),
        };
        r.consume(n);
    }
    drop(r);
    out.t_drop = t0.elapsed().as_secs_f64();
    out.ab_hash = if use_ab_hash { h.finish() } else { 0 };
    out.default_hash = if verify { dh.finish() } else { 0 };
    out
}

fn run_public_lent_ab_only(data: Arc<[u8]>, threads: usize) -> RunOut {
    // Matches examples/ab.rs `drain_lent` exactly (no endpoints fold).
    let mut out = RunOut::default();
    let mut h = AbHash::new();
    let workers = threads.saturating_sub(1);
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    out.t_construct = t0.elapsed().as_secs_f64();
    loop {
        let n = match r.fill_buf() {
            Ok([]) => {
                out.t_eof = t0.elapsed().as_secs_f64();
                break;
            }
            Ok(b) => {
                out.blocks += 1;
                out.len += b.len();
                h.update(b);
                b.len()
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => panic!("fill_buf error: {e}"),
        };
        r.consume(n);
    }
    drop(r);
    out.t_drop = t0.elapsed().as_secs_f64();
    out.ab_hash = h.finish();
    out
}

fn run_public_read_4m(data: Arc<[u8]>, threads: usize) -> RunOut {
    // Matches examples/ab.rs `drain` (Read into a 4 MiB buffer + AbHash).
    let mut out = RunOut::default();
    let mut h = AbHash::new();
    let mut buf = vec![0u8; 4 << 20];
    let workers = threads.saturating_sub(1);
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    out.t_construct = t0.elapsed().as_secs_f64();
    loop {
        match r.read(&mut buf) {
            Ok(0) => {
                out.t_eof = t0.elapsed().as_secs_f64();
                break;
            }
            Ok(n) => {
                out.blocks += 1;
                out.len += n;
                h.update(&buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => panic!("read error: {e}"),
        }
    }
    drop(r);
    out.t_drop = t0.elapsed().as_secs_f64();
    out.ab_hash = h.finish();
    out
}

fn run_consumer_hash_only(data: &[u8], threads: usize) -> (f64, u64, usize, Vec<Vec<u8>>) {
    let mut blocks = Vec::new();
    let mut total = 0usize;
    decode_into_with_stats(data, threads, |s| {
        total += s.len();
        blocks.push(s.to_vec());
    })
    .unwrap();
    let mut h = AbHash::new();
    let t0 = Instant::now();
    for b in &blocks {
        h.update(b);
    }
    let dt = t0.elapsed().as_secs_f64();
    (dt, h.finish(), total, blocks)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "usage: {} <arm> <warm|fresh> <threads> <file.bz2> [--verify]",
            args[0]
        );
        std::process::exit(2);
    }
    let arm = args[1].as_str();
    let mode = args[2].as_str();
    let threads: usize = args[3].parse().unwrap();
    let file = &args[4];
    let verify = args.iter().any(|a| a == "--verify");

    let hz = clk_tck();
    let raw = fs::read(file).unwrap();
    let data: Arc<[u8]> = raw.into();

    if arm == "consumer_hash_only" {
        let (_dt_warm, hw, len, blocks) = run_consumer_hash_only(&data, threads);
        let p0 = read_proc_stat();
        let mut h = AbHash::new();
        let t0 = Instant::now();
        for b in &blocks {
            h.update(b);
        }
        let dt = t0.elapsed().as_secs_f64();
        let p1 = read_proc_stat();
        let cpu = (p1.cpu_ticks - p0.cpu_ticks) as f64 / hz as f64;
        let hash = h.finish();
        assert_eq!(hw, hash);
        let gbps = (len as f64) / dt / 1e9;
        println!(
            r#"{{"arm":"{arm}","mode":"{mode}","threads":{threads},"wall":{dt:.9},"cpu":{cpu:.6},"gbps":{gbps:.3},"out":{len},"ab_hash":"{hash:016x}","minflt":{},"majflt":{},"rss_kb":{}}}"#,
            p1.minflt - p0.minflt,
            p1.majflt - p0.majflt,
            peak_kib()
        );
        return;
    }

    if mode == "warm" {
        let _ = match arm {
            "internal_endpoints" => run_internal(&data, threads, false, false),
            "internal_ab_hash" => run_internal(&data, threads, true, false),
            "public_endpoints" => run_public_lent(data.clone(), threads, false, false),
            "public_ab_hash" => run_public_lent(data.clone(), threads, true, false),
            "public_ab_only" => run_public_lent_ab_only(data.clone(), threads),
            "public_read_4m" => run_public_read_4m(data.clone(), threads),
            _ => panic!("unknown arm {arm}"),
        };
    }

    let p0 = read_proc_stat();
    let t0 = Instant::now();
    let res = match arm {
        "internal_endpoints" => run_internal(&data, threads, false, verify),
        "internal_ab_hash" => run_internal(&data, threads, true, verify),
        "public_endpoints" => run_public_lent(data.clone(), threads, false, verify),
        "public_ab_hash" => run_public_lent(data.clone(), threads, true, verify),
        "public_ab_only" => run_public_lent_ab_only(data.clone(), threads),
        "public_read_4m" => run_public_read_4m(data.clone(), threads),
        _ => panic!("unknown arm {arm}"),
    };
    let wall = t0.elapsed().as_secs_f64();
    let p1 = read_proc_stat();
    let cpu = (p1.cpu_ticks - p0.cpu_ticks) as f64 / hz as f64;
    let rss = peak_kib();
    let gbps = (res.len as f64) / res.t_eof / 1e9;
    println!(
        r#"{{"arm":"{arm}","mode":"{mode}","threads":{threads},"wall":{wall:.9},"t_construct":{:.9},"t_first_block":{:.9},"t_eof":{:.9},"t_drop":{:.9},"cpu":{cpu:.6},"gbps":{gbps:.3},"rss_kb":{rss},"minflt":{},"majflt":{},"out":{},"blocks":{},"ends":"{:016x}","ab_hash":"{:016x}","dh":"{:016x}","main_dec":{},"worker_dec":{},"hits":{},"misses":{},"small":{},"fallback":{}}}"#,
        res.t_construct,
        res.t_first_block,
        res.t_eof,
        res.t_drop,
        p1.minflt - p0.minflt,
        p1.majflt - p0.majflt,
        res.len,
        res.blocks,
        res.ends,
        res.ab_hash,
        res.default_hash,
        res.main_decoded,
        res.worker_decoded,
        res.pool_hits,
        res.pool_misses,
        res.small_blocks,
        res.fallback
    );
}
