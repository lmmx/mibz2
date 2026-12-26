#![forbid(unsafe_code)]
//! Matched internal vs public (`BzReader::parallel_in_memory_as` via `BufRead::fill_buf`)
//! benchmark and stage-pricing harness.
//!
//! Compares `mibz2::pooled::par_fused::decode_into_with_stats` against `BzReader::parallel_in_memory_as`
//! on the exact same input (`Arc<[u8]>`), identical consumer work (either #3789's endpoint sum or
//! `examples/ab.rs`'s 4-lane multiply-rotate hash), and both fresh (1st call in process) and warm
//! (after 1 full untimed decode) conditions.

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

// Exact constants for pinned Wikidata x4 (4x level-9 12-window corpus)
const WIKI_X4_LEN: usize = 838_800_784;
const WIKI_X4_BLOCKS: u64 = 1_724;
const WIKI_X4_DEFAULT_HASH: u64 = 0x8ce2_b0ad_f311_7fb8;
const WIKI_X4_ENDS: u64 = 0x0000_0000_0004_2fc4;

/// Exact copy of `examples/ab.rs`'s 4-lane multiply-rotate streaming hash.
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

#[derive(Clone, Copy, Debug)]
struct ProcSnap {
    minflt: u64,
    cpu_ticks: u64,
    vol_csw: u64,
    invol_csw: u64,
    rss_kb: u64,
}

fn proc_snap() -> ProcSnap {
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let mut it = stat.rsplit_once(')').unwrap().1.split_whitespace();
    // After ')': field 3 (state) is index 0.
    // field 10 (minflt) = index 7; field 14 (utime) = index 11; field 15 (stime) = index 12.
    let minflt: u64 = it.nth(7).unwrap().parse().unwrap();
    let utime: u64 = it.nth(3).unwrap().parse().unwrap();
    let stime: u64 = it.next().unwrap().parse().unwrap();

    let status = fs::read_to_string("/proc/self/status").unwrap();
    let mut rss_kb = 0u64;
    let mut vol_csw = 0u64;
    let mut invol_csw = 0u64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            rss_kb = rest.split_whitespace().next().unwrap().parse().unwrap();
        } else if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            vol_csw = rest.trim().parse().unwrap();
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            invol_csw = rest.trim().parse().unwrap();
        }
    }
    ProcSnap {
        minflt,
        cpu_ticks: utime + stime,
        vol_csw,
        invol_csw,
        rss_kb,
    }
}

#[derive(Clone, Copy)]
struct RunOut {
    bytes: usize,
    blocks: u64,
    hash: u64,
    ends: u64,
    first_buf_s: f64,
    consumer_s: f64,
    wall_s: f64,
    drop_s: f64,
    main_decoded: u64,
    worker_decoded: u64,
    pool_hits: u64,
    pool_misses: u64,
    small_blocks: u64,
    fallback: bool,
}

#[inline(always)]
fn consume_endpoint(s: &[u8], n: &mut usize, ends: &mut u64) {
    *n += s.len();
    if let Some(&first) = s.first() {
        *ends = ends.wrapping_add(u64::from(first));
    }
    if let Some(&last) = s.last() {
        *ends = ends.wrapping_add(u64::from(last));
    }
}

fn run_internal(data: &[u8], threads: usize, use_abhash: bool, verify_default: bool) -> RunOut {
    let mut n = 0usize;
    let mut ends = 0u64;
    let mut ab = AbHash::new();
    let mut dh = DefaultHasher::new();
    let mut first_buf_s = 0.0;
    let mut got_first = false;
    let mut consumer_ns = 0u128;

    let t0 = Instant::now();
    let stats = decode_into_with_stats(data, threads, |s| {
        if !got_first {
            first_buf_s = t0.elapsed().as_secs_f64();
            got_first = true;
        }
        let tc0 = Instant::now();
        if use_abhash {
            ab.update(s);
            n += s.len();
        } else {
            consume_endpoint(s, &mut n, &mut ends);
        }
        if verify_default {
            dh.write(s);
        }
        consumer_ns += tc0.elapsed().as_nanos();
    })
    .unwrap();
    let wall_s = t0.elapsed().as_secs_f64();
    let hash = if verify_default {
        dh.finish()
    } else if use_abhash {
        ab.finish()
    } else {
        ends
    };
    RunOut {
        bytes: n,
        blocks: stats.blocks_delivered,
        hash,
        ends,
        first_buf_s,
        consumer_s: (consumer_ns as f64) * 1e-9,
        wall_s,
        drop_s: 0.0,
        main_decoded: stats.main_decoded,
        worker_decoded: stats.worker_decoded,
        pool_hits: stats.pool_hits,
        pool_misses: stats.pool_misses,
        small_blocks: stats.small_blocks,
        fallback: stats.fallback,
    }
}

