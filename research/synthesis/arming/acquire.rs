impl<'a, const C: usize, const STRIDE: usize> ReaderOf<'a, C, STRIDE> {
    #[inline(always)]
    pub(super) fn extend_packets(
        &mut self,
        book: &mut super::packet::Book,
        mut dst: usize,
        mut left: usize,
        w: u32,
    ) {
        while left != 0 {
            if self.st.cur.is_empty() {
                self.st = cursor_refill::<C, STRIDE>(
                    self.out,
                    self.spill,
                    self.in_out,
                    self.a,
                    self.st.id,
                    self.st.at_end,
                    self.st.read_end,
                    self.st.epoch,
                    self.st.cut,
                );
            }
            let take = left.min(self.st.cur.len() / 2);
            let (src, rest) = self.st.cur.split_at(take * 2);
            self.st.cur = rest;
            book.put(dst, src, (self.st.epoch as usize) << 16, w);
            dst += take;
            left -= take;
        }
    }
}
