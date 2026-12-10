    /// A certified run of at least two distinct strict losers. The scalar join
    /// is unchanged; only active-side links and winner width are deferred.
    #[inline(never)]
    fn strict_range<const SIDE: usize>(
        &mut self,
        winner: u32,
        first: u32,
        mut remainder: u32,
        left: &mut u32,
        taken: &mut usize,
    ) {
        let initial = remainder;
        let mut loser = first;
        let last;
        let next;
        let mut cuts = 0;
        loop {
            let width = self.width(loser);
            assert!(width > 0 && width < remainder && width <= *left - (initial - remainder));
            let word = if SIDE == 1 {
                self.join(self.word(winner), self.word(loser))
            } else {
                self.join(self.word(loser), self.word(winner))
            };
            self.set_word(loser, word);
            remainder -= width;
            cuts += 1;
            let p = Narrow::prev(self.a, loser, SIDE);
            if p == winner || self.width(p) >= remainder {
                last = loser;
                next = p;
                break;
            }
            loser = p;
        }
        if next != winner {
            // Original order: w r ... p f ... l 0. Final: w f ... l r ... p 0.
            // f != l by admission. Only p=r can alias among these destinations.
            let wi = winner as usize * 4 + SIDE;
            let li = first as usize * 4 + SIDE;
            let fi = last as usize * 4 + SIDE;
            let pi = next as usize * 4 + SIDE;
            let r = self.a[wi] >> 16;
            let ri = r as usize * 4 + SIDE;
            self.a[SIDE] = (self.a[SIDE] & 0xffff0000) | next;
            self.a[fi] = (self.a[fi] & 0xffff0000) | winner;
            self.a[li] = (self.a[li] & 0xffff) | (r << 16);
            self.a[wi] = (self.a[wi] & 0xffff) | (last << 16);
            if next == r {
                self.a[pi] = first;
            } else {
                self.a[pi] &= 0xffff;
                self.a[ri] = (self.a[ri] & 0xffff0000) | first;
            }
        }
        self.set_width(winner, remainder);
        *left -= initial - remainder;
        *taken += cuts;
    }

