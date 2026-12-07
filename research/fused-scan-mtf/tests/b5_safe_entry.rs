//! B5 safe-entry regression for `V1RunsSink` / `V2MaximalSink` (claim fused-scan-chunk-safe-entry,
//! incident 2026-12-06T224500Z-b5f53a).
//!
//! `ChunkSink::flush_chunk` is a safe method taking `&[u8; CHUNK_LEN]` (byte alignment only), any
//! `len` and any `patches`. Every such call must be memory-safe, and must agree with the scalar
//! kernel, which is the reference for every input. These tests use only safe code.

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V1RunsSink, V2MaximalSink};
use mibz2::ErrorKind;

const MAX_LEN: usize = 900_000;
const SAFE_LEN: usize = CHUNK_LEN - 64;

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

fn have_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Bytes of a plausible chunk: about a quarter run symbols (0/1), the rest MTF literals 2..=255.
fn fill(rng: &mut Rng, out: &mut [u8]) {
    for b in out.iter_mut() {
        let r = rng.next();
        *b = if r.is_multiple_of(4) {
            (r >> 8) as u8 & 1
        } else {
            2 + ((r >> 16) % 254) as u8
        };
    }
}

/// A buffer holding a `CHUNK_LEN` window at a chosen address offset modulo 64.
struct Placed {
    buf: Vec<u8>,
    start: usize,
}

impl Placed {
    fn new(bytes: &[u8; CHUNK_LEN], offset: usize) -> Self {
        let mut buf = vec![0u8; CHUNK_LEN + 128];
        let base = buf.as_ptr() as usize;
        let start = (64 - base % 64) % 64 + offset % 64;
        buf[start..start + CHUNK_LEN].copy_from_slice(bytes);
        Self { buf, start }
    }
    fn chunk(&self) -> &[u8; CHUNK_LEN] {
        let c: &[u8; CHUNK_LEN] = self.buf[self.start..self.start + CHUNK_LEN]
            .try_into()
            .unwrap();
        c
    }
}

/// The patches the scalar kernel actually honours: it walks `i in 0..len` and consumes
/// `patches[pi]` only when it equals `i`.
fn scalar_effective(patches: &[u16], len: usize) -> Vec<u16> {
    let mut pi = 0;
    let mut out = Vec::new();
    for i in 0..len {
        if pi < patches.len() && patches[pi] as usize == i {
            out.push(patches[pi]);
            pi += 1;
        }
    }
    out
}

type Chunk = ([u8; CHUNK_LEN], usize, Vec<u16>);

#[derive(Debug, PartialEq)]
struct V1Out {
    results: Vec<Result<(), ErrorKind>>,
    runs: Vec<u16>,
    ll: Vec<u8>,
    counts: Vec<u32>,
    total_rows: usize,
    route: BlockRoute,
}

fn run_v1(mode: RouteMode, scalar: bool, chunks: &[Chunk], offset: usize) -> V1Out {
    let mut s = V1RunsSink::new(mode);
    s.force_scalar = scalar;
    s.begin_block(&identity(), 256, MAX_LEN, MAX_LEN / 50);
    let mut results = Vec::new();
    for (k, (bytes, len, patches)) in chunks.iter().enumerate() {
        let placed = Placed::new(bytes, offset);
        let r = s.flush_chunk(placed.chunk(), *len, patches, k + 1 == chunks.len());
        let stop = r.is_err();
        results.push(r);
        if stop {
            break;
        }
    }
    V1Out {
        results,
        runs: s.runs.clone(),
        ll: s.ll.clone(),
        counts: s.counts.to_vec(),
        total_rows: s.total_rows,
        route: s.route,
    }
}

#[derive(Debug, PartialEq)]
struct V2Out {
    results: Vec<Result<(), ErrorKind>>,
    maximal: Vec<u32>,
    ll: Vec<u8>,
    counts: Vec<u32>,
    total_rows: usize,
    route: BlockRoute,
}

