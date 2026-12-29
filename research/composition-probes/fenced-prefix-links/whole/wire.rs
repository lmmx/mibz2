//! Stable Rust integration of the constructor, including the visit certificate.
#![forbid(unsafe_code)]
use super::{
    interval_rle::{AaBand, RleMeta},
    outq, Band,
};
const WIN: usize = 1 << 16;
const STOP: u32 = u32::MAX;
const DEPTH: usize = 4;
include!("lookup.rs");

pub(super) fn fits(bits: u32, m: usize, ncodes: usize) -> bool {
    (16..=18).contains(&bits)
        && m >= 96
        && ncodes >= 256
        && (PREFIX - 256) + ncodes <= (u32::MAX >> bits).min(u16::MAX as u32) as usize
}
#[inline(always)]
fn pull(
    e: &mut [u32],
    mut dst: usize,
    mut q: &[u8],
    epoch: u32,
    threshold: u32,
    base: u32,
    census: &mut [u32; 8],
    tail: &mut u32,
) {
    // A whole or final partial rank epoch can be read in one *full* u16
    // window without rounding up the graph. A valid v in this fragment
    // satisfies start <= v < start+WIN, so its rebased rank fits u16.
    if e.len() >= WIN && q.len() >= 16 {
        let start = epoch.min((e.len() - WIN) as u32);
        let bias = (epoch - start) as u16;
        let fallback = start | threshold;
        let mut batches = q.chunks_exact(16);
        for p in &mut batches {
            let frame: &[u32; WIN] = e[start as usize..][..WIN].try_into().unwrap();
            {
                let out: [u32; 8] = std::array::from_fn(|i| {
                    let id = u16::from_le_bytes([p[2 * i], p[2 * i + 1]]).wrapping_add(bias);
                    frame[id as usize].min(fallback + u32::from(id)) + base
                });
                for i in 0..8 {
                    census[i] += u32::from(out[i] < threshold + base);
                }
                e[dst..dst + 8].copy_from_slice(&out);
            }
            dst += 8;
        }
        q = batches.remainder();
    }
    for p in q.chunks_exact(2) {
        let v = epoch | u32::from(u16::from_le_bytes([p[0], p[1]]));
        e[dst] = base + e[v as usize].min(threshold | v);
        *tail += u32::from(e[dst] < threshold + base);
        dst += 1;
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn wire<const C: usize, const S: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    edges: &mut [u32],
    meta: &mut RleMeta,
) {
    let mut groups = std::mem::take(&mut meta.grouped);
    let mut census = [0u32; 8];
    let mut tail = 0;
    let mask = (1 << bits) - 1;
    let m = edges.len();
    let at: [usize; 96] = std::array::from_fn(|i| (mark as usize + i * m / 96) % m);
    let mut saved = [STOP; 96];
    let mut spans = [(0usize, 0usize); 256];
    edges.fill(STOP);
    groups.clear();
    // Unclassified items use identity bytes only after the last
    // gather. All earlier nonliteral keys are above every threshold.
    for layer in [1usize, 2, 3, 4, 0] {
        let letters = ORDER[layer];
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
            let (offset, span0) = RULE[a];
            let fence = (256 + span0) << bits;
            let base = offset << bits;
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
                            &mut census,
                            &mut tail,
                        );
                        pos += n / 2;
                    });
                } else {
                    let tag = if layer == 1 && raw == a as u32 {
                        base + (256 << bits)
                    } else if raw < 256 {
                        debug_assert_eq!(layer, 0);
                        raw << bits
                    } else {
                        (raw + (PREFIX - 256) as u32) << bits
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
        if layer != 0 && layer != DEPTH {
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
    meta.grouped = groups;
    let removed = census.iter().sum::<u32>() + tail;
    meta.visits = m - removed as usize;
    for ib in &mut meta.interior_bands {
        ib.code += (PREFIX - 256) as u32;
    }
    #[cfg(observe)]
    eprintln!(
        "wired {m} {removed} {} {} {}",
        meta.aa_bands.len(),
        meta.grouped.capacity(),
        bits
    );
}
