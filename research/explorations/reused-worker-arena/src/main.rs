//! Claim `reused-worker-arena`: give each worker one reused, pre-touched output arena, so no
//! block's output ever lands in fresh memory, and compare with fresh output memory at each
//! worker count. Exploratory record only (R1): it uses mibz2's public kernels
//! (`block::read_item_with_scratch`, `decode_block` with `bwt::OpenCells`, the pool workers'
//! inverse) and its shipped entry points, and changes nothing in `src/`.
//!
//! Arms (one per process; `run` prints one JSON line per call, call 0 cold):
//! - `par`: shipped `decode_parallel` (fresh whole-output destination, freed after each call).
//! - `into-fresh`: `placed::contiguous::try_decode_into` into a fresh `vec![0; cap]` per call
//!   (calloc: demand-zero pages, first touched by the workers).
//! - `into-reuse`: the same into one destination allocated and written once before call 0
//!   (#3653's reused whole-output buffer).
//! - `pooled`: `pooled::decode_pooled_into` with a sink that only counts bytes (blocks decoded
//!   into the pool's recycled buffers, `WINDOW_PER_WORKER = 4`, delivered in order).
//! - `arena`: this driver; every worker keeps one output arena (reused across blocks and
//!   calls, so pre-touched from call 1) and its scratch; each block is decoded into the arena,
//!   its CRC checked, and the arena cleared for the next.
//! - `arena4`: the same with four arenas a worker, rotated (Neon B6's `W = 4` against `W = 1`).
//! - `fresh`: this driver with a fresh output buffer for every block (glibc's mmap threshold
//!   fixed at 128 KiB so each one is a new mapping, first touched by the worker and unmapped
//!   after): the only difference from `arena` is fresh output memory.
//! - `fresh-keep` (added after the first VM run, PREDICTION.md amendment 1): as `fresh`, but
//!   each block's buffer is kept until every worker has finished, then all are freed inside
//!   the call, as a whole-output destination is. `fresh` unmaps each block's buffer while
//!   the other workers run, which adds a TLB shootdown to every block; `fresh-keep` does not.
//! - `cold`: this driver with all worker state (scratch, arena) made anew each call: the
//!   arena is reused across blocks within a call only.
//!
//! The driver arms find block boundaries with `mibz2::scan` on the calling thread first (one
//! thread, charged inside each call's wall and CPU, and reported apart as `scan_ms`), then the
//! workers take blocks in any order from an atomic counter. Each block's CRC is checked by
//! `decode_block`; `scan` checks each stream's combined CRC against the blocks' stored CRCs.

