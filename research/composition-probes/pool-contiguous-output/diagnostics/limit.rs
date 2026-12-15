use mibz2::placed::contiguous::{decode_whole, try_decode_into};
fn main() {
    let data = std::fs::read("target/padded.bz2").unwrap();
    let path = &std::env::args().nth(1).unwrap();
    let input = std::fs::read(path).unwrap();
    let d = b"whole placement";
    let mut buf = [0u8; 15];
    assert_eq!(try_decode_into(&data, &mut buf, 2), Some(d.len()));
    assert_eq!(&buf, d);
    assert_eq!(try_decode_into(&input, &mut buf, 2), None);
    let want = mibz2::decode_parallel(&input, 2);
    println!("Production result: {want:?}");
    assert_eq!(decode_whole(&input, 2, 2), want.map(|v| (v, true)));
}
