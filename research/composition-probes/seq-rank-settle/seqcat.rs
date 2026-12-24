//! Stream a trusted test input through the experimental sequential reader.
//! This optional example is outside all of the measured builds.
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut reader = mibz2::BzReader::new(io::stdin().lock());
    let mut out = io::stdout().lock();
    let mut bytes = vec![0; 65536];
    loop {
        match reader.read(&mut bytes) {
            Ok(0) => return out.flush(),
            Ok(n) => out.write_all(&bytes[..n])?,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}
