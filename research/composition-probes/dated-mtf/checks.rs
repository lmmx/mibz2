use super::*;
use crate::Kernels;

#[test]
fn small() {
    let avx2 = Kernels::detect().avx2 && std::is_x86_feature_detected!("bmi2");
    #[cfg(miri)]
    assert!(avx2, "Miri needs -Ctarget-feature=+avx2,+bmi2");
    if !avx2 {
        return;
    }
    let mut a = std::array::from_fn::<u8, 256, _>(|i| i as u8);
    let init = a;
    let (mut q, mut data) = Queue::new(&a);
    let mut s = Vec::new();
    let mut rare = Vec::new();
    let mut expected = Vec::new();
    let mut counts = [0; 256];
    for i in 0..=1792 {
        let k = [1usize, 255, 2, 16, 17, 254, 111, 128, 200][i % 9];
        a[..=k].rotate_right(1);
        // SAFETY: AVX2 and BMI2 were detected and k is in 1..=255.
        assert_eq!(unsafe { q.shift(&mut data, k as u8) }, a[0]);
        if i % 256 == 255 || i == 64 || i == 1792 {
            check_state(&q, &data, &a);
        }
        if k == 255 {
            rare.push(s.len() as u32);
        }
        s.push((k + 1) as u8);
        expected.push(a[0]);
        counts[a[0] as usize] += 1;
    }
    s.extend([0, 1]);
    expected.extend([a[0]; 5]);
    counts[a[0] as usize] += 5;
    let (mut out, mut hist) = (vec![42; 18], [22; 256]);
    let mut call = |cap: usize, bytes: &[u8], rare: &[u32]| {
        // SAFETY: AVX2 and BMI2 were detected.
        let n = unsafe { fill(&init, cap, bytes, rare, &mut out, &mut hist) };
        (n, out.clone(), hist)
    };
    assert_eq!(
        call(expected.len(), &s, &rare),
        (Ok(expected.len()), expected, counts)
    );
    let err = call(1793, &s, &rare);
    assert_eq!(err.0, Err(ErrorKind::BlockTooLong));
    assert_eq!(err.1.len(), 1793);
    assert_eq!(err.2.iter().sum::<u32>(), 1793);
    assert_eq!(call(0, &[1; 22], &[]).0, Err(ErrorKind::RunTooLong));
    assert!(matches!(
        call(1, &[0], &[0, 0]).0,
        Err(ErrorKind::Internal(_))
    ));
    assert_eq!(call(0, &[], &[]), (Ok(0), vec![], [0; 256]));
}

#[test]
fn routing() {
    let mut x = [33u8; 8192];
    assert!(!prefer(&x[..8191]));
    x[..129].fill(32);
    assert!(!prefer(&x));
    x[128] = 33;
    assert!(prefer(&x));
}
fn next(x: &mut u64) -> usize {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x as usize
}
fn check_state(q: &Queue, data: &Storage, expected: &[u8; 256]) {
    assert_eq!(q.head, expected[0]);
    assert!((256..2048).contains(&q.next));
    let top = q.next >> 6;
    let part = q.next & 63;
    let snapshot = ends(q.ends);
    let mut found = 0;
    assert_eq!(data.live[0] & 1, 0);
    for (j, &end) in snapshot.iter().enumerate() {
        if j > top {
            assert_eq!(end ^ 128, 255);
            continue;
        }
        let group = top - j;
        let mut bits = data.live[group];
        if j == 0 {
            let unused = u64::MAX << part;
            assert_eq!(bits & unused, unused);
            bits &= !unused;
        }
        while bits != 0 {
            let i = 63 - bits.leading_zeros() as usize;
            found += 1;
            assert_eq!(data.values[group * 64 + i], expected[found]);
            bits ^= 1 << i;
        }
        assert_eq!(usize::from(end ^ 128), found);
    }
    assert_eq!(found, 255);
    assert!(data.live[top + 1..].iter().all(|&v| v == u64::MAX));
}
#[test]
#[cfg_attr(miri, ignore)]
fn check_all() {
    if !Kernels::detect().avx2 || !std::is_x86_feature_detected!("bmi2") {
        return;
    }
    let mut x = 0xe033a98d681376cu64;
    let mut checked = 0usize;
    let mut symbols = 0usize;
    for mode in 0..9 {
        let mut truth = std::array::from_fn::<u8, 256, _>(|i| i as u8);
        let (mut q, mut data) = Queue::new(&truth);
        check_state(&q, &data, &truth);
        for t in 0..65536usize {
            let rank = match mode {
                0 => 1,
                1 => 255,
                2 => 1 + t % 255,
                3 => 255 - t % 255,
                4 => [1usize, 15, 16, 17, 63, 64, 127, 128, 129, 254, 255][t % 11],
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
            if mode == 8 && (t < 256 || (1788..=1794).contains(&t) || (3579..=3587).contains(&t)) {
                for alt in 1..=255 {
                    let mut fork = Queue {
                        ends: q.ends,
                        next: q.next,
                        head: q.head,
                    };
                    let mut store = Storage {
                        values: data.values,
                        live: data.live,
                    };
                    let mut expect = truth;
                    expect[..=alt].rotate_right(1);
                    // SAFETY: AVX2 and BMI2 were detected, alt is a nonzero byte.
                    assert_eq!(unsafe { fork.shift(&mut store, alt as u8) }, expect[0]);
                    check_state(&fork, &store, &expect);
                    checked += 1;
                }
            }
            truth[..=rank].rotate_right(1);
            // SAFETY: AVX2 and BMI2 were detected, rank is a nonzero byte.
            assert_eq!(unsafe { q.shift(&mut data, rank as u8) }, truth[0]);
            check_state(&q, &data, &truth);
            checked += 1;
        }
    }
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
        // SAFETY: AVX2 and BMI2 were detected. The checked prefix above guarantees
        // all unique increasing indices are strictly below len.
        let prefix = unsafe {
            super::super::mtf_avx2_compact(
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
        // SAFETY: AVX2 and BMI2 were detected.
        let actual = unsafe {
            fill(
                &q.seq_to_unseq,
                q.max_len,
                &q.syms.bytes,
                &q.syms.pos256,
                &mut b,
                &mut bc,
            )
        };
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
        511, 512, 513, 1791, 1792, 1793, 3583, 3584, 3585, 8191, 8192, 8193, 900000,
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
