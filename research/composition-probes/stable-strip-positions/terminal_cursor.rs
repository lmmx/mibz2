// Physical cursor in GLOBAL top coordinates. The first stop is the
// earlier of the byte's next epoch cut and the chunk end.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[derive(Clone, Copy)]
pub(super) struct Position {
    head: u32,
    base: u32,
    chunk_end: u32,
    cut: u32,
    pub(super) stop: u32,
    pub(super) bias: u32,
    pub(super) high: u32,
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Heads {
    #[inline(always)]
    pub(super) fn order_space(&self, m: u32) -> Option<usize> {
        if CHUNK != 1008
            || STRIDE != 1024
            || self.used_chunks > self.in_out
            || self.used_chunks > 1024
        {
            return None;
        }
        Some(255 + self.used_chunks as usize + 256 * (((m - 1) >> 16) as usize))
    }
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Position {
    #[inline(always)]
    fn next_cut(spill: &Spill, base: u32, a: usize, high: u32) -> u32 {
        spill
            .cuts
            .get((high >> 16) as usize)
            .map_or(u32::MAX, |c| base + c[a])
    }

    #[inline(always)]
    pub(super) fn first(heads: &Heads, spill: &Spill, a: usize, k: u32) -> Self {
        let head = heads.heads[a];
        let mut high = 0;
        let mut cut = Self::next_cut(spill, k, a, 0);
        while cut == k {
            high += 65536;
            cut = Self::next_cut(spill, k, a, high);
        }
        let chunk_end = k + 1008;
        Self {
            head,
            base: k,
            chunk_end,
            cut,
            stop: cut.min(chunk_end),
            bias: (head << 10).wrapping_sub(k),
            high,
        }
    }

    #[inline(always)]
    pub(super) fn advance(&mut self, spill: &Spill, a: usize, k: u32) {
        debug_assert_eq!(self.stop, k);
        while self.cut == k {
            self.high += 65536;
            self.cut = Self::next_cut(spill, self.base, a, self.high);
        }
        if k == self.chunk_end {
            self.head = spill.next[self.head as usize];
            self.chunk_end += 1008;
            self.bias = (self.head << 10).wrapping_sub(k);
        }
        self.stop = self.chunk_end.min(self.cut);
        debug_assert!(self.stop > k);
    }
}
