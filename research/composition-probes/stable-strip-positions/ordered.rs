// Stock diagnostic in open.rs after all direct queue reads. No replacement wire.
fn count_ordered(o: &Kernel, r: &crate::runs::ranks::Ranks, start: &[usize; 256], bits: u32) {
    let mask = (1 << bits) - 1;
    let meta = &o.rle_meta;
    let mut n = [0usize; 11];
    let (mut k, mut i) = (0u32, 0);
    for a in 0..256 {
        let count = r.thin.0[a] as usize;
        let end = start.get(a + 1).copied().unwrap_or(o.bands.len());
        let (lo, hi) = (meta.ret_start[a], meta.ret_start[a+1]);
        let mut prev = None;
        let mut first = u32::MAX;
        let before = k;
        assert_eq!(i, meta.aa_band_starts[a] as usize);
        for b in &o.bands[start[a]..end] {
            let dst = b.dst();
            let span = b.end() - k;
            assert!(span > 0);
            let e = &o.edges[dst as usize..(dst + span) as usize];
            let left = e[0] & mask;
            first = first.min(left);
            for &edge in e {
                let y = edge & mask;
                assert!(y < r.m && prev.map_or(true, |p| p < y));
                assert_eq!(edge >> bits, b.code());
                prev = Some(y);
            }
            let right = prev.unwrap();
            if lo < hi {
                n[0] += 1;
                if right >= lo && left < hi {
                    let ab = &meta.aa_bands[i];
                    assert_eq!((ab.dst, ab.span, ab.y_first, ab.y_last), (dst, span, left, right));
                    i += 1;
                }
            }
            k = b.end();
            n[1] += usize::from(span >= 8);
            n[2] += usize::from(span < 4);
        }
        assert_eq!(k - before, count as u32);
        assert_eq!(i, meta.aa_band_starts[a+1] as usize);
        if count > 0 {
            n[3] += 1;
            n[4] += count.div_ceil(1008);
            if lo < hi {
                n[5] += 1;
                let depth = (32 - (hi-lo).leading_zeros()) as usize;
                n[6] += 4 * depth;
                if prev.unwrap() >= lo && first < hi {
                    n[7] += 1;
                    n[8] += 4 * depth;
                }
                if meta.aa_band_starts[a] < meta.aa_band_starts[a+1] {
                    n[9] += 1;
                    n[10] += 4 * depth;
                }
            }
        }
    }
    assert_eq!(i, meta.aa_bands.len());
    assert_eq!(r.m, k);
    print!("{}\t{}\t{}\t{}\t{}\t{}", r.m, o.bands.len(), i,
        meta.aa_bands.capacity(), meta.suffix_bands.len(), meta.interior_bands.len());
    for v in n {
        print!("\t{v}");
    }
}
