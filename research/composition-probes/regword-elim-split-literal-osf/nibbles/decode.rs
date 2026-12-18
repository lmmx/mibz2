//! Resident API interval followed by an every-byte fold. Optional separate exact checks.
#![forbid(unsafe_code)]
use std::time::Instant;

fn fold(data: &[u8]) -> u64 {
    let mut chunks = data.chunks_exact(8);
    let mut x = 0u64;
    for b in &mut chunks {
        x = x.wrapping_add(u64::from_le_bytes(b.try_into().unwrap()));
    }
    let tail = chunks.remainder();
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    x.wrapping_add(u64::from_le_bytes(last))
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let threads: usize = args[2].parse().unwrap();
    let compressed = std::fs::read(&args[1]).unwrap();
    let clock = Instant::now();
    let result = mibz2::decode_parallel(&compressed, threads);
    let api = clock.elapsed().as_nanos();
    match result {
        Ok(out) => {
            let checksum = std::hint::black_box(fold(&out));
            let consumed = clock.elapsed().as_nanos();
            if let Some(path) = args.get(3) {
                let expected = std::fs::read(path).unwrap();
                assert_eq!(out.len() % expected.len().max(1), 0);
                for (i, buf) in out.chunks(expected.len().max(1)).enumerate() {
                    assert!(buf == expected, "output mismatch in copy {i}");
                }
            }
            println!("ok\t{api}\t{consumed}\t{}\t{}\t{checksum}", out.len(), out.capacity());
        }
        Err(err) => println!("error\t{err:?}"),
    }
}
