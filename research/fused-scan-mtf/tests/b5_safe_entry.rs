//! B5 safe-entry regression for `V1RunsSink` / `V2MaximalSink` (fused-mtf-safe-entry,
//! incident 2026-12-06T224500Z-b5f53a).
//!
//! The safe `ChunkSink::flush_chunk` used to reach `prescan_u8_avx2`, which loaded the chunk with
//! aligned `_mm256_load_si256` although a `&[u8; CHUNK_LEN]` is only byte-aligned, and dispatched
//! to the AVX2 kernels without checking `len <= CHUNK_LEN - 64` or that every patch lies below
//! `len`. Each test below is all-safe code that crashed (SIGSEGV on the misaligned load) or let
//! the kernels follow a literal bit past `len` on the old code. Every case must now match the
//! scalar reference exactly, including its error.

use fused_scan_mtf::fused_huff::{AlignedChunk, ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{RouteMode, V1RunsSink, V2MaximalSink, AVX2_MAX_LEN};
use mibz2::ErrorKind;

const MAX_LEN: usize = 900_000;
const MODES: [RouteMode; 3] = [
    RouteMode::Adaptive,
    RouteMode::ForceRuns,
    RouteMode::ForceColumn,
];

/// A chunk at a 1-byte offset from a 64-byte boundary: valid as `&[u8; CHUNK_LEN]`, misaligned
/// for every aligned SIMD load.
#[repr(C, align(64))]
struct Offset {
    _pad: u8,
    chunk: [u8; CHUNK_LEN],
}

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

/// MTF symbols: mostly literals (2..=40), with short RUNA/RUNB runs (0/1) that never exceed the
/// 21-symbol run limit, so the stream decodes without error.
fn symbols(seed: u64) -> [u8; CHUNK_LEN] {
    let mut x = seed | 1;
    let mut out = [0u8; CHUNK_LEN];
    let mut run = 0;
    for b in out.iter_mut() {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let r = (x >> 33) as u32;
        *b = if run < 4 && r.is_multiple_of(5) {
            run += 1;
            (r >> 8) as u8 & 1
        } else {
            run = 0;
            2 + (r >> 8) as u8 % 39
        };
    }
    out
}

type V1Out = (Result<(), ErrorKind>, Vec<u16>, Vec<u8>, [u32; 256], usize);
type V2Out = (Result<(), ErrorKind>, Vec<u32>, Vec<u8>, [u32; 256], usize);

fn run_v1(
    chunk: &[u8; CHUNK_LEN],
    len: usize,
    patches: &[u16],
    mode: RouteMode,
    scalar: bool,
) -> V1Out {
    let mut s = V1RunsSink::new(mode);
    s.force_scalar = scalar;
    s.begin_block(&identity(), 256, MAX_LEN, 100);
    let r = s.flush_chunk(chunk, len, patches, true);
    (r, s.runs, s.ll, s.counts, s.total_rows)
}

fn run_v2(chunk: &[u8; CHUNK_LEN], len: usize, patches: &[u16], mode: RouteMode) -> V2Out {
    let mut s = V2MaximalSink::new(mode);
    s.begin_block(&identity(), 256, MAX_LEN, 100);
    let r = s.flush_chunk(chunk, len, patches, true);
    (r, s.maximal, s.ll, s.counts, s.total_rows)
}

/// The V1 scalar reference expressed in V2's maximal form: adjacent equal-byte records merged.
fn v1_as_v2(o: V1Out) -> V2Out {
    let mut maximal: Vec<u32> = Vec::new();
    for &rec in &o.1 {
        let c = (rec >> 8) as u32;
        let w = (rec & 0xff) as u32;
        match maximal.last_mut() {
            Some(last) if *last >> 24 == c => *last += w,
            _ => maximal.push((c << 24) | w),
        }
    }
    (o.0, maximal, o.2, o.3, o.4)
}

fn check(chunk: &[u8; CHUNK_LEN], len: usize, patches: &[u16]) {
    for mode in MODES {
        let reference = run_v1(chunk, len, patches, mode, true);
        assert_eq!(
            run_v1(chunk, len, patches, mode, false),
            reference,
            "V1 {mode:?} len {len}"
        );
        if reference.0.is_ok() {
            assert_eq!(
                run_v2(chunk, len, patches, mode),
                v1_as_v2(reference),
                "V2 {mode:?} len {len}"
            );
        } else {
            assert_eq!(
                run_v2(chunk, len, patches, mode).0,
                reference.0,
                "V2 {mode:?} len {len}"
            );
        }
    }
}

#[test]
fn misaligned_chunk_matches_scalar() {
    let mut o = Box::new(Offset {
        _pad: 0,
        chunk: [0; CHUNK_LEN],
    });
    assert_ne!(o.chunk.as_ptr() as usize % 32, 0);
    for seed in 1..6 {
        o.chunk = symbols(seed);
        for len in [0, 1, 63, 64, 65, 1000, 4000, AVX2_MAX_LEN] {
            check(&o.chunk, len, &[]);
        }
    }
}

#[test]
fn len_past_avx2_bound_takes_scalar() {
    // Aligned, so only the `len` precondition is under test.
    let mut a = Box::<AlignedChunk>::default();
    a.bytes = symbols(7);
    for len in [AVX2_MAX_LEN + 1, AVX2_MAX_LEN + 63, CHUNK_LEN] {
        check(&a.bytes, len, &[]);
    }
}

#[test]
fn patches_at_or_past_len_take_scalar() {
    // Aligned, so only the patch precondition is under test.
    let mut a = Box::<AlignedChunk>::default();
    a.bytes = symbols(11);
    a.bytes[100] = 0;
    // In-contract patch, then patches at `len`, past `len`, past `CHUNK_LEN` and at `u16::MAX`.
    let len = 200;
    check(&a.bytes, len, &[100]);
    for bad in [len as u16, 4000, CHUNK_LEN as u16 + 64, u16::MAX] {
        check(&a.bytes, len, &[100, bad]);
        check(&a.bytes, 0, &[bad]);
    }
}
