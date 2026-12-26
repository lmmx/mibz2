// Observer only. The ordinary editor sees the actual guard and band lists.
// Some interior spans are deliberately narrower than a production seal can
// generate. This requires checking the complete list even on such metadata.
fn changed_rows(count: u8, suffix: u8, pattern: usize, room: usize, short: bool) {
    let letters = match pattern {
        0 => b"RSSTRR".as_slice(),
        1 => b"RRRRRR".as_slice(),
        2 => b"RRRRRR".as_slice(),
        3 => b"RSTTTR".as_slice(),
        4 => b"RRRRRR".as_slice(),
        _ => unreachable!(),
    };
    let m = if short { 96usize } else { 4096 };
    let bits = 18;
    let stop = 16_383;
    let mut o = Kernel::default();
    o.rle_meta.valid = true;
    o.inline16.extend(LITERALS);
    o.lens.resize(256, 1);
    let mut add = |v: &[u8]| {
        let mut slot = [0; INLINE];
        slot[..v.len()].copy_from_slice(v);
        o.inline16.push(slot);
        o.lens.push(v.len() as u8);
    };
    let body = [count, b'B', b'B', b'B', b'B', suffix, 207, 208];
    let word = if pattern == 0 {
        &body[..1]
    } else if pattern == 1 {
        &body[..3]
    } else {
        &body[..]
    };
    add(word);
    for a in b"RST" {
        add(&[*a; 4]);
    }
    if room < 10 {
        o.lens.resize(stop - room, 1);
        o.inline16.resize(stop - room, [27; INLINE]);
    }
    let origin = o.lens.len();
    let rows = letters.len();
    let n = m + rows * (3 + word.len() - 1);
    o.rle_meta.raw_mass = n;
    let mut expect = Vec::new();
    let mut key = Vec::new();
    for (i, &letter) in letters.iter().enumerate() {
        let dst = 12 + i as u32 * 3;
        o.rle_meta.suffix_bands.push(interval_rle::SuffixBand {
            dst,
            span: 1,
            max_j: 4,
            a: letter,
        });
        let multiple = match pattern {
            2 => matches!(i, 1 | 2 | 3 | 5),
            3 | 4 => true,
            _ => false,
        };
        if multiple {
            o.rle_meta.interior_bands.push(InteriorBand {
                dst: dst + 1,
                span: 1,
                code: 256,
            });
        }
        let mut output = vec![letter; count as usize];
        output.extend_from_slice(&word[1..]);
        if multiple {
            output.truncate(output.len() - 3);
            output.extend(std::iter::repeat_n(b'B', suffix as usize));
            output.extend([207, 208]);
        }
        expect.push(output);
        key.push((multiple, if count == 0 && !multiple { 0 } else { letter }));
    }
    for i in 0..m {
        let id = if (12..12 + 3 * rows).contains(&i) {
            let item = (i - 12) / 3;
            match (i - 12) % 3 {
                0 => 257 + u32::from(letters[item] - b'R'),
                1 => 256,
                _ => 211,
            }
        } else {
            75 + (i % 2) as u32
        };
        o.edges.push(id << bits | ((i + 1) % m) as u32);
    }
    let original = (o.edges.clone(), o.lens.clone(), o.inline16.clone());
    let bad = letters.contains(&count) || (pattern >= 2 && (suffix == b'B' || count == b'B'));
    let mut logical = n;
    let mut paid = 0;
    let mut records = 0;
    let mut ids = Vec::new();
    if !bad {
        for i in 0..rows {
            if origin + paid >= stop {
                break;
            }
            let next = logical + expect[i].len() - word.len();
            if next > 2 * n {
                break;
            }
            if i == 0 || key[i] != key[i - 1] || (key[i].0 && !SQ_MULTI) {
                records += 1;
            }
            ids.push(origin + records - 1);
            paid += 1;
            logical = next;
        }
    }
    let got = interval_rle::edited_length(&mut o, n, m, 0, bits);
    if bad || paid < rows {
        assert_eq!(got, None, "count {count} suffix {suffix} pattern {pattern}");
        assert_eq!(o.rle_meta.revert.len(), paid);
        assert_eq!(original, (o.edges, o.lens, o.inline16));
        assert!(o.spelling.is_empty());
        assert_eq!(o.rle_meta.layout.exhausted, !bad && origin + paid == stop);
        return;
    }
    assert_eq!(got, Some(logical));
    assert_eq!(o.lens.len(), origin + records);
    assert_eq!(o.rle_meta.revert.len(), rows);
    for i in 0..rows {
        let edge = 13 + 3 * i;
        let id = (o.edges[edge] >> bits) as usize;
        assert_eq!(ids[i], id);
        assert_eq!(o.edges[edge] & 0x3ffff, edge as u32 + 1);
        let out = if o.lens[id] == LONG {
            super::long_word(&o.inline16[id], &o.spelling)
        } else {
            &o.inline16[id][..o.lens[id] as usize]
        };
        assert_eq!(expect[i], out);
    }
}

fn reuse_limits() {
    let mut n = 0;
    for count in 0..=255 {
        for pattern in 0..=4 {
            for suffix in [0, 1, 9, 66, 255] {
                changed_rows(count, suffix, pattern, 10, false);
                n += 1;
            }
        }
    }
    for room in 0..=7 {
        for count in [0, 1, 9, 25, 40, 44, 66, 255] {
            for pattern in 0..=4 {
                changed_rows(count, 3, pattern, room, true);
                n += 1;
            }
        }
    }
    assert_eq!(n, 6720);
    println!("reuse changes {n} positive, zero, unequal, multiple, late expansion and logical stop cases");
}
