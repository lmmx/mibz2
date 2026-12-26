//! AA records for the RLE1 length editor, recovered from completed narrow links.
//! Used only on the direct ranks path, before any codes are edited.
#![forbid(unsafe_code)]

use super::interval_rle::{AaBand, RleMeta};
use super::Band;

#[inline(always)]
fn target(edges: &[u32], at: usize, mask: u32) -> u32 {
    edges[at] & mask
}

/// The first and last targets of an overlapping band must both be
/// recorded, even if none of its individual targets lie in [lo, hi).
/// That is the existing editor's contract, including its empty-list test.
#[inline(never)]
pub(super) fn recover(
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    edges: &[u32],
    meta: &mut RleMeta,
) {
    let mask = (1u32 << bits) - 1;
    debug_assert!(meta.aa_bands.is_empty());
    for a in 0..256 {
        meta.aa_band_starts[a] = meta.aa_bands.len() as u32;
        let begin = cursors[a];
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let lo = meta.ret_start[a];
        let hi = meta.ret_start[a + 1];
        if begin == end || lo >= hi {
            continue;
        }
        // A byte's queue contains the ranks retained under it in column
        // order. Each band consumes the next positive span of that queue.
        // Read the first target in *queue* order even though destinations
        // are scattered. Links already contain the full restored rank.
        let group = &bands[begin..end];
        let skip = if group.len() <= 2 {
            0
        } else {
            let cut = group.partition_point(|b| target(edges, b.dst() as usize, mask) < lo);
            // Only the last band starting below lo can extend across lo.
            cut.saturating_sub(1)
        };
        let i = begin + skip;
        let mut k = if i == 0 { 0 } else { bands[i - 1].end() };
        for &b in &bands[i..end] {
            let dst = b.dst();
            let y_first = target(edges, dst as usize, mask);
            if y_first >= hi {
                break;
            }
            let span = b.end() - k;
            let y_last = if span == 1 {
                y_first
            } else {
                target(edges, (dst + span - 1) as usize, mask)
            };
            if y_last >= lo {
                meta.aa_bands.push(AaBand {
                    dst,
                    span,
                    y_first,
                    y_last,
                });
            }
            k = b.end();
        }
    }
    meta.aa_band_starts[256] = meta.aa_bands.len() as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Targets in a queue rise even when bands are placed backwards.
    /// Clip by a closed endpoint pair, including intervals wholly inside
    /// a gap in a band. Reuse the vector after both empty and full results.
    #[test]
    fn recover_disjoint_ranges() {
        let mut meta = RleMeta::default();
        let mut visits = 0;
        for (bits, bias) in [(9, 0), (17, 65_510), (18, 131_064)] {
            for n in [0, 1, 2, 3, 4, 5, 31, 32, 65] {
                let spans: Vec<usize> = (0..n).map(|i| [1, 3, 1, 2][i % 4]).collect();
                let total = spans.iter().sum::<usize>();
                let mut edges = vec![0; total];
                let mut bands = Vec::new();
                let mut first = 0;
                for &span in &spans {
                    let dst = total - first - span;
                    for j in 0..span {
                        edges[dst + j] = (9 << bits) | (bias + 3 * (first + j) as u32);
                    }
                    first += span;
                    bands.push(Band::new(first as u32, dst as u32, 9));
                }
                for letter in [0, 37, 255] {
                    let cursors = std::array::from_fn(|i| if i > letter { n } else { 0 });
                    for lo in bias.saturating_sub(2)..=bias + 3 * total as u32 + 1 {
                        for delta in [0, 1, 2, 3, 7, 16, 63, 439] {
                            let hi = lo + delta;
                            meta.reset();
                            meta.ret_start =
                                std::array::from_fn(|i| if i <= letter { lo } else { hi });
                            recover(&bands, &cursors, bits, &edges, &mut meta);
                            let want: Vec<_> = bands
                                .iter()
                                .zip(&spans)
                                .filter_map(|(b, &n)| {
                                    let i = b.dst() as usize;
                                    let y0 = edges[i] & ((1 << bits) - 1);
                                    let y1 = edges[i + n - 1] & ((1 << bits) - 1);
                                    (lo < hi && y0 < hi && y1 >= lo).then_some((
                                        b.dst(),
                                        n as u32,
                                        y0,
                                        y1,
                                    ))
                                })
                                .collect();
                            let got: Vec<_> = meta
                                .aa_bands
                                .iter()
                                .map(|b| (b.dst, b.span, b.y_first, b.y_last))
                                .collect();
                            assert_eq!(want, got);
                            for (i, &p) in meta.aa_band_starts.iter().enumerate() {
                                assert_eq!(p as usize, if i > letter { want.len() } else { 0 });
                            }
                            visits += 1;
                        }
                    }
                }
            }
        }
        assert!(visits > 30_000);
    }
}