use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch};
use mibz2::{bwt, decode_block, BlockSpan, Error, ErrorKind, Kernels, Scratch};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timeval {
    sec: i64,
    usec: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RUsage {
    utime: Timeval,
    stime: Timeval,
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
    fn getrusage(who: i32, usage: *mut RUsage) -> i32;
    fn mallopt(param: i32, value: i32) -> i32;
}

fn rusage() -> RUsage {
    let mut r = RUsage::default();
    // SAFETY: `r` is a valid, writable `struct rusage` (x86-64 Linux layout) for the call
    unsafe { getrusage(0, &mut r) };
    r
}

fn ms(t: Timeval) -> f64 {
    t.sec as f64 * 1e3 + t.usec as f64 / 1e3
}

type K = bwt::OpenCells;

/// The last call's time spent freeing `fresh-keep`'s kept buffers, in nanoseconds
static FREE_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Out {
    /// `w` arenas a worker, rotated
    Arena(usize),
    /// a fresh buffer every block
    Fresh,
    /// a fresh buffer every block, all kept until the workers are done
    FreshKeep,
}

struct Worker {
    scratch: Scratch<K>,
    scan: ScanScratch,
    syms: Vec<u16>,
    arenas: Vec<Vec<u8>>,
    turn: usize,
}

impl Worker {
    fn new(w: usize) -> Self {
        Worker {
            scratch: Scratch::<K>::default(),
            scan: ScanScratch::default(),
            syms: Vec::new(),
            arenas: (0..w).map(|_| Vec::new()).collect(),
            turn: 0,
        }
    }
}

/// The first failure by block index (the order `decode` would report it in)
type Failure = Mutex<Option<Error>>;

fn fail(f: &Failure, e: Error) {
    let mut g = f.lock().unwrap();
    let earlier = match (&*g, e.block) {
        (None, _) => true,
        (Some(old), Some(b)) => old.block.map_or(true, |o| b < o),
        (Some(_), None) => false,
    };
    if earlier {
        *g = Some(e);
    }
}

/// Every block in `spans` decoded by `workers.len()` threads; returns the bytes decoded.
/// With `keep`, each block's bytes are also copied out by index (exactness runs only).
fn drive(
    data: &[u8],
    spans: &[BlockSpan],
    workers: &mut [Worker],
    out: Out,
    k: Kernels,
    keep: Option<&Mutex<Vec<Vec<u8>>>>,
) -> Result<u64, Error> {
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let failure: Failure = Mutex::new(None);
    let bytes = AtomicUsize::new(0);
    let kept: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for w in workers.iter_mut() {
            let (next, stop, failure, bytes, kept) = (&next, &stop, &failure, &bytes, &kept);
            s.spawn(move || {
                let mut mine = 0usize;
                let mut fresh: Vec<u8> = Vec::new();
                let mut mine_kept: Vec<Vec<u8>> = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= spans.len() || stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let sp = &spans[i];
                    let at = |kind| Error {
                        kind,
                        block: Some(sp.index),
                        bit: Some(sp.start_bit),
                    };
                    let mut br = Bits::at(data, sp.start_bit);
                    let syms = std::mem::take(&mut w.syms);
                    let item = block::read_item_with_scratch(&mut br, sp.level, syms, &mut w.scan);
                    if br.overran() {
                        if let Ok(Item::Block(b)) = item {
                            w.syms = b.syms;
                        }
                        fail(failure, at(ErrorKind::Truncated));
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                    let b = match item {
                        Ok(Item::Block(b)) => b,
                        Ok(Item::End(_)) => {
                            fail(failure, at(ErrorKind::Internal("end marker at a block span".into())));
                            stop.store(true, Ordering::Relaxed);
                            break;
                        }
                        Err((kind, s)) => {
                            w.syms = s;
                            fail(failure, at(kind));
                            stop.store(true, Ordering::Relaxed);
                            break;
                        }
                    };
                    let dst: &mut Vec<u8> = match out {
                        Out::Arena(n) => {
                            let a = &mut w.arenas[w.turn % n];
                            w.turn = w.turn.wrapping_add(1);
                            a.clear();
                            a
                        }
                        Out::Fresh | Out::FreshKeep => {
                            fresh = Vec::with_capacity(b.max_len + (b.max_len >> 2));
                            &mut fresh
                        }
                    };
                    let r = decode_block(&b, k, &mut w.scratch, dst);
                    w.syms = b.syms;
                    match r {
                        Ok(_) => {
                            mine += dst.len();
                            if let Some(keep) = keep {
                                keep.lock().unwrap()[i] = dst.clone();
                            }
                        }
                        Err(kind) => {
                            fail(failure, at(kind));
                            stop.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                    if out == Out::Fresh {
                        // its pages go back to the kernel: the next block's are fresh
                        drop(std::mem::take(&mut fresh));
                    } else if out == Out::FreshKeep {
                        mine_kept.push(std::mem::take(&mut fresh));
                    }
                }
                bytes.fetch_add(mine, Ordering::Relaxed);
                kept.lock().unwrap().append(&mut mine_kept);
            });
        }
    });
    // a destination's pages are freed with it, after every worker is done (timed apart:
    // `free_ms` in the JSON)
    let t = Instant::now();
    drop(kept);
    FREE_NS.store(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
    match failure.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(bytes.into_inner() as u64),
    }
}

/// `scan`'s spans up to its first error (the error kept for after the blocks before it)
fn spans(data: &[u8]) -> (Vec<BlockSpan>, Option<Error>) {
    let mut v = Vec::new();
    for r in mibz2::scan(data) {
        match r {
            Ok(s) => v.push(s),
            Err(e) => return (v, Some(e)),
        }
    }
    (v, None)
}

/// A driver arm's whole call: scan, then the workers; errors in `decode`'s order
fn driver_call(
    data: &[u8],
    workers: &mut [Worker],
    out: Out,
    k: Kernels,
    keep: Option<&Mutex<Vec<Vec<u8>>>>,
    scan_ms: &mut f64,
) -> Result<u64, Error> {
    let t = Instant::now();
    let (sp, scan_err) = spans(data);
    *scan_ms = t.elapsed().as_secs_f64() * 1e3;
    if let Some(keep) = keep {
        keep.lock().unwrap().resize(sp.len(), Vec::new());
    }
    let n = drive(data, &sp, workers, out, k, keep)?;
    match scan_err {
        Some(e) => Err(e),
        None => Ok(n),
    }
}

fn arm_out(arm: &str) -> Option<(Out, bool)> {
    match arm {
        "arena" => Some((Out::Arena(1), true)),
        "arena4" => Some((Out::Arena(4), true)),
        "fresh" => Some((Out::Fresh, true)),
        "fresh-keep" => Some((Out::FreshKeep, true)),
        "cold" => Some((Out::Arena(1), false)),
        _ => None,
    }
}

const M_MMAP_THRESHOLD: i32 = -3;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("run") => run(&args[2], &args[3], args[4].parse().unwrap(), args[5].parse().unwrap()),
        Some("dump") => dump(&args[2], &args[3], args[4].parse().unwrap(), &args[5]),
        Some("malformed") => malformed(&args[2], args[3].parse().unwrap()),
        _ => {
            eprintln!(
                "usage: reused-worker-arena run ARM FILE THREADS CALLS | dump ARM FILE THREADS OUT | malformed FILE THREADS"
            );
            std::process::exit(2)
        }
    }
}

