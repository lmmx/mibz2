//! Review probes for the single-generation pool (independent of the branch's own tests)
use mibz2::BzReader;
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;

fn bz(raw: &[u8], level: &str) -> Vec<u8> {
    let mut c = std::process::Command::new("bzip2").args(["-c", level])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    let raw = raw.to_vec();
    let t = std::thread::spawn(move || i.write_all(&raw).unwrap());
    let o = c.wait_with_output().unwrap().stdout;
    t.join().unwrap();
    o
}
fn text(n: usize) -> Vec<u8> {
    let (mut o, mut i) = (Vec::new(), 0u32);
    while o.len() < n {
        o.extend_from_slice(format!("{{\"id\":\"Q{}\",\"v\":{},\"s\":\"alpha beta {}\"}}\n", i, i.wrapping_mul(2654435761) % 977, i % 37).as_bytes());
        i += 1;
    }
    o
}
fn threads() -> usize { std::fs::read_dir("/proc/self/task").unwrap().count() }

/// An input whose `as_ref` panics on exactly its `at`-th call (and after, if `sticky`)
#[derive(Clone)]
struct Bad { d: Arc<Vec<u8>>, n: Arc<AtomicUsize>, at: usize, sticky: bool }
impl AsRef<[u8]> for Bad {
    fn as_ref(&self) -> &[u8] {
        let n = self.n.fetch_add(1, SeqCst);
        if n == self.at || (self.sticky && n > self.at) { panic!("input panics at call {n}"); }
        &self.d
    }
}

#[test]
fn panicking_as_ref_never_hangs_or_leaks() {
    std::panic::set_hook(Box::new(|_| {}));
    let d = Arc::new(bz(&text(900_000), "-1"));
    let mut hung = vec![];
    for sticky in [false, true] {
        for at in 0..40 {
            let (tx, rx) = std::sync::mpsc::channel();
            let b = Bad { d: d.clone(), n: Arc::default(), at, sticky };
            std::thread::spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut r = BzReader::parallel_in_memory_as(b, 4, Some(3));
                    let mut o = Vec::new();
                    r.read_to_end(&mut o).map(|_| o.len())
                }));
                let _ = tx.send(r.is_ok());
            });
            if rx.recv_timeout(Duration::from_secs(3)).is_err() { hung.push((at, sticky)); }
        }
    }
    std::thread::sleep(Duration::from_millis(500));
    println!("hung at calls: {hung:?}; threads left: {}", threads());
    assert!(hung.is_empty(), "{hung:?}");
    assert!(threads() <= 3, "threads left {}", threads());
}

#[test]
fn early_drop_leaves_no_thread() {
    let d = bz(&text(3_000_000), "-1");
    let before = threads();
    for i in 0..200 {
        let mut r = BzReader::parallel_in_memory_as(d.clone(), 4, Some(1 + i % 7));
        for _ in 0..i % 5 { let n = r.fill_buf().unwrap().len(); r.consume(n); }
        drop(r);
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(threads() <= before + 2, "{} -> {}", before, threads());
}

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap();
    s.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() * 4096.0 / 1e6
}

/// Resident memory while one reader runs through ever more of the same file
#[test]
fn resident_memory_does_not_grow_with_the_file() {
    let f = std::env::var("GROW").unwrap_or_default();
    let one = if f.is_empty() { bz(&text(4_000_000), "-9") } else { std::fs::read(&f).unwrap() };
    let reps: usize = std::env::var("REPS").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let d: Arc<[u8]> = one.repeat(reps).into();
    drop(one);
    let base = rss_mb();
    let mut r = BzReader::parallel_in_memory_as(d, 4, Some(3));
    let (mut k, mut at) = (0usize, vec![]);
    loop {
        let n = r.fill_buf().unwrap().len();
        if n == 0 { break; }
        r.consume(n);
        k += 1;
        if k.is_power_of_two() || k % 200 == 0 { at.push((k, (rss_mb() - base).round())); }
    }
    println!("GROW {f}: blocks {k}; rss over start at block: {at:?}");
}
