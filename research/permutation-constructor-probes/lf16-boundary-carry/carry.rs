// The entire record belongs to the source tile of its first row. The
// histogram becomes a table of local emission cursors after directory setup.
const HIST: usize = 32 * 256;
const SEAM: usize = PAGES - 2;
const _: () = assert!(TILE == 32768 && PAGES == 512 && WORDS >= 900000 + 7);
const _: () = assert!((TILE + 126 + 256 * 127) / 128 == SEAM);

#[inline(always)]
fn index(q: usize, rec: u16) -> usize {
    ((q >> 7) & 0x1f00) | usize::from(rec >> 8)
}

impl Pages {
    // CHECK accepts raw records and checks their lengths. The in-reader
    // instantiation uses the exact trusted Runs contract of runs::fill.
    // Both charge the histogram, per-byte count check and all seam repairs.
    #[inline(never)]
    pub(crate) fn carry<const CHECK: bool>(
        &mut self,
        n: usize,
        counts: &[u32; 256],
        records: &[u16],
    ) -> bool {
        self.n = 0;
        if n == 0 || n > 900000 {
            return false;
        }
        let mut slots = [0_u16; HIST];
        let mut q = 0;
        for &r in records {
            let len = r & 255;
            if CHECK && (len.wrapping_sub(1) >= 127 || q + usize::from(len) > n) {
                return false;
            }
            slots[index(q, r)] += len;
            q += usize::from(len);
        }
        if q != n {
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
        let tiles = n.div_ceil(TILE);
        let mut overhang = [0_u8; 32];
        let mut end = 0_usize;
        for (t, group) in slots.chunks_exact_mut(256).take(tiles).enumerate() {
            let dir = &mut self.base[t * PAGES..][..PAGES];
            let mut free = 0;
            for (slot, next) in group.iter_mut().zip(current.iter_mut()) {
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
                end += usize::from(k);
            }
            debug_assert!(free <= SEAM);
            let excess = end - n.min((t + 1) * TILE);
            debug_assert!(excess <= 126);
            overhang[t + 1] = excess as u8;
        }
        if current != target {
            return false;
        }

        let words = self.words.as_mut_slice();
        q = 0;
        for &r in records {
            let slot = &mut slots[index(q, r)];
            let v = *slot;
            let width = r & 255;
            *slot = v + width;
            put_eight(&mut words[q..q + 8], v);
            if width > 8 {
                emit(&mut words[q + 8..], v + 8, usize::from(width - 8));
            }
            q += usize::from(width);
        }
        for (t, &count) in overhang.iter().enumerate().take(tiles).skip(1) {
            if count == 0 {
                continue;
            }
            // These rows were given codes belonging to tile t-1. The
            // entire prefix comes from ONE record, including across a
            // page change, so only its first decoded entry is needed.
            let q = t * TILE;
            let v = words[q];
            let b = self.base[(t - 1) * PAGES + usize::from(v >> 7)];
            let start = (SEAM << 7) as u16;
            self.base[t * PAGES + SEAM] =
                b.wrapping_add(u32::from(v)).wrapping_sub(u32::from(start));
            for (i, word) in words[q..q + usize::from(count)].iter_mut().enumerate() {
                *word = start + i as u16;
            }
        }
        self.n = n;
        true
    }
}
