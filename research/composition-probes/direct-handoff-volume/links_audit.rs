//! Test build only. Materialise the reference from the same immutable rank queues.
#![forbid(unsafe_code)]
use super::interval_rle::RleMeta;
use super::{outq, wire_fwd_edges, Kernel, CHUNK, STRIDE};
use std::cell::Cell;

#[derive(Default, Clone, Copy)]
pub(crate) struct Counts {
    pub(crate) ranks: usize,
    pub(crate) links: usize,
    pub(crate) bands: usize,
    pub(crate) baseline_keys: usize,
    pub(crate) aa: usize,
    pub(crate) chunk_cross: usize,
    pub(crate) epoch_cross: usize,
    pub(crate) recovered: usize,
    pub(crate) keys: usize,
    pub(crate) probes: usize,
}

thread_local! {
    static ROW: Cell<Counts> = Cell::new(Counts::default());
}

pub(crate) fn take() -> Counts {
    ROW.with(Cell::take)
}

#[allow(dead_code)]
pub(super) fn read_key() {
    ROW.with(|row| {
        let mut c = row.get();
        c.keys += 1;
        row.set(c);
    });
}

#[allow(dead_code)]
pub(super) fn probe() {
    ROW.with(|row| {
        let mut c = row.get();
        c.probes += 1;
        row.set(c);
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn check(
    k: &Kernel,
    out: &[u8],
    heads: &outq::Heads,
    spill: &outq::Spill,
    cursors: &[usize; 256],
    bits: u32,
    m: usize,
    recovered: bool,
) {
    let meta = &k.rle_meta;
    assert!(meta.enabled);
    let mut expected = RleMeta {
        enabled: true,
        valid: meta.valid,
        ret_start: meta.ret_start,
        ..RleMeta::default()
    };
    let mut edges = vec![u32::MAX; m];
    wire_fwd_edges::<CHUNK, STRIDE>(
        out,
        spill,
        heads,
        &k.bands,
        cursors,
        bits,
        false,
        &mut edges,
        &mut [],
        &mut expected,
    );
    if let Some(index) = edges.iter().zip(&k.edges).position(|(a, b)| a != b) {
        panic!("link {index} got {} want {}", k.edges[index], edges[index]);
    }
    assert!(k.edges.len() >= m);
    let mut c = ROW.with(Cell::get);
    c.ranks += 1;
    c.links += m;
    c.recovered += usize::from(recovered);
    if meta.valid {
        assert_eq!(expected.aa_band_starts, meta.aa_band_starts);
        assert_eq!(expected.aa_bands.len(), meta.aa_bands.len());
        for (x, y) in expected.aa_bands.iter().zip(&meta.aa_bands) {
            assert_eq!(
                (x.dst, x.span, x.y_first, x.y_last),
                (y.dst, y.span, y.y_first, y.y_last)
            );
        }
        c.aa += expected.aa_bands.len();
    }
    let mask = (1u32 << bits) - 1;
    let mut used = 0;
    let mut seen = vec![false; m];
    for a in 0..256 {
        let mut last_y = None;
        let mut offset = 0;
        let end = cursors.get(a + 1).copied().unwrap_or(k.bands.len());
        for b in &k.bands[cursors[a]..end] {
            let start = b.dst() as usize;
            let span = b.end() as usize - used;
            assert_ne!(span, 0);
            let ys = &edges[start..start + span];
            let first = ys[0] & mask;
            let last = ys[span - 1] & mask;
            for (i, word) in ys.iter().enumerate() {
                let y = word & mask;
                assert!((y as usize) < m);
                assert!(!std::mem::replace(&mut seen[start + i], true));
                if let Some(prev) = last_y {
                    assert!(y > prev, "letter {a}, rank {y} after {prev}");
                }
                last_y = Some(y);
            }
            c.bands += 1;
            if meta.valid && meta.ret_start[a] < meta.ret_start[a + 1] {
                c.baseline_keys += 2;
            }
            c.chunk_cross += usize::from((offset + span - 1) / CHUNK != offset / CHUNK);
            c.epoch_cross += usize::from((first >> 16) != (last >> 16));
            offset += span;
            used += span;
        }
    }
    assert_eq!(used, m);
    assert!(seen.iter().all(|x| *x));
    ROW.with(|row| row.set(c));
}
