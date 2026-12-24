// A cut ends after the first whole record reaching the physical tile end.
// Count, assign and expand that one span before advancing the cut.
const SEAM: usize = PAGES - 2;
const _: () = assert!(TILE == 32768 && PAGES == 512 && WORDS >= 900000 + 7);
const _: () = assert!((TILE + 126 + 256 * 127) / 128 == SEAM);

impl Pages {
    #[inline(never)]
    pub(crate) fn cuts<const CHECK: bool>(
        &mut self,
        n: usize,
        counts: &[u32; 256],
        mut rest: &[u16],
    ) -> bool {
        self.n = 0;
        if n == 0 || n > 900000 {
            return false;
        }
        let mut current = [0_u32; 256];
        let mut target = [0_u32; 256];
        let mut total = 0_usize;
        for (c, &count) in counts.iter().enumerate() {
            let byte = (c as u32) << 24;
            current[c] = byte | total as u32;
            if count as usize > n - total {
                return false;
            }
            total += count as usize;
            target[c] = byte | total as u32;
        }
        if total != n {
            return false;
        }
        self.words.resize(WORDS, 0);
        self.base.resize(BASES, 0);
        let mut q = 0;
        for t in 0..n.div_ceil(TILE) {
            let bound = n.min((t + 1) * TILE);
            let begin = q;
            let mut slots = [0_u16; 256];
            let mut used = 0;
            if q < bound {
                for &r in rest {
                    let len = r & 255;
                    if CHECK && (len.wrapping_sub(1) >= 127 || q + usize::from(len) > n) {
                        return false;
                    }
                    slots[usize::from(r >> 8)] += len;
                    q += usize::from(len);
                    used += 1;
                    if q >= bound {
                        break;
                    }
                }
                if q < bound {
                    return false;
                }
            }
            let (span, tail) = rest.split_at(used);
            rest = tail;
            let dir = &mut self.base[t * PAGES..][..PAGES];
            let mut free = 0;
            for (slot, next) in slots.iter_mut().zip(current.iter_mut()) {
                let k = *slot;
                if k == 0 {
                    continue;
                }
                let first = (free << 7) as u16;
                *slot = first;
                let after = free + usize::from(k).div_ceil(128);
                dir[free..after].fill(next.wrapping_sub(u32::from(first)));
                free = after;
                *next += u32::from(k);
            }
            debug_assert!(free <= SEAM);
            let words = self.words.as_mut_slice();
            let mut at = begin;
            for &r in span {
                let slot = &mut slots[usize::from(r >> 8)];
                let v = *slot;
                let width = r & 255;
                *slot = v + width;
                put_eight(&mut words[at..at + 8], v);
                if width > 8 {
                    emit(&mut words[at + 8..], v + 8, usize::from(width - 8));
                }
                at += usize::from(width);
            }
            debug_assert_eq!(at, q);
            if q > bound {
                // The next tile cannot overwrite page 510. It can own
                // zero records when this overhang reaches the block end.
                debug_assert!(q - bound <= 126 && bound < n);
                let v = words[bound];
                let b = dir[usize::from(v >> 7)];
                let start = (SEAM << 7) as u16;
                self.base[(t + 1) * PAGES + SEAM] =
                    b.wrapping_add(u32::from(v)).wrapping_sub(u32::from(start));
                for (i, word) in words[bound..q].iter_mut().enumerate() {
                    *word = start + i as u16;
                }
            }
        }
        if !rest.is_empty() || q != n || current != target {
            return false;
        }
        self.n = n;
        true
    }
}