fn run_v2(mode: RouteMode, chunks: &[Chunk], offset: usize) -> V2Out {
    let mut s = V2MaximalSink::new(mode);
    s.begin_block(&identity(), 256, MAX_LEN, MAX_LEN / 50);
    let mut results = Vec::new();
    for (k, (bytes, len, patches)) in chunks.iter().enumerate() {
        let placed = Placed::new(bytes, offset);
        let r = s.flush_chunk(placed.chunk(), *len, patches, k + 1 == chunks.len());
        let stop = r.is_err();
        results.push(r);
        if stop {
            break;
        }
    }
    V2Out {
        results,
        maximal: s.maximal.clone(),
        ll: s.ll.clone(),
        counts: s.counts.to_vec(),
        total_rows: s.total_rows,
        route: s.route,
    }
}

fn gen_chunks(seed: u64, lens: &[usize], with_patches: bool) -> Vec<Chunk> {
    let mut rng = Rng(seed);
    lens.iter()
        .map(|&len| {
            let mut bytes = [0u8; CHUNK_LEN];
            fill(&mut rng, &mut bytes[..len.min(CHUNK_LEN)]);
            let mut patches = Vec::new();
            if with_patches {
                for (i, &b) in bytes.iter().enumerate().take(len) {
                    if b == 0 && rng.next().is_multiple_of(16) {
                        patches.push(i as u16);
                    }
                }
            }
            (bytes, len, patches)
        })
        .collect()
}

const MODES: [RouteMode; 2] = [RouteMode::ForceRuns, RouteMode::ForceColumn];

#[test]
fn avx2_is_available_for_these_tests() {
    // Without AVX2 every path below is the scalar kernel and the tests prove nothing new.
    if !have_avx2() {
        eprintln!(
            "warning: AVX2/BMI2 not detected; safe-entry tests exercise only the scalar path"
        );
    }
}

#[test]
fn v2_misaligned_chunk_is_safe_and_alignment_independent() {
    // The incident's reproducer: a byte-offset chunk reaching the aligned AVX2 prescan.
    for mode in MODES {
        let chunks = gen_chunks(0x5eed_0001, &[4064, 4000, 1234], true);
        let aligned = run_v2(mode, &chunks, 0);
        for offset in [1, 2, 7, 16, 31, 33, 63] {
            assert_eq!(
                run_v2(mode, &chunks, offset),
                aligned,
                "{mode:?} offset {offset}"
            );
        }
    }
}

#[test]
fn v1_misaligned_chunk_matches_scalar() {
    for mode in MODES {
        let chunks = gen_chunks(0x5eed_0002, &[4064, 4064, 777], true);
        let scalar = run_v1(mode, true, &chunks, 0);
        for offset in [0, 1, 5, 31, 32, 47] {
            assert_eq!(
                run_v1(mode, false, &chunks, offset),
                scalar,
                "{mode:?} offset {offset}"
            );
        }
    }
}

#[test]
fn v1_avx2_matches_scalar_on_valid_chunks() {
    for seed in 0..24u64 {
        for mode in MODES {
            let lens = [1 + (seed as usize * 173) % SAFE_LEN, 4064, 64, 1];
            let chunks = gen_chunks(0xabc0 + seed, &lens, seed % 2 == 0);
            assert_eq!(
                run_v1(mode, false, &chunks, 0),
                run_v1(mode, true, &chunks, 0),
                "seed {seed} {mode:?}"
            );
        }
    }
}

#[test]
fn v1_patch_at_or_past_len_matches_scalar() {
    // A patch in [len, 64 * ceil(len / 64)) was ORed into the AVX2 bitmaps after the `len` mask,
    // adding literals past `len` that the reserve does not cover.
    for mode in MODES {
        for (len, bad) in [(100usize, 100u16), (100, 127), (65, 120), (4000, 4031)] {
            let mut chunks = gen_chunks(0x5eed_0003 + len as u64, &[len, 300], false);
            chunks[0].2 = vec![3, bad];
            assert_eq!(
                run_v1(mode, false, &chunks, 0),
                run_v1(mode, true, &chunks, 0),
                "{mode:?} len {len} patch {bad}"
            );
        }
    }
}

