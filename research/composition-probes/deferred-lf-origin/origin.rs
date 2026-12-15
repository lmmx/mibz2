// A provisional directory entry has bits 31..24 = letter, even when
// the cursor's low 16 bits exceed the occurrence count. BIAS pays
// that borrow. It is removed together with the final C adjustment.
const BIAS: u32 = 1 << 16;

struct Sink<'a> {
    tile: Tile<'a>,
    rest: std::slice::ChunksExactMut<'a, u32>,
    current: [u32; 256],
    end: usize,
    max: usize,
}
impl<'a> Sink<'a> {
    fn new(table: &'a mut [u32], max: usize) -> Self {
        let mut rest = table.chunks_exact_mut(PAGES);
        let current = std::array::from_fn(|c| ((c as u32) << 24) + BIAS);
        let tile = Tile::begin(rest.next().unwrap(), &current);
        Self {
            tile,
            rest,
            current,
            end: max.min(TILE),
            max,
        }
    }

    #[cold]
    #[inline(never)]
    fn advance(&mut self) -> Result<(), crate::ErrorKind> {
        if self.end == self.max {
            return Err(crate::ErrorKind::BlockTooLong);
        }
        self.tile.finish_in_place(&mut self.current);
        self.tile = Tile::begin(self.rest.next().unwrap(), &self.current);
        self.end = (self.end + TILE).min(self.max);
        Ok(())
    }

    #[inline(always)]
    fn put(&mut self, n: usize, c: u8, words: &mut [u16]) -> Result<(), crate::ErrorKind> {
        if n >= self.end {
            self.advance()?;
        }
        words[n] = self.tile.literal(c);
        Ok(())
    }
    #[cold]
    #[inline(never)]
    fn copies(
        &mut self,
        at: usize,
        next: usize,
        c: u8,
        words: &mut [u16],
    ) -> Result<(), crate::ErrorKind> {
        for index in at..next {
            self.put(index, c, words)?;
        }
        Ok(())
    }
    fn finish(mut self) -> [u32; 256] {
        self.tile.finish_in_place(&mut self.current);
        let mut prefix = 0u32;
        self.current.map(|v| {
            let diff = prefix.wrapping_sub(BIAS);
            prefix += (v & 0x00ff_ffff) - BIAS;
            diff
        })
    }
}
impl Tile<'_> {
    fn finish_in_place(&mut self, current: &mut [u32; 256]) {
        for (dst, &v) in current.iter_mut().zip(&self.cursor) {
            *dst = self.dir[(v >> 7) as usize].wrapping_add(v as u32);
        }
        self.dir[511] = 0;
    }
}
impl Pages {
    #[inline(never)]
    pub(crate) fn direct(
        &mut self,
        b: &crate::block::CompactSymbols,
    ) -> Result<usize, crate::ErrorKind> {
        assert!(b.max_len <= 900000);
        self.n = 0;
        self.words.resize(WORDS, 0);
        self.base.resize(BASES, 0);
        let mut sink = Sink::new(&mut self.base, b.max_len);
        assert!(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2"));
        // SAFETY: the two target features are checked just above.
        let n = unsafe {
            dated::direct(
                &b.seq_to_unseq,
                b.max_len,
                &b.syms.bytes,
                &b.syms.pos256,
                &mut self.words,
                &mut sink,
            )
        }?;
        let offsets = sink.finish();
        for slot in &mut self.base[..n.div_ceil(TILE) * PAGES] {
            *slot = slot.wrapping_add(offsets[(*slot >> 24) as usize]);
        }
        self.n = n;
        Ok(n)
    }
}
