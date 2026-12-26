// Observer only. Feed synthetic dictionaries through the same cursor,
// actual stop test, editor, retry and group paths. The input includes
// non-production page arrangements and a dictionary above native stop.
impl Layout {
    fn assign(
        &mut self,
        stop: usize,
        slots: &mut Vec<Slot>,
        widths: &mut Vec<u8>,
        bands: &mut [Band],
        interior: &mut [InteriorBand],
    ) {
        let old = std::mem::take(slots);
        let tags = std::mem::take(widths);
        assert_eq!(old.len(), tags.len());
        assert!(self.begin(1, slots, widths));
        let mut wire: Vec<_> = (512..768u16).collect();
        for (&slot, &w) in old[256..].iter().zip(&tags[256..]) {
            let t = if w == LONG {
                let i = slots.len() as u16;
                slots.push(slot);
                widths.push(w);
                i
            } else {
                self.insert(slot, w, slots, widths) as u16
            };
            wire.push(t);
        }
        translate(&wire, bands, interior);
        self.finish(stop, slots, widths, bands, interior);
        if self.first > 0 {
            self.forward = wire;
        } else {
            assert_eq!(*slots, old);
            assert_eq!(*widths, tags);
        }
    }
}

fn exact_classes() {
    let mut l = Layout::default();
    let mut s = vec![];
    let mut t = vec![];
    assert!(!l.begin(65535 - 256 - SLOTS + 1, &mut s, &mut t));
    assert!(l.begin(65535 - 256 - SLOTS, &mut s, &mut t));
    let mut correct = Vec::new();
    for w in 2..=16usize {
        for i in 0..=508 / w.div_ceil(4) {
            let v = [(w + 113 * i) as u8; 16];
            let at = l.insert(v, w as u8, &mut s, &mut t) as usize;
            assert_eq!(at, w * 512 + i * w.div_ceil(4));
            correct.push((at, w, v));
        }
        assert!(l.place(&[0; 16], w as u8).is_none());
    }
    for (at, w, v) in correct {
        assert_eq!(s[at], v);
        assert_eq!(t[at] as usize, w);
        assert_eq!(&l.packed[at * 4..at * 4 + w], &v[..w]);
    }
    // Recovery must preserve a repeated LONG and raw literal as
    // well as assignments in reverse width order.
    assert!(l.begin(64, &mut s, &mut t));
    let a = l.insert([0x61; 16], 13, &mut s, &mut t);
    let b = t.len() as u32;
    s.push(super::long_slot(0, 60));
    t.push(LONG);
    let c = l.insert([0x63; 16], 2, &mut s, &mut t);
    let mut bands: Vec<_> = [530, a, b, c, b, 513]
        .into_iter()
        .enumerate()
        .map(|(i, k)| Band::new((i + 1) as u32, i as u32, k))
        .collect();
    let mut interior = vec![InteriorBand {
        code: b,
        dst: 2,
        span: 1,
    }];
    l.finish(SLOTS, &mut s, &mut t, &mut bands, &mut interior);
    assert_eq!(l.first, 0);
    assert_eq!(t.len(), 259);
    assert_eq!(&t[256..], &[13, LONG, 2]);
    assert_eq!(
        bands.iter().map(|b| b.code()).collect::<Vec<_>>(),
        [18, 256, 257, 258, 257, 1]
    );
    assert_eq!(interior[0].code, 257);
}

