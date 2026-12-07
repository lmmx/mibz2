//! Regression for the column flush's `ll` capacity floor (direct-mtf-column-capacity-floor).
//!
//! `ChunkSink::begin_block` is safe and takes any `max_len`; any `max_len > 900_000` routes
//! `DirectOpenLfSink` (and `DirectSlot4Sink`) to `DirectMtfScratch::flush_chunk_column_avx2`, whose
//! unchecked `ll` writes are bounded by `max_len` and secured with
//! `ensure_capacity(ll, max_len + 16)`. For `max_len > usize::MAX - 16` that sum wrapped to a tiny
//! floor, and one long run was written far past the allocation: on the unrepaired code this
//! test binary dies with SIGSEGV. All-safe code. The repaired floor saturates, so the reservation
//! fails (capacity overflow) before any write. The test accepts a panic, or any result whose `ll`
//! stays within its allocation.

use std::panic::{catch_unwind, AssertUnwindSafe};

use direct_mtf_openlf_reverse_simd::direct_mtf::{DirectMtfScratch, DirectOpenLfSink};
use direct_mtf_openlf_reverse_simd::open_core::OpenLfKernel;
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};

#[repr(C, align(64))]
struct Aligned([u8; CHUNK_LEN]);

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

/// A literal, 20 RUNB symbols (a run of 2 * (2^20 - 1) rows), then a literal: len 22.
fn long_run_chunk() -> Box<Aligned> {
    let mut c = Box::new(Aligned([0u8; CHUNK_LEN]));
    c.0[0] = 2;
    c.0[1..21].fill(1);
    c.0[21] = 2;
    c
}

const HUGE: [usize; 3] = [usize::MAX, usize::MAX - 1, usize::MAX - 15];

#[test]
fn direct_openlf_column_huge_max_len_never_writes_past_ll() {
    let c = long_run_chunk();
    for max_len in HUGE {
        for scalar in [false, true] {
            let mut scratch = DirectMtfScratch::default();
            let mut lf = OpenLfKernel::default();
            let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
            s.force_scalar = scalar;
            let r = catch_unwind(AssertUnwindSafe(|| {
                s.begin_block(&identity(), 256, max_len, 1);
                s.flush_chunk(&c.0, 22, &[], true)
            }));
            assert!(
                s.scratch.ll.len() <= s.scratch.ll.capacity(),
                "max_len {max_len} scalar {scalar}: ll.len {} > capacity {} ({r:?})",
                s.scratch.ll.len(),
                s.scratch.ll.capacity()
            );
        }
    }
}

/// The in-range column flush is unchanged: under an ordinary `max_len` above the 900,000 column
/// threshold, the AVX2 and scalar column paths decode the same run identically and in full.
#[test]
fn direct_openlf_column_long_run_in_range_matches_scalar() {
    let c = long_run_chunk();
    let rows = 1 + 2 * ((1usize << 20) - 1) + 1;
    let mut out = Vec::new();
    for scalar in [false, true] {
        let mut scratch = DirectMtfScratch::default();
        let mut lf = OpenLfKernel::default();
        let mut s = DirectOpenLfSink::new(&mut scratch, &mut lf, 0);
        s.force_scalar = scalar;
        s.begin_block(&identity(), 256, 900_000 * 9, 1);
        s.flush_chunk(&c.0, 22, &[], true).unwrap();
        assert_eq!(s.scratch.ll.len(), rows, "scalar {scalar}");
        out.push(s.scratch.ll.clone());
    }
    assert_eq!(out[0], out[1]);
}
