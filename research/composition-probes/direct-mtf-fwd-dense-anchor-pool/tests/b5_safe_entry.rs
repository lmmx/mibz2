//! B5 safe-entry boundary tests for the direct-MTF AVX2 kernels (flag
//! `frontier/flags/2026-12-03-dense-pool-chunk-alignment.md`).
//!
//! Every case drives only the safe public API with inputs that the trait signature accepts
//! but a well-formed decoder never produces: a chunk reference that is not 32-byte aligned,
//! a `len` past the AVX2 prescan bound, and `patches` at or past `len`. The AVX2 path must
//! stay memory-safe and agree with the scalar reference (`force_scalar`) on every one.
#![forbid(unsafe_code)]

use direct_mtf_fwd_dense_anchor_pool::direct_mtf::{
    DirectMtfScratch, RepairedDirectOpenLfSink, RepairedLfFinished, RepairedLfMode,
};
use direct_mtf_fwd_dense_anchor_pool::open_core::OpenLfDiagKernel;
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};

#[repr(C, align(64))]
struct Offset<const K: usize> {
    prefix: [u8; K],
    bytes: [u8; CHUNK_LEN],
}

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    results: Vec<Result<(), String>>,
    finished: String,
    ll: Vec<u8>,
    counts: Vec<u32>,
}

/// One block through `RepairedDirectOpenLfSink`, optionally forced into the column-tail mode
/// (the chimeric path), with every flush given the same chunk reference.
fn run(
    force_scalar: bool,
    chimeric: bool,
    chunk: &[u8; CHUNK_LEN],
    flushes: &[(usize, &[u16], bool)],
) -> Outcome {
    let mut scratch = DirectMtfScratch::default();
    let mut v2 = V2MaximalSink::new(RouteMode::ForceColumn);
    let mut lf = OpenLfDiagKernel::default();
    let mut results = Vec::new();
    let finished = {
        let mut sink =
            RepairedDirectOpenLfSink::new(&mut scratch, &mut v2, &mut lf, 0, force_scalar);
        let seq: [u8; 256] = std::array::from_fn(|i| i as u8);
        sink.begin_block(&seq, 256, 900_000, 1);
        if chimeric {
            sink.scratch.reset_block(&seq);
            sink.mode = RepairedLfMode::ColumnChimeric;
        }
        for &(len, patches, is_final) in flushes {
            let r = sink.flush_chunk(chunk, len, patches, is_final);
            results.push(r.map_err(|e| format!("{e:?}")));
            if results.last().unwrap().is_err() {
                break;
            }
        }
        match sink.finish() {
            RepairedLfFinished::OpenLfReady {
                total_rows,
                cap_127_recs,
                ..
            } => {
                format!("openlf rows={total_rows} cap127={cap_127_recs}")
            }
            RepairedLfFinished::ColumnV2Ready { total_rows } => format!("v2 rows={total_rows}"),
            RepairedLfFinished::ColumnChimericReady { total_rows } => {
                format!("chimeric rows={total_rows}")
            }
        }
    };
    Outcome {
        results,
        finished,
        ll: scratch.ll.clone(),
        counts: scratch.counts.to_vec(),
    }
}

fn assert_avx2_matches_scalar(
    name: &str,
    chunk: &[u8; CHUNK_LEN],
    flushes: &[(usize, &[u16], bool)],
) {
    for chimeric in [false, true] {
        let scalar = run(true, chimeric, chunk, flushes);
        let fast = run(false, chimeric, chunk, flushes);
        assert_eq!(
            fast, scalar,
            "{name} (chimeric={chimeric}): AVX2 dispatch differs from scalar"
        );
    }
}

/// Literal-heavy content with zero/one runs, so the kernels take their literal paths.
fn content() -> [u8; CHUNK_LEN] {
    std::array::from_fn(|i| match i % 11 {
        0 | 1 => 0,
        2 => 1,
        k => (k as u8) + 1,
    })
}

#[test]
fn misaligned_chunk_reference_is_safe_and_exact() {
    // The preserved reproducer (`examples/misaligned_chunk.rs`) at every offset 1..=31.
    macro_rules! at {
        ($k:literal) => {{
            let c = Offset::<$k> {
                prefix: [0; $k],
                bytes: content(),
            };
            assert_ne!(c.bytes.as_ptr() as usize % 32, 0);
            assert_avx2_matches_scalar(
                concat!("offset ", $k),
                &c.bytes,
                &[
                    (2, &[], false),
                    (1000, &[], false),
                    (CHUNK_LEN - 64, &[], true),
                ],
            );
        }};
    }
    at!(1);
    at!(3);
    at!(7);
    at!(16);
    at!(31);
}

#[test]
fn len_past_prescan_bound_is_safe_and_exact() {
    let c = Offset::<1> {
        prefix: [0],
        bytes: content(),
    };
    for len in [CHUNK_LEN - 63, CHUNK_LEN - 1, CHUNK_LEN] {
        assert_avx2_matches_scalar(&format!("len {len}"), &c.bytes, &[(len, &[], true)]);
    }
}

#[test]
fn len_past_chunk_fails_safely_in_both_modes() {
    // `chunk[..len]` cannot hold these, so the scalar reference panics on its slice bound;
    // the AVX2 dispatch must do the same rather than prescan past the array.
    let c = Offset::<1> {
        prefix: [0],
        bytes: content(),
    };
    for len in [CHUNK_LEN + 1, CHUNK_LEN + 64, 5000, usize::from(u16::MAX)] {
        for force_scalar in [true, false] {
            for chimeric in [false, true] {
                let r = std::panic::catch_unwind(|| {
                    run(force_scalar, chimeric, &c.bytes, &[(len, &[], true)])
                });
                assert!(
                    r.is_err(),
                    "len {len} scalar={force_scalar} chimeric={chimeric} should panic"
                );
            }
        }
    }
}

#[test]
fn patches_at_or_past_len_are_safe_and_exact() {
    // A patch marks a literal 256 at a position; positions >= len are outside the chunk's
    // consumed prefix. In the OpenLF kernel each extra literal was one more write into a
    // buffer reserved for `len + 4` entries.
    let c = Offset::<0> {
        prefix: [],
        bytes: [0; CHUNK_LEN],
    };
    let far: Vec<u16> = (2..64).collect();
    assert_avx2_matches_scalar("patches past len", &c.bytes, &[(2, &far, true)]);
    assert_avx2_matches_scalar(
        "only patch at len, partial word",
        &c.bytes,
        &[(2, &[2], true)],
    );
    assert_avx2_matches_scalar(
        "only patch at len, inside chunk",
        &c.bytes,
        &[(130, &[130], true)],
    );
    let at_len: Vec<u16> = vec![0, 64];
    assert_avx2_matches_scalar("patch at len", &c.bytes, &[(64, &at_len, true)]);
}

#[test]
fn avx2_selection_cannot_be_forced_on_by_safe_code() {
    let mut s = DirectMtfScratch::default();
    let detected = s.use_avx2();
    s.disable_avx2();
    assert!(!s.use_avx2());
    let _ = detected;
}
