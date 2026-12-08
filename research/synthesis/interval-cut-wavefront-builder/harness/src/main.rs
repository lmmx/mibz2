//! Prices a residual builder for the census-chosen interval cut against Open's own
//! construction, per block, in the same worker thread. See ../README.md for the frozen
//! registration. Research only.
#![forbid(unsafe_code)]

mod fast;
mod reference;
mod wave;
mod wave2;
mod bench;

use mibz2::ideal::{construction, Mode};
use mibz2::BzReader;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static BUILD_NS: AtomicU64 = AtomicU64::new(0);
static BUILT: AtomicU64 = AtomicU64::new(0);
static MISMATCH: AtomicU64 = AtomicU64::new(0);

fn ns(t: Instant) -> u64 {
    t.elapsed().as_nanos().min(u64::MAX as u128) as u64
}

fn timed_reference(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let t = Instant::now();
    let s = reference::residual(records, n, p);
    BUILD_NS.fetch_add(ns(t), Ordering::Relaxed);
    BUILT.fetch_add(u64::from(s.is_some()), Ordering::Relaxed);
    s
}

fn timed_fast(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let t = Instant::now();
    let s = fast::residual(records, n, p);
    BUILD_NS.fetch_add(ns(t), Ordering::Relaxed);
    BUILT.fetch_add(u64::from(s.is_some()), Ordering::Relaxed);
    s
}

fn timed_wave(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let t = Instant::now();
    let s = wave::residual(records, n, p);
    BUILD_NS.fetch_add(ns(t), Ordering::Relaxed);
    BUILT.fetch_add(u64::from(s.is_some()), Ordering::Relaxed);
    s
}

/// Diagnostic: level 1 and spellings only; counts every call as built and returns None.
fn timed_wave_l1(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let t = Instant::now();
    let s = wave::residual(records, n, p);
    BUILD_NS.fetch_add(ns(t), Ordering::Relaxed);
    BUILT.fetch_add(1, Ordering::Relaxed);
    s
}

fn timed_wave2(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let t = Instant::now();
    let s = wave2::residual(records, n, p);
    BUILD_NS.fetch_add(ns(t), Ordering::Relaxed);
    BUILT.fetch_add(u64::from(s.is_some()), Ordering::Relaxed);
    s
}

/// Runs the reference and W2, counts any difference.
fn verify_wave2(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let r = reference::residual(records, n, p);
    let f = wave2::residual(records, n, p);
    BUILT.fetch_add(1, Ordering::Relaxed);
    if !same(&r, &f) {
        MISMATCH.fetch_add(1, Ordering::Relaxed);
    }
    r
}

static DUMP: std::sync::Mutex<Vec<(Vec<u16>, u32, u32)>> = std::sync::Mutex::new(Vec::new());

fn dump(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    DUMP.lock().unwrap().push((records.to_vec(), n, p));
    None
}

/// Runs the reference and the wavefront builder, counts any difference.
fn verify_wave(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let r = reference::residual(records, n, p);
    let f = wave::residual(records, n, p);
    BUILT.fetch_add(1, Ordering::Relaxed);
    if !same(&r, &f) {
        MISMATCH.fetch_add(1, Ordering::Relaxed);
    }
    r
}

fn none(_: &[u16], _: u32, _: u32) -> Option<construction::Substitute> {
    None
}

/// Runs both builders, counts any difference, and returns the reference's table.
fn verify(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let r = reference::residual(records, n, p);
    let f = fast::residual(records, n, p);
    BUILT.fetch_add(1, Ordering::Relaxed);
    if !same(&r, &f) {
        MISMATCH.fetch_add(1, Ordering::Relaxed);
    }
    r
}

fn same(a: &Option<construction::Substitute>, b: &Option<construction::Substitute>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.m == b.m
                && a.mark == b.mark
                && a.bits == b.bits
                && a.edges == b.edges
                && a.spelling == b.spelling
                && a.inline16 == b.inline16
                && a.lens == b.lens
        }
        _ => false,
    }
}

