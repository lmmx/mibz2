//! The oracle receives the actual AA wire before edits in an isolated
//! decoder. No observation is used in a candidate's timed constructor.
#![forbid(unsafe_code)]
use super::{interval_rle::RleMeta, outq, Band};
use std::sync::atomic::{AtomicUsize, Ordering};
static INDEX: AtomicUsize = AtomicUsize::new(0);
const N: usize = 256;

#[cfg(any(frozen, paid))]
#[path = "book.rs"]
mod book;
#[cfg(any(frozen, paid))]
#[path = "grammar.rs"]
mod grammar;
#[cfg(paid)]
#[path = "paid.rs"]
mod paid;

fn anchors(m: usize, mark: u32) -> impl Iterator<Item = usize> {
    (0..96).map(move |i| (mark as usize + i * m / 96) % m)
}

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
    let mut seen = vec![false; m];
    let mut pinned = vec![false; m];
    for u in anchors(m, mark) {
        assert!(!std::mem::replace(&mut pinned[u], true));
    }
    let mut prev = 0;
    for a in 0..N {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        for &b in &bands[cursors[a]..end] {
            let x = b.dst() as usize;
            let w = (b.end() - prev) as usize;
            prev = b.end();
            assert!(w > 0 && (b.code() >= 256 || b.code() == a as u32));
            for i in x..x + w {
                assert!(!std::mem::replace(&mut seen[i], true));
                assert_eq!(old[i] >> bits, b.code());
            }
        }
    }
    assert_eq!(prev as usize, m);
    // 256 stands for one opaque command. 257 cuts the edge into a pin.
    let mut stream = Vec::<u16>::with_capacity(m + 97);
    let mut x = mark as usize;
    for _ in 0..m {
        assert!(std::mem::take(&mut seen[x]));
        if pinned[x] {
            stream.push(257)
        }
        let code = old[x] >> bits;
        assert!((code as usize) < dict);
        stream.push(code.min(256) as u16);
        x = (old[x] & mask) as usize;
    }
    assert_eq!(x, mark as usize);
    assert_eq!(stream.len(), m + 96);
    #[cfg(not(any(frozen, paid)))]
    {
        use std::io::Write;
        let mut data = Vec::with_capacity(2 * stream.len());
        for v in stream {
            data.extend_from_slice(&v.to_le_bytes())
        }
        std::io::stdout().lock().write_all(&data).unwrap();
    }
    #[cfg(frozen)]
    book::report(index, old, bits, dict, &pinned, mark, &stream, bands.len());
    #[cfg(paid)]
    paid::bench::<C, S>(
        _out, _spill, _heads, bands, cursors, bits, mark, old, _meta, dict, index, &pinned, &stream,
    );
}
