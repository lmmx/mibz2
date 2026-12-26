// Comparisons are on the original retained ranks, never on edited words.
struct Prefix<'a> {
    edges: &'a [u32],
    lens: &'a [u8],
    inline: &'a [[u8; INLINE]],
    spelling: &'a [u8],
    bits: u32,
    mask: u32,
}

impl Prefix<'_> {
    #[inline(always)]
    fn outside(y: u32, lo: u32) -> i32 {
        if y < lo {
            -1
        } else {
            1
        }
    }

    // Called only when the first letter agrees. A nonliteral word
    // spells at least two bytes and has an actual second letter.
    #[inline(never)]
    fn dictionary<const K: usize>(&self, e: u32, a: u8, lo: u32, hi: u32) -> i32 {
        let w = word_slice(e >> self.bits, self.lens, self.inline, self.spelling);
        let b = i32::from(w[1]) - i32::from(a);
        if K == 2 || b != 0 {
            b
        } else if w.len() > 2 {
            i32::from(w[2]) - i32::from(a)
        } else {
            let y = e & self.mask;
            i32::from(y >= hi) - i32::from(y < lo)
        }
    }

    #[inline(always)]
    fn compare<const K: usize>(&self, y: u32, a: u8, lo: u32, hi: u32) -> i32 {
        if y.wrapping_sub(lo) >= hi - lo {
            return Self::outside(y, lo);
        }
        let e = self.edges[y as usize];
        if e >> self.bits >= 256 {
            return self.dictionary::<K>(e, a, lo, hi);
        }
        let v = e & self.mask;
        if K == 2 {
            return i32::from(v >= hi) - i32::from(v < lo);
        }
        if v.wrapping_sub(lo) >= hi - lo {
            return Self::outside(v, lo);
        }
        let e = self.edges[v as usize];
        if e >> self.bits >= 256 {
            return self.dictionary::<2>(e, a, lo, hi);
        }
        let t = e & self.mask;
        i32::from(t >= hi) - i32::from(t < lo)
    }

    #[inline(always)]
    fn segment<const K: usize>(
        &self,
        a: u8,
        lo: u32,
        hi: u32,
        len: usize,
        at: impl Fn(usize) -> u32,
        hits: &mut Vec<Hit>,
    ) -> Option<bool> {
        debug_assert!(len > 0);
        let last = len - 1;
        let tail = at(last);
        let end = self.compare::<K>(tail, a, lo, hi);
        if end < 0 {
            return Some(false);
        }
        // Best is the smallest known index with nonnegative comparison.
        // Carry both the order and actual rank from its probe.
        let (mut best, mut y, mut order) = (last, tail, end);
        if last != 0 {
            let first = at(0);
            let start = self.compare::<K>(first, a, lo, hi);
            if start > 0 {
                return Some(true);
            }
            if start == 0 {
                (best, y, order) = (0, first, start);
            } else {
                let mut l = 1;
                while l < best {
                    let mid = (l + best) / 2;
                    let rank = at(mid);
                    let sign = self.compare::<K>(rank, a, lo, hi);
                    if sign < 0 {
                        l = mid + 1;
                    } else {
                        (best, y, order) = (mid, rank, sign);
                    }
                }
            }
        }
        while order == 0 {
            if hits.len() >= 4096 {
                return None;
            }
            hits.push(locate_at(
                y,
                K,
                a,
                self.edges,
                self.bits,
                self.mask,
                self.lens,
                self.inline,
                self.spelling,
            ));
            if best == last {
                return Some(false);
            }
            best += 1;
            if best == last {
                (y, order) = (tail, end);
            } else {
                y = at(best);
                order = self.compare::<K>(y, a, lo, hi);
            }
        }
        Some(true)
    }

    #[inline]
    fn find(
        &self,
        queues: super::outq::PrefixQueues<'_>,
        starts: &[u32; 257],
        suffix: &[SuffixBand],
        hits: &mut Vec<Hit>,
    ) -> Option<()> {
        for a in 0..256 {
            let lo = starts[a];
            let hi = starts[a + 1];
            if lo == hi || queues.thin[a] == 0 {
                continue;
            }
            queues.visit(a, lo, hi, |bytes, high| {
                let at = |i: usize| {
                    let off = 2 * i;
                    high | u32::from(u16::from_le_bytes([bytes[off], bytes[off + 1]]))
                };
                self.segment::<3>(a as u8, lo, hi, bytes.len() / 2, at, hits)
            })?;
        }
        for &sb in suffix {
            let a = sb.a;
            let lo = starts[a as usize];
            let hi = starts[a as usize + 1];
            let slice = &self.edges[sb.dst as usize..(sb.dst + sb.span) as usize];
            if lo < hi {
                let at = |i: usize| slice[i] & self.mask;
                self.segment::<2>(a, lo, hi, slice.len(), at, hits)?;
                if sb.max_j >= 3 {
                    emit_band_range_hits(
                        sb.dst,
                        sb.span,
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
            if sb.max_j >= 4 {
                for &edge in slice {
                    if hits.len() >= 4096 {
                        return None;
                    }
                    hits.push(locate_at(
                        edge & self.mask,
                        0,
                        a,
                        self.edges,
                        self.bits,
                        self.mask,
                        self.lens,
                        self.inline,
                        self.spelling,
                    ));
                }
            }
        }
        Some(())
    }
}
