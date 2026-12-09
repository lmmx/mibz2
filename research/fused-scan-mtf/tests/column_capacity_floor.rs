//! Regression for the column flushes' `ll` capacity floor (fused-mtf-safe-entry).
//!
//! `begin_block` is safe and takes any `max_len`. The AVX2 column flushes bound their unchecked
//! `ll` writes by `max_len` and secured capacity with `ensure_capacity(ll, max_len + 16)`. For
//! `max_len > usize::MAX - 16` that sum wrapped to a tiny floor, so a single long run was written
//! far past the allocation: on the unrepaired code `V2MaximalSink` under `ForceColumn` returned
//! `Ok` with `ll.len() == 2_097_152` over a capacity of 114, then corrupted the heap. All-safe code.
//! The repaired floor saturates, so the reservation fails loudly (capacity overflow) before any
//! write. The test accepts a panic or any result whose `ll` stays within its allocation.

use std::panic::{catch_unwind, AssertUnwindSafe};

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{RouteMode, V1RunsSink, V2MaximalSink};

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

/// A literal, 20 RUNB symbols (a run of 2 * (2^20 - 1) rows), then a literal: len 22.
fn long_run_chunk() -> Box<[u8; CHUNK_LEN]> {
    let mut c = Box::new([0u8; CHUNK_LEN]);
    c[0] = 2;
    c[1..21].fill(1);
    c[21] = 2;
    c
}

const HUGE: [usize; 3] = [usize::MAX, usize::MAX - 1, usize::MAX - 15];

#[test]
fn v2_column_huge_max_len_never_writes_past_ll() {
    let c = long_run_chunk();
    for max_len in HUGE {
        for mode in [RouteMode::ForceColumn, RouteMode::Adaptive] {
            let mut s = V2MaximalSink::new(mode);
            let r = catch_unwind(AssertUnwindSafe(|| {
                s.begin_block(&identity(), 256, max_len, 1);
                s.flush_chunk(&c, 22, &[], true)
            }));
            assert!(
                s.ll.len() <= s.ll.capacity(),
                "max_len {max_len}: ll.len {} > capacity {} ({r:?})",
                s.ll.len(),
                s.ll.capacity()
            );
        }
    }
}

#[test]
fn v1_column_huge_max_len_never_writes_past_ll() {
    let c = long_run_chunk();
    for max_len in HUGE {
        for scalar in [false, true] {
            let mut s = V1RunsSink::new(RouteMode::ForceColumn);
            s.force_scalar = scalar;
            let r = catch_unwind(AssertUnwindSafe(|| {
                s.begin_block(&identity(), 256, max_len, 1);
                s.flush_chunk(&c, 22, &[], true)
            }));
            assert!(
                s.ll.len() <= s.ll.capacity(),
                "max_len {max_len}: ll.len {} > capacity {} ({r:?})",
                s.ll.len(),
                s.ll.capacity()
            );
        }
    }
}

/// The in-range column flush is unchanged: the same chunk under an ordinary `max_len` decodes
/// the run in full on both sinks.
#[test]
fn column_long_run_in_range_unchanged() {
    let c = long_run_chunk();
    let rows = 1 + 2 * ((1usize << 20) - 1) + 1;
    let mut v2 = V2MaximalSink::new(RouteMode::ForceColumn);
    v2.begin_block(&identity(), 256, 900_000 * 9, 1);
    v2.flush_chunk(&c, 22, &[], true).unwrap();
    let mut v1 = V1RunsSink::new(RouteMode::ForceColumn);
    v1.begin_block(&identity(), 256, 900_000 * 9, 1);
    v1.flush_chunk(&c, 22, &[], true).unwrap();
    assert_eq!(v1.ll, v2.ll);
    assert_eq!(v2.ll.len(), rows);
}
