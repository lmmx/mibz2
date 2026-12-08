//! B5 review of #2438: the column tail's `ll` capacity floor must not wrap when a safe caller
//! sets `RepairedDirectOpenLfSink::max_len` (a public field) near `usize::MAX` and selects the
//! chimeric column tail through the public `mode` field. Any panic is acceptable; an `Ok` or
//! `Err` must leave `ll` inside its allocation.
#![forbid(unsafe_code)]

use direct_mtf_fwd_dense_anchor_pool::direct_mtf::{
    DirectMtfScratch, RepairedDirectOpenLfSink, RepairedLfMode,
};
use direct_mtf_fwd_dense_anchor_pool::open_core::OpenLfDiagKernel;
use fused_scan_mtf::fused_huff::{AlignedChunk, ChunkSink};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};

fn run(force_scalar: bool, max_len: usize) {
    let mut chunk = AlignedChunk::default();
    // literal, 20 RUNB symbols (a run of 2^21 - 1 + ... rows), literal
    chunk.bytes[0] = 2;
    for b in &mut chunk.bytes[1..21] {
        *b = 1;
    }
    chunk.bytes[21] = 3;
    let len = 22;
    let mut scratch = DirectMtfScratch::default();
    let mut v2 = V2MaximalSink::new(RouteMode::ForceColumn);
    let mut lf = OpenLfDiagKernel::default();
    let r = {
        let mut sink =
            RepairedDirectOpenLfSink::new(&mut scratch, &mut v2, &mut lf, 0, force_scalar);
        let seq: [u8; 256] = std::array::from_fn(|i| i as u8);
        sink.begin_block(&seq, 256, 900_000, 1);
        sink.scratch.reset_block(&seq);
        sink.mode = RepairedLfMode::ColumnChimeric;
        sink.max_len = max_len;
        sink.flush_chunk(&chunk.bytes, len, &[], false)
    };
    assert!(
        scratch.ll.len() <= scratch.ll.capacity(),
        "ll.len {} > capacity {} ({r:?})",
        scratch.ll.len(),
        scratch.ll.capacity()
    );
}

#[test]
fn column_tail_capacity_floor_does_not_wrap() {
    for max_len in [usize::MAX, usize::MAX - 1, usize::MAX - 15] {
        for force_scalar in [false, true] {
            let _ = std::panic::catch_unwind(|| run(force_scalar, max_len));
        }
    }
}

#[test]
fn column_tail_in_range_control() {
    run(false, 1 << 23);
    run(true, 1 << 23);
}
