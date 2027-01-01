//! Public `BzReader` streaming API contract tests: `Read::read_to_end`, `Read::read_to_string`,
//! `BufRead::read_line`/`fill_buf`, mixed partial reads + drain, empty & multi-stream inputs,
//! pre-populated buffers, mid-stream CRC errors, truncated streams, and UTF-8 rollback semantics.

mod common;
use common::{compress, craft, oracle, Rng, Spec};
use mibz2::{BzReader, ErrorKind};
use std::io::{self, BufRead, Cursor, Read};

fn readers(z: &[u8]) -> [(&'static str, BzReader<Cursor<Vec<u8>>>); 3] {
    [
        ("seq", BzReader::new(Cursor::new(z.to_vec()))),
        ("par1", BzReader::parallel(Cursor::new(z.to_vec()), 1)),
        ("par4", BzReader::parallel(Cursor::new(z.to_vec()), 4)),
    ]
}

#[test]
fn empty_stream_read_to_end_and_string() {
    for level in [1, 9] {
        let z = compress(b"", level);
        for (name, mut r) in readers(&z) {
            let mut out = Vec::new();
            assert_eq!(r.read_to_end(&mut out).unwrap(), 0, "{name} -{level}");
            assert!(out.is_empty());
        }
        for (name, mut r) in readers(&z) {
            let mut out = b"keep".to_vec();
            assert_eq!(r.read_to_end(&mut out).unwrap(), 0, "{name} prepop");
            assert_eq!(out, b"keep");
        }
        for (name, mut r) in readers(&z) {
            let mut s = String::from("stay");
            assert_eq!(r.read_to_string(&mut s).unwrap(), 0, "{name} str");
            assert_eq!(s, "stay");
        }
    }
}

#[test]
fn multi_stream_and_prepopulated_buffers() {
    let part1 = "first stream line\n".repeat(4_000);
    let part2 = "second stream — café 日本語\n".repeat(5_000);
    let mut z = compress(part1.as_bytes(), 1);
    z.extend_from_slice(&compress(b"", 1));
    z.extend_from_slice(&compress(part2.as_bytes(), 9));
    let expected = format!("{part1}{part2}");
    assert_eq!(oracle(&z).unwrap(), expected.as_bytes());

    for (name, mut r) in readers(&z) {
        let mut out = Vec::new();
        let n = r.read_to_end(&mut out).unwrap();
        assert_eq!(n, expected.len(), "{name}: empty read_to_end count");
        assert_eq!(out, expected.as_bytes(), "{name}: empty read_to_end bytes");
    }

    for (name, mut r) in readers(&z) {
        let mut out = b"PREFIX:".to_vec();
        let n = r.read_to_end(&mut out).unwrap();
        assert_eq!(n, expected.len(), "{name}: prepop count");
        assert_eq!(&out[..7], b"PREFIX:", "{name}: prefix intact");
        assert_eq!(&out[7..], expected.as_bytes(), "{name}: appended bytes");
    }

    for (name, mut r) in readers(&z) {
        let mut s = String::new();
        let n = r.read_to_string(&mut s).unwrap();
        assert_eq!(n, expected.len(), "{name}: empty read_to_string");
        assert_eq!(s, expected);
    }

    for (name, mut r) in readers(&z) {
        let mut s = String::from("HEAD|");
        let n = r.read_to_string(&mut s).unwrap();
        assert_eq!(n, expected.len(), "{name}: prepop read_to_string");
        assert_eq!(&s[..5], "HEAD|");
        assert_eq!(&s[5..], expected);
    }
}

#[test]
fn partial_read_and_fill_buf_then_read_to_end() {
    let payload: String = (0..6_000).map(|i| format!("row-{i:05}\n")).collect();
    let z = compress(payload.as_bytes(), 1);

    // Partial Read::read + drain via read_to_end
    for (name, mut r) in readers(&z) {
        let mut head = [0u8; 17];
        r.read_exact(&mut head).unwrap();
        let mut tail = Vec::new();
        let n = r.read_to_end(&mut tail).unwrap();
        assert_eq!(n, payload.len() - 17, "{name}: tail len");
        let mut all = head.to_vec();
        all.extend_from_slice(&tail);
        assert_eq!(all, payload.as_bytes(), "{name}: read_exact + read_to_end");
    }

    // Partial BufRead::read_line + drain via read_to_string
    for (name, mut r) in readers(&z) {
        let mut first = String::new();
        let n1 = r.read_line(&mut first).unwrap();
        assert_eq!(first, "row-00000\n", "{name}: first line");
        let mut rest = String::new();
        let n2 = r.read_to_string(&mut rest).unwrap();
        assert_eq!(n1 + n2, payload.len(), "{name}: line + read_to_string len");
        assert_eq!(format!("{first}{rest}"), payload, "{name}: combined text");
    }

    // Full BufRead::read_line iteration
    for (name, mut r) in readers(&z) {
        let mut line = String::new();
        let mut rebuilt = String::new();
        let mut lines = 0usize;
        loop {
            line.clear();
            let n = r.read_line(&mut line).unwrap();
            if n == 0 {
                break;
            }
            rebuilt.push_str(&line);
            lines += 1;
        }
        assert_eq!(lines, 6_000, "{name}: line count");
        assert_eq!(rebuilt, payload, "{name}: rebuilt via read_line");
    }
}

#[test]
fn mid_stream_crc_error_keeps_preceding_blocks_and_is_sticky() {
    let mut rng = Rng(0x2026_1128);
    let good = rng.bytes(150_000);
    let good_z = compress(&good, 1);

    let ll: Vec<u8> = (0..50_000u32).map(|i| (i * 11 % 251) as u8).collect();
    let mut bad_spec = Spec::of(ll, 13);
    bad_spec.crc = Some(0xDEAD_BEEF);
    let mut z = good_z;
    z.extend_from_slice(&craft(1, &[bad_spec], None));

    for (name, mut r) in readers(&z) {
        let mut out = b"PRE".to_vec();
        let err = r.read_to_end(&mut out).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{name}: kind");
        let inner = err
            .into_inner()
            .unwrap()
            .downcast::<mibz2::Error>()
            .unwrap();
        assert!(
            matches!(inner.kind, ErrorKind::BlockCrc { .. }),
            "{name}: expected BlockCrc, got {inner}"
        );
        assert_eq!(&out[..3], b"PRE", "{name}: prefix kept");
        assert_eq!(
            &out[3..],
            good.as_slice(),
            "{name}: only valid preceding blocks kept, no bad block leaked"
        );

        // Subsequent calls must return the same sticky error without reading more.
        let mut again = Vec::new();
        let err2 = r.read_to_end(&mut again).unwrap_err();
        assert_eq!(err2.kind(), io::ErrorKind::InvalidData, "{name}: sticky");
        assert!(again.is_empty(), "{name}: sticky wrote bytes");
    }
}

#[test]
fn truncated_stream_returns_invalid_data_and_preserves_string_prefix() {
    let text = "hello streaming world\n".repeat(12_000);
    let z = compress(text.as_bytes(), 1);
    let truncated = &z[..z.len() - 10];

    for (name, mut r) in readers(truncated) {
        let mut out = Vec::new();
        let err = r.read_to_end(&mut out).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{name}: trunc vec");
    }

    for (name, mut r) in readers(truncated) {
        let mut s = String::from("intact:");
        let err = r.read_to_string(&mut s).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{name}: trunc str");
        assert_eq!(s, "intact:", "{name}: string rolled back on error");
    }
}

#[test]
fn read_to_string_invalid_utf8_rolls_back_cleanly() {
    let mut data = b"valid ascii prefix ".to_vec();
    data.extend_from_slice(&[0xff, 0xfe, 0x80]);
    let z = compress(&data, 1);

    for (name, mut r) in readers(&z) {
        let mut empty = String::new();
        let err = r.read_to_string(&mut empty).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{name}: empty utf8");
        assert!(empty.is_empty(), "{name}: empty stays empty");
    }

    for (name, mut r) in readers(&z) {
        let mut prepop = String::from("keep-me:");
        let err = r.read_to_string(&mut prepop).unwrap_err();
        assert_eq!(
            err.kind(),
            io::ErrorKind::InvalidData,
            "{name}: prepop utf8"
        );
        assert_eq!(prepop, "keep-me:", "{name}: prepop restored cleanly");
    }
}

#[test]
fn expansive_single_block_and_multiblock_parity() {
    for data in [vec![b'a'; 200_000], b"abcdefgh".repeat(150_000)] {
        let z = compress(&data, 9);
        let want = mibz2::decode(&z).unwrap();
        assert_eq!(want, data);
        for (name, mut r) in readers(&z) {
            let mut out = Vec::new();
            let n = r.read_to_end(&mut out).unwrap();
            assert_eq!(n, data.len(), "{name}: len");
            assert_eq!(out, data, "{name}: bytes");
        }
        for (name, mut r) in readers(&z) {
            let mut s = String::new();
            let n = r.read_to_string(&mut s).unwrap();
            assert_eq!(n, data.len(), "{name}: str len");
            assert_eq!(s.as_bytes(), data.as_slice(), "{name}: str bytes");
        }
    }
}

/// A buffer with capacity for exactly the decoded bytes is filled where it is: no reader asks
/// for more, whether the last block expands, keeps its length or ends by contracting. (0.5.42's
/// sequential reader doubled such a buffer, which aborts where memory is limited.)
#[test]
fn exact_capacity_is_never_reallocated() {
    let text = "a line of plain text\n".repeat(20_000).into_bytes();
    let contracting = b"aaaabbbb".repeat(40);
    let expands = vec![0xff; 250];
    let bytes: Vec<u8> = (0..150_000).map(|i| (i % 251) as u8).collect();
    let inputs = [
        ("empty", Vec::new()),
        ("text", text.clone()),
        ("onebyte", vec![b'z'; 300_000]),
        ("contracts", contracting.clone()),
        (
            "expands then contracts",
            [&expands[..], &bytes, &contracting].concat(),
        ),
    ];
    for (what, raw) in inputs {
        let z = [compress(&text, 1), compress(&raw, 9)].concat();
        let want = [&text[..], &raw].concat();
        for (name, mut r) in readers(&z) {
            let mut out = Vec::with_capacity(want.len());
            let (at, cap) = (out.as_ptr(), out.capacity());
            r.read_to_end(&mut out).unwrap();
            assert!(out == want, "{what} {name}: bytes");
            assert_eq!((out.as_ptr(), out.capacity()), (at, cap), "{what} {name}");
        }
    }
}
