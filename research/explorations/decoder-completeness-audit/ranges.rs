// Compare the public range contract with the pinned Parallel model.
use mibz2::{decode_blocks, ErrorKind, Kernels};
use std::io::{self, Read};

fn check_scan(data: &[u8], case: &str) {
    let k = Kernels::detect();
    let mut scanner = mibz2::scan(data);
    let first = scanner.next().unwrap().unwrap();
    assert_eq!(
        (
            first.start_bit,
            first.end_bit,
            first.index,
            first.stream,
            first.level
        ),
        (32, 208, 0, 0, 1)
    );
    let mut out = vec![0xcc];
    if case == "bad-footer" {
        let err = scanner.next().unwrap().unwrap_err();
        assert_eq!(err, mibz2::decode(data).unwrap_err());
        assert!(matches!(err.kind, ErrorKind::StreamCrc { .. }));
        assert!(scanner.next().is_none());
        let span = decode_blocks(data, 32, 209, 1, k, &mut out).unwrap();
        assert_eq!(
            (span.stream_end, span.end, span.stored_combined),
            (true, 288, 0)
        );
        assert_eq!(span.blocks, [(32, 208, 0x81b02d8b)]);
        assert_eq!(out, [0xcc, 65]);
        println!("scan {case} span + StreamCrc, range stops at 288 with stored 0 and A");
        return;
    }
    assert!(scanner.next().is_none());
    let whole = mibz2::decode(data).unwrap_err();
    match case {
        "bad-orig" => assert_eq!(whole.kind, ErrorKind::BadOrigPtr),
        "bad-block" => assert_eq!(
            whole.kind,
            ErrorKind::BlockCrc {
                stored: 0x8cf30b52,
                computed: 0x81b02d8b
            }
        ),
        _ => unreachable!(),
    }
    for d in [data, &data[..26]] {
        for q in [33, 207, 208] {
            let err = decode_blocks(d, 32, q, 1, k, &mut out).unwrap_err();
            assert_eq!((err.bit, err.block), (Some(32), Some(0)));
            if q < 208 {
                assert_eq!(err.kind, ErrorKind::RangeOvershoot);
            } else {
                assert_eq!(err, whole);
            }
            assert_eq!(out, [0xcc]);
        }
    }
    assert_eq!(
        decode_blocks(&data[..25], 32, 33, 1, k, &mut out)
            .unwrap_err()
            .kind,
        ErrorKind::Truncated
    );
    assert_eq!(out, [0xcc]);
    println!(
        "scan {case} span + EOF, short range overshoots, full range {:?}",
        whole.kind
    );
}

// A pending error may be exposed by fill_buf before the caller's first
// positive read. The result after an error has been returned is sticky.
fn check_delivery(data: &[u8], case: &str) {
    use mibz2::{BzReader, Error};
    use std::io::Cursor;
    fn call(r: &mut impl Read, cap: usize) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0xcc; cap];
        let n = r.read(&mut buf).map_err(|e| {
            e.get_ref()
                .and_then(|x| x.downcast_ref::<Error>())
                .unwrap()
                .clone()
        })?;
        buf.truncate(n);
        Ok(buf)
    }
    let (prefix, terminal) = match case {
        "two" => {
            assert_eq!(mibz2::decode(data).unwrap(), b"AB");
            ("AB", None)
        }
        "empty-input" => ("", Some(mibz2::decode(data).unwrap_err())),
        "late-bad" => ("A", Some(mibz2::decode(data).unwrap_err())),
        "swapped-fold" => ("AB", Some(mibz2::decode(data).unwrap_err())),
        _ => unreachable!(),
    };
    let run = |mut reader: Box<dyn Read + '_>, pool: bool| {
        // Even with space for both blocks only one is returned.
        for x in prefix.bytes() {
            assert_eq!(call(&mut reader, 2), Ok(vec![x]));
        }
        let eof = terminal.clone().map_or_else(|| Ok(vec![]), Err);
        assert_eq!(
            call(&mut reader, 0),
            if pool { eof.clone() } else { Ok(vec![]) }
        );
        for n in [2, 0, 2] {
            assert_eq!(call(&mut reader, n), eof);
        }
    };
    run(Box::new(BzReader::new(data)), false);
    run(
        Box::new(BzReader::parallel(Cursor::new(data.to_vec()), 2)),
        false,
    );
    run(
        Box::new(BzReader::parallel_in_memory_as(data.to_vec(), 2, Some(1))),
        true,
    );
    println!("reader {case} prefix {prefix:?}, pending {terminal:?}");
}

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    let k = Kernels::detect();
    let mut out = vec![0xcc];
    let case = std::env::args().nth(1).unwrap();
    if let Some(reader_case) = case.strip_prefix("read-") {
        return check_delivery(&data, reader_case);
    }
    if matches!(case.as_str(), "bad-orig" | "bad-block" | "bad-footer") {
        return check_scan(&data, &case);
    }
    let (start, end, level) = match case.as_str() {
        "empty-input" => (0, 1, 1),
        "late" => (32, 384, 1),
        "second" => (208, 384, 1),
        "short" => (32, 207, 1),
        "footer" => (208, 209, 1),
        "level-1" => (32, 208, 1),
        "level-2" => (32, 208, 2),
        _ => unreachable!(),
    };
    match decode_blocks(&data, start, end, level, k, &mut out) {
        Err(e) => {
            let index = u64::from(case == "late");
            assert_eq!(e.block, Some(index));
            assert_eq!(e.bit, Some(if index == 1 { 208 } else { start }));
            match case.as_str() {
                "empty-input" => assert_eq!(e.kind, ErrorKind::Truncated),
                "short" => assert_eq!(e.kind, ErrorKind::RangeOvershoot),
                "late" | "second" => assert!(matches!(e.kind, ErrorKind::BlockCrc { .. })),
                _ => panic!("unexpected {e:?}"),
            }
            assert_eq!(
                out,
                if index == 1 {
                    vec![0xcc, 65]
                } else {
                    vec![0xcc]
                }
            );
            println!("{case} {:?} {:?} {:?} {out:02x?}", e.kind, e.block, e.bit);
        }
        Ok(r) => {
            if case == "footer" {
                assert!(r.stream_end && r.blocks.is_empty());
                assert_eq!(r.end, 288);
                assert_eq!(out, [0xcc]);
            } else {
                assert!(case == "level-1" || case == "level-2");
                assert_eq!(out, [0xcc, 65]);
                assert_eq!(r.blocks, [(32, 208, 0x81b02d8b)]);
                assert_eq!(r.end, 208);
                assert!(!r.stream_end);
            }
            println!("{case} {} {} {out:02x?}", r.end, r.stream_end);
        }
    }
}
