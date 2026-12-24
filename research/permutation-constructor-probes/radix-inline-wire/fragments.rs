//! Safe extraction of each original queue fragment across a band.
//! The cursor update is wire_fwd_slow's, with a callback in place of its fill.
#![forbid(unsafe_code)]
use super::{cursor_refill, ReaderOf};

impl<'a, const C: usize, const STRIDE: usize> ReaderOf<'a, C, STRIDE> {
    #[inline(always)]
    pub(in crate::open) fn fragments(&mut self, mut span: usize, mut f: impl FnMut(&[u8], u32)) {
        while span > 0 {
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
            let take = span.min(self.st.cur.len() / 2);
            assert!(take > 0);
            let (src, rest) = self.st.cur.split_at(2 * take);
            f(src, self.st.epoch << 16);
            self.st.cur = rest;
            span -= take;
        }
    }
}