fn diff(a: &Option<construction::Substitute>, b: &Option<construction::Substitute>) -> String {
    match (a, b) {
        (Some(a), Some(b)) => format!(
            "m {}/{} mark {}/{} bits {}/{} edges {} spelling {} inline16 {} ({}/{}) lens {}",
            a.m, b.m, a.mark, b.mark, a.bits, b.bits,
            a.edges == b.edges, a.spelling == b.spelling, a.inline16 == b.inline16,
            a.inline16.len(), b.inline16.len(), a.lens == b.lens
        ),
        (x, y) => format!("some {} / {}", x.is_some(), y.is_some()),
    }
}

fn decode(data: &'static [u8], threads: usize, sink: &mut impl Write) -> io::Result<u64> {
    let mut reader = BzReader::parallel(data, threads);
    let mut bytes = 0;
    let mut buf = vec![0; 256 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => {
                sink.write_all(&buf[..k])?;
                bytes += k as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(bytes)
}

fn hashed(data: &'static [u8], threads: usize) -> io::Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let r = decode(data, threads, &mut child.stdin.take().unwrap());
    let out = child.wait_with_output()?;
    r?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() >= 2 && a[1] == "bench" {
        return bench::run(&a[2..]);
    }
    if a.len() != 6 {
        eprintln!("usage: interval-cut-residual-builder ARM CORPUS THREADS REPS EXPECTED_SHA256");
        std::process::exit(2);
    }
    let (arm, threads, reps, expected) = (
        a[1].as_str(),
        a[3].parse::<usize>()?,
        a[4].parse::<usize>()?,
        a[5].clone(),
    );
    let data: &'static [u8] = std::fs::read(&a[2])?.leak();
    let f: construction::SubstituteFn = match arm {
        "reference" => timed_reference,
        "fast" => timed_fast,
        "none" => none,
        "verify" => verify,
        "wave" => timed_wave,
        "wave-l1" => {
            wave::L1_ONLY.store(true, Ordering::SeqCst);
            timed_wave_l1
        }
        "verify-wave" => verify_wave,
        "wave2" => timed_wave2,
        "verify-wave2" => verify_wave2,
        "dump" => dump,
        _ => return Err("unknown arm".into()),
    };
    construction::set_substitute(Some(f));
    for rep in 0..reps {
        construction::clear_store();
        construction::set_mode(Mode::Record);
        let _ = construction::take_substituted();
        let _ = construction::take_phase_stats();
        BUILD_NS.store(0, Ordering::SeqCst);
        BUILT.store(0, Ordering::SeqCst);
        MISMATCH.store(0, Ordering::SeqCst);
        let t = Instant::now();
        let h = hashed(data, threads)?;
        let wall = ns(t);
        assert_eq!(h, expected, "record output differs from reference");
        let s = construction::take_phase_stats();
        let substituted = construction::take_substituted();
        let (b, built) = (
            BUILD_NS.load(Ordering::SeqCst),
            BUILT.load(Ordering::SeqCst),
        );
        println!(
            "{{\"arm\":\"{arm}\",\"rep\":{rep},\"threads\":{threads},\"wall_ns\":{wall},\"construct_admitted\":{},\"construct_admitted_ns\":{},\"build_ns\":{b},\"built\":{built},\"substituted\":{substituted},\"mismatch\":{},\"c0_per_block_ns\":{},\"build_per_block_ns\":{}}}",
            s.construct_admitted,
            s.construct_admitted_ns,
            MISMATCH.load(Ordering::SeqCst),
            s.construct_admitted_ns / s.construct_admitted.max(1),
            b / built.max(1),
        );
    }
    if let Ok(path) = std::env::var("DUMP_TO") {
        let mut v = DUMP.lock().unwrap();
        v.sort_by_key(|(r, n, p)| (*n, *p, r.len()));
        v.dedup();
        bench::write(&path, &v)?;
        eprintln!("dumped {} blocks to {path}", v.len());
    }
    if std::env::var_os("BUILDER_STATS").is_some() {
        let v: Vec<u64> = fast::STATS
            .iter()
            .map(|a| a.load(Ordering::SeqCst))
            .collect();
        eprintln!("blocks {} runs {} l1_visits {} groups {} d_segments {} l2_strip_visits {} k {} kept {}", v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]);
    }
    Ok(())
}
