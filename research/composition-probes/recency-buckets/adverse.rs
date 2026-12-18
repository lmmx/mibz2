fn next(x: &mut u64) -> usize {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x as usize
}
fn check_state(q: &Queue, expected: &[u8; 256]) {
    assert_eq!(q.head, expected[0]);
    assert_eq!(q.base, 15 - (q.ticker as usize >> 4));
    let mut used = 0usize;
    let before = lanes(q.ends);
    for i in 0..32 - q.base {
        let end = (before[i] ^ 128) as usize;
        assert!((used..=used + 16).contains(&end));
        assert_eq!(
            &q.slots[q.base + i][16 - (end - used)..],
            &expected[1 + used..1 + end]
        );
        used = end;
    }
    assert_eq!(used, 255);
    assert!((before[0] ^ 128) <= q.ticker % 16);
}
pub(crate) fn check_all() {
    let mut x = 0xe033a98d681376cu64;
    let mut checked = 0usize;
    let mut symbols = 0usize;
    for mode in 0..9 {
        let mut truth = std::array::from_fn::<u8, 256, _>(|i| i as u8);
        let mut q = Queue::init(&truth);
        check_state(&q, &truth);
        for t in 0..65536usize {
            let rank = match mode {
                0 => 1,
                1 => 255,
                2 => 1 + t % 255,
                3 => 255 - t % 255,
                4 => [1usize, 15, 16, 17, 31, 32, 127, 128, 129, 254, 255][t % 11],
                5 => 1 + next(&mut x) % 16,
                6 => {
                    if t % 17 == 0 {
                        1
                    } else {
                        255
                    }
                }
                7 => 1 + next(&mut x) % 128,
                _ => 1 + next(&mut x) % 255,
            };
            if mode == 8 && t < 256 {
                for alt in 1..=255 {
                    let mut fork = Queue {
                        slots: q.slots,
                        ends: q.ends,
                        base: q.base,
                        ticker: q.ticker,
                        head: q.head,
                    };
                    let mut expect = truth;
                    expect[..=alt].rotate_right(1);
                    assert_eq!(fork.shift(alt as u8), expect[0]);
                    check_state(&fork, &expect);
                    checked += 1;
                }
            }
            truth[..=rank].rotate_right(1);
            assert_eq!(q.shift(rank as u8), truth[0]);
            check_state(&q, &truth);
            checked += 1;
        }
    }
    let k = Kernels::detect();
    assert!(k.avx2);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let (mut ac, mut bc) = ([0u32; 256], [0u32; 256]);
    let mut kind_counts = [0usize; 4];
    let mut send = |bytes: Vec<u8>, pos256: Vec<u32>, max_len: usize| {
        let q = crate::block::CompactSymbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| (i as u8).wrapping_mul(211).wrapping_add(53)),
            syms: crate::block::SymBuf { bytes, pos256 },
            eob: 257,
            max_len,
        };
        // For malformed patches, ask stock only about the valid prefix.
        // The existing unsafe interface requires strictly increasing patches
        // within the slice. The next invalid index preempts that next span.
        let mut end = 0;
        let mut valid = 0;
        for &i in &q.syms.pos256 {
            if i as usize >= q.syms.bytes.len() || (i as usize) < end {
                break;
            }
            end = i as usize + 1;
            valid += 1;
        }
        let bad = valid < q.syms.pos256.len();
        let len = if bad { end } else { q.syms.bytes.len() };
        // SAFETY: AVX2 was detected. The checked prefix above guarantees
        // all unique increasing indices are strictly below len.
        let prefix = unsafe {
            super::mtf_avx2_compact(
                &q,
                &q.syms.bytes[..len],
                &q.syms.pos256[..valid],
                &mut a,
                &mut ac,
            )
        };
        let expected = if bad {
            prefix.and(Err(ErrorKind::Internal("unsorted pos256".into())))
        } else {
            prefix
        };
        let actual = bucket(&q, &mut b, &mut bc, k);
        assert_eq!(actual, expected, "len {} max {max_len}", q.syms.bytes.len());
        match expected {
            Ok(_) => {
                assert_eq!(a, b);
                assert_eq!(ac, bc);
                kind_counts[0] += 1;
            }
            Err(ErrorKind::BlockTooLong) => kind_counts[1] += 1,
            Err(ErrorKind::RunTooLong) => kind_counts[2] += 1,
            Err(ErrorKind::Internal(_)) => kind_counts[3] += 1,
            Err(e) => panic!("unexpected {e:?}"),
        }
        // Error scratch is private. Check it as well to catch a partially consumed literal.
        assert_eq!((a.len(), ac), (b.len(), bc));
        assert_eq!(a, b);
        symbols += q.syms.bytes.len();
    };
    for n in [
        0usize, 1, 2, 3, 7, 8, 9, 14, 15, 16, 17, 18, 31, 32, 33, 127, 128, 254, 255, 256, 257,
        511, 512, 513, 8191, 8192, 8193, 900000,
    ] {
        for v in [0u8, 1, 2, 16, 17, 33, 127, 128, 254, 255] {
            for max in [n.saturating_sub(1), n, n + 1] {
                send(vec![v; n], vec![], max);
            }
        }
        send(vec![2; n], (0..n as u32).collect(), n);
        send(vec![2; n], vec![n as u32], n);
        if n >= 2 {
            send(vec![2; n], vec![0, 0], n);
            send(vec![2; n], vec![1, 0], n);
            send(vec![2; n], vec![0, n as u32 - 1], n);
        }
    }
    for t in 0..6000usize {
        let n = if t < 40 {
            8192 + t * 31
        } else {
            next(&mut x) % 850
        };
        let mut raw = Vec::with_capacity(n);
        let mut rare = Vec::new();
        for i in 0..n {
            let r = next(&mut x);
            if r & 127 == 0 {
                rare.push(i as u32);
                raw.push(2);
            } else if r % 37 == 0 {
                raw.push((r >> 20) as u8 & 1);
            } else {
                raw.push((2 + r % 254) as u8);
            }
        }
        if t % 7 == 1 && n > 26 {
            let j = next(&mut x) % (n - 25);
            raw[j..j + 24].fill(0);
        } else if t % 11 == 2 {
            rare.push(u32::MAX);
        }
        let max = match t % 4 {
            0 => next(&mut x) % (n + 1),
            1 => n,
            2 => n + 16,
            _ => n * 3,
        };
        send(raw, rare, max);
    }
    println!("checked positions {checked}, input symbols {symbols}, results [ok, overlong block, overlong run, invalid patches] {kind_counts:?}");
}
