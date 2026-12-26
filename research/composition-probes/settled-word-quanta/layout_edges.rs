// Included only in the exactness build. Use the real editor including
// its first-four-byte guard, multiple-row changes and rollback.
pub(super) fn check() {
    for extra in [7, 90] {
        for suffix in [8190usize, 8191, 8192] {
            test_capacity(extra, suffix);
        }
    }
}

fn test_capacity(extra: u8, suffix: usize) {
    let mut o = Kernel::default();
    let m = 96usize;
    let n = m + 10;
    let bits = 18;
    let stop = 16383usize;
    o.rle_meta.valid = true;
    o.rle_meta.raw_mass = n;
    for b in 0..256 {
        let mut x = [0; 16];
        x[0] = b as u8;
        o.inline16.push(x);
        o.lens.push(1);
    }
    let mut x = [0; 16];
    x[..6].copy_from_slice(&[b'R', b'R', b'R', b'R', extra, b'@']);
    o.inline16.push(x);
    o.lens.push(6);
    o.spelling = vec![b'M'; 17];
    o.inline16
        .extend(std::iter::repeat(super::long_slot(0, 17)).take(suffix));
    o.lens.resize(o.inline16.len(), LONG);
    o.bands.push(Band::new(12, 10, 256));
    o.rle_meta.interior_bands.push(InteriorBand {
        dst: 10,
        span: 2,
        code: 256,
    });
    let dense = o.lens.len();
    o.rle_meta.layout.assign(
        stop,
        &mut o.inline16,
        &mut o.lens,
        &mut o.bands,
        &mut o.rle_meta.interior_bands,
    );
    let sparse = STRIPES && suffix == 8190;
    if sparse {
        assert_eq!(o.lens.len(), stop - 1);
        assert_eq!(o.rle_meta.layout.first, SLOTS);
    } else {
        // The conservative sealed-size bound can reject the sparse
        // representation even though the underlying code space fits.
        assert_eq!(o.lens.len(), dense);
        if STRIPES {
            assert_eq!(o.rle_meta.layout.first, 0);
        }
    }
    let token = o.bands[0].code();
    assert_eq!(token, o.rle_meta.interior_bands[0].code);
    for i in 0..m {
        let id = if (10..=11).contains(&i) { token } else { 81 };
        o.edges.push((id << bits) | ((i + 1) % m) as u32);
    }
    let before = (
        o.inline16.clone(),
        o.lens.clone(),
        o.spelling.clone(),
        o.edges.clone(),
    );
    let result = edit(&mut o, n, m, 0, bits);
    if extra == 7 {
        assert_eq!(result, Some(n + 12));
        assert_eq!(o.lens.len(), dense + 2);
        assert_eq!(o.edges[10] >> bits, dense as u32);
        assert_eq!(o.edges[11] >> bits, (dense + 1) as u32);
        for row in 10..12 {
            let idx = (o.edges[row] >> bits) as usize;
            assert_eq!(o.lens[idx], 12);
            assert_eq!(&o.inline16[idx][..12], b"RRRRRRRRRRR@");
        }
        if sparse {
            assert_eq!(o.rle_meta.layout.first, 0);
        }
    } else {
        assert!(result.is_none());
        assert_eq!(o.bands[0].code(), token);
        assert_eq!(o.rle_meta.interior_bands[0].code, token);
        assert_eq!(before, (o.inline16, o.lens, o.spelling, o.edges));
    }
}

// Convert a synthetic valid dictionary and its deliberately non-production
// page layout to exercise the exact same assignment as a real seal.
pub(super) fn synthetic(slots: &mut Vec<Slot>, widths: &mut Vec<u8>) -> (usize, Vec<u8>, Vec<u16>) {
    let mut l = Layout::default();
    l.assign(65535, slots, widths, &mut [], &mut []);
    assert!(l.first > 0);
    for i in 0..256 {
        assert_eq!(l.forward[i], i as u16);
    }
    if STRIPES {
        assert_eq!(l.packed.len(), PACKED);
    }
    (l.first, l.packed, l.forward)
}
