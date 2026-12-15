use super::*;

// Every legal seam for short words, including count bytes that look
// like letters. Compare both final bytes and the register over them.
fn check(raw: &[u8], cuts: &[usize], k: Kernels) {
    let mut want = vec![];
    let result = crate::rle::unrle_scalar(raw, &mut want, 0);
    let mut c = Cursor::new(k, None);
    let mut buf = Vec::new();
    let mut start = 0;
    for &cut in cuts {
        buf.extend_from_slice(&raw[start..cut]);
        let mut d = buf.len();
        assert!(c.settle(&mut buf, &mut d, None, raw.len(), false));
        assert!(d - c.at <= 4);
        assert_eq!(&buf[c.at..d], &raw[cut - (d - c.at)..cut]);
        assert!(want.starts_with(&buf[..c.at]));
        buf.truncate(d);
        start = cut;
    }
    buf.extend_from_slice(&raw[start..]);
    let d = buf.len();
    assert!(c.complete(&mut buf, d, raw.len()));
    match (result, take()) {
        (Ok(()), Status::Finished(sum)) => {
            assert_eq!(buf, want);
            assert_eq!(sum, crc::crc32(&want, Kernels::scalar()));
        }
        (Err(ErrorKind::RunUnfinished), Status::Retry) => {}
        _ => panic!("parse mismatch {raw:?} at {cuts:?}"),
    }
}

#[test]
fn all_binary_seams() {
    for k in [Kernels::scalar(), Kernels::detect()] {
        for n in 0..=13 {
            for i in 0..1usize << n {
                let s: Vec<u8> = (0..n).map(|j| ((i >> j) & 1) as u8).collect();
                for cut in 0..=n {
                    check(&s, &[cut], k)
                }
                check(&s, &(0..=n).collect::<Vec<_>>(), k);
            }
        }
    }
}

#[test]
fn growth_at_page_tail() {
    let k = Kernels::detect();
    let original: Vec<u8> = (0..17000).map(|i| (i % 3 + 40) as u8).collect();
    for i in TARGET - 40..TARGET + 40 {
        for e in [0, 1, 2, 6, 193, 255] {
            let mut raw = original.clone();
            raw[i..i + 10].copy_from_slice(&[6, 6, 6, 6, e, 6, 6, 6, 6, 0]);
            check(&raw, &[TARGET, TARGET + 1, TARGET + 5, 2 * TARGET], k)
        }
    }
}

#[test]
fn live_tape_and_retry() {
    let k = Kernels::detect();
    let mut c = Cursor::new(k, None);
    let mut raw = vec![1, 1, 1, 1, 5, 6, 7, 8, 9, 10];
    let mut d = 10;
    let original = raw.clone();
    assert!(c.settle(&mut raw, &mut d, Some(10), 10, false));
    assert_eq!((c.at, d), (0, 10));
    assert_eq!(raw, original);
    assert!(c.complete(&mut raw, d, 10));
    assert!(matches!(take(), Status::Finished(_)));
    assert_eq!(raw, [1, 1, 1, 1, 1, 1, 1, 1, 1, 6, 7, 8, 9, 10]);
    for n in [4, 5, 10] {
        let mut c = Cursor::new(k, None);
        assert!(c.complete(&mut vec![3, 3, 3, 3, 255], 5, n));
        let mut ran = 0;
        assert_eq!(after_walk(&mut || ran += 1), None);
        assert_eq!(ran, 1);
        assert!(matches!(take(), Status::Idle))
    }
}
