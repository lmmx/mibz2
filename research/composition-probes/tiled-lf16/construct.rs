// Direct construction into the two arrays. No LF32 or expanded
// intermediate column is needed on the run-record route.
struct Tile<'a> {
    dir: &'a mut [u32],
    cursor: [u16; 256],
    free: usize,
}

impl<'a> Tile<'a> {
    fn begin(dir: &'a mut [u32], current: &[u32; 256]) -> Self {
        let cursor = std::array::from_fn(|c| (c as u16) << 7);
        for (c, b) in dir[..256].iter_mut().enumerate() {
            *b = current[c].wrapping_sub(u32::from(cursor[c]));
        }
        Self {
            dir,
            cursor,
            free: 256,
        }
    }
    fn finish(self, current: &mut [u32; 256]) {
        for (dst, v) in current.iter_mut().zip(self.cursor) {
            *dst = self.dir[(v >> 7) as usize].wrapping_add(u32::from(v));
        }
        // If the final source word exhausted page 256, the new
        // empty cursor may have used tag 511. Free it for anchors.
        self.dir[511] = 0;
    }

    // One spare page per 128 consumed occurrences of a letter.
    // At most 256 such completions per tile. Tag 511 can become a
    // cursor only after consuming all 32,768 source rows.
    #[inline(always)]
    fn spill(&mut self, c: usize, end: u16) -> u16 {
        let start = (self.free << 7) as u16;
        let old = ((end >> 7) - 1) as usize;
        let seam = end & !127;
        self.dir[self.free] = self.dir[old]
            .wrapping_add(u32::from(seam))
            .wrapping_sub(u32::from(start));
        self.free += 1;
        self.cursor[c] = start + (end & 127);
        start
    }

    #[inline(always)]
    fn literal(&mut self, c: u8) -> u16 {
        let k = c as usize;
        let v = self.cursor[k];
        let end = v + 1;
        if end & 127 == 0 {
            self.spill(k, end);
        } else {
            self.cursor[k] = end;
        }
        v
    }
    #[inline(always)]
    fn run(&mut self, c: usize, len: usize, words: &mut [u16]) {
        let v = self.cursor[c];
        let end = v + len as u16;
        if (end ^ v) & 128 == 0 {
            self.cursor[c] = end;
            emit(words, v, len);
        } else {
            let first = 128 - (v as usize & 127);
            let after = self.spill(c, end);
            emit(words, v, first);
            if len > first {
                emit(&mut words[first..], after, len - first);
            }
        }
    }
}

// Unconditional eight-code writes overlap the next record, as in
// runs::fill. The buffer has more than seven spare words. The final
// unused words are never reachable via a valid LF link.
#[inline(always)]
fn emit(words: &mut [u16], v: u16, len: usize) {
    let mut at = 0;
    loop {
        let seq: [u16; 8] = std::array::from_fn(|j| v.wrapping_add((at + j) as u16));
        words[at..at + 8].copy_from_slice(&seq);
        at += 8;
        if at >= len {
            break;
        }
    }
}

impl Pages {
    pub(crate) fn construct(&mut self, n: usize, counts: &[u32; 256], source: Input<'_>) -> bool {
        self.n = 0;
        if !(131072..=900_000).contains(&n) {
            return false;
        }
        let mut current = [0; 256];
        let mut target = [0; 256];
        let mut p = 0usize;
        for (c, &k) in counts.iter().enumerate() {
            let high = (c as u32) << 24;
            current[c] = high | p as u32;
            p += k as usize;
            if p > n {
                return false;
            }
            target[c] = high | p as u32;
        }
        if p != n {
            return false;
        }
        self.words.resize(WORDS, 0);
        self.base.resize(BASES, 0);
        match source {
            Input::Column(ll) => {
                if ll.len() != n {
                    return false;
                }
                for (j, src) in ll.chunks(TILE).enumerate() {
                    let mut tile = Tile::begin(&mut self.base[j * PAGES..][..PAGES], &current);
                    let dst = &mut self.words[j * TILE..][..src.len()];
                    for (v, &c) in dst.iter_mut().zip(src) {
                        *v = tile.literal(c);
                    }
                    tile.finish(&mut current);
                }
            }
            Input::Runs(records) => {
                let mut dir = self.base.chunks_exact_mut(PAGES);
                let mut tile = Tile::begin(dir.next().unwrap(), &current);
                let mut end = TILE;
                let mut q = 0;
                for &r in records {
                    let c = (r >> 8) as usize;
                    let mut len = (r & 255) as usize;
                    if len == 0 || len > 127 || q + len > n {
                        return false;
                    }
                    if q + len > end {
                        let left = end - q;
                        if left > 0 {
                            tile.run(c, left, &mut self.words[q..]);
                            len -= left;
                        }
                        tile.finish(&mut current);
                        tile = Tile::begin(dir.next().unwrap(), &current);
                        q = end;
                        end += TILE;
                    }
                    tile.run(c, len, &mut self.words[q..]);
                    q += len;
                }
                if q != n {
                    return false;
                }
                tile.finish(&mut current);
            }
        }
        if target != current {
            return false;
        }
        self.n = n;
        true
    }
    pub(crate) fn matches(&self, t: &[u32]) -> bool {
        self.n == t.len() && t.iter().enumerate().all(|(i, &w)| self.read(i as u32) == w)
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Input<'a> {
    Runs(&'a [u16]),
    Column(&'a [u8]),
}
