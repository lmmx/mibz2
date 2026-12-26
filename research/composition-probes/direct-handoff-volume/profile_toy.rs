//! Callgrind switch check. No decoder link, input, unsafe code or measurement clock.
#![forbid(unsafe_code)]

use std::hint::black_box;

#[inline(never)]
fn handoff_wire(v: usize) -> usize {
    let mut result = black_box(v);
    for i in 1..=black_box(42) {
        result = black_box(result.wrapping_add(i * v));
    }
    result
}

fn main() {
    for v in 1..=black_box(3) {
        assert_eq!(handoff_wire(v), v * 904);
    }
}
