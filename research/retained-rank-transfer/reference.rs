//! Get the reference from the *uncompressed* Wikidata level-9 bytes on stdin.
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;

fn main() {
    let mut x = Vec::new();
    std::io::stdin().read_to_end(&mut x).unwrap();
    assert_eq!(x.len(), 209_700_196);
    let mut h = DefaultHasher::new();
    for _ in 0..4 {
        h.write(&x);
    }
    println!("{:016x}", h.finish());
}
