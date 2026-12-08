//! Regression for the capacity-relative `ll` reserve (research-ll-reserve-overflow).
//!
//! The column flushes used `reserve(max_len + 16 - capacity)` before raw writes bounded only by
//! `max_len`. `Vec::reserve` is relative to `len`, so a buffer carried across chunks (`len > 0`)
//! with a small existing capacity could stay below `max_len` and the writes overflowed the heap
//! (wikidata x4, #2392's V1/V4 arms).

use fused_scan_mtf::ensure_capacity;

const MAX_LEN: usize = 900_000;

fn carried_buffer() -> Vec<u8> {
    // A previous chunk's run pushed through the safe path: `len > 0`, small capacity.
    let mut v = Vec::with_capacity(2048);
    v.extend(std::iter::repeat_n(b'a', 1500));
    assert!(v.len() == 1500 && v.capacity() < MAX_LEN + 16);
    v
}

#[test]
fn ensure_capacity_gives_absolute_floor_with_carried_len() {
    let mut v = carried_buffer();
    ensure_capacity(&mut v, MAX_LEN + 16);
    assert!(v.capacity() >= MAX_LEN + 16, "capacity {}", v.capacity());
    assert_eq!(v.len(), 1500);
}

#[test]
fn old_capacity_relative_request_is_insufficient() {
    // What the old form asked `reserve` to guarantee: `len + (max_len + 16 - capacity)`.
    let v = carried_buffer();
    let guaranteed = v.len() + (MAX_LEN + 16 - v.capacity());
    assert!(
        guaranteed < MAX_LEN,
        "old guarantee {guaranteed} covers max_len"
    );
}

#[test]
fn ensure_capacity_is_a_no_op_when_already_large() {
    let mut v: Vec<u8> = Vec::with_capacity(MAX_LEN + 64);
    v.push(1);
    let p = v.as_ptr();
    ensure_capacity(&mut v, MAX_LEN + 16);
    assert_eq!(v.as_ptr(), p);
}

#[test]
fn ensure_capacity_from_empty() {
    let mut v: Vec<u8> = Vec::new();
    ensure_capacity(&mut v, MAX_LEN + 16);
    assert!(v.capacity() >= MAX_LEN + 16);
}

#[test]
fn capacity_floor_preserves_carried_data_across_generated_states() {
    // A bounded, reproducible fuzz sweep of the changed allocation contract. The requested
    // floor may be below len, inside spare capacity, or beyond it; contents must never change.
    let mut seed = 0x756e_6368_6563_6b65u64;
    for _ in 0..256 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let initial = (seed as usize) & 255;
        let len = ((seed >> 16) as usize) % (initial + 1);
        let floor = ((seed >> 32) as usize) & 1023;
        let mut v = Vec::with_capacity(initial);
        v.extend((0..len).map(|i| (i as u8).wrapping_mul(17)));
        let before = v.clone();
        ensure_capacity(&mut v, floor);
        assert!(v.capacity() >= floor);
        assert_eq!(v, before);
        // A safe append exercises the promised spare capacity without another allocation.
        if floor > len {
            let ptr = v.as_ptr();
            v.resize(floor, 0xa5);
            assert_eq!(v.as_ptr(), ptr);
            assert_eq!(&v[..len], before);
        }
    }
}
