//! Selective publication on original queue fragments. 4 bytes per physical row.
//! Pull and fragment arithmetic shared with #4005's stable full test.
#![forbid(unsafe_code)]
use super::{
    book::{Book, Rule, SPECS},
    grammar::{decode, DEPTH},
    outq, Band, RleMeta,
};
use crate::open::{interval_rle::AaBand, wire_fwd_edges_aa};
use std::{hint::black_box, time::Instant};
const WIN: usize = 1 << 16;
const STOP: u32 = u32::MAX;

struct Table {
    rule: [Rule; 256],
    order: [Vec<usize>; DEPTH + 1],
    last: usize,
    slots: u32,
}
impl Table {
    fn from(b: &Book) -> Self {
        Self {
            rule: b.rule,
            slots: b.slots,
            last: b.t.iter().map(|x| x.level as usize).max().unwrap(),
            order: std::array::from_fn(|i| {
                (0..256).filter(|&a| b.t[a].level as usize == i).collect()
            }),
        }
    }
}
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn pull(
    e: &mut [u32],
    mut dst: usize,
    mut q: &[u8],
    epoch: u32,
    threshold: u32,
    base: u32,
    single: u32,
    shift: u32,
    census: &mut [u32; 8],
    tail: &mut u32,
) {
    // A whole or final partial rank epoch can be read in one *full* u16
    // window without rounding up the graph. A valid v in this fragment
    // satisfies start <= v < start+WIN, so its rebased rank fits u16.
    if e.len() >= WIN && q.len() >= 16 {
        let start = epoch.min((e.len() - WIN) as u32);
        let bias = (epoch - start) as u16;
        let fallback = start | single;
        let mut batches = q.chunks_exact(16);
        for p in &mut batches {
            let frame: &[u32; WIN] = e[start as usize..][..WIN].try_into().unwrap();
            {
                let out: [u32; 8] = std::array::from_fn(|i| {
                    let id = u16::from_le_bytes([p[2 * i], p[2 * i + 1]]).wrapping_add(bias);
                    {
                        let child = frame[id as usize];
                        if child < threshold {
                            child.wrapping_add(base)
                        } else {
                            fallback + u32::from(id)
                        }
                    }
                });
                for i in 0..8 {
                    census[i] += u32::from(out[i] >= base + (256 << shift));
                }
                e[dst..dst + 8].copy_from_slice(&out);
            }
            dst += 8;
        }
        q = batches.remainder();
    }
    for p in q.chunks_exact(2) {
        let v = epoch | u32::from(u16::from_le_bytes([p[0], p[1]]));
        let child = e[v as usize];
        let hit = child < threshold;
        e[dst] = std::hint::select_unpredictable(hit, base.wrapping_add(child), single | v);
        *tail += u32::from(hit);
        dst += 1;
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn wire<const C: usize, const S: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    edges: &mut [u32],
    meta: &mut RleMeta,
    dict: usize,
    groups: &mut Vec<AaBand>,
    table: &Table,
) -> usize {
    assert!(
        (16..=18).contains(&bits) && dict + table.slots as usize <= (u32::MAX >> bits) as usize
    );
    let mut census = [0u32; 8];
    let mut tail = 0;
    let mask = (1 << bits) - 1;
    let m = edges.len();
    let at: [usize; 96] = std::array::from_fn(|i| (mark as usize + i * m / 96) % m);
    let mut saved = [STOP; 96];
    let mut spans = [(0usize, 0usize); 256];
    edges.fill(STOP);
    groups.clear();
    for layer in (1..=table.last).chain(std::iter::once(0)) {
        let letters = &table.order[layer];
        for &a in letters {
            let first = cursors[a];
            let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
            if first == end {
                continue;
            }
            let begin = groups.len();
            let lo = meta.ret_start[a];
            let hi = meta.ret_start[a + 1];
            let mut q = outq::ReaderOf::<C, S>::new(out, spill, heads, a);
            let mut k = if first == 0 {
                0
            } else {
                bands[first - 1].end()
            };
            let r = table.rule[a];
            let fence = (256 + r.quota) << bits;
            let base = r.first.saturating_sub(256) << bits;
            let single = r.single << bits;
            for &band in &bands[first..end] {
                let span = (band.end() - k) as usize;
                let dst = band.dst() as usize;
                let raw = band.code();
                debug_assert!(raw >= 256 || raw == a as u32);
                let mut first_rank = 0;
                let mut last_rank = 0;
                if layer > 1 && raw == a as u32 {
                    let mut pos = dst;
                    q.fragments(span, |slice, epoch| {
                        if pos == dst {
                            first_rank =
                                epoch | u32::from(u16::from_le_bytes([slice[0], slice[1]]));
                        }
                        let n = slice.len();
                        last_rank =
                            epoch | u32::from(u16::from_le_bytes([slice[n - 2], slice[n - 1]]));
                        pull(
                            edges,
                            pos,
                            slice,
                            epoch,
                            fence,
                            base,
                            single,
                            bits,
                            &mut census,
                            &mut tail,
                        );
                        pos += n / 2;
                    });
                } else {
                    let tag = if layer == 1 && raw == a as u32 {
                        single
                    } else if raw < 256 {
                        debug_assert_eq!(layer, 0);
                        raw << bits
                    } else {
                        (raw + table.slots) << bits
                    };
                    q.wire(&mut edges[dst..dst + span], tag);
                    first_rank = edges[dst] & mask;
                    last_rank = edges[dst + span - 1] & mask;
                }
                if lo < hi && last_rank >= lo && first_rank < hi {
                    groups.push(AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first: first_rank,
                        y_last: last_rank,
                    });
                }
                k = band.end();
            }
            spans[a] = (begin, groups.len());
        }
        // Within one layer no edge can absorb any source of this
        // layer. A protected source may still prepend to a lower one.
        if layer != 0 && layer < table.last {
            for (&a, s) in at.iter().zip(&mut saved) {
                *s = (*s).min(std::mem::replace(&mut edges[a], STOP));
            }
        }
    }
    for (a, s) in at.into_iter().zip(saved) {
        edges[a] = edges[a].min(s);
    }
    // The interval consumer still expects groups in the original byte order.
    for (a, (i, j)) in spans.into_iter().enumerate() {
        meta.aa_band_starts[a] = meta.aa_bands.len() as u32;
        if i != j {
            meta.aa_bands.extend_from_slice(&groups[i..j]);
        }
    }
    meta.aa_band_starts[256] = meta.aa_bands.len() as u32;
    m - (census.iter().sum::<u32>() + tail) as usize
}
#[allow(clippy::too_many_arguments)]
pub(super) fn bench<const C: usize, const S: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    old: &[u32],
    original: &RleMeta,
    dict: usize,
    index: usize,
    pins: &[bool],
    stream: &[u16],
) {
    let book = Book::load(decode(SPECS.lines().next().unwrap()));
    let table = Table::from(&book);
    assert!(book.fits(bits, dict));
    let expected = book.reference(old, bits, dict, pins, mark, stream);
    let n = expected.bill;
    let mut scratch = vec![0; old.len()];
    let mut meta = RleMeta {
        ret_start: original.ret_start,
        ..RleMeta::default()
    };
    let mut groups = Vec::with_capacity(original.aa_bands.len());
    let check = std::env::var_os("QUOTA_CHECK").is_some();
    let mut times = [[0u128; 2]; 12];

    for r in 0..=if check { 0 } else { 12 } {
        for arm in [(r + index) & 1, 1 - ((r + index) & 1)] {
            meta.aa_bands.clear();
            let start = (!check).then(Instant::now);
            let visits = if arm == 0 {
                wire_fwd_edges_aa::<C, S>(
                    out,
                    spill,
                    heads,
                    bands,
                    cursors,
                    bits,
                    &mut scratch,
                    &mut meta,
                );
                old.len()
            } else {
                wire::<C, S>(
                    out,
                    spill,
                    heads,
                    bands,
                    cursors,
                    bits,
                    mark,
                    &mut scratch,
                    &mut meta,
                    dict,
                    &mut groups,
                    &table,
                )
            };
            black_box((&scratch, &meta, visits));
            let ns = start.map_or(0, |a| a.elapsed().as_nanos());
            if r == 0 || r == 12 {
                assert_eq!(meta.aa_band_starts, original.aa_band_starts);
                assert_eq!(meta.aa_bands.len(), original.aa_bands.len());
                for (x, y) in meta.aa_bands.iter().zip(&original.aa_bands) {
                    assert_eq!(
                        (x.dst, x.span, x.y_first, x.y_last),
                        (y.dst, y.span, y.y_first, y.y_last)
                    );
                }
                if arm != 0 {
                    assert_eq!(visits, old.len() - n.cut);
                }
                let expected = if arm == 0 { old } else { &expected.edge };
                if let Some(i) = scratch.iter().zip(expected).position(|(a, b)| a != b) {
                    panic!(
                        "block {index}, arm {arm}, mismatch at {i}: {} != {}",
                        scratch[i], expected[i]
                    );
                }
            }
            if r > 0 {
                times[r - 1][arm] = ns;
            }
        }
    }
    let mut cols = vec![
        index,
        old.len(),
        bands.len(),
        dict,
        bits as usize,
        mark as usize,
        n.cut,
        n.q,
    ];
    cols.extend(times.iter().flatten().map(|&x| x as usize));
    println!(
        "{}",
        cols.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("\t")
    );
}
