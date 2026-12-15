#[test]
fn placement_modes() {
    // Execute one test at a time in a dedicated process. The selector is
    // set only between fully joined runs.
    for mode in [1, 2, 3, 4, 5, 8, 14, 16, 24, 25, 26, 28, 29, 30] {
        select(mode);
        sweep(24, 0x442915, 5000);
        let mut r = Rng(0xabcd7);
        let mut bs = blocks(&mut r, 47, 415_137);
        bs.insert(1, vec![0x93; 4_189_773]);
        for inflight in [0, 1 << 20, 16 << 20] {
            let shape = Shape {
                first: 197_637,
                piece: 120_021,
                copiers: 2,
                inflight,
            };
            assert_eq!(run(shape, &bs, None).unwrap(), bs.concat());
            for i in [0, 1, 2, 15, bs.len()] {
                let e = run(shape, &bs, Some(i)).unwrap_err();
                assert_eq!(e.kind, ErrorKind::Truncated);
                assert_eq!(e.block, Some(i as u64));
            }
        }
        let shape = Shape {
            first: 4 << 20,
            piece: 1 << 20,
            copiers: 2,
            inflight: 16 << 20,
        };
        assert_eq!(run(shape, &bs, None).unwrap(), bs.concat());
        let tiny = vec![vec![0xab; 5]; 1025];
        assert_eq!(run(shape, &tiny, None).unwrap(), tiny.concat());
    }
    select(0);
}

#[test]
fn streamed_guards() {
    let source = (0..143007).map(|i| (i * 29) as u8).collect::<Vec<_>>();
    for len in [0, 1, 63, 64, 65535, 65536, 65537, 65663, 143003] {
        for off in 1..=64 {
            let mut dst = vec![MaybeUninit::new(0x5A); len + 65];
            let slice = &mut dst[off..off + len];
            copy_range(slice, &source[..len], 2);
            // SAFETY: the original Vec was entirely initialized, as is every
            // byte written by copy_range. The streaming fence has executed.
            let got = dst
                .iter()
                .map(|v| unsafe { v.assume_init() })
                .collect::<Vec<_>>();
            assert!(got[..off].iter().all(|v| *v == 0x5A));
            assert_eq!(got[off..off + len], source[..len]);
            assert!(got[off + len..].iter().all(|v| *v == 0x5A));
        }
    }
}
