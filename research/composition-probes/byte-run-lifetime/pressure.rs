#![forbid(unsafe_code)]
use std::io::Read;
fn main() {
    let compressed = std::fs::read("pressure.bz2").unwrap();
    let mut oracle = std::fs::File::open("pressure.raw").unwrap();
    let n = oracle.metadata().unwrap().len() as usize;
    #[cfg(reuse)]
    let out = mibz2::decode_recycling(&compressed, 0, vec![0x77; n], false).unwrap();
    #[cfg(not(reuse))]
    let out = mibz2::decode(&compressed).unwrap();
    assert_eq!(out.len(), n);
    let mut buf = [0u8; 32768];
    for block in out.chunks(buf.len()) {
        let x = &mut buf[..block.len()];
        oracle.read_exact(x).unwrap();
        assert_eq!(block, x);
    }
    println!("exact {n} capacity {}", out.capacity());
}
