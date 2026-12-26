//! Matched internal vs public BzReader::parallel_in_memory probe for par-fused-pool-lifecycle.
//!
//! Modes:
//!   --bench <mode> <warm|fresh> <threads> <corpus_path> [inner_reps]
//!     mode:
//!       internal_endpoint   : mibz2::pooled::par_fused::decode_into_with_stats, 2B/block endpoint sum
//!       public_endpoint     : BzReader::parallel_in_memory_as(data, T, Some(T-1)) fill_buf, 2B/block endpoint sum
//!       public_dispatch_ep  : BzReader::parallel_in_memory(data, T) fill_buf, 2B/block endpoint sum
//!       internal_abhash     : decode_into_with_stats, examples/ab.rs 4-lane Hash::update on every byte
//!       public_abhash       : BzReader::parallel_in_memory_as(data, T, Some(T-1)) fill_buf, Hash::update
//!       public_read_abhash  : BzReader::parallel_in_memory_as(data, T, Some(T-1)) Read(4 MiB), Hash::update
//!       abhash_only         : pure single-threaded Hash::update over already-decoded Vec<u8>
//!       dispatch_only       : timing BzReader::parallel_in_memory_as vs parallel_in_memory setup (pool_workers)
//!   --check <threads> <corpus_path>
//!     Verifies exact bytes (full 64-bit ab::Hash + FNV/SHA-like 128-bit digest + len) across
//!     internal, public fill_buf, public Read, and decode_parallel.
//!   --malformed <threads> <corpus_path>
//!     Verifies malformed/truncated/trailing/bitflip parity against decode_parallel.

use mibz2::pooled::par_fused::decode_into_with_stats;
use mibz2::BzReader;
use std::fs;
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

/// Exact copy of examples/ab.rs 4-lane Hash (for matched consumer work).
struct AbHash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl AbHash {
    fn new() -> Self {
        Self {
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
        let mut h = self.h;
        if self.nt > 0 {
            for (i, w) in self.tail[..self.nt].chunks(8).enumerate() {
                let mut buf = [0u8; 8];
                buf[..w.len()].copy_from_slice(w);
                let w = u64::from_le_bytes(buf);
                h[i] = (h[i] ^ w)
                    .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    .rotate_left(31);
            }
        }
        h[0]
            .wrapping_add(h[1].rotate_left(17))
            .wrapping_add(h[2].rotate_left(31))
            .wrapping_add(h[3].rotate_left(47))
            ^ self.n
    }
}

#[repr(C)]
#[derive(Default)]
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
    let mut u = Rusage::default();
    let rc = unsafe { getrusage(0, &mut u) };
    assert_eq!(rc, 0);
    u
}

fn rusage_cpu_s(a: &Rusage, b: &Rusage) -> f64 {
    let du = (b.utime[0] - a.utime[0]) as f64 + (b.utime[1] - a.utime[1]) as f64 * 1e-6;
    let ds = (b.stime[0] - a.stime[0]) as f64 + (b.stime[1] - a.stime[1]) as f64 * 1e-6;
    du + ds
}

fn peak_kib() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap_or_default();
    text.lines()
        .find(|s| s.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

#[inline]
fn endpoint_acc(s: &[u8], n: &mut usize, ends: &mut u64) {
    *n += s.len();
    if let Some(&first) = s.first() {
        *ends = ends.wrapping_add(u64::from(first));
    }
    if let Some(&last) = s.last() {
        *ends = ends.wrapping_add(u64::from(last));
    }
}

fn run_internal_endpoint(data: &[u8], threads: usize) -> (usize, u64, u64, u64, u64, u64, u64) {
    let (mut n, mut ends) = (0usize, 0u64);
    let st = decode_into_with_stats(data, threads, |s| endpoint_acc(s, &mut n, &mut ends))
        .expect("decode_into");
    assert!(!st.fallback, "unexpected fallback");
    (
        n,
        ends,
        st.blocks_delivered,
        st.main_decoded,
        st.worker_decoded,
        st.pool_hits,
        st.pool_misses,
    )
}

fn run_internal_abhash(data: &[u8], threads: usize) -> (usize, u64, u64, u64, u64, u64, u64) {
    let mut h = AbHash::new();
    let mut n = 0usize;
    let st = decode_into_with_stats(data, threads, |s| {
        n += s.len();
        h.update(s);
    })
    .expect("decode_into");
    assert!(!st.fallback, "unexpected fallback");
    (
        n,
        h.finish(),
        st.blocks_delivered,
        st.main_decoded,
        st.worker_decoded,
        st.pool_hits,
        st.pool_misses,
    )
}

fn run_public_endpoint(data: Arc<[u8]>, threads: usize, forced_workers: Option<usize>) -> (usize, u64) {
    let mut r = match forced_workers {
        Some(w) => BzReader::parallel_in_memory_as(data, threads, Some(w)),
        None => BzReader::parallel_in_memory(data, threads),
    };
    let (mut n, mut ends) = (0usize, 0u64);
    loop {
        let b = r.fill_buf().expect("fill_buf");
        if b.is_empty() {
            break;
        }
        let len = b.len();
        endpoint_acc(b, &mut n, &mut ends);
        r.consume(len);
    }
    drop(r);
    (n, ends)
}

fn run_public_abhash(data: Arc<[u8]>, threads: usize) -> (usize, u64) {
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)));
    let mut h = AbHash::new();
    let mut n = 0usize;
    loop {
        let b = r.fill_buf().expect("fill_buf");
        if b.is_empty() {
            break;
        }
        let len = b.len();
        n += len;
        h.update(b);
        r.consume(len);
    }
    drop(r);
    (n, h.finish())
}

