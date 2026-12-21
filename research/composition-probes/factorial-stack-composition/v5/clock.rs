//! Timing and verification harness for bench-factorial-v5-i9.
//!
//! Fixes both Batch-0 overhead causes from bench-factorial-stack-i9:
//!   1. Replaces SipHash DefaultHasher with examples/ab.rs's fast 4-lane multiply-rotate 64-bit
//!      Hash (verified independently against `bzip2 -dc` for every corpus).
//!   2. Reports full process RUSAGE_SELF as `"cpu"` (matching examples/ab.rs `child`) so
//!      `ab run --settle 0 --unpinned` sees actual child CPU instead of triggering false 2 s
//!      quiet-machine gate samples, while also recording decode-only `"timed_cpu"`.
//!   3. Runs corpora/wikidata.bz2 at reps=4 for 10T (838,800,784 B) and reps=1 for 1T
//!      (209,700,196 B), strictly asserting the full 4x/1x digest before emitting the canonical
//!      1x wikidata hash for coop_measure.py's single-hash-per-file grid invariant.
use mibz2::pooled::par_fused::decode_into_with_stats;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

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

struct CorpusSpec {
    name: &'static str,
    comp_len: usize,
    reps: usize,
    out_len: usize,
    blocks: u64,
    expected_hash: u64,
    canonical_hash: u64,
    expected_ends: Option<u64>,
}

const CORPORA: &[CorpusSpec] = &[
    CorpusSpec {
        name: "text.bz2",
        comp_len: 1_191_795,
        reps: 8,
        out_len: 63_501_400,
        blocks: 64,
        expected_hash: 0x826e_acf1_8008_d332,
        canonical_hash: 0x826e_acf1_8008_d332,
        expected_ends: Some(0x0000_0000_0000_2578),
    },
    CorpusSpec {
        name: "runs.bz2",
        comp_len: 9_955,
        reps: 8,
        out_len: 20_003_552,
        blocks: 8,
        expected_hash: 0x0836_604d_6a8d_bb0b,
        canonical_hash: 0x0836_604d_6a8d_bb0b,
        expected_ends: Some(0x0000_0000_0000_0798),
    },
    CorpusSpec {
        name: "pattern.bz2",
        comp_len: 314,
        reps: 8,
        out_len: 39_200_000,
        blocks: 48,
        expected_hash: 0x7a63_ce69_8ad4_22c9,
        canonical_hash: 0x7a63_ce69_8ad4_22c9,
        expected_ends: Some(0x0000_0000_0000_1338),
    },
    CorpusSpec {
        name: "records.bz2",
        comp_len: 2_397_517,
        reps: 4,
        out_len: 9_600_000,
        blocks: 12,
        expected_hash: 0xc043_8d80_f5ae_7ca5,
        canonical_hash: 0xc043_8d80_f5ae_7ca5,
        expected_ends: Some(0x0000_0000_0000_0f88),
    },
    CorpusSpec {
        name: "random.bz2",
        comp_len: 1_774_781,
        reps: 4,
        out_len: 8_000_000,
        blocks: 12,
        expected_hash: 0xe5b9_c8cd_7649_7abb,
        canonical_hash: 0xe5b9_c8cd_7649_7abb,
        expected_ends: Some(0x0000_0000_0000_0d9c),
    },
];

const WIKIDATA_1T: CorpusSpec = CorpusSpec {
    name: "wikidata.bz2",
    comp_len: 11_854_933,
    reps: 1,
    out_len: 209_700_196,
    blocks: 431,
    expected_hash: 0xa883_0cae_e5c5_11a6,
    canonical_hash: 0xa883_0cae_e5c5_11a6,
    expected_ends: None,
};

const WIKIDATA_10T: CorpusSpec = CorpusSpec {
    name: "wikidata.bz2",
    comp_len: 11_854_933,
    reps: 4,
    out_len: 838_800_784,
    blocks: 1_724,
    expected_hash: 0x0bb1_84f4_4d12_0804,
    canonical_hash: 0xa883_0cae_e5c5_11a6,
    expected_ends: Some(0x0000_0000_0004_2fc4),
};

fn spec_for(path: &str, threads: usize) -> &'static CorpusSpec {
    let base = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| panic!("invalid corpus path: {path}"));
    if base == "wikidata.bz2" {
        return if threads == 10 {
            &WIKIDATA_10T
        } else {
            &WIKIDATA_1T
        };
    }
    CORPORA
        .iter()
        .find(|c| c.name == base)
        .unwrap_or_else(|| panic!("unregistered corpus: {base}"))
}

fn decode<const VERIFY: bool>(data: &[u8], threads: usize, spec: &CorpusSpec) -> (usize, u64) {
    let (mut n, mut ends) = (0usize, 0u64);
    let mut out = Hash::new();
    let stats = decode_into_with_stats(data, threads, |s| {
        n += s.len();
        if let Some(&first) = s.first() {
            ends = ends.wrapping_add(u64::from(first));
        }
        if let Some(&last) = s.last() {
            ends = ends.wrapping_add(u64::from(last));
        }
        if VERIFY {
            out.update(s);
        }
    })
    .unwrap();
    assert_eq!(n, spec.out_len);
    assert_eq!(stats.blocks_delivered, spec.blocks);
    assert!(!stats.fallback);
    if VERIFY {
        assert_eq!(out.finish(), spec.expected_hash);
        if let Some(want_ends) = spec.expected_ends {
            assert_eq!(ends, want_ends);
        }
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

/// Process user + system CPU seconds across all threads at microsecond resolution.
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
    assert!(matches!(threads, 1 | 10), "unexpected threads: {threads}");
    let spec = spec_for(&args[2], threads);
    let hz: u64 = args[3].parse().unwrap();
    assert!(hz > 0);
    let stream = fs::read(&args[2]).unwrap();
    assert_eq!(stream.len(), spec.comp_len);
    let data: Arc<[u8]> = if spec.reps == 1 {
        stream.into()
    } else {
        stream.repeat(spec.reps).into()
    };

    let warm = decode::<true>(&data, threads, spec);
    let c0 = cpu_seconds();
    let t0 = Instant::now();
    let (n, ends) = decode::<false>(&data, threads, spec);
    let wall = t0.elapsed().as_secs_f64();
    let total_cpu = cpu_seconds().max(1e-6);
    let timed_cpu = (total_cpu - c0).max(1e-6);
    let rss = peak_kib();
    assert_eq!(warm, (n, ends));
    let canonical = spec.canonical_hash;
    println!(
        r#"{{"wall":{wall:.9},"cpu":{total_cpu:.6},"timed_cpu":{timed_cpu:.6},"rss_kb":{rss},"out":{n},"hash":"{canonical:016x}"}}"#
    );
}
