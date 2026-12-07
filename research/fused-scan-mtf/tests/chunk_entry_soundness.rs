//! Regression for the safe `ChunkSink::flush_chunk` entries (fused-mtf-chunk-entry-soundness;
//! incident 2026-12-06T224500Z-b5f53a).
//!
//! `flush_chunk` is safe, but on AVX2 hosts it reached a prescan that used aligned 32-byte loads
//! on a `&[u8; CHUNK_LEN]` (1-byte alignment), and it did not enforce the documented
//! `len <= CHUNK_LEN - 64` or the implied "every patch < len" precondition of the unchecked
//! output writes. Every test here is all-safe code: on master the misaligned tests die with
//! SIGSEGV on an AVX2 host; after the repair they pass and match the aligned results exactly,
//! and out-of-contract `len`/patches panic at the entry instead of reaching unsafe code.

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{chunk_entry_in_contract, RouteMode, V1RunsSink, V2MaximalSink};

const MAX_LEN: usize = 900_000;

/// A 64-byte-aligned buffer with room to carve a chunk at any byte offset.
#[repr(C, align(64))]
struct Slab([u8; CHUNK_LEN + 64]);

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

/// Deterministic MTF-like symbols: mostly small values and runs, some large ones.
fn fill(buf: &mut [u8], seed: u64) {
    let mut s = seed;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = match s % 8 {
            0..=2 => (s >> 8) as u8 & 1,
            3..=5 => 2 + ((s >> 16) as u8 % 8),
            _ => (s >> 24) as u8,
        };
    }
}

fn chunk_at(slab: &Slab, off: usize) -> &[u8; CHUNK_LEN] {
    slab.0[off..off + CHUNK_LEN].try_into().unwrap()
}

type V1Out = (Result<(), mibz2::ErrorKind>, Vec<u16>, Vec<u8>, [u32; 256]);
type V2Out = (Result<(), mibz2::ErrorKind>, Vec<u32>, Vec<u8>, [u32; 256]);

fn run_v1(chunk: &[u8; CHUNK_LEN], len: usize, mode: RouteMode, scalar: bool) -> V1Out {
    run_v1p(chunk, len, &[], mode, scalar)
}

fn run_v1p(
    chunk: &[u8; CHUNK_LEN],
    len: usize,
    patches: &[u16],
    mode: RouteMode,
    scalar: bool,
) -> V1Out {
    let mut sink = V1RunsSink::new(mode);
    sink.force_scalar = scalar;
    sink.begin_block(&identity(), 256, MAX_LEN, len.div_ceil(50));
    let r = sink.flush_chunk(chunk, len, patches, true);
    (r, sink.runs.clone(), sink.ll.clone(), sink.counts)
}

fn run_v2(chunk: &[u8; CHUNK_LEN], len: usize, patches: &[u16], mode: RouteMode) -> V2Out {
    let mut sink = V2MaximalSink::new(mode);
    sink.begin_block(&identity(), 256, MAX_LEN, len.div_ceil(50));
    let r = sink.flush_chunk(chunk, len, patches, true);
    (r, sink.maximal.clone(), sink.ll.clone(), sink.counts)
}

const MODES: [RouteMode; 2] = [RouteMode::ForceRuns, RouteMode::ForceColumn];
const LENS: [usize; 6] = [1, 2, 63, 64, 1000, CHUNK_LEN - 64];

/// Under Miri (slow interpreter) run a representative subset: the incident's `len = 2`, a word
/// boundary and the maximum in-contract length, at one seed.
fn lens() -> &'static [usize] {
    if cfg!(miri) {
        &[2, 64, CHUNK_LEN - 64]
    } else {
        &LENS
    }
}

fn seeds(first: u64) -> std::ops::RangeInclusive<u64> {
    if cfg!(miri) {
        first..=first
    } else {
        first..=first + 3
    }
}

#[test]
fn misaligned_chunk_matches_aligned_v2() {
    for seed in seeds(1) {
        let mut slab = Slab([0; CHUNK_LEN + 64]);
        fill(&mut slab.0, seed);
        for &len in lens() {
            for mode in MODES {
                // Same bytes at an aligned and at every misalignment class of interest.
                let mut aligned = Slab([0; CHUNK_LEN + 64]);
                for off in [1usize, 7, 31, 33] {
                    aligned.0[..CHUNK_LEN].copy_from_slice(&slab.0[off..off + CHUNK_LEN]);
                    let want = run_v2(chunk_at(&aligned, 0), len, &[], mode);
                    let got = run_v2(chunk_at(&slab, off), len, &[], mode);
                    assert_eq!(got, want, "seed {seed} len {len} mode {mode:?} off {off}");
                }
            }
        }
    }
}

#[test]
fn misaligned_chunk_matches_scalar_v1() {
    for seed in seeds(5) {
        let mut slab = Slab([0; CHUNK_LEN + 64]);
        fill(&mut slab.0, seed);
        for &len in lens() {
            for mode in MODES {
                for off in [0usize, 1, 17, 32, 63] {
                    let c = chunk_at(&slab, off);
                    let want = run_v1(c, len, mode, true);
                    let got = run_v1(c, len, mode, false);
                    assert_eq!(got, want, "seed {seed} len {len} mode {mode:?} off {off}");
                }
            }
        }
    }
}

#[test]
fn entry_contract_predicate() {
    assert!(chunk_entry_in_contract(0, &[]));
    assert!(chunk_entry_in_contract(CHUNK_LEN - 64, &[]));
    assert!(!chunk_entry_in_contract(CHUNK_LEN - 63, &[]));
    assert!(!chunk_entry_in_contract(CHUNK_LEN, &[]));
    assert!(chunk_entry_in_contract(10, &[0, 9]));
    assert!(!chunk_entry_in_contract(10, &[10]));
    assert!(!chunk_entry_in_contract(10, &[3, u16::MAX]));
    assert!(!chunk_entry_in_contract(0, &[0]));
    assert!(!chunk_entry_in_contract(10, &[5, 3]));
    assert!(!chunk_entry_in_contract(10, &[3, 3]));
}

fn panics<F: FnOnce() -> R + std::panic::UnwindSafe, R>(f: F) -> bool {
    std::panic::catch_unwind(f).is_err()
}

#[test]
fn out_of_contract_entry_is_refused_before_unsafe_code() {
    // Each case reached unchecked AVX2 code on master: len = 1 with a patch at 63 (same bitmap
    // word, past len) adds a phantom literal past the record reservation; a len past the chunk
    // makes the prescan read beyond it. Both entries now assert the contract first.
    let mut slab = Slab([0; CHUNK_LEN + 64]);
    fill(&mut slab.0, 9);
    let c = chunk_at(&slab, 0);
    for mode in MODES {
        assert!(panics(|| run_v2(c, 1, &[63], mode)), "v2 patch {mode:?}");
        assert!(
            panics(|| run_v2(c, 10, &[5, 3], mode)),
            "v2 unsorted {mode:?}"
        );
        assert!(
            panics(|| run_v2(c, CHUNK_LEN - 63, &[], mode)),
            "v2 len {mode:?}"
        );
        assert!(
            panics(|| run_v2(c, CHUNK_LEN + 1, &[], mode)),
            "v2 len past chunk {mode:?}"
        );
        for scalar in [false, true] {
            assert!(
                panics(|| run_v1p(c, 1, &[63], mode, scalar)),
                "v1 patch {mode:?}"
            );
            assert!(
                panics(|| run_v1p(c, CHUNK_LEN - 63, &[], mode, scalar)),
                "v1 len {mode:?}"
            );
        }
    }
}