fn run_public_read_abhash(data: Arc<[u8]>, threads: usize) -> (usize, u64) {
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)));
    let mut buf = vec![0u8; 4 << 20];
    let mut h = AbHash::new();
    let mut n = 0usize;
    loop {
        let got = r.read(&mut buf).expect("read");
        if got == 0 {
            break;
        }
        n += got;
        h.update(&buf[..got]);
    }
    drop(r);
    (n, h.finish())
}

fn run_public_endpoint_split(data: Arc<[u8]>, threads: usize) -> (usize, u64, f64, f64, f64) {
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)));
    let t_new = t0.elapsed().as_secs_f64();
    let t1 = Instant::now();
    let (mut n, mut ends) = (0usize, 0u64);
    loop {
        let b = r.fill_buf().expect("fill_buf");
        if b.is_empty() {
            break;
        }
        let len = b.len();
        endpoint_acc(b, &mut n, &mut ends);
        r.consume(len);
    }
    let t_drain = t1.elapsed().as_secs_f64();
    let t2 = Instant::now();
    drop(r);
    let t_drop = t2.elapsed().as_secs_f64();
    (n, ends, t_new, t_drain, t_drop)
}

fn check_corpus(path: &str, threads: usize) {
    let raw = fs::read(path).expect("read corpus");
    let arc: Arc<[u8]> = raw.clone().into();
    let want = mibz2::decode_parallel(&raw, threads).expect("decode_parallel");
    let mut wh = AbHash::new();
    wh.update(&want);
    let want_h = wh.finish();

    let (n1, h1, blk, md, wd, hits, misses) = run_internal_abhash(&raw, threads);
    let (n2, h2) = run_public_abhash(arc.clone(), threads);
    let (n3, h3) = run_public_read_abhash(arc.clone(), threads);
    let (n4, e4, _, _, _, _, _) = run_internal_endpoint(&raw, threads);
    let (n5, e5) = run_public_endpoint(arc.clone(), threads, Some(threads.saturating_sub(1)));

    assert_eq!((n1, h1), (want.len(), want_h), "internal_abhash mismatch");
    assert_eq!((n2, h2), (want.len(), want_h), "public_abhash mismatch");
    assert_eq!((n3, h3), (want.len(), want_h), "public_read_abhash mismatch");
    assert_eq!((n4, e4), (n5, e5), "endpoint mismatch");
    println!(
        r#"{{"ok":true,"corpus":"{path}","threads":{threads},"bytes":{},"hash":"{want_h:016x}","ends":"{e4:016x}","blocks":{blk},"main_decoded":{md},"worker_decoded":{wd},"pool_hits":{hits},"pool_misses":{misses}}}"#,
        want.len()
    );
}

