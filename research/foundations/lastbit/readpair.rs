use std::io::{self, Read, Write};
fn main() {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input).unwrap();
    let out = mibz2::decode(&input).unwrap();
    let other = mibz2::decode_parallel(&input, 3).unwrap();
    assert_eq!(out, other);
    io::stdout().write_all(&out).unwrap();
}
