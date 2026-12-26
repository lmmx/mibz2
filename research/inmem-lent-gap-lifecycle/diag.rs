//! Matched internal/public stage-timing diagnostic for `BzReader::parallel_in_memory` (`fill_buf`)
//! vs `mibz2::pooled::par_fused::decode_into_with_stats`.
//!
//! Compile standalone against any `par-fused` library build:
//!   rustc --edition 2021 -O -L dependency=target/release/deps \
//!     --extern mibz2=target/release/libmibz2.rlib \
//!     research/inmem-lent-gap-lifecycle/diag.rs -o target/diag
//!
//! Modes: `<variant>_<state>`, where
//!   variant in {int-end, pub-end, pub-disp-end, int-hash, pub-hash, pub-read4m-hash}
//!   state   in {fresh, warm}
//! Also supports `dispatch <threads> <file>` and `hash_only <threads> <file>`.
//! Run under `taskset` for pinned vs unpinned affinity comparisons.

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::fs;
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

// Exact 4-lane multiply-rotate Hash from examples/ab.rs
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

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    maxrss: i64,
    ixrss: i64,
    idrss: i64,
    isrss: i64,
    minflt: i64,
    majflt: i64,
    nswap: i64,
    inblock: i64,
    oublock: i64,
    msgsnd: i64,
    msgrcv: i64,
    nsignals: i64,
    nvcsw: i64,
    nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage() -> Rusage {
    let mut r = Rusage::default();
    // SAFETY: plain LP64 struct rusage out-parameter populated by the Linux kernel.
    let rc = unsafe { getrusage(0, &mut r) };
    assert_eq!(rc, 0, "getrusage(RUSAGE_SELF) failed");
    r
}

fn tv_ms(t: [i64; 2]) -> f64 {
    t[0] as f64 * 1e3 + t[1] as f64 * 1e-3
}

fn vm_hwm_kb() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[derive(Default)]
struct Timings {
    wall_ms: f64,
    user_ms: f64,
    sys_ms: f64,
    minflt: i64,
    nvcsw: i64,
    nivcsw: i64,
    create_ms: f64,
    first_ms: f64,
    mid_ms: f64,
    eof_ms: f64,
    drop_ms: f64,
    hash_ms: f64,
    blocks: u64,
    bytes: usize,
    ends: u64,
    hash: u64,
}

fn run_internal(data: &[u8], threads: usize, do_hash: bool) -> Timings {
    let r0 = rusage();
    let t0 = Instant::now();
    let mut n = 0usize;
    let mut ends = 0u64;
    let mut blocks = 0u64;
    let mut h = AbHash::new();
    let mut hash_ns = 0u128;
    let mut first_ms = 0.0;
    let stats = decode_into_with_stats(data, threads, |s| {
        if blocks == 0 {
            first_ms = t0.elapsed().as_secs_f64() * 1000.0;
        }
        blocks += 1;
        n += s.len();
        if let Some(&f) = s.first() {
            ends = ends.wrapping_add(u64::from(f));
        }
        if let Some(&l) = s.last() {
            ends = ends.wrapping_add(u64::from(l));
        }
        if do_hash {
            let th0 = Instant::now();
            h.update(s);
            hash_ns += th0.elapsed().as_nanos();
        }
    })
    .unwrap();
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let r1 = rusage();
    assert!(!stats.fallback);
    Timings {
        wall_ms,
        user_ms: tv_ms(r1.utime) - tv_ms(r0.utime),
        sys_ms: tv_ms(r1.stime) - tv_ms(r0.stime),
        minflt: r1.minflt - r0.minflt,
        nvcsw: r1.nvcsw - r0.nvcsw,
        nivcsw: r1.nivcsw - r0.nivcsw,
        first_ms,
        mid_ms: wall_ms - first_ms,
        hash_ms: hash_ns as f64 / 1e6,
        blocks,
        bytes: n,
        ends,
        hash: if do_hash { h.finish() } else { 0 },
        ..Timings::default()
    }
}

