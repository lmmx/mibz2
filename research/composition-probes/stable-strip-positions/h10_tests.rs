impl Example {
    fn compare(
        &self,
        stock: &mut Kernel,
        test: &mut Kernel,
        work: &mut [u8],
        collect: bool,
        too_wide: bool,
    ) -> (bool, bool) {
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
        let order = test.induced_hints(
            &self.strips,
            self.n,
            self.m,
            &self.thin,
            &self.thick,
            &mut after,
            work,
        );
        if too_wide {
            assert!(order.is_none() && before.spirals && cursor.is_some());
        }
        let direct = order.is_some();
        let actual = match order {
            Some(v) => Some(v),
            None => {
                test.edges[..3 * ns].copy_from_slice(&self.strips);
                test.induced_rank_edges(
                    ns,
                    self.n,
                    self.m,
                    &self.thin,
                    &self.thick,
                    &mut after,
                    work,
                )
            }
        };
        assert_eq!(
            cursor.is_some(),
            actual.is_some(),
            "ns {ns} n {} m {}",
            self.n,
            self.m
        );
        if let (Some(x), Some(y)) = (cursor, actual) {
            let start = |k: &Kernel, i: usize| if i == 0 { 0 } else { k.bands[i - 1].end() };
            for a in 0..256 {
                assert_eq!(start(stock, x[a]), start(test, y[a]));
            }
            let mut prev = stock.bands.iter();
            let mut pos = 0;
            for b in test.bands.iter() {
                let begin = pos;
                assert!(pos < b.end());
                while pos < b.end() {
                    let old = prev.next().unwrap();
                    assert_eq!(old.code(), b.code());
                    assert_eq!(old.dst(), b.dst() + (pos - begin));
                    assert!(pos < old.end() && old.end() <= b.end());
                    if b.code() >= 256 {
                        assert_eq!(old.end(), b.end());
                    }
                    pos = old.end();
                }
            }
            assert!(prev.next().is_none());
            assert_eq!(pos, self.m);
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
        }
        (actual.is_some(), direct)
    }
}

#[test]
fn separate_cycle_large_range_and_open_path() {
    let (mut stock, mut test) = (Kernel::default(), Kernel::default());
    let mut work = vec![0xcc; (1 << 19) + 32];
    let mut ex = Example::new();
    ex.push(1, false, 17);
    ex.push(0, false, 17);
    ex.push(2, true, 1);
    ex.pad();
    assert_eq!(
        ex.compare(&mut stock, &mut test, &mut work, true, false),
        (true, false)
    );
    for ns in [682, 683, 684, 21844] {
        let mut ex = Example::new();
        ex.push(0, true, 1);
        for _ in 0..ns {
            ex.push(0, false, 17);
            ex.push(0, true, 1);
        }
        let res = ex.compare(&mut stock, &mut test, &mut work, true, false);
        assert_eq!(res, (true, ns >= 683));
        if ns == 21844 {
            assert_eq!(3 * ns + 3, 65535);
        }
    }
    // With a final low byte, y_i = x_i + 1 at every high strip.
    // A non-maximal synthetic column exercises the guards even when
    // it could never be emitted by the release run detector.
    for ns in [683, 1200, 8190, 8191] {
        let mut ex = Example::new();
        for _ in 0..ns {
            ex.push(1, false, 1);
        }
        ex.push(0, true, 1);
        let mut got = Vec::new();
        for is_test in [false, true] {
            let mut k = Kernel::default();
            k.rle_meta.enabled = true;
            k.rle_meta.first = crate::open::starts(ex.rows);
            k.edges.resize(17 * ns + 12, u32::MAX);
            let mut s = Counts {
                n: ex.n as usize,
                retained: 1,
                thick: ns,
                ..Counts::default()
            };
            let ok = if is_test {
                k.induced_hints(&ex.strips, ex.n, 1, &ex.thin, &ex.thick, &mut s, &mut work)
            } else {
                k.edges[..3 * ns].copy_from_slice(&ex.strips);
                k.induced_rank_edges(ns, ex.n, 1, &ex.thin, &ex.thick, &mut s, &mut work)
            };
            got.push(ok.is_some());
            if ok.is_some() {
                assert_eq!(k.rle_meta.raw_mass, ns + 1);
                assert_eq!(k.bands.len(), 1);
                let w = super::super::super::long_word(
                    &k.inline16[k.bands[0].code() as usize],
                    &k.spelling,
                );
                assert_eq!(w.len(), ns + 1);
                assert!(w[..ns].iter().all(|&v| v == 1));
                assert_eq!(w[ns], 0);
            }
        }
        eprintln!("open path {ns}: stock/H10 {got:?}");
        assert_eq!(got[1], ns < 8191);
    }
}
