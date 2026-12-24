// A failed Read can leave bytes visible to fill_buf if the reader trusts a stale cursor.
use mibz2::BzReader;
use std::fs;
use std::io::{BufRead, Read};

fn check(valid: &[u8], plain: &[u8], reuse: bool, block: bool) {
    let mut damaged = valid.to_vec();
    if block {
        damaged[10] ^= 0x20; // first block CRC, following BZhN and the six-byte magic
    } else {
        let i = damaged.len() - 2;
        damaged[i] ^= 0x80; // a stream CRC bit, independent of the final pad length
    }
    let mut input = Vec::new();
    if reuse {
        input.extend_from_slice(valid);
    }
    input.extend_from_slice(&damaged);
    input.extend_from_slice(valid); // never reachable after the sticky error
    let mut reader = BzReader::new(&input[..]);
    let mut offset = 0;
    let expected = (usize::from(reuse) + usize::from(!block)) * plain.len();
    let message = loop {
        let page = match reader.fill_buf() {
            Ok(page) => page,
            Err(e) => break format!("{e:?}"),
        };
        assert!(!page.is_empty() && offset + page.len() <= expected);
        assert!(plain[offset % plain.len()..].starts_with(page));
        let n = page.len().min(4093);
        reader.consume(n);
        offset += n;
    };
    assert_eq!(offset, expected);
    assert!(message.contains(if block { "BlockCrc" } else { "StreamCrc" }));
    for _ in 0..2 {
        // Read checks failed first. BufRead can bypass that check if out still has bytes.
        assert_eq!(
            format!("{:?}", reader.read(&mut [0; 17]).unwrap_err()),
            message
        );
        match reader.fill_buf() {
            Ok(p) => panic!("fill_buf exposed {} bytes after CRC error", p.len()),
            Err(e) => assert_eq!(format!("{e:?}"), message),
        }
    }
    println!("reuse={reuse} bytes={offset} {message}");
}

fn main() {
    let member = fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    let plain = fs::read(std::env::args_os().nth(2).unwrap()).unwrap();
    assert!(!plain.is_empty());
    for reuse in [false, true] {
        for block in [true, false] {
            check(&member, &plain, reuse, block);
        }
    }
}
