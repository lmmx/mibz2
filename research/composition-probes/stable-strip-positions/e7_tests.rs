#[cfg(test)]
mod dual_arrival_tests {
    use super::*;

    struct Example {
        n: u32,
        m: u32,
        rows: [u32; 256],
        thin: [u32; 256],
        thick: [u32; 256],
        strips: Vec<u32>,
    }

    impl Example {
        fn new() -> Self {
            Self {
                n: 0,
                m: 0,
                rows: [0; 256],
                thin: [0; 256],
                thick: [0; 256],
                strips: Vec::new(),
            }
        }

        fn push(&mut self, c: usize, keep: bool, w: u32) {
            if keep {
                self.thin[c] += w;
                self.m += w;
            } else {
                self.strips
                    .extend([self.n, self.thin[c], (w << 8) | c as u32]);
                self.thick[c] += 1;
            }
            self.rows[c] += w;
            self.n += w;
        }

        fn pad(&mut self) {
            // Extend by an independent ordered high byte to meet the real
            // size guard, with a thick separator before its first gap.
            assert_eq!(self.rows[255], 0);
            while self.strips.len() < 615 || self.m < 20 * (self.strips.len() / 3) as u32 + 20 {
                self.push(255, false, 3);
                self.push(255, true, 128);
            }
            assert!(self.n <= 900000);
        }

        fn compare(
            &self,
            stock: &mut Kernel,
            test: &mut Kernel,
            work: &mut [u8],
            collect: bool,
            too_wide: bool,
        ) -> bool {
            let ns = self.strips.len() / 3;
            let mut before = Counts {
                n: self.n as usize,
                retained: self.m as usize,
                thick: ns,
                ..Counts::default()
            };
            let mut after = before;
            for k in [&mut *stock, &mut *test] {
                k.bands.clear();
                k.spelling.clear();
                k.rle_meta.enabled = collect;
                k.rle_meta.first = crate::open::starts(self.rows);
                k.elim_avx2 = crate::Kernels::detect().avx2;
                k.edges
                    .resize((17 * ns + 12).max(self.m as usize), u32::MAX);
            }
            stock.edges[..3 * ns].copy_from_slice(&self.strips);
            let cursor = stock.induced_rank_edges(
                ns,
                self.n,
                self.m,
                &self.thin,
                &self.thick,
                &mut before,
                work,
            );
            let got = test.induced_arrivals(
                &self.strips,
                self.n,
                self.m,
                &self.thin,
                &self.thick,
                &mut after,
                work,
            );
            if too_wide {
                assert!(got.is_none() && before.spirals && cursor.is_some());
                return false;
            }
            assert!(cursor == got, "cursor mismatch, n={}, m={}", self.n, self.m);
            if cursor.is_none() {
                return false;
            }
            assert_eq!(
                (before.steps, before.open_nodes),
                (after.steps, after.open_nodes)
            );
            assert_eq!(stock.bands.len(), test.bands.len());
            for (l, r) in stock.bands.iter().zip(&test.bands) {
                assert_eq!(l.0, r.0);
            }
            assert_eq!(stock.lens, test.lens);
            assert_eq!(stock.spelling, test.spelling);
            assert_eq!(stock.inline16.len(), test.inline16.len());
            for (code, &len) in stock.lens.iter().enumerate() {
                let width = (len as usize).min(16);
                assert_eq!(stock.inline16[code][..width], test.inline16[code][..width]);
            }
            let (l, r) = (&stock.rle_meta, &test.rle_meta);
            assert_eq!((l.valid, l.raw_mass), (r.valid, r.raw_mass));
            assert_eq!(l.ret_start, r.ret_start);
            assert!(l.aa_bands.is_empty() && r.aa_bands.is_empty());
            assert_eq!(l.suffix_bands.len(), r.suffix_bands.len());
            assert_eq!(l.interior_bands.len(), r.interior_bands.len());
            for (l, r) in l.suffix_bands.iter().zip(&r.suffix_bands) {
                assert_eq!((l.dst, l.span, l.a, l.max_j), (r.dst, r.span, r.a, r.max_j));
            }
            for (l, r) in l.interior_bands.iter().zip(&r.interior_bands) {
                assert_eq!((l.dst, l.span, l.code), (r.dst, r.span, r.code));
            }
            true
        }
    }

    #[test]
    fn compare_seals_and_failures() {
        let (mut stock, mut test) = (Kernel::default(), Kernel::default());
        let mut work = vec![0xa5u8; (1 << 19) + 32];
        let mut small = 0;
        for (alphabet, max_len) in [(2usize, 8u32), (3, 5)] {
            for n in 1..=max_len {
                for column in 0..alphabet.pow(n) {
                    for keep in 1..(1usize << n) {
                        let mut ex = Example::new();
                        let mut value = column;
                        for i in 0..n {
                            let c = [0, 113, 254][value % alphabet];
                            ex.push(c, keep & (1 << i) != 0, 1);
                            value /= alphabet;
                        }
                        ex.pad();
                        assert!(ex.compare(&mut stock, &mut test, &mut work, true, false));
                        small += 1;
                    }
                }
            }
        }
        let mut seed = 0x7b3a_8e79_a525_12d5_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        let (mut accepted, mut declined, mut longs) = (0, 0, 0);
        for index in 0..4000 {
            let mut ex = Example::new();
            let alphabet = [1, 2, 3, 5, 8, 32, 127, 255][index % 8];
            let count = 150 + next() % 850;
            for i in 0..count {
                let c = (next() % alphabet) as usize;
                let keep = i == count / 2 || next() % 100 < [7, 20, 50, 80][(index / 8) % 4];
                let width = 1 + (next() % if keep { 101 } else { 173 });
                ex.push(c, keep, width);
            }
            ex.pad();
            let room = match index % 7 {
                0 => 4095 + 32,
                1 | 2 => 4096 + 32,
                3 => 8192 + 32,
                _ => work.len(),
            };
            if ex.compare(
                &mut stock,
                &mut test,
                &mut work[..room],
                index % 13 != 0,
                false,
            ) {
                accepted += 1;
                if !test.spelling.is_empty() {
                    longs += 1;
                }
            } else {
                declined += 1;
            }
        }
        for width in [32767, 32768, 32769, 65535, 65536, 200000] {
            let mut ex = Example::new();
            ex.push(0, true, 2);
            ex.push(0, false, width);
            ex.pad();
            assert_eq!(
                ex.compare(&mut stock, &mut test, &mut work, true, width > 32768),
                width <= 32768
            );
        }
        assert!(accepted > 100 && declined > 100 && longs > 0);
        let events = slots::EVENTS.with(|x| x.get());
        assert!(events.iter().all(|&v| v > 0), "{events:?}");
        eprintln!("sealed {small} small, mixed {accepted} accepted ({longs} long), {declined} declined, six width checks; contacts {events:?}");
    }
}