// Included only in the exactness build. Use the real editor including
// its first-four-byte guard, multiple-row changes and rollback.
pub(super) fn check() {
    exact_classes();
    for (extra, prior) in [(0, 0), (7, 0), (25, 0), (7, 169), (7, 170)] {
        test_return(extra, prior);
    }
    empty_edits();
    for extra in [7, 90] {
        for suffix in [7678usize, 7679, 7680] {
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
    for k in 0..suffix {
        o.bands.push(Band::new(
            (13 + k) as u32,
            (12 + k) as u32,
            (257 + k) as u32,
        ));
    }
    let dense = o.lens.len();
    o.rle_meta.layout.assign(
        stop,
        &mut o.inline16,
        &mut o.lens,
        &mut o.bands,
        &mut o.rle_meta.interior_bands,
    );
    let sparse = suffix <= 7679;
    if sparse {
        assert_eq!(o.lens.len(), SLOTS + suffix);
        assert_eq!(o.rle_meta.layout.first, SLOTS);
    } else {
        // Reconstruct before wiring if the exact sparse size exceeds stop.
        assert_eq!(o.lens.len(), dense);
        if STRIPES {
            assert_eq!(o.rle_meta.layout.first, 0);
        }
    }
    let token = o.bands[0].code();
    assert_eq!(token, o.rle_meta.interior_bands[0].code);
    for i in 0..m {
        let id = if (10..=11).contains(&i) {
            token
        } else if sparse {
            512 + 81
        } else {
            81
        };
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
        assert_eq!(l.forward[i], 512 + i as u16);
        assert_eq!(slots[i][0], i as u8);
        assert_eq!(widths[i], 1);
        assert_eq!(slots[512 + i][0], i as u8);
        assert_eq!(widths[512 + i], 1);
    }
    if STRIPES {
        assert_eq!(l.packed.len(), PACKED);
    }
    (if l.certified { l.first } else { 0 }, l.packed, l.forward)
}

fn test_return(extra: u8, prior: usize) {
    let mut o = Kernel::default();
    let m = 96;
    let n = m + 10;
    let bits = 18;
    let stop = 16383;
    o.rle_meta.valid = true;
    o.rle_meta.raw_mass = n;
    for i in 0..256 {
        let mut x = [0; 16];
        x[0] = i as u8;
        o.inline16.push(x);
        o.lens.push(1);
    }
    let mut x = [0; 16];
    x[..6].copy_from_slice(&[b'R', b'R', b'R', b'R', extra, b'@']);
    o.inline16.push(x);
    o.lens.push(6);
    for _ in 0..prior {
        o.inline16.push([b'Z'; 16]);
        o.lens.push(12);
    }
    o.bands.push(Band::new(12, 10, 256));
    o.rle_meta.interior_bands.push(InteriorBand {
        dst: 10,
        span: 2,
        code: 256,
    });
    o.rle_meta.layout.assign(
        stop,
        &mut o.inline16,
        &mut o.lens,
        &mut o.bands,
        &mut o.rle_meta.interior_bands,
    );
    let token = o.bands[0].code();
    let before = o.lens.len();
    for i in 0..m {
        let code = if (10..=11).contains(&i) {
            token
        } else {
            512 + 81
        };
        o.edges.push((code << bits) | ((i + 1) % m) as u32);
    }
    let end = edit(&mut o, n, m, 0, bits);
    assert_eq!(end, Some(n - 2 + 2 * extra as usize));
    assert_eq!(o.lens.len(), before + 2);
    assert_eq!(o.rle_meta.layout.certified, prior == 0);
    let len = 5 + extra as usize;
    let mut expected = vec![b'R'; len - 1];
    expected.push(b'@');
    for row in 10..=11 {
        assert_eq!(o.edges[row] & 0x3ffff, (row + 1) as u32);
        let id = (o.edges[row] >> bits) as usize;
        let present = if o.lens[id] == LONG {
            super::long_word(&o.inline16[id], &o.spelling)
        } else {
            &o.inline16[id][..o.lens[id] as usize]
        };
        assert_eq!(present, expected);
        if len > 16 {
            assert!(id >= SLOTS);
        } else if prior == 0 || (prior == 169 && row == 10) {
            assert_eq!(id >> 9, len);
            assert_eq!(&o.rle_meta.layout.packed[4 * id..4 * id + len], expected);
        } else {
            assert!(id >= SLOTS);
        }
    }
}

fn empty_edits() {
    // The all-zero class may be larger than its available ordinal
    // count. Check aliasing only after the reversion point.
    let mut l = Layout::default();
    let mut s = vec![[0u8; INLINE]; 256];
    for (i, x) in s.iter_mut().enumerate() {
        x[0] = i as u8;
    }
    let mut tags = vec![1; 256];
    l.assign(16383, &mut s, &mut tags, &mut [], &mut []);
    let mut changes = Vec::new();
    let mut e = Vec::new();
    for i in 0..1024usize {
        let id = s.len() as u32;
        s.push([0; INLINE]);
        tags.push(0);
        e.push((id << 18) | i as u32);
        changes.push((i, (512 << 18) | i as u32));
    }
    l.redirect(18, &mut e, &mut s, &mut tags, &changes);
    assert!(l.certified);
    assert_eq!(tags[256], 0);
    for (i, edge) in e.into_iter().enumerate() {
        assert_eq!(edge, (256 << 18) | i as u32);
    }
    for i in 0..256 {
        assert_eq!(s[i][0], i as u8);
        assert_eq!(tags[i], 1);
    }
}
