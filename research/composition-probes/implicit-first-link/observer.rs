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

#[path = "measures.rs"]
mod measures;
use measures::{Counts, N};

#[allow(clippy::too_many_arguments)]
pub(super) fn observe<const C: usize, const S: usize>(
    _out: &[u8],
    _spill: &outq::Spill,
    _heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; N],
    bits: u32,
    mark: u32,
    old: &[u32],
    _meta: &RleMeta,
    dict: usize,
) {
    let index = INDEX.fetch_add(1, Ordering::Relaxed);
    if cfg!(not(any(frozen, paid))) && index >= 117 {
        return;
    }
    let m = old.len();
    let mask = (1 << bits) - 1;
    let mut last = vec![N; m];
    let mut s = Counts::empty();
    let mut prev = 0;
    for a in 0..N {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        for &band in &bands[cursors[a]..end] {
            let len = (band.end() - prev) as usize;
            let x = band.dst() as usize;
            prev = band.end();
            assert!(len > 0 && (band.code() >= 256 || band.code() == a as u32));
            for u in x..x + len {
                assert_eq!(old[u] >> bits, band.code());
                assert_eq!(std::mem::replace(&mut last[u], a), N);
            }
        }
    }
    assert_eq!(prev as usize, m);
    let mut pinned = vec![false; m];
    for u in anchors(m, mark) {
        assert!(!std::mem::replace(&mut pinned[u], true));
    }
    let mut seen = vec![false; m];
    let mut u = mark as usize;
    for _ in 0..m {
        assert!(!std::mem::replace(&mut seen[u], true));
        let v = (old[u] & mask) as usize;
        let a = last[u];
        let b = last[v];
        s.all[a] += 1;
        let lit = old[u] >> bits < 256;
        s.lit[a] += i64::from(lit);
        if !pinned[v] {
            s.any[N * a + b] += 1;
            s.pair[N * a + b] += i64::from(lit && old[v] >> bits < 256);
        }
        u = v;
    }
    assert_eq!(u, mark as usize);
    assert_eq!(s.any.iter().sum::<i64>(), (m - 96) as i64);
    #[cfg(not(paid))]
    println!("m {index} {m} {} {dict} {bits} {mark}", bands.len());
    #[cfg(not(any(frozen, paid)))]
    {
        for a in 0..N {
            if s.all[a] != 0 {
                println!("a {a} {} {}", s.all[a], s.lit[a]);
            }
        }
        for i in 0..N * N {
            if s.any[i] != 0 {
                println!("w {} {} {} {}", i / N, i % N, s.any[i], s.pair[i]);
            }
        }
    }
    #[cfg(frozen)]
    book::report(index, old, bits, dict, &last, &pinned, mark, &s);
    #[cfg(paid)]
    paid::bench::<C, S>(
        _out, _spill, _heads, bands, cursors, bits, mark, old, _meta, dict, index, &last, &pinned,
        &s,
    );
}
