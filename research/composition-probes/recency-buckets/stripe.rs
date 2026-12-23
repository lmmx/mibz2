    // Only on a sixteen-literal stripe. Nothing can trigger a row rebase,
    // a run or a 256 patch before the last byte of the group.
    #[inline(always)]
    fn stripe(
        &mut self,
        src: &[u8; 16],
        dst: &mut [std::mem::MaybeUninit<u8>],
        counts: &mut [u32; 256],
    ) {
        debug_assert_eq!(self.ticker & 15, 0);
        let base = self.base;
        let mut ends = self.ends;
        let mut head = self.head;
        for (s, out) in src.iter().zip(dst) {
            let rank = *s - 1;
            // SAFETY: every target supports AVX2. Integer vectors and byte
            // arrays have identical bit validity and widths in each cast.
            unsafe {
                let before = ends;
                let inc = _mm256_cmpgt_epi8(_mm256_set1_epi8((rank ^ 128) as i8), before);
                ends = _mm256_sub_epi8(before, inc);
                let j = (_mm256_movemask_epi8(inc).trailing_ones() as usize) & 31;
                let end = if cfg!(issue = "h") {
                    let word =
                        _mm256_permutevar8x32_epi32(before, _mm256_set1_epi32((j >> 2) as i32));
                    (_mm_cvtsi128_si32(_mm256_castsi256_si128(word)) as u32)
                        .wrapping_shr((j * 8) as u32) as u8
                } else {
                    lanes(before)[j]
                };
                let pos = (rank.wrapping_sub(end).wrapping_sub(1) & 15) as usize;
                let part = &mut self.slots[(base + j) & 31];
                let next = part[pos];
                let mask = std::mem::transmute::<[u8; 16], __m128i>(SHIFTS[pos]);
                let v = std::mem::transmute::<[u8; 16], __m128i>(*part);
                *part = std::mem::transmute::<__m128i, [u8; 16]>(_mm_shuffle_epi8(v, mask));
                let front = (lanes(ends)[0].wrapping_neg() & 15) as usize;
                self.slots[base & 31][front] = head;
                head = next;
                counts[head as usize] += 1;
                out.write(head);
            }
        }
        self.head = head;
        self.ends = ends;
        self.ticker += 15;
        self.advance();
    }
