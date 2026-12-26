// Observer only. Sparse dictionaries at and around the edit stop.
// Five edited rows contain six hits. Three rows can reuse aliases.
// The generated input drives the real editor and cold reconstruction.
fn near_stop(spare: usize, residual: u8, extra: u8) -> Kernel {
    let m = 96usize;
    let n = m + 22;
    let stop = 16_383;
    let mut o = Kernel::default();
    o.rle_meta.valid = true;
    o.rle_meta.raw_mass = n;
    o.inline16.extend(LITERALS);
    o.lens.resize(256, 1);
    let interior = [84, 84, 84, 84, 0, 85, 85, 85, 85, 2];
    for (i, bytes) in [&b"RRRR"[..], &[0, residual][..], &interior[..]]
        .into_iter()
        .enumerate()
    {
        let mut slot = [0; INLINE];
        slot[..bytes.len()].copy_from_slice(bytes);
        o.inline16.push(slot);
        o.lens.push(bytes.len() as u8);
        let row = [8, 33, 39][i];
        o.bands.push(Band::new(row + 1, row, 256 + i as u32));
    }
    for dst in [8, 20, 32, 44] {
        o.rle_meta.suffix_bands.push(interval_rle::SuffixBand {
            dst,
            span: 1,
            max_j: 4,
            a: b'R',
        });
    }
    o.rle_meta.interior_bands.push(InteriorBand {
        dst: 39,
        span: 1,
        code: 258,
    });
    o.spelling = vec![b'M'; 17];
    for k in 0..(stop - SLOTS - spare) {
        o.inline16.push(super::long_slot(0, 17));
        o.lens.push(LONG);
        let row = 97 + k as u32;
        o.bands.push(Band::new(row + 1, row, 259 + k as u32));
    }
    o.rle_meta.layout.assign(
        stop,
        &mut o.inline16,
        &mut o.lens,
        &mut o.bands,
        &mut o.rle_meta.interior_bands,
    );
    assert_eq!(o.lens.len() + spare, stop);
    for i in 0..m {
        let id = match i {
            8 | 20 | 32 | 44 => o.bands[0].code(),
            9 => 512,
            21 => 513,
            33 => o.bands[1].code(),
            39 => o.bands[2].code(),
            45 => 512 + u32::from(extra),
            _ => 512 + 75 + (i % 2) as u32,
        };
        o.edges.push((id << 18) | ((i + 1) % m) as u32);
    }
    o
}

fn stop_case(spare: usize, residual: u8, success: bool) {
    let mut o = near_stop(spare, residual, if success { 7 } else { 255 });
    let m = 96;
    let n = m + 22;
    let before = o.lens.len();
    let image = |q: &Kernel| {
        (
            q.edges.clone(),
            q.lens.clone(),
            q.inline16.clone(),
            q.spelling.clone(),
            q.bands.iter().map(|b| b.code()).collect::<Vec<_>>(),
            q.rle_meta.interior_bands[0].code,
            q.rle_meta.layout.packed.clone(),
        )
    };
    let saved = image(&o);
    if spare < 5 {
        assert_eq!(interval_rle::edited_length(&mut o, n, m, 0, 18), None);
        assert_eq!(o.rle_meta.hits.len(), 6);
        assert_eq!(o.rle_meta.revert.len(), spare);
        assert!(o.rle_meta.layout.exhausted);
        assert_eq!(saved, image(&o));
        o.rle_meta.layout.exhausted = false;
    }
    crate::sq::begin();
    let got = edit(&mut o, n, m, 0, 18);
    let counts = crate::sq::end();
    let get = |key| counts.get(key).copied().unwrap_or(0);
    assert_eq!(get("retry"), usize::from(spare < 5));
    assert_eq!(get("alias_zero"), usize::from(OMIT && spare > 0));
    assert_eq!(
        get("alias_byte"),
        if OMIT {
            spare.saturating_sub(1).min(2)
        } else {
            0
        }
    );
    if !success {
        assert_eq!(got, None);
        assert_eq!(saved, image(&o));
        assert_eq!(o.rle_meta.layout.first, SLOTS);
        return;
    }
    assert_eq!(got, Some(n + 4));
    let sparse = spare >= 5;
    let origin = if sparse { before } else { before - SLOTS + 259 };
    let skip = if sparse && OMIT { 3 } else { 0 };
    assert_eq!(o.lens.len(), origin + 5 - skip);
    assert_eq!(o.rle_meta.layout.first, if sparse { SLOTS } else { 0 });
    assert_eq!(o.rle_meta.revert.len(), 5);
    for (j, (row, value)) in [
        (9, &b""[..]),
        (21, &b"R"[..]),
        (33, &[residual][..]),
        (39, &b"TTTTUUUUUU"[..]),
        (45, &b"RRRRRRR"[..]),
    ]
    .into_iter()
    .enumerate()
    {
        let e = o.edges[row];
        let id = (e >> 18) as usize;
        assert_eq!(e & 0x3ffff, row as u32 + 1);
        let width = o.lens[id] as usize;
        assert_eq!(&o.inline16[id][..width], value);
        if !sparse || (OMIT && j >= 3) {
            assert_eq!(id, origin + j - skip);
        } else {
            assert_eq!(id >> 9, width);
            if OMIT {
                assert_eq!(id, value.first().map_or(256, |b| 512 + usize::from(*b)));
            }
            assert_eq!(&o.rle_meta.layout.packed[id * 4..id * 4 + width], value);
        }
    }
}

