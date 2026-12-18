    #[inline(always)]
    fn guarded(&mut self, x: u32, y: u32) -> u32 {
        if x.max(y) >= (17 << 19) {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let live = x.min(y) != 0;
        let end = if live { p + m + n } else { p };
        if end > self.limit {
            return self.fail();
        }
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        let slot = &mut self.v[p..p + 2 * INLINE];
        slot[..INLINE].copy_from_slice(&u);
        slot[m..m + INLINE].copy_from_slice(&w);
        self.stop = end;
        if live { (((m + n) as u32) << 19) | p as u32 } else { x | y }
    }
