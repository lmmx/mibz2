//! Standalone oracle, in a disposable export only. Read the production table
//! *before* dictionary edits. This module never changes an observable.
#![forbid(unsafe_code)]
use super::{interval_rle::RleMeta, outq, Band};
use std::sync::atomic::{AtomicUsize, Ordering};

static INDEX: AtomicUsize = AtomicUsize::new(0);

fn anchors(m: usize, mark: u32) -> impl Iterator<Item = usize> {
    (0..96).map(move |i| (mark as usize + i * m / 96) % m)
}

#[cfg(any(frozen, paid))]
#[path = "book.rs"]
mod book;
#[cfg(paid)]
#[path = "paid.rs"]
mod paid;

#[allow(clippy::too_many_arguments)]
pub(super) fn observe<const C: usize, const S: usize>(
    _out: &[u8],
    _spill: &outq::Spill,
    _heads: &outq::Heads,
    bands: &[Band],
    _cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    old: &[u32],
    _meta: &RleMeta,
    dict: usize,
) {
    // One worker. The order is the admitted subsequence in block order.
    let index = INDEX.fetch_add(1, Ordering::Relaxed);
    if cfg!(not(any(frozen, paid))) && index >= 117 {
        return;
    }
    let m = old.len();
    let mask = (1 << bits) - 1;
    let mut pinned = vec![false; m];
    for a in anchors(m, mark) {
        assert!(!std::mem::replace(&mut pinned[a], true));
    }
    let mut seen = vec![false; m];
    let mut u = mark as usize;
    let mut counts = [0usize; 256];
    let mut matrix = vec![0usize; 65536];
    for _ in 0..m {
        assert!(!std::mem::replace(&mut seen[u], true));
        let v = (old[u] & mask) as usize;
        let a = (old[u] >> bits) as usize;
        let b = (old[v] >> bits) as usize;
        if a < 256 {
            counts[a] += 1;
            if b < 256 && !pinned[v] {
                matrix[256 * a + b] += 1;
            }
        }
        u = v;
    }
    assert_eq!(u, mark as usize);
    #[cfg(not(paid))]
    {
        println!("m {index} {m} {} {dict} {bits} {mark}", bands.len());
        #[cfg(not(frozen))]
        {
            for (a, c) in counts.iter().enumerate() {
                if *c != 0 {
                    println!("a {a} {c}");
                }
            }
            for (i, c) in matrix.iter().enumerate() {
                if *c != 0 {
                    println!("w {} {} {c}", i / 256, i % 256);
                }
            }
        }
    }
    #[cfg(frozen)]
    book::oracle(index, old, bits, mark, dict, &counts, &matrix);
    #[cfg(paid)]
    paid::bench::<C, S>(
        _out, _spill, _heads, bands, _cursors, bits, mark, old, _meta, dict, index,
    );
}
