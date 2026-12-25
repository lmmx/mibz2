//! `decode_parallel_into` as a caller has it: the public API alone, on every system.
use mibz2::{decode_parallel, decode_parallel_into, OutputBuffer};
use std::io::Write;

fn bz2(data: &[u8]) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(1));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn text(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            b"etaoin shrdlu\n\n"[(x >> 8) as usize % 15]
        })
        .collect()
}

/// Growing, shrinking, empty and many times larger than their input
fn files() -> Vec<Vec<u8>> {
    let small = bz2(&text(1_000, 1));
    let large = bz2(&text(3_000_000, 2));
    vec![
        small.clone(),
        large.clone(),
        bz2(b""),
        bz2(&vec![7; 9_000_000]),
        [&small[..], &large[..], &small[..]].concat(),
        small,
    ]
}

#[test]
fn the_same_bytes_from_one_buffer() {
    let mut out = OutputBuffer::new();
    for threads in [1, 2, 4, 12] {
        for z in files() {
            let want = decode_parallel(&z, threads).unwrap();
            assert!(decode_parallel_into(&z, threads, &mut out).unwrap() == want);
        }
        out.release();
    }
}

#[test]
fn the_same_errors_and_the_buffer_still_serves() {
    let good = bz2(&text(1_500_000, 3));
    let want = decode_parallel(&good, 4).unwrap();
    let n = good.len();
    let mut bad: Vec<Vec<u8>> = [0, 1, 4, 13, n / 2, n - 5, n - 1]
        .map(|k| good[..k].to_vec())
        .into();
    for at in [0, 3, 5, 12, n / 3, n / 2, n - 3] {
        let mut z = good.clone();
        z[at] ^= 0x24;
        bad.push(z);
    }
    bad.push([&good[..], b"not a stream"].concat());
    let mut out = OutputBuffer::new();
    let mut refused = 0;
    for z in &bad {
        let want = decode_parallel(z, 4);
        assert_eq!(
            decode_parallel_into(z, 4, &mut out).map(<[u8]>::to_vec),
            want
        );
        refused += usize::from(want.is_err());
        assert!(decode_parallel_into(&good, 4, &mut out).unwrap() == want_of(&good));
    }
    assert!(refused >= bad.len() - 1, "{refused}");
    assert!(want == want_of(&good));
}

fn want_of(z: &[u8]) -> Vec<u8> {
    mibz2::decode(z).unwrap()
}

#[test]
fn a_buffer_moves_between_threads() {
    let z = bz2(&text(500_000, 4));
    let mut out = OutputBuffer::default();
    let n = decode_parallel_into(&z, 2, &mut out).unwrap().len();
    let mut out = std::thread::spawn({
        let z = z.clone();
        move || {
            assert_eq!(decode_parallel_into(&z, 2, &mut out).unwrap().len(), n);
            out
        }
    })
    .join()
    .unwrap();
    assert_eq!(decode_parallel_into(&z, 2, &mut out).unwrap().len(), n);
}
