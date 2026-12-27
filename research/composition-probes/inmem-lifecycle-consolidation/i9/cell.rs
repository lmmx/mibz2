//! One timed decode of a `.bz2` already in memory: `cell API SINK STATE THREADS FILE`
//! (README.md, "The cell"). Built as an example of each compared source, so one file is the
//! consumer, the clock and the checks of all of them.
//!
//! - API: `internal`, `pooled::par_fused::decode_into_with_stats`, or `public`,
//!   `BzReader::parallel_in_memory` drained through `fill_buf`. The input is the same allocation.
//! - SINK: `ends` reads each block's length, first and last byte (decoder-only). `hash` runs
//!   examples/ab.rs's hash over every byte on the calling thread, as History's harness does.
//! - STATE: `fresh`, the process's first decode, or `warm`, its second.
//!
//! `api_s` runs from the call (or the reader's construction) until every byte is delivered and
//! the workers are joined, and `api_cpu` is the process's over the same span. Afterwards, untimed,
//! the file is decoded again through the same API and hashed; the timed run's own result must
//! agree. `cpu` is the whole process's, the untimed work with it: `ab` takes it off the machine's
//! busy time, and would call the rest another program's and wait for it.
//! `cell bytes API THREADS FILE` writes the output instead, for a SHA-256, and `cell dispatch THREADS
//! PHYSICAL LOGICAL` prints the pool's workers on that many cores and CPUs of the i9, 0 for no pool.
use mibz2::parallel::{pool_workers, Machine, Quota, Topology};
use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::{BzReader, Kernels};
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone)]
struct Input(Arc<Vec<u8>>);

impl AsRef<[u8]> for Input {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// What the consumer keeps: `ends` always, `hash` only when it is the sink.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    bytes: u64,
    ends: u64,
    hash: Option<u64>,
}

/// examples/ab.rs's `Hash`, copied: four lanes of multiply and rotate.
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

/// The reader as a user gets it. Off the measured machine only, `CELL_WORKERS` forces the pool.
fn public(data: Input, threads: usize) -> BzReader<std::io::Cursor<Input>> {
    match std::env::var("CELL_WORKERS") {
        Ok(w) => BzReader::parallel_in_memory_as(data, threads, Some(w.parse().unwrap())),
        Err(_) => BzReader::parallel_in_memory(data, threads),
    }
}

/// Decode through one API, every block given to `sink`. Returns the seconds and CPU seconds.
fn decode(api: &str, data: &Input, threads: usize, mut sink: impl FnMut(&[u8])) -> (f64, f64) {
    let c0 = cpu_s();
    let t0 = Instant::now();
    if api == "internal" {
        let stats = decode_into_with_stats(&data.0, threads, sink).unwrap();
        let s = t0.elapsed().as_secs_f64();
        assert!(!stats.fallback, "the pool fell back");
        return (s, cpu_s() - c0);
    }
    let mut r = public(data.clone(), threads);
    loop {
        let b = r.fill_buf().unwrap();
        if b.is_empty() {
            break;
        }
        sink(b);
        let n = b.len();
        r.consume(n);
    }
    let s = t0.elapsed().as_secs_f64();
    let c = cpu_s() - c0;
    assert!(
        threads > 1 && r.parallel_decoder().is_none(),
        "parallel_in_memory did not take the whole-block pool here"
    );
    (s, c)
}

fn run(api: &str, hashed: bool, data: &Input, threads: usize) -> (Seen, f64, f64) {
    let (mut bytes, mut ends) = (0u64, 0u64);
    let mut hash = Hash::new();
    let mut look = |b: &[u8]| {
        bytes += b.len() as u64;
        if let (Some(&a), Some(&z)) = (b.first(), b.last()) {
            ends = ends.wrapping_add(u64::from(a) + u64::from(z));
        }
    };
    let (s, c) = if hashed {
        decode(api, data, threads, |b| {
            look(b);
            hash.update(b);
        })
    } else {
        decode(api, data, threads, &mut look)
    };
    let hash = hashed.then(|| hash.finish());
    (Seen { bytes, ends, hash }, s, c)
}

/// This process's CPU seconds, every thread's, live or finished. (Not /proc's 10 ms ticks: a small
/// file decodes in less than one.)
fn cpu_s() -> f64 {
    #[repr(C)]
    struct Timespec {
        s: i64,
        ns: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
    let mut t = Timespec { s: 0, ns: 0 };
    // SAFETY: Linux's 64-bit `timespec`, written by the call and valid for it
    assert_eq!(
        unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut t) },
        0
    );
    t.s as f64 + t.ns as f64 / 1e9
}

/// The workers `public` runs the pool on where this process may use `logical` CPUs of `phys` cores
/// of an i9-10900K, by this source's own dispatch, and 0 where it takes the stream decoder
fn dispatch(threads: &str, phys: &str, logical: &str) -> usize {
    if let Ok(w) = std::env::var("CELL_WORKERS") {
        return w.parse().unwrap();
    }
    let at = |phys, logical| Topology {
        phys,
        logical,
        l3: 20 << 20,
    };
    let phys = phys.parse().unwrap();
    let i9 = Machine {
        phys: Some(phys),
        l3: Some(20 << 20),
        target: Some(at(phys, logical.parse().unwrap())),
        machine: Some(at(10, 20)),
        quota: Quota::Unlimited,
    };
    pool_workers(threads.parse().unwrap(), Kernels::detect(), &i9).unwrap_or(0)
}

fn peak_kib() -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn main() {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let ["bytes", api @ ("internal" | "public"), threads, file] = args[..] {
        let data = Input(Arc::new(std::fs::read(file).unwrap()));
        let mut out = std::io::stdout().lock();
        decode(api, &data, threads.parse().unwrap(), |b| {
            out.write_all(b).unwrap()
        });
        return;
    }
    if let ["dispatch", threads, phys, logical] = args[..] {
        println!("{}", dispatch(threads, phys, logical));
        return;
    }
    let [api @ ("internal" | "public"), sink @ ("ends" | "hash"), state @ ("fresh" | "warm"), threads, file] =
        args[..]
    else {
        eprintln!("usage: cell internal|public ends|hash fresh|warm THREADS FILE");
        std::process::exit(2);
    };
    let threads: usize = threads.parse().unwrap();
    let data = Input(Arc::new(std::fs::read(file).unwrap()));
    let read_s = t0.elapsed().as_secs_f64();
    let hashed = sink == "hash";
    let warm = (state == "warm").then(|| run(api, hashed, &data, threads).0);
    let (seen, api_s, api_cpu) = run(api, hashed, &data, threads);
    let rss = peak_kib();
    assert!(warm.is_none_or(|w| w == seen));

    let t1 = Instant::now();
    let (check, ..) = run(api, true, &data, threads);
    assert_eq!((seen.bytes, seen.ends), (check.bytes, check.ends));
    assert!(seen.hash.is_none() || seen.hash == check.hash);
    let verify_s = t1.elapsed().as_secs_f64();
    println!(
        r#"{{"wall":{:.6},"cpu":{:.6},"api_cpu":{api_cpu:.6},"rss_kb":{rss},"out":{},"hash":"{:016x}","read_s":{read_s:.6},"api_s":{api_s:.6},"verify_s":{verify_s:.6},"err":""}}"#,
        t0.elapsed().as_secs_f64(),
        cpu_s(),
        seen.bytes,
        check.hash.unwrap(),
    );
}
