    // Experimental strict suffix rotation. Calls stop before equality, at a
    // full turn, or when outside work or room for another rule runs out.
    #[inline(always)]
    fn rotate_strict<const S: usize>(
        &mut self,
        winner: u32, mut wide: u32,
        tail: u32, mut d: u32,
        left: &mut u32, taken: &mut usize,
    ) {
        let fixed = self.word(winner);
        let mut id = tail;
        loop {
            assert!(d > 0 && d <= *left);
            let variable = self.word(id);
            let word = if S == 0 {
                self.join(variable, fixed)
            } else {
                self.join(fixed, variable)
            };
            self.set_word(id, word);
            *left -= d;
            *taken += 1;
            wide -= d;
            let prev = L::prev(self.a, id, S);
            if prev == winner {
                // A full turn leaves the links untouched.
                break;
            }
            let next_width = self.width(prev);
            if next_width >= wide || *left == 0 || self.top + RULE > self.a.len() {
                let head = L::next(self.a, winner, S);
                L::set_next(self.a, winner, S, id);
                L::set_prev(self.a, id, S, winner);
                L::set_next(self.a, tail, S, head);
                L::set_prev(self.a, head, S, tail);
                L::set_next(self.a, prev, S, 0);
                L::set_prev(self.a, 0, S, prev);
                break;
            }
            id = prev;
            d = next_width;
        }
        self.set_width(winner, wide);
    }