/// One call of a non-driver arm; returns the bytes
fn shipped_call(arm: &str, data: &[u8], threads: usize, cap: usize, reuse: &mut Vec<u8>) -> Result<u64, Error> {
    match arm {
        "par" => mibz2::decode_parallel(data, threads).map(|v| v.len() as u64),
        "into-fresh" => {
            let mut v = vec![0u8; cap];
            mibz2::placed::contiguous::try_decode_into(data, &mut v, threads)
                .map(|n| n as u64)
                .ok_or_else(|| Error::new(ErrorKind::Internal("try_decode_into refused".into())))
        }
        "into-reuse" => mibz2::placed::contiguous::try_decode_into(data, reuse, threads)
            .map(|n| n as u64)
            .ok_or_else(|| Error::new(ErrorKind::Internal("try_decode_into refused".into()))),
        "pooled" => {
            let mut n = 0u64;
            mibz2::pooled::decode_pooled_into(data, threads, |b| n += b.len() as u64).map(|_| n)
        }
        _ => panic!("unknown arm {arm}"),
    }
}

fn run(arm: &str, file: &str, threads: usize, calls: usize) {
    let data = std::fs::read(file).unwrap();
    let k = Kernels::detect();
    if arm == "fresh" || arm == "fresh-keep" {
        // SAFETY: plain libc call; fixes the threshold so each block's buffer is a new mapping
        unsafe { mallopt(M_MMAP_THRESHOLD, 128 << 10) };
    }
    // the destination arms' capacity: the decoded size and 1 MiB (found before any timing)
    let cap = if arm.starts_with("into") {
        mibz2::decode_parallel(&data, threads).unwrap().len() + (1 << 20)
    } else {
        0
    };
    let mut reuse = Vec::new();
    if arm == "into-reuse" {
        reuse = vec![0u8; cap];
        // written once, so every page is touched before call 0
        reuse.fill(1);
    }
    let driver = arm_out(arm);
    let mut workers: Vec<Worker> = match driver {
        Some((Out::Arena(w), _)) => (0..threads).map(|_| Worker::new(w)).collect(),
        Some((Out::Fresh | Out::FreshKeep, _)) => (0..threads).map(|_| Worker::new(0)).collect(),
        None => Vec::new(),
    };
    for call in 0..calls {
        FREE_NS.store(0, Ordering::Relaxed);
        let r0 = rusage();
        let t = Instant::now();
        let mut scan_ms = 0.0;
        let res = match driver {
            Some((out, persist)) => {
                if !persist {
                    workers = (0..threads).map(|_| Worker::new(1)).collect();
                }
                let r = driver_call(&data, &mut workers, out, k, None, &mut scan_ms);
                if !persist {
                    workers = Vec::new();
                }
                r
            }
            None => shipped_call(arm, &data, threads, cap, &mut reuse),
        };
        let wall = t.elapsed().as_secs_f64() * 1e3;
        let r1 = rusage();
        let (ok, bytes) = match &res {
            Ok(n) => (true, *n),
            Err(_) => (false, 0),
        };
        println!(
            "{{\"arm\":\"{arm}\",\"file\":\"{}\",\"threads\":{threads},\"call\":{call},\"wall_ms\":{wall:.3},\"user_ms\":{:.3},\"sys_ms\":{:.3},\"minflt\":{},\"majflt\":{},\"nivcsw\":{},\"scan_ms\":{scan_ms:.3},\"free_ms\":{:.3},\"bytes\":{bytes},\"ok\":{ok},\"maxrss_kb\":{}}}",
            std::path::Path::new(file).file_name().unwrap().to_string_lossy(),
            ms(r1.utime) - ms(r0.utime),
            ms(r1.stime) - ms(r0.stime),
            r1.minflt - r0.minflt,
            r1.majflt - r0.majflt,
            r1.nivcsw - r0.nivcsw,
            FREE_NS.load(Ordering::Relaxed) as f64 / 1e6,
            r1.maxrss,
        );
    }
}

