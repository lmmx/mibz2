// Census only. Only the unmodified, live candidate goes on to capture.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    fn check_dictionary(&self, base: &Self, m: usize) {
        assert_eq!(self.edges[..m], base.edges[..m]);
        assert_eq!(self.lens, base.lens);
        assert_eq!(self.inline16.len(), self.lens.len());
        assert_eq!(base.inline16.len(), self.lens.len());
        assert_eq!(self.spelling, base.spelling);
        for (code, &length) in self.lens.iter().enumerate() {
            let n = if length == LONG {
                INLINE
            } else {
                length as usize
            };
            assert_eq!(self.inline16[code][..n], base.inline16[code][..n]);
        }
    }

    fn check_hints(&self, mut base: Self, n: usize, m: usize, root: u32, bits: u32) {
        let (x, y) = (&self.rle_meta, &base.rle_meta);
        assert!(x.valid && y.valid);
        assert_eq!(x.first, y.first);
        assert_eq!(x.raw_mass, y.raw_mass);
        assert_eq!(x.ret_start, y.ret_start);
        assert_eq!(x.aa_band_starts, y.aa_band_starts);
        assert_eq!(x.aa_bands, y.aa_bands);
        assert_eq!(x.suffix_bands, y.suffix_bands);
        assert_eq!(x.interior_bands, y.interior_bands);
        self.check_dictionary(&base, m);

        // A candidate band has to consume one or more complete original
        // bands with a single translation. Only literal neighbours may fuse.
        let mut prior = base.bands.iter();
        let mut k = 0;
        for &b in &self.bands {
            let start = k;
            while k < b.end() {
                let old = *prior.next().unwrap();
                assert_eq!(old.code(), b.code());
                assert_eq!(old.dst(), b.dst() + (k - start));
                assert!(k < old.end() && old.end() <= b.end());
                if b.code() >= 256 {
                    assert_eq!(old.end(), b.end());
                    assert_eq!(start, k);
                }
                k = old.end();
            }
            assert!(start < k);
        }
        assert_eq!(k as usize, m);
        assert!(prior.next().is_none());
        assert!(self.predecessor.is_none() && self.extra.is_empty());
        let mut copy = Self {
            edges: self.edges[..m].to_vec(),
            lens: self.lens.clone(),
            spelling: self.spelling.clone(),
            inline16: self.inline16.clone(),
            rle_meta: x.clone(),
            ..Self::default()
        };
        base.rle_meta.enabled = false;
        copy.rle_meta.enabled = false;
        let expected = interval_rle::edited_length(&mut base, n, m, root, bits);
        let actual = interval_rle::edited_length(&mut copy, n, m, root, bits);
        assert_eq!(actual, expected);
        assert_eq!(copy.rle_meta.hits, base.rle_meta.hits);
        copy.check_dictionary(&base, m);
        eprintln!(
            "CHECK {m} {} {} {} {}",
            base.bands.len(),
            self.bands.len(),
            actual.unwrap_or_default(),
            copy.rle_meta.hits.len()
        );
    }
}
