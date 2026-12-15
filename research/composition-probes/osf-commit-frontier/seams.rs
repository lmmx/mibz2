use super::*;
use crate::ErrorKind;

// Every legal seam for short words, including count bytes that look
// like letters. Compare both final bytes and the register over them.
fn check(raw: &[u8], cuts: &[usize], k: Kernels) {
    let mut want = vec![];
    let result = crate::rle::unrle_scalar(raw, &mut want, 0);
    let mut c = Cursor::new(Status::Armed(k), Vec::new());
    let mut buf = Vec::new();
    let mut start = 0;
    for &cut in cuts {
        buf.extend_from_slice(&raw[start..cut]);
        let mut d = buf.len();
        assert!(c.settle(&mut buf, &mut d, None, raw.len(), false));
        assert!(d - c.at <= 4);
        assert_eq!(&buf[c.at..d], &raw[cut - (d - c.at)..cut]);
        assert!(want.starts_with(&buf[..c.at]));
        assert!(c.fed <= c.at);
        assert_eq!(c.reg, !crc::crc32(&buf[..c.fed], Kernels::scalar()));
        buf.truncate(d);
        start = cut;
    }
    buf.extend_from_slice(&raw[start..]);
    let d = buf.len();
    assert!(c.finish(d, raw.len(), &mut buf));
    match (result, c.status) {
        (Ok(()), Status::Done(sum)) => {
            assert_eq!(buf, want);
            assert_eq!(sum, crc::crc32(&want, Kernels::scalar()));
        }
        (Err(ErrorKind::RunUnfinished), Status::Rebuild) => {}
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
    let mut c = Cursor::new(Status::Armed(k), Vec::new());
    let mut raw = vec![1, 1, 1, 1, 5, 6, 7, 8, 9, 10];
    let mut d = 10;
    let original = raw.clone();
    assert!(c.settle(&mut raw, &mut d, Some(10), 10, false));
    assert_eq!((c.at, d), (0, 10));
    assert_eq!(raw, original);
    assert!(c.finish(d, 10, &mut raw));
    assert!(matches!(c.status, Status::Done(_)));
    assert_eq!(raw, [1, 1, 1, 1, 1, 1, 1, 1, 1, 6, 7, 8, 9, 10]);
    for n in [4, 5, 10] {
        let mut c = Cursor::new(Status::Armed(k), Vec::new());
        assert!(c.finish(5, n, &mut vec![3, 3, 3, 3, 255]));
        assert!(matches!(c.status, Status::Rebuild));
    }
}
#[test]
fn sparse_and_dense_repairs() {
    let mut seed = 0xb9f9_e341_a632_d452u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for k in [Kernels::detect(), Kernels::scalar()] {
        for n in [35, 65, 1024, 8192, 16384, 32768, 900000] {
            for dense in [false, true] {
                let mut raw: Vec<u8> = (0..n).map(|_| next() as u8).collect();
                let mut i = 0;
                while i + 5 < n {
                    let x = next() as u8;
                    raw[i..i + 4].fill(x);
                    raw[i + 4] = if dense || n < 1024 {
                        (next() % 4) as u8
                    } else {
                        next() as u8
                    };
                    i += 5 + next() as usize % if dense { 3 } else { 3500 };
                }
                check(&raw, &(0..n).step_by(7919).collect::<Vec<_>>(), k);
            }
        }
    }
}
