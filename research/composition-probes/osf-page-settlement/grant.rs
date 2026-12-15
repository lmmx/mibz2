// Offline. One paid stock decode with recording after a successful OSF tour.
// Byte-compare the whole corpus to libbzip2, then replay and also exercise
// the paid arm. This example forces the pool even for a development VM.
#![forbid(unsafe_code)]
use mibz2::{page_cursor, BzReader};
use std::io::{BufRead, Read};
use std::path::Path;

fn compare(data: &'static [u8], raw: &[u8], mode: &str) {
    page_cursor::configure(mode);
    let mut reader = BzReader::parallel_in_memory_as(data, 4, Some(3));
    let (mut bytes, mut loans, mut sum) = (0, 0, 0u64);
    loop {
        let b = reader.fill_buf().unwrap();
        if b.is_empty() {
            break;
        }
        let n = b.len();
        assert!(b == &raw[bytes..bytes + n], "wrong {mode} block {loans}");
        let mut chunks = b.chunks_exact(8);
        for x in &mut chunks {
            sum = sum.wrapping_add(u64::from_le_bytes(x.try_into().unwrap()))
        }
        for &x in chunks.remainder() {
            sum = sum.wrapping_add(x as u64)
        }
        bytes += n;
        loans += 1;
        reader.consume(n);
    }
    assert_eq!(
        (bytes, loans, sum.wrapping_mul(4)),
        (209700196, 431, 2207528678264994632)
    );
}
fn observe(x: Vec<u8>, mode: &str) -> (Vec<u8>, Option<(std::io::ErrorKind, String)>) {
    page_cursor::configure(mode);
    let mut reader = BzReader::parallel_in_memory_as(x, 4, Some(3));
    let mut raw = Vec::new();
    let err = reader
        .read_to_end(&mut raw)
        .err()
        .map(|e| (e.kind(), e.to_string()));
    (raw, err)
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data: &'static [u8] = std::fs::read(&args[1]).unwrap().leak();
    let mut raw = Vec::new();
    bzip2::read::MultiBzDecoder::new(data)
        .read_to_end(&mut raw)
        .unwrap();
    compare(data, &raw, "record");
    page_cursor::save(Path::new(&args[2]));
    for mode in ["base", "whole", "local", "earn"] {
        compare(data, &raw, mode)
    }

    // First block's CRC, combined CRC, and a truncation. No oracle on mutants.
    let mut block = data.to_vec();
    block[10] ^= 128;
    let mut stream = data.to_vec();
    stream[data.len() - 2] ^= 1;
    for bytes in [block, stream, data[..105000].to_vec()] {
        let want = observe(bytes.clone(), "base");
        assert!(want.1.is_some());
        let got = observe(bytes, "earn");
        assert!(got == want, "changed error or error prefix");
    }
}
