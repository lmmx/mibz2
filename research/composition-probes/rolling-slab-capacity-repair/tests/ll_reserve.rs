//! Regression for the capacity-relative `ll` reserve in `ColumnDirect`
//! (flag `frontier/flags/2026-12-02-rolling-slab-column-reserve.md`, review of #2398 at bb923006).
//!
//! `flush_chunk_column_avx2` writes `ll` through a raw pointer bounded only by `max_len`. It used
//! `reserve(max_len - capacity)`, but `Vec::reserve` is relative to `len`. A worker's scratch is
//! reused across blocks and `reset_block` clears `ll` while keeping its capacity, so a level-1
//! block (`ll` reserved to exactly 100,000) followed by a level-2 block (`max_len` 200,000) entered
//! the first column flush with `len == 0` and `capacity == 100,000`, and the reserve was a no-op.
//! A first chunk covering more than 100,000 rows then wrote past the allocation.

use direct_mtf_rolling_slab_open::direct_mtf::ensure_capacity;
use direct_mtf_rolling_slab_open::pipeline::{decode_seq, decode_seq_scalar, BlockEngine};
use direct_mtf_rolling_slab_open::REGISTERED_ARMS;
use fused_scan_mtf::corpora::bzip2_compress;

fn xorshift(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// Level-1 stream whose only block starts in `ColumnDirect` (>= 32% of `max_len` in MTF
/// symbols), so the worker's `ll` is reserved from empty to exactly 100,000.
fn level1_column_block(seed: &mut u64) -> Vec<u8> {
    (0..60_000).map(|_| 0x80 | (xorshift(seed) as u8 & 0x7f)).collect()
}

/// Level-2 block that also starts in `ColumnDirect` (about 90,000 high-entropy symbols) and whose
/// BWT column begins with `period` long runs: the rotations starting with the low bytes of the
/// periodic prefix sort first, each group preceded by one byte. Its first chunk covers
/// `prefix_len` rows (> 100,000) in a few dozen symbols.
fn level2_long_run_block(seed: &mut u64, prefix_len: usize, period: u8) -> Vec<u8> {
    let mut raw: Vec<u8> = (0..prefix_len).map(|i| 1 + (i % period as usize) as u8).collect();
    raw.extend((0..90_000).map(|_| 0x80 | (xorshift(seed) as u8 & 0x7f)));
    raw
}

#[test]
fn reused_scratch_level1_then_level2_long_run_is_exact() {
    let mut seed = 0x726f_6c6c_696e_6721u64;
    let mut cases = Vec::new();
    for (prefix_len, period) in [(105_000usize, 16u8), (108_000, 7), (101_000, 3), (106_000, 1)] {
        let a = level1_column_block(&mut seed);
        let b = level2_long_run_block(&mut seed, prefix_len, period);
        let mut raw = a.clone();
        raw.extend_from_slice(&b);
        let mut bz2 = bzip2_compress(&a, 1);
        bz2.extend_from_slice(&bzip2_compress(&b, 2));
        assert_eq!(mibz2::decode(&bz2).expect("shipped decode"), raw);
        cases.push((prefix_len, period, raw, bz2));
    }
    let mut exercised = 0;
    for &(arm, cfg) in REGISTERED_ARMS {
        if !(cfg.direct_mtf && cfg.col_direct_bail) {
            continue;
        }
        exercised += 1;
        let eng = BlockEngine::FusedStream(cfg);
        for (prefix_len, period, raw, bz2) in &cases {
            let (out, _) = decode_seq(bz2, eng).unwrap_or_else(|e| panic!("{arm}: {e:?}"));
            assert!(out == *raw, "{arm} prefix {prefix_len} period {period}: avx2 mismatch");
            let (sc, _) = decode_seq_scalar(bz2, eng).unwrap_or_else(|e| panic!("{arm}: {e:?}"));
            assert!(sc == *raw, "{arm} prefix {prefix_len} period {period}: scalar mismatch");
        }
    }
    assert!(exercised > 0, "no registered arm reaches ColumnDirect");
}

#[test]
fn ensure_capacity_gives_absolute_floor_on_cleared_scratch() {
    // The exact reviewed witness state: len 0, capacity 100,000, next block limit 200,000.
    let mut ll = Vec::<u8>::with_capacity(100_000);
    assert_eq!(ll.capacity(), 100_000);
    // What the old expression asked `reserve` to guarantee.
    assert!(ll.len() + (200_000 - ll.capacity()) < 200_000);
    ensure_capacity(&mut ll, 200_000);
    assert!(ll.capacity() >= 200_000, "capacity {}", ll.capacity());
}

#[test]
fn ensure_capacity_is_a_no_op_when_already_large() {
    let mut v: Vec<u8> = Vec::with_capacity(200_064);
    v.push(1);
    let p = v.as_ptr();
    ensure_capacity(&mut v, 200_000);
    assert_eq!(v.as_ptr(), p);
    assert_eq!(v, [1]);
}

#[test]
fn ensure_capacity_preserves_contents_across_generated_states() {
    // Bounded, reproducible sweep of the allocation contract: the floor may be below len,
    // inside spare capacity or beyond it; contents never change and the floor always holds.
    let mut seed = 0x756e_6368_6563_6b65u64;
    for _ in 0..512 {
        let s = xorshift(&mut seed);
        let initial = (s as usize) & 1023;
        let len = ((s >> 16) as usize) % (initial + 1);
        let floor = ((s >> 32) as usize) & 2047;
        let mut v = Vec::with_capacity(initial);
        v.extend((0..len).map(|i| (i as u8).wrapping_mul(17)));
        let before = v.clone();
        ensure_capacity(&mut v, floor);
        assert!(v.capacity() >= floor);
        assert_eq!(v, before);
        if floor > len {
            let ptr = v.as_ptr();
            v.resize(floor, 0xa5);
            assert_eq!(v.as_ptr(), ptr, "the promised spare capacity reallocated");
        }
    }
}
