// Tests in the disposable source tree only.
#[cfg(test)]
mod rank_prefix_tests {
    #![forbid(unsafe_code)]
    use super::*;

    fn scalar(w: &[u8]) -> u8 {
        let suffix = w
            .iter()
            .rev()
            .take_while(|c| **c == w[w.len() - 1])
            .take(4)
            .count() as u8;
        let found = w.windows(5).any(|x| x[..4].iter().all(|v| *v == x[0]));
        suffix | (u8::from(found) << 3)
    }

    fn verify(w: &[u8]) {
        let want = scalar(w);
        assert_eq!(seal_flags(w), want);
        assert_eq!(
            super::super::super::interval_rle::scan_long_word_flags(w),
            want
        );
        let (&end, base) = w.split_last().unwrap();
        assert_eq!(long_hash(w), long_hash_tape_plus_byte(base, end));
    }

    #[test]
    fn every_window_edge() {
        let mut cases = 0;
        for n in (17..=160).chain([255, 256, 257, 1007, 1008, 1009, 8190, 8191, 8192]) {
            let mut w: Vec<_> = (0..n).map(|i| (i % 101) as u8 + 1).collect();
            verify(&w);
            cases += 1;
            for i in 0..=n - 4 {
                if n > 2000 && i % 257 != 0 && i + 30 < n {
                    continue;
                }
                for a in [0, 128, 255] {
                    w[i..i + 4].fill(a);
                    assert_eq!(seal_flags(&w) & 8, if i + 4 < n { 8 } else { 0 });
                    verify(&w);
                    cases += 1;
                }
                for j in i..i + 4 {
                    w[j] = (j % 101) as u8 + 1;
                }
            }
            for i in 1..=8 {
                w[n - i..].fill(0);
                verify(&w);
                cases += 1;
            }
        }
        // Every equality pattern between the first 17 adjacent bytes,
        // with the final count present and absent in the same sample.
        for mask in 0u32..(1 << 16) {
            let mut w = [0u8; 20];
            for j in 0..16 {
                w[j + 1] = w[j] ^ (255 * u8::from(mask & (1 << j) != 0));
            }
            w[17..].copy_from_slice(&[254, 253, 252]);
            verify(&w[..17]);
            verify(&w);
            cases += 2;
        }
        eprintln!("seal scalar cases {cases}");
    }

    #[derive(Default, Clone, PartialEq, Eq, Debug)]
    struct Dict {
        table: Vec<u32>,
        codes: Vec<[u8; INLINE]>,
        lens: Vec<u8>,
        spelling: Vec<u8>,
    }

    impl Dict {
        fn original(&mut self, w: &[u8]) -> (u32, u8) {
            let start = self.spelling.len();
            self.spelling.extend_from_slice(w);
            let index = long_hash(w) as usize & self.table.len().wrapping_sub(1);
            let packed = self.table.get(index).copied().unwrap_or(0);
            let old = (packed & 65535) as usize;
            if old != 0
                && self.lens[old] == LONG
                && super::super::super::long_word(&self.codes[old], &self.spelling) == w
            {
                self.spelling.truncate(start);
                return (old as u32, (packed >> 16) as u8);
            }
            let id = self.lens.len() as u32;
            self.lens.push(LONG);
            self.codes.push(super::super::super::long_slot(
                start as u32,
                self.spelling.len() as u32,
            ));
            let flags = scalar(w);
            if id < 65536 && !self.table.is_empty() {
                self.table[index] = (u32::from(flags) << 16) | id;
            }
            (id, flags)
        }
    }

    #[test]
    fn collision_reuse_and_code_ceiling() {
        let mut cases = 0;
        let mut dup = 0;
        for table in [0, 1, 1024] {
            for start in [256, 65534, 65535, 65536, 65537] {
                let mut old = Dict {
                    table: vec![0; table],
                    codes: vec![[0; INLINE]; start],
                    lens: vec![1; start],
                    spelling: Vec::new(),
                };
                let mut new = old.clone();
                // Byte 11 of a 64-byte word is invisible to all hash samples.
                let mut w: Vec<_> = (0..64).collect();
                w[3..7].fill(254);
                w[61..64].fill(255);
                let h = long_hash(&w);
                for c in [17, 17, 0, 17, 17, 255, 0, 0] {
                    w[11] = c;
                    assert_eq!(long_hash(&w), h);
                    for t in [255, 240, 240, 255, 255] {
                        w[63] = t;
                        let want = old.original(&w);
                        let len = new.spelling.len();
                        let got = seal_long_parts(
                            &w[..63],
                            t,
                            &mut new.table,
                            &mut new.codes,
                            &mut new.lens,
                            &mut new.spelling,
                        );
                        assert_eq!(got, want);
                        assert_eq!(new, old);
                        dup += usize::from(len == new.spelling.len());
                        cases += 1;
                    }
                }
            }
        }
        assert!(dup > 0);
        eprintln!("seal collisions {cases} duplicate hits {dup}");
    }
}