fn run_public_lent(data: Arc<[u8]>, threads: usize, do_hash: bool, auto_dispatch: bool) -> Timings {
    let workers = threads.saturating_sub(1);
    let r0 = rusage();
    let t0 = Instant::now();
    let mut r = if auto_dispatch {
        BzReader::parallel_in_memory(data, threads)
    } else {
        BzReader::parallel_in_memory_as(data, threads, Some(workers))
    };
    let t_create = Instant::now();
    let mut n = 0usize;
    let mut ends = 0u64;
    let mut blocks = 0u64;
    let mut h = AbHash::new();
    let mut hash_ns = 0u128;
    let mut t_first: Option<Instant> = None;
    let mut t_last_data = t_create;
    loop {
        let b = r.fill_buf().unwrap();
        if b.is_empty() {
            let t_eof = Instant::now();
            drop(r);
            let t_drop = Instant::now();
            let r1 = rusage();
            let first = t_first.unwrap_or(t_eof);
            return Timings {
                wall_ms: t_eof.duration_since(t0).as_secs_f64() * 1000.0,
                user_ms: tv_ms(r1.utime) - tv_ms(r0.utime),
                sys_ms: tv_ms(r1.stime) - tv_ms(r0.stime),
                minflt: r1.minflt - r0.minflt,
                nvcsw: r1.nvcsw - r0.nvcsw,
                nivcsw: r1.nivcsw - r0.nivcsw,
                create_ms: t_create.duration_since(t0).as_secs_f64() * 1000.0,
                first_ms: first.duration_since(t_create).as_secs_f64() * 1000.0,
                mid_ms: t_last_data.duration_since(first).as_secs_f64() * 1000.0,
                eof_ms: t_eof.duration_since(t_last_data).as_secs_f64() * 1000.0,
                drop_ms: t_drop.duration_since(t_eof).as_secs_f64() * 1000.0,
                hash_ms: hash_ns as f64 / 1e6,
                blocks,
                bytes: n,
                ends,
                hash: if do_hash { h.finish() } else { 0 },
            };
        }
        if t_first.is_none() {
            t_first = Some(Instant::now());
        }
        blocks += 1;
        n += b.len();
        if let Some(&f) = b.first() {
            ends = ends.wrapping_add(u64::from(f));
        }
        if let Some(&l) = b.last() {
            ends = ends.wrapping_add(u64::from(l));
        }
        if do_hash {
            let th0 = Instant::now();
            h.update(b);
            hash_ns += th0.elapsed().as_nanos();
        }
        let len = b.len();
        r.consume(len);
        t_last_data = Instant::now();
    }
}

