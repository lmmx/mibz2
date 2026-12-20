//! Compare the two-order and direct retained-rank constructors on the split
//! par_fused worker across the breadth corpora and thread counts.
//! Whole-file CRCs are verified in every decode, including the timed pass.
use mibz2::pooled::par_fused::decode_into_with_stats;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

struct CorpusSpec {
    name: &'static str,
    comp_len: usize,
    reps: usize,
    out_len: usize,
    blocks: u64,
    // Independent DefaultHasher digest of uncompressed output (Rust 1.99.1).
    expected_hash: u64,
    expected_ends: u64,
}

const CORPORA: &[CorpusSpec] = &[
    CorpusSpec {
        name: "wikidata.bz2",
        comp_len: 11_854_933,
        reps: 4,
        out_len: 838_800_784,
        blocks: 1_724,
        expected_hash: 0x8ce2_b0ad_f311_7fb8,
        expected_ends: 0x0000_0000_0004_2fc4,
    },
    CorpusSpec {
        name: "text.bz2",
        comp_len: 1_191_795,
        reps: 8,
        out_len: 63_501_400,
        blocks: 64,
        expected_hash: 0x303d_db95_8458_827e,
        expected_ends: 0x0000_0000_0000_2578,
    },
    CorpusSpec {
        name: "runs.bz2",
        comp_len: 9_955,
        reps: 8,
        out_len: 20_003_552,
        blocks: 8,
        expected_hash: 0x43db_5857_0b9e_4c4b,
        expected_ends: 0x0000_0000_0000_0798,
    },
    CorpusSpec {
        name: "pattern.bz2",
        comp_len: 314,
        reps: 8,
        out_len: 39_200_000,
        blocks: 48,
        expected_hash: 0x889a_c9c7_441e_2e4d,
        expected_ends: 0x0000_0000_0000_1338,
    },
    CorpusSpec {
        name: "records.bz2",
        comp_len: 2_397_517,
        reps: 4,
        out_len: 9_600_000,
        blocks: 12,
        expected_hash: 0xd9d1_c9f2_45de_0402,
        expected_ends: 0x0000_0000_0000_0f88,
    },
    CorpusSpec {
        name: "random.bz2",
        comp_len: 1_774_781,
        reps: 4,
        out_len: 8_000_000,
        blocks: 12,
        expected_hash: 0x0abf_880d_752e_9281,
        expected_ends: 0x0000_0000_0000_0d9c,
    },
];

fn spec_for(path: &str) -> &'static CorpusSpec {
    let base = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| panic!("invalid corpus path: {path}"));
    CORPORA
        .iter()
        .find(|c| c.name == base)
        .unwrap_or_else(|| panic!("unregistered corpus: {base}"))
}

fn decode<const VERIFY: bool>(data: &[u8], threads: usize, spec: &CorpusSpec) -> (usize, u64) {
    let (mut n, mut ends) = (0usize, 0u64);
    let mut out = DefaultHasher::new();
    let stats = decode_into_with_stats(data, threads, |s| {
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
    assert_eq!(n, spec.out_len);
    assert_eq!(stats.blocks_delivered, spec.blocks);
    assert!(!stats.fallback);
    if VERIFY {
        assert_eq!(out.finish(), spec.expected_hash);
        assert_eq!(ends, spec.expected_ends);
    }
    (n, ends)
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

/// Process user + system CPU seconds across all threads at microsecond resolution
/// (matching examples/ab.rs), avoiding 10 ms CLK_TCK zero quantization on fast corpora.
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
    assert!(line.ends_with(" kB"));
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4);
    let threads: usize = args[1].parse().unwrap();
    assert!(
        matches!(threads, 1 | 6 | 8 | 10),
        "unexpected threads: {threads}"
    );
    let spec = spec_for(&args[2]);
    let hz: u64 = args[3].parse().unwrap();
    assert!(hz > 0);
    let stream = fs::read(&args[2]).unwrap();
    assert_eq!(stream.len(), spec.comp_len);
    let data: Arc<[u8]> = stream.repeat(spec.reps).into();
    drop(stream);

    let warm = decode::<false>(&data, threads, spec);
    let c0 = cpu_seconds();
    let t0 = Instant::now();
    let (n, ends) = decode::<false>(&data, threads, spec);
    let wall = t0.elapsed().as_secs_f64();
    let cpu = (cpu_seconds() - c0).max(1e-6);
    let rss = peak_kib();
    assert_eq!(warm, (n, ends));

    // Untimed full-byte digest on the same input and path against independent reference.
    assert_eq!(decode::<true>(&data, threads, spec), (n, ends));
    let expected = spec.expected_hash;
    println!(
        r#"{{"wall":{wall:.9},"cpu":{cpu:.6},"rss_kb":{rss},"out":{n},"hash":"{expected:016x}-{ends:016x}"}}"#
    );
}