/// The arm's whole output, to compare with libbzip2's
fn output(arm: &str, data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let k = Kernels::detect();
    match arm_out(arm) {
        Some((out, _)) => {
            let w = match out {
                Out::Arena(w) => w,
                Out::Fresh | Out::FreshKeep => 0,
            };
            let mut workers: Vec<Worker> = (0..threads).map(|_| Worker::new(w)).collect();
            let keep = Mutex::new(Vec::new());
            let mut scan_ms = 0.0;
            driver_call(data, &mut workers, out, k, Some(&keep), &mut scan_ms)?;
            Ok(keep.into_inner().unwrap().concat())
        }
        None => match arm {
            "par" => mibz2::decode_parallel(data, threads),
            "pooled" => {
                let mut v = Vec::new();
                mibz2::pooled::decode_pooled_into(data, threads, |b| v.extend_from_slice(b))?;
                Ok(v)
            }
            "into-fresh" | "into-reuse" => {
                let cap = mibz2::decode_parallel(data, threads)?.len() + (1 << 20);
                let mut v = vec![0u8; cap];
                if arm == "into-reuse" {
                    // a reused destination holds old bytes: check writing over them
                    v.fill(1);
                }
                let n = mibz2::placed::contiguous::try_decode_into(data, &mut v, threads)
                    .ok_or_else(|| Error::new(ErrorKind::Internal("try_decode_into refused".into())))?;
                v.truncate(n);
                Ok(v)
            }
            _ => panic!("unknown arm {arm}"),
        },
    }
}

fn dump(arm: &str, file: &str, threads: usize, path: &str) {
    let data = std::fs::read(file).unwrap();
    let v = output(arm, &data, threads).unwrap();
    std::fs::write(path, v).unwrap();
}

/// Truncated, bit-flipped and CRC-corrupted copies of FILE: each driver arm's result (bytes,
/// or the error's kind and block) against `mibz2::decode`'s
fn malformed(file: &str, threads: usize) {
    let data = std::fs::read(file).unwrap();
    let (sp, _) = spans(&data);
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    let n = data.len();
    for f in [1usize, 2, 5, 10, 25, 50, 75, 90, 99] {
        let cut = n * f / 100;
        cases.push((format!("truncate@{cut}"), data[..cut].to_vec()));
    }
    cases.push(("truncate@-1".into(), data[..n - 1].to_vec()));
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    for i in 0..40 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let byte = (x as usize) % n;
        let bit = (x >> 32) as u8 % 8;
        let mut d = data.clone();
        d[byte] ^= 1 << bit;
        cases.push((format!("flip{i}@{byte}.{bit}"), d));
    }
    for (j, s) in sp.iter().enumerate().step_by((sp.len() / 8).max(1)) {
        // the block's stored CRC: the 32 bits after its 48-bit magic
        let bitpos = s.start_bit + 48 + 7;
        let mut d = data.clone();
        d[(bitpos / 8) as usize] ^= 0x80 >> (bitpos % 8);
        cases.push((format!("crc-block{j}"), d));
    }
    let mut agree = 0;
    let mut total = 0;
    for (name, d) in &cases {
        let want = mibz2::decode(d);
        for arm in ["arena", "arena4", "fresh", "fresh-keep", "cold"] {
            let got = output(arm, d, threads);
            total += 1;
            let same = match (&want, &got) {
                (Ok(a), Ok(b)) => a == b,
                (Err(a), Err(b)) => a.kind == b.kind && a.block == b.block,
                _ => false,
            };
            if same {
                agree += 1;
            }
            let show = |r: &Result<Vec<u8>, Error>| match r {
                Ok(v) => format!("ok {} bytes", v.len()),
                Err(e) => format!("{:?} block {:?}", e.kind, e.block),
            };
            println!(
                "{name}\t{arm}\t{}\tdecode: {}\tarm: {}",
                if same { "same" } else { "DIFFERENT" },
                show(&want),
                show(&got)
            );
        }
    }
    println!("malformed: {agree} of {total} arm results the same as decode's ({} cases)", cases.len());
}
