//! Independent output and malformed-stream oracle driver, outside timed calls.
#![forbid(unsafe_code)]
use std::io::{self, Read, Write};

struct Input {
    bytes: io::Cursor<Vec<u8>>,
    piece: usize,
    fail: u64,
}
impl Read for Input {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let pos = self.bytes.position();
        if pos == self.fail {
            return Err(io::Error::other("injected source error"));
        }
        let n = dst.len().min(self.piece).min((self.fail - pos) as usize);
        self.bytes.read(&mut dst[..n])
    }
}

fn main() {
    let a: Vec<_> = std::env::args().collect();
    let input = Input {
        bytes: io::Cursor::new(std::fs::read(&a[1]).unwrap()),
        piece: a[4].parse().unwrap(),
        fail: a.get(5).map_or(u64::MAX, |s| s.parse().unwrap()),
    };
    let mut r = mibz2::BzReader::parallel(input, a[2].parse().unwrap());
    let mut buf = vec![0; a[3].parse().unwrap()];
    let mut out = io::BufWriter::new(io::stdout().lock());
    assert_eq!(r.read(&mut []).unwrap(), 0);
    loop {
        match r.read(&mut buf) {
            Ok(0) => {
                assert_eq!(r.read(&mut buf).unwrap(), 0);
                break;
            }
            Ok(n) => out.write_all(&buf[..n]).unwrap(),
            Err(e) => {
                eprintln!("ERROR {:?} {:?}", e.kind(), e.get_ref());
                break;
            }
        }
    }
    out.flush().unwrap();
}
