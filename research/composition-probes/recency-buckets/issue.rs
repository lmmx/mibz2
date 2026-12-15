    #[inline(never)]
    fn pack(slots: &mut [[u8; 16]; 32], ends: __m256i) {
        let p = lanes(ends);
        // Every row is right aligned at its own cumulative end. Write oldest first.
        for j in (0..32).rev() {
            let at = 241 + (p[j] ^ 128) as usize;
            let a = slots[j];
            slots.as_flattened_mut()[at..at + 16].copy_from_slice(&a);
        }
    }
    #[inline(always)]
    fn advance(&mut self) {
        self.ticker = self.ticker.wrapping_add(1);
        if self.ticker & 15 == 0 {
            if self.ticker == 0 {
                Self::pack(&mut self.slots, self.ends);
                self.base = 15;
                self.ends = Self::empty();
            } else {
                self.base -= 1;
                let mut p = lanes(self.ends);
                p.copy_within(..31, 1);
                p[0] = 128;
                self.ends = union(p);
            }
        }
    }
    #[inline(always)]
    fn shift(&mut self, rank: u8) -> u8 {
        debug_assert!(rank > 0);
        // SAFETY: The probe requires AVX2. The masks fold only provably
        // zero bits of valid bucket indices. All arrays are fully initialised.
        unsafe {
            let before = self.ends;
            let r = _mm256_set1_epi8((rank ^ 128) as i8);
            let inc = _mm256_cmpgt_epi8(r, before);
            self.ends = _mm256_sub_epi8(before, inc);
            let j = (_mm256_movemask_epi8(inc).trailing_ones() as usize) & 31;
            let pos = if cfg!(issue = "c") {
                let v = _mm256_permutevar8x32_epi32(before, _mm256_set1_epi32((j >> 2) as i32));
                let x = (_mm_cvtsi128_si32(_mm256_castsi256_si128(v)) as u32)
                    .wrapping_shr((j * 8) as u32);
                (15 + rank as usize).wrapping_sub(x as usize) & 15
            } else if cfg!(issue = "d") {
                // The first non-incremented lane is the only live edge.
                let lo = _mm256_permute2x128_si256::<0x08>(inc, inc);
                let prev = _mm256_alignr_epi8::<15>(inc, lo);
                let prev = _mm256_or_si256(prev, _mm256_setr_epi64x(255, 0, 0, 0));
                let edge = _mm256_andnot_si256(inc, prev);
                let bits = _mm256_and_si256(_mm256_sub_epi8(before, r), edge);
                let sums = _mm256_sad_epu8(bits, _mm256_setzero_si256());
                let sum = _mm_add_epi32(
                    _mm256_extracti128_si256::<1>(sums),
                    _mm256_castsi256_si128(sums),
                );
                let a = _mm_add_epi32(sum, _mm_srli_si128::<8>(sum));
                (!_mm_cvtsi128_si32(a) as usize) & 15
            } else {
                (15 + rank as usize).wrapping_sub(lanes(before)[j] as usize) & 15
            };
            let part = &mut self.slots[(self.base + j) & 31];
            let next = part[pos];
            let mask = std::mem::transmute::<[u8; 16], __m128i>(SHIFTS[pos]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(*part);
            *part = std::mem::transmute::<__m128i, [u8; 16]>(_mm_shuffle_epi8(v, mask));
            let front = (0usize.wrapping_sub(lanes(self.ends)[0] as usize)) & 15;
            self.slots[self.base & 31][front] = self.head;
            self.head = next;
            self.advance();
            next
        }
    }
}
