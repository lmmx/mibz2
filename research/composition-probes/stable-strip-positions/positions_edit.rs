// The unconsumed packets always form a prefix. swap_remove brings a
// finished hit (if any) back into the consumed slot without shifting
// or reordering any still-pending element.
impl Prefix<'_> {
    #[inline(never)]
    fn positions(
        &self,
        bands: &[super::Band],
        starts: &[u32; 257],
        hits: &mut Vec<Hit>,
    ) -> Option<()> {
        for i in (0..hits.len()).rev() {
            let item = hits.swap_remove(i);
            let mut k = item.row;
            let stop = k + (item.j >> 16);
            let tag = item.j & 65535;
            let a = item.letter;
            let mut current = bands.partition_point(|b| b.end() <= k);
            let mut begin = if current == 0 {
                0
            } else {
                bands[current - 1].end()
            };
            while k < stop {
                let b = bands[current];
                let end = stop.min(b.end());
                let dst = b.dst() + (k - begin);
                let length = end - k;
                let range = dst as usize..(dst + length) as usize;
                if tag > 2 {
                    let w = word_slice(b.code(), self.lens, self.inline, self.spelling);
                    let j = w.len() as u32 - (tag - 2);
                    debug_assert!(j >= 4 && (j as usize) < w.len());
                    for row in dst..dst + length {
                        hits.push(Hit { row, j, letter: a });
                    }
                } else if tag == 0 {
                    for &e in &self.edges[range] {
                        hits.push(Hit {
                            row: e & self.mask,
                            j: 0,
                            letter: a,
                        });
                    }
                } else {
                    let lo = starts[a as usize];
                    let hi = starts[a as usize + 1];
                    if lo < hi {
                        if tag == 2 {
                            let q = &self.edges[range];
                            self.segment::<2>(a, lo, hi, q.len(), |i| q[i] & self.mask, hits)?;
                        } else {
                            emit_band_range_hits(
                                dst,
                                length,
                                lo,
                                hi,
                                1,
                                a,
                                self.edges,
                                self.bits,
                                self.mask,
                                self.lens,
                                self.inline,
                                self.spelling,
                                hits,
                            );
                        }
                    }
                }
                begin = end;
                k = end;
                current += 1;
            }
        }
        // Every nonempty original packet emits at most its own width.
        debug_assert!(hits.len() < 4096);
        Some(())
    }
}
