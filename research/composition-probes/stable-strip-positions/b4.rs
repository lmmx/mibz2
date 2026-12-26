// The pre-edit words in retained row order still spell sorted prefixes.
// A literal code is its own letter. All other words have length at least 2.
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
    fn first(&self, y: u32, a: u8) -> i32 {
        let code = self.edges[y as usize] >> self.bits;
        let value = if code < 256 {
            code as u8
        } else {
            word_slice(code, self.lens, self.inline, self.spelling)[0]
        };
        i32::from(value) - i32::from(a)
    }

    #[inline(never)]
    fn dictionary(&self, edge: u32, a: u8, k: usize) -> i32 {
        let code = edge >> self.bits;
        let w = word_slice(code, self.lens, self.inline, self.spelling);
        let x = i32::from(w[0]) - i32::from(a);
        if x != 0 || k == 1 {
            return x;
        }
        let z = i32::from(w[1]) - i32::from(a);
        if z != 0 || k == 2 {
            return z;
        }
        if w.len() == 2 {
            self.first(edge & self.mask, a)
        } else {
            i32::from(w[2]) - i32::from(a)
        }
    }

    #[inline(always)]
    fn compare<const K: usize>(&self, y: u32, a: u8) -> i32 {
        let edge = self.edges[y as usize];
        let code = edge >> self.bits;
        if code >= 256 {
            return self.dictionary(edge, a, K);
        }
        if K == 1 || code != u32::from(a) {
            return code as i32 - i32::from(a);
        }
        let second = self.edges[(edge & self.mask) as usize];
        let other = second >> self.bits;
        if other >= 256 {
            return self.dictionary(second, a, K - 1);
        }
        if K == 2 || other != u32::from(a) {
            return other as i32 - i32::from(a);
        }
        self.first(second & self.mask, a)
    }

    // A strict upper comparison proves every later rank is also outside.
    #[inline]
    fn search<const K: usize>(&self, slice: &[u32], a: u8, hits: &mut Vec<Hit>) -> Option<bool> {
        let last = slice.len() - 1;
        let end = self.compare::<K>(slice[last] & self.mask, a);
        if end < 0 {
            return Some(false);
        }
        let start = if last == 0 {
            end
        } else {
            self.compare::<K>(slice[0] & self.mask, a)
        };
        if start > 0 {
            return Some(true);
        }
        let mut i = 0;
        if start < 0 {
            i = 1;
            let mut h = last;
            while i < h {
                let mid = (i + h) / 2;
                if self.compare::<K>(slice[mid] & self.mask, a) < 0 {
                    i = mid + 1;
                } else {
                    h = mid;
                }
            }
        }
        while i <= last {
            let y = slice[i] & self.mask;
            let z = if i == 0 {
                start
            } else if i == last {
                end
            } else {
                self.compare::<K>(y, a)
            };
            if z != 0 {
                return Some(true);
            }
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
            i += 1;
        }
        Some(false)
    }

    #[inline]
    fn find(
        &self,
        bands: &[super::Band],
        starts: &[u32; 257],
        suffix: &[SuffixBand],
        hits: &mut Vec<Hit>,
    ) -> Option<()> {
        let span = |j: usize| {
            let b = bands[j];
            let before = if j == 0 { 0 } else { bands[j - 1].end() };
            let d = b.dst() as usize;
            &self.edges[d..d + (b.end() - before) as usize]
        };
        for a in 0..256 {
            let mut l = starts[a] as usize;
            let stop = starts[a + 1] as usize;
            let mut h = stop;
            while l < h {
                let mid = (l + h) / 2;
                let s = span(mid);
                if self.compare::<3>(s[s.len() - 1] & self.mask, a as u8) < 0 {
                    l = mid + 1;
                } else {
                    h = mid;
                }
            }
            while l < stop {
                if self.search::<3>(span(l), a as u8, hits)? {
                    break;
                }
                l += 1;
            }
        }
        for &sb in suffix {
            let s = &self.edges[sb.dst as usize..(sb.dst + sb.span) as usize];
            self.search::<2>(s, sb.a, hits)?;
            if sb.max_j >= 3 {
                self.search::<1>(s, sb.a, hits)?;
            }
            if sb.max_j >= 4 {
                for &e in s {
                    if hits.len() >= 4096 {
                        return None;
                    }
                    hits.push(locate_at(
                        e & self.mask,
                        0,
                        sb.a,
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
