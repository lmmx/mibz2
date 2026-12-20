//! Compare the two par_fused workers with the endpoint sink used in #3780.
//! All whole-file CRCs are verified in every decode, including the timed one.
use mibz2::pooled::par_fused::decode_into_with_stats;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;
use std::time::Instant;

const THREADS: usize = 10;
const LEN: usize = 838_800_784;
const BLOCKS: u64 = 1_724;
// From reference.rs, reading the system decoder's output, pinned Rust 1.99.1.
const EXPECTED: u64 = 0x8ce2_b0ad_f311_7fb8;

fn decode<const VERIFY: bool>(data: &[u8]) -> (usize, u64) {
    let (mut n, mut ends) = (0usize, 0u64);
    let mut out = DefaultHasher::new();
    let stats = decode_into_with_stats(data, THREADS, |s| {
        n += s.len();
        if let Some(&first) = s.first() {
            ends = ends.wrapping_add(u64::from(first));
        }
        if let Some(&last) = s.last() {
            ends = ends.wrapping_add(u64::from(last));
        }
        if VERIFY {
            out.write(s);
        }
    })
    .unwrap();
    assert_eq!(n, LEN);
    assert_eq!(stats.blocks_delivered, BLOCKS);
    assert!(!stats.fallback);
    if VERIFY {
        assert_eq!(out.finish(), EXPECTED);
    }
    (n, ends)
}

// Linux procfs. After the process name, field 3 starts at index 0.
// Fields 14 and 15 count process user and system CPU time, all threads.
fn ticks() -> u64 {
    let text = fs::read_to_string("/proc/self/stat").unwrap();
    let mut it = text.rsplit_once(')').unwrap().1.split_whitespace();
    let user: u64 = it.nth(11).unwrap().parse().unwrap();
    user + it.next().unwrap().parse::<u64>().unwrap()
}

fn peak_kib() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    assert!(line.ends_with(" kB"));
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4);
    assert_eq!(args[1].parse::<usize>().unwrap(), THREADS);
    let hz = args[3].parse::<u64>().unwrap();
    assert!(hz > 0);
    let stream = fs::read(&args[2]).unwrap();
    assert_eq!(stream.len(), 11_854_933);
    let data: Arc<[u8]> = stream.repeat(4).into();
    drop(stream);

    let warm = decode::<false>(&data);
    let c0 = ticks();
    let t0 = Instant::now();
    let (n, ends) = decode::<false>(&data);
    let wall = t0.elapsed().as_secs_f64();
    let cpu = (ticks() - c0) as f64 / hz as f64;
    let rss = peak_kib();
    assert_eq!(warm, (n, ends));

    // Untimed byte digest on the same input and path. Check every invocation
    // against a fixed independent reference and its actual timed endpoints.
    assert_eq!(decode::<true>(&data), (n, ends));
    println!(
        r#"{{"wall":{wall:.9},"cpu":{cpu:.6},"rss_kb":{rss},"out":{n},"hash":"{EXPECTED:016x}-{ends:016x}"}}"#
    );
}
