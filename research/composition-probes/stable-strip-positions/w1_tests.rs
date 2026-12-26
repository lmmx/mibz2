// Standalone property test in the interval_rle test export. Run both real
// monomorphisations on the same complete partition before and after editing.
#[cfg(test)]
mod ordered_query_tests {
    #![forbid(unsafe_code)]
    use super::*;
    use crate::open::Band;

    fn state(
        column: &[u8],
        partition: usize,
        reverse: bool,
        suffix: bool,
        ordered: bool,
    ) -> Kernel {
        let mut o = Kernel::default();
        o.rle_meta.valid = true;
        let m = column.len() as u32;
        o.edges.resize(column.len(), u32::MAX);
        for c in 0..=255u8 {
            let mut word = [0; INLINE];
            word[0] = c;
            o.inline16.push(word);
            o.lens.push(1);
        }
        let mut queue = [const { Vec::new() }; 256];
        for (y, &c) in column.iter().enumerate() {
            queue[c as usize].push(y as u32);
        }
        let mut k = 0u32;
        for (a, ranks) in queue.iter().enumerate() {
            let lo = k;
            let hi = k + ranks.len() as u32;
            o.rle_meta.ret_start[a] = lo;
            o.rle_meta.aa_band_starts[a] = if ordered {
                o.bands.len() as u32
            } else {
                o.rle_meta.aa_bands.len() as u32
            };
            let mut pos = 0;
            while pos < ranks.len() {
                let want = match partition {
                    0 => 1,
                    1 => ranks.len(),
                    n => (pos * 3 + a * 17 + n) % 13 + 1,
                };
                let end = (pos + want).min(ranks.len());
                let span = (end - pos) as u32;
                let dst = if reverse { m - k - span } else { k };
                let width = if suffix {
                    1 + (a + pos + partition) % 4
                } else {
                    1
                };
                let code = if width > 1 {
                    let id = o.lens.len() as u32;
                    o.inline16.push([a as u8; INLINE]);
                    o.lens.push(width as u8);
                    o.rle_meta.suffix_bands.push(SuffixBand {
                        dst,
                        span,
                        a: a as u8,
                        max_j: width as u8,
                    });
                    id
                } else {
                    a as u32
                };
                for (d, &y) in ranks[pos..end].iter().enumerate() {
                    o.edges[dst as usize + d] = code << 8 | y;
                }
                o.rle_meta.raw_mass += span as usize * width;
                k += span;
                o.bands.push(Band::new(k, dst, code));
                if !ordered && ranks[pos] < hi && ranks[end - 1] >= lo {
                    o.rle_meta.aa_bands.push(AaBand {
                        dst,
                        span,
                        y_first: ranks[pos],
                        y_last: ranks[end - 1],
                    });
                }
                pos = end;
            }
        }
        o.rle_meta.ret_start[256] = k;
        o.rle_meta.aa_band_starts[256] = if ordered {
            o.bands.len() as u32
        } else {
            o.rle_meta.aa_bands.len() as u32
        };
        assert_eq!(k, m);
        assert!(o.edges.iter().all(|&v| v != u32::MAX));
        o
    }

    #[test]
    fn compare_intersections_and_complete_edits() {
        let mut accept = 0;
        let mut decline = 0;
        let mut hits = 0;
        let mut changes = 0;
        for (alphabet, length) in [(2usize, 9usize), (3, 6)] {
            for seed in 0..alphabet.pow(length as u32) {
                // Exercise every small string in a length that fits a real edit.
                // Introducing other values leaves missing and singleton buckets.
                let column: Vec<_> = (0..96 + seed % 65)
                    .map(|i| {
                        if i % 47 == 0 {
                            255
                        } else if i % 19 == 0 {
                            (i % 128 + 32) as u8
                        } else {
                            (seed / alphabet.pow((i % length) as u32) % alphabet) as u8
                        }
                    })
                    .collect();
                for partition in [0, 1, 2 + seed % 13] {
                    for (reverse, suffix) in
                        [(false, false), (true, false), (false, true), (true, true)]
                    {
                        let mut a = state(&column, partition, reverse, suffix, false);
                        let mut b = state(&column, partition, reverse, suffix, true);
                        let m = column.len();
                        let n = a.rle_meta.raw_mass;
                        let root = (seed % m) as u32;
                        let old = edited_length::<false>(&mut a, n, m, root, 8);
                        let new = edited_length::<true>(&mut b, n, m, root, 8);
                        assert_eq!(old, new, "seed {seed}, part {partition}");
                        assert_eq!(a.rle_meta.hits, b.rle_meta.hits);
                        assert_eq!(a.rle_meta.revert, b.rle_meta.revert);
                        assert_eq!(a.edges, b.edges);
                        assert_eq!(a.lens, b.lens);
                        assert_eq!(a.inline16, b.inline16);
                        assert_eq!(a.spelling, b.spelling);
                        hits += a.rle_meta.hits.len();
                        if let Some(end) = old {
                            accept += 1;
                            changes += usize::from(end != n);
                        } else {
                            decline += 1;
                        }
                    }
                }
            }
        }
        eprintln!("query cases {} accepted {accept} declined {decline} hits {hits} changed-length {changes}",accept+decline);
        assert!(accept > 0 && decline > 0 && hits > 0 && changes > 0);
    }
}