#[test]
fn v2_patch_at_or_past_len_matches_scalar_semantics() {
    for mode in MODES {
        for (len, bad) in [(100usize, 100u16), (100, 127), (65, 120), (4000, 4031)] {
            let mut chunks = gen_chunks(0x5eed_0004 + len as u64, &[len, 300], false);
            let mut clean = chunks.clone();
            chunks[0].2 = vec![3, bad];
            clean[0].2 = scalar_effective(&chunks[0].2, len);
            assert_eq!(
                run_v2(mode, &chunks, 0),
                run_v2(mode, &clean, 0),
                "{mode:?} len {len}"
            );
        }
    }
}

#[test]
fn unsorted_or_duplicate_patches_match_scalar() {
    for mode in MODES {
        for patches in [
            vec![50u16, 10],
            vec![10, 10, 50],
            vec![10, 50, 50],
            vec![99, 0],
        ] {
            let mut chunks = gen_chunks(0x5eed_0005, &[100, 100], false);
            chunks[0].2 = patches.clone();
            assert_eq!(
                run_v1(mode, false, &chunks, 0),
                run_v1(mode, true, &chunks, 0),
                "V1 {mode:?} {patches:?}"
            );
            let mut clean = chunks.clone();
            clean[0].2 = scalar_effective(&patches, 100);
            assert_eq!(
                run_v2(mode, &chunks, 0),
                run_v2(mode, &clean, 0),
                "V2 {mode:?} {patches:?}"
            );
        }
    }
}

#[test]
fn len_above_safe_bound_matches_scalar() {
    // `len` in (CHUNK_LEN - 64, CHUNK_LEN]: the prescan's whole-word reads are not covered by
    // the documented 64-byte padding, so these must take the scalar kernel.
    for mode in MODES {
        for len in [SAFE_LEN + 1, CHUNK_LEN - 1, CHUNK_LEN] {
            let chunks = gen_chunks(0x5eed_0006 + len as u64, &[len, 10], true);
            assert_eq!(
                run_v1(mode, false, &chunks, 0),
                run_v1(mode, true, &chunks, 0),
                "{mode:?} len {len}"
            );
        }
    }
}

#[test]
fn len_past_chunk_panics_instead_of_reading_out_of_bounds() {
    // `len > CHUNK_LEN` cannot describe a valid chunk; the scalar reference panics on its slice
    // bound. The AVX2 prescan must not read past the array first (natively this test may pass
    // even when it does, since the over-read lands in the placement buffer; AddressSanitizer
    // or a mutation run is what distinguishes).
    for len in [CHUNK_LEN + 1, CHUNK_LEN + 64, 5000, 8192] {
        let chunks = gen_chunks(0x5eed_0007, &[CHUNK_LEN], false);
        let placed = Placed::new(&chunks[0].0, 0);
        let r = std::panic::catch_unwind(|| {
            let mut s = V2MaximalSink::new(RouteMode::ForceRuns);
            s.begin_block(&identity(), 256, MAX_LEN, MAX_LEN / 50);
            let _ = s.flush_chunk(placed.chunk(), len, &[], true);
        });
        assert!(r.is_err(), "len {len} was accepted");
        let r = std::panic::catch_unwind(|| {
            let mut s = V1RunsSink::new(RouteMode::ForceColumn);
            s.begin_block(&identity(), 256, MAX_LEN, MAX_LEN / 50);
            let _ = s.flush_chunk(placed.chunk(), len, &[], true);
        });
        assert!(r.is_err(), "len {len} was accepted");
    }
}
