//! Compare all bytes and the exact Debug and Display error on each read.
use std::io::{self, Cursor, Read, Write};
fn main() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for file in std::env::args().skip(1) {
        let bytes = std::fs::read(&file).unwrap();
        for t in [0, 4] {
            let src = Cursor::new(bytes.clone());
            let mut r = if t == 0 {
                mibz2::BzReader::new(src)
            } else {
                mibz2::BzReader::parallel(src, t)
            };
            let mut buf = [0; 16381];
            let mut done = 0;
            let mut attempts = 0;
            loop {
                match r.read(&mut buf) {
                    Ok(0) => {
                        writeln!(out, "EOF {done}").unwrap();
                        break;
                    }
                    Ok(n) => {
                        out.write_all(&buf[..n]).unwrap();
                        done += n;
                    }
                    Err(err) => {
                        writeln!(out, "ERR {done} {:?} {err} {err:?}", err.kind()).unwrap();
                        attempts += 1;
                        if attempts >= 2 {
                            break;
                        }
                    }
                }
                assert!(done < 30_000_000);
            }
        }
    }
}