fn run_public_read4m(data: Arc<[u8]>, threads: usize, do_hash: bool) -> Timings {
    let workers = threads.saturating_sub(1);
    let r0 = rusage();
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let t_create = Instant::now();
    let mut buf = vec![0u8; 4 << 20];
    let mut n = 0usize;
    let mut h = AbHash::new();
    let mut hash_ns = 0u128;
    let mut t_first: Option<Instant> = None;
    let mut t_last_data = t_create;
    loop {
        let k = r.read(&mut buf).unwrap();
        if k == 0 {
            let t_eof = Instant::now();
            drop(r);
            let t_drop = Instant::now();
            let r1 = rusage();
            let first = t_first.unwrap_or(t_eof);
            return Timings {
                wall_ms: t_eof.duration_since(t0).as_secs_f64() * 1000.0,
                user_ms: tv_ms(r1.utime) - tv_ms(r0.utime),
                sys_ms: tv_ms(r1.stime) - tv_ms(r0.stime),
                minflt: r1.minflt - r0.minflt,
                nvcsw: r1.nvcsw - r0.nvcsw,
                nivcsw: r1.nivcsw - r0.nivcsw,
                create_ms: t_create.duration_since(t0).as_secs_f64() * 1000.0,
                first_ms: first.duration_since(t_create).as_secs_f64() * 1000.0,
                mid_ms: t_last_data.duration_since(first).as_secs_f64() * 1000.0,
                eof_ms: t_eof.duration_since(t_last_data).as_secs_f64() * 1000.0,
                drop_ms: t_drop.duration_since(t_eof).as_secs_f64() * 1000.0,
                hash_ms: hash_ns as f64 / 1e6,
                bytes: n,
                hash: if do_hash { h.finish() } else { 0 },
                ..Timings::default()
            };
        }
        if t_first.is_none() {
            t_first = Some(Instant::now());
        }
        n += k;
        if do_hash {
            let th0 = Instant::now();
            h.update(&buf[..k]);
            hash_ns += th0.elapsed().as_nanos();
        }
        t_last_data = Instant::now();
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = args[1].as_str();
    let threads: usize = args[2].parse().unwrap();
    let path = &args[3];
    if mode == "dispatch" {
        let t0 = Instant::now();
        let w0 = mibz2::parallel::pool_workers(
            threads,
            mibz2::Kernels::detect(),
            &mibz2::parallel::Machine::here(),
        );
        let fresh_us = t0.elapsed().as_secs_f64() * 1e6;
        let t1 = Instant::now();
        let w1 = mibz2::parallel::pool_workers(
            threads,
            mibz2::Kernels::detect(),
            &mibz2::parallel::Machine::here(),
        );
        let warm_us = t1.elapsed().as_secs_f64() * 1e6;
        println!(
            r#"{{"mode":"dispatch","threads":{},"w0":{},"w1":{},"fresh_us":{:.1},"warm_us":{:.1}}}"#,
            threads,
            w0.map_or(-1, |v| v as i64),
            w1.map_or(-1, |v| v as i64),
            fresh_us,
            warm_us
        );
        return;
    }
    let data: Arc<[u8]> = fs::read(path).unwrap().into();
    let (base, state) = mode.split_once('_').unwrap();
    let warm = match state {
        "warm" => true,
        "fresh" => false,
        _ => panic!("bad state {state}"),
    };
    if warm {
        let _ = match base {
            "int-end" | "int-hash" => run_internal(&data, threads, false),
            "pub-end" | "pub-hash" => run_public_lent(data.clone(), threads, false, false),
            "pub-disp-end" => run_public_lent(data.clone(), threads, false, true),
            "pub-read4m-hash" => run_public_read4m(data.clone(), threads, false),
            _ => panic!("bad mode {base}"),
        };
    }
    let t = match base {
        "int-end" => run_internal(&data, threads, false),
        "int-hash" => run_internal(&data, threads, true),
        "pub-end" => run_public_lent(data, threads, false, false),
        "pub-hash" => run_public_lent(data, threads, true, false),
        "pub-disp-end" => run_public_lent(data, threads, false, true),
        "pub-read4m-hash" => run_public_read4m(data, threads, true),
        _ => panic!("bad mode {base}"),
    };
    let rss = vm_hwm_kb();
    println!(
        r#"{{"mode":"{mode}","threads":{threads},"wall_ms":{:.3},"user_ms":{:.3},"sys_ms":{:.3},"cpu_ms":{:.3},"minflt":{},"nvcsw":{},"nivcsw":{},"rss_kb":{rss},"create_ms":{:.3},"first_ms":{:.3},"mid_ms":{:.3},"eof_ms":{:.3},"drop_ms":{:.3},"hash_ms":{:.3},"blocks":{},"bytes":{},"ends":"{:x}","hash":"{:016x}"}}"#,
        t.wall_ms,
        t.user_ms,
        t.sys_ms,
        t.user_ms + t.sys_ms,
        t.minflt,
        t.nvcsw,
        t.nivcsw,
        t.create_ms,
        t.first_ms,
        t.mid_ms,
        t.eof_ms,
        t.drop_ms,
        t.hash_ms,
        t.blocks,
        t.bytes,
        t.ends,
        t.hash
    );
}
