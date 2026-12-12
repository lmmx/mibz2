// Inserted inside the scratch kernel's outq.
impl Spill {
    pub(super) fn cuts(&self) -> &[[u32; 256]] {
        &self.cuts
    }
}
impl<'a, const C: usize, const STRIDE: usize> ReaderOf<'a, C, STRIDE> {
    #[inline(always)]
    pub(super) fn consult(&mut self, dst: &mut [u16], names: &[u16]) {
        let mut left = dst;
        while !left.is_empty() {
            if self.st.cur.is_empty() {
                let st = self.st;
                self.st = cursor_refill::<C, STRIDE>(
                    self.out,
                    self.spill,
                    self.in_out,
                    self.a,
                    st.id,
                    st.at_end,
                    st.read_end,
                    st.epoch,
                    st.cut,
                );
            }
            let k = left.len().min(self.st.cur.len() / 2);
            let (buf, rest) = left.split_at_mut(k);
            let (bytes, rem) = self.st.cur.split_at(k * 2);
            let base = (self.st.epoch * EPOCH) as usize;
            let row = &names[base..base + EPOCH as usize];
            for (z, t) in buf.iter_mut().zip(bytes.chunks_exact(2)) {
                *z = row[(u16::from_le_bytes([t[0], t[1]]) as usize) & (EPOCH as usize - 1)];
            }
            self.st.cur = rem;
            left = rest;
        }
    }
}
