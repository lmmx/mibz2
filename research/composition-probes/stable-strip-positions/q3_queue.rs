// Borrow the already complete rank queues. Only the direct front passes
// this view, before any write to the used-chunk prefix of the work area.
#[derive(Clone, Copy)]
pub(super) struct PrefixQueues<'a> {
    pub(super) out: &'a [u8],
    pub(super) spill: &'a Spill,
    pub(super) heads: &'a Heads,
    pub(super) thin: &'a [u32; 256],
}

#[forbid(unsafe_code)]
impl PrefixQueues<'_> {
    // Each callback sees exactly one nonempty portion of a physical
    // chunk within a single relevant epoch. True ends this byte's search.
    #[inline(always)]
    pub(super) fn visit(
        &self,
        a: usize,
        lo: u32,
        hi: u32,
        mut test: impl FnMut(&[u8], u32) -> Option<bool>,
    ) -> Option<()> {
        debug_assert!(lo < hi);
        let cuts = &self.spill.cuts;
        let mut epoch = (lo >> 16) as usize;
        let last = ((hi - 1) >> 16) as usize;
        let mut read = if epoch == 0 {
            0
        } else {
            cuts[epoch - 1][a] as usize
        };
        let end = cuts.get(last).map_or(self.thin[a], |row| row[a]) as usize;
        if read == end {
            return Some(());
        }
        let mut id = self.heads.heads[a] as usize;
        for _ in 0..read / CHUNK {
            id = self.spill.next[id] as usize;
        }
        let mut offset = read % CHUNK;
        while read < end {
            let cut = if epoch == last {
                end
            } else {
                cuts[epoch][a] as usize
            };
            while read < cut {
                let n = (cut - read).min(CHUNK - offset);
                // The direct front refuses before taking an overflow chunk.
                // In particular id is always a physical, in-buffer index.
                debug_assert!(id < self.heads.in_out as usize);
                let start = 2 * (id * STRIDE + offset);
                if test(&self.out[start..start + 2 * n], (epoch as u32) << 16)? {
                    return Some(());
                }
                read += n;
                offset += n;
                if offset == CHUNK && read < end {
                    id = self.spill.next[id] as usize;
                    offset = 0;
                }
            }
            epoch += 1;
        }
        Some(())
    }
}
