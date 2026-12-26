// Verification build only. Exercise the literal predicate independently
// of dictionary validity, then the real speller with a valid dictionary.
pub(super) fn batch_edges() {
    for lane in 0..8 {
        let mut a = [0u8; 16];
        for i in 0..8 {
            a[2 * i] = (i * 197 + 83) as u8;
            a[2 * i + 1] = 2;
        }
        for word in 0..=u16::MAX {
            a[2 * lane..2 * lane + 2].copy_from_slice(&word.to_le_bytes());
            let expected = (word >> 8 == 2).then(|| std::array::from_fn(|i| a[i * 2]));
            assert_eq!(literals(&a), expected, "lane {lane}, code {word}");
        }
    }

    let mut p = Program::default();
    let mut builder = crate::open::sq_layout::Layout::default();
    assert!(builder.begin(1, &mut p.slots, &mut p.widths));
    let mut insert = |byte, n| {
        let id = builder.insert([byte; INLINE], n, &mut p.slots, &mut p.widths);
        u16::try_from(id).unwrap()
    };
    let empty = insert(0x51, 0);
    let edited = insert(0x7e, 1);
    let wide = insert(0x31, 16);
    assert_eq!((empty >> 8, edited >> 8, wide >> 9), (1, 3, 16));
    p.sq_packed = builder.packed;
    p.sq_high = HEAD;

    let start = 61_440;
    let mut space = vec![0xa5; VIEW + 2 * 64];
    let mut actions = [Action::default(); MAX_MARKS];
    let mut used = 0;
    let mut check = |codes: &[u16], align: usize| {
        let raw: Vec<_> = codes.iter().flat_map(|x| x.to_le_bytes()).collect();
        let mut expected = Vec::new();
        for &x in codes {
            let i = x as usize;
            expected.extend_from_slice(&p.slots[i][..p.widths[i] as usize]);
        }
        let at = align + start;
        space[at - 1..align + VIEW + 1].fill(0xa5);
        let got = page(
            &p,
            &raw,
            &mut space[align..align + VIEW],
            start,
            start,
            &mut actions,
            &mut used,
        );
        assert_eq!(got, Some(start + expected.len()));
        assert_eq!(&space[at..at + expected.len()], &expected[..]);
        assert_eq!((space[at - 1], space[align + VIEW], used), (0xa5, 0xa5, 0));
        assert!(space[at + expected.len() + 15..align + VIEW + 1]
            .iter()
            .all(|b| *b == 0xa5));
    };
    let mut codes: Vec<_> = (512..768).collect();
    for align in 0..64 {
        for n in 1..=256 {
            check(&codes[..n], align);
        }
        for i in 0..16 {
            for replacement in [empty, edited, wide] {
                codes[i] = replacement;
                check(&codes, align);
            }
            codes[i] = 512 + i as u16;
        }
        check(&[wide; 256], align);
    }

    // Exact event counts on two consecutive groups and at the high
    // endpoint. The observer is active only on this thread.
    crate::sq::begin();
    check(&codes[..16], 0);
    let row = crate::sq::end();
    let count = match PROBE {
        0 => 0,
        1 => 2,
        2 => 1,
        _ => unreachable!(),
    };
    for key in ["literal_copies", "literal_probes"] {
        assert_eq!(row.get(key).copied().unwrap_or(0), count);
    }
    for raw in [&[0u8; 15][..], &[0; 514][..], &[255; 16][..]] {
        assert!(page(
            &p,
            raw,
            &mut space[..VIEW],
            start,
            start,
            &mut actions,
            &mut used
        )
        .is_none());
    }
    assert!(page(
        &p,
        &[],
        &mut space[..VIEW],
        start,
        start + 1,
        &mut actions,
        &mut used
    )
    .is_none());
    assert_eq!(used, 0);
}
