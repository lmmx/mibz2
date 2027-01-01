//! `decode_parallel` on the calling thread: one thread, and short inputs of one block. Every
//! output, and every error with its block and bit, is `BzReader::parallel`'s and `decode`'s.

use mibz2::{decode, decode_parallel, BzReader, Error};
use std::io::{Read, Write};

fn compress(data: &[u8], level: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn text(n: usize) -> Vec<u8> {
    (0u64..)
        .flat_map(|i| format!("{} {}\n", i * i % 977, i).into_bytes())
        .take(n)
        .collect()
}

/// The streaming reader's result: the pipeline that `decode_parallel` no longer starts here
fn streamed(z: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    BzReader::parallel(std::io::Cursor::new(z.to_vec()), 3)
        .read_to_end(&mut out)
        .map(|_| out)
        .map_err(|e| {
            e.into_inner()
                .unwrap()
                .downcast::<Error>()
                .map(|e| *e)
                .unwrap()
        })
}

fn same(z: &[u8], what: &str) {
    let want = format!("{:?}", streamed(z));
    assert_eq!(format!("{:?}", decode(z)), want, "{what}: decode");
    for t in [0, 1, 2, 4] {
        assert_eq!(
            format!("{:?}", decode_parallel(z, t)),
            want,
            "{what} at {t}"
        );
    }
}

/// Empty streams, one block, two blocks, two streams, and one block too long to be scanned
fn inputs() -> Vec<(&'static str, Vec<u8>)> {
    let one = compress(&text(50_000), 9);
    let mut noise = 1u64;
    let long: Vec<u8> = (0..200_000)
        .map(|_| {
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (noise >> 56) as u8
        })
        .collect();
    vec![
        ("empty stream", compress(b"", 9)),
        ("one byte repeated", compress(&vec![7; 3_000_000], 9)),
        ("two blocks", compress(&text(150_000), 1)),
        ("two streams", [one.clone(), one.clone()].concat()),
        (
            "a block between empty streams",
            [compress(b"", 1), one.clone(), compress(b"", 9)].concat(),
        ),
        ("longer than the scan", compress(&long, 9)),
        ("one block", one),
    ]
}

#[test]
fn whole_inputs() {
    for (what, z) in inputs() {
        assert!(decode(&z).is_ok(), "{what}");
        same(&z, what);
    }
}

#[test]
fn damaged_inputs() {
    same(b"", "nothing");
    same(b"not bzip2 at all", "no header");
    for (what, z) in inputs() {
        let n = z.len();
        // the header, both markers, the stored CRCs, the tables, the symbols and the end
        for at in (0..24.min(n))
            .chain([n / 3, n / 2])
            .chain(n.saturating_sub(12)..n)
        {
            let mut bad = z.clone();
            bad[at] ^= 0x10;
            same(&bad, &format!("{what}, byte {at} damaged"));
            same(&z[..at], &format!("{what}, cut at {at}"));
        }
        same(
            &[&z[..], b"tail"].concat(),
            &format!("{what}, trailing bytes"),
        );
    }
}
