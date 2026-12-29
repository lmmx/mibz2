"""Generate an isolated test of two settlements in one reader, including a CRC error."""

import bz2
import hashlib
from pathlib import Path
import sys

from small_audit import patch
from upstream import populate


def generate(dest, source):
    """Use a single short bzip2 member, repeated with just its block CRC damaged."""
    data = source.read_bytes()
    assert (
        hashlib.sha256(data).hexdigest()
        == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    )
    plain = bz2.BZ2Decompressor().decompress(data, max_length=99000)
    member = bz2.compress(plain, compresslevel=1)
    populate(dest)
    src = dest / "src"
    for name, content in (("one.bz2", member), ("one.bin", plain)):
        (src / name).write_bytes(content)
        print(name, len(content), hashlib.sha256(content).hexdigest())
    # Refuse to count a successful fallback or a producer-only test as consumer coverage.
    read = src / "read.rs"
    mark = "if computed.is_some() {"
    patch(read, mark, 'assert!(computed.is_some(), "expected rank settlement");\n' + mark)
    with read.open("a") as f:
        f.write("""
#[test]
fn miri_reader_reuse() {
    use std::io::{BufRead, Read};
    let member = include_bytes!("one.bz2");
    let plain = include_bytes!("one.bin");
    let mut data = member.to_vec();
    data.extend_from_slice(member);
    data[member.len() + 10] ^= 0x20;
    let mut r = BzReader::new(&data[..]);
    let mut first = [0; 77];
    r.read_exact(&mut first).unwrap();
    assert_eq!(first, plain[..77]);
    assert_eq!(r.fill_buf().unwrap(), &plain[77..]);
    r.consume(plain.len() - 77);
    let err = format!("{:?}", r.fill_buf().unwrap_err());
    assert!(err.contains("BlockCrc"));
    assert_eq!(err, format!("{:?}", r.read(&mut first).unwrap_err()));
    assert_eq!(err, format!("{:?}", r.fill_buf().unwrap_err()));
}
""")


if __name__ == "__main__":
    generate(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
