        let mask = (1u32 << bits) - 1;
        let cover = |o: &Kernel, a: usize| {
            let v = &o.rle_meta;
            let start = v.aa_band_starts[a] as usize;
            let stop = v.aa_band_starts[a + 1] as usize;
            let lo = v.ret_start[a];
            let hi = v.ret_start[a + 1];
            let mut selected = Vec::new();
            let mut last = None;
            for &band in &v.aa_bands[start..stop] {
                let first = band.dst as usize;
                let end = first + band.span as usize;
                assert!(first < end && end <= m);
                assert_eq!(band.y_first, o.edges[first] & mask);
                assert_eq!(band.y_last, o.edges[end - 1] & mask);
                assert!(lo < hi && band.y_last >= lo && band.y_first < hi);
                for row in first..end {
                    let rank = o.edges[row] & mask;
                    assert!(last.is_none_or(|v| rank > v));
                    last = Some(rank);
                    if (lo..hi).contains(&rank) {
                        selected.push((row, rank));
                    }
                }
            }
            selected
        };
        let mut actual_rows = 0;
        for a in 0..256 {
            let old = cover(&base, a);
            let got = cover(self, a);
            assert_eq!(old, got);
            actual_rows += got.len();
        }
        let changed = usize::from(x.aa_band_starts != y.aa_band_starts || x.aa_bands != y.aa_bands);
        eprintln!("COVER {changed} {} {} {actual_rows}", y.aa_bands.len(), x.aa_bands.len());
