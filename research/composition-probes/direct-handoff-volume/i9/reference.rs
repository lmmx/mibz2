//! Recompute the ab output check from independent raw files, without a timer.
#![forbid(unsafe_code)]
use std::io::Read;

fn main() {
    for arg in std::env::args_os().skip(1) {
        let mut f = std::fs::File::open(&arg).unwrap();
        let n = f.metadata().unwrap().len();
        let mut lanes: [u64; 4] = [1, 2, 3, 4];
        let mut buf = [0u8; 65536];
        let mut remaining = n;
        while remaining >= 32 {
            let len = (remaining.min(buf.len() as u64) as usize) & !31;
            f.read_exact(&mut buf[..len]).unwrap();
            for chunk in buf[..len].chunks_exact(32) {
                for (b, word) in chunk.chunks_exact(8).zip(&mut lanes) {
                    let x = u64::from_le_bytes(b.try_into().unwrap());
                    *word = (*word ^ x)
                        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                        .rotate_left(31);
                }
            }
            remaining -= len as u64;
        }
        let mut h = n;
        for (i, &v) in lanes.iter().enumerate() {
            h = (h ^ v.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        let tail = &mut buf[..remaining as usize];
        f.read_exact(tail).unwrap();
        for b in tail {
            h = (h ^ *b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        let name = std::path::Path::new(&arg).file_stem().unwrap();
        println!("{} {n} {h:016x}", name.to_str().unwrap());
    }
}