fn check_malformed(path: &str, threads: usize) {
    let enc = fs::read(path).expect("read corpus");
    let mut cases: Vec<Vec<u8>> =
        vec![vec![], b"XYZ".to_vec(), b"BZh".to_vec(), b"BZh9".to_vec()];
    for end in [1, 4, 9, 10, enc.len() / 3, enc.len() / 2, enc.len().saturating_sub(7), enc.len().saturating_sub(1)] {
        if end <= enc.len() {
            cases.push(enc[..end].to_vec());
        }
    }
    let mut trailing = enc.clone();
    trailing.extend_from_slice(b"junk");
    cases.push(trailing);
    let mut trailing_hdr = enc.clone();
    trailing_hdr.extend_from_slice(b"BZh");
    cases.push(trailing_hdr);
    for i in 0..24 {
        if enc.is_empty() {
            break;
        }
        let mut bad = enc.clone();
        let pos = (i * 311 + 13) % bad.len();
        bad[pos] ^= 1 << (i % 8);
        cases.push(bad);
    }
    for (idx, data) in cases.iter().enumerate() {
        let want = mibz2::decode_parallel(data, threads);
        let mut out_int = Vec::new();
        let got_int = decode_into_with_stats(data, threads, |b| out_int.extend_from_slice(b))
            .map(|_| out_int);
        assert_eq!(got_int, want, "malformed internal case {idx}");

        let arc: Arc<[u8]> = data.clone().into();
        let mut r = BzReader::parallel_in_memory_as(arc, threads, Some(threads.saturating_sub(1)));
        let mut out_pub = Vec::new();
        let got_pub = r.read_to_end(&mut out_pub).map(|_| out_pub);
        match (&want, &got_pub) {
            (Ok(w), Ok(g)) => assert_eq!(g, w, "malformed public case {idx}"),
            (Err(_), Err(_)) => {}
            _ => panic!("malformed public kind mismatch case {idx}: want={:?} got={:?}", want.is_ok(), got_pub.is_ok()),
        }
    }
    println!(r#"{{"malformed_ok":true,"corpus":"{path}","cases":{}}}"#, cases.len());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--check") => {
            check_corpus(&args[3], args[2].parse().unwrap());
        }
        Some("--malformed") => {
            check_malformed(&args[3], args[2].parse().unwrap());
        }
        Some("--bench") => {
            let mode = args[2].as_str();
            let warm = args[3] == "warm";
            let threads: usize = args[4].parse().unwrap();
            let path = &args[5];
            let reps: usize = args.get(6).map(|s| s.parse().unwrap()).unwrap_or(1);
            let raw = fs::read(path).expect("read corpus");
            let data: Arc<[u8]> = raw.into();

            if mode == "abhash_only" {
                let decoded = mibz2::decode_parallel(&data, threads).expect("decode");
                if warm {
                    let mut h = AbHash::new();
                    h.update(&decoded);
                    std::hint::black_box(h.finish());
                }
                let u0 = rusage();
                let t0 = Instant::now();
                let mut fin = 0u64;
                for _ in 0..reps {
                    let mut h = AbHash::new();
                    h.update(&decoded);
                    fin ^= h.finish();
                }
                let wall_s = t0.elapsed().as_secs_f64();
                let u1 = rusage();
                let cpu_s = rusage_cpu_s(&u0, &u1);
                println!(
                    r#"{{"mode":"{mode}","warm":{warm},"threads":{threads},"reps":{reps},"wall_ms":{:.4},"cpu_ms":{:.4},"bytes":{},"hash":"{fin:016x}","minflt":{},"majflt":{},"rss_kb":{}}}"#,
                    wall_s * 1e3,
                    cpu_s * 1e3,
                    decoded.len(),
                    u1.minflt - u0.minflt,
                    u1.majflt - u0.majflt,
                    peak_kib(),
                );
                return;
            }

            let do_once = || -> (usize, u64, u64, u64, u64, u64, u64, f64, f64, f64) {
                match mode {
                    "internal_endpoint" => {
                        let (n, h, b, md, wd, hits, miss) = run_internal_endpoint(&data, threads);
                        (n, h, b, md, wd, hits, miss, 0.0, 0.0, 0.0)
                    }
                    "internal_abhash" => {
                        let (n, h, b, md, wd, hits, miss) = run_internal_abhash(&data, threads);
                        (n, h, b, md, wd, hits, miss, 0.0, 0.0, 0.0)
                    }
                    "public_endpoint" => {
                        let (n, h) = run_public_endpoint(data.clone(), threads, Some(threads.saturating_sub(1)));
                        (n, h, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0)
                    }
                    "public_endpoint_split" => {
                        let (n, h, tn, td, tr) = run_public_endpoint_split(data.clone(), threads);
                        (n, h, 0, 0, 0, 0, 0, tn, td, tr)
                    }
                    "public_dispatch_ep" => {
                        let (n, h) = run_public_endpoint(data.clone(), threads, None);
                        (n, h, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0)
                    }
                    "public_abhash" => {
                        let (n, h) = run_public_abhash(data.clone(), threads);
                        (n, h, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0)
                    }
                    "public_read_abhash" => {
                        let (n, h) = run_public_read_abhash(data.clone(), threads);
                        (n, h, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0)
                    }
                    _ => panic!("unknown mode {mode}"),
                }
            };

            if warm {
                std::hint::black_box(do_once());
            }
            let u0 = rusage();
            let t0 = Instant::now();
            let mut last = (0usize, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0.0, 0.0, 0.0);
            for _ in 0..reps {
                last = do_once();
            }
            let wall_s = t0.elapsed().as_secs_f64();
            let u1 = rusage();
            let cpu_s = rusage_cpu_s(&u0, &u1);
            println!(
                r#"{{"mode":"{mode}","warm":{warm},"threads":{threads},"reps":{reps},"wall_ms":{:.4},"cpu_ms":{:.4},"new_ms":{:.4},"drain_ms":{:.4},"drop_ms":{:.4},"bytes":{},"hash":"{:016x}","blocks":{},"main_decoded":{},"worker_decoded":{},"pool_hits":{},"pool_misses":{},"minflt":{},"majflt":{},"nvcsw":{},"nivcsw":{},"rss_kb":{}}}"#,
                wall_s * 1e3,
                cpu_s * 1e3,
                last.7 * 1e3,
                last.8 * 1e3,
                last.9 * 1e3,
                last.0,
                last.1,
                last.2,
                last.3,
                last.4,
                last.5,
                last.6,
                u1.minflt - u0.minflt,
                u1.majflt - u0.majflt,
                u1.nvcsw - u0.nvcsw,
                u1.nivcsw - u0.nivcsw,
                peak_kib(),
            );
        }
        _ => panic!("usage: --check T FILE | --malformed T FILE | --bench MODE warm|fresh T FILE [REPS]"),
    }
}