fn run_public(data: Arc<[u8]>, threads: usize, use_abhash: bool, verify_default: bool) -> RunOut {
    let mut n = 0usize;
    let mut ends = 0u64;
    let mut ab = AbHash::new();
    let mut dh = DefaultHasher::new();
    let mut blocks = 0u64;
    let mut first_buf_s = 0.0;
    let mut got_first = false;
    let mut consumer_ns = 0u128;

    let t0 = Instant::now();
    let workers = threads.saturating_sub(1);
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let construct_s = t0.elapsed().as_secs_f64();
    let _ = construct_s;
    loop {
        let buf = r.fill_buf().unwrap();
        if buf.is_empty() {
            break;
        }
        if !got_first {
            first_buf_s = t0.elapsed().as_secs_f64();
            got_first = true;
        }
        blocks += 1;
        let tc0 = Instant::now();
        if use_abhash {
            ab.update(buf);
            n += buf.len();
        } else {
            consume_endpoint(buf, &mut n, &mut ends);
        }
        if verify_default {
            dh.write(buf);
        }
        consumer_ns += tc0.elapsed().as_nanos();
        let len = buf.len();
        r.consume(len);
    }
    let wall_s = t0.elapsed().as_secs_f64();
    let td0 = Instant::now();
    drop(r);
    let drop_s = td0.elapsed().as_secs_f64();

    let hash = if verify_default {
        dh.finish()
    } else if use_abhash {
        ab.finish()
    } else {
        ends
    };
    RunOut {
        bytes: n,
        blocks,
        hash,
        ends,
        first_buf_s,
        consumer_s: (consumer_ns as f64) * 1e-9,
        wall_s,
        drop_s,
        main_decoded: 0,
        worker_decoded: 0,
        pool_hits: 0,
        pool_misses: 0,
        small_blocks: 0,
        fallback: false,
    }
}

fn run_hash_only(len: usize, block_len: usize) -> (f64, u64) {
    let mut buf = vec![0u8; block_len];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = (i.wrapping_mul(131) ^ (i >> 3)) as u8;
    }
    // Warm the slice into L2/L3
    let mut w = AbHash::new();
    w.update(&buf);
    std::hint::black_box(w.finish());

    let t0 = Instant::now();
    let mut h = AbHash::new();
    let mut left = len;
    while left > 0 {
        let take = left.min(block_len);
        h.update(&buf[..take]);
        left -= take;
    }
    let f = h.finish();
    std::hint::black_box(f);
    (t0.elapsed().as_secs_f64(), f)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: probe <mode> <warm|fresh> <threads> <file> [repeat]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    if mode == "hash_only" {
        let len: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(WIKI_X4_LEN);
        let blk: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(486_543);
        let (wall, h) = run_hash_only(len, blk);
        println!(r#"{{"mode":"hash_only","bytes":{len},"block_len":{blk},"wall":{wall:.9},"hash":"{h:016x}"}}"#);
        return;
    }
    let cond = args[2].as_str();
    let threads: usize = args[3].parse().unwrap();
    let path = &args[4];
    let repeat: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
    let hz: u64 = args
        .get(6)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100);

    let stream = fs::read(path).unwrap();
    let data: Arc<[u8]> = if repeat == 1 {
        stream.into()
    } else {
        stream.repeat(repeat).into()
    };

    let (is_public, use_abhash) = match mode {
        "internal_endpoint" => (false, false),
        "public_endpoint" => (true, false),
        "internal_abhash" => (false, true),
        "public_abhash" => (true, true),
        _ => panic!("unknown mode: {mode}"),
    };

    if cond == "warm" {
        let w = if is_public {
            run_public(data.clone(), threads, use_abhash, false)
        } else {
            run_internal(&data, threads, use_abhash, false)
        };
        std::hint::black_box(w.hash);
    } else if cond != "fresh" {
        panic!("expected warm or fresh, got {cond}");
    }

    let p0 = proc_snap();
    let r = if is_public {
        run_public(data.clone(), threads, use_abhash, false)
    } else {
        run_internal(&data, threads, use_abhash, false)
    };
    let p1 = proc_snap();

    // Untimed verification against exact DefaultHasher
    let v = run_internal(&data, threads, true, true);
    if v.bytes == WIKI_X4_LEN && v.blocks == WIKI_X4_BLOCKS {
        assert_eq!(v.hash, WIKI_X4_DEFAULT_HASH, "default hash mismatch");
    }
    if !is_public && !use_abhash && r.bytes == WIKI_X4_LEN {
        assert_eq!(r.ends, WIKI_X4_ENDS, "endpoint sum mismatch");
        assert_eq!(r.blocks, WIKI_X4_BLOCKS, "block count mismatch");
    }
    if is_public && !use_abhash && r.bytes == WIKI_X4_LEN {
        assert_eq!(r.ends, WIKI_X4_ENDS, "public endpoint sum mismatch");
        assert_eq!(r.blocks, WIKI_X4_BLOCKS, "public block count mismatch");
    }

    let cpu_s = (p1.cpu_ticks - p0.cpu_ticks) as f64 / hz as f64;
    let minflt = p1.minflt - p0.minflt;
    let vol_csw = p1.vol_csw - p0.vol_csw;
    let invol_csw = p1.invol_csw - p0.invol_csw;
    let gb_s = (r.bytes as f64) / r.wall_s / 1e9;

    println!(
        r#"{{"mode":"{mode}","cond":"{cond}","threads":{threads},"bytes":{bytes},"blocks":{blocks},"wall":{wall:.9},"gb_s":{gb_s:.4},"first_buf_s":{fb:.9},"consumer_s":{cs:.9},"drop_s":{ds:.9},"cpu":{cpu_s:.6},"rss_kb":{rss},"minflt":{minflt},"vol_csw":{vol_csw},"invol_csw":{invol_csw},"main_dec":{md},"worker_dec":{wd},"pool_hits":{ph},"pool_misses":{pm},"small_blocks":{sb},"fallback":{fbk},"hash":"{hash:016x}","verify":"{vhash:016x}"}}"#,
        bytes = r.bytes,
        blocks = r.blocks,
        wall = r.wall_s,
        fb = r.first_buf_s,
        cs = r.consumer_s,
        ds = r.drop_s,
        rss = p1.rss_kb,
        md = r.main_decoded,
        wd = r.worker_decoded,
        ph = r.pool_hits,
        pm = r.pool_misses,
        sb = r.small_blocks,
        fbk = r.fallback,
        hash = r.hash,
        vhash = v.hash,
    );
}
