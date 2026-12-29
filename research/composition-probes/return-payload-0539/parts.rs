impl<'a, const C: usize, const S: usize> ReaderOf<'a, C, S> {
    #[inline(always)]
    pub(super) fn parts(&mut self, mut n: usize, mut visit: impl FnMut(&[u8], u32)) {
        while n > 0 {
            if self.st.cur.is_empty() {
                let s = &self.st;
                self.st = cursor_refill::<C, S>(
                    self.out,
                    self.spill,
                    self.in_out,
                    self.a,
                    s.id,
                    s.at_end,
                    s.read_end,
                    s.epoch,
                    s.cut,
                );
            }
            let l = n.min(self.st.cur.len() / 2);
            let (p, q) = self.st.cur.split_at(2 * l);
            self.st.cur = q;
            visit(p, self.st.epoch << 16);
            n -= l;
        }
    }
}