fn spill_limits() {
    for spare in 0..=6 {
        for pass in [false, true] {
            for value in [0, b'R', 255] {
                stop_case(spare, value, pass);
            }
        }
    }
    for value in 0..=255 {
        stop_case(5, value, true);
    }
    // Both raw and edited placement failure count. Admission is capped
    // only for newly eligible dictionaries. Keep the prior successes.
    for suffix in [1023, 1024, 1025] {
        for raw in [false, true] {
            for late in [false, true] {
                let mut l = Layout::default();
                let mut slots = vec![];
                let mut tags = vec![];
                assert!(l.begin(5000, &mut slots, &mut tags));
                for _ in 0..509 {
                    l.insert([7; 16], 2, &mut slots, &mut tags);
                }
                if raw {
                    let id = l.insert([8; 16], 2, &mut slots, &mut tags);
                    assert_eq!(id as usize, SLOTS);
                }
                slots.resize(SLOTS + suffix, super::long_slot(0, 17));
                tags.resize(slots.len(), LONG);
                l.finish(16383, &mut slots, &mut tags, &mut [], &mut []);
                let mut edges = vec![((slots.len() - 1) as u32) << 18 | 17];
                if late {
                    *slots.last_mut().unwrap() = [9; 16];
                    *tags.last_mut().unwrap() = 2;
                }
                let expected = edges.clone();
                // SQ_REDIRECT_WITNESS
                assert_eq!(edges, expected);
                assert_eq!(l.certified, OMIT || suffix <= 1024 || !(raw || late));
            }
        }
    }
    println!("spill limits 298 logical stop cases and 12 raw or edit boundary cases");
}

fn many_empty() {
    for rows in [255usize, 256, 257, 1024, 1025, 4095, 4096] {
        let mut o = Kernel::default();
        let m = rows * 2 + 16;
        let n = m + 3 * rows;
        o.rle_meta.valid = true;
        o.rle_meta.raw_mass = n;
        let l = &mut o.rle_meta.layout;
        assert!(l.begin(rows, &mut o.inline16, &mut o.lens));
        let id = l.insert([b'R'; 16], 4, &mut o.inline16, &mut o.lens);
        l.finish(16_383, &mut o.inline16, &mut o.lens, &mut [], &mut []);
        for i in 0..m {
            let code = if (8..8 + 2 * rows).contains(&i) {
                if i % 2 == 0 {
                    o.rle_meta.suffix_bands.push(interval_rle::SuffixBand {
                        dst: i as u32,
                        span: 1,
                        a: b'R',
                        max_j: 4,
                    });
                    id
                } else {
                    512
                }
            } else {
                512 + 11 + (i % 2) as u32
            };
            o.edges.push(code << 18 | ((i + 1) % m) as u32);
        }
        let old = o.edges.clone();
        let got = edit(&mut o, n, m, 0, 18);
        if rows == 4096 {
            assert_eq!(got, None);
            assert_eq!(old, o.edges);
            assert_eq!(o.lens.len(), SLOTS);
        } else {
            assert_eq!(got, Some(n - rows));
            assert_eq!(o.lens.len(), SLOTS + if OMIT { 0 } else { rows });
            assert_eq!(o.lens[256], 0);
            assert!(o.rle_meta.layout.certified);
            for i in (9..9 + 2 * rows).step_by(2) {
                assert_eq!(o.edges[i], (256 << 18) | (i + 1) as u32);
            }
        }
    }
    println!("empty edits through 4095 aliases, refusal on 4096");
}
