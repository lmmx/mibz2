#![forbid(unsafe_code)]
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let raw = std::fs::read("tail.raw").unwrap();
    let compressed = std::fs::read("tail.bz2").unwrap().repeat(48);
    let n = raw.len() * 48;
    let result = if mode == "base" {
        mibz2::decode(&compressed)
    } else if mode == "reader" {
        use std::io::Read;
        let mut spent = vec![0x99; n];
        spent.clear();
        mibz2::BzReader::new(&compressed[..])
            .read_to_end(&mut spent)
            .unwrap();
        Ok(spent)
    } else {
        #[cfg(reuse)]
        {
            let spent = vec![0x99; n];
            mibz2::decode_recycling(&compressed, 0, spent, mode == "F")
        }
        #[cfg(not(reuse))]
        unreachable!()
    }
    .unwrap();
    assert_eq!(result.len(), n);
    assert!(result.chunks_exact(raw.len()).all(|x| x == raw));
    println!("exact {n} capacity {}", result.capacity());
}
